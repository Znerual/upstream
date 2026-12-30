//! Country model: regionalised parameters and the run against the gauges
//! (`upstream-cli country regionalise|run`, `docs/modules/country.md`, stage 3).
//!
//! Inputs written by `pipeline/build_country.py`:
//!
//! - `donors.csv`: `name,row,col,area_km2,minus,params,pet`: a calibrated catchment, its gauge on
//!   the country grid and published area, the donor whose catchment is subtracted from it (for a
//!   catchment between two gauges, empty otherwise), its parameter file and its reference
//!   evapotranspiration (`pm` or `hargreaves`, as calibrated);
//! - `cuts.csv` for `country boundaries`: `name,reach,neighbour,plus,minus,scale`: the cut inflows,
//!   sum of the `plus` series minus the `minus` series (`;`-separated `date,q_m3s` files,
//!   `upstream_sim::boundary::combine_series`); further rows with the same name are fallbacks for the
//!   days without a value, tried in order, each optionally scaled (`scale`: a factor, `fit` for the
//!   ratio to the series so far over their common days, empty for 1); `country run` reads the
//!   standard table that step writes;
//! - `gauges.csv`: `hzb,name,river,row,col,area_km2,series`: the validation gauges.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use upstream_sim::basin::{self, AquiferParams, Basin, BasinParams, Karst, UnitGeometry};
use upstream_sim::boundary::{self, BoundaryInflow, BoundaryInflows};
use upstream_sim::glacier_layer;
use upstream_sim::groundwater::Link;
use upstream_sim::land::Forcing;
use upstream_sim::river::Reach;
use upstream_sim::{country, metrics, pet, terrain};

use crate::{
    Options, RawGrid, aquifer_pattern_per_unit, assemble_cmd::parameter_vector, day_of_year,
    decode, decode_karst, field, forcing_cmd, initial_state, karst_share_per_unit, read_csv,
    read_f32, year_of,
};

/// The unit network of a units folder.
pub(crate) struct Network {
    pub(crate) reaches: Vec<Reach>,
    pub(crate) geometry: Vec<UnitGeometry>,
    pub(crate) links: Vec<Link>,
    pub(crate) labels: Vec<usize>,
    pub(crate) rows: usize,
    pub(crate) cols: usize,
    pub(crate) cell_m: f64,
    pub(crate) outlet_cell: Vec<(usize, usize)>,
    pub(crate) upstream_km2: Vec<f64>,
    /// Centroid of every unit in the projected coordinates of the label grid, km.
    pub(crate) positions_km: Vec<(f64, f64)>,
}

pub(crate) fn load_network(units_dir: &str) -> Result<Network, String> {
    let rows = read_csv(&format!("{units_dir}/units.csv"))?;
    let mut net = Network {
        reaches: Vec::with_capacity(rows.len()),
        geometry: Vec::with_capacity(rows.len()),
        links: Vec::new(),
        labels: Vec::new(),
        rows: 0,
        cols: 0,
        cell_m: 0.0,
        outlet_cell: Vec::new(),
        upstream_km2: Vec::new(),
        positions_km: Vec::new(),
    };
    for row in &rows {
        let down = field(row, "downstream")?;
        net.reaches.push(Reach {
            downstream: (down >= 0.0).then_some(down as usize),
            area_km2: field(row, "area_km2")?,
            length_km: field(row, "reach_length_km")?,
        });
        net.geometry.push(UnitGeometry {
            mean_elevation_m: field(row, "mean_elevation_m")?,
            outlet_elevation_m: field(row, "outlet_elevation_m")?,
        });
        net.outlet_cell.push((
            field(row, "outlet_row")? as usize,
            field(row, "outlet_col")? as usize,
        ));
        net.upstream_km2.push(field(row, "upstream_km2")?);
    }
    for row in read_csv(&format!("{units_dir}/links.csv"))? {
        net.links.push(Link {
            a: field(&row, "a")? as usize,
            b: field(&row, "b")? as usize,
            width_m: field(&row, "width_m")?,
            distance_m: field(&row, "distance_m")?,
        });
    }
    let grid = RawGrid::read(&format!("{units_dir}/labels"))?;
    net.rows = grid.rows;
    net.cols = grid.cols;
    net.cell_m = grid.cell_size();
    net.labels = forcing_cmd::read_u32_index(&format!("{units_dir}/labels.bin"))?
        .into_iter()
        .map(|l| l.unwrap_or(usize::MAX))
        .collect();
    net.positions_km = grid.unit_positions_km(&net.labels, net.reaches.len());
    Ok(net)
}

/// Daily forcing per unit from a forcing package; reference evapotranspiration by Hargreaves for
/// the units in `hargreaves`, Penman-Monteith for the others.
fn load_forcing(
    package: &str,
    net: &Network,
    latitude: &[f64],
    hargreaves: &[bool],
) -> Result<(Vec<String>, Vec<Vec<Forcing>>), String> {
    let dates: Vec<String> = fs::read_to_string(format!("{package}/dates.txt"))
        .map_err(|e| format!("{package}/dates.txt: {e}"))?
        .lines()
        .map(str::to_string)
        .collect();
    let values = read_f32(&format!("{package}/forcing.bin"))?;
    let n = net.reaches.len();
    let vars = forcing_cmd::VARIABLES.len();
    if values.len() != dates.len() * n * vars {
        return Err("forcing package size does not match dates and units".into());
    }
    let mut days = Vec::with_capacity(dates.len());
    for (d, date) in dates.iter().enumerate() {
        let doy = day_of_year(date)?;
        days.push(
            (0..n)
                .map(|u| {
                    let v = |k: usize| f64::from(values[(d * n + u) * vars + k]);
                    let pet = if hargreaves[u] {
                        pet::hargreaves(v(1), v(2), latitude[u], doy)
                    } else {
                        pet::penman_monteith(
                            &pet::DailyWeather {
                                t_min_c: v(1),
                                t_max_c: v(2),
                                vapour_pressure_kpa: v(3),
                                solar_radiation_mj: v(4),
                                wind_2m_ms: v(5),
                                elevation_m: net.geometry[u].mean_elevation_m,
                            },
                            latitude[u],
                            doy,
                        )
                    };
                    Forcing {
                        precipitation: v(0),
                        temperature: 0.5 * (v(1) + v(2)),
                        pet,
                    }
                })
                .collect(),
        );
    }
    Ok((dates, days))
}

fn unit_latitude(net: &Network, raster: &str) -> Result<Vec<f64>, String> {
    let values = read_f32(raster)?;
    if values.len() != net.labels.len() {
        return Err(format!("{raster} does not match the label grid"));
    }
    Ok(upstream_sim::forcing::unit_mean(
        &net.labels,
        &values,
        net.reaches.len(),
    ))
}

/// One donor or zone of `donors.csv`.
#[derive(Clone, Debug)]
pub(crate) struct DonorSpec {
    pub(crate) name: String,
    row: usize,
    col: usize,
    area_km2: f64,
    minus: Option<String>,
    pub(crate) params: String,
    pub(crate) hargreaves: bool,
    /// Upstream area at which the set's calibrated flow velocity holds, km2 (`velocity_reference_km2`;
    /// a donor: its gauge catchment by default); larger reaches take the downstream hydraulic
    /// geometry (`upstream_sim::river::downstream_velocity`).
    pub(crate) velocity_reference_km2: f64,
    /// For a parameter zone (`kind = zone`): the units it takes, instead of a catchment.
    pub(crate) zone: Option<ZoneSelect>,
    /// A further parameter set (`kind = set`: another seed of a donor or zone) that serves only the units a
    /// table of chosen sets names (`country regionalise --assigned`), never by similarity.
    chosen_only: bool,
}

/// The units of a parameter zone (`docs/modules/country.md`, 1.3): those owned by one of
/// `owners` (ISO 3166 alpha-3 codes of `owners.csv`, any owner when empty), upstream of the point
/// (`row`, `col` and `area_km2` of the row, snapped by area like a donor gauge; the whole domain
/// when empty) and with a mean elevation within the bounds.
#[derive(Clone, Debug, Default)]
pub(crate) struct ZoneSelect {
    owners: Vec<String>,
    upstream_of: bool,
    min_elevation_m: Option<f64>,
    max_elevation_m: Option<f64>,
}

