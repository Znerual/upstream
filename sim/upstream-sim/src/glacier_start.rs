//! Start geometry of the glaciers for a run that begins before the outlines were surveyed.
//!
//! A run from 1950 on outlines of 1969 melts for nineteen years what the survey still found. This module
//! builds the state of the start date from the survey and the run itself: the start state is the one from
//! which the model reaches the surveyed geometry at the survey date. Reconstructing a past state as the
//! one that evolves into a later observed outline is the initialisation of Eis et al. (2019, The
//! Cryosphere 13, 3317-3335) and Zekollari et al. (2019, The Cryosphere 13, 1125-1146, section 3.3 and appendix A, who
//! iterate until volume and length at the inventory date match); here the iteration runs on the ice volume,
//! the state variable of the retreat parameterisation.
//!
//! # Method
//!
//! Every *part* (the bands of one outline inside one unit, the piece `GlacierLayer::end_of_year` closes
//! on its own) has the ice volume `V_s` at the survey (volume-area scaling or given thickness) and an
//! unknown excess `dV` at the start.
//!
//! 1. Geometry for a given `dV > 0` ([`start_geometry`]): the area follows relative volume-area scaling,
//!    `A_0 = A_s (1 + dV / V_s)^(1 / gamma)` (Bahr et al. 1997, J. Geophys. Res. 102(B9), 20355-20362),
//!    at most the forefield between the surveyed outline and an older, larger one (the Little Ice Age
//!    maximum). Forefield cells join in the order of their position between the two outlines
//!    ([`interpolation_position`]: 0 at the surveyed margin, 1 at the older one), which interpolates
//!    the two extents. The ice is added by the delta-h function of the retreat (Huss et al. 2010, Hydrol.
//!    Earth Syst. Sci. 14, 815-829, eq. 1): `h_b += s f(h_r)`, `s = dV / sum(A_b f(h_r))`, over the
//!    surveyed bands and the added forefield, whose ice is exactly what the retreat removes: the inverse
//!    of the step the model runs forward.
//! 2. `dV < 0` (the model gains ice until the survey): the surveyed bands start thinner by a uniform
//!    layer, the inverse of the uniform gain of the model, at most [`MAX_THINNING`] of a band's ice.
//! 3. Iteration ([`match_survey`]): run the glaciers to the survey date and set `dV` of every part to
//!    minus the modelled volume change, until the volumes at the survey agree.
//!
//! The result compensates every error of the modelled balance before the survey with ice: it makes the
//! run consistent with the survey, and it is not an independent estimate of the old extent. Compare it
//! with observed changes before the survey where they exist (`docs/modules/snow-glacier.md`).
//!
//! Units: km2, km3 of ice, m.

use std::collections::BTreeMap;

use crate::glacier::{BAHR_GAMMA, DeltaHClass};
use crate::glacier_layer::{BandRow, GlacierLayer};
use crate::land::Forcing;

/// Largest share of a band's ice that the start state may lack against the survey (my choice; it
/// keeps every surveyed band alive in a run that gains ice until the survey).
pub const MAX_THINNING: f64 = 0.5;

/// Iterations of the surface raise in [`start_geometry`].
const RAISE_ITERATIONS: usize = 40;

/// One cell of the forefield of a part: ice-free at the survey, inside the older outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForefieldCell {
    /// Index of the cell in the caller's grid (for its terrain).
    pub cell: usize,
    /// Ground elevation, m.
    pub elevation_m: f64,
    /// Position between the surveyed outline (0) and the older one (1).
    pub position: f64,
}

/// The surveyed bands of one outline in one unit, with their ice thickness, and its forefield.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub unit: usize,
    pub outline: String,
    /// Surveyed bands; [`BandRow::thickness_m`] must be set.
    pub bands: Vec<BandRow>,
    /// Forefield cells in the order of their position ([`ForefieldCell::position`]).
    pub forefield: Vec<ForefieldCell>,
}

/// Area of one forefield elevation band at the start, with the cells it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct StartBand {
    pub row: BandRow,
    /// Forefield cells of the band (empty for a surveyed band).
    pub cells: Vec<usize>,
}

impl Part {
    /// Ice volume at the survey, km3.
    pub fn volume_km3(&self) -> f64 {
        self.bands
            .iter()
            .map(|b| b.area_km2 * b.thickness_m.unwrap_or(0.0) / 1000.0)
            .sum()
    }

    /// Area at the survey, km2.
    pub fn area_km2(&self) -> f64 {
        self.bands.iter().map(|b| b.area_km2).sum()
    }
}

