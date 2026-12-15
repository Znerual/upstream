//! Constituent loads entering a reach or lake.
//!
//! Units: masses in g per day (faecal coliforms in CFU per day), areas in ha, flows in
//! mm/day. The structure (population times per-capita emission times one minus treatment
//! removal, plus diffuse agricultural load, plus conservative loads) follows WorldQual and
//! DynQual (Voss et al. 2012 SCENES/WorldQual; Jones et al. 2023, GMD 16, 4481).

use std::ops::{Add, AddAssign, Mul};

/// Daily loads of the river constituents.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Loads {
    /// Biochemical oxygen demand, g/day.
    pub bod_g: f64,
    /// Faecal coliforms, CFU/day.
    pub fc_cfu: f64,
    /// Total dissolved solids (conservative; includes chloride from road salt), g/day.
    pub tds_g: f64,
    /// Total nitrogen, g N/day.
    pub n_g: f64,
    /// Total phosphorus, g P/day.
    pub p_g: f64,
}

impl Loads {
    /// Sum of all components is not meaningful (different units); this helper tests for
    /// finite non-negative values.
    pub fn is_valid(&self) -> bool {
        [self.bod_g, self.fc_cfu, self.tds_g, self.n_g, self.p_g]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.0)
    }
}

impl Add for Loads {
    type Output = Loads;
    fn add(self, o: Loads) -> Loads {
        Loads {
            bod_g: self.bod_g + o.bod_g,
            fc_cfu: self.fc_cfu + o.fc_cfu,
            tds_g: self.tds_g + o.tds_g,
            n_g: self.n_g + o.n_g,
            p_g: self.p_g + o.p_g,
        }
    }
}

impl AddAssign for Loads {
    fn add_assign(&mut self, o: Loads) {
        *self = *self + o;
    }
}

impl Mul<f64> for Loads {
    type Output = Loads;
    fn mul(self, s: f64) -> Loads {
        Loads {
            bod_g: self.bod_g * s,
            fc_cfu: self.fc_cfu * s,
            tds_g: self.tds_g * s,
            n_g: self.n_g * s,
            p_g: self.p_g * s,
        }
    }
}

/// Per-capita emission to sewage or the environment, per person per day.
///
/// Defaults and sources (see `docs/verification.md`):
/// - BOD5 60 g: definition of the population equivalent in Council Directive 91/271/EEC,
///   Art. 2(6), and the DynQual table S1 row of 60 g (Jones et al. 2023, supplement; the
///   rows range from 37 to 65 g by region, after UNEP 2016 and Williams et al. 2012).
/// - Faecal coliforms 1.3e10 CFU: the same DynQual table S1 row (all rows lie between 4.7e9
///   and 1.9e10 CFU per person and day, after UNEP 2016 and Reder et al. 2015). Replaced the
///   earlier unverified 2e9.
/// - Total N 11 g (Kjeldahl N, as total N without nitrate) and total P 1.8 g: the German
///   standard values per population equivalent, ATV-DVWK-A 131 (2000), table 1, confirmed
///   for N through a university course sheet quoting that table (BOD5 60, COD 120, TKN 11)
///   and for P only through a secondary encyclopedia entry; an Austrian source gives 8.8 g
///   N and 1.5 g P per EW60. The standard itself was not opened. Round 2: the NRW state
///   agency LANUV (Lagebericht Einleiterueberwachung) uses 11 g N and 1.75 g P per inhabitant
///   and day in its plant calculations. Cross-check from the BMLUK UWWTD Lagebericht 2026
///   (reference year 2024; plants above 50 EW): influent load back-calculated from the
///   removed shares, 9,550 t N left after 81 % removal and 690 t P after 91 %, over the
///   14.7 million EW of actual load of the plants of at least 2,000 EW, gives about 9.4 g N
///   and 1.4 g P per EW and day (also about 112 g COD against the EW120 convention); these
///   are per population equivalent, including industry and tourism, not per resident, so
///   they bracket 11 and 1.8 from below and leave them unchanged.
/// - TDS 0 by default (DynQual uses 100 g per person and day in every region).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Emission {
    pub bod_g: f64,
    pub fc_cfu: f64,
    pub tds_g: f64,
    pub n_g: f64,
    pub p_g: f64,
}

impl Default for Emission {
    fn default() -> Self {
        Self {
            bod_g: 60.0,
            fc_cfu: 1.3e10,
            tds_g: 0.0,
            n_g: 11.0,
            p_g: 1.8,
        }
    }
}

/// Removal of a wastewater treatment level. BOD, N, P and TDS as fractions in 0..1,
/// faecal coliforms as log10 reduction.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Removal {
    pub bod: f64,
    pub fc_log10: f64,
    pub tds: f64,
    pub n: f64,
    pub p: f64,
}

impl Removal {
    /// No treatment (direct discharge).
    pub fn none() -> Self {
        Self {
            bod: 0.0,
            fc_log10: 0.0,
            tds: 0.0,
            n: 0.0,
            p: 0.0,
        }
    }

