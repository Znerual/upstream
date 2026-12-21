//! `demand` subcommand: population and water demand per unit catchment for one year.
//!
//! `upstream-cli demand <units_dir> --population DIR --water-use FILE --year Y
//!  [--time T] [--day D] [--scenario FILE] [--livestock FILE] [--out DIR]`
//!
//! - `<units_dir>`: unit network from `network --out` (`units.csv`, `labels.bin`).
//! - `--population DIR`: output of `pipeline/export_population.py` on the same grid
//!   (see `upstream_sim::population` for the method).
//! - `--water-use FILE`: region parameter table such as `regions/austria/water_use.toml`.
//! - `--year Y`: calendar year; the population is taken at `T` (decimal year, default Y + 0.5).
//! - `--day D`: day of year of the peak-day column (default: the table's household peak day).
//! - `--scenario FILE`: CSV `year,index`; scales the last observed population of every
//!   municipality for times after the last observation (a scenario input, not a forecast).
//! - `--livestock FILE`: CSV `unit,species,head` with species named as in the table.
//! - `--out DIR`: output folder (default `<units_dir>`).
//!
//! Connection to public supply: `supply.connection_rate` of the table, or for a unit whose owner
//! (`owners.csv` of `<units_dir>`, column `owner`, written for country models) has a series
//! `supply.connection_rate_by_owner.<owner>`, that series (units abroad keep the connection
//! rates of their own country, not those of the region).
//!
//! Writes `demand-<year>.csv` (one row per unit: population and demand per sector, m3/day),
//! `population-zones-<year>.csv` (observed municipal population and the part of it that
//! the unit network holds, for plausibility checks) and `unit-zones-<year>.csv` (the people of
//! every unit by municipality: `unit,zone,country,persons`, the weights of the population path
//! after the record, `upstream_game::population_path`; cells outside every municipality are the
//! zone 0 of the country `none`).

use std::collections::{BTreeMap, HashMap};
use std::fs;

use toml::{Table, Value};
use upstream_sim::population;
use upstream_sim::water_use::demand::{Herd, Household, Industry, livestock_demand_m3_day};

use crate::{read_csv, read_f32};

struct Args {
    population: String,
    water_use: String,
    year: i32,
    time: Option<f64>,
    day: Option<u32>,
    scenario: Option<String>,
    livestock: Option<String>,
    out: Option<String>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut map: BTreeMap<&str, &str> = BTreeMap::new();
    let mut it = args.iter();
    while let Some(key) = it.next() {
        let value = it.next().ok_or(format!("{key} needs a value"))?;
        map.insert(key.as_str(), value.as_str());
    }
    let need = |k: &str| {
        map.get(k)
            .map(|v| (*v).to_string())
            .ok_or(format!("missing {k}"))
    };
    let num = |k: &str| -> Result<Option<f64>, String> {
        map.get(k)
            .map(|v| v.parse::<f64>().map_err(|e| format!("{k}: {e}")))
            .transpose()
    };
    Ok(Args {
        population: need("--population")?,
        water_use: need("--water-use")?,
        year: need("--year")?
            .parse()
            .map_err(|e| format!("--year: {e}"))?,
        time: num("--time")?,
        day: num("--day")?.map(|d| d as u32),
        scenario: map.get("--scenario").map(|s| (*s).to_string()),
        livestock: map.get("--livestock").map(|s| (*s).to_string()),
        out: map.get("--out").map(|s| (*s).to_string()),
    })
}

/// A parameter table: `[[a.b]]` series and `[a.b] value = x` scalars.
struct Params(Table);

impl Params {
    fn node(&self, path: &str) -> Result<&Value, String> {
        let mut table = &self.0;
        let parts: Vec<&str> = path.split('.').collect();
        for (i, p) in parts.iter().enumerate() {
            let v = table
                .get(*p)
                .ok_or(format!("water-use table: missing {path}"))?;
            if i + 1 == parts.len() {
                return Ok(v);
            }
            table = v
                .as_table()
                .ok_or(format!("water-use table: {path} is not a table"))?;
        }
        Err(format!("water-use table: empty path {path}"))
    }

