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
//! | Continuity | impassable barriers in the fish regions of the reach (survey of the transverse structures, weighted by the fish region of their segment, per km of fish river; else the plants' weirs and dams) with the player's fish passes | none high, all passable good, by the weighted density moderate, poor, bad |
//! | Impoundment | share of the fish river impounded above the significance length of the NGP (survey) | none high, then by the share |
//! | Morphology | bank and bed modification: the length-weighted mean class of the regional hydromorphological survey where it covers the reach, else the corridor index (urban and arable shares of the corridor land cover plus the straightened share of the river) | survey: mean class limits; index: limits set on the training half of the water bodies |
//! | Combined pressures | weighted sum of the surveyed pressures on the habitat | four limits of the index (proportional-odds regression on the training half of the water bodies) |
//! | Catchment pollution | weighted sum of the cropland and built-up shares of the catchment and of the corridor | as the combined pressures |
//! | Sediment | annual mean suspended sediment above the reference run (fields under grass cover) | 5 / 25 / 80 / 400 mg/L (CCME; EU Freshwater Fish Directive guide value; EIFAC) |
//! | Floodplain | share of the restorable floodplain reconnected | EQR `base + (1 - base) share` |
//! | Riparian zone | share of the field banks with a buffer strip (`land_levers.rs`) | EQR `base + (1 - base) share`, as the floodplain |
//!
//! Where a reach has a survey and the thresholds hold a `[combined]` table, the surveyed pressures
//! (continuity, impoundment, morphology, and the surveyed residual-flow and hydropeaking reaches,
//! which hold the small plants the plant list lacks) set the class together through the combined
//! pressure indices ([`combined`]); the single ones are then shown, but do not decide. The simulated
//! elements stay one-out-all-out beside it.
//!
//! An element without data or without the pressure on a reach (no plant, no floodplain, no
//! quality chain) is left out. EQR class boundaries 0.8 / 0.6 / 0.4 / 0.2 are the common
//! convention of equidistant classes (CIS Guidance No. 13). All thresholds are inputs
//! (`regions/common/ecology.toml`); which are published and which are estimates is said there.

use crate::waterbodies::Defaults;

pub mod combined;
pub mod restoration;
pub use combined::CombinedPressures;
pub use restoration::RestorationParams;

/// Ecological status class after the WFD.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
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
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Element {
    Flow,
    ResidualFlow,
    Hydropeaking,
    Temperature,
    Nutrients,
    Sediment,
    Continuity,
    Impoundment,
    Morphology,
    Combined,
    Floodplain,
    Riparian,
    /// Combined index of the pollution from the land of the catchment (last: saved by its number).
    Pollution,
}

