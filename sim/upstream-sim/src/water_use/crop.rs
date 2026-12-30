//! Daily root-zone soil water balance of one crop on one field: irrigation demand and yield loss.
//!
//! Implements the FAO-56 procedure of Allen, Pereira, Raes and Smith (1998), "Crop
//! evapotranspiration", FAO Irrigation and Drainage Paper 56 (cited as FAO-56 below):
//! - Crop coefficient curve: four stages (initial, development, mid-season, late season) with
//!   the piecewise-linear curve of chapter 6 (figure 34), single coefficient `Kc` or dual
//!   coefficient `Kc = Kcb + Ke` (chapter 7, eq. 57, 69-77).
//! - Evaporation from the wet topsoil: `TEW = 1000 (theta_FC - 0.5 theta_WP) Ze` (eq. 73),
//!   `Kr = (TEW - De) / (TEW - REW)` once the depletion `De` exceeds `REW` (eq. 74),
//!   `Ke = min(Kr (Kcmax - Kcb), few Kcmax)` (eq. 71), `few = min(1 - fc, fw)` (eq. 75),
//!   `fc = ((Kcb - Kcmin)/(Kcmax - Kcmin))^(1 + 0.5 h)` (eq. 76), topsoil balance
//!   `De,i = De,i-1 - (P - RO) - I/fw + E/few + DPe` with `0 <= De <= TEW` (eq. 77-78).
//! - Root zone (chapter 8): `TAW = 1000 (theta_FC - theta_WP) Zr` (eq. 82), `RAW = p TAW`
//!   (eq. 83), `Ks = (TAW - Dr)/((1 - p) TAW)` for `Dr > RAW` (eq. 84), `ETc,act = (Ks Kcb + Ke)
//!   ET0` (eq. 80, single coefficient: `Ks Kc ET0`, eq. 81), balance `Dr,i = Dr,i-1 - (P - RO) -
//!   I + ETc + DP` (eq. 85) with deep percolation `DP = max(0, (P - RO) + I - ETc - Dr,i-1)`
//!   (eq. 88). Capillary rise is not modelled.
//! - Irrigation scheduling (chapter 8, "irrigation timing and depth"): irrigate when the
//!   depletion at the start of the day reaches a fraction of `RAW` (allowable depletion
//!   `p`) and refill the root zone to field capacity; the gross demand divides the net by the
//!   application efficiency of the method.
//! - Yield (FAO Irrigation and Drainage Paper 33, Doorenbos and Kassam 1979, eq. 1; also FAO
//!   Irrigation and Drainage Paper 66 chapter 2): `1 - Ya/Ym = Ky (1 - ETa/ETm)` over the
//!   season, with `ETm` the evapotranspiration without water stress (`Ks = 1`) and a seasonal
//!   `Ky`.
//!
//! Simplifications. Climate adjustment of `Kcmax` and of mid and late season coefficients
//! uses the standard conditions `u2 = 2 m/s`, `RHmin = 45 %` of the FAO-56 tables (the
//! adjustment term of eq. 62 and 70 vanishes), so `Kcmax = max(1.2, Kcb + 0.05)`. Root depth grows linearly
//! from `root_ini_m` at planting to `root_max_m` at the end of the development stage; when the
//! root zone deepens, the newly reached layers are assumed to be at field capacity (the
//! depletion in mm is kept). A season starts with the root zone at a given fraction of `TAW`
//! depleted (default 0, full after the winter) and a wet-topsoil depletion of `REW`; outside
//! the season the field is not simulated (no ET, no irrigation). With [`Field::carry_over`] the
//! field lies bare between two seasons and loses water as FAO-56 chapter 11 has it: `(Ks Kc min +
//! Ke) ET0` from the full rooting depth. What the winter does not refill is missing in the next
//! season: the top fills first, so the deficit lies in the layers the roots reach last, and they
//! find it as they grow down; percolation from above refills it. Runoff is zero unless a
//! daily infiltration limit is set. Rice paddies and salinity leaching are not modelled.
//!
//! Units: depths in mm, mm/day, depths of soil water in m3/m3, rooting depth in m, days.
//! Pure state machine: the caller supplies PET and precipitation (for example the unit's
//! `land::Forcing`) and applies the irrigation actually delivered.

/// Minimum basal crop coefficient of bare dry soil (FAO-56 eq. 76, `Kc min` = 0.15 to 0.20).
const KC_MIN: f64 = 0.15;

/// Stage lengths in days, FAO-56 table 11.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stages {
    pub initial: u32,
    pub development: u32,
    pub mid: u32,
    pub late: u32,
}