/// Position of a forefield cell between the surveyed outline and the older one, from its distances
/// to the two: 0 at the surveyed ice, 1 at the margin of the older outline.
pub fn interpolation_position(to_survey_m: f64, to_older_margin_m: f64) -> f64 {
    let sum = to_survey_m + to_older_margin_m;
    if sum > 0.0 { to_survey_m / sum } else { 0.0 }
}

/// Bands of `part` with `excess_km3` more ice than at the survey (see the module header). `cell_km2` is
/// the area of a forefield cell and `band_m` the height of the bands it is cut into.
pub fn start_geometry(part: &Part, excess_km3: f64, cell_km2: f64, band_m: f64) -> Vec<StartBand> {
    let mut out: Vec<StartBand> = part
        .bands
        .iter()
        .map(|row| StartBand {
            row: row.clone(),
            cells: Vec::new(),
        })
        .collect();
    let (area, volume) = (part.area_km2(), part.volume_km3());
    if area <= 0.0 || volume <= 0.0 || excess_km3 == 0.0 {
        return out;
    }
    if excess_km3 < 0.0 {
        let thinner_m = -excess_km3 / area * 1000.0;
        for b in &mut out {
            let h = b.row.thickness_m.unwrap_or(0.0);
            let d = thinner_m.min(MAX_THINNING * h);
            b.row.thickness_m = Some(h - d);
            b.row.elevation_m -= d;
        }
        return out;
    }
    // Forefield: whole cells up to the area of the volume-area scaling.
    let target = area * ((1.0 + excess_km3 / volume).powf(1.0 / BAHR_GAMMA) - 1.0);
    let take = ((target / cell_km2).round() as usize).min(part.forefield.len());
    let mut strips: BTreeMap<i64, (f64, Vec<usize>)> = BTreeMap::new();
    for c in &part.forefield[..take] {
        let e = strips
            .entry((c.elevation_m / band_m).floor() as i64)
            .or_default();
        e.0 += c.elevation_m;
        e.1.push(c.cell);
    }
    let added = take as f64 * cell_km2;
    for (sum, cells) in strips.into_values() {
        out.push(StartBand {
            row: BandRow {
                unit: part.unit,
                glacier: part.outline.clone(),
                elevation_m: sum / cells.len() as f64,
                area_km2: cells.len() as f64 * cell_km2,
                outline_area_km2: 0.0,
                thickness_m: Some(0.0),
                slope_deg: None,
                radiation: None,
                precipitation_factor: 1.0,
                factor_season: None,
                melt_factor: 1.0,
            },
            cells,
        });
    }
    let whole = part
        .bands
        .iter()
        .map(|b| b.outline_area_km2)
        .fold(area, f64::max)
        + added;
    let class = DeltaHClass::from_area_km2(whole);
    // The retreat takes the delta-h function on the surface it starts from, the raised one: the
    // raise is found by fixed-point iteration, so that one step of the retreat undoes it exactly.
    let mut raise = vec![0.0; out.len()];
    for _ in 0..RAISE_ITERATIONS {
        let z: Vec<f64> = out
            .iter()
            .zip(&raise)
            .map(|(b, dh)| b.row.elevation_m + dh)
            .collect();
        let lo = z.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let weight: Vec<f64> = z
            .iter()
            .map(|z| class.dh(if hi > lo { (hi - z) / (hi - lo) } else { 1.0 }))
            .collect();
        let sum: f64 = out
            .iter()
            .zip(&weight)
            .map(|(b, w)| b.row.area_km2 * w)
            .sum();
        for (dh, w) in raise.iter_mut().zip(&weight) {
            // km3 over km2 gives km.
            *dh = if sum > 0.0 {
                excess_km3 / sum * w * 1000.0
            } else {
                excess_km3 / (area + added) * 1000.0
            };
        }
    }
    for (b, dh) in out.iter_mut().zip(raise) {
        b.row.outline_area_km2 = whole;
        b.row.thickness_m = Some(b.row.thickness_m.unwrap_or(0.0) + dh);
        b.row.elevation_m += dh;
    }
    out
}

/// Ice volume of every (unit, outline identifier) of a layer, km3.
pub fn part_volumes(layer: &GlacierLayer) -> BTreeMap<(usize, String), f64> {
    let mut out = BTreeMap::new();
    for (u, g) in layer.glaciers.iter().enumerate() {
        for b in g.iter().flat_map(|g| &g.bands) {
            let id = layer
                .outline_ids
                .get(b.outline as usize)
                .cloned()
                .unwrap_or_else(|| b.outline.to_string());
            *out.entry((u, id)).or_insert(0.0) += b.area_km2 * b.ice_thickness_m / 1000.0;
        }
    }
    out
}

/// Result of [`match_survey`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Match {
    /// Excess ice of every part at the start, km3 (order of the parts).
    pub excess_km3: Vec<f64>,
    /// Sum over the parts of the absolute volume error at the survey over the surveyed volume, after
    /// every iteration.
    pub error: Vec<f64>,
}

