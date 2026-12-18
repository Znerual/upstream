//! River ice, ice jams and Alpine mass movements as hazards for the supply infrastructure
//! (roadmap item 22, low priority; `docs/modules/hazards.md`).
//!
//! Per unit and day, from the water temperature of the reach (the quality chain; without it the
//! seven-day mean of the air temperature, floored at 0, stands for it), the air temperature, the
//! precipitation and the discharge:
//!
//! - **River ice** (a degree-day model): an ice cover forms when the water has stayed at or below
//!   `freeze_water_c` for `freeze_days` days and the air has given `freeze_fdd` freezing degree
//!   days in that time; it thickens with the accumulated freezing degree
//!   days `S` of the air after Stefan's law `h = alpha sqrt(S)` (Stefan 1891; the coefficient of an
//!   average river with snow, USACE EM 1110-2-1612) and melts with `melt_cm_per_degree_day` per
//!   thawing degree day. It breaks up as a **jam** when the cover is at least `jam_min_cm` thick
//!   and the discharge rises to `jam_flow_ratio` times its value at freeze-up while it thaws (a
//!   dynamic break-up, Beltaos 2008); otherwise it melts in place.
//! - **Debris flows**: rain over one, two or three days above an intensity-duration threshold
//!   `I = a D^-b` (mm/h over `D` hours; Caine 1980, Guzzetti et al. 2008) in the months `months` on
//!   a unit of at least `min_elevation_m` mean elevation. `a` falls with the unit's area as
//!   `(A / reference_km2)^-area_exponent`: a larger unit holds more torrents. Fitted to the dated
//!   debris flows of the torrent event cadastre (`docs/modules/hazards.md`).
//! - **Avalanches**: three days with at least `snow_3d_mm` of snowfall (water equivalent) on a unit
//!   of at least `min_elevation_m` mean elevation.
//!
//! The triggers are events; whether one damages the infrastructure of the unit is drawn by the
//! game (`hit_probability`, protection works). All constants are inputs
//! (`regions/common/hazards.toml`), most of them estimates.

use crate::waterbodies::Defaults;

/// Parameters of `hazards.toml`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HazardParams {
    pub freeze_water_c: f64,
    pub freeze_days: u32,
    /// Freezing degree days of the air, accumulated while the water is at the freezing point,
    /// before a cover forms (large rivers carry drift ice long before they freeze over).
    pub freeze_fdd: f64,
    /// Mean flow above which a reach can jam, m3/s (ice jams that damage intakes happen on the
    /// larger rivers).
    pub jam_min_flow_m3s: f64,
    pub stefan_cm: f64,
    pub melt_cm_per_degree_day: f64,
    pub jam_min_cm: f64,
    pub jam_flow_ratio: f64,
    /// Air temperature below which precipitation falls as snow, degrees C.
    pub snow_below_c: f64,
    /// Threshold `a` of `I = a D^-b`, mm/h, for a unit of `debris_reference_km2`.
    pub debris_intensity_mm_h: f64,
    /// Exponent `b` of the duration.
    pub debris_duration_exponent: f64,
    pub debris_reference_km2: f64,
    /// Exponent of the unit area in `a`.
    pub debris_area_exponent: f64,
    pub debris_min_elevation_m: f64,
    /// Months (1 to 12) of the debris-flow season.
    pub debris_months: Vec<u32>,
    pub avalanche_snow_3d_mm: f64,
    pub avalanche_min_elevation_m: f64,
}

impl HazardParams {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let d = Defaults::from_layers(&[text])?;
        let months = match d.value("debris.months")? {
            toml::Value::Array(a) => a
                .iter()
                .filter_map(|v| v.as_integer().map(|i| i as u32))
                .collect(),
            _ => return Err("debris.months must be a list".into()),
        };
        Ok(Self {
            freeze_water_c: d.number("ice.freeze_water_c")?,
            freeze_days: d.number("ice.freeze_days")? as u32,
            freeze_fdd: d.number("ice.freeze_fdd")?,
            jam_min_flow_m3s: d.number("ice.jam_min_flow_m3s")?,
            stefan_cm: d.number("ice.stefan_cm")?,
            melt_cm_per_degree_day: d.number("ice.melt_cm_per_degree_day")?,
            jam_min_cm: d.number("ice.jam_min_cm")?,
            jam_flow_ratio: d.number("ice.jam_flow_ratio")?,
            snow_below_c: d.number("avalanche.snow_below_c")?,
            debris_intensity_mm_h: d.number("debris.intensity_mm_h")?,
            debris_duration_exponent: d.number("debris.duration_exponent")?,
            debris_reference_km2: d.number("debris.reference_km2")?,
            debris_area_exponent: d.number("debris.area_exponent")?,
            debris_min_elevation_m: d.number("debris.min_elevation_m")?,
            debris_months: months,
            avalanche_snow_3d_mm: d.number("avalanche.snow_3d_mm")?,
            avalanche_min_elevation_m: d.number("avalanche.min_elevation_m")?,
        })
    }
}

