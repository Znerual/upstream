//! The values of one view for one season: per unit and per display cell.
//!
//! [`build_frame`] turns the level in force ([`super::table::View::resolve`]) into numbers
//! with sources and uncertainties:
//!
//! - `stations`: the readings of the season's [`Observation`] (measured by a station, or
//!   estimated from neighbours and flagged), nothing for units without a reading;
//! - `model`: measured readings where stations stand, elsewhere a model estimate: the true
//!   value plus a deterministic error whose standard deviation is the prior uncertainty of
//!   the quantity times `KnowledgeTree::band_width` of the owned nodes (the player's model
//!   is never exact; see the open issue in `docs/modules/observe.md` about a separate
//!   player state);
//! - `static`: region data (geology, karst share);
//! - `visible`: what can be seen from the ground, without numbers;
//! - `qualitative`: a statement about the basin, every cell unknown.
//!
//! All noise is drawn from streams keyed by the run seed, the season, the view and the unit,
//! so a frame is the same for the same seed, whatever the order of calls.

use std::collections::{BTreeMap, BTreeSet};

use upstream_sim::{
    calibrate::Rng,
    observe::{
        knowledge::KnowledgeTree,
        observation::{Observation, Qualitative, Reading, ReadingKind},
        stations::{Location, Measurand, Network},
        truth::SeasonTruth,
    },
};

use super::{
    appearance::{
        Kind, normalise, normalised_sigma, parse_hex, ramp_color, texel, uncertainty_amount,
    },
    table::{Level, Resolution, Scale, Source, Transform, View},
};
use crate::{
    geology::{Geology, NO_CLASS, class_color},
    package::NO_UNIT,
};

/// The display grid of the map: unit per cell and ground elevation.
#[derive(Clone, Debug)]
pub struct DisplayGrid {
    pub width: usize,
    pub height: usize,
    /// Unit per cell, [`NO_UNIT`] outside the catchment.
    pub unit: Vec<u16>,
    /// Ground elevation per cell, m.
    pub elevation_m: Vec<f32>,
    /// Centre of every unit in cell coordinates (mean of its cells), `NaN` if it has none.
    centroids: Vec<[f32; 2]>,
}

impl DisplayGrid {
    pub fn new(
        width: usize,
        height: usize,
        unit: Vec<u16>,
        elevation_m: Vec<f32>,
        units: usize,
    ) -> Self {
        assert_eq!(unit.len(), width * height);
        assert_eq!(elevation_m.len(), width * height);
        let mut sum = vec![[0.0f64; 3]; units];
        for (k, &u) in unit.iter().enumerate() {
            if u != NO_UNIT && usize::from(u) < units {
                let s = &mut sum[usize::from(u)];
                s[0] += (k % width) as f64 + 0.5;
                s[1] += (k / width) as f64 + 0.5;
                s[2] += 1.0;
            }
        }
        let centroids = sum
            .iter()
            .map(|s| {
                if s[2] > 0.0 {
                    [(s[0] / s[2]) as f32, (s[1] / s[2]) as f32]
                } else {
                    [f32::NAN; 2]
                }
            })
            .collect();
        Self {
            width,
            height,
            unit,
            elevation_m,
            centroids,
        }
    }

    pub fn centroid(&self, unit: usize) -> [f32; 2] {
        self.centroids.get(unit).copied().unwrap_or([f32::NAN; 2])
    }
}

/// Everything a frame is built from.
pub struct FrameInput<'a> {
    pub view: &'a View,
    /// Level in force (from [`View::resolve`]).
    pub level: u8,
    pub tree: &'a KnowledgeTree,
    pub owned: &'a BTreeSet<String>,
    pub network: &'a Network,
    /// Observation of the last season (`None` before the first season).
    pub observation: Option<&'a Observation>,
    /// True state of the last season: used only for what is visible from the ground and for
    /// the model estimate of `model` levels.
    pub truth: Option<&'a SeasonTruth>,
    pub geology: Option<&'a Geology>,
    pub grid: &'a DisplayGrid,
    pub unit_elevation_m: &'a [f64],
    pub unit_area_km2: &'a [f64],
    pub karst_share: &'a [f64],
    /// Units that hold a lake or reservoir.
    pub lake_units: &'a [usize],
    pub seed: u64,
    pub season: u64,
    pub basin_area_km2: f64,
}

/// Legend of a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Legend {
    pub title: String,
    pub low: String,
    pub high: String,
    /// Ramp colours (low, middle, high), empty for categorical or plain views.
    pub ramp: Vec<[f32; 3]>,
    /// Classes of a categorical view that occur on the map.
    pub classes: Vec<(String, [f32; 3])>,
    /// Key of a view with its own meaning of solid and hatched cells: label and hatching
    /// amount of the swatch (empty: the standard measured, estimated, unknown key).
    pub key: Vec<(String, f32)>,
}

/// One view for one season.
#[derive(Clone, Debug)]
pub struct Frame {
    pub view: String,
    pub level: u8,
    pub source: Source,
    pub resolution: Resolution,
    /// Value per unit in the view unit (`NaN` unknown or not applicable).
    pub unit_value: Vec<f64>,
    /// 1-sigma uncertainty per unit (`NaN` unknown).
    pub unit_sigma: Vec<f64>,
    pub unit_kind: Vec<Kind>,
    /// Station behind a measured unit.
    pub unit_station: Vec<Option<usize>>,
    /// Texels of the display grid, see [`super::appearance`]: `[value, amount, kind, inside]`.
    pub cells: Vec<[f32; 4]>,
    /// Palette of class maps (256 colours), empty otherwise.
    pub palette: Vec<[f32; 3]>,
    pub legend: Legend,
    /// One-line statement about the state of knowledge in this view.
    pub statement: String,
    /// Counts of units by kind: measured, estimated or model, unknown.
    pub counts: [usize; 3],
}