    fn scalar(&self, path: &str) -> Result<f64, String> {
        self.node(path)?
            .get("value")
            .and_then(number)
            .ok_or(format!("water-use table: {path}.value is not a number"))
    }

    fn series(&self, path: &str) -> Result<Vec<(f64, f64)>, String> {
        let rows = self
            .node(path)?
            .as_array()
            .ok_or(format!("water-use table: {path} is not a series"))?;
        let mut out = rows
            .iter()
            .map(|r| {
                let year = r.get("year").and_then(number);
                let value = r.get("value").and_then(number);
                year.zip(value)
                    .ok_or(format!("water-use table: bad entry in {path}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(out)
    }

    fn series_at(&self, path: &str, year: f64) -> Result<f64, String> {
        population::interpolate(&self.series(path)?, year).ok_or(format!("{path}: empty series"))
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

fn read_labels(path: &str) -> Result<Vec<usize>, String> {
    Ok(fs::read(path)
        .map_err(|e| format!("{path}: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| match u32::from_le_bytes(*b) {
            u32::MAX => usize::MAX,
            l => l as usize,
        })
        .collect())
}

/// Observed population of every zone at time `t`.
fn observed_population(
    dir: &str,
    codes: &[u32],
    t: f64,
    scenario: &[(f64, f64)],
) -> Result<Vec<Option<f64>>, String> {
    let mut series: HashMap<u32, Vec<(f64, f64)>> = HashMap::new();
    for row in read_csv(&format!("{dir}/zone_population.csv"))? {
        let code: u32 = row["code"].parse().map_err(|e| format!("code: {e}"))?;
        let year: f64 = row["year"].parse().map_err(|e| format!("year: {e}"))?;
        let pop: f64 = row["population"]
            .parse()
            .map_err(|e| format!("population: {e}"))?;
        series.entry(code).or_default().push((year, pop));
    }
    Ok(codes
        .iter()
        .map(|c| {
            series.get(c).and_then(|s| {
                let mut s = s.clone();
                s.sort_by(|a, b| a.0.total_cmp(&b.0));
                population::scenario_value(&s, scenario, t)
            })
        })
        .collect())
}

fn read_scenario(path: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut out = Vec::new();
    for row in read_csv(path)? {
        let get = |k: &str| -> Result<f64, String> {
            row.get(k)
                .ok_or(format!("{path}: missing {k}"))?
                .parse()
                .map_err(|e| format!("{path}: {k}: {e}"))
        };
        out.push((get("year")?, get("index")?));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

pub fn run(units_dir: &str, args: &[String]) -> Result<(), String> {
    let a = parse_args(args)?;
    let t = a.time.unwrap_or(f64::from(a.year) + 0.5);
    let year = f64::from(a.year);
    let params = Params(
        fs::read_to_string(&a.water_use)
            .map_err(|e| format!("{}: {e}", a.water_use))?
            .parse::<Table>()
            .map_err(|e| format!("{}: {e}", a.water_use))?,
    );
    let scenario = a
        .scenario
        .as_deref()
        .map(read_scenario)
        .transpose()?
        .unwrap_or_default();

    // Population grids and municipalities.
    let pop_dir = a.population.as_str();
    let header: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(format!("{pop_dir}/population.json"))
            .map_err(|e| format!("{pop_dir}/population.json: {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let epochs: Vec<u32> = header["epochs"]
        .as_array()
        .ok_or("population.json: no epochs")?
        .iter()
        .filter_map(|e| e.as_u64().map(|v| v as u32))
        .collect();
    let epoch_years: Vec<f64> = epochs.iter().map(|&e| f64::from(e)).collect();
    let blend = population::epoch_blend(&epoch_years, t);

    let labels = read_labels(&format!("{units_dir}/labels.bin"))?;
    let lower = read_f32(&format!("{pop_dir}/ghsl-{}.bin", epochs[blend.lower]))?;
    let upper = if blend.upper == blend.lower {
        lower.clone()
    } else {
        read_f32(&format!("{pop_dir}/ghsl-{}.bin", epochs[blend.upper]))?
    };
    if lower.len() != labels.len() {
        return Err(
            "population grids and unit labels differ in size (different terrain grid)".into(),
        );
    }
    let zone_rows = read_csv(&format!("{pop_dir}/zones.csv"))?;
    let codes: Vec<u32> = zone_rows
        .iter()
        .map(|r| r["code"].parse().map_err(|e| format!("zones.csv: {e}")))
        .collect::<Result<_, _>>()?;
    let index_of: HashMap<u32, usize> = codes.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    let zone: Vec<usize> = fs::read(format!("{pop_dir}/zones.bin"))
        .map_err(|e| format!("{pop_dir}/zones.bin: {e}"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| {
            index_of
                .get(&u32::from_le_bytes(*b))
                .copied()
                .unwrap_or(usize::MAX)
        })
        .collect();
    if zone.len() != labels.len() {
        return Err("zone raster and unit labels differ in size".into());
    }

    let mut epoch_totals = vec![vec![0.0; epochs.len()]; codes.len()];
    for row in read_csv(&format!("{pop_dir}/zone_epoch_totals.csv"))? {
        let code: u32 = row["code"].parse().map_err(|e| format!("totals: {e}"))?;
        let epoch: u32 = row["epoch"].parse().map_err(|e| format!("totals: {e}"))?;
        let total: f64 = row["ghsl_persons"]
            .parse()
            .map_err(|e| format!("totals: {e}"))?;
        if let (Some(&z), Some(e)) = (index_of.get(&code), epochs.iter().position(|&x| x == epoch))
        {
            epoch_totals[z][e] = total;
        }
    }
    let raw_total: Vec<f64> = epoch_totals
        .iter()
        .map(|e| blend.apply(e[blend.lower], e[blend.upper]))
        .collect();
    let observed = observed_population(pop_dir, &codes, t, &scenario)?;
    // A municipality without observations keeps its grid total (factor 1).
    let target: Vec<f64> = observed
        .iter()
        .zip(&raw_total)
        .map(|(o, &r)| o.unwrap_or(r))
        .collect();
    let factor = population::zone_factors(&target, &raw_total);
    let cells = population::scaled_cells(blend, &lower, &upper, &zone, &factor);

    let units_rows = read_csv(&format!("{units_dir}/units.csv"))?;
    let n = units_rows.len();
    let persons = population::unit_sum(&labels, &cells, n);

    // Municipal plausibility table: observed total and the part inside the unit network.
    let mut inside = vec![0.0; codes.len()];
    for ((&l, &z), &v) in labels.iter().zip(&zone).zip(&cells) {
        if l < n && z < inside.len() && v.is_finite() {
            inside[z] += f64::from(v);
        }
    }

    // Demand per unit.
    let pc = params.series_at("household.per_capita_l_day", year)?;
    let amp = params.scalar("household.seasonal_amplitude")?;
    let peak = params.scalar("household.peak_day")? as u32;
    let hh_cons = params.scalar("household.consumptive_fraction")?;
    let rates = connection_rates(&params, &read_owners(units_dir, n)?, year)?;
    let loss = params
        .series_at("supply.network_loss_fraction", year)?
        .clamp(0.0, 0.99);
    let treat = params
        .scalar("supply.treatment_loss_fraction")?
        .clamp(0.0, 0.99);
    let service = params.scalar("commercial.service_ratio")?;
    let industry_ratio = params.scalar("commercial.industry_ratio")?;
    let agri_ratio = params.scalar("commercial.agriculture_ratio")?;
    let self_supplied = params.scalar_flat("industry.self_supplied_m3_day_per_unit")?;
    let peak_day = a.day.unwrap_or(peak);

    let herds = match &a.livestock {
        Some(path) => read_herds(path, &params, n)?,
        None => vec![Vec::new(); n],
    };

    let out_dir = a.out.clone().unwrap_or_else(|| units_dir.to_string());
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let mut csv = String::from(
        "unit,area_km2,population,connected_population,household_public_m3d,household_peak_m3d,\
household_self_supply_m3d,service_m3d,industry_public_m3d,agriculture_public_m3d,\
industry_self_supplied_m3d,livestock_m3d,network_loss_m3d,public_withdrawal_m3d,\
household_consumptive_fraction\n",
    );
    let mut totals = [0.0f64; 13];
    for (u, row) in units_rows.iter().enumerate() {
        let area: f64 = row["area_km2"]
            .parse()
            .map_err(|e| format!("units.csv: {e}"))?;
        let pop = persons[u];
        let connected = pop * rates[u];
        let hh = Household {
            population: connected,
            per_capita_l_day: pc,
            seasonal_amplitude: 0.0,
            peak_day,
            consumptive_fraction: hh_cons,
        };
        let hh_peak = Household {
            seasonal_amplitude: amp,
            ..hh.clone()
        };
        let hh_mean = hh.demand_m3_day(peak_day);
        let hh_peak_m3 = hh_peak.demand_m3_day(peak_day);
        let self_hh = Household {
            population: pop - connected,
            ..hh.clone()
        }
        .demand_m3_day(peak_day);
        let ratio_demand = |r: f64| hh_mean * r;
        let serv = Industry {
            demand_m3_day: ratio_demand(service),
            consumptive_fraction: params.scalar("commercial.consumptive_fraction")?,
        };
        let ind = ratio_demand(industry_ratio);
        let agri = ratio_demand(agri_ratio);
        let delivered = hh_mean + serv.demand_m3_day + ind + agri;
        let withdrawal = delivered / ((1.0 - treat) * (1.0 - loss));
        let network_loss = withdrawal * (1.0 - treat) * loss;
        let livestock = livestock_demand_m3_day(&herds[u]) + 0.0; // turns the -0.0 of an empty sum into 0
        let row_values = [
            area,
            pop,
            connected,
            hh_mean,
            hh_peak_m3,
            self_hh,
            serv.demand_m3_day,
            ind,
            agri,
            self_supplied,
            livestock,
            network_loss,
            withdrawal,
        ];
        for (t, v) in totals.iter_mut().zip(row_values) {
            *t += v;
        }
        csv += &format!(
            "{u},{area:.4},{pop:.1},{connected:.1},{hh_mean:.2},{hh_peak_m3:.2},{self_hh:.2},{:.2},{ind:.2},{agri:.2},{self_supplied:.2},{livestock:.2},{network_loss:.2},{withdrawal:.2},{hh_cons}\n",
            serv.demand_m3_day
        );
    }
    fs::write(format!("{out_dir}/demand-{}.csv", a.year), csv).map_err(|e| e.to_string())?;

    let mut zcsv =
        String::from("code,name,observed_population,in_network_population,share_in_network\n");
    for (z, row) in zone_rows.iter().enumerate() {
        let obs = target[z];
        zcsv += &format!(
            "{},{},{:.1},{:.1},{:.4}\n",
            codes[z],
            row.get("name").map_or("", String::as_str),
            obs,
            inside[z],
            if obs > 0.0 { inside[z] / obs } else { 0.0 }
        );
    }
    fs::write(format!("{out_dir}/population-zones-{}.csv", a.year), zcsv)
        .map_err(|e| e.to_string())?;
    let country: Vec<&str> = zone_rows
        .iter()
        .map(|r| r.get("country").map_or("", String::as_str))
        .collect();
    fs::write(
        format!("{out_dir}/unit-zones-{}.csv", a.year),
        unit_zones_csv(&labels, &zone, &cells, n, &codes, &country),
    )
    .map_err(|e| e.to_string())?;

    println!(
        "year {} (t = {t:.2}): population {:.0}, connected {:.0}, public withdrawal {:.0} m3/day over {n} units, area {:.1} km2",
        a.year, totals[1], totals[2], totals[12], totals[0]
    );
    println!(
        "wrote {out_dir}/demand-{}.csv and population-zones-{}.csv",
        a.year, a.year
    );
    Ok(())
}

/// The people of every unit by zone (`unit,zone,country,persons`), sorted by unit and zone;
/// cells outside every zone count as zone 0 of the country `none`. Rows under 0.05 persons are
/// left out.
fn unit_zones_csv(
    labels: &[usize],
    zone: &[usize],
    cells: &[f32],
    units: usize,
    codes: &[u32],
    country: &[&str],
) -> String {
    let mut sum: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for ((&l, &z), &v) in labels.iter().zip(zone).zip(cells) {
        if l < units && v.is_finite() && v > 0.0 {
            *sum.entry((l, z.min(codes.len()))).or_default() += f64::from(v);
        }
    }
    let mut out = String::from("unit,zone,country,persons\n");
    for ((u, z), persons) in sum {
        if persons < 0.05 {
            continue;
        }
        let (code, land) = match (codes.get(z), country.get(z)) {
            (Some(c), Some(k)) => (*c, *k),
            _ => (0, "none"),
        };
        out += &format!("{u},{code},{land},{persons:.1}\n");
    }
    out
}

/// Owner of every unit from `<units_dir>/owners.csv` (`unit,owner,...`); empty without the file
/// or for units it does not list.
fn read_owners(units_dir: &str, units: usize) -> Result<Vec<String>, String> {
    let path = format!("{units_dir}/owners.csv");
    let mut out = vec![String::new(); units];
    if !std::path::Path::new(&path).exists() {
        return Ok(out);
    }
    for row in read_csv(&path)? {
        let unit: usize = row
            .get("unit")
            .ok_or(format!("{path}: missing unit"))?
            .parse()
            .map_err(|e| format!("{path}: {e}"))?;
        if let (Some(slot), Some(owner)) = (out.get_mut(unit), row.get("owner")) {
            slot.clone_from(owner);
        }
    }
    Ok(out)
}

/// Connection rate of every unit in `year`: the series `supply.connection_rate_by_owner.<owner>`
/// of the unit's owner when the table has one, else `supply.connection_rate`; clamped to [0, 1].
fn connection_rates(params: &Params, owners: &[String], year: f64) -> Result<Vec<f64>, String> {
    let default = params.series_at("supply.connection_rate", year)?;
    let mut by_owner: HashMap<&str, f64> = HashMap::new();
    for owner in owners {
        if owner.is_empty() || by_owner.contains_key(owner.as_str()) {
            continue;
        }
        let path = format!("supply.connection_rate_by_owner.{owner}");
        let rate = if params.node(&path).is_ok() {
            params.series_at(&path, year)?
        } else {
            default
        };
        by_owner.insert(owner, rate);
    }
    Ok(owners
        .iter()
        .map(|o| by_owner.get(o.as_str()).copied().unwrap_or(default))
        .map(|r| r.clamp(0.0, 1.0))
        .collect())
}

impl Params {
    /// A plain `key = number` entry at `section.key` (not a `value` table).
    fn scalar_flat(&self, path: &str) -> Result<f64, String> {
        number(self.node(path)?).ok_or(format!("water-use table: {path} is not a number"))
    }
}

/// Herds per unit from a CSV `unit,species,head`; litres per head from the table.
fn read_herds(path: &str, params: &Params, units: usize) -> Result<Vec<Vec<Herd>>, String> {
    let mut out = vec![Vec::new(); units];
    for row in read_csv(path)? {
        let unit: usize = row
            .get("unit")
            .ok_or("livestock: missing unit")?
            .parse()
            .map_err(|e| format!("livestock: {e}"))?;
        let species = row.get("species").ok_or("livestock: missing species")?;
        let head: f64 = row
            .get("head")
            .ok_or("livestock: missing head")?
            .parse()
            .map_err(|e| format!("livestock: {e}"))?;
        let litres = params.scalar(&format!("livestock.{species}"))?;
        if unit >= units {
            return Err(format!("livestock: unit {unit} out of range"));
        }
        out[unit].push(Herd {
            head,
            litres_per_head_day: litres,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Params {
        Params(
            include_str!("../../../regions/austria/water_use.toml")
                .parse::<Table>()
                .unwrap(),
        )
    }

    #[test]
    fn region_table_parses_and_interpolates_at_nodes() {
        let p = table();
        assert_eq!(
            p.series_at("household.per_capita_l_day", 2011.0).unwrap(),
            135.0
        );
        let mid = p.series_at("household.per_capita_l_day", 2017.0).unwrap();
        assert!((mid - 132.5).abs() < 1e-9, "{mid}");
        assert!((p.scalar("household.seasonal_amplitude").unwrap() - 0.111).abs() < 1e-12);
        assert_eq!(
            p.scalar_flat("industry.self_supplied_m3_day_per_unit")
                .unwrap(),
            0.0
        );
        assert!(p.scalar("livestock.dairy_cow").unwrap() > 0.0);
        assert!(p.scalar("nope.value").is_err());
    }

    #[test]
    fn units_abroad_take_the_connection_rate_of_their_owner() {
        let p = table();
        let owners: Vec<String> = ["AUT", "DEU", "CZE", "ITA", ""]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        for year in [1951.0, 1971.0, 2011.0, 2023.0] {
            let r = connection_rates(&p, &owners, year).unwrap();
            let home = p.series_at("supply.connection_rate", year).unwrap();
            assert_eq!(r[0], home, "own units keep the region's rate");
            assert_eq!(
                r[3], home,
                "an owner without a series keeps the region's rate"
            );
            assert_eq!(
                r[4], home,
                "a unit without an owner keeps the region's rate"
            );
            let de = p
                .series_at("supply.connection_rate_by_owner.DEU", year)
                .unwrap();
            assert_eq!(r[1], de.clamp(0.0, 1.0));
            assert!(r.iter().all(|v| (0.0..=1.0).contains(v)));
        }
        // Verified values at their nodes: Bavaria 1969 (89.3 %), Czechia 2000 (87.1 %).
        let r = connection_rates(&p, &owners, 1969.0).unwrap();
        assert!((r[1] - 0.893).abs() < 1e-12, "{}", r[1]);
        let r = connection_rates(&p, &owners, 2000.0).unwrap();
        assert!((r[2] - 0.871).abs() < 1e-12, "{}", r[2]);
        // Bavaria was far better connected than Austria in 1951.
        let r = connection_rates(&p, &owners, 1951.0).unwrap();
        assert!(r[1] > r[0] + 0.2);
    }

    #[test]
    fn unit_zones_sum_the_people_of_every_unit_by_zone() {
        let labels = [0, 0, 1, 1, usize::MAX];
        let zone = [0, 1, 1, usize::MAX, 0];
        let cells = [10.0, 5.0, 2.0, 3.0, 7.0];
        let text = unit_zones_csv(&labels, &zone, &cells, 2, &[10101, 9162000], &["", "DEU"]);
        assert_eq!(
            text,
            "unit,zone,country,persons\n0,10101,,10.0\n0,9162000,DEU,5.0\n1,9162000,DEU,2.0\n1,0,none,3.0\n"
        );
    }

    #[test]
    fn owners_are_read_by_unit() {
        let dir = std::env::temp_dir().join(format!("upstream-owners-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_str().unwrap();
        assert_eq!(read_owners(d, 2).unwrap(), vec![String::new(); 2]);
        std::fs::write(
            dir.join("owners.csv"),
            "unit,owner,neighbour\n1,DEU,germany\n0,AUT,\n",
        )
        .unwrap();
        assert_eq!(read_owners(d, 3).unwrap(), vec!["AUT", "DEU", ""]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_parameter_names_status_and_source() {
        fn walk(v: &Value, path: &str, bad: &mut Vec<String>) {
            match v {
                Value::Table(t) => {
                    if t.contains_key("value") || t.contains_key("year") {
                        let ok = ["verified", "derived", "estimated"]
                            .contains(&t.get("status").and_then(Value::as_str).unwrap_or(""));
                        if !ok || !t.get("source").is_some_and(Value::is_str) {
                            bad.push(path.to_string());
                        }
                    }
                    for (k, x) in t {
                        walk(x, &format!("{path}.{k}"), bad);
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, path, bad)),
                _ => {}
            }
        }
        let mut bad = Vec::new();
        walk(&Value::Table(table().0), "", &mut bad);
        assert!(bad.is_empty(), "entries without status or source: {bad:?}");
    }
}