pub(crate) fn read_donors(path: &str) -> Result<Vec<DonorSpec>, String> {
    read_csv(path)?
        .iter()
        .map(|r| {
            let text = |k: &str| r.get(k).cloned().ok_or(format!("{path}: missing {k}"));
            let optional = |k: &str| -> Result<Option<f64>, String> {
                match r.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) {
                    Some(v) => v
                        .parse()
                        .map(Some)
                        .map_err(|_| format!("{path}: bad {k} {v:?}")),
                    None => Ok(None),
                }
            };
            let kind = r.get("kind").map(String::as_str);
            let zone = match kind {
                None | Some("" | "donor" | "set") => None,
                Some("zone") => Some(ZoneSelect {
                    owners: r
                        .get("owners")
                        .map(|o| {
                            o.split(';')
                                .map(str::trim)
                                .filter(|v| !v.is_empty())
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default(),
                    upstream_of: optional("area_km2")?.is_some(),
                    min_elevation_m: optional("min_elevation_m")?,
                    max_elevation_m: optional("max_elevation_m")?,
                }),
                Some(other) => return Err(format!("{path}: unknown kind {other:?}")),
            };
            let position = |k: &str| -> Result<f64, String> {
                match (optional(k)?, &zone) {
                    (Some(v), _) => Ok(v),
                    (None, Some(_)) => Ok(0.0),
                    (None, None) if kind == Some("set") => Ok(0.0),
                    (None, None) => Err(format!("{path}: donor without {k}")),
                }
            };
            let area_km2 = position("area_km2")?;
            let velocity_reference_km2 = match (optional("velocity_reference_km2")?, &zone) {
                (Some(v), _) => v,
                // A donor: the reference its parameter file was calibrated with, else its gauge
                // catchment (calibrated with one velocity for all its reaches).
                (None, None) => crate::read_named_values(&text("params")?)?
                    .get("velocity_reference_km2")
                    .copied()
                    .unwrap_or(area_km2),
                (None, Some(_)) => {
                    return Err(format!("{path}: a zone needs velocity_reference_km2"));
                }
            };
            if velocity_reference_km2 <= 0.0 {
                return Err(format!("{path}: a set needs velocity_reference_km2"));
            }
            Ok(DonorSpec {
                name: text("name")?,
                row: position("row")? as usize,
                col: position("col")? as usize,
                area_km2,
                velocity_reference_km2,
                minus: Some(text("minus")?).filter(|m| !m.is_empty()),
                params: text("params")?,
                hargreaves: match text("pet")?.as_str() {
                    "pm" => false,
                    "hargreaves" => true,
                    other => return Err(format!("{path}: unknown pet {other:?}")),
                },
                zone,
                chosen_only: kind == Some("set"),
            })
        })
        .collect()
}

/// Largest ice share of a unit in a part of the model without the glacier layer (zone calibrations): the unit then
/// runs as if free of ice. A melt of 1 m a year on 1 % of a unit is 10 mm a year over it, about 1 % of the runoff of the
/// Alpine units that hold ice.
const MAX_PART_ICE: f64 = 0.01;

/// Units of a parameter zone (see [`ZoneSelect`]).
pub(crate) fn zone_units(
    units_dir: &str,
    net: &Network,
    zone: &DonorSpec,
) -> Result<Vec<bool>, String> {
    let select = zone
        .zone
        .as_ref()
        .ok_or(format!("{} is not a zone", zone.name))?;
    let n = net.reaches.len();
    let mut take = vec![true; n];
    if !select.owners.is_empty() {
        let mut owned = vec![false; n];
        for row in read_csv(&format!("{units_dir}/owners.csv"))? {
            let u = field(&row, "unit")? as usize;
            if row.get("owner").is_some_and(|o| select.owners.contains(o)) && u < n {
                owned[u] = true;
            }
        }
        take = owned;
    }
    if select.upstream_of {
        let point = DonorSpec {
            name: zone.name.clone(),
            row: zone.row,
            col: zone.col,
            area_km2: zone.area_km2,
            minus: None,
            params: String::new(),
            hargreaves: false,
            velocity_reference_km2: 0.0,
            zone: None,
            chosen_only: false,
        };
        let inside = donor_footprints(units_dir, net, &[point])?.remove(0);
        let mut upstream = vec![false; n];
        for u in inside {
            upstream[u] = true;
        }
        for (t, up) in take.iter_mut().zip(upstream) {
            *t &= up;
        }
    }
    for (u, t) in take.iter_mut().enumerate() {
        let e = net.geometry[u].mean_elevation_m;
        if select.min_elevation_m.is_some_and(|m| e < m)
            || select.max_elevation_m.is_some_and(|m| e > m)
        {
            *t = false;
        }
    }
    Ok(take)
}

/// The pattern level of every set for `build_aquifer_zoned` (`--aquifer-level`):
///
/// - `units` (default): `None` for every set, the area mean of the map pattern over the units the set
///   serves in the model (units without mapped lithology left out). Decision of 2026-11-24 (round 3):
///   the coupling that the own-catchment rule was to remove (Krems at Imbach) came from the units
///   without mapped lithology, which entered the mean with a false value of 0; with them left out,
///   zones of foreign units no longer move a donor's level, and this rule keeps the map's contrasts
///   within the region a set serves (`docs/validation/`, rounds 2 and 3).
/// - `catchment`: the level of the donor's own calibration catchment ([`donor_levels`]), held within
///   its calibrated range (round 2; it lowered Burgenland from 0.53 to 0.26).
fn pattern_levels(
    units_dir: &str,
    net: &Network,
    donors: &[DonorSpec],
    options: &Options,
) -> Result<Vec<Option<basin::PatternLevel>>, String> {
    match (
        options.0.get("aquifer-table"),
        options
            .0
            .get("aquifer-level")
            .map_or("units", String::as_str),
    ) {
        (Some(table), "catchment") => {
            let lithology = options
                .0
                .get("lithology")
                .ok_or("--aquifer-level catchment needs --lithology")?;
            donor_levels(units_dir, net, donors, lithology, table)
        }
        (_, "catchment" | "units") => Ok(vec![None; donors.len()]),
        (_, other) => Err(format!("unknown --aquifer-level {other:?}")),
    }
}

/// Size of the units of the donor calibrations (200 cells of 25 m), km: the blocks over which the
/// range of the map pattern a calibration saw is taken.
const BLOCK_KM: f64 = 5.0;

/// Pattern level of every donor ([`basin::PatternLevel`]): the mean of the lithology table's log10
/// conductivity and specific yield over the mapped cells of the gauge's whole catchment on the grid
/// (also for a donor between two gauges, whose parameter file was calibrated on the whole
/// catchment, `minus` only limits the units it serves). The donor's calibration moved the same map
/// pattern to its calibrated values by the mean over its catchment, so the transfer keeps each
/// cell's calibrated value whatever other units take the donor. The level's range is that of the
/// means over the 5 km blocks of the catchment (the units of the donor calibrations): units outside
/// it are held at its edge. `None` for zones and for sets without a catchment in the table.
pub(crate) fn donor_levels(
    units_dir: &str,
    net: &Network,
    donors: &[DonorSpec],
    lithology: &str,
    table: &str,
) -> Result<Vec<Option<basin::PatternLevel>>, String> {
    let (class, log_k, sy, _) = crate::aquifer_class_values(lithology, table)?;
    if class.len() != net.labels.len() {
        return Err("lithology raster does not match the unit label grid".into());
    }
    let dirs = terrain::Grid::new(
        net.rows,
        net.cols,
        fs::read(format!("{units_dir}/d8.bin")).map_err(|e| format!("{units_dir}/d8.bin: {e}"))?,
    );
    let area = read_f32(&format!("{units_dir}/upstream_km2.bin"))?;
    let cell_km2 = (net.cell_m / 1000.0).powi(2);
    let acc = terrain::Grid::new(
        net.rows,
        net.cols,
        area.iter().map(|&a| f64::from(a) / cell_km2).collect(),
    );
    donors
        .iter()
        .map(|d| {
            if d.zone.is_some() || d.chosen_only {
                return Ok(None);
            }
            let cell = terrain::snap_outlet(&acc, d.row, d.col, 10, d.area_km2 / cell_km2);
            let mask = terrain::catchment_mask(&dirs, cell);
            // Means over the catchment and over blocks of the donor calibrations' unit size
            // (5 km), whose range is the part of the pattern the calibration saw.
            let block = (BLOCK_KM * 1000.0 / net.cell_m).round().max(1.0) as usize;
            let mut blocks: BTreeMap<(usize, usize), (usize, usize, f64, f64)> = BTreeMap::new();
            let (mut n, mut k, mut y) = (0usize, 0.0, 0.0);
            for (i, (&m, &c)) in mask.iter().zip(&class).enumerate() {
                if !m {
                    continue;
                }
                let b = blocks
                    .entry((i / net.cols / block, i % net.cols / block))
                    .or_default();
                b.0 += 1;
                if usize::from(c) < log_k.len() {
                    n += 1;
                    k += log_k[usize::from(c)];
                    y += sy[usize::from(c)];
                    b.1 += 1;
                    b.2 += log_k[usize::from(c)];
                    b.3 += sy[usize::from(c)];
                }
            }
            let full: Vec<(f64, f64)> = blocks
                .values()
                .filter(|b| 2 * b.0 >= block * block && b.1 > 0)
                .map(|b| (b.2 / b.1 as f64, b.3 / b.1 as f64))
                .collect();
            let range = |f: &dyn Fn(&(f64, f64)) -> f64, mean: f64| {
                let lo = full.iter().map(f).fold(mean, f64::min);
                let hi = full.iter().map(f).fold(mean, f64::max);
                Some((lo, hi))
            };
            let level = (n > 0).then(|| {
                let (mk, my) = (k / n as f64, y / n as f64);
                basin::PatternLevel {
                    log10_conductivity_ms: mk,
                    porosity: my,
                    log10_range: range(&|b| b.0, mk),
                    porosity_range: range(&|b| b.1, my),
                }
            });
            if let Some(l) = level {
                let (a, b) = l.log10_range.unwrap_or_default();
                println!(
                    "donor {}: aquifer pattern level log10 K {:.2} ({a:.2} to {b:.2} over {} blocks of {BLOCK_KM} km), specific yield {:.3} ({} cells)",
                    d.name,
                    l.log10_conductivity_ms,
                    full.len(),
                    l.porosity,
                    n
                );
            }
            Ok(level)
        })
        .collect()
}

/// Units of every donor's own catchment on the country grid: the gauge snapped by area, every
/// unit with at least half its cells upstream of it, minus the units of the `minus` donor.
fn donor_footprints(
    units_dir: &str,
    net: &Network,
    donors: &[DonorSpec],
) -> Result<Vec<Vec<usize>>, String> {
    let dirs = terrain::Grid::new(
        net.rows,
        net.cols,
        fs::read(format!("{units_dir}/d8.bin")).map_err(|e| format!("{units_dir}/d8.bin: {e}"))?,
    );
    let area = read_f32(&format!("{units_dir}/upstream_km2.bin"))?;
    let cell_km2 = (net.cell_m / 1000.0).powi(2);
    let acc = terrain::Grid::new(
        net.rows,
        net.cols,
        area.iter().map(|&a| f64::from(a) / cell_km2).collect(),
    );
    let n = net.reaches.len();
    let mut own: Vec<Vec<usize>> = Vec::new();
    for d in donors {
        let cell = terrain::snap_outlet(&acc, d.row, d.col, 10, d.area_km2 / cell_km2);
        let mask = terrain::catchment_mask(&dirs, cell);
        let mut inside = vec![(0usize, 0usize); n];
        for (&l, &m) in net.labels.iter().zip(&mask) {
            if l < n {
                inside[l].1 += 1;
                if m {
                    inside[l].0 += 1;
                }
            }
        }
        own.push(
            (0..n)
                .filter(|&u| 2 * inside[u].0 >= inside[u].1.max(1))
                .collect(),
        );
        println!(
            "donor {}: gauge snapped to {:.0} km2 (published {:.0}), {} units",
            d.name,
            acc.data[cell] * cell_km2,
            d.area_km2,
            own.last().map_or(0, Vec::len)
        );
    }
    let snapshot = own.clone();
    for (k, d) in donors.iter().enumerate() {
        if let Some(m) = &d.minus {
            let j = donors
                .iter()
                .position(|x| &x.name == m)
                .ok_or(format!("donor {}: no donor {m} to subtract", d.name))?;
            own[k].retain(|u| !snapshot[j].contains(u));
        }
    }
    Ok(own)
}

/// Attributes of every unit for the similarity: mean elevation (m), karst share, mean annual
/// precipitation (mm) and aridity (Penman-Monteith reference evapotranspiration over
/// precipitation), the latter two over `years`.
fn unit_attributes(
    net: &Network,
    dates: &[String],
    forcing: &[Vec<Forcing>],
    karst: &[f64],
    years: (i32, i32),
) -> Vec<Vec<f64>> {
    let n = net.reaches.len();
    let (mut p, mut e, mut count) = (vec![0.0; n], vec![0.0; n], 0usize);
    for (d, day) in dates.iter().zip(forcing) {
        let y = year_of(d);
        if y < years.0 || y > years.1 {
            continue;
        }
        count += 1;
        for (u, f) in day.iter().enumerate() {
            p[u] += f.precipitation;
            e[u] += f.pet;
        }
    }
    let per_year = 365.25 / count.max(1) as f64;
    (0..n)
        .map(|u| {
            vec![
                net.geometry[u].mean_elevation_m,
                karst[u],
                p[u] * per_year,
                e[u] / p[u].max(1e-9),
            ]
        })
        .collect()
}

pub fn regionalise(units_dir: &str, options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("country regionalise needs --{k}"))
    };
    let net = load_network(units_dir)?;
    let n = net.reaches.len();
    // Catchment donors take part in the similarity; parameter zones take their units after it.
    let all = read_donors(&need("donors")?)?;
    let catchment: Vec<usize> = (0..all.len())
        .filter(|&k| all[k].zone.is_none() && !all[k].chosen_only)
        .collect();
    let donors: Vec<&DonorSpec> = catchment.iter().map(|&k| &all[k]).collect();
    let zones: Vec<&DonorSpec> = all.iter().filter(|d| d.zone.is_some()).collect();
    let latitude = unit_latitude(&net, &need("latitude-raster")?)?;
    let (dates, forcing) = load_forcing(&need("forcing")?, &net, &latitude, &vec![false; n])?;
    let karst = karst_share_per_unit(&net.labels, n, &need("lithology")?, &need("karst-table")?)?;
    let attributes = unit_attributes(
        &net,
        &dates,
        &forcing,
        &karst,
        options.years("years", (1961, 2023))?,
    );
    let own = donor_footprints(
        units_dir,
        &net,
        &donors.iter().map(|d| (*d).clone()).collect::<Vec<_>>(),
    )?;
    let km = net.cell_m / 1000.0;
    let centres: Vec<(f64, f64)> = terrain::unit_centroids(&net.labels, net.cols, n)
        .into_iter()
        .map(|(r, c)| (c * km, r * km))
        .collect();
    let mut list = Vec::new();
    for (d, units) in donors.iter().zip(&own) {
        if units.is_empty() {
            return Err(format!("donor {} has no unit on the grid", d.name));
        }
        let total: f64 = units.iter().map(|&u| net.reaches[u].area_km2).sum();
        let mean = |f: &dyn Fn(usize) -> f64| {
            units
                .iter()
                .map(|&u| f(u) * net.reaches[u].area_km2)
                .sum::<f64>()
                / total
        };
        let attrs: Vec<f64> = (0..4).map(|k| mean(&|u| attributes[u][k])).collect();
        let centre = (mean(&|u| centres[u].0), mean(&|u| centres[u].1));
        println!(
            "donor {}: {:.0} km2, elevation {:.0} m, karst {:.2}, precipitation {:.0} mm, aridity {:.2}",
            d.name, total, attrs[0], attrs[1], attrs[2], attrs[3]
        );
        list.push(country::Donor {
            attributes: attrs,
            centre,
            units: units.clone(),
        });
    }
    let length_km: f64 = options.get("length-km", 100.0)?;
    // `--method proximity`: the nearest donor catchment only (the attributes left out), for
    // comparison with the similarity method.
    let assigned = match options.0.get("method").map_or("similarity", String::as_str) {
        "similarity" => country::assign_donors(&attributes, &centres, &list, length_km),
        "proximity" => {
            let blank: Vec<country::Donor> = list
                .iter()
                .map(|d| country::Donor {
                    attributes: Vec::new(),
                    ..d.clone()
                })
                .collect();
            country::assign_donors(&vec![Vec::new(); n], &centres, &blank, length_km)
        }
        other => return Err(format!("unknown --method {other:?}")),
    };
    // Indices into the whole list; then the zones (in the order of the table, none may overlap).
    let mut assigned: Vec<usize> = assigned.iter().map(|&k| catchment[k]).collect();
    let mut zoned = vec![false; n];
    for z in &zones {
        let k = all.iter().position(|d| d.name == z.name).expect("listed");
        let units = zone_units(units_dir, &net, z)?;
        if let Some(u) = (0..n).find(|&u| units[u] && zoned[u]) {
            return Err(format!("unit {u} lies in two zones"));
        }
        if !std::path::Path::new(&z.params).exists() {
            println!(
                "zone {}: no parameter file {} yet (step zones): its {} units keep their donors",
                z.name,
                z.params,
                units.iter().filter(|&&t| t).count()
            );
            continue;
        }
        for u in (0..n).filter(|&u| units[u]) {
            assigned[u] = k;
            zoned[u] = true;
        }
    }
    // `--assigned CSV` (`unit,donor`): the sets chosen by the gauges (`pipeline/parameter_sets.py`)
    // replace the choice by similarity for the units it lists.
    if let Some(path) = options.0.get("assigned") {
        let mut changed = 0;
        for row in read_csv(path)? {
            let u = field(&row, "unit")? as usize;
            let name = row.get("donor").ok_or(format!("{path}: no column donor"))?;
            let k = all
                .iter()
                .position(|d| &d.name == name)
                .ok_or(format!("{path}: unknown donor {name}"))?;
            let slot = assigned
                .get_mut(u)
                .ok_or(format!("{path}: unit {u} out of range"))?;
            changed += usize::from(*slot != k);
            *slot = k;
        }
        println!("{changed} of {n} units take another set than by similarity ({path})");
    }
    let donors = &all;
    let total: f64 = net.reaches.iter().map(|r| r.area_km2).sum();
    for (k, d) in donors.iter().enumerate() {
        // Folded from +0 (an empty float sum is -0).
        let area: f64 = (0..n)
            .filter(|&u| assigned[u] == k)
            .map(|u| net.reaches[u].area_km2)
            .fold(0.0, |a, b| a + b);
        println!(
            "{}: {:.1} % of the area ({:.0} km2)",
            d.name,
            100.0 * area / total,
            area
        );
    }
    let out = need("out")?;
    let mut text = String::from("unit,donor,elevation_m,karst_share,precipitation_mm,aridity\n");
    for u in 0..n {
        let a = &attributes[u];
        text.push_str(&format!(
            "{u},{},{:.1},{:.4},{:.1},{:.4}\n",
            donors[assigned[u]].name, a[0], a[1], a[2], a[3]
        ));
    }
    fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
    // The pattern level of every set (empty: the mean over its units) and its velocity reference
    // area; the game applies both as `country run` does.
    let levels = pattern_levels(units_dir, &net, donors, options)?;
    // Basin-wide parameters (frozen ground, the glacier layer's melt and rain/snow partition): the
    // donor named by `--basin-params` (the glacier donor), else the zone of most units.
    let most = match options.0.get("basin-params") {
        Some(name) => donors
            .iter()
            .position(|d| &d.name == name)
            .ok_or(format!("--basin-params: no donor {name}"))?,
        None => (0..donors.len())
            .max_by_key(|&k| assigned.iter().filter(|&&a| a == k).count())
            .expect("donors"),
    };
    // The Muskingum-Cunge threshold of the run goes with them (`channel_routing_km2`).
    let mut basin_text = fs::read_to_string(&donors[most].params)
        .map_err(|e| format!("{}: {e}", donors[most].params))?;
    let channel: f64 = options.get("channel-routing-km2", DEFAULT_CHANNEL_ROUTING_KM2)?;
    if channel > 0.0 {
        if !basin_text.ends_with('\n') {
            basin_text.push('\n');
        }
        basin_text.push_str(&format!("channel_routing_km2 = {channel}\n"));
        if options.get::<u8>("local-store", DEFAULT_LOCAL_STORE)? != 0 {
            basin_text.push_str("local_store = 1\n");
            let exponent: f64 = options.get("local-store-exponent", 0.0)?;
            if exponent > 0.0 {
                basin_text.push_str(&format!("local_store_exponent = {exponent}\n"));
            }
        }
    }
    let folder = write_parameter_zones(&out, donors, &levels, &assigned, &basin_text)?;
    println!(
        "wrote {out} and the parameter zones in {}",
        folder.display()
    );
    Ok(())
}