impl Stages {
    /// Length of the whole season, days.
    pub fn total(&self) -> u32 {
        self.initial + self.development + self.mid + self.late
    }
}

/// Crop parameters (inputs from the region's or the common crop table).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Crop {
    /// Kc (single coefficient) at the initial, mid and end stage, FAO-56 table 12.
    pub kc: [f64; 3],
    /// Kcb (basal coefficient) at the initial, mid and end stage, FAO-56 table 17.
    pub kcb: [f64; 3],
    pub stages: Stages,
    /// Day of year of planting (or of the start of growth for perennials and winter crops).
    pub plant_doy: u32,
    /// Plant height at mid season, m (FAO-56 table 12).
    pub height_m: f64,
    /// Rooting depth at the start and at the end of the development stage, m (table 22).
    pub root_ini_m: f64,
    pub root_max_m: f64,
    /// Fraction of TAW that can be depleted without stress `p` at ETc about 5 mm/day (table 22).
    pub depletion_fraction: f64,
    /// Seasonal yield response factor `Ky` (FAO Paper 33, FAO Paper 66 table 1).
    pub ky: f64,
}

/// Soil of the root zone and the evaporating topsoil layer.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Soil {
    /// Volumetric water content at field capacity and permanent wilting point, m3/m3.
    pub theta_fc: f64,
    pub theta_wp: f64,
    /// Depth of the evaporating layer `Ze`, m (FAO-56: 0.10 to 0.15).
    pub evaporation_depth_m: f64,
    /// Readily evaporable water `REW`, mm (FAO-56 table 19).
    pub rew_mm: f64,
}

impl Soil {
    /// Total evaporable water, mm (FAO-56 eq. 73).
    pub fn tew_mm(&self) -> f64 {
        1000.0 * (self.theta_fc - 0.5 * self.theta_wp) * self.evaporation_depth_m
    }
}

/// How water reaches the field: application efficiency and wetted fraction.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Method {
    /// Net water stored in the root zone over water withdrawn, in (0, 1].
    pub efficiency: f64,
    /// Fraction of the soil surface wetted by irrigation `fw` (FAO-56 table 20).
    pub wetted_fraction: f64,
}

/// Which crop coefficient the model uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Coefficient {
    /// `ETc = Ks Kc ET0`, soil evaporation is inside `Kc`.
    Single,
    /// `ETc = (Ks Kcb + Ke) ET0` with the topsoil evaporation balance.
    Dual,
}

/// When and how much to irrigate.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rule {
    /// Irrigate when the depletion reaches this fraction of RAW (1 = at the allowable depletion).
    pub trigger_fraction_of_raw: f64,
    /// Largest net depth per day (system capacity), mm.
    pub max_net_mm: f64,
    /// Skip irrigation in the late season (harvest approaching, FAO-56 chapter 8).
    pub stop_in_late_stage: bool,
    /// Net irrigation allowed per season, mm: a water right, pump capacity or the farmer's
    /// deficit-irrigation practice (infinite: the full agronomic requirement).
    pub season_limit_mm: f64,
    /// Net depth of one pass of the equipment, mm: started at the trigger, a pass runs until this depth is
    /// applied, and the next one waits for the trigger again (0: water on every day at the trigger).
    #[serde(default)]
    pub pass_mm: f64,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            trigger_fraction_of_raw: 1.0,
            max_net_mm: f64::INFINITY,
            stop_in_late_stage: true,
            season_limit_mm: f64::INFINITY,
            pass_mm: 0.0,
        }
    }
}

/// Flux of one simulated day, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Day {
    /// The crop is in its season.
    pub active: bool,
    /// Actual crop evapotranspiration, mm.
    pub etc_mm: f64,
    /// Evapotranspiration without water stress, mm.
    pub etc_max_mm: f64,
    /// Water stress coefficient, 1 without stress.
    pub ks: f64,
    pub kcb: f64,
    pub ke: f64,
    pub precipitation_mm: f64,
    pub runoff_mm: f64,
    /// Net irrigation applied to the root zone, mm.
    pub irrigation_mm: f64,
    pub deep_percolation_mm: f64,
    /// Root-zone depletion at the end of the day, mm.
    pub depletion_mm: f64,
    pub taw_mm: f64,
    pub raw_mm: f64,
}

/// Summary of a finished season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Season {
    /// Relative yield `Ya/Ym` from the Ky model, in [0, 1].
    pub yield_ratio: f64,
    pub etc_mm: f64,
    pub etc_max_mm: f64,
    pub irrigation_mm: f64,
    pub precipitation_mm: f64,
}