/// Kind of a hazard event.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum HazardKind {
    IceJam,
    DebrisFlow,
    Avalanche,
}

impl HazardKind {
    pub fn name(self) -> &'static str {
        match self {
            HazardKind::IceJam => "ice jam",
            HazardKind::DebrisFlow => "debris flow",
            HazardKind::Avalanche => "avalanche",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            HazardKind::IceJam => "ice_jam",
            HazardKind::DebrisFlow => "debris_flow",
            HazardKind::Avalanche => "avalanche",
        }
    }
}

/// A trigger on one unit and day.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HazardEvent {
    pub unit: usize,
    pub kind: HazardKind,
    /// Ice thickness at break-up (cm), the rain of the days that crossed the debris-flow threshold
    /// (mm) or the three-day snowfall (mm).
    pub magnitude: f64,
}

/// Ice of one reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ice {
    pub covered: bool,
    pub thickness_cm: f64,
    cold_days: u32,
    cold_degree_days: f64,
    freezing_degree_days: f64,
    flow_at_freeze: f64,
}

impl Ice {
    /// One day. Returns the thickness at a jam on the day of a dynamic break-up.
    pub fn step(&mut self, water_c: f64, air_c: f64, flow: f64, p: &HazardParams) -> Option<f64> {
        if !self.covered {
            if water_c <= p.freeze_water_c {
                self.cold_days += 1;
                self.cold_degree_days += (-air_c).max(0.0);
            } else {
                self.cold_days = 0;
                self.cold_degree_days = 0.0;
            }
            if self.cold_days >= p.freeze_days && self.cold_degree_days >= p.freeze_fdd {
                self.covered = true;
                self.thickness_cm = 0.0;
                self.freezing_degree_days = 0.0;
                self.flow_at_freeze = flow;
            }
            return None;
        }
        if air_c < 0.0 {
            self.freezing_degree_days += -air_c;
            self.thickness_cm = self
                .thickness_cm
                .max(p.stefan_cm * self.freezing_degree_days.sqrt());
            return None;
        }
        let jam = self.thickness_cm >= p.jam_min_cm
            && flow >= p.jam_flow_ratio * self.flow_at_freeze.max(1e-9);
        self.thickness_cm -= p.melt_cm_per_degree_day * air_c;
        // The Stefan sum restarts from the thinner cover if the cold returns.
        self.freezing_degree_days = (self.thickness_cm.max(0.0) / p.stefan_cm).powi(2);
        if jam || self.thickness_cm <= 0.0 {
            let h = self.thickness_cm.max(0.0) + p.melt_cm_per_degree_day * air_c;
            *self = Ice::default();
            return jam.then_some(h);
        }
        None
    }
}

/// Static properties of a unit for the mass movements.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitTerrain {
    /// Area of the unit's own catchment, km2.
    pub area_km2: f64,
    pub mean_elevation_m: f64,
    /// Long-run mean flow of the reach, m3/s.
    pub mean_flow_m3s: f64,
}

/// The hazards of all units, stepped daily.
#[derive(Clone, Debug)]
pub struct Hazards {
    pub params: HazardParams,
    pub terrain: Vec<UnitTerrain>,
    pub ice: Vec<Ice>,
    /// Snowfall of the last three days and the last seven air temperatures of every unit.
    snow: Vec<[f64; 3]>,
    /// Rain of the last three days of every unit, mm (the oldest first).
    rain: Vec<[f64; 3]>,
    air: Vec<[f64; 7]>,
    days: usize,
    /// A unit whose daily water and air temperature and flow are logged (validation).
    pub probe: Option<usize>,
    /// (year, month, water degrees C, air degrees C, flow m3/s) of every day.
    pub probe_log: Vec<(i32, u32, f64, f64, f64)>,
}

