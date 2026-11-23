//! Demand per unit and day by sector.
//!
//! All functions return the volume that must be delivered at the point of use (m3/day) and
//! the consumptive fraction: the share of the delivered water that leaves the local water
//! cycle (evapotranspiration, product, evaporation from cooling towers). The remainder
//! (1 - consumptive fraction) returns as wastewater, drainage or cooling discharge.
//!
//! Sources of the equations and typical values (verify before turning an example value
//! into a game parameter; see `docs/modules/water-use.md`):
//! - Crop water requirement: Allen, Pereira, Raes, Smith (1998), FAO Irrigation and
//!   Drainage Paper 56, ETc = Kc * ET0 (eq. 58), climate adjustment of Kc (eq. 62), the
//!   piecewise-linear Kc curve (figure 34, chapter 6). Irrigation requirement is ETc minus
//!   effective precipitation, divided by the irrigation efficiency.
//! - Effective precipitation: the monthly USDA Soil Conservation Service formula as
//!   implemented in CROPWAT (Smith 1992, FAO Irrigation and Drainage Paper 46). FAO Paper 33
//!   is "Yield response to water" and does not hold the formula; the FAO Paper 25 (Dastane
//!   1974) SCS method is a table that depends on consumptive use. The two-branch formula
//!   below was confirmed in several secondary sources (agency guides, papers) but the
//!   primary FAO page could not be retrieved: still flagged in `docs/verification.md`.
//! - Domestic demand by service level: Howard and Bartram (2003), WHO/SDE/WSH/03.02,
//!   tables S1 and 6 (no access: often below 5 l/c/d; basic access: average unlikely to
//!   exceed 20; intermediate, one tap on plot: about 50; optimal, multiple taps: 100 and
//!   above, up to 300) and section 3 (7.5 l/c/d for consumption).
//! - Sectoral withdrawal and consumption of the world: Huang et al. (2018), Hydrology and
//!   Earth System Sciences 22, 2117-2133, doi:10.5194/hess-22-2117-2018.
//! - Thermoelectric cooling: Macknick et al. (2012), Environmental Research Letters 7,
//!   045802, per-MWh withdrawal (table 3) and consumption (table 2, non-renewable; table 1,
//!   renewable) medians in US gallons per MWh by cooling technology, for example nuclear:
//!   tower 1101 withdrawn and 672 consumed, once-through 44 350 and 269, pond 7050 and 610;
//!   coal generic: tower 1005 and 687, once-through 36 350 and 250; natural gas combined
//!   cycle: tower 255 and 205, once-through 11 380 and 100. Verified against the paper.
//!   [`Cooling::from_us_gal_per_mwh`] converts them.

use std::f64::consts::PI;

/// Cubic metres per US liquid gallon (exact: 231 cubic inches).
pub const M3_PER_US_GALLON: f64 = 0.003_785_411_784;
/// Litres per cubic metre.
pub const LITRES_PER_M3: f64 = 1000.0;
/// m3 per hectare for a water depth of 1 mm (10 000 m2 * 0.001 m).
pub const M3_PER_HA_MM: f64 = 10.0;

/// Seasonal multiplier 1 + a cos(2 pi (d - d_peak) / 365), floored at 0.
/// `amplitude` is dimensionless (0.2 = summer demand 20 % above the annual mean).
pub fn seasonal_factor(day_of_year: u32, amplitude: f64, peak_day: u32) -> f64 {
    let phase = 2.0 * PI * (f64::from(day_of_year) - f64::from(peak_day)) / 365.0;
    (1.0 + amplitude * phase.cos()).max(0.0)
}