/// Writes the assignment as parameter zones, the form the game package takes (`upstream_godot::package`):
/// zones.csv, unit_zones.csv, zones/<donor>.txt, and the basin-wide params-basin-karst.txt. They go beside the
/// table `out`: into the units folder in the build of a country, where the export reads them, and nowhere near it in
/// a trial that writes its table elsewhere. Returns the folder.
fn write_parameter_zones(
    out: &str,
    donors: &[DonorSpec],
    levels: &[Option<basin::PatternLevel>],
    assigned: &[usize],
    basin_text: &str,
) -> Result<PathBuf, String> {
    let folder = Path::new(out)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let write = |name: &str, text: &str| {
        let path = folder.join(name);
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    fs::create_dir_all(folder.join("zones")).map_err(|e| e.to_string())?;
    let mut zones = String::from(
        "zone,params,pet,aquifer_level_log10_k,aquifer_level_porosity,aquifer_log10_k_min,\
         aquifer_log10_k_max,aquifer_porosity_min,aquifer_porosity_max,velocity_reference_km2\n",
    );
    for (d, level) in donors.iter().zip(levels) {
        if d.zone.is_some() && !std::path::Path::new(&d.params).exists() {
            continue;
        }
        let file = format!("zones/{}.txt", d.name);
        fs::copy(&d.params, folder.join(&file)).map_err(|e| format!("{}: {e}", d.params))?;
        let text = |v: Option<f64>| v.map_or(String::new(), |x| format!("{x}"));
        let (lk, por, k0, k1, p0, p1) = (
            text(level.map(|l| l.log10_conductivity_ms)),
            text(level.map(|l| l.porosity)),
            text(level.and_then(|l| l.log10_range).map(|r| r.0)),
            text(level.and_then(|l| l.log10_range).map(|r| r.1)),
            text(level.and_then(|l| l.porosity_range).map(|r| r.0)),
            text(level.and_then(|l| l.porosity_range).map(|r| r.1)),
        );
        zones.push_str(&format!(
            "{},{file},{},{lk},{por},{k0},{k1},{p0},{p1},{}\n",
            d.name,
            if d.hargreaves { "hargreaves" } else { "pm" },
            d.velocity_reference_km2
        ));
    }
    write("zones.csv", &zones)?;
    let mut map = String::from("unit,zone\n");
    for (u, &k) in assigned.iter().enumerate() {
        map.push_str(&format!("{u},{}\n", donors[k].name));
    }
    write("unit_zones.csv", &map)?;
    write("params-basin-karst.txt", basin_text)?;
    Ok(folder)
}

/// Reads a `date,value` CSV aligned to `dates` (NaN where missing).
fn aligned(path: &str, dates: &[String]) -> Result<Vec<f64>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut by_date: BTreeMap<&str, f64> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let mut f = line.split(',');
        if let (Some(d), Some(v)) = (f.next(), f.next())
            && let Ok(v) = v.trim().parse::<f64>()
        {
            by_date.insert(d.trim(), v);
        }
    }
    Ok(dates
        .iter()
        .map(|d| by_date.get(d.as_str()).copied().unwrap_or(f64::NAN))
        .collect())
}