/// One crop on one field (per unit area; scale by the area outside).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Field {
    pub crop: Crop,
    pub soil: Soil,
    pub method: Method,
    pub coefficient: Coefficient,
    pub rule: Rule,
    /// Share of TAW depleted at the start of a season, in [0, 1].
    pub initial_depletion_fraction: f64,
    /// Infiltration limit per day, mm; the excess runs off (infinite: no runoff).
    pub max_infiltration_mm: f64,
    depletion_mm: f64,
    evap_depletion_mm: f64,
    season: SeasonSums,
    last_day_in_season: Option<u32>,
    /// Rest of the running pass ([`Rule::pass_mm`]), mm.
    #[serde(default)]
    pass_left_mm: f64,
    /// Follow the soil water between two seasons (see the module documentation).
    #[serde(default)]
    pub carry_over: bool,
    /// With [`Self::carry_over`]: in the season the deficit of the layers below the roots, outside it that of the
    /// full rooting depth, mm.
    #[serde(default)]
    below_mm: f64,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
struct SeasonSums {
    etc: f64,
    etc_max: f64,
    irrigation: f64,
    precipitation: f64,
}

impl Field {
    pub fn new(
        crop: Crop,
        soil: Soil,
        method: Method,
        coefficient: Coefficient,
        rule: Rule,
    ) -> Self {
        Self {
            crop,
            soil,
            method,
            coefficient,
            rule,
            initial_depletion_fraction: 0.0,
            max_infiltration_mm: f64::INFINITY,
            depletion_mm: 0.0,
            evap_depletion_mm: 0.0,
            season: SeasonSums::default(),
            last_day_in_season: None,
            pass_left_mm: 0.0,
            carry_over: false,
            below_mm: 0.0,
        }
    }

    /// Usable water of the full rooting depth, mm.
    fn full_taw_mm(&self) -> f64 {
        1000.0 * (self.soil.theta_fc - self.soil.theta_wp) * self.crop.root_max_m
    }

    /// Depletion of the root zone and of the layers below it on the first day of a season, mm.
    fn start_mm(&self, taw: f64) -> (f64, f64) {
        if self.carry_over {
            let below = (self.full_taw_mm() - taw).max(0.0);
            (
                (self.below_mm - below).clamp(0.0, taw),
                self.below_mm.min(below),
            )
        } else {
            (self.initial_depletion_fraction.clamp(0.0, 1.0) * taw, 0.0)
        }
    }

    /// Reduction of the evaporation from the topsoil (eq. 74).
    fn kr(&self) -> f64 {
        let (tew, de) = (self.soil.tew_mm(), self.evap_depletion_mm);
        if de <= self.soil.rew_mm {
            1.0
        } else {
            ((tew - de) / (tew - self.soil.rew_mm).max(1e-9)).clamp(0.0, 1.0)
        }
    }

    /// A day between two seasons: bare soil, the balance of the full rooting depth. Returns evaporation and
    /// percolation, mm.
    fn rest(&mut self, et0: f64, p: f64) -> (f64, f64) {
        if self.last_day_in_season.is_some() {
            self.below_mm = (self.below_mm + self.depletion_mm).min(self.full_taw_mm());
        }
        let taw = self.full_taw_mm();
        let open = (1.0 - self.crop.depletion_fraction) * taw;
        let ks = ((taw - self.below_mm) / open.max(1e-9)).clamp(0.0, 1.0);
        let evaporation = (self.kr() * (1.2 - KC_MIN)).max(0.0) * et0;
        let rain = p.min(self.max_infiltration_mm);
        let before = self.below_mm;
        let after = before - rain + ks * KC_MIN * et0 + evaporation;
        self.below_mm = after.clamp(0.0, taw);
        self.evap_depletion_mm =
            (self.evap_depletion_mm - rain + evaporation).clamp(0.0, self.soil.tew_mm());
        let percolation = (-after).max(0.0);
        (
            (self.below_mm - before + rain - percolation).max(0.0),
            percolation,
        )
    }

    /// Day within the season (0 on the planting day), `None` outside the season.
    pub fn day_in_season(&self, doy: u32) -> Option<u32> {
        let d = (doy + 365 - self.crop.plant_doy % 365) % 365;
        (d < self.crop.stages.total()).then_some(d)
    }

    /// Crop coefficient curve (FAO-56 figure 34): value at day `d` of the season for the three
    /// anchor values `[ini, mid, end]`.
    pub fn curve(&self, anchors: [f64; 3], d: u32) -> f64 {
        let s = self.crop.stages;
        let (ini, dev, mid) = (s.initial, s.development, s.mid);
        if d < ini {
            anchors[0]
        } else if d < ini + dev {
            anchors[0] + (anchors[1] - anchors[0]) * f64::from(d - ini) / f64::from(dev.max(1))
        } else if d < ini + dev + mid {
            anchors[1]
        } else {
            anchors[1]
                + (anchors[2] - anchors[1]) * f64::from(d - ini - dev - mid)
                    / f64::from(s.late.max(1))
        }
    }

