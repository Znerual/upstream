//! Ecological status of river reaches (roadmap item 17): a pressure-based estimate of the class
//! of the EU Water Framework Directive (high, good, moderate, poor, bad) per unit and season.
//!
//! The model has no fish and no invertebrates. It scores the supporting elements that the
//! simulation computes against published thresholds and combines them one-out-all-out (the
//! worst element sets the class; WFD Annex V 1.4.2 and CIS Guidance No. 13, 2005):
//!
//! | Element | Measure | Class boundaries |
//! |---|---|---|
//! | Flow regime | paired indices of the altered against the natural daily flow of the same days (a reference run without water use and reservoirs): magnitude, low flow (7-day minimum), high flow (1-day maximum), variability (mean daily change); each `min(a, n) / max(a, n)` | ratio indices after IAHRIS (Martinez Santa-Maria and Fernandez Yuste 2010), mean of the four as EQR, boundaries 0.8 / 0.6 / 0.4 / 0.2 |
//! | Residual flow | at a diversion: the flow left in the river against the natural flow at the intake (magnitude and 7-day minimum indices) | as flow |
//! | Hydropeaking | peak-to-base ratio below storage plants (`hydropower.rs`) | 1:1.5, 1:3 (good status, QZV Oekologie OG 2010 section 13 (3)), 1:5, 1:10 |
//! | Temperature | season maximum of the daily water temperature against the limit of the reach's fish region | over the limit by 0, 1, 3 K |
//! | Nutrients | mean nitrate-N and total P against the good/moderate boundary | 0.5, 1, 2, 4 times the boundary |
//! | Continuity | impassable barriers on the reach (survey of the transverse structures, else the plants' weirs and dams) with the player's fish passes | none high, all passable good, by density moderate, poor, bad |
//! | Floodplain | share of the restorable floodplain reconnected | EQR `base + (1 - base) share` |
//!
//! An element without data or without the pressure on a reach (no plant, no floodplain, no
//! quality chain) is left out. EQR class boundaries 0.8 / 0.6 / 0.4 / 0.2 are the common
//! convention of equidistant classes (CIS Guidance No. 13). All thresholds are inputs
//! (`regions/common/ecology.toml`); which are published and which are estimates is said there.

use crate::waterbodies::Defaults;

/// Ecological status class after the WFD.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    High,
    Good,
    Moderate,
    Poor,
    Bad,
}

impl Class {
    pub const ALL: [Class; 5] = [
        Class::High,
        Class::Good,
        Class::Moderate,
        Class::Poor,
        Class::Bad,
    ];

    /// Class of an ecological quality ratio (1 = reference) with the lower boundaries of high,
    /// good, moderate and poor.
    pub fn from_eqr(eqr: f64, bounds: &[f64; 4]) -> Class {
        if eqr >= bounds[0] {
            Class::High
        } else if eqr >= bounds[1] {
            Class::Good
        } else if eqr >= bounds[2] {
            Class::Moderate
        } else if eqr >= bounds[3] {
            Class::Poor
        } else {
            Class::Bad
        }
    }

    /// Class of a pressure value where larger is worse, with the upper limits of high, good,
    /// moderate and poor.
    pub fn from_pressure(value: f64, limits: &[f64; 4]) -> Class {
        if value <= limits[0] {
            Class::High
        } else if value <= limits[1] {
            Class::Good
        } else if value <= limits[2] {
            Class::Moderate
        } else if value <= limits[3] {
            Class::Poor
        } else {
            Class::Bad
        }
    }

    /// 1 (high) to 5 (bad), the numbering of the WFD reporting.
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    pub fn from_number(n: u8) -> Option<Class> {
        Class::ALL.get(usize::from(n.checked_sub(1)?)).copied()
    }

    /// Score for means: 1 high, 0.75 good, 0.5 moderate, 0.25 poor, 0 bad.
    pub fn score(self) -> f64 {
        1.0 - 0.25 * f64::from(self as u8)
    }

    pub fn name(self) -> &'static str {
        match self {
            Class::High => "high",
            Class::Good => "good",
            Class::Moderate => "moderate",
            Class::Poor => "poor",
            Class::Bad => "bad",
        }
    }

    /// Good or better (the WFD objective).
    pub fn meets_objective(self) -> bool {
        self <= Class::Good
    }
}

/// The elements of the score.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Element {
    Flow,
    ResidualFlow,
    Hydropeaking,
    Temperature,
    Nutrients,
    Continuity,
    Floodplain,
    Riparian,
}