/// `country boundaries --cuts <csv> --dates <dates.txt> --out <dir>`: the inflow series of every cut
/// (`name,reach,neighbour,plus,minus,scale`, gauge files `;`-separated; the first row of a name is the
/// primary series, later rows of the same name fallbacks in order, see the module documentation) as
/// `<dir>/<name>.csv` (`date,q_m3s` on the given dates, empty where no gauge pair has a value) and the
/// standard boundary table `<dir>/boundaries.csv` (`docs/modules/boundaries.md`), so the catchment
/// tools and the game package read the cuts like any other boundary inflow.
pub fn boundaries(options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("country boundaries needs --{k}"))
    };
    let dates: Vec<String> = fs::read_to_string(need("dates")?)
        .map_err(|e| e.to_string())?
        .lines()
        .map(str::to_string)
        .collect();
    let out = need("out")?;
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    // Rows grouped by cut name, in the order of first appearance.
    let mut cuts: Vec<(String, Vec<BTreeMap<String, String>>)> = Vec::new();
    for row in read_csv(&need("cuts")?)? {
        let name = row.get("name").cloned().unwrap_or_default();
        match cuts.iter_mut().find(|(n, _)| *n == name) {
            Some((_, rows)) => rows.push(row),
            None => cuts.push((name, vec![row])),
        }
    }
    let mut table = String::from("name,kind,reach,neighbour,series\n");
    for (name, rows) in &cuts {
        let text =
            |row: &BTreeMap<String, String>, k: &str| row.get(k).cloned().unwrap_or_default();
        let files = |row: &BTreeMap<String, String>, k: &str| -> Result<Vec<Vec<f64>>, String> {
            text(row, k)
                .split(';')
                .filter(|s| !s.is_empty())
                .map(|f| aligned(f, &dates))
                .collect()
        };
        let pair = |row: &BTreeMap<String, String>| -> Result<Option<Vec<f64>>, String> {
            let plus = files(row, "plus")?;
            if plus.is_empty() {
                return Ok(None);
            }
            Ok(Some(boundary::combine_series(&plus, &files(row, "minus")?)))
        };
        let Some(mut series) = pair(&rows[0])? else {
            continue;
        };
        let mut notes = Vec::new();
        for (level, row) in rows.iter().enumerate().skip(1) {
            let Some(mut fallback) = pair(row)? else {
                continue;
            };
            let scale = match text(row, "scale").trim() {
                "" => 1.0,
                "fit" => boundary::fit_scale(&series, &fallback).ok_or(format!(
                    "cut {name}: fallback {level} has no common days to fit its scale"
                ))?,
                v => v
                    .parse::<f64>()
                    .map_err(|_| format!("cut {name}: bad scale {v:?}"))?,
            };
            for v in &mut fallback {
                *v *= scale;
            }
            let taken = boundary::fill_from(&mut series, &fallback);
            notes.push(format!("{taken} from fallback {level} (scale {scale:.3})"));
        }
        let mut csv = String::from("date,q_m3s\n");
        for (d, v) in dates.iter().zip(&series) {
            if v.is_finite() {
                csv.push_str(&format!("{d},{v:.3}\n"));
            }
        }
        fs::write(format!("{out}/{name}.csv"), csv).map_err(|e| e.to_string())?;
        let valid = series.iter().filter(|v| v.is_finite()).count();
        println!(
            "cut {name}: {valid} of {} days with data{}",
            dates.len(),
            if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join(", "))
            }
        );
        table.push_str(&format!(
            "{name},observed,{},{},{name}.csv\n",
            text(&rows[0], "reach"),
            text(&rows[0], "neighbour")
        ));
    }
    fs::write(format!("{out}/boundaries.csv"), table).map_err(|e| e.to_string())?;
    Ok(())
}

/// The country model with every unit's donor parameters, boundary inflows attached.
pub(crate) struct Model {
    pub(crate) basin: Basin,
    pub(crate) dates: Vec<String>,
    pub(crate) forcing: Vec<Vec<Forcing>>,
    /// Weather of the units with ice for the radiation glacier model.
    pub(crate) glacier_weather: Option<GlacierWeather>,
    donor_of_unit: Vec<usize>,
    donor_names: Vec<String>,
    /// Lakes and reservoirs of the region table (`--waterbodies`), placed from their
    /// construction year as in the game (`upstream_sim::waterbodies::WaterbodySchedule`).
    waterbodies: Option<upstream_sim::waterbodies::WaterbodySchedule>,
}

/// Parameters of one donor or zone: land (with the layered soil when the file has it), flow
/// velocity, aquifer and karst.
#[derive(Clone, Debug)]
pub(crate) struct ParamSet {
    pub(crate) basin: BasinParams,
    pub(crate) aquifer: AquiferParams,
    pub(crate) karst: upstream_sim::karst::KarstParams,
}

impl ParamSet {
    /// Reads a calibrated parameter file (the order of `basin`).
    pub(crate) fn read(path: &str) -> Result<Self, String> {
        let x = parameter_vector(path, true, true)?;
        let (mut basin, aquifer) = decode(&x, true);
        // The layered soil of a set calibrated with it (`soil_layers = 1`, docs/modules/soil.md).
        basin.land.layers = crate::soil_layers_of(path)?;
        Ok(Self {
            basin,
            aquifer: aquifer.ok_or("donor without aquifer parameters")?,
            karst: decode_karst(&x),
        })
    }
}

/// Upstream area from which the reaches of the country model route by Muskingum-Cunge with
/// celerity and diffusion from the channel geometry instead of linear reservoirs with their
/// set's calibrated velocity, km2 (`docs/modules/country.md`, 1.3).
pub(crate) const DEFAULT_CHANNEL_ROUTING_KM2: f64 = 2500.0;

/// Default of `--local-store` (0: every reach routes its own runoff with the water from upstream).
pub(crate) const DEFAULT_LOCAL_STORE: u8 = 0;

/// The inputs of the country model, loaded once: the network, the forcing, the parameter sets of
/// the donors and zones with every unit's set, karst shares, the aquifer pattern, the glacier
/// layer and the boundary inflows. [`Inputs::basin`] assembles a model from them, for the whole
/// domain or a part, optionally with one set replaced (the zone calibration, `country_zone.rs`).
pub(crate) struct Inputs {
    /// The hourly step on every unit (`--hourly CASCADE_TOML`, the game's model).
    hourly: Option<upstream_sim::rain_cascade::CascadeParams>,
    /// Seed of its hourly rain (`--hourly-seed N`, default the game's).
    hourly_seed: u64,
    pub(crate) net: Network,
    pub(crate) dates: Vec<String>,
    pub(crate) forcing: Vec<Vec<Forcing>>,
    pub(crate) names: Vec<String>,
    /// Parameter set of every donor and zone (`None`: a zone whose file does not exist yet).
    sets: Vec<Option<ParamSet>>,
    pub(crate) unit_set: Vec<usize>,
    karst_share: Vec<f64>,
    /// Share of every unit in the classes of the percolation table and their weighted capacity
    /// (`--percolation-table`; `None`: the donors' percolation everywhere).
    percolation: Option<(Vec<f64>, Vec<f64>)>,
    /// Factor on the precipitation corrections of every unit (`--precipitation-factors CSV`,
    /// `unit,factor`; `pipeline/precipitation_factors.py`).
    precipitation_factor: Option<Vec<f64>>,
    /// Height bands of every unit for snow and rain (`--height-bands CSV`).
    height_bands: Option<Vec<Vec<upstream_sim::land::HeightBand>>>,
    /// Ground of every unit whose storage spills late (`--late-ground CSV`).
    late_ground: Option<Vec<Option<(upstream_sim::land::LateGround, Option<f64>)>>>,
    pattern: Option<basin::AquiferPattern>,
    /// Pattern level of every donor's calibration catchment (`None` for zones).
    levels: Vec<Option<basin::PatternLevel>>,
    /// Velocity reference area of every set and of the zone in calibration, km2; `None`: every reach
    /// takes its set's calibrated velocity (`--downstream-velocity 0`).
    velocity_reference_km2: Option<Vec<f64>>,
    /// Upstream area from which reaches route by Muskingum-Cunge, km2 (`--channel-routing-km2`,
    /// 0 for none; `upstream_sim::channel`).
    channel_routing_km2: Option<f64>,
    /// The own runoff of every routed reach passes its local store first (`--local-store 1`,
    /// `river::RiverNetwork::set_local_store`).
    local_store: bool,
    /// Exponent of the velocity of the local stores on their flow (`--local-store-exponent`, `river::local_store_day`).
    local_exponent: f64,
    /// The basin-wide glacier layer and the land parameters of its donor.
    glaciers: Option<(upstream_sim::glacier_layer::GlacierLayer, BasinParams)>,
    /// Weather of the units with ice when the glacier donor selects the radiation model.
    pub(crate) glacier_weather: Option<GlacierWeather>,
    boundaries: Vec<BoundaryInflow>,
}

impl Inputs {
    /// Area mean of the specific-yield ranges of the units with `take[unit]` that the lithology map
    /// covers (`basin::AquiferPattern::mean_specific_yield_range`); `None` without ranges or units.
    pub(crate) fn specific_yield_range(&self, take: &[bool]) -> Option<(f64, f64)> {
        let area: Vec<f64> = self.net.reaches.iter().map(|r| r.area_km2).collect();
        self.pattern
            .as_ref()?
            .mean_specific_yield_range(&area, |i| take.get(i).copied().unwrap_or(false))
    }
}