    /// Rooting depth at day `d`, m.
    pub fn root_depth_m(&self, d: u32) -> f64 {
        let s = self.crop.stages;
        let grow = f64::from((s.initial + s.development).max(1));
        let f = (f64::from(d) / grow).min(1.0);
        self.crop.root_ini_m + (self.crop.root_max_m - self.crop.root_ini_m) * f
    }

    /// Total and readily available soil water of the root zone at day `d`, mm (eq. 82, 83).
    pub fn taw_raw_mm(&self, d: u32) -> (f64, f64) {
        let taw = 1000.0 * (self.soil.theta_fc - self.soil.theta_wp) * self.root_depth_m(d);
        (taw, self.crop.depletion_fraction * taw)
    }

    /// Net irrigation the rule asks for today, mm, from the state at the start of the day.
    /// Zero outside the season, before the trigger depletion, or in the late stage when the
    /// rule stops there.
    pub fn net_demand_mm(&self, doy: u32) -> f64 {
        let Some(d) = self.day_in_season(doy) else {
            return 0.0;
        };
        let s = self.crop.stages;
        if self.rule.stop_in_late_stage && d >= s.initial + s.development + s.mid {
            return 0.0;
        }
        let depletion = if self.last_day_in_season.is_none() {
            self.start_mm(self.taw_raw_mm(d).0).0
        } else {
            self.depletion_mm
        };
        let (_, raw) = self.taw_raw_mm(d);
        let used = if self.last_day_in_season.is_none() {
            0.0
        } else {
            self.season.irrigation
        };
        let allowed = (self.rule.season_limit_mm - used).max(0.0);
        let due = depletion >= self.rule.trigger_fraction_of_raw * raw;
        let running = self.pass_left_mm > 0.0 && self.last_day_in_season.is_some();
        if (due || running) && depletion > 1e-9 {
            let pass = match self.rule.pass_mm {
                p if p > 0.0 && running => self.pass_left_mm,
                p if p > 0.0 => p,
                _ => f64::INFINITY,
            };
            depletion.min(self.rule.max_net_mm).min(pass).min(allowed)
        } else {
            0.0
        }
    }

    /// Net irrigation of the running season, or of the last one before the next begins, mm.
    pub fn season_irrigation_mm(&self) -> f64 {
        self.season.irrigation
    }

    /// Gross withdrawal needed for `net_mm` of irrigation, mm.
    pub fn gross_mm(&self, net_mm: f64) -> f64 {
        net_mm / self.method.efficiency.clamp(1e-3, 1.0)
    }

    /// Current root-zone depletion, mm.
    pub fn depletion_mm(&self) -> f64 {
        self.depletion_mm
    }