impl Element {
    pub const ALL: [Element; 8] = [
        Element::Flow,
        Element::ResidualFlow,
        Element::Hydropeaking,
        Element::Temperature,
        Element::Nutrients,
        Element::Continuity,
        Element::Floodplain,
        Element::Riparian,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Element::Flow => "flow regime",
            Element::ResidualFlow => "residual flow",
            Element::Hydropeaking => "hydropeaking",
            Element::Temperature => "water temperature",
            Element::Nutrients => "nutrients",
            Element::Continuity => "continuity",
            Element::Floodplain => "floodplain",
            Element::Riparian => "riparian zone",
        }
    }
}

/// Thresholds of the score (`regions/common/ecology.toml` and an optional region layer).
#[derive(Clone, Debug, PartialEq)]
pub struct Thresholds {
    /// Lower EQR boundaries of high, good, moderate, poor.
    pub eqr: [f64; 4],
    /// Upper peak-to-base ratios of high, good, moderate, poor.
    pub peaking: [f64; 4],
    /// Exceedance (K) of the good-status temperature above which a reach is poor (moderate up to
    /// the first value, poor up to the second, bad above).
    pub temperature_excess_k: [f64; 2],
    /// Fish regions by the mean elevation of the unit: name, lower bound of the elevation (m),
    /// the temperature limits of high and good status (degrees C), highest region first.
    pub fish_regions: Vec<FishRegion>,
    /// Good/moderate boundaries of the mean nitrate-N (mg/L) and total P (mg/L).
    pub nitrate_n_mg_l: f64,
    pub phosphorus_mg_l: f64,
    /// Upper multiples of the boundary for high, good, moderate, poor.
    pub nutrient_factors: [f64; 4],
    /// Share of upstream migrants that pass a fish pass (the displayed passability of a
    /// barrier with one; a barrier without one passes none).
    pub fish_pass_passability: f64,
    /// Impassable barriers on a reach that make it poor (one makes it moderate) and bad.
    pub barriers_poor: usize,
    pub barriers_bad: usize,
    /// With a barrier survey of the reach: impassable barriers per km of river up to which the
    /// reach is good, moderate and poor (bad above).
    pub density_good_per_km: f64,
    pub density_moderate_per_km: f64,
    pub density_poor_per_km: f64,
    /// Residual flow: share of the natural mean flow a diversion may take for high status, and
    /// the shares of the natural season minimum the residual minimum must keep for moderate and
    /// poor (the natural minimum itself is good).
    pub residual_high_abstraction: f64,
    pub residual_low_moderate: f64,
    pub residual_low_poor: f64,
    /// Floodplain EQR without reconnection (`base`); full reconnection gives 1.
    pub floodplain_base: f64,
    /// Seasons averaged for the status (a year).
    pub seasons: usize,
}