/// Loads the country model's inputs. `zone`: the units of a zone being calibrated and whether its
/// set takes Hargreaves PET; those units take that PET whatever donor `--unit-donors` names.
pub(crate) fn load_inputs(
    units_dir: &str,
    options: &Options,
    net: Network,
    zone: Option<(&[bool], bool, f64)>,
) -> Result<Inputs, String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("country run needs --{k}"))
    };
    let n = net.reaches.len();
    let donors = read_donors(&need("donors")?)?;
    let names: Vec<String> = donors.iter().map(|d| d.name.clone()).collect();
    let mut unit_set = vec![usize::MAX; n];
    for row in read_csv(&need("unit-donors")?)? {
        let u = field(&row, "unit")? as usize;
        let name = row.get("donor").ok_or("unit-donors: missing donor")?;
        unit_set[u] = names
            .iter()
            .position(|d| d == name)
            .ok_or(format!("unit {u}: unknown donor {name}"))?;
    }
    if unit_set.contains(&usize::MAX) {
        return Err("unit-donors does not cover every unit".into());
    }
    let latitude = unit_latitude(&net, &need("latitude-raster")?)?;
    let hargreaves: Vec<bool> = (0..n)
        .map(|u| match zone {
            Some((in_zone, h, _)) if in_zone[u] => h,
            _ => donors[unit_set[u]].hargreaves,
        })
        .collect();
    let (dates, forcing) = load_forcing(&need("forcing")?, &net, &latitude, &hargreaves)?;
    let karst_share =
        karst_share_per_unit(&net.labels, n, &need("lithology")?, &need("karst-table")?)?;
    let percolation = match options.0.get("percolation-table") {
        Some(t) => Some(crate::percolation_per_unit(
            &net.labels,
            n,
            &need("lithology")?,
            t,
        )?),
        None => None,
    };
    let precipitation_factor = match options.0.get("precipitation-factors") {
        Some(path) => {
            let mut factor = vec![f64::NAN; n];
            for row in read_csv(path)? {
                *factor
                    .get_mut(field(&row, "unit")? as usize)
                    .ok_or(format!("{path}: unit out of range"))? = field(&row, "factor")?;
            }
            if factor.iter().any(|f| !f.is_finite()) {
                return Err(format!("{path} does not cover every unit"));
            }
            Some(factor)
        }
        None => None,
    };
    let height_bands = match options.0.get("height-bands") {
        Some(path) => {
            let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            Some(
                upstream_sim::land::parse_height_bands(&text, n)
                    .map_err(|e| format!("{path}: {e}"))?,
            )
        }
        None => None,
    };
    let late_ground = match options.0.get("late-ground") {
        Some(path) => {
            let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            Some(
                upstream_sim::land::parse_late_ground(&text, n)
                    .map_err(|e| format!("{path}: {e}"))?,
            )
        }
        None => None,
    };
    let pattern = match options.0.get("aquifer-table") {
        Some(t) => Some(aquifer_pattern_per_unit(
            &net.labels,
            n,
            &need("lithology")?,
            t,
        )?),
        None => None,
    };
    // The level of the map pattern at which each donor's aquifer values hold: the mean over its own
    // calibration catchment (zones: over their units, in `build_aquifer_zoned`).
    let levels = pattern_levels(units_dir, &net, &donors, options)?;
    // A zone's file may not exist before its calibration; it is needed once a unit takes it.
    let sets: Vec<Option<ParamSet>> = donors
        .iter()
        .map(
            |d| match (&d.zone, std::path::Path::new(&d.params).exists()) {
                (Some(_), false) => Ok(None),
                _ => ParamSet::read(&d.params).map(Some),
            },
        )
        .collect::<Result<_, String>>()?;

    // Glaciers (`--glaciers` band table on the units, `--glacier-donor`: the donor whose glacier
    // parameters and land parameters the basin-wide glacier layer takes).
    let mut glacier_weather = None;
    let glaciers = match options.0.get("glaciers") {
        Some(bands) => {
            let donor = need("glacier-donor")?;
            let k = names
                .iter()
                .position(|n| *n == donor)
                .ok_or(format!("no donor {donor}"))?;
            let land = sets[k]
                .as_ref()
                .ok_or(format!("glacier donor {donor} has no parameter file"))?
                .basin
                .clone();
            let mut map = BTreeMap::new();
            map.insert("glaciers".to_string(), bands.clone());
            map.insert("params".to_string(), donors[k].params.clone());
            // Observed ice albedo series of a donor fitted with one (`--glacier-albedo`), and the
            // year of the survey until which the geometry is held (else from `glaciers.json`).
            for key in ["glacier-albedo", "glacier-hold-until"] {
                if let Some(value) = options.0.get(key) {
                    map.insert(key.to_string(), value.clone());
                }
            }
            let setup = crate::glacier_cmd::GlacierSetup::from_options(&Options(map))?
                .ok_or("no glacier setup")?;
            let given = crate::read_named_values(&donors[k].params)?;
            if given.contains_key("glacier_albedo_weight") && setup.ice_albedo.is_none() {
                return Err(format!(
                    "the glacier donor {donor} was fitted with an observed ice albedo series; pass it \
                     with --glacier-albedo"
                ));
            }
            let v: Vec<f64> = setup
                .bounds()
                .iter()
                .map(|(name, _, _, start)| given.get(*name).copied().unwrap_or(*start))
                .collect();
            let layer = setup.layer_for(
                latitude.clone(),
                net.geometry.iter().map(|g| g.mean_elevation_m).collect(),
                net.reaches.iter().map(|r| r.area_km2).collect(),
                &v,
                &land.land,
                None,
            )?;
            let ice: f64 = (0..n)
                .map(|u| layer.share(u) * net.reaches[u].area_km2)
                .sum();
            println!(
                "glaciers: {ice:.0} km2 of ice, parameters of {donor}, {} model{}",
                if setup.radiation() {
                    "radiation"
                } else {
                    "temperature-index"
                },
                layer.survey_year.map_or(String::new(), |y| format!(
                    ", geometry held until the survey of {y}"
                ))
            );
            if setup.radiation() {
                // Daily weather of the units with ice for the radiation model (the forcing
                // package values, as in the calibration run of the donor).
                let units: Vec<usize> = (0..n).filter(|&u| layer.glaciers[u].is_some()).collect();
                glacier_weather = Some(load_glacier_weather(
                    &need("forcing")?,
                    &net,
                    &units,
                    dates.len(),
                )?);
            }
            Some((layer, land))
        }
        None => None,
    };

    // Boundary inflows of the cuts (standard table of `docs/modules/boundaries.md`, written by
    // `country boundaries`).
    let mut boundaries = Vec::new();
    if let Some(path) = options.0.get("boundaries") {
        let doy: Vec<u32> = dates
            .iter()
            .map(|d| day_of_year(d))
            .collect::<Result<_, _>>()?;
        let base = std::path::Path::new(path)
            .parent()
            .map_or(String::new(), |p| p.display().to_string());
        for row in boundary::parse_table(&fs::read_to_string(path).map_err(|e| e.to_string())?)? {
            let series = aligned(&format!("{base}/{}", row.series), &dates)?;
            let mut inflow =
                BoundaryInflow::from_series(&row.name, row.kind, row.reach, &series, &doy);
            if let Some(n) = &row.neighbour {
                inflow = inflow.from_neighbour(n);
            }
            let valid: Vec<f64> = series.iter().copied().filter(|v| v.is_finite()).collect();
            println!(
                "boundary {} into unit {}: mean {:.1} m3/s, {} gap days filled",
                row.name,
                row.reach,
                valid.iter().sum::<f64>() / valid.len().max(1) as f64,
                inflow.filled_days
            );
            boundaries.push(inflow);
        }
    }
    let hourly = match options.0.get("hourly") {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            Some(upstream_sim::rain_cascade::CascadeParams::from_toml(&text)?)
        }
        None => None,
    };
    Ok(Inputs {
        hourly,
        hourly_seed: options.get("hourly-seed", crate::HOURLY_SEED)?,
        net,
        dates,
        forcing,
        names,
        sets,
        unit_set,
        karst_share,
        percolation,
        precipitation_factor,
        height_bands,
        late_ground,
        pattern,
        levels,
        velocity_reference_km2: (options.get::<u8>("downstream-velocity", 1)? != 0).then(|| {
            donors
                .iter()
                .map(|d| d.velocity_reference_km2)
                .chain(zone.map(|z| z.2))
                .collect()
        }),
        channel_routing_km2: Some(
            options.get::<f64>("channel-routing-km2", DEFAULT_CHANNEL_ROUTING_KM2)?,
        )
        .filter(|&a| a > 0.0),
        local_store: options.get::<u8>("local-store", DEFAULT_LOCAL_STORE)? != 0,
        local_exponent: options.get("local-store-exponent", 0.0)?,
        glaciers,
        glacier_weather,
        boundaries,
    })
}

impl Inputs {
    /// The model of the units `subset` (all units with `None`; a subset must hold every unit
    /// upstream of its units, and its rivers end where they leave it), every unit with its set,
    /// the units `in_zone` with `zone` instead when given. The aquifer is built for the whole
    /// domain and then cut to the subset, so each set's aquifer level and the map pattern are the
    /// same as in the whole model; lateral groundwater flow across the subset's edge is left out.
    /// A subset model has no glaciers (it refuses units with more than [`MAX_PART_ICE`] of ice).
    pub(crate) fn basin(
        &self,
        zone: Option<&ParamSet>,
        in_zone: &[bool],
        subset: Option<&[usize]>,
    ) -> Result<Basin, String> {
        let net = &self.net;
        let n = net.reaches.len();
        let extra = self.sets.len();
        let sel: Vec<usize> = (0..n)
            .map(|u| match zone {
                Some(_) if in_zone[u] => extra,
                _ => self.unit_set[u],
            })
            .collect();
        let fallback = self
            .sets
            .iter()
            .flatten()
            .next()
            .or(zone)
            .ok_or("no parameter set")?;
        let mut list: Vec<&ParamSet> = self
            .sets
            .iter()
            .map(|s| s.as_ref().unwrap_or(fallback))
            .collect();
        list.push(zone.unwrap_or(fallback));
        if let Some(u) = (0..n).find(|&u| sel[u] < extra && self.sets[sel[u]].is_none()) {
            return Err(format!(
                "unit {u}: zone {} has no parameter file yet",
                self.names[sel[u]]
            ));
        }
        let aquifers: Vec<AquiferParams> = list.iter().map(|s| s.aquifer.clone()).collect();
        let full = basin::build_aquifer_zoned(
            &net.reaches,
            &net.geometry,
            net.links.clone(),
            &aquifers,
            &sel,
            self.pattern.as_ref(),
            // The replaced set (a zone in calibration) takes the mean over its units.
            &self
                .levels
                .iter()
                .copied()
                .chain(std::iter::once(None))
                .collect::<Vec<_>>(),
        );
        let all: Vec<usize> = (0..n).collect();
        let units = subset.unwrap_or(&all);
        let mut new_index = vec![usize::MAX; n];
        for (k, &u) in units.iter().enumerate() {
            new_index[u] = k;
        }
        let reaches: Vec<Reach> = units
            .iter()
            .map(|&u| {
                let mut r = net.reaches[u].clone();
                r.downstream = r
                    .downstream
                    .filter(|&d| new_index[d] != usize::MAX)
                    .map(|d| new_index[d]);
                r
            })
            .collect();
        let set = |k: usize| list[sel[units[k]]];
        let mut model = Basin::new(
            reaches,
            set(0).basin.clone(),
            initial_state(&set(0).basin.land),
        );
        model.columns = (0..units.len())
            .map(|k| initial_state(&set(k).basin.land))
            .collect();
        model.unit_land = Some(
            (0..units.len())
                .map(|k| {
                    let mut land = set(k).basin.land.clone();
                    if let Some((share, value)) = &self.percolation {
                        land.percolation = upstream_sim::land::blended_percolation(
                            land.percolation,
                            share[units[k]],
                            value[units[k]],
                        );
                    }
                    if let Some(factor) = &self.precipitation_factor {
                        land.scale_precipitation(factor[units[k]]);
                    }
                    if let Some(bands) = &self.height_bands {
                        land.bands = bands[units[k]].clone();
                    }
                    if let Some(late) = self.late_ground.as_ref().and_then(|l| l[units[k]]) {
                        land.set_late_ground(late);
                    }
                    land
                })
                .collect(),
        );
        // The calibrated velocity holds up to the set's reference area; larger reaches take the
        // downstream hydraulic geometry (docs/modules/country.md, 1.3).
        model.river.reach_velocity_ms = Some(
            (0..units.len())
                .map(|k| {
                    let v = set(k).basin.velocity_ms;
                    match &self.velocity_reference_km2 {
                        Some(r) => upstream_sim::river::downstream_velocity(
                            v,
                            net.upstream_km2[units[k]],
                            r.get(sel[units[k]]).copied().unwrap_or(0.0),
                        ),
                        None => v,
                    }
                })
                .collect(),
        );
        let cells: Vec<_> = units.iter().map(|&u| full.cells[u].clone()).collect();
        let links: Vec<Link> = full
            .links
            .iter()
            .filter(|l| new_index[l.a] != usize::MAX && new_index[l.b] != usize::MAX)
            .map(|l| Link {
                a: new_index[l.a],
                b: new_index[l.b],
                ..l.clone()
            })
            .collect();
        let heads = units.iter().map(|&u| full.head[u]).collect();
        model = model.with_aquifer(upstream_sim::groundwater::Aquifer::new(cells, links, heads));
        let mut k = Karst::new(
            set(0).karst.clone(),
            units.iter().map(|&u| self.karst_share[u]).collect(),
        );
        k.unit_params = Some((0..units.len()).map(|j| set(j).karst.clone()).collect());
        model = model.with_karst(k);
        if let Some((layer, land)) = &self.glaciers {
            if subset.is_none() {
                // The layer's rain/snow partition follows the basin-wide land parameters.
                model.params = land.clone();
                model = model.with_glaciers(layer.clone());
            } else if let Some(&u) = (units.iter()).find(|&&u| layer.share(u) > MAX_PART_ICE) {
                return Err(format!(
                    "unit {u} of the part has glaciers on {:.1} % of its area",
                    100.0 * layer.share(u)
                ));
            }
        }
        let inflows: Vec<BoundaryInflow> = self
            .boundaries
            .iter()
            .filter(|b| new_index[b.reach] != usize::MAX)
            .map(|b| {
                let mut b = b.clone();
                b.reach = new_index[b.reach];
                b
            })
            .collect();
        if !inflows.is_empty() {
            model = model.with_boundary(BoundaryInflows::new(inflows));
        }
        if let Some(a) = self.channel_routing_km2 {
            let outlet: Vec<f64> = units
                .iter()
                .map(|&u| net.geometry[u].outlet_elevation_m)
                .collect();
            model.river.set_channel_routing(Some(a), &outlet);
            model.river.set_local_store(self.local_store);
            model.river.set_local_exponent(self.local_exponent);
        }
        let positions: Vec<(f64, f64)> = units.iter().map(|&u| net.positions_km[u]).collect();
        crate::attach_hourly(&mut model, self.hourly.as_ref(), &positions);
        if let Some(sd) = model.subdaily.as_mut() {
            sd.seed = self.hourly_seed;
        }
        Ok(model)
    }
}