/// Deterministic standard normal draw for (seed, season, view, unit).
pub(crate) fn draw(seed: u64, season: u64, view: &str, unit: usize) -> f64 {
    let mut h = seed ^ 0x05EE_D0F7_13A5;
    for b in view.bytes() {
        h = h.wrapping_mul(0x100_0000_01B3) ^ u64::from(b);
    }
    let mut rng = Rng::new(h);
    rng = Rng::new(rng.next_u64() ^ season.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    rng = Rng::new(rng.next_u64() ^ (unit as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    rng.next_u64();
    rng.normal()
}

/// Display factor from the measurand's unit to the view unit.
fn unit_factor(m: Measurand) -> f64 {
    match m {
        Measurand::WaterbodyStorage => 1e-6,
        // Nitrogen is measured as mg N/L, the nitrate view shows mg NO3/L.
        Measurand::Nitrogen => upstream_sim::quality::aquifer::nitrate_n_to_no3(1.0),
        _ => 1.0,
    }
}

fn applicable(input: &FrameInput, m: Option<Measurand>, unit: usize) -> bool {
    match m {
        Some(Measurand::WaterbodyStorage) => input.lake_units.contains(&unit),
        Some(Measurand::SpringDischarge) => input.karst_share.get(unit).is_some_and(|k| *k > 0.0),
        _ => true,
    }
}

/// The smallest of 1, 2, 2.5 and 5 times a power of ten that is at least `v` (> 0).
pub(crate) fn round_up(v: f64) -> f64 {
    if v.is_nan() || v <= 0.0 {
        return v;
    }
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * p)
        .find(|x| *x >= v * (1.0 - 1e-12))
        .unwrap_or(10.0 * p)
}

fn format_value(v: f64, unit: &str) -> String {
    let text = if v.abs() >= 100.0 {
        format!("{v:.0}")
    } else if v.abs() >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    };
    if unit.is_empty() || unit == "-" {
        text
    } else {
        format!("{text} {unit}")
    }
}

/// The aquifer of a unit in the player's words: how fast water seeps through the rock (the
/// hydraulic conductivity, 10^k m/s, as metres a day) and how much of its volume it gives up
/// (the specific yield).
fn aquifer_text(log10_conductivity_ms: f64, specific_yield: f64) -> String {
    let m_day = 10f64.powf(log10_conductivity_ms) * 86_400.0;
    let pace = if m_day >= 10.0 {
        "water flows through it fast"
    } else if m_day >= 0.1 {
        "water seeps through it"
    } else {
        "water barely moves through it"
    };
    let seep = if m_day >= 1.0 {
        format!("{m_day:.0} m a day")
    } else if m_day >= 0.01 {
        format!("{:.0} cm a day", m_day * 100.0)
    } else {
        format!("{:.1} mm a day", m_day * 1000.0)
    };
    format!(
        "{pace} (about {seep}); {:.0} % of the rock's volume is water a well can draw",
        specific_yield * 100.0
    )
}

/// A legend end: the value without trailing zeros (1, 0.1, 12, 1000).
fn format_bound(v: f64) -> String {
    let t = format_value(v, "");
    if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        t
    }
}

/// Readings of the measurand per unit, measured before estimated.
fn readings_by_unit(obs: &Observation, m: Measurand) -> BTreeMap<usize, &Reading> {
    let mut out: BTreeMap<usize, &Reading> = BTreeMap::new();
    for r in &obs.readings {
        let Location::Unit(u) = r.location else {
            continue;
        };
        if r.measurand != m || r.value.is_none() {
            continue;
        }
        let better = match out.get(&u) {
            None => true,
            Some(old) => old.kind != ReadingKind::Measured && r.kind == ReadingKind::Measured,
        };
        if better {
            out.insert(u, r);
        }
    }
    out
}

/// Builds the frame of `input.view` at `input.level`.
pub fn build_frame(input: &FrameInput) -> Frame {
    let view = input.view;
    let units = input.unit_area_km2.len();
    let cells_n = input.grid.width * input.grid.height;
    let measurand = view.measurand_parsed();
    let mut frame = Frame {
        view: view.id.clone(),
        level: input.level,
        source: Source::Visible,
        resolution: Resolution::Unit,
        unit_value: vec![f64::NAN; units],
        unit_sigma: vec![f64::NAN; units],
        unit_kind: vec![Kind::Unknown; units],
        unit_station: vec![None; units],
        cells: vec![[0.0; 4]; cells_n],
        palette: Vec::new(),
        legend: Legend {
            title: view.name.clone(),
            ..Legend::default()
        },
        statement: String::new(),
        counts: [0; 3],
    };
    let Some(def) = view.level_def(input.level) else {
        // Locked: plain terrain.
        frame.unit_kind = vec![Kind::NotApplicable; units];
        fill_uniform(&mut frame, input.grid, Kind::NotApplicable, 0.0);
        frame.statement = "Locked.".into();
        return frame;
    };
    frame.source = def.source;
    frame.resolution = def.resolution;
    set_legend(&mut frame, view, def);
    match def.source {
        Source::Visible => visible(&mut frame, input, measurand),
        Source::Qualitative => qualitative(&mut frame, input),
        Source::Static => static_data(&mut frame, input),
        Source::Stations | Source::Model => measured_or_model(&mut frame, input, def),
    }
    count(&mut frame);
    frame
}

fn count(frame: &mut Frame) {
    let mut c = [0usize; 3];
    for k in &frame.unit_kind {
        match k {
            Kind::Measured => c[0] += 1,
            Kind::Estimated | Kind::Model => c[1] += 1,
            Kind::Unknown => c[2] += 1,
            _ => {}
        }
    }
    frame.counts = c;
}