/// Domestic demand of one demand node.
#[derive(Clone, Debug, PartialEq)]
pub struct Household {
    /// Persons served, persons.
    pub population: f64,
    /// Annual mean per-capita delivery at the tap, litres per person per day. Typical
    /// service-level values (Howard and Bartram 2003): about 20 for a source within 1 km,
    /// 50 for one tap in the yard, 100 or more for house connections; national totals from
    /// AQUASTAT include losses and non-household use, so do not use them here.
    pub per_capita_l_day: f64,
    /// Seasonal amplitude of the per-capita demand, dimensionless.
    pub seasonal_amplitude: f64,
    /// Day of year of the demand peak.
    pub peak_day: u32,
    /// Share of the delivered water not returned as wastewater, dimensionless. Garden
    /// watering and evaporation make it larger than zero; Huang et al. (2018) derive
    /// consumption coefficients from Floerke et al. (2013) and USGS estimates; no typical
    /// value is fixed here, it is an input.
    pub consumptive_fraction: f64,
}

impl Household {
    /// Delivered demand on `day_of_year`, m3/day.
    pub fn demand_m3_day(&self, day_of_year: u32) -> f64 {
        self.population.max(0.0)
            * self.per_capita_l_day.max(0.0)
            * seasonal_factor(day_of_year, self.seasonal_amplitude, self.peak_day)
            / LITRES_PER_M3
    }
}

/// Self-supplied or utility-supplied manufacturing and mining water.
#[derive(Clone, Debug, PartialEq)]
pub struct Industry {
    /// Delivered demand, m3/day.
    pub demand_m3_day: f64,
    /// Share of the delivered water consumed, dimensionless.
    pub consumptive_fraction: f64,
}

/// Thermoelectric cooling water of a generation fleet (Macknick et al. 2012).
/// Once-through cooling withdraws a lot and consumes little; recirculating (tower) cooling
/// withdraws about an order of magnitude less and consumes most of what it withdraws.
#[derive(Clone, Debug, PartialEq)]
pub struct Cooling {
    /// Electricity generated per day, MWh/day.
    pub generation_mwh_day: f64,
    /// Withdrawal factor of the cooling technology, m3 per MWh.
    pub withdrawal_m3_mwh: f64,
    /// Consumption factor of the cooling technology, m3 per MWh (at most the withdrawal).
    pub consumption_m3_mwh: f64,
}

impl Cooling {
    /// Builds the cooling term from withdrawal and consumption factors in US gallons per MWh
    /// (the unit of Macknick et al. 2012).
    pub fn from_us_gal_per_mwh(
        generation_mwh_day: f64,
        withdrawal_gal_mwh: f64,
        consumption_gal_mwh: f64,
    ) -> Self {
        Self {
            generation_mwh_day,
            withdrawal_m3_mwh: withdrawal_gal_mwh * M3_PER_US_GALLON,
            consumption_m3_mwh: consumption_gal_mwh * M3_PER_US_GALLON,
        }
    }

    /// Withdrawal, m3/day.
    pub fn demand_m3_day(&self) -> f64 {
        self.generation_mwh_day.max(0.0) * self.withdrawal_m3_mwh.max(0.0)
    }

    /// Consumed share of the withdrawal, dimensionless, in [0, 1].
    pub fn consumptive_fraction(&self) -> f64 {
        if self.withdrawal_m3_mwh <= 0.0 {
            return 0.0;
        }
        (self.consumption_m3_mwh / self.withdrawal_m3_mwh).clamp(0.0, 1.0)
    }
}

/// Livestock drinking water: a herd of one species.
#[derive(Clone, Debug, PartialEq)]
pub struct Herd {
    /// Animals, head.
    pub head: f64,
    /// Drinking water per animal, litres per head per day (varies with species, milk yield
    /// and temperature; extension services give about 4 to 10 for sheep, 68 to 155 for a
    /// dairy cow in milk, 0.09 to 0.22 for poultry; no FAO primary table was retrieved, so
    /// these are ranges, not constants).
    pub litres_per_head_day: f64,
}

/// Total livestock demand of a set of herds, m3/day. Drinking water is almost entirely
/// consumed (consumptive fraction near 1; manure return is neglected).
pub fn livestock_demand_m3_day(herds: &[Herd]) -> f64 {
    herds
        .iter()
        .map(|h| h.head.max(0.0) * h.litres_per_head_day.max(0.0) / LITRES_PER_M3)
        .sum()
}