fn build_model(
    units_dir: &str,
    options: &Options,
    net: Network,
) -> Result<(Model, Network), String> {
    let mut inputs = load_inputs(units_dir, options, net, None)?;
    let n = inputs.net.reaches.len();
    let basin = inputs.basin(None, &vec![false; n], None)?;
    let mut model = Model {
        basin,
        dates: std::mem::take(&mut inputs.dates),
        forcing: std::mem::take(&mut inputs.forcing),
        glacier_weather: inputs.glacier_weather.take(),
        donor_of_unit: inputs.unit_set.clone(),
        donor_names: inputs.names.clone(),
        waterbodies: None,
    };
    // Lakes, reservoirs and transfer tunnels: the bodies that exist in the first forcing year are
    // placed before the spin-up, the later dams in their construction year, empty.
    let n = model.basin.river.reaches.len();
    if let Some(mut schedule) = load_waterbodies(options, n, None)? {
        let first = year_of(model.dates.first().ok_or("no forcing days")?);
        schedule.place_due(&mut model.basin, first, first);
        println!(
            "water bodies: {} of {} placed at the start ({first}), the others from their construction year; {} transfer tunnels",
            schedule.placed_count(),
            schedule.records.len(),
            schedule.diversions.len()
        );
        model.waterbodies = Some(schedule);
    }
    // River leakage into the aquifer cells below the rivers (`--river-leakage TABLE`, the
    // `[river_leakage]` table of regions/common/groundwater.toml; docs/modules/groundwater.md).
    if let Some(path) = options.0.get("river-leakage") {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let exchanges = upstream_sim::exchanges::ExchangeParams::from_toml(&text)?;
        model.basin.glacier_aquifer_share = exchanges.glacier_runoff_aquifer_share;
        model.basin.karst_spring_aquifer_share = exchanges.karst_spring_aquifer_share;
        model.basin.wetland_bottom_conductivity_ms = exchanges.wetland_bottom_conductivity_ms;
        model.basin.wetland_bottom_thickness_m = exchanges.wetland_bottom_thickness_m;
        if let Some(p) = upstream_sim::river_leakage::LeakageParams::from_toml_enabled(&text)? {
            if model.basin.aquifer.is_none() {
                return Err("--river-leakage needs the aquifer".into());
            }
            println!(
                "river leakage: riverbed conductivity {:.1e} m/s, thickness {} m",
                p.bed_conductivity_ms, p.bed_thickness_m
            );
            let units = model.basin.columns.len();
            model.basin.river_leakage =
                Some(upstream_sim::river_leakage::RiverLeakage::new(p, units));
        }
    }
    Ok((model, inputs.net))
}

/// Lakes and reservoirs (`--waterbodies TABLE`, the region table of the `waterbodies` step) and
/// the transfer tunnels into them (`--diversions TABLE`, `supply` step) as a schedule that places
/// them as the game does (`upstream_godot::landscape`); `None` without `--waterbodies`. With
/// `subset` (the units of a part of the domain, in order) the units are renumbered to the part and
/// the bodies and tunnels outside it are left out.
pub(crate) fn load_waterbodies(
    options: &Options,
    units: usize,
    subset: Option<&[usize]>,
) -> Result<Option<upstream_sim::waterbodies::WaterbodySchedule>, String> {
    let Some(path) = options.0.get("waterbodies") else {
        return Ok(None);
    };
    let mut records = upstream_sim::waterbodies::Record::parse_table(
        &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
    )?;
    if let Some(r) = records.iter().find(|r| !r.dropped && r.unit >= units) {
        return Err(format!(
            "{path}: water body {} in unit {} outside the network",
            r.id, r.unit
        ));
    }
    let mut tunnels = match options.0.get("diversions") {
        Some(p) => upstream_sim::diversion::Diversion::parse_table(
            &fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?,
            units,
        )?,
        None => Vec::new(),
    };
    if let Some(part) = subset {
        let mut index = vec![usize::MAX; units];
        for (k, &u) in part.iter().enumerate() {
            index[u] = k;
        }
        records.retain(|r| index[r.unit] != usize::MAX);
        for r in &mut records {
            r.unit = index[r.unit];
        }
        tunnels.retain(|d| index[d.from] != usize::MAX && index[d.to] != usize::MAX);
        for d in &mut tunnels {
            (d.from, d.to) = (index[d.from], index[d.to]);
        }
    }
    Ok(Some(
        upstream_sim::waterbodies::WaterbodySchedule::new(records).with_diversions(tunnels),
    ))
}

/// Relative change of the active storage between two cycles at which the spin-up stops, and the
/// cycle cap: the values of the game (`upstream_godot::game`), so the country runs and the game
/// package start from the same kind of state.
pub(crate) const SPINUP_TOLERANCE: f64 = 0.01;
pub(crate) const MAX_SPINUP_CYCLES: usize = 40;