impl Element {
    pub const ALL: [Element; 13] = [
        Element::Flow,
        Element::ResidualFlow,
        Element::Hydropeaking,
        Element::Temperature,
        Element::Nutrients,
        Element::Sediment,
        Element::Continuity,
        Element::Impoundment,
        Element::Morphology,
        Element::Combined,
        Element::Pollution,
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
            Element::Sediment => "fine sediment",
            Element::Continuity => "continuity",
            Element::Impoundment => "impoundment",
            Element::Morphology => "morphology",
            Element::Combined => "combined pressures",
            Element::Pollution => "catchment pollution",
            Element::Floodplain => "floodplain",
            Element::Riparian => "riparian zone",
        }
    }

    /// Whether the element comes from the land of the reach (diffuse inputs and the banks) rather
    /// than from the flow of its main river: nutrients, fine sediment and the riparian zone. A side stream of a unit shares
    /// these with the unit's river; the simulated flow, residual flow, peaking, temperature and
    /// floodplain belong to the main river only (the validation per water body).
    pub fn diffuse(self) -> bool {
        matches!(
            self,
            Element::Nutrients | Element::Sediment | Element::Riparian
        )
    }

    /// Whether the combined pressure index holds the element: the surveyed elements that score one
    /// pressure each. They stay in the score as the parts the player can act on.
    pub fn in_combined(self) -> bool {
        self.surveyed() && !matches!(self, Element::Combined | Element::Pollution)
    }

    /// Whether the element comes from the hydromorphological survey of the reach rather than
    /// from the simulation (the simulated plants also give residual flow and peaking).
    pub fn surveyed(self) -> bool {
        matches!(
            self,
            Element::Continuity
                | Element::Impoundment
                | Element::Morphology
                | Element::Combined
                | Element::Pollution
        )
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
    /// With a barrier survey of the reach: weighted open barriers per km of fish river up to
    /// which the reach is good, moderate and poor (bad above).
    pub survey_density: [f64; 3],
    /// Fish regions of the NGP typology by code: temperature limits and the weight of a barrier
    /// on a segment of the region.
    pub region_codes: Vec<RegionCode>,
    /// Share of the fish river impounded up to which a reach is high, good, moderate, poor.
    pub impoundment: [f64; 4],
    /// Surveyed residual-flow and hydropeaking reaches count when they cover at least this
    /// share of the river length of the reach.
    pub survey_min_share: f64,
    /// Morphology: share of the river length the regional survey must cover to set the element,
    /// the upper limits of its length-weighted mean class (1 natural to 5 piped) for high, good,
    /// moderate and poor, and the upper limits of the corridor index for the same classes.
    pub morph_survey_min_share: f64,
    pub morph_survey_limits: [f64; 4],
    pub morph_index_limits: [f64; 4],
    /// Combined pressure index of the survey; without it (no `[combined]` table) every surveyed
    /// pressure is scored by itself.
    pub combined: Option<CombinedPressures>,
    /// How well the status agreed with the reported one on rivers the fit did not see (`[agreement]`);
    /// `None` without the table.
    pub agreement: Option<Agreement>,
    /// Annual mean suspended sediment above the reference (mg/L) up to which a reach is high,
    /// good, moderate, poor.
    pub sediment_excess_mg_l: [f64; 4],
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
        let four = |path: &str| four_numbers(&d, path);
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
        let codes = match d.value("temperature.region_codes")? {
            toml::Value::Array(a) => a
                .iter()
                .map(|r| {
                    let t = r.as_table().ok_or("region_codes: tables")?;
                    let n = |k: &str| {
                        t.get(k)
                            .and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)))
                            .ok_or(format!("region_codes: {k}"))
                    };
                    Ok(RegionCode {
                        code: n("code")? as u16,
                        name: t
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        high_c: n("high_c")?,
                        good_c: n("good_c")?,
                        barrier_weight: n("barrier_weight")?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            _ => return Err("temperature.region_codes must be a list".into()),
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
            survey_density: {
                let v = four("continuity.survey_density_per_km")?;
                [v[1], v[2], v[3]]
            },
            region_codes: codes,
            impoundment: four("impoundment.share_limits")?,
            survey_min_share: d.number("survey.min_share")?,
            morph_survey_min_share: d.number("morphology.survey_min_share")?,
            morph_survey_limits: four("morphology.survey_class_limits")?,
            morph_index_limits: four("morphology.index_limits")?,
            combined: match d.value("combined") {
                Ok(_) => Some(CombinedPressures::read(&d)?),
                Err(_) => None,
            },
            agreement: match d.value("agreement") {
                Ok(_) => Some(Agreement {
                    same_class: d.number("agreement.same_class")?,
                    within_one: d.number("agreement.within_one")?,
                    measured_same_class: d.number("agreement.measured_same_class")?,
                    measured_by_chance: d.number("agreement.measured_by_chance")?,
                }),
                Err(_) => None,
            },
            sediment_excess_mg_l: four("sediment.excess_limits_mg_l")?,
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

    /// The fish region of NGP typology `code` (none for 0, outside the fish regions, and for
    /// unknown codes).
    pub fn region_code(&self, code: u16) -> Option<&RegionCode> {
        self.region_codes.iter().find(|r| r.code == code)
    }

    /// Fish region name and good-status temperature limit of a reach: from the typology code
    /// where the survey has one, else from the elevation.
    pub fn reach_region(&self, code: Option<u16>, elevation_m: f64) -> (&str, f64) {
        match code.and_then(|c| self.region_code(c)) {
            Some(r) => (r.name.as_str(), r.good_c),
            None => self.fish_region(elevation_m),
        }
    }

    /// Weight of a barrier on a segment of fish region `code` (0 outside the fish regions).
    pub fn barrier_weight(&self, code: u16) -> f64 {
        self.region_code(code).map_or(0.0, |r| r.barrier_weight)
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
        self.temperature_class_in(temp_c, None, elevation_m)
    }

    /// As [`Thresholds::temperature_class`] with the typology fish region `code` where known.
    pub fn temperature_class_in(&self, temp_c: f64, code: Option<u16>, elevation_m: f64) -> Class {
        let limits = match code.and_then(|c| self.region_code(c)) {
            Some(r) => (r.high_c, r.good_c),
            None => match self.region_of(elevation_m) {
                Some(r) => (r.high_c, r.good_c),
                None => return Class::High,
            },
        };
        let e = &self.temperature_excess_k;
        Class::from_pressure(
            temp_c,
            &[limits.0, limits.1, limits.1 + e[0], limits.1 + e[1]],
        )
    }
}

/// A fish region of the NGP 2021 typology.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionCode {
    pub code: u16,
    pub name: String,
    pub high_c: f64,
    pub good_c: f64,
    /// Weight of an impassable barrier on a segment of the region in the continuity density.
    pub barrier_weight: f64,
}

/// Hydromorphological survey of a reach (unit or water body) from the NGP 2021 layers
/// (`pipeline/ecology_reaches.py`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Survey {
    /// River length of the typology network and the part of it in a fish region, km.
    pub river_km: f64,
    pub fish_km: f64,
    /// Fish region code (length majority of the fish-bearing segments; 0 none).
    pub fish_region: u16,
    /// Impounded length above the significance length of the NGP, km.
    pub impounded_km: f64,
    /// Residual-flow reaches in the classes good, moderate, poor and bad, km.
    pub residual_km: [f64; 4],
    /// Hydropeaking reaches in the classes good, moderate and poor, km.
    pub peaking_km: [f64; 3],
    /// Transverse structures by the fish region code of their segment: (code, impassable,
    /// passable).
    pub barriers: Vec<(u16, usize, usize)>,
    /// Morphology: river length in the classes 1 (natural) to 5 (piped or dry) of the regional
    /// hydromorphological survey (the worse of bank and bed), km.
    pub morph_km: [f64; 5],
    /// River length whose corridor land cover is known, and that length weighted by the urban
    /// and by the arable share of the corridor, km.
    pub corridor_km: f64,
    pub urban_km: f64,
    pub arable_km: f64,
    /// River length with a sinuosity window and the part of it that is straight, km.
    pub sinuosity_km: f64,
    pub straight_km: f64,
    /// River length with a known catchment, and that length weighted by the cropland and by the
    /// built-up share of the catchment above it, km.
    pub catchment_km: f64,
    pub cropland_upstream_km: f64,
    pub built_upstream_km: f64,
}