fn set_legend(frame: &mut Frame, view: &View, def: &Level) {
    let l = &mut frame.legend;
    l.title = if view.unit.is_empty() || view.unit == "-" {
        view.name.clone()
    } else {
        format!("{} ({})", view.name, view.unit)
    };
    let ramp: Vec<[f32; 3]> = view.ramp.iter().filter_map(|c| parse_hex(c)).collect();
    if ramp.len() == 3 && !view.categorical {
        l.ramp = ramp;
    }
    if let Some([lo, hi]) = view.range {
        let static_share = def.source == Source::Static && !view.categorical;
        if static_share {
            l.title = format!("{}: karst share of the unit", view.name);
            l.low = "0".into();
            l.high = "1".into();
        } else if def.source == Source::Stations || def.source == Source::Model {
            l.low = format_bound(lo);
            l.high = format_bound(hi);
            if view.scale == Scale::Log {
                l.title.push_str(", log scale");
            }
        }
    }
}

fn fill_uniform(frame: &mut Frame, grid: &DisplayGrid, kind: Kind, amount: f32) {
    for (c, &u) in frame.cells.iter_mut().zip(&grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            texel(0.0, amount, kind)
        };
    }
}

fn visible(frame: &mut Frame, input: &FrameInput, m: Option<Measurand>) {
    let units = frame.unit_kind.len();
    // Snow cover is visible from the ground: the share of the unit under snow, from the
    // snow water equivalent (cover saturates, so no amount can be read from it).
    let cover: Vec<f64> = (0..units)
        .map(|u| match (m, input.truth) {
            (Some(Measurand::SnowWaterEquivalent), Some(t)) => {
                1.0 - (-t.snow_mm.get(u).copied().unwrap_or(0.0).max(0.0) / SNOW_COVER_SCALE_MM)
                    .exp()
            }
            _ => 0.0,
        })
        .collect();
    frame.unit_kind = vec![Kind::Visible; units];
    for (c, &u) in frame.cells.iter_mut().zip(&input.grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            texel(cover[usize::from(u)] as f32, 0.0, Kind::Visible)
        };
    }
    frame.statement = match m {
        Some(Measurand::SnowWaterEquivalent) => {
            "Snow cover can be seen; how much water it holds is not known.".into()
        }
        Some(Measurand::WaterbodyStorage) if input.lake_units.is_empty() => {
            "No lakes or reservoirs in this basin.".into()
        }
        Some(Measurand::WaterbodyStorage) => {
            "Water surfaces are visible; storage and level are not known.".into()
        }
        Some(Measurand::Discharge) => {
            "The river lines can be seen; their flow is not measured.".into()
        }
        _ => String::new(),
    };
}

/// Snow water equivalent at which snow cover reaches 63 percent of the ground, mm.
pub const SNOW_COVER_SCALE_MM: f64 = 40.0;

fn qualitative(frame: &mut Frame, input: &FrameInput) {
    fill_uniform(frame, input.grid, Kind::Unknown, 1.0);
    frame.statement = match input.observation.map(|o| o.qualitative) {
        None => "No season has been observed yet.".into(),
        Some(Some(Qualitative::ProbablyEnough)) => {
            "Local experts: probably enough water, groundwater included. Nothing is measured."
                .into()
        }
        Some(Some(Qualitative::PossiblyTight)) => {
            "Local experts: water may become tight. Groundwater is not measured.".into()
        }
        Some(Some(Qualitative::ProbablyShort)) => {
            "Local experts: water is probably short. Groundwater is not measured.".into()
        }
        Some(None) => "Groundwater is monitored elsewhere; this level shows no values.".into(),
    };
}

fn static_data(frame: &mut Frame, input: &FrameInput) {
    let view = input.view;
    let units = frame.unit_kind.len();
    let def = view.level_def(input.level).expect("level in force");
    if view.categorical {
        let Some(geology) = input.geology else {
            fill_uniform(frame, input.grid, Kind::Unknown, 1.0);
            frame.statement = "This package has no geology data.".into();
            return;
        };
        frame.palette = vec![[0.5; 3]; 256];
        for c in &geology.classes {
            frame.palette[usize::from(c.index)] = class_color(&c.name, c.index);
        }
        let class_of_cell = |idx: usize, u: u16| -> u8 {
            match def.resolution {
                Resolution::Display => geology.display_class[idx],
                _ => geology.units[usize::from(u)].dominant_class,
            }
        };
        let mut present = BTreeSet::new();
        for (idx, (c, &u)) in frame.cells.iter_mut().zip(&input.grid.unit).enumerate() {
            if u == NO_UNIT {
                *c = [0.0; 4];
                continue;
            }
            let class = class_of_cell(idx, u);
            *c = if class == NO_CLASS {
                texel(0.0, 0.0, Kind::NotApplicable)
            } else {
                present.insert(class);
                [f32::from(class), 0.0, Kind::Static.code(), 1.0]
            };
        }
        frame.unit_kind = vec![Kind::Static; units];
        frame.legend.classes = present
            .into_iter()
            .filter_map(|i| geology.class(i))
            .map(|c| (c.name.clone(), class_color(&c.name, c.index)))
            .collect();
        frame.statement = match def.resolution {
            Resolution::Display => "Geological map 1:500,000 at display resolution.".to_string(),
            _ => "Generalised map: the dominant lithology class of every unit.".to_string(),
        };
        return;
    }
    // Karst share of the units.
    for u in 0..units {
        let k = input.karst_share.get(u).copied().unwrap_or(0.0);
        if k > 0.0 {
            frame.unit_value[u] = k;
            frame.unit_kind[u] = Kind::Static;
        } else {
            frame.unit_kind[u] = Kind::NotApplicable;
        }
    }
    for (c, &u) in frame.cells.iter_mut().zip(&input.grid.unit) {
        *c = if u == NO_UNIT {
            [0.0; 4]
        } else {
            let u = usize::from(u);
            if frame.unit_kind[u] == Kind::Static {
                texel(frame.unit_value[u] as f32, 0.0, Kind::Static)
            } else {
                texel(0.0, 0.0, Kind::NotApplicable)
            }
        };
    }
    frame.statement =
        "Karst share of the units from the generalised geology; no spring discharge is measured."
            .into();
}

