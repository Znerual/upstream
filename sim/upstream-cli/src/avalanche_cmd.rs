//! `upstream-cli avalanche build <inputs> <out> --region <regions/x> --common <regions/common> --wind <era5land-raw>`: the tables of the
//! avalanche model for the folder `avalanche/` of a package (`docs/modules/avalanche.md`). `inputs` is written by
//! `pipeline/avalanche_tables.py`.
//! `avalanche links` writes `link_release.csv` for the points of the transport links in `inputs`, `avalanche extremes` the return periods of the
//! snowfall of the units from the weather record of the package into `release_units.csv` and `event_units.csv`; both need the tables of `build` in `out`. `--wind` is the folder of the hourly reanalysis of the region (`pipeline/export_era5land.py`).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

use upstream_sim::avalanche::events::Events;
use upstream_sim::avalanche::release::{Gumbel, Release};
use upstream_sim::avalanche::terrain::{self, CrestWind, LinkPoint, Rasters, Reach, Rules};
use upstream_sim::avalanche::{
    Avalanches, DayOf, Params, RegionParams, SECTORS, Tables, WEATHER, Weather,
};

use crate::Options;

const USAGE: &str = "avalanche build <inputs> <out> --region DIR --common DIR --wind DIR
avalanche links <inputs> <out> --common DIR
avalanche extremes <package> <out> --region DIR --common DIR";
/// Variables per hour in the node files, and the place of the eastward and northward wind.
const NODE: usize = 7;
const WIND: [usize; 2] = [4, 5];

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn table(file: &Path, key: &str) -> Result<toml::Value, String> {
    let doc: toml::Table = text(file)?
        .parse()
        .map_err(|e| format!("{}: {e}", file.display()))?;
    doc.get(key)
        .cloned()
        .ok_or(format!("{}: no [{key}]", file.display()))
}