/// Crop coefficient curve of FAO-56 (single crop coefficient, chapter 6, figure 34).
#[derive(Clone, Debug, PartialEq)]
pub struct CropStages {
    /// Kc during the initial stage, dimensionless.
    pub kc_ini: f64,
    /// Kc during the mid-season, dimensionless (already climate-adjusted if desired,
    /// see [`kc_climate_adjusted`]).
    pub kc_mid: f64,
    /// Kc at the end of the late season, dimensionless.
    pub kc_end: f64,
    /// Length of the initial, development, mid-season and late stages, days.
    pub l_ini: u32,
    pub l_dev: u32,
    pub l_mid: u32,
    pub l_late: u32,
}

impl CropStages {
    /// Total season length, days.
    pub fn season_days(&self) -> u32 {
        self.l_ini + self.l_dev + self.l_mid + self.l_late
    }

    /// Kc on `day` after planting (0 is the planting day); `None` outside the season.
    /// Constant in the initial and mid stages, linear in development and late stages.
    pub fn kc(&self, day: u32) -> Option<f64> {
        let (a, b, c) = (
            self.l_ini,
            self.l_ini + self.l_dev,
            self.l_ini + self.l_dev + self.l_mid,
        );
        if day >= self.season_days() {
            return None;
        }
        let lerp =
            |k0: f64, k1: f64, d: u32, len: u32| k0 + (k1 - k0) * f64::from(d) / f64::from(len);
        Some(if day < a {
            self.kc_ini
        } else if day < b {
            lerp(self.kc_ini, self.kc_mid, day - a, self.l_dev)
        } else if day < c {
            self.kc_mid
        } else {
            lerp(self.kc_mid, self.kc_end, day - c, self.l_late)
        })
    }
}

/// Climate adjustment of a tabulated Kc_mid or Kc_end >= 0.45 (FAO-56 eq. 62):
/// Kc = Kc_tab + [0.04 (u2 - 2) - 0.004 (RHmin - 45)] (h / 3)^0.3.
/// `u2` wind speed at 2 m, m/s (valid 1 to 6); `rh_min` mean daily minimum relative
/// humidity, % (valid 20 to 80); `height_m` mean plant height in that stage, m (valid 0.1 to 10).
pub fn kc_climate_adjusted(kc_tab: f64, u2: f64, rh_min: f64, height_m: f64) -> f64 {
    kc_tab
        + (0.04 * (u2.clamp(1.0, 6.0) - 2.0) - 0.004 * (rh_min.clamp(20.0, 80.0) - 45.0))
            * (height_m.clamp(0.1, 10.0) / 3.0).powf(0.3)
}

/// Effective precipitation from monthly rainfall, mm/month, by the USDA Soil Conservation
/// Service formula (FAO Irrigation and Drainage Paper 33; CROPWAT):
/// Pe = P (125 - 0.2 P) / 125 for P <= 250 mm, and 125 + 0.1 P above.
pub fn effective_precip_usda_monthly(p_month_mm: f64) -> f64 {
    let p = p_month_mm.max(0.0);
    if p <= 250.0 {
        p * (125.0 - 0.2 * p) / 125.0
    } else {
        125.0 + 0.1 * p
    }
}

/// Irrigated crop of one demand node.
#[derive(Clone, Debug, PartialEq)]
pub struct Irrigated {
    /// Irrigated area, ha.
    pub area_ha: f64,
    pub stages: CropStages,
    /// Planting day of year.
    pub planting_day: u32,
    /// Irrigation efficiency, net crop requirement over withdrawn water, dimensionless in
    /// (0, 1]. Surface irrigation is typically 0.4 to 0.6, sprinkler about 0.7, drip about
    /// 0.9 (FAO-56 and FAO Irrigation and Drainage Paper 24); the value is an input.
    pub efficiency: f64,
    /// Share of the conveyance and field losses (gross minus net) that evaporates or is
    /// otherwise lost to the water cycle, dimensionless; the rest drains or percolates
    /// and returns to river or aquifer.
    pub loss_evaporated_fraction: f64,
}

