//! Command-line support for hydropower plants.
//!
//! - `upstream-cli hydropower <grid_prefix> --units DIR --candidates CSV --defaults FILE[,FILE]
//!   --out CSV [--radius CELLS]` (default radius from `[snapping] radius_m`): snaps the candidates of `pipeline/hydropower_candidates.py` to
//!   the river network of `DIR` and writes the region table of plants
//!   (`upstream_sim::hydropower::Plant`): the unit, the share of the unit's outflow at the plant
//!   (upstream area at the plant over the upstream area at the unit outlet) and the design values
//!   of the sources. A run-of-river plant with a head or design flow is put on the cell whose
//!   upstream area best matches the area that carries its design flow; the others on the cell
//!   with the largest upstream area within the radius (the river they stand on). With
//!   `--waterbodies TABLE` storage and pumped-storage plants are linked to the largest reservoir
//!   on their unit or a few reaches upstream ([`link_reservoirs`], `[link]` of the defaults);
//!   `--schemes TABLE [--diversions TABLE]` links the plants of the region's scheme table by their
//!   published layout ([`apply_schemes`]).
//! - [`Recorder`]: the daily outflow of the plants' units in a country run (`upstream-cli country
//!   run --hydropower TABLE`), and after the run the plants stepped over the record with the
//!   mean and low flows of the run (`upstream_sim::hydropower::Fleet`): national generation per
//!   year and kind, and the mean annual generation per plant against the reported value.

use std::{collections::BTreeMap, fs};

use upstream_sim::hydropower::{
    Fleet, Operation, Plant, PlantDefaults, PlantKind, ResidualRule, SmallHydro,
};
use upstream_sim::terrain;

use crate::{Options, RawGrid};

fn defaults_from(paths: &str) -> Result<PlantDefaults, String> {
    let layers: Vec<String> = paths
        .split(',')
        .map(|p| fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
        .collect::<Result<_, _>>()?;
    PlantDefaults::from_layers(&layers.iter().map(String::as_str).collect::<Vec<_>>())
}

fn csv_rows(text: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<&str> = lines.next().ok_or("empty table")?.split(',').collect();
    lines
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            if f.len() != header.len() {
                return Err(format!(
                    "row has {} fields, expected {}: {l}",
                    f.len(),
                    header.len()
                ));
            }
            Ok(header
                .iter()
                .zip(f)
                .map(|(h, v)| (h.trim().to_string(), v.trim().to_string()))
                .collect())
        })
        .collect()
}