impl Hazards {
    pub fn new(params: HazardParams, terrain: Vec<UnitTerrain>) -> Self {
        let n = terrain.len();
        Self {
            params,
            terrain,
            ice: vec![Ice::default(); n],
            snow: vec![[0.0; 3]; n],
            rain: vec![[0.0; 3]; n],
            air: vec![[f64::NAN; 7]; n],
            days: 0,
            probe: None,
            probe_log: Vec::new(),
        }
    }

    /// One day: `water_c[u]` the water temperature (empty without the quality chain),
    /// `air_c`, `precip_mm`, `flow_m3s` per unit, `month` 1 to 12. Returns the day's triggers.
    pub fn step(
        &mut self,
        year: i32,
        month: u32,
        water_c: &[f64],
        air_c: &[f64],
        precip_mm: &[f64],
        flow_m3s: &[f64],
    ) -> Vec<HazardEvent> {
        let p = &self.params;
        let mut out = Vec::new();
        let slot = self.days % 7;
        self.days += 1;
        // A save from before the rain record starts it empty.
        self.rain.resize(self.terrain.len(), [0.0; 3]);
        for u in 0..self.terrain.len() {
            let air = air_c.get(u).copied().unwrap_or(0.0);
            self.air[u][slot] = air;
            let water = match water_c.get(u) {
                Some(w) if w.is_finite() => *w,
                _ => {
                    let known: Vec<f64> = self.air[u]
                        .iter()
                        .copied()
                        .filter(|x| x.is_finite())
                        .collect();
                    (known.iter().sum::<f64>() / known.len().max(1) as f64).max(0.0)
                }
            };
            let flow = flow_m3s.get(u).copied().unwrap_or(0.0);
            if self.probe == Some(u) {
                self.probe_log.push((year, month, water, air, flow));
            }
            let t = self.terrain[u];
            if let Some(h) = self.ice[u].step(water, air, flow, p)
                && t.mean_flow_m3s >= p.jam_min_flow_m3s
            {
                out.push(HazardEvent {
                    unit: u,
                    kind: HazardKind::IceJam,
                    magnitude: h,
                });
            }
            let rain = precip_mm.get(u).copied().unwrap_or(0.0);
            let snow = if air < p.snow_below_c { rain } else { 0.0 };
            let s = &mut self.snow[u];
            s.rotate_left(1);
            s[2] = snow;
            let three: f64 = s.iter().sum();
            if snow > 0.0
                && three >= p.avalanche_snow_3d_mm
                && t.mean_elevation_m >= p.avalanche_min_elevation_m
            {
                out.push(HazardEvent {
                    unit: u,
                    kind: HazardKind::Avalanche,
                    magnitude: three,
                });
                // One avalanche cycle per snowfall: the sum starts again.
                *s = [0.0; 3];
            }
            let r = &mut self.rain[u];
            r.rotate_left(1);
            r[2] = if snow == 0.0 { rain } else { 0.0 };
            if snow == 0.0
                && rain > 0.0
                && p.debris_months.contains(&month)
                && t.mean_elevation_m >= p.debris_min_elevation_m
                && let Some(mm) = debris_rain(r, t.area_km2, p)
            {
                out.push(HazardEvent {
                    unit: u,
                    kind: HazardKind::DebrisFlow,
                    magnitude: mm,
                });
            }
        }
        out
    }
}

/// The rain of the last one, two or three days (`days`, the oldest first) that crosses the
/// debris-flow threshold of a unit of `area_km2`, mm; `None` below it.
pub fn debris_rain(days: &[f64; 3], area_km2: f64, p: &HazardParams) -> Option<f64> {
    let a = p.debris_intensity_mm_h
        * (area_km2.max(1.0) / p.debris_reference_km2).powf(-p.debris_area_exponent);
    let mut sum = 0.0;
    let mut hit = None;
    for (k, mm) in days.iter().rev().enumerate() {
        sum += mm;
        let hours = 24.0 * (k + 1) as f64;
        if sum / hours >= a * hours.powf(-p.debris_duration_exponent) {
            hit = Some(sum);
        }
    }
    hit
}

