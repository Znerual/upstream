//! Land levers of roadmap item 21 (`docs/modules/land-levers.md`): riparian buffer strips, field
//! drainage and peatland rewetting. Pure functions and the parameter table
//! (`regions/common/land_levers.toml`); the effects enter the sediment layer (buffer trapping), the
//! quality chain (nutrient retention, shading, drained nitrate, peat nitrogen) and the basin
//! (drain flow), set by the game per unit.
//!
//! Units: widths in m, areas in ha, shares 0..1, emissions in t CO2 equivalent per year (GWP100),
//! nitrogen in kg N per year, water depths in mm.

/// Removal efficiency of a riparian buffer strip of width `w_m` for one constituent:
/// `E = a (1 - exp(-b w))` (share 0..1), the exponential form fitted to field studies by Zhang,
/// Liu, Zhang, Dahlgren and Eitzel (2010, Journal of Environmental Quality 39, 76-84).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BufferCurve {
    /// Asymptotic removal, share (the paper's percent / 100).
    pub a: f64,
    /// Width coefficient, 1/m.
    pub b: f64,
}

impl BufferCurve {
    pub fn removal(&self, width_m: f64) -> f64 {
        (self.a * (1.0 - (-self.b * width_m.max(0.0)).exp())).clamp(0.0, 1.0)
    }
}

/// Emission factors of organic soils, t CO2 equivalent per ha and year (GWP100 of the IPCC Fifth
/// Assessment Report: CH4 28, N2O 265), and the nitrogen mineralised in drained peat that leaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeatFactors {
    pub drained_grassland_t_co2e: f64,
    pub drained_cropland_t_co2e: f64,
    pub rewetted_t_co2e: f64,
    /// Nitrate leached from drained peat, kg N per ha and year, and after rewetting.
    pub drained_n_kg: f64,
    pub rewetted_n_kg: f64,
}

/// Parameters of the land levers.
#[derive(Clone, Debug, PartialEq)]
pub struct LeverParams {
    pub sediment: BufferCurve,
    pub nitrogen: BufferCurve,
    pub phosphorus: BufferCurve,
    /// Width of the strips the programme pays for, m.
    pub buffer_width_m: f64,
    /// Lowering of the equilibrium water temperature of a reach with all its field banks shaded
    /// by a wooded strip, K.
    pub shade_cooling_k: f64,
    /// Share of the percolation of a drained field that the drains catch.
    pub drain_capture: f64,
    pub peat: PeatFactors,
}

impl Default for LeverParams {
    fn default() -> Self {
        Self {
            sediment: BufferCurve { a: 0.909, b: 0.446 },
            nitrogen: BufferCurve { a: 0.920, b: 0.160 },
            phosphorus: BufferCurve { a: 0.895, b: 0.157 },
            buffer_width_m: 10.0,
            shade_cooling_k: 1.5,
            drain_capture: 0.5,
            peat: PeatFactors {
                drained_grassland_t_co2e: 29.5,
                drained_cropland_t_co2e: 37.7,
                rewetted_t_co2e: 10.8,
                drained_n_kg: 27.0,
                rewetted_n_kg: 1.0,
            },
        }
    }
}

impl LeverParams {
    /// Reads `[buffer]`, `[drainage]` and `[peat]` of the table; missing keys keep their defaults.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut p = Self::default();
        let num = |table: &str, key: &str, slot: &mut f64| -> Result<(), String> {
            let Some(v) = root
                .get(table)
                .and_then(toml::Value::as_table)
                .and_then(|t| t.get(key))
            else {
                return Ok(());
            };
            *slot = v
                .as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or(format!("land levers table: {table}.{key} is not a number"))?;
            Ok(())
        };
        num("buffer", "sediment_a", &mut p.sediment.a)?;
        num("buffer", "sediment_b", &mut p.sediment.b)?;
        num("buffer", "nitrogen_a", &mut p.nitrogen.a)?;
        num("buffer", "nitrogen_b", &mut p.nitrogen.b)?;
        num("buffer", "phosphorus_a", &mut p.phosphorus.a)?;
        num("buffer", "phosphorus_b", &mut p.phosphorus.b)?;
        num("buffer", "width_m", &mut p.buffer_width_m)?;
        num("buffer", "shade_cooling_k", &mut p.shade_cooling_k)?;
        num("drainage", "drain_capture", &mut p.drain_capture)?;
        let f = &mut p.peat;
        num(
            "peat",
            "drained_grassland_t_co2e",
            &mut f.drained_grassland_t_co2e,
        )?;
        num(
            "peat",
            "drained_cropland_t_co2e",
            &mut f.drained_cropland_t_co2e,
        )?;
        num("peat", "rewetted_t_co2e", &mut f.rewetted_t_co2e)?;
        num("peat", "drained_n_kg", &mut f.drained_n_kg)?;
        num("peat", "rewetted_n_kg", &mut f.rewetted_n_kg)?;
        for c in [&p.sediment, &p.nitrogen, &p.phosphorus] {
            if !(0.0..=1.0).contains(&c.a) || c.b < 0.0 {
                return Err("land levers table: buffer curves need a in 0..1 and b >= 0".into());
            }
        }
        if !(0.0..=1.0).contains(&p.drain_capture) {
            return Err("land levers table: drain_capture must lie in 0..1".into());
        }
        Ok(p)
    }

    /// Retention of the strips of one unit: the share of its field banks with a strip times the
    /// removal of the strip width, for sediment, nitrogen and phosphorus.
    pub fn buffer_retention(&self, buffered_share: f64) -> (f64, f64, f64) {
        let s = buffered_share.clamp(0.0, 1.0);
        let w = self.buffer_width_m;
        (
            s * self.sediment.removal(w),
            s * self.nitrogen.removal(w),
            s * self.phosphorus.removal(w),
        )
    }
}