/// Finds the excess ice of every part from which the model reaches the surveyed volumes. `run` takes the
/// start bands and returns the ice volume per (unit, outline) at the survey date (missing: no ice
/// left). Stops after `iterations` or below the relative error `tolerance`.
pub fn match_survey(
    parts: &[Part],
    cell_km2: f64,
    band_m: f64,
    iterations: usize,
    tolerance: f64,
    mut run: impl FnMut(&[BandRow]) -> Result<BTreeMap<(usize, String), f64>, String>,
) -> Result<Match, String> {
    let surveyed: Vec<f64> = parts.iter().map(Part::volume_km3).collect();
    let total: f64 = surveyed.iter().sum();
    let mut result = Match {
        excess_km3: vec![0.0; parts.len()],
        error: Vec::new(),
    };
    for _ in 0..iterations {
        let rows: Vec<BandRow> = parts
            .iter()
            .zip(&result.excess_km3)
            .flat_map(|(p, &x)| start_geometry(p, x, cell_km2, band_m))
            .map(|b| b.row)
            .collect();
        let end = run(&rows)?;
        let mut error = 0.0;
        let mut next = result.excess_km3.clone();
        for ((p, x), v) in parts.iter().zip(&mut next).zip(&surveyed) {
            let reached = end
                .get(&(p.unit, p.outline.clone()))
                .copied()
                .unwrap_or(0.0);
            error += (reached - v).abs();
            *x += v - reached;
        }
        result.error.push(error / total.max(1e-12));
        if error <= tolerance * total {
            break;
        }
        result.excess_km3 = next;
    }
    Ok(result)
}