/// Model uncertainty (1 sigma, value units) of `view` at value `v` for the owned nodes.
pub fn model_sigma(input: &FrameInput, def: &Level, v: f64) -> f64 {
    let view = input.view;
    let quantity = view
        .quantity_parsed()
        .expect("model level has a quantity (validated)");
    let prior = ((view.prior_rel_sigma * v.abs()).powi(2) + view.prior_abs_sigma.powi(2)).sqrt();
    prior
        * input
            .tree
            .band_width(quantity, input.owned, input.basin_area_km2)
        * def.sigma_factor
}

fn measured_or_model(frame: &mut Frame, input: &FrameInput, def: &Level) {
    let view = input.view;
    let units = frame.unit_kind.len();
    let m = view.measurand_parsed().expect("validated");
    let model = def.source == Source::Model;
    let factor = unit_factor(m);
    let (lo, hi) = view.range.map_or((0.0, 1.0), |r| (r[0], r[1]));
    let readings = input
        .observation
        .map(|o| readings_by_unit(o, m))
        .unwrap_or_default();
    // Raw values (head, not depth) per unit with sigma and kind.
    let mut raw = vec![f64::NAN; units];
    let mut sigma = vec![f64::NAN; units];
    for u in 0..units {
        if !applicable(input, Some(m), u) {
            frame.unit_kind[u] = Kind::NotApplicable;
            continue;
        }
        let reading = readings.get(&u);
        let truth = input.truth.and_then(|t| m.truth(t, u));
        let mut set = |value: f64, s: f64, kind: Kind, station: Option<usize>| {
            raw[u] = value * factor;
            sigma[u] = s * factor;
            frame.unit_kind[u] = kind;
            frame.unit_station[u] = station;
        };
        match reading {
            Some(r) if r.kind == ReadingKind::Measured => {
                set(
                    r.value.unwrap_or(f64::NAN),
                    r.sigma,
                    Kind::Measured,
                    r.station,
                );
                continue;
            }
            _ => {}
        }
        let estimate = reading.map(|r| (r.value.unwrap_or(f64::NAN), r.sigma));
        let modelled = if model {
            truth.map(|t| {
                let s = model_sigma(input, def, t);
                let mut v = t + s * draw(input.seed, input.season, &view.id, u);
                if m.non_negative() {
                    v = v.max(0.0);
                }
                (v, s)
            })
        } else {
            None
        };
        match (estimate, modelled) {
            (Some((ev, es)), Some((mv, ms))) => {
                if es <= ms {
                    set(ev, es, Kind::Estimated, None);
                } else {
                    set(mv, ms, Kind::Model, None);
                }
            }
            (Some((ev, es)), None) => set(ev, es, Kind::Estimated, None),
            (None, Some((mv, ms))) => set(mv, ms, Kind::Model, None),
            (None, None) => frame.unit_kind[u] = Kind::Unknown,
        }
    }
    // Unit values in the view unit (depth below ground for groundwater).
    let to_view = |u: usize, head: f64| -> f64 {
        match view.transform {
            Transform::None => head,
            Transform::DepthBelowGround => input.unit_elevation_m[u] - head,
        }
    };
    for u in 0..units {
        if raw[u].is_finite() {
            frame.unit_value[u] = to_view(u, raw[u]);
            frame.unit_sigma[u] = sigma[u];
        }
    }
    let hi = if view.range_follows_data && view.scale == Scale::Linear {
        let top = frame
            .unit_value
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(hi, f64::max);
        let hi_data = if top > hi { round_up(top) } else { hi };
        if hi_data > hi && !frame.legend.high.is_empty() {
            frame.legend.high = format_bound(hi_data);
        }
        hi_data
    } else {
        hi
    };
    let amount_of =
        |value: f64, s: f64| uncertainty_amount(normalised_sigma(value, s, lo, hi, view.scale));
    let cell_known = |u: usize| frame.unit_kind[u];
    let mut cells = vec![[0.0f32; 4]; frame.cells.len()];
    if def.resolution == Resolution::Display && view.interpolate.as_deref() == Some("idw") {
        let known: Vec<usize> = (0..units).filter(|&u| raw[u].is_finite()).collect();
        for (idx, &cu) in input.grid.unit.iter().enumerate() {
            if cu == NO_UNIT {
                continue;
            }
            let (x, y) = (
                (idx % input.grid.width) as f32 + 0.5,
                (idx / input.grid.width) as f32 + 0.5,
            );
            let (mut w_sum, mut head, mut s2) = (0.0f64, 0.0f64, 0.0f64);
            for &u in &known {
                let c = input.grid.centroid(u);
                let d2 = f64::from((c[0] - x).powi(2) + (c[1] - y).powi(2)).max(0.25);
                let w = 1.0 / d2;
                w_sum += w;
                head += w * raw[u];
                s2 += w * sigma[u].powi(2);
            }
            if w_sum <= 0.0 {
                cells[idx] = texel(0.0, 1.0, Kind::Unknown);
                continue;
            }
            let head = head / w_sum;
            let s = (s2 / w_sum).sqrt();
            let value = match view.transform {
                Transform::None => head,
                Transform::DepthBelowGround => f64::from(input.grid.elevation_m[idx]) - head,
            };
            cells[idx] = texel(
                normalise(value, lo, hi, view.scale),
                amount_of(value, s),
                Kind::Model,
            );
        }
    } else {
        for (idx, &cu) in input.grid.unit.iter().enumerate() {
            if cu == NO_UNIT {
                continue;
            }
            let u = usize::from(cu);
            cells[idx] = match cell_known(u) {
                Kind::NotApplicable => texel(0.0, 0.0, Kind::NotApplicable),
                Kind::Unknown => texel(0.0, 1.0, Kind::Unknown),
                kind => texel(
                    normalise(frame.unit_value[u], lo, hi, view.scale),
                    amount_of(frame.unit_value[u], frame.unit_sigma[u]),
                    kind,
                ),
            };
        }
    }
    frame.cells = cells;
    let [measured, estimated, unknown] = {
        count(frame);
        frame.counts
    };
    let total = measured + estimated + unknown;
    frame.statement = match (input.observation, measured + estimated) {
        (None, _) => "No season has been observed yet.".into(),
        (Some(_), 0) => "No values: nothing measures this quantity yet.".into(),
        _ => format!(
            "{measured} of {total} units measured, {estimated} {}, {unknown} not known.",
            if model {
                "from the model or estimated"
            } else {
                "estimated from neighbours"
            }
        ),
    };
}