/// Peat soils of one unit and their use, ha.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PeatUnit {
    /// Drained peat under grassland and under cropland, and rewetted peat.
    pub drained_grassland_ha: f64,
    pub drained_cropland_ha: f64,
    pub rewetted_ha: f64,
}

impl PeatUnit {
    /// Emissions of the unit's peat soils, t CO2e per year.
    pub fn emissions_t_co2e(&self, f: &PeatFactors) -> f64 {
        self.drained_grassland_ha * f.drained_grassland_t_co2e
            + self.drained_cropland_ha * f.drained_cropland_t_co2e
            + self.rewetted_ha * f.rewetted_t_co2e
    }

    /// Nitrate leached from the unit's peat soils, kg N per year.
    pub fn nitrogen_kg(&self, f: &PeatFactors) -> f64 {
        (self.drained_grassland_ha + self.drained_cropland_ha) * f.drained_n_kg
            + self.rewetted_ha * f.rewetted_n_kg
    }

    /// The unit's peat when `rewetted_ha` of it are rewetted, taken from the drained land in
    /// proportion to grassland and cropland.
    pub fn rewet(peat_ha: f64, crop_share: f64, rewetted_ha: f64) -> Self {
        let r = rewetted_ha.clamp(0.0, peat_ha.max(0.0));
        let drained = peat_ha.max(0.0) - r;
        let c = crop_share.clamp(0.0, 1.0);
        Self {
            drained_grassland_ha: drained * (1.0 - c),
            drained_cropland_ha: drained * c,
            rewetted_ha: r,
        }
    }
}

/// Water the drains of a unit take from its percolation on a day, mm over the unit:
/// `percolation x drained share x capture`.
pub fn drain_flow_mm(percolation_mm: f64, drained_share: f64, capture: f64) -> f64 {
    percolation_mm.max(0.0) * drained_share.clamp(0.0, 1.0) * capture.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_removal_follows_the_exponential_width_curve() {
        let p = LeverParams::default();
        assert_eq!(p.sediment.removal(0.0), 0.0);
        // Zhang et al. 2010, table 2: sediment 90.9 (1 - exp(-0.446 w)) percent.
        let w5 = p.sediment.removal(5.0);
        assert!((w5 - 0.909 * (1.0 - (-2.23f64).exp())).abs() < 1e-12);
        assert!(p.sediment.removal(30.0) > w5 && p.sediment.removal(1000.0) <= 0.909 + 1e-12);
        // 30 m remove more than 85 percent of each (the paper's abstract).
        for c in [p.sediment, p.nitrogen, p.phosphorus] {
            assert!(c.removal(30.0) > 0.85);
        }
        // Narrow strips hold sediment before nitrogen (Zhang et al. 2010: N needs wider strips).
        assert!(p.sediment.removal(5.0) > p.nitrogen.removal(5.0));
        let (s, n, ph) = p.buffer_retention(0.5);
        assert!((s - 0.5 * p.sediment.removal(10.0)).abs() < 1e-12);
        assert!(n < s && ph > 0.0);
    }

    #[test]
    fn rewetting_lowers_peat_emissions_and_nitrogen() {
        let f = LeverParams::default().peat;
        let drained = PeatUnit::rewet(100.0, 0.3, 0.0);
        assert!((drained.drained_cropland_ha - 30.0).abs() < 1e-12);
        let wet = PeatUnit::rewet(100.0, 0.3, 100.0);
        assert!(wet.emissions_t_co2e(&f) < drained.emissions_t_co2e(&f));
        assert!(wet.nitrogen_kg(&f) < drained.nitrogen_kg(&f));
        assert!((wet.rewetted_ha - 100.0).abs() < 1e-12);
        // Rewetting more than the peat area rewets all of it.
        assert_eq!(PeatUnit::rewet(50.0, 0.0, 80.0).rewetted_ha, 50.0);
    }

    #[test]
    fn drains_take_their_share_of_the_percolation() {
        assert!((drain_flow_mm(10.0, 0.4, 0.6) - 2.4).abs() < 1e-12);
        assert_eq!(drain_flow_mm(-1.0, 0.4, 0.6), 0.0);
        let p = LeverParams::from_toml("[drainage]\ndrain_capture = 0.5\n[buffer]\nwidth_m = 20\n")
            .unwrap();
        assert_eq!(p.drain_capture, 0.5);
        assert_eq!(p.buffer_width_m, 20.0);
        assert!(LeverParams::from_toml("[drainage]\ndrain_capture = 2\n").is_err());
    }
}