    /// Advances one day. `irrigation_mm` is the net depth actually applied to the root zone
    /// (the caller scales [`Field::net_demand_mm`] by what the water system delivered).
    /// Returns the day's flux and, on the last day of a season, the season summary.
    pub fn step(
        &mut self,
        doy: u32,
        et0_mm: f64,
        precipitation_mm: f64,
        irrigation_mm: f64,
    ) -> (Day, Option<Season>) {
        let Some(d) = self.day_in_season(doy) else {
            if self.carry_over {
                self.rest(et0_mm.max(0.0), precipitation_mm.max(0.0));
            }
            self.last_day_in_season = None;
            return (Day::default(), None);
        };
        let c = self.crop.clone();
        let (taw, raw) = self.taw_raw_mm(d);
        if self.last_day_in_season.is_none() || d == 0 {
            // New season: reset the stores and the season sums.
            if self.carry_over && self.last_day_in_season.is_some() {
                // Seasons without a gap: the old one ends in the soil of the new one.
                self.below_mm = (self.below_mm + self.depletion_mm).min(self.full_taw_mm());
            }
            (self.depletion_mm, self.below_mm) = self.start_mm(taw);
            self.evap_depletion_mm = self.soil.rew_mm.min(self.soil.tew_mm());
            self.season = SeasonSums::default();
            self.pass_left_mm = 0.0;
        } else if self.below_mm > 0.0 {
            // The roots reach a part of the dry layers below.
            let grow = c.stages.initial + c.stages.development;
            if d <= grow {
                let reached = self.below_mm / f64::from(grow - d + 1);
                let taken = reached.min((taw - self.depletion_mm).max(0.0));
                self.depletion_mm += taken;
                self.below_mm -= taken;
            }
        }
        self.last_day_in_season = Some(d);
        let et0 = et0_mm.max(0.0);
        let p = precipitation_mm.max(0.0);
        let runoff = (p - self.max_infiltration_mm).max(0.0);
        let infiltration = p - runoff;
        let irr = irrigation_mm.max(0.0);
        let kcb = self.curve(c.kcb, d);
        // Reference coefficient without stress, and the evaporation part Ke.
        let tew = self.soil.tew_mm();
        let mut few = 1.0;
        let (ke, kc_full) = match self.coefficient {
            Coefficient::Dual => {
                let kc_max = (1.2_f64).max(kcb + 0.05);
                let fc = (((kcb - KC_MIN) / (kc_max - KC_MIN)).clamp(0.0, 1.0))
                    .powf(1.0 + 0.5 * c.height_m)
                    .min(0.99);
                few = (1.0 - fc)
                    .min(self.method.wetted_fraction.max(0.01))
                    .max(0.01);
                let ke = (self.kr() * (kc_max - kcb)).min(few * kc_max).max(0.0);
                (ke, kcb + ke)
            }
            Coefficient::Single => (0.0, self.curve(c.kc, d)),
        };
        // Water stress (eq. 84) from the depletion at the start of the day.
        // Irrigation is applied at the start of the day, so it counts for Ks.
        let dr0 = self.depletion_mm;
        let dr_start = (dr0 - irr).max(0.0);
        let ks = if dr_start > raw && taw > raw {
            ((taw - dr_start) / ((1.0 - c.depletion_fraction) * taw)).clamp(0.0, 1.0)
        } else if taw <= 0.0 {
            0.0
        } else {
            1.0
        };
        let etc_max = kc_full * et0;
        let etc_wanted = match self.coefficient {
            Coefficient::Dual => (ks * kcb + ke) * et0,
            Coefficient::Single => ks * kc_full * et0,
        };
        // Root-zone balance (eq. 85, 88).
        let inflow = infiltration + irr;
        let mut dr = dr0 - (inflow - etc_wanted);
        let mut deep = 0.0;
        if dr < 0.0 {
            // Percolation refills the dry layers below the roots first.
            let refill = self.below_mm.min(-dr);
            self.below_mm -= refill;
            deep = -dr - refill;
            dr = 0.0;
        }
        let mut etc = etc_wanted;
        if dr > taw {
            etc -= dr - taw;
            dr = taw;
        }
        let etc = etc.max(0.0);
        // After the root zone deepened, keep the depletion within the new TAW.
        self.depletion_mm = dr.min(taw.max(0.0));
        // The pass goes on until its depth is applied or the soil is full.
        if irr > 0.0 && self.rule.pass_mm > 0.0 {
            let before = if self.pass_left_mm > 0.0 {
                self.pass_left_mm
            } else {
                self.rule.pass_mm
            };
            self.pass_left_mm = if before - irr > 1e-6 {
                before - irr
            } else {
                0.0
            };
        }
        if self.depletion_mm <= 0.0 {
            self.pass_left_mm = 0.0;
        }
        // Topsoil evaporation balance (eq. 77-78) in dual mode.
        if self.coefficient == Coefficient::Dual {
            let few_wet = self.method.wetted_fraction.max(0.01);
            let wet = infiltration + irr / few_wet;
            let mut de = self.evap_depletion_mm - wet + ke * et0 / few;
            de = de.clamp(0.0, tew);
            self.evap_depletion_mm = de;
        }
        self.season.etc += etc;
        self.season.etc_max += etc_max;
        self.season.irrigation += irr;
        self.season.precipitation += p;
        let day = Day {
            active: true,
            etc_mm: etc,
            etc_max_mm: etc_max,
            ks,
            kcb,
            ke,
            precipitation_mm: p,
            runoff_mm: runoff,
            irrigation_mm: irr,
            deep_percolation_mm: deep,
            depletion_mm: self.depletion_mm,
            taw_mm: taw,
            raw_mm: raw,
        };
        let season = (d + 1 == c.stages.total()).then(|| {
            let s = self.season;
            let ratio = if s.etc_max > 1e-9 {
                (1.0 - c.ky * (1.0 - (s.etc / s.etc_max).min(1.0))).clamp(0.0, 1.0)
            } else {
                1.0
            };
            Season {
                yield_ratio: ratio,
                etc_mm: s.etc,
                etc_max_mm: s.etc_max,
                irrigation_mm: s.irrigation,
                precipitation_mm: s.precipitation,
            }
        });
        (day, season)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Maize, FAO-56 tables 11, 12, 17, 22 (medium stages, Ky from FAO Paper 33).
    pub(crate) fn maize() -> Crop {
        Crop {
            kc: [0.30, 1.20, 0.60],
            kcb: [0.15, 1.15, 0.50],
            stages: Stages {
                initial: 30,
                development: 40,
                mid: 50,
                late: 30,
            },
            plant_doy: 110,
            height_m: 2.0,
            root_ini_m: 0.3,
            root_max_m: 1.0,
            depletion_fraction: 0.55,
            ky: 1.25,
        }
    }

    /// Loam, FAO-56 table 19 midpoints: FC 0.25, WP 0.12, REW 9 mm, Ze 0.10 m.
    pub(crate) fn loam() -> Soil {
        Soil {
            theta_fc: 0.25,
            theta_wp: 0.12,
            evaporation_depth_m: 0.10,
            rew_mm: 9.0,
        }
    }

    pub(crate) fn sprinkler() -> Method {
        Method {
            efficiency: 0.75,
            wetted_fraction: 1.0,
        }
    }

    fn field(coef: Coefficient) -> Field {
        Field::new(maize(), loam(), sprinkler(), coef, Rule::default())
    }

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} != {b}");
    }

    /// A pass applies its depth at the pace of the equipment, then waits for the trigger again.
    /// Two years with a wet or a dry winter: water depletion on day `doy` of the second year and the irrigation of that year.
    fn after_winter(carry: bool, winter_rain: f64) -> (f64, f64) {
        let mut f = field(Coefficient::Dual);
        f.carry_over = carry;
        let (mut below, mut used) = (0.0, 0.0);
        for day in 0..730_u32 {
            let doy = day % 365;
            let (et0, p) = match doy {
                110..=260 => (5.0, 1.0),
                _ => (0.8, winter_rain),
            };
            let irr = f.net_demand_mm(doy);
            if day > 365 {
                used += irr;
            }
            if day == 365 + 109 {
                f.step(doy, et0, p, irr);
                below = f.below_mm;
                continue;
            }
            f.step(doy, et0, p, irr);
        }
        (below, used)
    }

    #[test]
    fn a_dry_winter_leaves_the_deep_soil_empty_and_the_season_needs_more_water() {
        let (wet, wet_use) = after_winter(true, 3.0);
        let (dry, dry_use) = after_winter(true, 0.1);
        assert_eq!(wet, 0.0, "three times the evaporation fills the soil");
        assert!(dry > 30.0, "{dry}");
        assert!(dry_use > wet_use + 10.0, "{dry_use} {wet_use}");
        // Without the winter both start full.
        assert_eq!(after_winter(false, 0.1), after_winter(false, 3.0));
        close(wet_use, after_winter(false, 3.0).1, 1e-9);
    }

    #[test]
    fn the_water_of_the_soil_balances_over_seasons_and_winters() {
        let mut f = field(Coefficient::Dual);
        f.carry_over = true;
        let mut x = 7_u64;
        let mut rand = move || {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (x >> 40) as f64 / (1_u64 << 24) as f64
        };
        // Deficit of the full rooting depth: with the season, the root zone and the layers below.
        let mut deficit = 0.0;
        for day in 0..(6 * 365_u32) {
            let doy = day % 365;
            let p = if rand() > 0.7 { 15.0 * rand() } else { 0.0 };
            let et0 = 6.0 * rand();
            let after = if f.day_in_season(doy).is_some() {
                let irr = f.net_demand_mm(doy);
                let (d, _) = f.step(doy, et0, p, irr);
                deficit += d.etc_mm + d.deep_percolation_mm - p - irr;
                f.depletion_mm + f.below_mm
            } else {
                let (et, deep) = f.rest(et0, p);
                f.last_day_in_season = None;
                deficit += et + deep - p;
                f.below_mm
            };
            assert!(f.below_mm >= 0.0 && f.depletion_mm >= 0.0);
            close(after, deficit, 1e-6);
        }
    }

    #[test]
    fn a_pass_runs_to_its_depth_and_waits_for_the_trigger() {
        let rule = Rule {
            max_net_mm: 7.5,
            pass_mm: 20.0,
            ..Rule::default()
        };
        let mut f = Field::new(maize(), loam(), sprinkler(), Coefficient::Dual, rule);
        let mut passes: Vec<f64> = Vec::new();
        let (mut wet, mut dry_days) = (false, 0);
        for doy in 110..230 {
            let ask = f.net_demand_mm(doy);
            if ask > 0.0 {
                if !wet {
                    let (_, raw) = f.taw_raw_mm(doy - 110);
                    assert!(f.depletion_mm() >= raw - 1e-9);
                    passes.push(0.0);
                }
                *passes.last_mut().unwrap() += ask;
                wet = true;
            } else {
                wet = false;
                dry_days += 1;
            }
            f.step(doy, 5.0, 0.0, ask);
        }
        assert!(passes.len() > 3 && dry_days > 20, "{passes:?}");
        for p in &passes[..passes.len() - 1] {
            // Whole passes; a new one follows at once when the soil is still at the trigger.
            close(*p / 20.0, (*p / 20.0).round(), 1e-6);
        }
        close(f.season_irrigation_mm(), passes.iter().sum(), 1e-6);
    }

    #[test]
    fn kc_curve_follows_figure_34() {
        let f = field(Coefficient::Single);
        close(f.curve(f.crop.kc, 0), 0.30, 1e-12);
        close(f.curve(f.crop.kc, 29), 0.30, 1e-12);
        // Halfway through the development stage.
        close(f.curve(f.crop.kc, 30 + 20), 0.75, 1e-12);
        close(f.curve(f.crop.kc, 70), 1.20, 1e-12);
        close(f.curve(f.crop.kc, 119), 1.20, 1e-12);
        // Halfway through the late stage.
        close(f.curve(f.crop.kc, 120 + 15), 0.90, 1e-12);
    }

    #[test]
    fn soil_water_reference_values() {
        // FAO-56 example 8 style: TAW = 1000 (0.25 - 0.12) 1.0 m = 130 mm, RAW = 0.55 TAW.
        let f = field(Coefficient::Dual);
        let (taw, raw) = f.taw_raw_mm(f.crop.stages.initial + f.crop.stages.development);
        close(taw, 130.0, 1e-9);
        close(raw, 71.5, 1e-9);
        // TEW = 1000 (0.25 - 0.06) 0.10 = 19 mm, inside the 16-22 mm range of table 19 (loam).
        close(loam().tew_mm(), 19.0, 1e-9);
    }

    #[test]
    fn rainfed_water_stress_follows_equation_84() {
        let mut f = field(Coefficient::Single);
        // Dry run: depletion grows until stress sets in.
        let (mut stressed, mut last) = (false, Day::default());
        for k in 0..150 {
            let (day, _) = f.step(110 + k, 5.0, 0.0, 0.0);
            if day.ks < 1.0 {
                stressed = true;
                // Dry run without irrigation: Ks follows from the depletion of the day before.
                let expect = ((day.taw_mm - last.depletion_mm) / ((1.0 - 0.55) * day.taw_mm))
                    .clamp(0.0, 1.0);
                close(day.ks, expect, 1e-9);
            }
            last = day;
        }
        assert!(stressed, "a dry maize season must show stress");
    }

    #[test]
    fn water_balance_closes_with_irrigation_and_rain() {
        for coef in [Coefficient::Single, Coefficient::Dual] {
            let mut f = field(coef);
            let (mut inflow, mut etc, mut dp, mut ro) = (0.0, 0.0, 0.0, 0.0);
            let start = f.depletion_mm();
            for k in 0..150 {
                let doy = 110 + k;
                let demand = f.net_demand_mm(doy);
                let p = if k % 9 == 0 { 25.0 } else { 0.0 };
                let (day, _) = f.step(doy, 4.5, p, demand);
                inflow += day.precipitation_mm - day.runoff_mm + day.irrigation_mm;
                etc += day.etc_mm;
                dp += day.deep_percolation_mm;
                ro += day.runoff_mm;
                assert!(day.depletion_mm >= 0.0 && day.depletion_mm <= day.taw_mm + 1e-9);
                assert!(day.etc_mm >= 0.0 && day.deep_percolation_mm >= 0.0);
            }
            let _ = ro;
            let change = start - f.depletion_mm();
            close(inflow - etc - dp, change, 1e-6);
        }
    }

    #[test]
    fn irrigation_to_trigger_avoids_stress_and_loss() {
        let mut f = field(Coefficient::Dual);
        f.rule.stop_in_late_stage = false;
        let mut season = None;
        let mut applied = 0.0;
        for k in 0..150 {
            let doy = 110 + k;
            let demand = f.net_demand_mm(doy);
            applied += demand;
            let (day, s) = f.step(doy, 5.0, 0.0, demand);
            assert!(day.ks > 0.999, "stress on day {k}");
            season = season.or(s);
        }
        let s = season.expect("season ends");
        close(s.yield_ratio, 1.0, 1e-9);
        close(s.etc_mm, s.etc_max_mm, 1e-6);
        // Net irrigation is about ETc minus the stored water: bounded by the seasonal ETc.
        assert!(applied > 0.0 && applied <= s.etc_max_mm + 1e-6);
    }

    #[test]
    fn stopping_irrigation_in_the_late_stage_costs_some_yield() {
        let mut f = field(Coefficient::Dual);
        let mut season = None;
        for k in 0..150 {
            let doy = 110 + k;
            let demand = f.net_demand_mm(doy);
            let (_, s) = f.step(doy, 5.0, 0.0, demand);
            season = season.or(s);
        }
        let y = season.unwrap().yield_ratio;
        assert!(y < 1.0 && y > 0.8, "yield {y}");
    }

    #[test]
    fn yield_loss_follows_the_ky_equation() {
        // Without irrigation or rain, ETa/ETm < 1 and 1 - Ya/Ym = Ky (1 - ETa/ETm).
        let mut f = field(Coefficient::Single);
        let mut season = None;
        for k in 0..150 {
            let (_, s) = f.step(110 + k, 5.0, 0.0, 0.0);
            season = season.or(s);
        }
        let s = season.unwrap();
        let ratio = s.etc_mm / s.etc_max_mm;
        assert!(ratio < 1.0);
        close(s.yield_ratio, 1.0 - 1.25 * (1.0 - ratio), 1e-9);
        // A tolerant crop (Ky < 1) loses less than a sensitive one under the same deficit.
        let mut g = field(Coefficient::Single);
        g.crop.ky = 0.85;
        let mut other = None;
        for k in 0..150 {
            let (_, s) = g.step(110 + k, 5.0, 0.0, 0.0);
            other = other.or(s);
        }
        assert!(other.unwrap().yield_ratio > s.yield_ratio);
    }

    #[test]
    fn season_limit_caps_the_irrigation_and_costs_yield() {
        let run = |limit: f64| {
            let mut f = field(Coefficient::Dual);
            f.rule.season_limit_mm = limit;
            let (mut applied, mut season) = (0.0, None);
            for k in 0..150 {
                let doy = 110 + k;
                let demand = f.net_demand_mm(doy);
                applied += demand;
                let (_, s) = f.step(doy, 5.0, 0.0, demand);
                season = season.or(s);
            }
            (applied, season.unwrap().yield_ratio)
        };
        let (free, y_free) = run(f64::INFINITY);
        let (capped, y_cap) = run(100.0);
        assert!(
            free > 100.0 && (capped - 100.0).abs() < 1e-9,
            "{free} {capped}"
        );
        assert!(y_cap < y_free);
    }

    #[test]
    fn nothing_happens_outside_the_season() {
        let mut f = field(Coefficient::Dual);
        assert_eq!(f.net_demand_mm(30), 0.0);
        let (day, season) = f.step(30, 3.0, 5.0, 0.0);
        assert!(!day.active && season.is_none());
        assert_eq!(day.etc_mm, 0.0);
    }

    #[test]
    fn season_wraps_the_year_end() {
        let mut crop = maize();
        crop.plant_doy = 300;
        let f = Field::new(
            crop,
            loam(),
            sprinkler(),
            Coefficient::Single,
            Rule::default(),
        );
        assert_eq!(f.day_in_season(300), Some(0));
        assert_eq!(f.day_in_season(10), Some(75));
        assert_eq!(f.day_in_season(299), None);
    }

    #[test]
    fn rain_covers_demand_and_excess_percolates() {
        let mut f = field(Coefficient::Single);
        // Wet season: 10 mm per day exceeds ETc, the soil stays at field capacity.
        let mut dp = 0.0;
        for k in 0..60 {
            let (day, _) = f.step(110 + k, 4.0, 10.0, 0.0);
            dp += day.deep_percolation_mm;
            assert!(day.ks > 0.999);
        }
        assert!(dp > 100.0);
        assert_eq!(f.net_demand_mm(170), 0.0);
    }

    #[test]
    fn gross_demand_divides_by_efficiency() {
        let f = field(Coefficient::Single);
        close(f.gross_mm(30.0), 40.0, 1e-12);
    }

    #[test]
    fn dual_coefficient_adds_evaporation_after_wetting() {
        let mut f = field(Coefficient::Dual);
        // Dry the topsoil in the initial stage, then wet it: Ke jumps and then declines.
        let mut kes = Vec::new();
        for k in 0..20 {
            let rain = if k == 10 { 20.0 } else { 0.0 };
            let (day, _) = f.step(110 + k, 4.0, rain, 0.0);
            kes.push(day.ke);
        }
        assert!(kes[11] > kes[9], "wetting must raise Ke: {kes:?}");
        assert!(
            kes[19] < kes[11],
            "Ke must decline as the topsoil dries: {kes:?}"
        );
        assert!(kes.iter().all(|k| *k >= 0.0 && *k <= 1.2));
    }
}