impl Survey {
    /// Impassable and passable barriers in the fish regions.
    pub fn fish_barriers(&self) -> (usize, usize) {
        self.barriers
            .iter()
            .filter(|b| b.0 > 0)
            .fold((0, 0), |a, b| (a.0 + b.1, a.1 + b.2))
    }

    /// Morphology of the reach: `(class, value, surveyed)`. With the regional survey on at least
    /// `morph_survey_min_share` of the river length, the class of its length-weighted mean class
    /// (the value); else the corridor index, the urban plus the arable share of the corridor plus
    /// the straightened share of the river (0 to 3, the value). `None` without either.
    pub fn morphology(&self, t: &Thresholds) -> Option<(Class, f64, bool)> {
        let surveyed: f64 = self.morph_km.iter().sum();
        if surveyed > 0.0 && surveyed >= t.morph_survey_min_share * self.river_km.max(1e-9) {
            let mean = self
                .morph_km
                .iter()
                .enumerate()
                .map(|(k, km)| (k + 1) as f64 * km)
                .sum::<f64>()
                / surveyed;
            return Some((
                Class::from_pressure(mean, &t.morph_survey_limits),
                mean,
                true,
            ));
        }
        if self.corridor_km <= 0.0 && self.sinuosity_km <= 0.0 {
            return None;
        }
        let share = |a: f64, b: f64| {
            if b > 0.0 {
                (a / b).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let index = share(self.urban_km, self.corridor_km)
            + share(self.arable_km, self.corridor_km)
            + share(self.straight_km, self.sinuosity_km);
        Some((
            Class::from_pressure(index, &t.morph_index_limits),
            index,
            false,
        ))
    }

    /// Worst class of the surveyed reaches (`km` in the classes from good on) covering at least
    /// `min_share` of the river length, with its share.
    fn worst_reach(&self, km: &[f64], min_share: f64) -> Option<(Class, f64)> {
        let length = self.river_km.max(1e-9);
        km.iter()
            .enumerate()
            .rev()
            .find(|(_, k)| **k > 0.0 && **k >= min_share * length)
            .map(|(i, k)| (Class::ALL[i + 1], k / length))
    }
}

/// Agreement of the simulated with the reported status on held-out rivers, shares 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agreement {
    /// River length with the same class and with a class at most one off.
    pub same_class: f64,
    pub within_one: f64,
    /// Water bodies whose fish, insects and algae were sampled: same class, and the share that the
    /// same numbers of each class spread at random would reach.
    pub measured_same_class: f64,
    pub measured_by_chance: f64,
}

/// The four numbers of the array `path`.
fn four_numbers(d: &Defaults, path: &str) -> Result<[f64; 4], String> {
    let toml::Value::Array(a) = d.value(path)? else {
        return Err(format!("{path} needs four numbers"));
    };
    a.iter()
        .filter_map(|x| x.as_float().or(x.as_integer().map(|i| i as f64)))
        .collect::<Vec<f64>>()
        .try_into()
        .map_err(|_| format!("{path} needs four numbers"))
}

/// Continuity of a surveyed reach: the impassable barriers in the fish regions weighted by
/// their region (`barrier_weight`), less `fish_passes` (on the heaviest first), per km of fish
/// river. No barrier in the fish regions is high, all of them passable good, then the density
/// limits. `None` without fish river. Returns the class and the weighted density.
pub fn survey_continuity(s: &Survey, fish_passes: usize, t: &Thresholds) -> Option<(Class, f64)> {
    if s.fish_km <= 0.0 {
        return None;
    }
    let (impassable, passable) = s.fish_barriers();
    if impassable + passable == 0 {
        return Some((Class::High, 0.0));
    }
    let mut weights: Vec<f64> = s
        .barriers
        .iter()
        .filter(|b| b.0 > 0)
        .flat_map(|b| std::iter::repeat_n(t.barrier_weight(b.0), b.1))
        .collect();
    weights.sort_by(|a, b| b.total_cmp(a));
    let open: f64 = weights.iter().skip(fish_passes).sum();
    if weights.len() <= fish_passes {
        return Some((Class::Good, 0.0));
    }
    let d = open / s.fish_km;
    let [g, m, p] = t.survey_density;
    let class = if d <= g {
        Class::Good
    } else if d <= m {
        Class::Moderate
    } else if d <= p {
        Class::Poor
    } else {
        Class::Bad
    };
    Some((class, d))
}

/// Peak-to-base ratio that stands for a surveyed hydropeaking class (good, moderate, poor: the
/// middle of the NGP ranges below 1:3, 1:3 to 1:5 and above 1:5).
const SURVEY_PEAK_RATIO: [f64; 3] = [2.0, 4.0, 7.0];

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
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
/// (natural passes or fish passes) good (section 13 (5)). Without a barrier survey (the plants'
/// weirs and dams only; with one see [`survey_continuity`]) one impassable barrier is moderate,
/// `barriers_poor` poor and `barriers_bad` bad. `barriers` are the impassable barriers before the
/// player's fish passes, `with_pass` the ones that got a pass, `passable` those passable
/// already. Returns the class and the number of open barriers.
pub fn continuity_class(
    barriers: usize,
    with_pass: usize,
    passable: usize,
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
    let class = match open {
        n if n >= t.barriers_bad => Class::Bad,
        n if n >= t.barriers_poor => Class::Poor,
        _ => Class::Moderate,
    };
    (class, open as f64)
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
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// Impassable barriers on the reach without a survey (before the player's fish passes), how
    /// many barriers got a fish pass, and the barriers passable already.
    pub barriers: usize,
    pub fish_passes: usize,
    pub passable: usize,
    /// Share of the restorable floodplain reconnected (none where the reach has none).
    pub floodplain_share: Option<f64>,
    /// Share of the field banks of the unit's streams with a riparian strip (none where the
    /// streams run through no fields).
    pub riparian_share: Option<f64>,
    /// Season mean suspended sediment above the reference run, mg/L (none without the sediment
    /// layer).
    pub ssc_excess_mg_l: Option<f64>,
    /// Hydromorphological survey of the reach (none without one). With it the continuity comes
    /// from the surveyed barriers (`barriers` and `passable` above are then ignored; the
    /// player's new plants enter the survey as barriers).
    pub survey: Option<Survey>,
}

/// Element classes and values of a reach and season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReachScore {
    /// Per element present: the EQR (or the pressure value) and the class.
    pub elements: Vec<(Element, f64, Class)>,
    /// Flow indices (for the "why").
    pub flow: Option<FlowIndices>,
}