/// What the inspector shows for one unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    pub title: String,
    /// Label and text rows.
    pub rows: Vec<(String, String)>,
    /// Source line: measured by station X, estimated from neighbours, not known, ...
    pub source: String,
    pub kind: Kind,
}

/// Inspector content for `unit` in the frame of the view.
pub fn inspect(input: &FrameInput, frame: &Frame, unit: usize) -> Inspection {
    let view = input.view;
    let mut rows = Vec::new();
    let units = frame.unit_kind.len();
    if unit >= units {
        return Inspection {
            title: "No unit".into(),
            rows,
            source: String::new(),
            kind: Kind::NotApplicable,
        };
    }
    rows.push((
        "Unit".into(),
        format!(
            "{unit}, {:.0} km2, mean elevation {:.0} m",
            input.unit_area_km2[unit], input.unit_elevation_m[unit]
        ),
    ));
    let kind = frame.unit_kind[unit];
    let value = frame.unit_value[unit];
    let sigma = frame.unit_sigma[unit];
    let unit_label = &view.unit;
    let def = view.level_def(frame.level);
    let source = match kind {
        Kind::Measured => {
            let st = frame.unit_station[unit].and_then(|s| input.network.stations.get(s));
            match st {
                Some(s) => {
                    let name = input
                        .network
                        .types
                        .get(&s.type_id)
                        .map_or(s.type_id.as_str(), |t| t.name.as_str());
                    let whose = if s.shared {
                        ", shared by the neighbour"
                    } else {
                        ""
                    };
                    format!("measured by station {} ({name}{whose})", s.id)
                }
                None => "measured".to_string(),
            }
        }
        Kind::Estimated if view.id == "water_use" => {
            "census and supply statistics; household wells estimated (not metered)".to_string()
        }
        Kind::Estimated => "estimated from neighbouring measurements".to_string(),
        Kind::Model => {
            let band = view.quantity_parsed().map_or(1.0, |q| {
                input.tree.band_width(q, input.owned, input.basin_area_km2)
            });
            format!("model estimate; uncertainty set by the owned knowledge (band width {band:.2})")
        }
        Kind::Unknown => "not known".to_string(),
        Kind::Static if view.id == "water_use" => "census and supply statistics".to_string(),
        Kind::Static => "map data".to_string(),
        Kind::Visible => "visible from the ground, not measured".to_string(),
        Kind::NotApplicable => "no such feature in this unit".to_string(),
    };
    if value.is_finite() && !view.categorical {
        let text = if sigma.is_finite() {
            format!(
                "{} +- {}",
                format_value(value, unit_label),
                format_value(sigma, "")
            )
        } else {
            format_value(value, unit_label)
        };
        let label = if view.id == "water_use" {
            "Water use".to_string()
        } else if frame.source == Source::Static {
            "Karst share".to_string()
        } else if view.transform == Transform::DepthBelowGround {
            "Depth to water table".to_string()
        } else {
            view.name.clone()
        };
        rows.push((label, text));
    } else if !view.categorical
        && kind == Kind::Visible
        && frame.cells.iter().any(|c| c[2] == Kind::Visible.code())
    {
        // Snow cover.
        if let Some(c) = cell_of_unit(input.grid, &frame.cells, unit)
            && view.measurand_parsed() == Some(Measurand::SnowWaterEquivalent)
        {
            rows.push((
                "Snow cover".into(),
                format!("{:.0} % of the unit", c[0] * 100.0),
            ));
        }
    }
    if let Some(g) = input.geology
        && let Some(def) = def
    {
        // The rock of the unit belongs to the geology and groundwater views; the other class
        // maps (land cover, wetlands, ecology) show their own classes.
        let show_class = view.id == "geology"
            || (view.id == "groundwater"
                && input.owned.contains("pumping_tests")
                && frame.level >= 3);
        if show_class && let Some(c) = g.dominant_class_info(unit) {
            let u = &g.units[unit];
            rows.push((
                "Rock".into(),
                format!(
                    "{} ({:.0} % of the unit)",
                    c.name,
                    u.dominant_fraction * 100.0
                ),
            ));
            if def.resolution == Resolution::Display || view.id == "groundwater" {
                let karst = input.karst_share.get(unit).copied().unwrap_or(0.0);
                rows.push((
                    "Karst".into(),
                    if karst < 0.005 {
                        "none: no caves or sinkholes carry the water".into()
                    } else {
                        format!(
                            "{:.0} % of the unit: water sinks into caves and leaves at springs",
                            karst * 100.0
                        )
                    },
                ));
                if u.log10_conductivity_ms.is_finite() {
                    rows.push((
                        "Aquifer".into(),
                        aquifer_text(u.log10_conductivity_ms, u.specific_yield),
                    ));
                }
            }
        }
    }
    Inspection {
        title: view.name.clone(),
        rows,
        source,
        kind,
    }
}

fn cell_of_unit(grid: &DisplayGrid, cells: &[[f32; 4]], unit: usize) -> Option<[f32; 4]> {
    grid.unit
        .iter()
        .position(|&u| usize::from(u) == unit && u != NO_UNIT)
        .map(|i| cells[i])
}