    /// Primary treatment. Typical textbook efficiencies (Metcalf and Eddy 2014, ch. 5;
    /// not verified against the primary text, the book was not reachable): BOD 30 %, N 10 %,
    /// P 10 %, 0.3 log FC.
    pub fn primary() -> Self {
        Self {
            bod: 0.30,
            fc_log10: 0.3,
            tds: 0.0,
            n: 0.10,
            p: 0.10,
        }
    }

    /// Secondary (activated sludge): BOD 90 %, N 30 %, P 25 %, 1.5 log FC (typical ranges,
    /// Metcalf and Eddy 2014; not verified).
    pub fn secondary() -> Self {
        Self {
            bod: 0.90,
            fc_log10: 1.5,
            tds: 0.0,
            n: 0.30,
            p: 0.25,
        }
    }

    /// Tertiary with nutrient removal and disinfection: BOD 95 %, N 70 %, P 90 %, 3 log FC
    /// (typical ranges). Round 2 anchors: Council Directive 91/271/EEC Annex I requires at least
    /// 70 to 90 % BOD5 and 75 % COD reduction (table 1) and, in sensitive areas, 80 % P and
    /// 70 to 80 % N (table 2; legislation.gov.uk consolidated text, 2014-01-01); the Austrian
    /// plants above 50 EW removed on average 99 % BOD5, 95 % COD, 81 % N and 91 % P in 2024
    /// (BMLUK UWWTD Lagebericht 2026, section 6.3; the BMLUK page gives the same four
    /// numbers). These defaults sit at or below the Austrian means (N 70 against 81 %), so
    /// a region that wants its measured means sets them in its own table; log FC is not
    /// covered by either source.
    pub fn tertiary() -> Self {
        Self {
            bod: 0.95,
            fc_log10: 3.0,
            tds: 0.0,
            n: 0.70,
            p: 0.90,
        }
    }
}

/// Load of `people` persons after treatment: population times per-capita emission times
/// (1 - removal). Inputs: `people` (persons), `emission`, `removal`.
pub fn domestic_load(people: f64, emission: &Emission, removal: &Removal) -> Loads {
    let p = people.max(0.0);
    let keep = |r: f64| (1.0 - r.clamp(0.0, 1.0)).max(0.0);
    Loads {
        bod_g: p * emission.bod_g * keep(removal.bod),
        fc_cfu: p * emission.fc_cfu * 10f64.powf(-removal.fc_log10.max(0.0)),
        tds_g: p * emission.tds_g * keep(removal.tds),
        n_g: p * emission.n_g * keep(removal.n),
        p_g: p * emission.p_g * keep(removal.p),
    }
}

/// Diffuse agricultural load of nitrogen or phosphorus, g/day.
///
/// `surplus_kg_ha_yr` is the soil surplus (inputs minus crop removal), `area_ha` the
/// agricultural area, `delivery` the long-term fraction of the surplus that reaches the
/// stream (0..1; the rest is retained, denitrified or leached to groundwater),
/// `runoff_mm_day` the day's runoff and `mean_runoff_mm_day` the long-term mean runoff of
/// the unit. The delivered load is scaled with runoff / mean runoff, clamped to
/// `0..=max_scale`, so that the annual load is close to surplus times delivery while
/// floods carry more (export proportional to runoff, as in the runoff-driven nutrient
/// export of Global NEWS, Seitzinger et al. 2005, GBC 19, GB4S01, and SPARROW, Smith et
/// al. 1997, WRR 33, 2781).
pub fn diffuse_agri_load(
    surplus_kg_ha_yr: f64,
    area_ha: f64,
    delivery: f64,
    runoff_mm_day: f64,
    mean_runoff_mm_day: f64,
    max_scale: f64,
) -> f64 {
    let scale = if mean_runoff_mm_day > 0.0 {
        (runoff_mm_day.max(0.0) / mean_runoff_mm_day).clamp(0.0, max_scale.max(0.0))
    } else {
        0.0
    };
    surplus_kg_ha_yr.max(0.0) * 1000.0 / 365.0 * area_ha.max(0.0) * delivery.clamp(0.0, 1.0) * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domestic_scales_with_removal() {
        let e = Emission::default();
        let raw = domestic_load(1000.0, &e, &Removal::none());
        assert!((raw.bod_g - 60_000.0).abs() < 1e-6);
        let sec = domestic_load(1000.0, &e, &Removal::secondary());
        assert!((sec.bod_g - 6_000.0).abs() < 1e-6);
        assert!((sec.fc_cfu - raw.fc_cfu * 10f64.powf(-1.5)).abs() / raw.fc_cfu < 1e-12);
        assert!(sec.is_valid());
    }

    #[test]
    fn diffuse_mean_equals_surplus_times_delivery() {
        // Constant runoff equal to the mean: yearly load = surplus * area * delivery.
        let daily = diffuse_agri_load(40.0, 100.0, 0.2, 1.0, 1.0, 5.0);
        assert!((daily * 365.0 - 40.0 * 1000.0 * 100.0 * 0.2).abs() < 1e-6);
        // Twice the runoff gives twice the load, zero runoff none.
        assert!((diffuse_agri_load(40.0, 100.0, 0.2, 2.0, 1.0, 5.0) - 2.0 * daily).abs() < 1e-9);
        assert_eq!(diffuse_agri_load(40.0, 100.0, 0.2, 0.0, 1.0, 5.0), 0.0);
    }
}