impl ReachScore {
    /// The elements that set the class: all of them, but not the single surveyed ones where the
    /// combined pressure index holds them all.
    pub fn deciding(&self) -> impl Iterator<Item = &(Element, f64, Class)> {
        let combined = self.elements.iter().any(|e| e.0 == Element::Combined);
        self.elements
            .iter()
            .filter(move |e| !(combined && e.0.in_combined()))
    }

    /// One-out-all-out: the worst deciding element; high without any element.
    pub fn class(&self) -> Class {
        self.deciding().map(|e| e.2).max().unwrap_or(Class::High)
    }

    /// The element that sets the class (the first of the worst).
    pub fn limiting(&self) -> Option<(Element, f64, Class)> {
        let worst = self.class();
        self.deciding().copied().find(|e| e.2 == worst)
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
    let survey = input.survey.as_ref();
    let combined = t
        .combined
        .as_ref()
        .zip(survey)
        .and_then(|(c, s)| c.habitat(s, input.fish_passes, t));
    // The surveyed residual-flow and peaking reaches are in the combined index where there is one.
    let single = survey.filter(|_| combined.is_none());
    // Residual flow: the worst of the simulated diversions and the surveyed reaches (value: the
    // share of the natural lowest flow kept, or of the river length in surveyed reaches).
    let simulated = input
        .diversions
        .iter()
        .map(|(r, n)| residual_class(r, n, t))
        .max_by_key(|x| x.0);
    let surveyed = single.and_then(|s| s.worst_reach(&s.residual_km, t.survey_min_share));
    if let Some((c, v)) = [simulated, surveyed]
        .into_iter()
        .flatten()
        .max_by_key(|x| x.0)
    {
        out.elements.push((Element::ResidualFlow, v, c));
    }
    // Hydropeaking: the larger of the simulated ratio and the ratio of the surveyed class.
    let surveyed = single
        .and_then(|s| s.worst_reach(&s.peaking_km, t.survey_min_share))
        .map(|(c, _)| SURVEY_PEAK_RATIO[(c as usize).saturating_sub(1).min(2)]);
    if let Some(r) = [input.peak_ratio, surveyed]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.total_cmp(b))
    {
        out.elements.push((
            Element::Hydropeaking,
            r,
            Class::from_pressure(r, &t.peaking),
        ));
    }
    let code = survey.map(|s| s.fish_region).filter(|c| *c > 0);
    // The general physico-chemical elements (temperature, nutrients) set high, good or moderate
    // only: below moderate the biology decides (WFD Annex V 1.2, normative definitions; CIS
    // Guidance No. 13, 2005, section 4.4).
    if let Some(temp) = input.temp_max_c {
        out.elements.push((
            Element::Temperature,
            temp,
            t.temperature_class_in(temp, code, input.elevation_m)
                .min(Class::Moderate),
        ));
    }
    if let Some((n, p)) = input.nutrients {
        out.elements.push((
            Element::Nutrients,
            n,
            nutrient_class(n, p, t).min(Class::Moderate),
        ));
    }
    if let Some(x) = input.ssc_excess_mg_l {
        out.elements.push((
            Element::Sediment,
            x,
            Class::from_pressure(x, &t.sediment_excess_mg_l),
        ));
    }
    if let Some(s) = survey {
        if let Some((c, d)) = survey_continuity(s, input.fish_passes, t) {
            out.elements.push((Element::Continuity, d, c));
        }
        if s.impounded_km > 0.0 {
            let share = s.impounded_km
                / if s.fish_km > 0.0 {
                    s.fish_km
                } else {
                    s.river_km.max(1e-9)
                };
            out.elements.push((
                Element::Impoundment,
                share,
                Class::from_pressure(share, &t.impoundment),
            ));
        }
        if let Some((c, v, _)) = s.morphology(t) {
            out.elements.push((Element::Morphology, v, c));
        }
        if let Some((c, v)) = combined {
            out.elements.push((Element::Combined, v, c));
        }
        if let Some((c, v)) = t.combined.as_ref().and_then(|c| c.pollution(s, t)) {
            out.elements.push((Element::Pollution, v, c));
        }
    } else if input.barriers + input.passable > 0 {
        let (c, p) = continuity_class(input.barriers, input.fish_passes, input.passable, t);
        out.elements.push((Element::Continuity, p, c));
    }
    if let Some(s) = input.floodplain_share {
        let e = t.floodplain_base + (1.0 - t.floodplain_base) * s.clamp(0.0, 1.0);
        out.elements
            .push((Element::Floodplain, e, Class::from_eqr(e, &t.eqr)));
    }
    // The riparian zone where strips exist (the adapter gives the planted share only there): the
    // value shows how much of the field banks is planted, the element does not cap the class.
    // Capping every reach with field or grassland banks at good fitted the NGP 2021 status worse
    // on the training half of the water bodies (weighted kappa 0.30 against 0.36; validation entry
    // "riparian rule"): the banks are not mapped as degraded, so the strips act through the
    // nutrients, the fine sediment and the shade on the temperature.
    if let Some(s) = input.riparian_share {
        let e = t.floodplain_base + (1.0 - t.floodplain_base) * s.clamp(0.0, 1.0);
        out.elements.push((Element::Riparian, e, Class::High));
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
            Element::Sediment => Class::from_pressure(v, &t.sediment_excess_mg_l),
            // Temperature and nutrients keep the worst season (a summer maximum matters), and so
            // do the rule-based elements (residual flow, continuity).
            Element::Temperature
            | Element::Nutrients
            | Element::ResidualFlow
            | Element::Continuity
            | Element::Impoundment
            | Element::Morphology
            | Element::Combined
            | Element::Pollution => seasons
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
        // The riparian zone never caps the class (decided on the water bodies, see `score`).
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
        assert_eq!(bare.class(), Class::High);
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
        assert_eq!(continuity_class(0, 0, 0, &t).0, Class::High);
        assert_eq!(continuity_class(2, 2, 0, &t).0, Class::Good);
        assert_eq!(continuity_class(0, 0, 3, &t).0, Class::Good);
        assert_eq!(continuity_class(1, 0, 0, &t).0, Class::Moderate);
        assert_eq!(continuity_class(t.barriers_bad, 0, 0, &t).0, Class::Bad);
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

    fn surveyed(barriers: Vec<(u16, usize, usize)>) -> Survey {
        Survey {
            river_km: 50.0,
            fish_km: 40.0,
            fish_region: 50,
            barriers,
            ..Survey::default()
        }
    }

    #[test]
    fn surveyed_continuity_counts_the_fish_regions_by_weight() {
        let mut t = thresholds();
        t.survey_density = [0.1, 0.5, 2.0];
        for r in t.region_codes.iter_mut() {
            r.barrier_weight = if r.code == 10 { 0.5 } else { 1.0 };
        }
        // No barrier in the fish regions: high; barriers outside them do not count.
        let s = surveyed(vec![(0, 30, 0)]);
        assert_eq!(survey_continuity(&s, 0, &t).unwrap().0, Class::High);
        // Passable only: good.
        assert_eq!(
            survey_continuity(&surveyed(vec![(50, 0, 3)]), 0, &t)
                .unwrap()
                .0,
            Class::Good
        );
        // 8 impassable in the hyporhithral on 40 km: 0.2 per km, moderate; in the epirhithral
        // they weigh half: 0.1 per km, good.
        let (c, d) = survey_continuity(&surveyed(vec![(50, 8, 0)]), 0, &t).unwrap();
        assert_eq!(c, Class::Moderate);
        assert!((d - 0.2).abs() < 1e-12);
        assert_eq!(
            survey_continuity(&surveyed(vec![(10, 8, 0)]), 0, &t)
                .unwrap()
                .0,
            Class::Good
        );
        // Fish passes take the heaviest barriers first; all passed is good.
        let mixed = surveyed(vec![(10, 4, 0), (50, 4, 0)]);
        let (_, d) = survey_continuity(&mixed, 4, &t).unwrap();
        assert!((d - 2.0 / 40.0).abs() < 1e-12);
        assert_eq!(survey_continuity(&mixed, 8, &t).unwrap().0, Class::Good);
        // Without fish river the element is absent.
        let dry = Survey {
            fish_km: 0.0,
            ..mixed
        };
        assert!(survey_continuity(&dry, 0, &t).is_none());
    }

    #[test]
    fn morphology_from_the_survey_or_the_corridor_index() {
        let mut t = thresholds();
        t.combined = None;
        t.morph_survey_min_share = 0.5;
        t.morph_survey_limits = [1.5, 2.5, 3.5, 4.5];
        t.morph_index_limits = [0.1, 0.3, 0.6, 1.0];
        let base = Survey {
            river_km: 20.0,
            fish_km: 20.0,
            ..Survey::default()
        };
        // Neither survey nor corridor: no element.
        assert_eq!(base.morphology(&t), None);
        // Surveyed on 15 of 20 km, mean class (10 x 1 + 5 x 4) / 15 = 2: good.
        let surveyed = Survey {
            morph_km: [10.0, 0.0, 0.0, 5.0, 0.0],
            ..base.clone()
        };
        let (c, v, s) = surveyed.morphology(&t).unwrap();
        assert_eq!((c, s), (Class::Good, true));
        assert!((v - 2.0).abs() < 1e-12);
        // Corridor index: 25 % built-up + 25 % fields + 30 % straightened = 0.8: poor.
        let corridor = Survey {
            corridor_km: 20.0,
            urban_km: 5.0,
            arable_km: 5.0,
            sinuosity_km: 10.0,
            straight_km: 3.0,
            ..base.clone()
        };
        let (c, v, s) = corridor.morphology(&t).unwrap();
        assert_eq!((c, s), (Class::Poor, false));
        assert!((v - 0.8).abs() < 1e-12);
        // A survey on too little of the river leaves the index in charge.
        let thin = Survey {
            morph_km: [5.0, 0.0, 0.0, 0.0, 0.0],
            ..corridor.clone()
        };
        assert!(!thin.morphology(&t).unwrap().2);
        // The element enters the score one out, all out.
        let r = score(
            &ReachInput {
                survey: Some(corridor),
                ..ReachInput::default()
            },
            &t,
        );
        assert_eq!(r.limiting().map(|e| e.0), Some(Element::Morphology));
        assert_eq!(r.class(), Class::Poor);
    }

    #[test]
    fn survey_impoundment_residual_peaking_and_sediment() {
        let mut t = thresholds();
        t.combined = None;
        t.impoundment = [0.0, 0.05, 0.5, 1.0];
        t.survey_min_share = 0.1;
        let base = Survey {
            river_km: 50.0,
            fish_km: 40.0,
            fish_region: 30,
            ..Survey::default()
        };
        let class_of = |s: Survey, el: Element| {
            score(
                &ReachInput {
                    survey: Some(s),
                    ..ReachInput::default()
                },
                &t,
            )
            .elements
            .iter()
            .find(|e| e.0 == el)
            .map(|e| e.2)
        };
        // Impoundment: 1 km of 40 is good, 10 km moderate; none leaves the element out.
        assert_eq!(class_of(base.clone(), Element::Impoundment), None);
        let imp = |km: f64| Survey {
            impounded_km: km,
            ..base.clone()
        };
        assert_eq!(class_of(imp(1.0), Element::Impoundment), Some(Class::Good));
        assert_eq!(
            class_of(imp(10.0), Element::Impoundment),
            Some(Class::Moderate)
        );
        // A residual reach below good counts above the minimum share only.
        let rw = |km: [f64; 4]| Survey {
            residual_km: km,
            ..base.clone()
        };
        assert_eq!(
            class_of(rw([0.0, 0.0, 10.0, 0.0]), Element::ResidualFlow),
            Some(Class::Poor)
        );
        assert_eq!(
            class_of(rw([10.0, 0.0, 1.0, 0.0]), Element::ResidualFlow),
            Some(Class::Good)
        );
        // Surveyed peaking 1:3 to 1:5 is moderate.
        let pk = Survey {
            peaking_km: [0.0, 20.0, 0.0],
            ..base.clone()
        };
        assert_eq!(class_of(pk, Element::Hydropeaking), Some(Class::Moderate));
        // Fine sediment above the reference: the EIFAC and directive limits.
        let sed = |x: f64| {
            score(
                &ReachInput {
                    ssc_excess_mg_l: Some(x),
                    ..ReachInput::default()
                },
                &t,
            )
            .class()
        };
        assert_eq!(sed(2.0), Class::High);
        assert_eq!(sed(20.0), Class::Good);
        assert_eq!(sed(50.0), Class::Moderate);
        assert_eq!(sed(500.0), Class::Bad);
        // The typology region sets the temperature limit: 21 degrees C is above the
        // metarhithral limit of 20 but within the epipotamal one.
        assert_eq!(
            t.temperature_class_in(21.0, Some(30), 300.0),
            Class::Moderate
        );
        assert!(t.temperature_class_in(21.0, Some(80), 1500.0) <= Class::Good);
        assert_eq!(t.reach_region(Some(50), 2000.0).0, "hyporhithral large");
    }
}