/// Flat RGBA values of the cells (for a float texture).
pub fn cells_flat(frame: &Frame) -> Vec<f32> {
    frame.cells.iter().flatten().copied().collect()
}

/// Ramp colour of a normalised value (helper for legends and tests).
pub fn legend_color(frame: &Frame, t: f32) -> Option<[f32; 3]> {
    if frame.legend.ramp.len() == 3 {
        Some(ramp_color(
            &[
                frame.legend.ramp[0],
                frame.legend.ramp[1],
                frame.legend.ramp[2],
            ],
            t,
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        geology::{ClassInfo, UnitGeology},
        knowledge_state::Knowledge,
        views::table::ViewTable,
    };
    use upstream_sim::observe::observation::ObserveConfig;

    /// Chain 0 -> 1 -> 2 -> 3 with a side unit 4 -> 3, as in the observation tests.
    fn truth() -> SeasonTruth {
        SeasonTruth {
            days: 91,
            precipitation_mm: vec![300.0; 5],
            temperature_c: vec![8.0; 5],
            discharge_m3s: vec![1.0, 2.5, 3.0, 4.5, 0.8],
            peak_discharge_m3s: Vec::new(),
            low_discharge_m3s: Vec::new(),
            waterbody_storage_m3: vec![None, None, Some(2.0e6), None, None],
            groundwater_head_m: vec![600.0, 590.0, 580.0, 570.0, 610.0],
            soil_saturation: vec![0.7; 5],
            snow_mm: vec![0.0, 10.0, 40.0, 120.0, 300.0],
            frozen_fraction: vec![0.0, 0.1, 0.4, 0.8, 1.0],
            basin_storage_mm: 900.0,
            area_km2: vec![10.0; 5],
            upstream_area_km2: vec![10.0, 20.0, 30.0, 50.0, 10.0],
            downstream: vec![Some(1), Some(2), Some(3), None, Some(3)],
            total_area_km2: 50.0,
            ..SeasonTruth::default()
        }
    }

    /// 5 x 2 display grid, one column per unit, ground at 700 m (slightly rising to the east).
    fn grid() -> DisplayGrid {
        let unit = (0..10).map(|i| (i % 5) as u16).collect();
        let elevation = (0..10).map(|i| 700.0 + (i % 5) as f32).collect();
        DisplayGrid::new(5, 2, unit, elevation, 5)
    }

    struct Setup {
        table: ViewTable,
        knowledge: Knowledge,
        grid: DisplayGrid,
        truth: SeasonTruth,
        elevation: Vec<f64>,
        area: Vec<f64>,
        karst: Vec<f64>,
        geology: Geology,
    }

    fn setup(nodes: &[&str], stations: &[(&str, Location)]) -> Setup {
        let mut knowledge = Knowledge::new(11);
        for n in nodes {
            knowledge.grant_node(n).unwrap();
        }
        for (t, l) in stations {
            knowledge.add_station(t, *l, None).unwrap();
        }
        let truth = truth();
        knowledge.observation = Some(
            knowledge
                .network
                .clone()
                .observe(&truth, &ObserveConfig::new(11, 0)),
        );
        let class = |index: u8, name: &str, karst| ClassInfo {
            index,
            name: name.into(),
            karst_share: karst,
            log10_conductivity_ms: Some(-5.0),
            specific_yield: Some(0.02),
            specific_yield_range: None,
        };
        let unit_geo = |c| UnitGeology {
            dominant_class: c,
            dominant_fraction: 0.9,
            log10_conductivity_ms: -5.0,
            specific_yield: 0.02,
            specific_yield_min: f64::NAN,
            specific_yield_max: f64::NAN,
        };
        let geology = Geology {
            classes: vec![
                class(3, "carbonatic rock", 1.0),
                class(9, "paragneiss", 0.0),
            ],
            display_class: (0..10).map(|i| if i % 5 < 2 { 9 } else { 3 }).collect(),
            units: vec![
                unit_geo(3),
                unit_geo(3),
                unit_geo(3),
                unit_geo(9),
                unit_geo(9),
            ],
        };
        Setup {
            table: ViewTable::default_table(),
            knowledge,
            grid: grid(),
            truth,
            elevation: vec![700.0, 701.0, 702.0, 703.0, 704.0],
            area: vec![10.0; 5],
            karst: vec![1.0, 1.0, 0.5, 0.0, 0.0],
            geology,
        }
    }

    fn frame_of(s: &Setup, view: &str, with_truth: bool) -> (Frame, u8) {
        let v = s.table.view(view).unwrap();
        let status = v.resolve(
            s.knowledge.owned(),
            &s.knowledge.station_types_present(),
            &s.knowledge.tree,
            &s.knowledge.network.types,
        );
        let input = input_of(s, v, status.level, with_truth);
        (build_frame(&input), status.level)
    }

    fn input_of<'a>(s: &'a Setup, v: &'a View, level: u8, with_truth: bool) -> FrameInput<'a> {
        FrameInput {
            view: v,
            level,
            tree: &s.knowledge.tree,
            owned: s.knowledge.owned(),
            network: &s.knowledge.network,
            observation: s.knowledge.observation.as_ref(),
            truth: with_truth.then_some(&s.truth),
            geology: Some(&s.geology),
            grid: &s.grid,
            unit_elevation_m: &s.elevation,
            unit_area_km2: &s.area,
            karst_share: &s.karst,
            lake_units: &[2],
            seed: 11,
            season: 0,
            basin_area_km2: 50.0,
        }
    }

    #[test]
    fn legend_range_follows_data_above_the_table_range() {
        assert_eq!(round_up(19.8), 20.0);
        assert_eq!(round_up(12.0), 20.0);
        assert_eq!(round_up(21.0), 25.0);
        assert_eq!(round_up(130.0), 200.0);
        assert_eq!(round_up(0.04), 0.05);
        let s = setup(&["hydrological_model"], &[]);
        let base = s.table.view("groundwater").unwrap().clone();
        let level = 3;
        // Depths of about 100 to 130 m against a table range of 0 to 50 m.
        let mut fixed = base.clone();
        fixed.range = Some([0.0, 50.0]);
        let f = build_frame(&input_of(&s, &fixed, level, true));
        assert_eq!(f.legend.high, "50");
        assert!(f.cells.iter().filter(|c| c[3] > 0.0).all(|c| c[0] >= 0.999));
        let mut follows = fixed.clone();
        follows.range_follows_data = true;
        let g = build_frame(&input_of(&s, &follows, level, true));
        let top = g.unit_value.iter().copied().fold(0.0, f64::max);
        assert!(top > 50.0);
        assert_eq!(g.legend.high, format_bound(round_up(top)));
        assert!(g.cells.iter().filter(|c| c[3] > 0.0).all(|c| c[0] < 0.999));
        // Data inside the table range keep it.
        let mut wide = follows.clone();
        wide.range = Some([0.0, 600.0]);
        assert_eq!(
            build_frame(&input_of(&s, &wide, level, true)).legend.high,
            "600"
        );
    }

    #[test]
    fn groundwater_without_knowledge_is_a_statement_and_unknown_everywhere() {
        let s = setup(&[], &[]);
        let (f, level) = frame_of(&s, "groundwater", true);
        assert_eq!(level, 1);
        assert_eq!(f.source, Source::Qualitative);
        assert!(f.unit_value.iter().all(|v| v.is_nan()), "no numbers");
        assert!(
            f.cells
                .iter()
                .all(|c| c[2] == Kind::Unknown.code() && c[1] == 1.0)
        );
        assert!(f.statement.contains("Local experts"), "{}", f.statement);
    }

    #[test]
    fn wells_give_measured_values_and_flagged_estimates_from_the_observation_only() {
        let s = setup(
            &["groundwater_wells"],
            &[("groundwater_well", Location::Unit(2))],
        );
        let (f, level) = frame_of(&s, "groundwater", true);
        assert_eq!(level, 2);
        assert_eq!(f.unit_kind[2], Kind::Measured);
        assert_eq!(f.unit_station[2], Some(0));
        for u in [0, 1, 3, 4] {
            assert_eq!(f.unit_kind[u], Kind::Estimated, "unit {u}");
            assert!(
                f.unit_sigma[u] >= 5.0,
                "method error of an estimate: {}",
                f.unit_sigma[u]
            );
        }
        // Depth below ground = ground elevation minus the measured head (about 580 m a.s.l.).
        assert!(
            (f.unit_value[2] - (702.0 - 580.0)).abs() < 3.0,
            "{}",
            f.unit_value[2]
        );
        assert!(
            f.unit_sigma[2] < f.unit_sigma[0],
            "measured is surer than estimated"
        );
        // The truth is not used on this level: the frame is the same without it.
        let (g, _) = frame_of(&s, "groundwater", false);
        assert_eq!(
            f.unit_value.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            g.unit_value.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(f.cells, g.cells);
        assert_eq!(f.counts, [1, 4, 0]);
        // More uncertainty draws more hatching: the well cell is surer than a neighbour.
        let cell = |u: usize| f.cells[u];
        assert!(cell(2)[1] < cell(0)[1]);
    }

    #[test]
    fn model_levels_are_deterministic_and_tighten_with_knowledge() {
        let model = setup(&["hydrological_model"], &[]);
        let (a, level) = frame_of(&model, "groundwater", true);
        assert_eq!(level, 3);
        let (b, _) = frame_of(&model, "groundwater", true);
        assert_eq!(a.cells, b.cells, "same seed, same frame");
        assert!(a.unit_kind.iter().all(|k| *k == Kind::Model));
        let sigma_model = a.unit_sigma[0];
        assert!(
            (sigma_model - 40.0).abs() < 1e-9,
            "prior 40 m, band width 1"
        );
        // Not equal to the truth: the model is never exact.
        assert!((a.unit_value[0] - (700.0 - 600.0)).abs() > 1e-6);
        // Wells and characterisation tighten the band width (0.5 * 0.7 * 0.7).
        let full = setup(
            &[
                "hydrological_model",
                "groundwater_wells",
                "pumping_tests",
                "geophysics",
            ],
            &[("groundwater_well", Location::Unit(2))],
        );
        let (c, level) = frame_of(&full, "groundwater", true);
        assert_eq!(level, 4);
        assert_eq!(c.resolution, Resolution::Display);
        assert_eq!(c.unit_kind[2], Kind::Measured);
        // Where an estimate from the well is surer than the model, the estimate is shown.
        assert_eq!(c.unit_kind[0], Kind::Estimated);
        let nodes_only = setup(
            &[
                "hydrological_model",
                "groundwater_wells",
                "pumping_tests",
                "geophysics",
            ],
            &[],
        );
        let v = nodes_only.table.view("groundwater").unwrap();
        let tight = build_frame(&input_of(&nodes_only, v, 4, true));
        assert!((tight.unit_sigma[0] - 40.0 * 0.245).abs() < 1e-9);
        // Another seed gives another draw.
        let mut other = model;
        other.knowledge.seed = 12;
        let v = other.table.view("groundwater").unwrap();
        let mut input = input_of(&other, v, 3, true);
        input.seed = 12;
        assert_ne!(build_frame(&input).unit_value, a.unit_value);
    }

    #[test]
    fn fine_resolution_interpolates_between_units_and_follows_the_ground() {
        let s = setup(
            &[
                "hydrological_model",
                "groundwater_wells",
                "pumping_tests",
                "geophysics",
            ],
            &[],
        );
        let (f, _) = frame_of(&s, "groundwater", true);
        // Display cells of one unit differ at fine resolution (the interpolated head varies
        // across the cell column of a neighbour), and there is a texel for every cell.
        assert_eq!(f.cells.len(), 10);
        assert!(
            f.cells
                .iter()
                .all(|c| c[3] == 1.0 && c[2] == Kind::Model.code())
        );
        let top = f.cells[0][0];
        let bottom = f.cells[5][0];
        assert!(
            (top - bottom).abs() < 1e-6,
            "same column, same ground in this grid"
        );
        assert!(
            f.cells[0][0] != f.cells[4][0],
            "values differ along the map"
        );
    }

    #[test]
    fn geology_levels_differ_in_resolution() {
        let s = setup(&["nmhs"], &[]);
        let (f1, level) = frame_of(&s, "geology", true);
        assert_eq!(level, 1);
        // Unit level: every cell of a unit has the unit's dominant class.
        assert_eq!(f1.cells[0][0], 3.0);
        assert_eq!(f1.cells[3][0], 9.0);
        assert_eq!(f1.legend.classes.len(), 2);
        let s2 = setup(&["nmhs", "geophysics"], &[]);
        let (f2, level) = frame_of(&s2, "geology", true);
        assert_eq!(level, 2);
        // Display resolution: the class map has other values in unit 0 (class 9 in the map).
        assert_eq!(f2.cells[0][0], 9.0);
        assert_eq!(f2.cells[2][0], 3.0);
        assert_ne!(f1.cells, f2.cells);
        assert_eq!(f2.palette.len(), 256);
        assert!(
            f2.cells.iter().all(|c| c[1] == 0.0),
            "map data carries no uncertainty"
        );
    }

    #[test]
    fn lakes_are_visible_but_their_storage_needs_a_gauge() {
        let s = setup(&[], &[]);
        let (f, level) = frame_of(&s, "lakes", true);
        assert_eq!(level, 1);
        assert!(f.unit_value.iter().all(|v| v.is_nan()));
        let gauged = setup(&["lake_gauges"], &[("lake_level_gauge", Location::Unit(2))]);
        let (f, level) = frame_of(&gauged, "lakes", true);
        assert_eq!(level, 2);
        assert_eq!(f.unit_kind[2], Kind::Measured);
        assert!(
            (f.unit_value[2] - 2.0).abs() < 0.3,
            "{} Mm3",
            f.unit_value[2]
        );
        assert_eq!(f.unit_kind[0], Kind::NotApplicable, "no lake there");
        let v = gauged.table.view("lakes").unwrap();
        let ins = inspect(&input_of(&gauged, v, 2, true), &f, 2);
        assert!(
            ins.source.starts_with("measured by station 0"),
            "{}",
            ins.source
        );
    }

    #[test]
    fn snow_cover_is_visible_but_water_equivalent_needs_weather_knowledge() {
        let s = setup(&[], &[]);
        let (f, level) = frame_of(&s, "snow", true);
        assert_eq!(level, 1);
        assert!(f.unit_value.iter().all(|v| v.is_nan()));
        assert!(f.cells[4][0] > f.cells[0][0], "more snow, more cover");
        let known = setup(&["rain_gauges", "weather_stations"], &[]);
        let (f, level) = frame_of(&known, "snow", true);
        assert_eq!(level, 2);
        assert!(f.unit_kind.iter().all(|k| *k == Kind::Model));
        assert!(f.unit_sigma.iter().all(|s| *s > 0.0));
    }

    #[test]
    fn soil_frost_needs_a_probe_or_the_model_and_shows_uncertainty() {
        let locked = setup(&[], &[]);
        assert_eq!(frame_of(&locked, "frost", true).1, 0);
        // A soil-temperature station is unlocked by the weather-station node.
        let probe = setup(
            &["weather_stations"],
            &[("soil_temperature_station", Location::Unit(2))],
        );
        let (f, level) = frame_of(&probe, "frost", true);
        assert_eq!(level, 1);
        assert_eq!(f.unit_kind[2], Kind::Measured);
        assert!(
            (f.unit_value[2] - 0.4).abs() < 0.4,
            "probe near 0.4: {}",
            f.unit_value[2]
        );
        assert_eq!(f.unit_kind[0], Kind::Estimated);
        let model = setup(&["weather_stations", "hydrological_model"], &[]);
        let (m, level) = frame_of(&model, "frost", true);
        assert_eq!(level, 2);
        assert!(m.unit_kind.iter().all(|k| *k == Kind::Model));
        assert!(m.unit_sigma.iter().all(|s| *s > 0.0));
        let both = setup(
            &["weather_stations", "hydrological_model"],
            &[("soil_temperature_station", Location::Unit(2))],
        );
        let (b, level) = frame_of(&both, "frost", true);
        assert_eq!(level, 3);
        assert_eq!(b.unit_kind[2], Kind::Measured);
        assert!(b.unit_sigma[0] < m.unit_sigma[0], "level 3 is more certain");
    }

    #[test]
    fn inspector_names_the_source() {
        let s = setup(
            &["groundwater_wells"],
            &[("groundwater_well", Location::Unit(2))],
        );
        let (f, level) = frame_of(&s, "groundwater", false);
        let v = s.table.view("groundwater").unwrap();
        let input = input_of(&s, v, level, false);
        let measured = inspect(&input, &f, 2);
        assert!(
            measured.source.contains("measured by station 0"),
            "{}",
            measured.source
        );
        assert!(measured.rows.iter().any(|r| r.0 == "Depth to water table"));
        assert_eq!(
            inspect(&input, &f, 0).source,
            "estimated from neighbouring measurements"
        );
        let (g, _) = frame_of(&setup(&[], &[]), "groundwater", false);
        let empty = setup(&[], &[]);
        let input = input_of(&empty, v, 1, false);
        assert_eq!(inspect(&input, &g, 1).source, "not known");
    }
}