fn num(row: &BTreeMap<String, String>, key: &str) -> Option<f64> {
    row.get(key)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

/// `upstream-cli hydropower`: candidate table to region table.
pub fn run(prefix: &str, rest: &[String]) -> Result<(), String> {
    let options = Options::parse(rest)?;
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("hydropower needs --{k}"))
    };
    let (units_dir, candidates, defaults_path, out) = (
        need("units")?,
        need("candidates")?,
        need("defaults")?,
        need("out")?,
    );
    let d = defaults_from(&defaults_path)?;
    let layers: Vec<String> = defaults_path
        .split(',')
        .map(|p| fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
        .collect::<Result<_, _>>()?;
    let table = upstream_sim::waterbodies::Defaults::from_layers(
        &layers.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    let raw = RawGrid::read(prefix)?;
    let cell_m = raw.cell_size();
    let cells = |m: f64| ((m / cell_m).round() as usize).max(1);
    let radius: usize = options.get("radius", cells(table.number("snapping.radius_m")?))?;
    let wide_radius = cells(table.number("snapping.target_radius_m")?);
    let specific_runoff = table.number("snapping.specific_runoff_m3s_km2")?;
    let max_ratio = table.number("snapping.max_area_ratio")?;
    let dem = raw.f32_grid()?;
    let cell_km2 = raw.cell_size().powi(2) / 1e6;
    let filled = terrain::fill_depressions(&dem);
    let dirs = terrain::flow_directions(&filled);
    let acc = terrain::accumulation(&dirs);
    let label: Vec<usize> = crate::forcing_cmd::read_u32_index(&format!("{units_dir}/labels.bin"))?
        .into_iter()
        .map(|l| l.unwrap_or(usize::MAX))
        .collect();
    if label.len() != acc.data.len() {
        return Err("unit labels do not match the grid".into());
    }
    let units = csv_rows(
        &fs::read_to_string(format!("{units_dir}/units.csv"))
            .map_err(|e| format!("{units_dir}/units.csv: {e}"))?,
    )?;
    let outlet_acc: Vec<f64> = units
        .iter()
        .map(|u| {
            let r = num(u, "outlet_row").unwrap_or(0.0) as usize;
            let c = num(u, "outlet_col").unwrap_or(0.0) as usize;
            acc.data[acc.index(r.min(acc.rows - 1), c.min(acc.cols - 1))]
        })
        .collect();
    let downstream: Vec<Option<usize>> = units
        .iter()
        .map(|u| {
            num(u, "downstream")
                .filter(|d| *d >= 0.0)
                .map(|d| d as usize)
        })
        .collect();
    let cands =
        csv_rows(&fs::read_to_string(&candidates).map_err(|e| format!("{candidates}: {e}"))?)?;
    let mut plants = Vec::new();
    let mut named_reservoirs: Vec<Option<String>> = Vec::new();
    let mut outside = 0;
    for c in &cands {
        let (Some(row), Some(col)) = (num(c, "row"), num(c, "col")) else {
            outside += 1;
            continue;
        };
        let (row, col) = (row as usize, col as usize);
        if row >= acc.rows || col >= acc.cols {
            outside += 1;
            continue;
        }
        // With a head or design flow from the sources, the plant is put on the cell within the
        // wide radius whose upstream area best matches the area that carries its design flow
        // (`Q_d = P / (rho g H eta)`, mean flow `Q_d / design factor`, area `mean / specific
        // runoff`); without, on the river cell with the largest upstream area within the radius.
        let kind = PlantKind::parse(c.get("kind").map_or("run_of_river", String::as_str))?;
        let head = num(c, "head_m").filter(|h| *h > 0.0);
        let capacity = num(c, "capacity_mw").ok_or(format!("{}: no capacity", c["id"]))?;
        let design = num(c, "design_flow_m3s").filter(|q| *q > 0.0).or_else(|| {
            head.map(|h| {
                upstream_sim::hydropower::flow_for_power_m3s(capacity, h, d.efficiency_run_of_river)
            })
        });
        let target_km2 = (kind == PlantKind::RunOfRiver)
            .then_some(design)
            .flatten()
            .map(|q| q / d.design_factor_run_of_river / specific_runoff);
        let best: Option<(f64, usize)> = match target_km2 {
            Some(t) => upstream_sim::waterbodies::snap_to_unit(
                &acc,
                &label,
                row,
                col,
                wide_radius,
                t / cell_km2,
            )
            .map(|(i, _)| (acc.data[i], i)),
            None => {
                let mut best: Option<(f64, usize)> = None;
                for r in row.saturating_sub(radius)..=(row + radius).min(acc.rows - 1) {
                    for k in col.saturating_sub(radius)..=(col + radius).min(acc.cols - 1) {
                        let i = acc.index(r, k);
                        if label[i] == usize::MAX {
                            continue;
                        }
                        if best.is_none_or(|(a, _)| acc.data[i] > a) {
                            best = Some((acc.data[i], i));
                        }
                    }
                }
                best
            }
        };
        let Some((cells, cell)) = best else {
            outside += 1;
            continue;
        };
        // A plant whose river is not in this network (a catchment model holds only part of the
        // rivers): the best match carries far less or far more water than the design flow needs.
        if let Some(t) = target_km2 {
            let ratio = cells * cell_km2 / t.max(1e-9);
            if !(1.0 / max_ratio..=max_ratio).contains(&ratio) {
                println!(
                    "  skipped {} {}: its design flow needs about {t:.0} km2, the best river cell holds {:.0} km2",
                    c["id"],
                    c["name"],
                    cells * cell_km2
                );
                outside += 1;
                continue;
            }
        }
        // A plant on a tributary inside a larger unit (near the tributary's mouth) reads the
        // outflow of the tributary's own unit, scaled up by the area between: the unit draining
        // into this one whose outlet holds the most of the plant's upstream area (at least half).
        let mut unit = label[cell];
        let mut share = (cells / outlet_acc[unit].max(1.0)).clamp(0.0, 1.0);
        if share < 0.5 {
            let feeder = (0..units.len())
                .filter(|&v| downstream[v] == Some(unit) && outlet_acc[v] <= cells * 1.001)
                .max_by(|&a, &b| outlet_acc[a].total_cmp(&outlet_acc[b]));
            if let Some(v) = feeder.filter(|&v| outlet_acc[v] >= 0.5 * cells) {
                unit = v;
                share = cells / outlet_acc[v].max(1.0);
            }
        }
        let diversion = match c.get("diversion").map(String::as_str) {
            Some("1") => true,
            Some("0") => false,
            _ => kind.stores() || head.is_some_and(|h| h >= d.diversion_head_m),
        };
        let p = Plant {
            id: c["id"].clone(),
            name: c["name"].clone(),
            kind,
            river: c.get("river").cloned().unwrap_or_default(),
            source: c.get("source").cloned().unwrap_or_default(),
            unit,
            inflow_share: share,
            year: num(c, "year").map(|y| y as i32),
            capacity_mw: capacity,
            head_m: head,
            design_flow_m3s: num(c, "design_flow_m3s").filter(|q| *q > 0.0),
            efficiency: None,
            diversion,
            waterbody: false,
            storage_m3: num(c, "storage_m3").unwrap_or(0.0),
            pump_mw: num(c, "pump_mw").unwrap_or(0.0),
            storage_mwh: num(c, "storage_mwh").unwrap_or(0.0),
            reported_gwh: num(c, "reported_gwh"),
            full_load_hours: None,
            national_share: num(c, "share").unwrap_or(1.0),
            intake_unit: None,
            catchment_km2: None,
        };
        let (r, k) = acc.row_col(cell);
        let snap_m = (r as f64 - row as f64).hypot(k as f64 - col as f64) * raw.cell_size();
        println!(
            "  {} {} ({}): unit {unit}, {:.0} km2 at the plant ({:.0} % of the unit's outflow), snapped {snap_m:.0} m",
            p.id,
            p.name,
            p.kind.name(),
            cells * cell_km2,
            100.0 * share
        );
        plants.push(p);
        named_reservoirs.push(c.get("reservoir").filter(|v| !v.is_empty()).cloned());
    }
    let mut records = Vec::new();
    if let Some(table) = options.0.get("waterbodies") {
        records = upstream_sim::waterbodies::Record::parse_table(
            &fs::read_to_string(table).map_err(|e| format!("{table}: {e}"))?,
        )?;
        link_reservoirs(
            &mut plants,
            named_reservoirs,
            &records,
            &downstream,
            &table_defaults(&layers)?,
        );
    }
    if let Some(table) = options.0.get("schemes") {
        let rows = csv_rows(&fs::read_to_string(table).map_err(|e| format!("{table}: {e}"))?)?;
        let outlet_km2: Vec<f64> = units
            .iter()
            .map(|u| num(u, "upstream_km2").unwrap_or(0.0))
            .collect();
        // The unit of an intake point: the river cell of largest upstream area within the radius.
        let intake_unit = |row: usize, col: usize| -> Option<usize> {
            let mut best: Option<(f64, usize)> = None;
            for r in row.saturating_sub(radius)..=(row + radius).min(acc.rows - 1) {
                for k in col.saturating_sub(radius)..=(col + radius).min(acc.cols - 1) {
                    let i = acc.index(r, k);
                    if label[i] != usize::MAX && best.is_none_or(|(a, _)| acc.data[i] > a) {
                        best = Some((acc.data[i], i));
                    }
                }
            }
            best.map(|(_, i)| label[i])
        };
        // Catchment brought into a unit by the transfer tunnels of the region (`--diversions`): the
        // unit's outflow carries it, so a published scheme catchment is a share of the unit's
        // outlet area plus that. The outlet area already holds a source upstream of the unit.
        let above = |from: usize, to: usize| {
            std::iter::successors(Some(from), |&u| downstream[u])
                .take(units.len())
                .any(|u| u == to)
        };
        let mut diverted_km2 = vec![0.0; units.len()];
        if let Some(path) = options.0.get("diversions") {
            let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            for d in upstream_sim::diversion::Diversion::parse_table(&text, units.len())? {
                if !above(d.from, d.to) {
                    diverted_km2[d.to] += d.share * outlet_km2[d.from];
                }
            }
        }
        let area_km2: Vec<f64> = outlet_km2
            .iter()
            .zip(&diverted_km2)
            .map(|(a, d)| a + d)
            .collect();
        apply_schemes(&mut plants, &rows, &records, &area_km2, &intake_unit);
    }
    let mut text = format!("{}\n", Plant::header());
    for p in &plants {
        text.push_str(&p.to_csv());
        text.push('\n');
    }
    if let Some(parent) = std::path::Path::new(&out).parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
    println!(
        "{} candidates, {} plants on the network ({outside} outside); table in {out}",
        cands.len(),
        plants.len()
    );
    Ok(())
}

/// Rules of linking storage plants to reservoirs (`[link]` of `hydropower.toml`).
struct LinkRules {
    max_steps: usize,
    min_volume_m3: f64,
    purposes: Vec<String>,
}

fn table_defaults(layers: &[String]) -> Result<LinkRules, String> {
    let d = upstream_sim::waterbodies::Defaults::from_layers(
        &layers.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    let purposes = match d.value("link.purposes")? {
        toml::Value::Array(a) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => return Err("link.purposes must be a list of purposes".into()),
    };
    Ok(LinkRules {
        max_steps: d.number("link.max_steps")? as usize,
        min_volume_m3: d.number("link.min_volume_m3")?,
        purposes,
    })
}

/// Links every storage and pumped-storage plant to the reservoir the national table names (`named`,
/// a water-body id or `none`), else to the largest seasonal reservoir (of the purposes and size of
/// the rules) on its own unit or on a unit at most `max_steps` reaches upstream: the plant then
/// turbines that reservoir's outflow (`Plant::waterbody`, `Plant::intake_unit`; the volume of the
/// full-load hours), and the
/// reservoir's operating rule of the water-body table decides the release. Plants without such a
/// reservoir keep their own store.
fn link_reservoirs(
    plants: &mut [Plant],
    named: Vec<Option<String>>,
    records: &[upstream_sim::waterbodies::Record],
    downstream: &[Option<usize>],

    rules: &LinkRules,
) {
    // Reach steps from every unit down to each of its downstream units.
    let steps_down = |from: usize, to: usize| -> Option<usize> {
        let (mut u, mut k) = (from, 0);
        loop {
            if u == to {
                return Some(k);
            }
            if k >= rules.max_steps {
                return None;
            }
            u = downstream.get(u).copied().flatten()?;
            k += 1;
        }
    };
    // The plant turbines the regulated outflow of the reservoir's unit; the volume follows the
    // full-load hours (`Plant::resolve`), because a 10 km unit holds more than the reservoir's own
    // catchment and the tunnels of the scheme are not resolved.
    let link = |p: &mut Plant, r: &upstream_sim::waterbodies::Record| {
        p.waterbody = true;
        p.intake_unit = (r.unit != p.unit).then_some(r.unit);
        p.inflow_share = 1.0;
        p.storage_m3 = 0.0;
    };
    // A reservoir run as run of river (its rule curve holds the level all year) stores no
    // season: it is the head pond of a barrage, not the store of a storage plant.
    let seasonal = |r: &upstream_sim::waterbodies::Record| {
        let lo = r.rule_curve.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = r
            .rule_curve
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        hi - lo > 1e-6 || hi < 0.95
    };
    for (p, named) in plants.iter_mut().zip(named) {
        if !p.kind.stores() {
            continue;
        }
        // The national table names the reservoir (its id) or "none".
        if let Some(id) = named.as_deref() {
            if let Some(r) = records.iter().find(|r| r.id == id && !r.dropped) {
                println!(
                    "  linked {} {} to the reservoir {} {} (unit {}, {:.0} Mm3; national table)",
                    p.id,
                    p.name,
                    r.id,
                    r.name,
                    r.unit,
                    r.volume_m3 / 1e6
                );
                link(p, r);
            } else if id != "none" {
                println!(
                    "  {} {}: reservoir {id} of the national table is not in the network",
                    p.id, p.name
                );
            }
            continue;
        }
        let best = records
            .iter()
            .filter(|r| {
                r.kind == upstream_sim::waterbodies::Kind::Reservoir
                    && !r.dropped
                    && seasonal(r)
                    && r.volume_m3 >= rules.min_volume_m3
                    && rules.purposes.contains(&r.purpose)
                    && steps_down(r.unit, p.unit).is_some()
            })
            .max_by(|a, b| a.volume_m3.total_cmp(&b.volume_m3));
        if let Some(r) = best {
            println!(
                "  linked {} {} to the reservoir {} {} (unit {}, {:.0} Mm3)",
                p.id,
                p.name,
                r.id,
                r.name,
                r.unit,
                r.volume_m3 / 1e6
            );
            link(p, r);
        }
    }
    // Pump-turbines beside a larger plant on the same reservoir work the same water in parallel:
    // the natural inflow is turbined once, by the largest plant (and by storage stages in a
    // cascade); a smaller pumped-storage plant on the reservoir counts only its pumping, which the
    // energy system handles.
    let linked: Vec<(usize, usize, f64, bool)> = plants
        .iter()
        .enumerate()
        .filter(|(_, p)| p.waterbody)
        .map(|(i, p)| {
            (
                i,
                p.intake(),
                p.capacity_mw,
                p.kind == PlantKind::PumpedStorage,
            )
        })
        .collect();
    for &(i, intake, cap, pumped) in &linked {
        let larger = linked
            .iter()
            .any(|&(j, u, c, _)| j != i && u == intake && (c > cap || (c == cap && j < i)));
        if pumped && larger {
            println!(
                "  {} {}: pump-turbine beside a larger plant on its reservoir, no natural inflow",
                plants[i].id, plants[i].name
            );
            plants[i].inflow_share = 0.0;
        }
    }
}

/// Links the plants of the scheme table (`--schemes`, written by `pipeline/hydropower_candidates.py`
/// from `regions/<country>/hydropower_schemes.csv`; docs/modules/hydropower.md, schemes) by their
/// published layout, over the rule of [`link_reservoirs`]:
///
/// - the intake: the reservoir of the water-body table the plant draws from (`reservoir`, its id;
///   the plant turbines that unit's regulated outflow), else the unit of the intake point
///   (`intake_row`, `intake_col`) or the plant's own unit, with an own store of `storage_hm3`
///   (the published usable volume; the default store without);
/// - the water: a published catchment (`catchment_km2`) gives the share of the intake unit's
///   outflow that the catchment over the unit's outlet area makes (with the intake catchments of
///   the transfer tunnels into the unit, whose water the outflow carries: `area_km2`; the simulated
///   runoff decides the volume); else the published natural generation (`natural_gwh`, the generation without the
///   pumped part) gives the full-load hours of the plant's capacity; 0 means no natural inflow (a
///   pump-turbine whose scheme's natural water another plant of the table turbines).
fn apply_schemes(
    plants: &mut [Plant],
    rows: &[BTreeMap<String, String>],
    records: &[upstream_sim::waterbodies::Record],
    area_km2: &[f64],
    intake_unit: &dyn Fn(usize, usize) -> Option<usize>,
) {
    for row in rows {
        let Some(p) = plants.iter_mut().find(|p| p.id == row["id"]) else {
            println!("  scheme table: plant {} is not on the network", row["id"]);
            continue;
        };
        let reservoir = row
            .get("reservoir")
            .filter(|v| !v.is_empty())
            .and_then(|id| records.iter().find(|r| &r.id == id && !r.dropped));
        let point = match (num(row, "intake_row"), num(row, "intake_col")) {
            (Some(r), Some(c)) => intake_unit(r as usize, c as usize),
            _ => None,
        };
        let unit = match (reservoir, point) {
            (Some(r), _) => {
                p.waterbody = true;
                p.storage_m3 = 0.0;
                r.unit
            }
            (None, u) => {
                p.waterbody = false;
                if let Some(v) = num(row, "storage_hm3").filter(|v| *v > 0.0) {
                    p.storage_m3 = v * 1e6;
                }
                u.unwrap_or(p.unit)
            }
        };
        p.intake_unit = (unit != p.unit).then_some(unit);
        p.full_load_hours = None;
        p.catchment_km2 = None;
        let how = if let Some(a) = num(row, "catchment_km2").filter(|a| *a > 0.0) {
            p.catchment_km2 = Some(a);
            p.inflow_share = (a / area_km2.get(unit).copied().unwrap_or(0.0).max(1e-9))
                .min(upstream_sim::hydropower::MAX_INFLOW_SHARE);
            format!(
                "{a:.0} km2 of catchment, {:.2} of the outflow",
                p.inflow_share
            )
        } else if let Some(g) = num(row, "natural_gwh") {
            if g > 0.0 {
                p.inflow_share = 1.0;
                p.full_load_hours = Some(g * 1000.0 / p.capacity_mw.max(1e-9));
                format!(
                    "{g:.0} GWh natural, {:.0} full-load hours",
                    g * 1000.0 / p.capacity_mw.max(1e-9)
                )
            } else {
                p.inflow_share = 0.0;
                "no natural inflow".to_string()
            }
        } else {
            "the default full-load hours".to_string()
        };
        println!(
            "  scheme {} {}: intake unit {unit}{}, {how}",
            p.id,
            p.name,
            reservoir.map_or(String::new(), |r| format!(
                " (reservoir {} {})",
                r.id, r.name
            ))
        );
    }
}

/// Daily outflow of the plants' units during a run and the plants stepped over it afterwards.
pub(crate) struct Recorder {
    plants: Vec<Plant>,
    defaults: PlantDefaults,
    /// Unit of every recorded series.
    units: Vec<usize>,
    series: Vec<Vec<f32>>,
    out: String,
    operation: Operation,
    small: SmallHydro,
    observed: Option<String>,
}

impl Recorder {
    /// From the options `--hydropower TABLE --hydropower-defaults FILE[,FILE] --hydropower-out DIR`
    /// and the optional `--residual mean,low,dynamic` (the law's residual flow) and
    /// `--peaking-limit R`. `None` without `--hydropower`.
    pub(crate) fn from_options(options: &Options, units: usize) -> Result<Option<Self>, String> {
        let Some(table) = options.0.get("hydropower") else {
            return Ok(None);
        };
        let plants =
            Plant::parse_table(&fs::read_to_string(table).map_err(|e| format!("{table}: {e}"))?)?;
        if let Some(p) = plants
            .iter()
            .find(|p| p.unit >= units || p.intake() >= units)
        {
            return Err(format!("plant {} lies on unit {} of {units}", p.id, p.unit));
        }
        let defaults_path = options
            .0
            .get("hydropower-defaults")
            .ok_or("--hydropower needs --hydropower-defaults")?;
        let defaults = defaults_from(defaults_path)?;
        let layers: Vec<String> = defaults_path
            .split(',')
            .map(|p| fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
            .collect::<Result<_, _>>()?;
        let small =
            SmallHydro::from_layers(&layers.iter().map(String::as_str).collect::<Vec<_>>())?;
        let out = options
            .0
            .get("hydropower-out")
            .cloned()
            .ok_or("--hydropower needs --hydropower-out")?;
        let residual = match options.0.get("residual") {
            None => ResidualRule::default(),
            Some(v) => {
                let f: Vec<f64> = v
                    .split(',')
                    .map(|x| x.parse().map_err(|_| format!("bad --residual {v:?}")))
                    .collect::<Result<_, _>>()?;
                let [mean_fraction, low_fraction, dynamic_share] = f[..] else {
                    return Err("--residual needs mean,low,dynamic".into());
                };
                ResidualRule {
                    mean_fraction,
                    low_fraction,
                    dynamic_share,
                }
            }
        };
        let peaking_limit = options
            .0
            .get("peaking-limit")
            .map(|v| {
                v.parse::<f64>()
                    .map_err(|_| format!("bad --peaking-limit {v:?}"))
            })
            .transpose()?;
        let mut units: Vec<usize> = plants.iter().flat_map(|p| [p.unit, p.intake()]).collect();
        units.sort_unstable();
        units.dedup();
        Ok(Some(Self {
            series: vec![Vec::new(); units.len()],
            units,
            plants,
            defaults,
            out,
            operation: Operation {
                residual,
                peaking_limit,
            },
            small,
            observed: options.0.get("hydropower-observed").cloned(),
        }))
    }

    /// Hydropower storage round: attaches the own stores of the plants as synthetic
    /// reservoirs of the basin (opt-in `[store] move_water`) and marks those plants as
    /// linked, so that the later fleet step turbines the regulated outflow instead of
    /// storing the energy only.
    pub(crate) fn attach_storage(
        &mut self,
        basin: &mut upstream_sim::basin::Basin,
    ) -> Result<(), String> {
        if !self.defaults.move_water {
            return Ok(());
        }
        let units = basin.river.waterbodies.len();
        let dummy_mean = vec![1.0e6; units];
        let dummy_low = vec![0.25e6; units];
        let mut fleet = Fleet::new(&self.plants, &dummy_mean, &dummy_low, &self.defaults);
        let free: Vec<bool> = basin
            .river
            .waterbodies
            .iter()
            .map(|b| b.is_none())
            .collect();
        let specs =
            fleet.take_own_stores(&self.defaults, |u| free.get(u).copied().unwrap_or(false));
        let used: std::collections::BTreeSet<usize> = specs.iter().map(|s| s.unit).collect();
        for s in specs {
            basin.set_waterbody(
                s.unit,
                upstream_sim::lakes::Waterbody::Reservoir(s.reservoir),
            );
            basin.river.set_waterbody_share(s.unit, s.share);
        }
        for p in self.plants.iter_mut() {
            if p.kind.stores() && !p.waterbody && used.contains(&p.unit) {
                p.waterbody = true;
                p.storage_m3 = 0.0;
            }
        }
        Ok(())
    }

    /// Records the day's outflow of every unit (m3/s).
    pub(crate) fn record(&mut self, outflow: &[f64]) {
        for (s, &u) in self.series.iter_mut().zip(&self.units) {
            s.push(outflow[u] as f32);
        }
    }

    /// Steps the plants over the recorded days and writes `annual.csv` (national generation per
    /// year and kind with the small-hydro aggregate, GWh, with the national share of border
    /// plants), `seasonal.csv` (the same per meteorological season, winter = December to
    /// February counted to the year of its January), `plants.csv` (per plant: design values, mean
    /// annual generation of the run and of the source) and, with `--hydropower-observed`,
    /// `comparison.csv` with the statistics against the national series; `plants_resolved.csv` is
    /// the plant table with the design values of the run (for a game package).
    pub(crate) fn finish(&self, dates: &[String], units: usize) -> Result<(), String> {
        let year_of = |d: &str| crate::year_of(d);
        let doy = |d: &str| crate::day_of_year(d).unwrap_or(1);
        // Mean flow and mean annual minimum daily flow (MJNQ_T) of every recorded unit.
        let mut mean = vec![0.0; units];
        let mut low = vec![0.0; units];
        for (s, &u) in self.series.iter().zip(&self.units) {
            mean[u] = s.iter().map(|&q| q as f64).sum::<f64>() / s.len().max(1) as f64;
            let mut minima: BTreeMap<i32, f64> = BTreeMap::new();
            for (d, &q) in dates.iter().zip(s) {
                let m = minima.entry(year_of(d)).or_insert(f64::INFINITY);
                *m = m.min(q as f64);
            }
            low[u] = minima.values().sum::<f64>() / minima.len().max(1) as f64;
        }
        // A plant that takes the volume of its full-load hours takes it from the intake's mean flow
        // of the years it runs (a reservoir and its tunnels built with the plant change the unit's
        // flow; the mean over the whole record would scale the plant's share wrongly).
        let mut fleet = Fleet::new(&[], &mean, &low, &self.defaults);
        for p in &self.plants {
            let k = self.units.iter().position(|&u| u == p.intake());
            let m = match (k, p.year) {
                (Some(k), Some(y)) => {
                    let (sum, n) = dates
                        .iter()
                        .zip(&self.series[k])
                        .filter(|(d, _)| year_of(d) >= y)
                        .fold((0.0, 0usize), |a, (_, &q)| (a.0 + q as f64, a.1 + 1));
                    if n > 0 {
                        sum / n as f64
                    } else {
                        mean[p.intake()]
                    }
                }
                _ => mean[p.intake()],
            };
            fleet.push(
                p.resolve(m, low[p.intake()], &self.defaults),
                &self.defaults,
            );
        }
        let mut flows = vec![0.0; units];
        // (year, season) -> [run of river, storage, pumped storage] national GWh, and the energy
        // and the capacity-hours of the small listed run-of-river plants (the small-hydro index).
        let mut seasonal: BTreeMap<(i32, usize), [f64; 3]> = BTreeMap::new();
        let mut small_index: BTreeMap<(i32, usize), (f64, f64)> = BTreeMap::new();
        let mut season_days: BTreeMap<(i32, usize), usize> = BTreeMap::new();
        let mut per_plant = vec![0.0; self.plants.len()];
        let mut stress_days = vec![0usize; self.plants.len()];
        let mut operating_days = vec![0usize; self.plants.len()];
        for (k, d) in dates.iter().enumerate() {
            for (s, &u) in self.series.iter().zip(&self.units) {
                flows[u] = s[k] as f64;
            }
            let y = year_of(d);
            let month: u32 = d[5..7].parse().unwrap_or(1);
            let key = if month == 12 {
                (y + 1, 0)
            } else {
                (y, (month as usize) / 3)
            };
            let day = fleet.step(y, doy(d), &flows, &self.operation);
            *season_days.entry(key).or_insert(0) += 1;
            let a = seasonal.entry(key).or_insert([0.0; 3]);
            let si = small_index.entry(key).or_insert((0.0, 0.0));
            for (i, (p, pd)) in self.plants.iter().zip(&day.plants).enumerate() {
                let kind = match p.kind {
                    PlantKind::RunOfRiver => 0,
                    PlantKind::Storage => 1,
                    PlantKind::PumpedStorage => 2,
                };
                a[kind] += pd.energy_mwh * p.national_share / 1000.0;
                per_plant[i] += pd.energy_mwh / 1000.0;
                if p.operating(y) {
                    operating_days[i] += 1;
                    if pd.peak_ratio > self.defaults.ratio_good {
                        stress_days[i] += 1;
                    }
                    if p.kind == PlantKind::RunOfRiver && p.capacity_mw < SMALL_INDEX_MW {
                        si.0 += pd.energy_mwh;
                        si.1 += p.capacity_mw * 24.0;
                    }
                }
            }
        }
        // Small hydropower: the aggregate of the region times the capacity factor of the small
        // listed run-of-river plants in the season over its mean for that season.
        let mut cf_mean = [0.0f64; 4];
        let mut cf_n = [0usize; 4];
        for ((_, s), (e, ch)) in &small_index {
            if *ch > 0.0 {
                cf_mean[*s] += e / ch;
                cf_n[*s] += 1;
            }
        }
        for s in 0..4 {
            cf_mean[s] /= cf_n[s].max(1) as f64;
        }
        let small_of = |key: &(i32, usize)| {
            let (e, ch) = small_index.get(key).copied().unwrap_or((0.0, 0.0));
            let anomaly = if ch > 0.0 && cf_mean[key.1] > 0.0 {
                e / ch / cf_mean[key.1]
            } else {
                1.0
            };
            self.small.gwh(key.0) / 4.0 * anomaly
        };
        fs::create_dir_all(&self.out).map_err(|e| e.to_string())?;
        let mut text = String::from(
            "year,season,run_of_river_gwh,storage_gwh,pumped_storage_gwh,small_hydro_gwh,total_gwh\n",
        );
        let mut annual: BTreeMap<i32, [f64; 4]> = BTreeMap::new();
        // Seasons cut by the start or the end of the record are left out.
        seasonal.retain(|k, _| season_days.get(k).copied().unwrap_or(0) >= 85);
        for (key, a) in &seasonal {
            let small = small_of(key);
            text.push_str(&format!(
                "{},{},{:.1},{:.1},{:.1},{small:.1},{:.1}\n",
                key.0,
                key.1,
                a[0],
                a[1],
                a[2],
                a.iter().sum::<f64>() + small
            ));
            let t = annual.entry(key.0).or_insert([0.0; 4]);
            for (x, v) in t.iter_mut().zip(a.iter().chain([small].iter())) {
                *x += v;
            }
        }
        fs::write(format!("{}/seasonal.csv", self.out), text).map_err(|e| e.to_string())?;
        // Calendar years only where the record holds all four seasons.
        let full: Vec<i32> = annual
            .keys()
            .copied()
            .filter(|y| (0..4).all(|s| seasonal.contains_key(&(*y, s))))
            .collect();
        let mut text = String::from(
            "year,run_of_river_gwh,storage_gwh,pumped_storage_gwh,small_hydro_gwh,total_gwh,capacity_mw\n",
        );
        for y in &full {
            let a = annual[y];
            let cap: f64 = self
                .plants
                .iter()
                .filter(|p| p.operating(*y))
                .map(|p| p.capacity_mw * p.national_share)
                .sum();
            text.push_str(&format!(
                "{y},{:.1},{:.1},{:.1},{:.1},{:.1},{cap:.1}\n",
                a[0],
                a[1],
                a[2],
                a[3],
                a.iter().sum::<f64>()
            ));
        }
        fs::write(format!("{}/annual.csv", self.out), text).map_err(|e| e.to_string())?;
        let mut text = String::from(
            "id,name,kind,unit,year,capacity_mw,head_m,design_flow_m3s,mean_flow_m3s,inflow_share,diversion,mean_gwh,reported_gwh,full_load_hours,peaking_days_share\n",
        );
        for (i, r) in fleet.plants.iter().enumerate() {
            let p = &r.plant;
            let years = dates
                .iter()
                .map(|d| year_of(d))
                .filter(|y| p.operating(*y))
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                .max(1) as f64;
            let gwh = per_plant[i] / years;
            text.push_str(&format!(
                "{},{},{},{},{},{:.1},{:.1},{:.2},{:.2},{:.4},{},{gwh:.1},{},{:.0},{:.3}\n",
                p.id,
                p.name.replace(',', " "),
                p.kind.name(),
                p.unit,
                p.year.map_or(String::new(), |y| y.to_string()),
                p.capacity_mw,
                r.head_m,
                r.design_flow_m3s,
                r.mean_flow_m3s,
                r.inflow_share,
                u8::from(p.diversion),
                p.reported_gwh.map_or(String::new(), |g| format!("{g:.1}")),
                gwh * 1000.0 / p.capacity_mw,
                stress_days[i] as f64 / operating_days[i].max(1) as f64,
            ));
        }
        fs::write(format!("{}/plants.csv", self.out), text).map_err(|e| e.to_string())?;
        // The plant table with the design values of this run (head, design flow, efficiency,
        // store volume from the simulated mean flows): the table a game package of these units
        // takes, so that the game resolves the plants as the validation did.
        let mut text = format!("{}\n", Plant::header());
        for r in &fleet.plants {
            let mut p = r.plant.clone();
            p.head_m = Some(r.head_m);
            p.design_flow_m3s = Some(r.design_flow_m3s);
            p.efficiency = Some(r.efficiency);
            if r.storage_m3 > 0.0 {
                p.storage_m3 = r.storage_m3;
            }
            text.push_str(&p.to_csv());
            text.push('\n');
        }
        fs::write(format!("{}/plants_resolved.csv", self.out), text).map_err(|e| e.to_string())?;
        let total: f64 = full
            .iter()
            .map(|y| annual[y].iter().sum::<f64>())
            .sum::<f64>()
            / full.len().max(1) as f64;
        println!(
            "hydropower: {} plants, mean national generation {total:.0} GWh per year; tables in {}",
            self.plants.len(),
            self.out
        );
        if let Some(path) = &self.observed {
            let sim: BTreeMap<i32, f64> = full
                .iter()
                .map(|y| (*y, annual[y].iter().sum::<f64>()))
                .collect();
            self.compare(path, &sim)?;
        }
        Ok(())
    }

    /// Compares the simulated national generation with the observed series (`year,hydro_gwh,
    /// pumping_gwh,...`): the natural-inflow generation is the hydro generation less the
    /// generation from pumping, `round trip x pumping consumption` (the round trip of the
    /// defaults). Writes `comparison.csv` and prints bias, RMSE and the correlation of the
    /// year-to-year changes (which removes the growth of the fleet) per period.
    fn compare(&self, path: &str, sim: &BTreeMap<i32, f64>) -> Result<(), String> {
        let rows = csv_rows(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)?;
        let rt =
            self.defaults.pumped_pumping_efficiency * self.defaults.pumped_generating_efficiency;
        let mut pairs: Vec<(i32, f64, f64)> = Vec::new();
        for r in &rows {
            let (Some(y), Some(h)) = (num(r, "year"), num(r, "hydro_gwh")) else {
                continue;
            };
            let y = y as i32;
            if let Some(s) = sim.get(&y) {
                let natural = h - rt * num(r, "pumping_gwh").unwrap_or(0.0);
                pairs.push((y, natural, *s));
            }
        }
        let mut text = String::from("year,observed_natural_gwh,simulated_gwh,ratio\n");
        for (y, o, s) in &pairs {
            text.push_str(&format!("{y},{o:.1},{s:.1},{:.4}\n", s / o));
        }
        fs::write(format!("{}/comparison.csv", self.out), text).map_err(|e| e.to_string())?;
        let periods = [
            (1950, 1969),
            (1970, 1989),
            (1990, 2009),
            (2010, 2023),
            (1950, 2023),
        ];
        println!("period     observed  simulated   bias   rmse  r(year-to-year change)");
        for (a, b) in periods {
            let p: Vec<&(i32, f64, f64)> = pairs
                .iter()
                .filter(|(y, _, _)| *y >= a && *y <= b)
                .collect();
            if p.len() < 3 {
                continue;
            }
            let n = p.len() as f64;
            let mo = p.iter().map(|x| x.1).sum::<f64>() / n;
            let ms = p.iter().map(|x| x.2).sum::<f64>() / n;
            let rmse = (p.iter().map(|x| (x.2 - x.1).powi(2)).sum::<f64>() / n).sqrt();
            let dob: Vec<f64> = p.windows(2).map(|w| w[1].1 - w[0].1).collect();
            let dsi: Vec<f64> = p.windows(2).map(|w| w[1].2 - w[0].2).collect();
            let r = upstream_sim::metrics::kge(&dsi, &dob).r;
            println!(
                "{a}-{b}  {mo:8.0}  {ms:9.0}  {:+5.1} %  {rmse:5.0}  {r:.2}",
                100.0 * (ms / mo - 1.0)
            );
        }
        Ok(())
    }
}

/// Listed run-of-river plants below this capacity give the capacity factor of the small-hydro
/// aggregate.
const SMALL_INDEX_MW: f64 = 30.0;