crate::snapshot! { Hazards {
    saved {
        ice: Vec<Ice>,
        snow: Vec<[f64; 3]>,
        #[serde(default)] rain: Vec<[f64; 3]>,
        air: Vec<[f64; 7]>,
        days: usize,
    }
    fixed { params, terrain }
    runtime { probe, probe_log }
} }

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> HazardParams {
        HazardParams::from_toml(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../regions/common/hazards.toml"
        )))
        .unwrap()
    }

    #[test]
    fn ice_grows_with_the_square_root_of_the_frost_and_jams_on_a_rising_thaw() {
        let p = params();
        let mut ice = Ice::default();
        let mut days = 0;
        while !ice.covered {
            assert_eq!(ice.step(0.0, -10.0, 100.0, &p), None);
            days += 1;
            assert!(days < 1000);
        }
        // The cover needs the cold days and the freezing degree days of `freeze_fdd`.
        assert!(days >= p.freeze_days as usize && 10.0 * days as f64 >= p.freeze_fdd);
        // 30 days at -10 degrees C: 300 degree days.
        for _ in 0..30 {
            ice.step(0.0, -10.0, 100.0, &p);
        }
        assert!((ice.thickness_cm - p.stefan_cm * 300f64.sqrt()).abs() < 1e-9);
        // A thaw with the flow doubled breaks it up as a jam.
        let jam = ice.step(1.0, 3.0, p.jam_flow_ratio * 100.0 + 1.0, &p);
        assert!(jam.is_some_and(|h| h >= p.jam_min_cm));
        assert!(!ice.covered);
        // A thaw without a flood melts it in place.
        let mut quiet = Ice::default();
        for _ in 0..200 {
            quiet.step(0.0, -10.0, 100.0, &p);
        }
        let mut jams = 0;
        for _ in 0..2000 {
            jams += quiet.step(3.0, 2.0, 100.0, &p).is_some() as usize;
        }
        assert_eq!(jams, 0);
        assert!(!quiet.covered);
        // Warm water never freezes.
        let mut warm = Ice::default();
        for _ in 0..50 {
            warm.step(4.0, -15.0, 100.0, &p);
        }
        assert!(!warm.covered);
    }

    #[test]
    fn mass_movements_need_their_terrain_and_season() {
        let p = params();
        let steep = UnitTerrain {
            area_km2: p.debris_reference_km2,
            mean_elevation_m: p.avalanche_min_elevation_m + 300.0,
            mean_flow_m3s: 5.0,
        };
        let flat = UnitTerrain {
            area_km2: p.debris_reference_km2,
            mean_elevation_m: 300.0,
            mean_flow_m3s: 500.0,
        };
        let mut h = Hazards::new(p.clone(), vec![steep, flat]);
        // One day above the threshold: a 24^(1 - b) mm.
        let rain = p.debris_intensity_mm_h * 24f64.powf(1.0 - p.debris_duration_exponent) + 1.0;
        let e = h.step(2000, 7, &[], &[15.0, 15.0], &[rain, rain], &[1.0, 1.0]);
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].unit, e[0].kind), (0, HazardKind::DebrisFlow));
        // Outside the season no debris flow.
        assert!(
            h.step(2000, 1, &[], &[15.0, 15.0], &[rain, rain], &[1.0, 1.0])
                .is_empty()
        );
        // Three days of steady rain trigger where none of them alone would.
        let three =
            p.debris_intensity_mm_h * 72f64.powf(1.0 - p.debris_duration_exponent) / 3.0 + 1.0;
        let mut h = Hazards::new(p.clone(), vec![steep, flat]);
        let count: usize = (0..3)
            .map(|_| {
                h.step(2000, 8, &[], &[15.0, 15.0], &[three, three], &[1.0, 1.0])
                    .len()
            })
            .sum();
        assert!(three < rain && count == 1);
        // A smaller unit holds fewer torrents: the same rain stays below its threshold.
        let small = UnitTerrain {
            area_km2: p.debris_reference_km2 / 100.0,
            ..steep
        };
        assert!(debris_rain(&[0.0, 0.0, rain], small.area_km2, &p).is_none());
        // Three days of heavy snow: an avalanche on the high unit only.
        let snow = p.avalanche_snow_3d_mm / 3.0 + 1.0;
        let mut kinds = Vec::new();
        for _ in 0..3 {
            kinds.extend(h.step(2000, 2, &[], &[-5.0, -5.0], &[snow, snow], &[1.0, 1.0]));
        }
        assert_eq!(kinds.len(), 1);
        assert_eq!((kinds[0].unit, kinds[0].kind), (0, HazardKind::Avalanche));
    }
}