/// Spins the model up before its first day (`--spinup-years N`, default 1, 0 for none): cycles of
/// the first N calendar years of forcing until the active storage settles, with the aquifer heads
/// started from the steady state of a cycle's mean recharge (`Basin::spin_up`). The glaciers keep
/// their inventory geometry through the spin-up, as in the game.
fn spin_up(model: &mut Model, options: &Options) -> Result<(), String> {
    let years: i32 = options.get("spinup-years", 1)?;
    if years <= 0 {
        return Ok(());
    }
    let first = year_of(model.dates.first().ok_or("no forcing days")?);
    let days = model
        .dates
        .iter()
        .take_while(|d| year_of(d) < first + years)
        .count();
    let started = std::time::Instant::now();
    crate::glacier_cmd::set_date(&mut model.basin, &model.dates[0]);
    let glaciers = model.basin.glaciers.take();
    let s = model
        .basin
        .spin_up(&model.forcing[..days], SPINUP_TOLERANCE, MAX_SPINUP_CYCLES);
    model.basin.glaciers = glaciers;
    println!(
        "spin-up over {years} year(s): {} cycles, converged {}, last change {:.2} mm, {} steady starts{}; {:.1} s",
        s.cycles,
        s.converged,
        s.last_change_mm,
        s.steady_starts,
        s.steady.map_or(String::new(), |st| format!(
            " (last: {} steps, storage error {:.3} mm, flux imbalance {:.1e})",
            st.steps, st.error_mm, st.imbalance
        )),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

/// Daily weather of the units with ice for the radiation glacier model: `(units, values)` with
/// `values[(day * units.len() + k) * 6 + variable]` the six forcing-package variables of unit
/// `units[k]`.
pub(crate) struct GlacierWeather {
    /// Position of every unit in `values` (`usize::MAX` without ice).
    slot: Vec<usize>,
    units: usize,
    values: Vec<f32>,
}

impl GlacierWeather {
    /// Hands the weather of day `day` to the glacier layer of `basin`.
    fn hand_over(&self, basin: &mut Basin, elevation: &[f64], day: usize) {
        let Some(layer) = basin.glaciers.as_mut() else {
            return;
        };
        layer.set_day_weather(|u| self.unit_day(u, elevation[u], day));
    }

    /// Weather of day `day` of unit `u`, which has ice.
    pub(crate) fn unit_day(
        &self,
        u: usize,
        elevation_m: f64,
        day: usize,
    ) -> upstream_sim::climate::DailyWeather {
        let at = (day * self.units + self.slot[u]) * 6;
        let v = |i: usize| f64::from(self.values[at + i]);
        glacier_layer::unit_weather([v(0), v(1), v(2), v(3), v(4), v(5)], elevation_m)
    }
}

fn load_glacier_weather(
    package: &str,
    net: &Network,
    units: &[usize],
    days: usize,
) -> Result<GlacierWeather, String> {
    let all = read_f32(&format!("{package}/forcing.bin"))?;
    let n = net.reaches.len();
    let vars = forcing_cmd::VARIABLES.len();
    if vars != 6 || all.len() != days * n * vars {
        return Err("forcing package size does not match dates and units".into());
    }
    let mut values = Vec::with_capacity(days * units.len() * 6);
    for d in 0..days {
        for &u in units {
            values.extend_from_slice(&all[(d * n + u) * vars..(d * n + u + 1) * vars]);
        }
    }
    let mut slot = vec![usize::MAX; n];
    for (j, &u) in units.iter().enumerate() {
        slot[u] = j;
    }
    Ok(GlacierWeather {
        slot,
        units: units.len(),
        values,
    })
}

/// A validation gauge placed on a unit outlet.
pub(crate) struct Gauge {
    pub(crate) hzb: String,
    pub(crate) name: String,
    pub(crate) river: String,
    pub(crate) area_km2: f64,
    pub(crate) unit: usize,
    pub(crate) observed: Vec<f64>,
}

/// Places the gauges of `gauges.csv` on unit outlets: the gauge is snapped to the river cell whose
/// upstream area matches its published area; of the unit holding that cell and the units draining
/// into it whose outflow passes the gauge cell, the one whose outlet area is closest to the gauge's
/// is taken, if within `tolerance` (relative) of it.
pub(crate) fn place_gauges(
    units_dir: &str,
    net: &Network,
    path: &str,
    dates: &[String],
    tolerance: f64,
) -> Result<(Vec<Gauge>, usize), String> {
    let area = read_f32(&format!("{units_dir}/upstream_km2.bin"))?;
    let cell_km2 = (net.cell_m / 1000.0).powi(2);
    let acc = terrain::Grid::new(
        net.rows,
        net.cols,
        area.iter().map(|&a| f64::from(a) / cell_km2).collect(),
    );
    let dirs = terrain::Grid::new(
        net.rows,
        net.cols,
        fs::read(format!("{units_dir}/d8.bin")).map_err(|e| format!("{units_dir}/d8.bin: {e}"))?,
    );
    let mut upstream_of: Vec<Vec<usize>> = vec![Vec::new(); net.reaches.len()];
    for (u, r) in net.reaches.iter().enumerate() {
        if let Some(d) = r.downstream {
            upstream_of[d].push(u);
        }
    }
    let (mut gauges, mut rejected) = (Vec::new(), 0);
    for row in read_csv(path)? {
        let text = |k: &str| row.get(k).cloned().unwrap_or_default();
        let (r, c) = (field(&row, "row")?, field(&row, "col")?);
        let a = field(&row, "area_km2")?;
        if r < 0.0 || c < 0.0 || r as usize >= net.rows || c as usize >= net.cols {
            rejected += 1;
            continue;
        }
        let cell = terrain::snap_outlet(&acc, r as usize, c as usize, 10, a / cell_km2);
        let unit = net.labels[cell];
        if unit == usize::MAX {
            rejected += 1;
            continue;
        }
        // A unit upstream of the gauge's unit counts only if the gauge lies on its outflow path
        // (another tributary of the same unit would be another river).
        let on_path = |u: usize| {
            let (r, c) = net.outlet_cell[u];
            let mut i = r * net.cols + c;
            while let Some(j) = terrain::downstream(&dirs, i) {
                if j == cell {
                    return true;
                }
                if net.labels[j] != u && net.labels[j] != unit {
                    return false;
                }
                i = j;
            }
            false
        };
        let best = std::iter::once(unit)
            .chain(upstream_of[unit].iter().copied().filter(|&u| on_path(u)))
            .min_by(|&x, &y| {
                let miss = |u: usize| (net.upstream_km2[u] / a).ln().abs();
                miss(x).total_cmp(&miss(y))
            })
            .expect("one candidate");
        if (net.upstream_km2[best] / a).ln().abs() > (1.0 + tolerance).ln() {
            rejected += 1;
            continue;
        }
        gauges.push(Gauge {
            hzb: text("hzb"),
            name: text("name"),
            river: text("river"),
            area_km2: a,
            unit: best,
            observed: aligned(&text("series"), dates)?,
        });
    }
    Ok((gauges, rejected))
}

struct Scores {
    days: usize,
    kge: metrics::Kge,
    nse: f64,
    log_kge: f64,
    /// Median over the years of the simulated over the observed annual maximum of the daily flow.
    peak: f64,
}

/// Days of observed flow a year needs for its maximum to count in [`annual_peak_ratio`].
const PEAK_YEAR_DAYS: usize = 330;

/// Median over the years of the simulated over the observed maximum daily flow, on the observed days;
/// NaN without a full year.
fn annual_peak_ratio(
    years: &[i32],
    sim: &[f64],
    obs: &[f64],
    range: std::ops::Range<usize>,
) -> f64 {
    let mut by_year: BTreeMap<i32, (usize, f64, f64)> = BTreeMap::new();
    for k in range.filter(|&k| obs[k].is_finite()) {
        let e = by_year.entry(years[k]).or_default();
        *e = (e.0 + 1, e.1.max(sim[k]), e.2.max(obs[k]));
    }
    let mut ratio: Vec<f64> = by_year
        .values()
        .filter(|(days, _, o)| *days >= PEAK_YEAR_DAYS && *o > 0.0)
        .map(|(_, s, o)| s / o)
        .collect();
    ratio.sort_by(f64::total_cmp);
    match ratio.len() {
        0 => f64::NAN,
        n => 0.5 * (ratio[(n - 1) / 2] + ratio[n / 2]),
    }
}

fn scores(years: &[i32], sim: &[f64], obs: &[f64], range: std::ops::Range<usize>) -> Scores {
    let peak = annual_peak_ratio(years, sim, obs, range.clone());
    let (s, o): (Vec<f64>, Vec<f64>) = range
        .filter(|&k| obs[k].is_finite())
        .map(|k| (sim[k], obs[k]))
        .unzip();
    let log = |v: &[f64]| v.iter().map(|x| (x + 0.01).ln()).collect::<Vec<_>>();
    Scores {
        days: s.len(),
        kge: metrics::kge(&s, &o),
        nse: metrics::nse(&s, &o),
        log_kge: metrics::kge(&log(&s), &log(&o)).kge,
        peak,
    }
}

pub fn run_model(units_dir: &str, options: &Options) -> Result<(), String> {
    let need = |k: &str| {
        options
            .0
            .get(k)
            .cloned()
            .ok_or(format!("country run needs --{k}"))
    };
    let started = std::time::Instant::now();
    let (mut model, net) = build_model(units_dir, options, load_network(units_dir)?)?;
    let (gauges, rejected) = place_gauges(
        units_dir,
        &net,
        &need("gauges")?,
        &model.dates,
        options.get("area-tolerance", 0.2)?,
    )?;
    println!(
        "{} units, {} days; {} gauges placed, {rejected} not placed (outside the domain or area off by more than the tolerance); inputs in {:.1} s",
        net.reaches.len(),
        model.dates.len(),
        gauges.len(),
        started.elapsed().as_secs_f64()
    );
    spin_up(&mut model, options)?;
    // Annual maxima of the hourly and daily flow at the gauges (`--peaks-out CSV`).
    let mut peaks = (options.0.get("peaks-out"))
        .map(|path| crate::country_peaks::Recorder::attach(path, &mut model.basin, &net.geometry))
        .transpose()?;
    // Soil erosion and sediment (`--sediment DIR`, docs/modules/sediment.md): attached after the
    // spin-up, compared with the suspended loads of `--sediment-gauges` from `--sediment-from` on.
    let sediment = crate::sediment_cmd::Settings::load(options)?;
    let (mut sed_gauges, mut recorder) = (Vec::new(), None);
    let sed_from: i32 = options.get("sediment-from", 2008)?;
    if let Some(s) = &sediment {
        s.attach_to(&mut model.basin)?;
        if let Some(path) = options.0.get("sediment-gauges") {
            let (g, rejected) = place_gauges(
                units_dir,
                &net,
                path,
                &model.dates,
                options.get("sediment-tolerance", 0.3)?,
            )?;
            println!("sediment: {} gauges placed, {rejected} not placed", g.len());
            sed_gauges = g;
        }
        let mut rec = crate::sediment_cmd::Recorder::new(net.reaches.len(), 0, sed_from);
        if let Some(owner) = options.0.get("sediment-owner") {
            let mut mask = vec![false; net.reaches.len()];
            for r in crate::read_csv(&format!("{units_dir}/owners.csv"))? {
                let u = crate::field(&r, "unit")? as usize;
                if u < mask.len() && r.get("owner").is_some_and(|o| o == owner) {
                    mask[u] = true;
                }
            }
            // `--sediment-max-elevation M`: only units below a mean elevation (the farmland of
            // the national soil-loss figures lies below the Alpine grassland).
            if let Some(m) = options.0.get("sediment-max-elevation") {
                let m: f64 = m.parse().map_err(|_| "bad --sediment-max-elevation")?;
                for (k, g) in mask.iter_mut().zip(&net.geometry) {
                    *k &= g.mean_elevation_m < m;
                }
            }
            rec = rec.with_mask(mask);
        }
        recorder = Some(rec);
        // Land levers on every unit (docs/modules/land-levers.md): `--buffer-share S` plants strips
        // on the share S of the field banks, `--drained-share D` drains the share D of the farmland.
        let levers = match options.0.get("levers") {
            Some(path) => upstream_sim::land_levers::LeverParams::from_toml(
                &fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
            )?,
            None => upstream_sim::land_levers::LeverParams::default(),
        };
        let buffer: f64 = options.get("buffer-share", 0.0)?;
        let drained: f64 = options.get("drained-share", 0.0)?;
        if let Some(layer) = model.basin.sediment.as_mut() {
            let (trap, _, _) = levers.buffer_retention(buffer);
            layer.buffer_trap = vec![trap; net.reaches.len()];
            if drained > 0.0 {
                let farm: Vec<f64> = layer
                    .units
                    .iter()
                    .map(|f| {
                        ["crop", "grass"]
                            .iter()
                            .map(|g| f.groups.get(*g).map_or(0.0, |r| r.share))
                            .sum::<f64>()
                    })
                    .collect();
                model.basin.drainage = farm.iter().map(|f| drained * f).collect();
                model.basin.drain_capture = levers.drain_capture;
            }
            println!(
                "land levers: strips on {:.0} % of the field banks (sediment retention {:.0} %), {:.1} % of the farmland drained",
                100.0 * buffer,
                100.0 * trap,
                100.0 * drained
            );
        }
    }
    let mut sed_sim: Vec<Vec<f64>> = vec![Vec::with_capacity(model.dates.len()); sed_gauges.len()];
    let mut hydro = crate::hydropower_cmd::Recorder::from_options(options, net.reaches.len())?;
    if let Some(h) = hydro.as_mut() {
        h.attach_storage(&mut model.basin)?;
    }
    let started = std::time::Instant::now();
    let watched: Vec<usize> = gauges.iter().map(|g| g.unit).collect();
    let mut sim: Vec<Vec<f64>> = vec![Vec::with_capacity(model.dates.len()); gauges.len()];
    let main_outlet = (0..net.reaches.len())
        .filter(|&u| net.reaches[u].downstream.is_none())
        .max_by(|&a, &b| net.upstream_km2[a].total_cmp(&net.upstream_km2[b]))
        .ok_or("no outlet")?;
    let mut outlet = Vec::with_capacity(model.dates.len());
    // Flow of every unit over the run (`--unit-flow-out CSV`), to find reaches that run dry, and of its springs.
    let mut unit_flow = options
        .0
        .contains_key("unit-flow-out")
        .then(|| crate::unit_flow::UnitFlow::new(&net.upstream_km2));
    // Daily water of every unit (`--unit-days-out DIR`).
    let mut unit_days = (options.0.get("unit-days-out"))
        .map(|dir| {
            let area = net.reaches.iter().map(|r| r.area_km2).collect();
            crate::unit_days::UnitDays::new(dir, area)
        })
        .transpose()?;
    model.basin.record_units = unit_days.is_some();
    let storage_out = options.0.get("reservoir-storage").cloned();
    let mut body_storage = vec![[0.0f64; 12]; net.reaches.len()];
    let mut body_capacity = vec![0.0f64; net.reaches.len()];
    let mut body_days = [0usize; 12];
    let elevation: Vec<f64> = net.geometry.iter().map(|g| g.mean_elevation_m).collect();
    // Ice volume, area and specific balance of all glaciers at every hydrological year end
    // (`--glacier-out CSV`).
    let glacier_out = options.0.get("glacier-out").cloned();
    let mut glacier_rows =
        String::from("date,ice_volume_km3,glacier_area_km2,specific_balance_mm\n");
    for (k, (date, day)) in model.dates.iter().zip(&model.forcing).enumerate() {
        // Calendar day and year (glacier year end and geometry follow the dates).
        crate::glacier_cmd::set_date(&mut model.basin, date);
        if let Some(schedule) = model.waterbodies.as_mut() {
            let first = year_of(&model.dates[0]);
            schedule.place_due(&mut model.basin, year_of(date), first);
        }
        if let Some(w) = &model.glacier_weather {
            w.hand_over(&mut model.basin, &elevation, k);
        }
        let d = model.basin.step(day);
        if k == 0 || d.glacier_year_end.is_some() {
            glacier_rows.push_str(&format!(
                "{date},{:.4},{:.2},{}\n",
                d.ice_volume_km3,
                d.glacier_area_km2,
                d.glacier_year_end
                    .as_ref()
                    .map_or(String::new(), |y| format!("{:.1}", y.specific_balance_mm))
            ));
        }
        for (s, &u) in sim.iter_mut().zip(&watched) {
            s.push(d.outflow[u]);
        }
        if let Some(p) = peaks.as_mut() {
            p.day(date, &watched, &d);
        }
        if let Some(rec) = recorder.as_mut() {
            rec.day(date, &model.basin, &d);
            for (s, g) in sed_sim.iter_mut().zip(&sed_gauges) {
                s.push(d.sediment.as_ref().map_or(0.0, |x| x.outflow_t[g.unit]));
            }
        }
        if let Some(out) = unit_days.as_mut() {
            out.day(&d)?;
        }
        outlet.push(d.outflow[main_outlet]);
        if let Some(flow) = unit_flow.as_mut() {
            let karst = model.basin.karst.as_ref();
            let spring: Vec<f64> = (0..net.reaches.len())
                .map(|u| {
                    d.spring_mm.get(u).copied().unwrap_or(0.0)
                        * karst.map_or(0.0, |k| k.fraction[u])
                        * net.reaches[u].area_km2
                        * 1000.0
                })
                .collect();
            let month = date.get(5..7).and_then(|v| v.parse().ok()).unwrap_or(1) - 1;
            flow.day(month, &d.outflow, &spring);
            flow.groundwater(&d.aquifer_recharge_mm, &d.aquifer_drain_m3, |u| {
                net.reaches[u].area_km2
            });
        }
        if let Some(h) = hydro.as_mut() {
            h.record(&d.outflow);
        }
        if storage_out.is_some() && year_of(date) >= 1993 {
            let m = date
                .get(5..7)
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1)
                - 1;
            for (u, b) in model.basin.river.waterbodies.iter().enumerate() {
                if let Some(upstream_sim::lakes::Waterbody::Reservoir(r)) = b {
                    body_storage[u][m] += r.storage_m3;
                    body_capacity[u] = r.live_capacity_m3();
                }
            }
            body_days[m] += 1;
        }
    }
    if let Some(out) = unit_days {
        out.finish()?;
    }
    if let Some(p) = &peaks {
        p.write(
            &gauges
                .iter()
                .map(|g| (g.hzb.as_str(), g.unit))
                .collect::<Vec<_>>(),
        )?;
    }
    if let (Some(path), Some(flow)) = (options.0.get("unit-flow-out"), &unit_flow) {
        fs::write(path, flow.table()).map_err(|e| format!("{path}: {e}"))?;
    }
    if let Some(path) = &glacier_out {
        fs::write(path, &glacier_rows).map_err(|e| format!("{path}: {e}"))?;
    }
    // Mean storage of every reservoir by calendar month from 1993 (`--reservoir-storage CSV`):
    // a check of the seasonal operation.
    if let Some(path) = storage_out {
        let mut csv = String::from("unit,live_capacity_m3");
        for m in 1..=12 {
            csv.push_str(&format!(",m{m:02}_m3"));
        }
        csv.push('\n');
        for (u, cap) in body_capacity.iter().enumerate().filter(|(_, c)| **c > 0.0) {
            csv.push_str(&format!("{u},{cap:.0}"));
            for m in 0..12 {
                csv.push_str(&format!(
                    ",{:.0}",
                    body_storage[u][m] / body_days[m].max(1) as f64
                ));
            }
            csv.push('\n');
        }
        fs::write(&path, csv).map_err(|e| format!("{path}: {e}"))?;
    }
    // Mean annual peak of the main outlet and of the watched gauges from 1993 on (land levers).
    {
        let mut peaks: BTreeMap<i32, f64> = BTreeMap::new();
        for (d, q) in model.dates.iter().zip(&outlet) {
            let y = crate::year_of(d);
            if y >= 1993 {
                let e = peaks.entry(y).or_insert(0.0);
                *e = e.max(*q);
            }
        }
        let mean_peak = peaks.values().sum::<f64>() / peaks.len().max(1) as f64;
        let gauge_peaks: Vec<f64> = sim
            .iter()
            .map(|s| {
                let mut by: BTreeMap<i32, f64> = BTreeMap::new();
                for (d, q) in model.dates.iter().zip(s) {
                    let y = crate::year_of(d);
                    if y >= 1993 {
                        let e = by.entry(y).or_insert(0.0);
                        *e = e.max(*q);
                    }
                }
                by.values().sum::<f64>() / by.len().max(1) as f64
            })
            .collect();
        println!(
            "peaks 1993-2023: main outlet mean annual maximum {mean_peak:.1} m3/s; sum over the {} gauges of their mean annual maxima {:.1} m3/s",
            gauge_peaks.len(),
            gauge_peaks.iter().sum::<f64>()
        );
    }
    let elapsed = started.elapsed().as_secs_f64();
    println!(
        "simulated {} days in {elapsed:.1} s ({:.2} ms per season of 91 days)",
        model.dates.len(),
        elapsed / model.dates.len() as f64 * 91.0 * 1000.0
    );

    let periods: Vec<(i32, i32)> = need("periods")
        .unwrap_or_else(|_| "1963-1992,1993-2023".into())
        .split(',')
        .map(|p| {
            let (a, b) = p.split_once('-').ok_or("periods: Y0-Y1,Y0-Y1")?;
            Ok((
                a.parse().map_err(|_| "bad year")?,
                b.parse().map_err(|_| "bad year")?,
            ))
        })
        .collect::<Result<_, String>>()?;
    let out = need("out")?;
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut header = String::from("hzb,name,river,unit,donor,area_km2,unit_area_km2");
    for (a, b) in &periods {
        header.push_str(&format!(
            ",days_{a}_{b},kge_{a}_{b},r_{a}_{b},alpha_{a}_{b},beta_{a}_{b},nse_{a}_{b},logkge_{a}_{b},peak_{a}_{b}"
        ));
    }
    header.push('\n');
    let mut text = header;
    let years: Vec<i32> = model.dates.iter().map(|d| crate::year_of(d)).collect();
    let mut all: Vec<Vec<f64>> = vec![Vec::new(); periods.len()];
    for (g, s) in gauges.iter().zip(&sim) {
        text.push_str(&format!(
            "{},{},{},{},{},{:.1},{:.1}",
            g.hzb,
            g.name.replace(',', " "),
            g.river.replace(',', " "),
            g.unit,
            model.donor_names[model.donor_of_unit[g.unit]],
            g.area_km2,
            net.upstream_km2[g.unit]
        ));
        for (k, (a, b)) in periods.iter().enumerate() {
            let range = crate::period_of(&model.dates, *a, *b);
            let sc = scores(&years, s, &g.observed, range);
            text.push_str(&format!(
                ",{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                sc.days,
                sc.kge.kge,
                sc.kge.r,
                sc.kge.alpha,
                sc.kge.beta,
                sc.nse,
                sc.log_kge,
                sc.peak
            ));
            if sc.days >= 3650 {
                all[k].push(sc.kge.kge);
            }
        }
        text.push('\n');
    }
    fs::write(format!("{out}/validation.csv"), text).map_err(|e| e.to_string())?;
    for (k, (a, b)) in periods.iter().enumerate() {
        let mut v = all[k].clone();
        v.sort_by(f64::total_cmp);
        let q = |p: f64| {
            v.get(((v.len() as f64 - 1.0) * p).round() as usize)
                .copied()
                .unwrap_or(f64::NAN)
        };
        println!(
            "{a}-{b}: {} gauges with 10 years or more; KGE median {:.3}, quartiles {:.3} / {:.3}, share above 0.5 {:.0} %",
            v.len(),
            q(0.5),
            q(0.25),
            q(0.75),
            100.0 * v.iter().filter(|&&x| x > 0.5).count() as f64 / v.len().max(1) as f64
        );
    }
    // Daily series of the gauges' units (float32, days x gauges) for plots.
    let bytes: Vec<u8> = (0..model.dates.len())
        .flat_map(|d| sim.iter().map(move |s| s[d] as f32))
        .flat_map(f32::to_le_bytes)
        .collect();
    fs::write(format!("{out}/gauges_sim.f32"), bytes).map_err(|e| e.to_string())?;
    let mut csv = String::from("date,q_main_outlet_m3s\n");
    for (d, q) in model.dates.iter().zip(&outlet) {
        csv.push_str(&format!("{d},{q:.2}\n"));
    }
    fs::write(format!("{out}/main_outlet.csv"), csv).map_err(|e| e.to_string())?;
    if let Some(rec) = recorder {
        rec.write(&format!("{out}/sediment"), &model.basin)?;
        crate::sediment_cmd::compare_gauges(
            &sed_gauges,
            &sed_sim,
            &model.dates,
            &net.upstream_km2,
            sed_from,
            &format!("{out}/sediment/sediment-gauges.csv"),
        )?;
    }
    println!("wrote {out}/validation.csv");
    if let Some(h) = &hydro {
        h.finish(&model.dates, net.reaches.len())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parameter_zones_go_beside_the_table_and_leave_the_units_folder_alone() {
        let dir = std::env::temp_dir().join(format!("parameter-zones-{}", std::process::id()));
        let (units, trial) = (dir.join("units"), dir.join("trial"));
        for d in [&units, &trial] {
            fs::create_dir_all(d).unwrap();
        }
        let params = dir.join("a.txt");
        fs::write(&params, "k0 = 1\n").unwrap();
        fs::write(units.join("zones.csv"), "kept").unwrap();
        let table = dir.join("donors.csv");
        let row = format!("a,1,1,10,,{},pm,25\n", params.display());
        fs::write(
            &table,
            format!("name,row,col,area_km2,minus,params,pet,velocity_reference_km2\n{row}"),
        )
        .unwrap();
        let donors = read_donors(table.to_str().unwrap()).unwrap();
        let files = [
            "zones.csv",
            "unit_zones.csv",
            "zones/a.txt",
            "params-basin-karst.txt",
        ];
        let write = |folder: &Path| {
            let out = folder.join("unit_donors.csv");
            write_parameter_zones(out.to_str().unwrap(), &donors, &[None], &[0, 0], "k0 = 1\n")
                .unwrap()
        };

        assert_eq!(write(&trial), trial);
        assert!(files.iter().all(|f| trial.join(f).exists()));
        assert_eq!(fs::read_to_string(units.join("zones.csv")).unwrap(), "kept");
        assert!(files[1..].iter().all(|f| !units.join(f).exists()));

        // The build writes its table into the units folder, and the export finds the zones there.
        assert_eq!(write(&units), units);
        assert!(files.iter().all(|f| units.join(f).exists()));
        assert_eq!(
            fs::read_to_string(units.join("unit_zones.csv")).unwrap(),
            "unit,zone\n0,a\n1,a\n"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