impl Thresholds {
    pub fn from_layers(layers: &[&str]) -> Result<Self, String> {
        let d = Defaults::from_layers(layers)?;
        let four = |path: &str| -> Result<[f64; 4], String> {
            match d.value(path)? {
                toml::Value::Array(a) => {
                    let v: Vec<f64> = a
                        .iter()
                        .filter_map(|x| x.as_float().or(x.as_integer().map(|i| i as f64)))
                        .collect();
                    v.try_into()
                        .map_err(|_| format!("{path} needs four numbers"))
                }
                _ => Err(format!("{path} needs four numbers")),
            }
        };
        let regions = match d.value("temperature.fish_regions")? {
            toml::Value::Array(a) => a
                .iter()
                .map(|r| {
                    let t = r.as_table().ok_or("fish_regions: tables")?;
                    let n = |k: &str| {
                        t.get(k)
                            .and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
                            .ok_or(format!("fish_regions: {k}"))
                    };
                    Ok(FishRegion {
                        name: t
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        min_elevation_m: n("min_elevation_m")?,
                        high_c: n("high_c")?,
                        good_c: n("good_c")?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            _ => return Err("temperature.fish_regions must be a list".into()),
        };
        Ok(Self {
            eqr: four("classes.eqr_bounds")?,
            peaking: four("hydropeaking.ratio_limits")?,
            temperature_excess_k: {
                let v = four("temperature.excess_limits_k")?;
                [v[2], v[3]]
            },
            fish_regions: regions,
            nitrate_n_mg_l: d.number("nutrients.nitrate_n_mg_l")?,
            phosphorus_mg_l: d.number("nutrients.phosphorus_mg_l")?,
            nutrient_factors: four("nutrients.factors")?,
            fish_pass_passability: d.number("continuity.fish_pass_passability")?,
            barriers_poor: d.number("continuity.barriers_poor")? as usize,
            barriers_bad: d.number("continuity.barriers_bad")? as usize,
            density_good_per_km: d.number("continuity.density_good_per_km")?,
            density_moderate_per_km: d.number("continuity.density_moderate_per_km")?,
            density_poor_per_km: d.number("continuity.density_poor_per_km")?,
            residual_high_abstraction: d.number("residual_flow.high_abstraction")?,
            residual_low_moderate: d.number("residual_flow.low_moderate")?,
            residual_low_poor: d.number("residual_flow.low_poor")?,
            floodplain_base: d.number("floodplain.base_eqr")?,
            seasons: d.number("status.seasons")? as usize,
        })
    }

    /// Fish region and its good-status temperature limit of a reach at `elevation_m`.
    pub fn fish_region(&self, elevation_m: f64) -> (&str, f64) {
        self.region_of(elevation_m)
            .map_or(("", f64::INFINITY), |r| (r.name.as_str(), r.good_c))
    }

    fn region_of(&self, elevation_m: f64) -> Option<&FishRegion> {
        self.fish_regions
            .iter()
            .find(|r| elevation_m >= r.min_elevation_m)
            .or(self.fish_regions.last())
    }

    /// Class of the season maximum water temperature `temp_c` of a reach at `elevation_m`:
    /// high up to the region's high limit, good up to its good limit (QZV Oekologie OG Anlage H1),
    /// then moderate, poor and bad by the exceedances of `temperature_excess_k`.
    pub fn temperature_class(&self, temp_c: f64, elevation_m: f64) -> Class {
        let Some(r) = self.region_of(elevation_m) else {
            return Class::High;
        };
        let e = &self.temperature_excess_k;
        Class::from_pressure(
            temp_c,
            &[r.high_c, r.good_c, r.good_c + e[0], r.good_c + e[1]],
        )
    }
}

/// A fish region with its temperature limits.
#[derive(Clone, Debug, PartialEq)]
pub struct FishRegion {
    pub name: String,
    pub min_elevation_m: f64,
    /// Temperature limits of high and good status, degrees C.
    pub high_c: f64,
    pub good_c: f64,
}

/// `min(a, n) / max(a, n)`, 1 when both are (near) zero: the IAHRIS-type ratio index.
pub fn ratio_index(altered: f64, natural: f64) -> f64 {
    let (a, n) = (altered.max(0.0), natural.max(0.0));
    let hi = a.max(n);
    if hi <= 1e-9 { 1.0 } else { a.min(n) / hi }
}

/// Statistics of a daily flow series.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowStats {
    pub mean: f64,
    /// Lowest 7-day moving mean (the whole series when it is shorter).
    pub min7: f64,
    pub max1: f64,
    /// Mean absolute change from one day to the next.
    pub change: f64,
}

pub fn flow_stats(q: &[f64]) -> FlowStats {
    if q.is_empty() {
        return FlowStats::default();
    }
    let n = q.len() as f64;
    let mean = q.iter().sum::<f64>() / n;
    let w = 7.min(q.len());
    let min7 = q
        .windows(w)
        .map(|x| x.iter().sum::<f64>() / w as f64)
        .fold(f64::INFINITY, f64::min);
    let max1 = q.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let change = if q.len() > 1 {
        q.windows(2).map(|x| (x[1] - x[0]).abs()).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    FlowStats {
        mean,
        min7,
        max1,
        change,
    }
}

/// Paired flow indices of a season (each 0 to 1, 1 = natural).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowIndices {
    pub magnitude: f64,
    pub low: f64,
    pub high: f64,
    pub variability: f64,
}

impl FlowIndices {
    /// Mean of the four indices: the EQR of the flow element.
    pub fn eqr(&self) -> f64 {
        (self.magnitude + self.low + self.high + self.variability) / 4.0
    }

    /// The index furthest from natural and its name.
    pub fn limiting(&self) -> (&'static str, f64) {
        [
            ("mean flow", self.magnitude),
            ("low flow", self.low),
            ("flood peaks", self.high),
            ("daily variability", self.variability),
        ]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("four")
    }
}

/// Indices of the altered against the natural daily flow of the same days.
pub fn flow_indices(altered: &[f64], natural: &[f64]) -> FlowIndices {
    let (a, n) = (flow_stats(altered), flow_stats(natural));
    FlowIndices {
        magnitude: ratio_index(a.mean, n.mean),
        low: ratio_index(a.min7, n.min7),
        high: ratio_index(a.max1, n.max1),
        variability: ratio_index(a.change, n.change),
    }
}

/// Residual flow of a diversion against the natural flow at the intake after QZV Oekologie OG
/// 2010: good status keeps at least the natural lowest daily flow (section 13 (2); the season
/// minimum stands for NQ_T), high status takes at most `residual_high_abstraction` of the flow
/// (section 12 (2) 1); below the natural minimum the share of it kept sets moderate, poor or bad.
/// Returns the class and the share of the natural minimum kept.
pub fn residual_class(residual: &[f64], natural: &[f64], t: &Thresholds) -> (Class, f64) {
    let (a, n) = (flow_stats(residual), flow_stats(natural));
    let low_n = natural
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        .max(0.0);
    let low_a = residual
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        .max(0.0);
    let kept = if low_n > 1e-9 { low_a / low_n } else { 1.0 };
    let taken = if n.mean > 1e-9 {
        1.0 - a.mean / n.mean
    } else {
        0.0
    };
    let class = if kept >= 1.0 - 1e-9 {
        if taken <= t.residual_high_abstraction {
            Class::High
        } else {
            Class::Good
        }
    } else if kept >= t.residual_low_moderate {
        Class::Moderate
    } else if kept >= t.residual_low_poor {
        Class::Poor
    } else {
        Class::Bad
    };
    (class, kept.min(1.0))
}

/// Continuity of a reach after QZV Oekologie OG 2010: no barrier is high, passable barriers only
/// (natural passes or fish passes) good (section 13 (5)). With impassable barriers: with a
/// barrier survey (`river_km`, the river length of the reach, which holds many small streams
/// outside the fish habitat the QZV means) the density of the impassable barriers sets good,
/// moderate, poor or bad; without one, one barrier is moderate, `barriers_poor`
/// poor and `barriers_bad` bad. `barriers` are the impassable barriers before the player's fish
/// passes, `with_pass` the ones that got a pass, `passable` those passable already. Returns the
/// class and the impassable barriers per km (or their number without a survey).
pub fn continuity_class(
    barriers: usize,
    with_pass: usize,
    passable: usize,
    river_km: Option<f64>,
    t: &Thresholds,
) -> (Class, f64) {
    let open = barriers - with_pass.min(barriers);
    if open == 0 {
        let class = if barriers + passable == 0 {
            Class::High
        } else {
            Class::Good
        };
        return (class, 0.0);
    }
    match river_km.filter(|k| *k > 0.0) {
        Some(km) => {
            let d = open as f64 / km;
            let class = if d <= t.density_good_per_km {
                Class::Good
            } else if d <= t.density_moderate_per_km {
                Class::Moderate
            } else if d <= t.density_poor_per_km {
                Class::Poor
            } else {
                Class::Bad
            };
            (class, d)
        }
        None => {
            let class = match open {
                n if n >= t.barriers_bad => Class::Bad,
                n if n >= t.barriers_poor => Class::Poor,
                _ => Class::Moderate,
            };
            (class, open as f64)
        }
    }
}

/// Class of the nutrient element from the mean nitrate-N and total P (mg/L): the worse of the
/// two.
pub fn nutrient_class(nitrate_n: f64, phosphorus: f64, t: &Thresholds) -> Class {
    let f = t.nutrient_factors;
    let lim = |b: f64| [f[0] * b, f[1] * b, f[2] * b, f[3] * b];
    Class::from_pressure(nitrate_n, &lim(t.nitrate_n_mg_l))
        .max(Class::from_pressure(phosphorus, &lim(t.phosphorus_mg_l)))
}

/// What the simulation gives for one reach and season.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReachInput {
    /// Daily outflow with human use and of the natural reference, m3/s.
    pub altered: Vec<f64>,
    pub natural: Vec<f64>,
    /// Residual flow of the diversions on the reach and the natural flow at their intakes
    /// (daily, m3/s), one pair per diversion.
    pub diversions: Vec<(Vec<f64>, Vec<f64>)>,
    /// Mean peak-to-base ratio below storage plants on the reach (none without).
    pub peak_ratio: Option<f64>,
    /// Season maximum of the daily water temperature, degrees C (none without the quality
    /// chain), and the mean elevation of the unit, m.
    pub temp_max_c: Option<f64>,
    pub elevation_m: f64,
    /// Season mean nitrate-N and total P, mg/L (none without the quality chain).
    pub nutrients: Option<(f64, f64)>,
    /// Impassable barriers on the reach (before the player's fish passes), how many of them got
    /// a fish pass, the barriers passable already, and the river length of the barrier survey
    /// (none without a survey), km.
    pub barriers: usize,
    pub fish_passes: usize,
    pub passable: usize,
    pub river_km: Option<f64>,
    /// Share of the restorable floodplain reconnected (none where the reach has none).
    pub floodplain_share: Option<f64>,
    /// Share of the field banks of the unit's streams with a riparian strip (none where the
    /// streams run through no fields).
    pub riparian_share: Option<f64>,
}

/// Element classes and values of a reach and season.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReachScore {
    /// Per element present: the EQR (or the pressure value) and the class.
    pub elements: Vec<(Element, f64, Class)>,
    /// Flow indices (for the "why").
    pub flow: Option<FlowIndices>,
}

impl ReachScore {
    /// One-out-all-out: the worst element; high without any element.
    pub fn class(&self) -> Class {
        self.elements
            .iter()
            .map(|e| e.2)
            .max()
            .unwrap_or(Class::High)
    }