/// Snow on the glaciers at the first day of a run: `layer` gets the snowpacks that the days of `cycle`
/// from the last start of the hydrological year on build up. A run that starts in winter without them
/// lacks the accumulation of the autumn, and its first summer melts ice in its place. `first_day` is
/// the day of the 365-day calendar of `cycle[0]` (and of the run); geometry and ice melt of the
/// year stay untouched. Days run without weather (the index set or the climatology).
pub fn spin_up_snow(layer: &mut GlacierLayer, cycle: &[Vec<Forcing>], first_day: u32) {
    let day = |i: usize| ((first_day.max(1) - 1) as usize + i) % 365 + 1;
    let start = (1..cycle.len())
        .rev()
        .find(|&i| day(i) == layer.year_start_doy as usize);
    let Some(start) = start.filter(|_| first_day != layer.year_start_doy) else {
        return;
    };
    let mut run = layer.clone();
    for b in run.glaciers.iter_mut().flatten().flat_map(|g| &mut g.bands) {
        b.snow = crate::snow::Snowpack::default();
    }
    for (i, forcing) in cycle.iter().enumerate().skip(start) {
        for (u, f) in forcing.iter().enumerate() {
            run.step_unit(u, f, None, day(i) as u32);
        }
    }
    let grown = run.glaciers.into_iter().flatten().flat_map(|g| g.bands);
    let bands = layer
        .glaciers
        .iter_mut()
        .flatten()
        .flat_map(|g| &mut g.bands);
    for (b, g) in bands.zip(grown) {
        b.snow = g.snow;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glacier_config::GlacierConfig;

    fn part() -> Part {
        let bands: Vec<BandRow> = (0..10)
            .map(|k| BandRow {
                unit: 0,
                glacier: "a".into(),
                elevation_m: 2500.0 + 80.0 * f64::from(k),
                area_km2: 0.2,
                outline_area_km2: 2.0,
                thickness_m: Some(30.0 + 3.0 * f64::from(k)),
                slope_deg: None,
                radiation: None,
                precipitation_factor: 1.0,
                factor_season: None,
                melt_factor: 1.0,
            })
            .collect();
        let forefield = (0..20)
            .map(|k| ForefieldCell {
                cell: k,
                elevation_m: 2480.0 - 12.0 * k as f64,
                position: k as f64 / 20.0,
            })
            .collect();
        Part {
            unit: 0,
            outline: "a".into(),
            bands,
            forefield,
        }
    }

    fn volume(bands: &[StartBand]) -> f64 {
        bands
            .iter()
            .map(|b| b.row.area_km2 * b.row.thickness_m.unwrap() / 1000.0)
            .sum()
    }

    #[test]
    fn the_start_geometry_holds_the_excess_ice() {
        let p = part();
        let v = p.volume_km3();
        for x in [0.0, 0.004, 0.02, 0.5] {
            let b = start_geometry(&p, x, 0.04, 50.0);
            assert!((volume(&b) - v - x).abs() < 1e-9, "{x}");
            assert!(b.iter().all(|b| b.row.thickness_m.unwrap() >= 0.0));
        }
        // Area by volume-area scaling, bounded by the older outline.
        let area = |x: f64| -> f64 {
            start_geometry(&p, x, 0.04, 50.0)
                .iter()
                .map(|b| b.row.area_km2)
                .sum()
        };
        let x = 0.02;
        let scaled = 2.0 * (1.0 + x / v).powf(1.0 / BAHR_GAMMA);
        assert!((area(x) - scaled).abs() <= 0.02 + 1e-9, "{}", area(x));
        assert!((area(5.0) - 2.8).abs() < 1e-9);
        // A start with less ice is thinner and keeps its area.
        let b = start_geometry(&p, -0.01, 0.04, 50.0);
        assert!((volume(&b) - v + 0.01).abs() < 1e-12);
        assert!((area(-0.01) - 2.0).abs() < 1e-12);
    }

    /// The retreat of the model is the inverse of the start geometry: losing the excess gives the
    /// surveyed area and thickness back.
    #[test]
    fn the_retreat_undoes_the_start_geometry() {
        use crate::glacier::{Glacier, GlacierParams, Retreat};
        let p = part();
        let x = 0.012;
        let rows: Vec<BandRow> = start_geometry(&p, x, 0.04, 50.0)
            .into_iter()
            .map(|b| b.row)
            .collect();
        let start: f64 = rows.iter().map(|r| r.area_km2).sum();
        let mut g: Glacier = crate::glacier_layer::glaciers_from_rows(&rows, 1)
            .remove(0)
            .unwrap();
        // Ice melt of the year that takes the excess out (900 kg m-3).
        let mm = x * 0.9 / start * 1e6;
        g.bands.iter_mut().for_each(|b| b.ice_melt_year_mm = mm);
        g.end_of_year(&GlacierParams {
            retreat: Retreat::DeltaHBySize,
            ..GlacierParams::default()
        });
        assert!((g.ice_volume_km3() - p.volume_km3()).abs() < 1e-9);
        assert!(start > 2.1, "{start}");
        assert!((g.area_km2() - 2.0).abs() < 1e-9, "{}", g.area_km2());
    }

    fn layer(rows: &[BandRow]) -> GlacierLayer {
        GlacierConfig::default()
            .layer(rows, vec![47.0], vec![2700.0], vec![12.0], 0.0, None, None)
            .unwrap()
    }

    fn day(d: usize) -> Vec<Forcing> {
        let s = (d as f64 / 365.0 * std::f64::consts::TAU).cos();
        vec![Forcing {
            precipitation: if d.is_multiple_of(3) { 11.0 } else { 0.0 },
            temperature: -1.0 - 9.0 * s,
            pet: 0.0,
        }]
    }

    #[test]
    fn the_matched_start_reaches_the_survey() {
        let p = vec![part()];
        let run = |rows: &[BandRow]| {
            let mut l = layer(rows);
            for y in 0..12 {
                for d in 0..365 {
                    if d == 273 && y > 0 {
                        l.end_of_year();
                    }
                    l.step_unit(0, &day(d)[0], None, d as u32 + 1);
                }
            }
            l.end_of_year();
            Ok(part_volumes(&l))
        };
        let m = match_survey(&p, 0.04, 50.0, 40, 1e-4, run).unwrap();
        assert!(
            m.error[0] > 0.02,
            "the case must lose or gain ice: {:?}",
            m.error
        );
        assert!(*m.error.last().unwrap() < 1e-3, "{:?}", m.error);
    }

    #[test]
    fn the_start_snow_is_the_accumulation_since_the_year_start() {
        let rows: Vec<BandRow> = part().bands;
        let mut l = layer(&rows);
        let before = l.clone();
        let cycle: Vec<Vec<Forcing>> = (0..365).map(day).collect();
        spin_up_snow(&mut l, &cycle, 1);
        let mut check = before.clone();
        for (d, f) in cycle.iter().enumerate().skip(273) {
            check.step_unit(0, &f[0], None, d as u32 + 1);
        }
        let g = l.glaciers[0].as_ref().unwrap();
        for (a, b) in g
            .bands
            .iter()
            .zip(&check.glaciers[0].as_ref().unwrap().bands)
        {
            assert!(a.snow.water() > 50.0);
            assert_eq!(a.snow, b.snow);
            assert_eq!(a.ice_melt_year_mm, 0.0);
        }
        assert_eq!(l.area_km2(), before.area_km2());
        // A run from the start of the hydrological year needs no snow.
        let mut l = before.clone();
        let start = l.year_start_doy;
        spin_up_snow(&mut l, &cycle, start);
        assert_eq!(l.mean_snow_mm(0), 0.0);
    }
}