fn json(path: &Path) -> Result<serde_json::Value, String> {
    serde_json::from_str(&text(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Month of every day from the first of January of `year`, `day` days later on.
fn months(year: i32, day: usize) -> impl Iterator<Item = u32> {
    let leap = |y: i32| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    (year..)
        .flat_map(move |y| {
            let february = 28 + usize::from(leap(y));
            [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
                .into_iter()
                .zip(1..)
                .flat_map(|(n, m)| std::iter::repeat_n(m, n))
        })
        .skip(day)
}

/// Winter wind components of a node, hour by hour.
fn node_wind(path: &Path, winter: &[bool]) -> Result<Vec<(f64, f64)>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() != winter.len() * 24 * NODE * 4 {
        return Err(format!("{}: {} bytes", path.display(), bytes.len()));
    }
    let at = |hour: usize, k: usize| {
        let b = 4 * (hour * NODE + k);
        f64::from(f32::from_le_bytes([
            bytes[b],
            bytes[b + 1],
            bytes[b + 2],
            bytes[b + 3],
        ]))
    };
    Ok((0..winter.len() * 24)
        .filter(|h| winter[h / 24])
        .map(|h| (at(h, WIND[0]), at(h, WIND[1])))
        .collect())
}

/// Wind rose of every unit from the nearest node of the reanalysis.
fn roses(
    folder: &Path,
    points: &str,
    months_of_winter: &[u32],
    factor: f64,
) -> Result<String, String> {
    let header = json(&folder.join("era5land.json"))?;
    let bad = || {
        format!(
            "{}/era5land.json: nodes, hours or first_hour_utc",
            folder.display()
        )
    };
    let nodes: Vec<(f64, f64)> = header["nodes"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|n| Some((n["latitude"].as_f64()?, n["longitude"].as_f64()?)))
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    let hours = header["hours"].as_u64().ok_or_else(bad)? as usize;
    let first = header["first_hour_utc"].as_str().ok_or_else(bad)?;
    let date: Vec<usize> = first
        .get(..10)
        .ok_or_else(bad)?
        .split('-')
        .map(|p| p.parse().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    if date.len() != 3 || date[1] != 1 || !first.ends_with("T00") || date[2] == 0 {
        return Err(format!(
            "{}: the hours must start in January at 00 UTC",
            bad()
        ));
    }
    let winter: Vec<bool> = months(date[0] as i32, date[2] - 1)
        .take(hours / 24)
        .map(|m| months_of_winter.contains(&m))
        .collect();
    let mut known: Vec<Option<[f64; SECTORS]>> = vec![None; nodes.len()];
    let mut out = format!("{}\n", Tables::ROSE);
    for line in points.lines().skip(1) {
        let v: Vec<f64> = line
            .split(',')
            .map(|x| x.parse().map_err(|_| format!("unit_points.csv: {line}")))
            .collect::<Result<_, _>>()?;
        let [unit, lat, lon] = v[..] else {
            return Err(format!("unit_points.csv: {line}"));
        };
        let distance =
            |n: &(f64, f64)| (n.0 - lat).powi(2) + ((n.1 - lon) * lat.to_radians().cos()).powi(2);
        let near = (0..nodes.len())
            .min_by(|a, b| distance(&nodes[*a]).total_cmp(&distance(&nodes[*b])))
            .ok_or_else(bad)?;
        let rose = match known[near] {
            Some(r) => r,
            None => {
                let wind = node_wind(&folder.join(format!("node_{near}.bin")), &winter)?;
                *known[near].insert(terrain::rose(wind.into_iter(), factor))
            }
        };
        out.push_str(&format!("{unit}"));
        rose.iter().for_each(|s| out.push_str(&format!(",{s:.4}")));
        out.push('\n');
    }
    Ok(out)
}

pub fn run(step: &str, rest: &[String]) -> Result<(), String> {
    let [inputs, out, options @ ..] = rest else {
        return Err(USAGE.into());
    };
    let o = Options::parse(options)?;
    match step {
        "build" => build(inputs, out, &o),
        "links" => links(inputs, out, &o),
        "extremes" => extremes(inputs, out, &o),
        _ => Err(USAGE.into()),
    }
}

fn build(inputs: &str, out: &str, o: &Options) -> Result<(), String> {
    let option = |name: &str| o.0.get(name).ok_or(format!("{USAGE}: --{name} is missing"));
    let common = Path::new(option("common")?).join("avalanche.toml");
    let region = Path::new(option("region")?).join("avalanche.toml");
    let fail = |e: toml::de::Error| format!("avalanche.toml: {e}");
    let rules: Rules = table(&common, "terrain")?.try_into().map_err(fail)?;
    let params: Params = table(&common, "snow")?.try_into().map_err(fail)?;
    let crest: CrestWind = table(&region, "crest_wind")?.try_into().map_err(fail)?;
    let inputs = Path::new(inputs);
    let grids = Grids::read(inputs)?;
    let rasters = grids.rasters();
    let [cells, region_cells, path_cells] = terrain::tables(&rasters, &rules, &crest)?;
    let points = text(&inputs.join("unit_points.csv"))?;
    // The threshold is not applied to the rose: the factor only scales all shares alike.
    let rose = roses(
        Path::new(option("wind")?),
        &points,
        &params.months,
        crest.a.exp(),
    )?;
    // Regions without release terrain have no danger level: they are left out and the others numbered again.
    let (region_names, region_cells) = compact(&text(&inputs.join("regions.csv"))?, &region_cells)?;
    let tables = Tables::parse(
        [&cells, &region_names, &region_cells, &rose],
        points.lines().count() - 1,
    )?;
    let out = Path::new(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let files = Tables::FILES
        .into_iter()
        .zip([cells, region_names, region_cells, rose]);
    for (name, content) in files.chain([
        ("paths.csv", text(&inputs.join("paths.csv"))?),
        ("path_cells.csv", path_cells),
    ]) {
        let p = out.join(name);
        write(&p, &content)?;
    }
    let area: f64 = tables.cells.iter().flat_map(|c| c.release_km2).sum();
    println!(
        "avalanche: {} cells with {area:.0} km2 of release terrain, {} regions",
        tables.cells.len(),
        tables.regions.len()
    );
    Ok(())
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}

/// The rasters that `pipeline/avalanche_tables.py` wrote.
struct Grids {
    rows: usize,
    cols: usize,
    cell_m: f64,
    height: Vec<f32>,
    units: Vec<u16>,
    regions: Vec<u16>,
    paths: Vec<u16>,
}

impl Grids {
    fn read(inputs: &Path) -> Result<Self, String> {
        let grid = json(&inputs.join("grid.json"))?;
        let size = |k: &str| grid[k].as_f64().ok_or(format!("grid.json: {k}"));
        let raw = |name: &str| std::fs::read(inputs.join(name)).map_err(|e| format!("{name}: {e}"));
        let u16s = |name: &str| -> Result<Vec<u16>, String> {
            let bytes = raw(name)?;
            Ok(bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect())
        };
        Ok(Self {
            rows: size("rows")? as usize,
            cols: size("cols")? as usize,
            cell_m: size("cell_m")?,
            height: f32s(&raw("dem.f32")?),
            units: u16s("units.u16")?,
            regions: u16s("regions.u16")?,
            paths: u16s("paths.u16")?,
        })
    }

    fn rasters(&self) -> Rasters<'_> {
        Rasters {
            rows: self.rows,
            cols: self.cols,
            cell_m: self.cell_m,
            height_m: &self.height,
            units: &self.units,
            regions: &self.regions,
            paths: &self.paths,
        }
    }
}

fn f32s(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// Terrain above the transport links from which avalanches reach them.
fn links(inputs: &str, out: &str, o: &Options) -> Result<(), String> {
    let common = Path::new(o.0.get("common").ok_or(USAGE)?).join("avalanche.toml");
    let fail = |e: toml::de::Error| format!("avalanche.toml: {e}");
    let rules: Rules = table(&common, "terrain")?.try_into().map_err(fail)?;
    let reach: Reach = table(&common, "reach")?.try_into().map_err(fail)?;
    let inputs = Path::new(inputs);
    let grids = Grids::read(inputs)?;
    let (mut ids, mut points): (Vec<String>, Vec<LinkPoint>) = (Vec::new(), Vec::new());
    for line in text(&inputs.join("link_points.csv"))?.lines().skip(1) {
        let v: Vec<&str> = line.split(',').collect();
        let cell = |k: usize| v.get(k).and_then(|x| x.parse::<usize>().ok());
        let (Some(row), Some(col)) = (cell(1), cell(2)) else {
            return Err(format!("link_points.csv: {line}"));
        };
        if row >= grids.rows || col >= grids.cols {
            return Err(format!("link_points.csv: {line}"));
        }
        let link = ids.iter().position(|i| i == v[0]).unwrap_or_else(|| {
            ids.push(v[0].to_string());
            ids.len() - 1
        });
        points.push((link, row, col));
    }
    let paths = text(&inputs.join("paths.csv"))?;
    let built = paths.lines().skip(1).filter(|l| l.ends_with(",1"));
    let built: Vec<u16> = built
        .filter_map(|l| l.split(',').next()?.parse().ok())
        .collect();
    let content = terrain::link_release(&grids.rasters(), &rules, &reach, &ids, &points, &built);
    let reached: BTreeSet<&str> = content
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').next())
        .collect();
    println!(
        "avalanche: {} of {} links are reached, {} built paths left out",
        reached.len(),
        ids.len(),
        built.len()
    );
    write(&Path::new(out).join(Release::FILES[1]), &content)
}

/// Return periods of the snowfall sums of every unit from the weather record of the package.
fn extremes(package: &str, out: &str, o: &Options) -> Result<(), String> {
    let option = |name: &str| o.0.get(name).ok_or(format!("{USAGE}: --{name} is missing"));
    let common = Path::new(option("common")?).join("avalanche.toml");
    let region = Path::new(option("region")?).join("avalanche.toml");
    let fail = |e: toml::de::Error| format!("avalanche.toml: {e}");
    let params: Params = table(&common, "snow")?.try_into().map_err(fail)?;
    let own: RegionParams = table(&region, "region")?.try_into().map_err(fail)?;
    let (package, out) = (Path::new(package), Path::new(out));
    let column = |file: &str, name: &str| -> Result<Vec<f64>, String> {
        let t = text(&package.join(file))?;
        let bad = || format!("{file}: {name}");
        let at = t
            .lines()
            .next()
            .and_then(|h| h.split(',').position(|c| c == name))
            .ok_or_else(bad)?;
        t.lines()
            .skip(1)
            .map(|l| {
                l.split(',')
                    .nth(at)
                    .and_then(|x| x.parse().ok())
                    .ok_or_else(bad)
            })
            .collect()
    };
    let height = column("units.csv", "mean_elevation_m")?;
    let correction = column("climate/land_params.csv", "snow_correction")?;
    let units: Vec<(f64, f64)> = height.into_iter().zip(correction).collect();
    let texts = Tables::FILES.map(|f| text(&out.join(f)));
    let [a, b, c, d] = texts;
    let tables = Tables::parse([&a?, &b?, &c?, &d?], units.len())?;
    let months = params.months.clone();
    // The latitude does not change the snowfall.
    let mut model = Avalanches::new(params, own, tables, units.clone(), 47.0, 0)?;
    let days: Vec<DayOf> = text(&package.join("dates.txt"))?
        .lines()
        .map(date)
        .collect::<Result<_, _>>()?;
    let bytes =
        std::fs::read(package.join("forcing.f32")).map_err(|e| format!("forcing.f32: {e}"))?;
    let forcing = f32s(&bytes);
    drop(bytes);
    let n = units.len() * WEATHER;
    if forcing.len() != days.len() * n {
        return Err("forcing.f32 does not match dates.txt and units.csv".into());
    }
    let weather: Vec<Weather> = forcing
        .chunks(n)
        .map(|values| Weather { values, wind: None })
        .collect();
    // Release terrain and warning region of the units.
    let mut km2 = vec![0.0; units.len()];
    model
        .cells()
        .iter()
        .for_each(|c| km2[c.unit] += c.release_km2.iter().sum::<f64>());
    let cells: Vec<(usize, f64)> = model
        .cells()
        .iter()
        .map(|c| (c.unit, c.release_km2.iter().sum::<f64>() / km2[c.unit]))
        .collect();
    let mut shares: BTreeMap<(usize, String), f64> = BTreeMap::new();
    for line in text(&out.join(Tables::FILES[2]))?.lines().skip(1) {
        let v: Vec<f64> = line.split(',').filter_map(|x| x.parse().ok()).collect();
        let [region, unit, _, area] = v[..] else {
            return Err(format!("{}: {line}", Tables::FILES[2]));
        };
        // Regions of the first two levels, "AT-07-14" of "AT-07-14-05".
        let id = &model.regions()[region as usize].id;
        let name = id.split('-').take(3).collect::<Vec<_>>().join("-");
        *shares.entry((unit as usize, name)).or_default() += area;
    }
    let mut group = vec![("none".to_string(), 0.0); units.len()];
    for ((unit, name), area) in shares {
        if area > group[unit].1 {
            group[unit] = (name, area);
        }
    }
    let mut daily: Vec<Vec<f64>> = Vec::with_capacity(days.len());
    model.run(&days, &weather, |_, day| {
        let mut snow = vec![0.0; units.len()];
        for (c, (unit, share)) in day.cells.iter().zip(&cells) {
            snow[*unit] += share * c.new_snow;
        }
        daily.push(snow);
    });
    let part = usize::from(days.first().is_some_and(|d| d.month < 9));
    let mut release = format!("{}\n", Release::UNITS);
    let mut events = format!("{}\n", Events::UNITS);
    for u in (0..units.len()).filter(|u| km2[*u] > 0.0) {
        let sums = [3, 15, 30].map(|length| {
            let mut largest: BTreeMap<i32, f64> = BTreeMap::new();
            for (k, day) in days
                .iter()
                .enumerate()
                .filter(|(_, d)| months.contains(&d.month))
            {
                let sum: f64 = daily[(k + 1).saturating_sub(length)..=k]
                    .iter()
                    .map(|s| s[u])
                    .sum();
                let of_winter = largest
                    .entry(day.year + i32::from(day.month >= 9))
                    .or_default();
                *of_winter = of_winter.max(sum);
            }
            // The last autumn of the record is no winter.
            if days.last().is_some_and(|d| d.month >= 9) {
                largest.pop_last();
            }
            let all: Vec<f64> = largest.into_values().collect();
            // The law of the events was fitted without a first winter that the record holds only in part.
            [&all[part..], &all[..]].map(|maxima| {
                let g = Gumbel::fit(maxima);
                format!(",{:.2},{:.3}", g.location, g.scale)
            })
        });
        let start = format!("{u},{}", group[u].0);
        let row = |which: usize, from: usize| {
            let sums: String = sums[from..].iter().map(|s| s[which].as_str()).collect();
            format!("{start}{sums}\n")
        };
        events.push_str(&row(0, 0));
        // Its law has no sum of three days.
        release.push_str(&row(1, 1));
    }
    write(&out.join(Events::FILE), &events)?;
    write(&out.join(Release::FILES[0]), &release)
}

/// `YYYY-MM-DD`.
fn date(line: &str) -> Result<DayOf, String> {
    let bad = || format!("dates.txt: {line}");
    let v: Vec<u32> = line
        .split('-')
        .map(|x| x.parse().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    let [year, month, day] = v[..] else {
        return Err(bad());
    };
    let before = months(year as i32, 0)
        .take(366)
        .take_while(|m| *m < month)
        .count() as u32;
    Ok(DayOf {
        year: year as i32,
        month,
        day_of_year: before + day,
    })
}

/// Drops the regions that no row of `cells` names.
fn compact(names: &str, cells: &str) -> Result<(String, String), String> {
    let of = |line: &str| {
        line.split_once(',')
            .map(|(k, rest)| (k.to_string(), rest.to_string()))
    };
    let rows: Vec<(String, String)> = cells.lines().skip(1).filter_map(of).collect();
    let (mut out, mut links) = (
        format!("{}\n", Tables::REGIONS),
        format!("{}\n", Tables::REGION_CELLS),
    );
    let mut next = 0;
    for (old, id) in names.lines().skip(1).filter_map(of) {
        let mut own = rows.iter().filter(|r| r.0 == old).peekable();
        if own.peek().is_none() {
            continue;
        }
        out.push_str(&format!("{next},{id}\n"));
        own.for_each(|r| links.push_str(&format!("{next},{}\n", r.1)));
        next += 1;
    }
    Ok((out, links))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_follow_the_calendar() {
        let m: Vec<u32> = months(1951, 1).take(364 + 366).collect();
        assert_eq!((m[29], m[30], m[363], m[364]), (1, 2, 12, 1));
        // 29 February 1952.
        assert_eq!((m[364 + 59], m[364 + 60]), (2, 3));
    }

    #[test]
    fn regions_without_terrain_are_left_out() {
        let (names, cells) =
            compact("region,id\n0,A\n1,B\n", "region,unit,band,km2\n1,5,2,3.0\n").unwrap();
        assert_eq!(
            (names.as_str(), cells.as_str()),
            ("region,id\n0,B\n", "region,unit,band,km2\n0,5,2,3.0\n")
        );
    }
}