    /// The element that sets the class (the first of the worst).
    pub fn limiting(&self) -> Option<(Element, f64, Class)> {
        let worst = self.class();
        self.elements.iter().copied().find(|e| e.2 == worst)
    }
}

/// Scores one reach and season (module documentation).
pub fn score(input: &ReachInput, t: &Thresholds) -> ReachScore {
    let mut out = ReachScore::default();
    if !input.altered.is_empty() && input.altered.len() == input.natural.len() {
        let f = flow_indices(&input.altered, &input.natural);
        let e = f.eqr();
        out.elements
            .push((Element::Flow, e, Class::from_eqr(e, &t.eqr)));
        out.flow = Some(f);
    }
    if let Some((c, kept)) = input
        .diversions
        .iter()
        .map(|(r, n)| residual_class(r, n, t))
        .max_by_key(|x| x.0)
    {
        out.elements.push((Element::ResidualFlow, kept, c));
    }
    if let Some(r) = input.peak_ratio {
        out.elements.push((
            Element::Hydropeaking,
            r,
            Class::from_pressure(r, &t.peaking),
        ));
    }
    if let Some(temp) = input.temp_max_c {
        out.elements.push((
            Element::Temperature,
            temp,
            t.temperature_class(temp, input.elevation_m),
        ));
    }
    if let Some((n, p)) = input.nutrients {
        out.elements
            .push((Element::Nutrients, n, nutrient_class(n, p, t)));
    }
    if input.barriers + input.passable > 0 {
        let (c, p) = continuity_class(
            input.barriers,
            input.fish_passes,
            input.passable,
            input.river_km,
            t,
        );
        out.elements.push((Element::Continuity, p, c));
    }
    if let Some(s) = input.floodplain_share {
        let e = t.floodplain_base + (1.0 - t.floodplain_base) * s.clamp(0.0, 1.0);
        out.elements
            .push((Element::Floodplain, e, Class::from_eqr(e, &t.eqr)));
    }
    // The riparian zone is a hydromorphological element like the floodplain: fields to the bank
    // keep the reach at good, strips along all field banks allow high.
    if let Some(s) = input.riparian_share {
        let e = t.floodplain_base + (1.0 - t.floodplain_base) * s.clamp(0.0, 1.0);
        out.elements
            .push((Element::Riparian, e, Class::from_eqr(e, &t.eqr)));
    }
    out
}

/// Status of a reach over the last seasons: per element the mean of its seasonal EQR (pressure
/// elements: the mean value), classed again, then one-out-all-out.
pub fn combine(seasons: &[ReachScore], t: &Thresholds) -> ReachScore {
    let mut out = ReachScore::default();
    for el in Element::ALL {
        let vals: Vec<f64> = seasons
            .iter()
            .filter_map(|s| s.elements.iter().find(|e| e.0 == el).map(|e| e.1))
            .collect();
        if vals.is_empty() {
            continue;
        }
        let v = vals.iter().sum::<f64>() / vals.len() as f64;
        let class = match el {
            Element::Hydropeaking => Class::from_pressure(v, &t.peaking),
            // Temperature and nutrients keep the worst season (a summer maximum matters), and so
            // do the rule-based elements (residual flow, continuity).
            Element::Temperature
            | Element::Nutrients
            | Element::ResidualFlow
            | Element::Continuity => seasons
                .iter()
                .filter_map(|s| s.elements.iter().find(|e| e.0 == el).map(|e| e.2))
                .max()
                .unwrap_or(Class::High),
            _ => Class::from_eqr(v, &t.eqr),
        };
        out.elements.push((el, v, class));
    }
    out.flow = seasons.last().and_then(|s| s.flow);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thresholds() -> Thresholds {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../regions/common/ecology.toml"
        ));
        Thresholds::from_layers(&[text]).unwrap()
    }

    #[test]
    fn classes_follow_the_eqr_boundaries() {
        let b = [0.8, 0.6, 0.4, 0.2];
        assert_eq!(Class::from_eqr(1.0, &b), Class::High);
        assert_eq!(Class::from_eqr(0.8, &b), Class::High);
        assert_eq!(Class::from_eqr(0.79, &b), Class::Good);
        assert_eq!(Class::from_eqr(0.5, &b), Class::Moderate);
        assert_eq!(Class::from_eqr(0.3, &b), Class::Poor);
        assert_eq!(Class::from_eqr(0.0, &b), Class::Bad);
        assert_eq!(Class::from_number(3), Some(Class::Moderate));
        assert_eq!(Class::Good.number(), 2);
        assert!(Class::Good.meets_objective() && !Class::Moderate.meets_objective());
        assert_eq!(Class::Poor.score(), 0.25);
    }

    #[test]
    fn natural_flow_scores_high_and_a_dry_river_bad() {
        let t = thresholds();
        let natural: Vec<f64> = (0..90)
            .map(|d| 10.0 + 5.0 * (d as f64 / 9.0).sin())
            .collect();
        let s = score(
            &ReachInput {
                altered: natural.clone(),
                natural: natural.clone(),
                ..ReachInput::default()
            },
            &t,
        );
        assert_eq!(s.class(), Class::High);
        assert!((s.flow.unwrap().eqr() - 1.0).abs() < 1e-12);
        // A tenth of the flow left, no variability: bad.
        let dry: Vec<f64> = natural.iter().map(|q| 0.05 * q).collect();
        let s = score(
            &ReachInput {
                altered: dry,
                natural,
                ..ReachInput::default()
            },
            &t,
        );
        assert!(s.class() >= Class::Poor, "{s:?}");
        assert_eq!(s.limiting().unwrap().0, Element::Flow);
    }

    #[test]
    fn one_out_all_out_takes_the_worst_element() {
        let t = thresholds();
        let q = vec![10.0; 90];
        let base = ReachInput {
            altered: q.clone(),
            natural: q,
            ..ReachInput::default()
        };
        // Peaking 1:4 is moderate (above the good-status 1:3 of the QZV).
        let s = score(
            &ReachInput {
                peak_ratio: Some(4.0),
                ..base.clone()
            },
            &t,
        );
        assert_eq!(s.class(), Class::Moderate);
        assert_eq!(s.limiting().unwrap().0, Element::Hydropeaking);
        // A weir without a fish pass blocks the reach; a fish pass restores most of it.
        let blocked = score(
            &ReachInput {
                barriers: 1,
                ..base.clone()
            },
            &t,
        );
        let passed = score(
            &ReachInput {
                barriers: 1,
                fish_passes: 1,
                ..base.clone()
            },
            &t,
        );
        assert!(blocked.class() > passed.class());
        // A reconnected floodplain lifts the floodplain element.
        let diked = score(
            &ReachInput {
                floodplain_share: Some(0.0),
                ..base.clone()
            },
            &t,
        );
        let open = score(
            &ReachInput {
                floodplain_share: Some(1.0),
                ..base.clone()
            },
            &t,
        );
        assert!(open.class() < diked.class() || open.class() == Class::High);
        assert_eq!(open.class(), Class::High);
        // Fields to the bank keep the reach at good; strips on every field bank allow high.
        let bare = score(
            &ReachInput {
                riparian_share: Some(0.0),
                ..base.clone()
            },
            &t,
        );
        let strips = score(
            &ReachInput {
                riparian_share: Some(1.0),
                ..base.clone()
            },
            &t,
        );
        assert_eq!(bare.class(), Class::Good);
        assert_eq!(strips.class(), Class::High);
    }

    #[test]
    fn temperature_depends_on_the_fish_region() {
        let t = thresholds();
        let (hi_region, hi_limit) = t.fish_region(1500.0);
        let (lo_region, lo_limit) = t.fish_region(150.0);
        assert_ne!(hi_region, lo_region);
        assert!(hi_limit < lo_limit);
        // QZV Anlage H1: the epirhithral is high up to 15 degrees C and good up to 20.
        assert_eq!(t.temperature_class(14.0, 1500.0), Class::High);
        assert_eq!(t.temperature_class(19.0, 1500.0), Class::Good);
        assert_eq!(t.temperature_class(20.5, 1500.0), Class::Moderate);
        let warm = ReachInput {
            temp_max_c: Some(lo_limit - 0.5),
            elevation_m: 1500.0,
            ..ReachInput::default()
        };
        assert!(score(&warm, &t).class() > Class::Good);
        let valley = ReachInput {
            elevation_m: 150.0,
            ..warm
        };
        assert!(score(&valley, &t).class() <= Class::Good);
    }

    #[test]
    fn nutrients_and_residual_flow() {
        let t = thresholds();
        assert_eq!(nutrient_class(0.0, 0.0, &t), Class::High);
        assert_eq!(
            nutrient_class(1.5 * t.nitrate_n_mg_l, 0.0, &t),
            Class::Moderate
        );
        let nat: Vec<f64> = (0..60).map(|d| 10.0 + d as f64 * 0.1).collect();
        assert_eq!(residual_class(&nat, &nat, &t).0, Class::High);
        // The natural minimum kept, most of the flow taken: good (QZV section 13 (2)).
        let kept: Vec<f64> = nat.iter().map(|q| q.min(10.0)).collect();
        assert_eq!(residual_class(&kept, &nat, &t).0, Class::Good);
        let res = vec![1.0; 60];
        assert!(residual_class(&res, &nat, &t).0 >= Class::Poor);
        assert_eq!(continuity_class(0, 0, 0, None, &t).0, Class::High);
        assert_eq!(continuity_class(2, 2, 0, None, &t).0, Class::Good);
        assert_eq!(continuity_class(0, 0, 3, Some(10.0), &t).0, Class::Good);
        assert_eq!(continuity_class(1, 0, 0, None, &t).0, Class::Moderate);
        assert_eq!(
            continuity_class(t.barriers_bad, 0, 0, None, &t).0,
            Class::Bad
        );
        // With a survey the density decides.
        let km = 40.0;
        let n = |d: f64| (d * km).round() as usize;
        assert_eq!(
            continuity_class(n(t.density_good_per_km), 0, 0, Some(km), &t).0,
            Class::Good
        );
        assert_eq!(
            continuity_class(n(t.density_moderate_per_km), 0, 0, Some(km), &t).0,
            Class::Moderate
        );
        assert_eq!(
            continuity_class(n(t.density_poor_per_km), 0, 0, Some(km), &t).0,
            Class::Poor
        );
        assert_eq!(
            continuity_class(n(2.0 * t.density_poor_per_km), 0, 0, Some(km), &t).0,
            Class::Bad
        );
        assert_eq!(ratio_index(0.0, 0.0), 1.0);
        assert_eq!(ratio_index(2.0, 4.0), 0.5);
        assert_eq!(ratio_index(4.0, 2.0), 0.5);
    }

    #[test]
    fn a_year_of_seasons_averages_the_elements() {
        let t = thresholds();
        let q = vec![10.0; 90];
        let s1 = score(
            &ReachInput {
                altered: q.clone(),
                natural: q.clone(),
                peak_ratio: Some(2.0),
                ..ReachInput::default()
            },
            &t,
        );
        let s2 = score(
            &ReachInput {
                altered: q.clone(),
                natural: q,
                peak_ratio: Some(6.0),
                ..ReachInput::default()
            },
            &t,
        );
        let y = combine(&[s1, s2], &t);
        let p = y
            .elements
            .iter()
            .find(|e| e.0 == Element::Hydropeaking)
            .unwrap();
        assert!((p.1 - 4.0).abs() < 1e-12);
        assert_eq!(p.2, Class::Moderate);
    }
}