/// Irrigation demand of one day.
#[derive(Clone, Debug, PartialEq)]
pub struct IrrigationDemand {
    /// Net requirement ETc - Pe, mm/day (zero when rain covers the crop need).
    pub net_mm: f64,
    /// Gross requirement net / efficiency, mm/day.
    pub gross_mm: f64,
    /// Water withdrawn for the whole area, m3/day.
    pub withdrawal_m3_day: f64,
    /// Consumed share of the withdrawal: (net + evaporated losses) / gross, in [0, 1].
    pub consumptive_fraction: f64,
}

impl Irrigated {
    /// Demand on `day_of_year` for reference evapotranspiration `et0_mm` (mm/day, for
    /// example from [`crate::pet`]) and effective precipitation `pe_mm` (mm/day).
    /// Outside the growing season the demand is zero. Soil-moisture storage and the dual
    /// crop coefficient are not modelled: the requirement is the daily ETc - Pe balance,
    /// the simplification of FAO-56 chapter 6 for a well-watered crop.
    pub fn demand(&self, day_of_year: u32, et0_mm: f64, pe_mm: f64) -> IrrigationDemand {
        let day = (day_of_year + 365 - self.planting_day % 365) % 365;
        let none = IrrigationDemand {
            net_mm: 0.0,
            gross_mm: 0.0,
            withdrawal_m3_day: 0.0,
            consumptive_fraction: 1.0,
        };
        let Some(kc) = self.stages.kc(day) else {
            return none;
        };
        let etc = kc * et0_mm.max(0.0);
        let net = (etc - pe_mm.max(0.0)).max(0.0);
        if net <= 0.0 || self.area_ha <= 0.0 {
            return none;
        }
        let eff = self.efficiency.clamp(0.01, 1.0);
        let gross = net / eff;
        let consumed = net + self.loss_evaporated_fraction.clamp(0.0, 1.0) * (gross - net);
        IrrigationDemand {
            net_mm: net,
            gross_mm: gross,
            withdrawal_m3_day: gross * self.area_ha * M3_PER_HA_MM,
            consumptive_fraction: (consumed / gross).clamp(0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b} (tol {tol})");
    }

    /// FAO-56 chapter 6, worked example for eq. 62: tomato with tabulated Kc_mid = 1.20,
    /// u2 = 1.1 m/s, RHmin = 30 %, h = 0.75 m gives an adjustment of +0.02 and Kc_mid = 1.22.
    #[test]
    fn fao56_kc_mid_adjustment_example() {
        let kc = kc_climate_adjusted(1.20, 1.1, 30.0, 0.75);
        close(kc, 1.22, 0.005);
        close(kc - 1.20, 0.0158, 0.0005);
    }

    /// Reference conditions (u2 = 2, RHmin = 45) leave the tabulated value unchanged.
    #[test]
    fn kc_adjustment_neutral_at_standard_climate() {
        close(kc_climate_adjusted(1.1, 2.0, 45.0, 2.0), 1.1, 1e-12);
    }

    fn maize() -> CropStages {
        CropStages {
            kc_ini: 0.3,
            kc_mid: 1.2,
            kc_end: 0.35,
            l_ini: 20,
            l_dev: 35,
            l_mid: 40,
            l_late: 30,
        }
    }

    #[test]
    fn kc_curve_is_piecewise_linear() {
        let s = maize();
        close(s.kc(0).unwrap(), 0.3, 1e-12);
        close(s.kc(19).unwrap(), 0.3, 1e-12);
        close(s.kc(20).unwrap(), 0.3, 1e-12);
        close(s.kc(20 + 35 / 2).unwrap(), 0.3 + 0.9 * 17.0 / 35.0, 1e-12);
        close(s.kc(55).unwrap(), 1.2, 1e-12);
        close(s.kc(94).unwrap(), 1.2, 1e-12);
        close(s.kc(95).unwrap(), 1.2, 1e-12);
        close(s.kc(110).unwrap(), 1.2 - 0.85 * 15.0 / 30.0, 1e-12);
        assert!(s.kc(125).is_none());
    }

    #[test]
    fn irrigation_volume_and_efficiency() {
        let crop = Irrigated {
            area_ha: 100.0,
            stages: maize(),
            planting_day: 100,
            efficiency: 0.5,
            loss_evaporated_fraction: 0.2,
        };
        // Mid-season day: Kc 1.2, ET0 5 mm, Pe 1 mm: net 5.0 mm, gross 10 mm.
        let d = crop.demand(100 + 60, 5.0, 1.0);
        close(d.net_mm, 5.0, 1e-12);
        close(d.gross_mm, 10.0, 1e-12);
        // 10 mm on 100 ha = 10 000 m3.
        close(d.withdrawal_m3_day, 10_000.0, 1e-9);
        // consumed = 5 + 0.2 * 5 = 6 mm of 10.
        close(d.consumptive_fraction, 0.6, 1e-12);
        // Rain above ETc: no demand. Outside the season: no demand.
        assert_eq!(crop.demand(160, 5.0, 9.0).withdrawal_m3_day, 0.0);
        assert_eq!(crop.demand(100 + 200, 5.0, 0.0).withdrawal_m3_day, 0.0);
    }

    #[test]
    fn season_wraps_over_new_year() {
        let crop = Irrigated {
            area_ha: 1.0,
            stages: maize(),
            planting_day: 350,
            efficiency: 1.0,
            loss_evaporated_fraction: 0.0,
        };
        assert!(crop.demand(10, 4.0, 0.0).withdrawal_m3_day > 0.0);
    }

    #[test]
    fn usda_effective_precipitation() {
        close(effective_precip_usda_monthly(0.0), 0.0, 1e-12);
        close(effective_precip_usda_monthly(100.0), 84.0, 1e-9);
        // Continuity at 250 mm: 250 * (125 - 50) / 125 = 150 and 125 + 25 = 150.
        close(effective_precip_usda_monthly(250.0), 150.0, 1e-9);
        close(effective_precip_usda_monthly(300.0), 155.0, 1e-9);
    }

    #[test]
    fn household_seasonal_demand() {
        let h = Household {
            population: 10_000.0,
            per_capita_l_day: 100.0,
            seasonal_amplitude: 0.2,
            peak_day: 200,
            consumptive_fraction: 0.15,
        };
        close(h.demand_m3_day(200), 1200.0, 1e-9);
        // Half a year after the peak the factor is 1 - 0.2: 100 L * 10 000 * 0.8.
        close(h.demand_m3_day(200 + 182), 800.0, 0.5);
        assert!(h.demand_m3_day(200) > h.demand_m3_day(17));
    }

    #[test]
    fn cooling_and_livestock() {
        let c = Cooling {
            generation_mwh_day: 1000.0,
            withdrawal_m3_mwh: 100.0,
            consumption_m3_mwh: 2.0,
        };
        close(c.demand_m3_day(), 100_000.0, 1e-9);
        close(c.consumptive_fraction(), 0.02, 1e-12);
        // Macknick et al. (2012) medians, nuclear: once-through 44 350 gal withdrawn and 269
        // gal consumed per MWh, tower 1101 and 672.
        let once = Cooling::from_us_gal_per_mwh(1.0, 44_350.0, 269.0);
        close(once.withdrawal_m3_mwh, 167.88, 0.01);
        close(once.consumption_m3_mwh, 1.018, 0.001);
        close(once.consumptive_fraction(), 269.0 / 44_350.0, 1e-12);
        let tower = Cooling::from_us_gal_per_mwh(1.0, 1101.0, 672.0);
        close(tower.consumptive_fraction(), 672.0 / 1101.0, 1e-12);
        // Once-through withdraws about 40 times more and consumes less than a tower.
        assert!(once.withdrawal_m3_mwh > 30.0 * tower.withdrawal_m3_mwh);
        assert!(once.consumption_m3_mwh < tower.consumption_m3_mwh);
        let herds = [
            Herd {
                head: 1000.0,
                litres_per_head_day: 100.0,
            },
            Herd {
                head: 5000.0,
                litres_per_head_day: 6.0,
            },
        ];
        close(livestock_demand_m3_day(&herds), 130.0, 1e-9);
    }
}
