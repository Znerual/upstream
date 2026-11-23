//! Daily weather from reanalysis hours, and monthly linear scaling to a reference dataset.
//!
//! - [`daily_from_hourly`] turns hourly ERA5-Land values (native units) into daily weather:
//!   minimum and maximum temperature, precipitation sum, mean actual vapour pressure from
//!   the dewpoint (FAO-56, eq. 14, averaged over the hours), solar radiation sum, mean
//!   10 m wind speed converted to 2 m (FAO-56, eq. 47) and mean surface pressure. Days are
//!   UTC calendar days.
//! - [`LinearScaling`] corrects a model series towards a reference per calendar month:
//!   multiplicative for precipitation, additive for temperature (linear scaling, Teutschbein
//!   and Seibert 2012, Journal of Hydrology 456-457, 12-29).

use crate::pet::{saturation_vapour_pressure, wind_at_2m};

/// Number of hourly variables and their order in the raw node files:
/// t2m [K], d2m [K], tp [m], ssrd [J m-2], u10 [m/s], v10 [m/s], sp [Pa].
pub const HOURLY_VARIABLES: usize = 7;

/// Daily weather of one place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DailyWeather {
    pub precipitation_mm: f64,
    pub t_min_c: f64,
    pub t_max_c: f64,
    pub vapour_pressure_kpa: f64,
    pub solar_radiation_mj: f64,
    pub wind_2m_ms: f64,
    pub pressure_kpa: f64,
}

/// Aggregates hourly values (`hours x HOURLY_VARIABLES`, first hour at 00 UTC) to days.
/// A trailing incomplete day is dropped.
pub fn daily_from_hourly(hourly: &[f32]) -> Vec<DailyWeather> {
    assert_eq!(
        hourly.len() % HOURLY_VARIABLES,
        0,
        "hourly array has a partial record"
    );
    let hours = hourly.len() / HOURLY_VARIABLES;
    (0..hours / 24)
        .map(|d| {
            let day = &hourly[d * 24 * HOURLY_VARIABLES..(d + 1) * 24 * HOURLY_VARIABLES];
            let var = |h: usize, v: usize| f64::from(day[h * HOURLY_VARIABLES + v]);
            let mut w = DailyWeather {
                t_min_c: f64::INFINITY,
                t_max_c: f64::NEG_INFINITY,
                ..Default::default()
            };
            let (mut ea, mut wind, mut sp) = (0.0, 0.0, 0.0);
            for h in 0..24 {
                let t = var(h, 0) - 273.15;
                w.t_min_c = w.t_min_c.min(t);
                w.t_max_c = w.t_max_c.max(t);
                ea += saturation_vapour_pressure(var(h, 1) - 273.15);
                w.precipitation_mm += var(h, 2).max(0.0) * 1000.0;
                w.solar_radiation_mj += var(h, 3).max(0.0) / 1e6;
                wind += var(h, 4).hypot(var(h, 5));
                sp += var(h, 6) / 1000.0;
            }
            w.vapour_pressure_kpa = ea / 24.0;
            w.wind_2m_ms = wind_at_2m(wind / 24.0, 10.0);
            w.pressure_kpa = sp / 24.0;
            w
        })
        .collect()
}

/// Monthly linear scaling factors for precipitation, minimum and maximum temperature.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearScaling {
    /// Reference over model precipitation sum per month (index 0 = January).
    pub precipitation_factor: [f64; 12],
    /// Reference minus model mean per month, degrees C.
    pub t_min_shift: [f64; 12],
    pub t_max_shift: [f64; 12],
}

impl LinearScaling {
    /// Fits the factors on days where both series exist. `month[i]` (1-12) belongs to day i.
    /// Months without model precipitation get factor 1.
    pub fn fit(model: &[DailyWeather], reference: &[DailyWeather], month: &[u8]) -> Self {
        assert!(
            model.len() == reference.len() && model.len() == month.len(),
            "series lengths differ"
        );
        let mut sums = [[0.0f64; 6]; 12]; // p_model, p_ref, tmin_m, tmin_r, tmax_m, tmax_r
        let mut count = [0usize; 12];
        for ((m, r), &mo) in model.iter().zip(reference).zip(month) {
            let k = usize::from(mo - 1);
            let s = &mut sums[k];
            s[0] += m.precipitation_mm;
            s[1] += r.precipitation_mm;
            s[2] += m.t_min_c;
            s[3] += r.t_min_c;
            s[4] += m.t_max_c;
            s[5] += r.t_max_c;
            count[k] += 1;
        }
        let mut out = Self {
            precipitation_factor: [1.0; 12],
            t_min_shift: [0.0; 12],
            t_max_shift: [0.0; 12],
        };
        for k in 0..12 {
            if count[k] == 0 {
                continue;
            }
            let n = count[k] as f64;
            if sums[k][0] > 0.0 {
                out.precipitation_factor[k] = sums[k][1] / sums[k][0];
            }
            out.t_min_shift[k] = (sums[k][3] - sums[k][2]) / n;
            out.t_max_shift[k] = (sums[k][5] - sums[k][4]) / n;
        }
        out
    }

    /// Applies the scaling to one day of `month` (1-12); other variables are unchanged.
    pub fn apply(&self, day: &DailyWeather, month: u8) -> DailyWeather {
        let k = usize::from(month - 1);
        DailyWeather {
            precipitation_mm: day.precipitation_mm * self.precipitation_factor[k],
            t_min_c: day.t_min_c + self.t_min_shift[k],
            t_max_c: day.t_max_c + self.t_max_shift[k],
            ..*day
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hour(t_k: f32, td_k: f32, tp_m: f32, ssrd: f32, u: f32, v: f32, sp: f32) -> [f32; 7] {
        [t_k, td_k, tp_m, ssrd, u, v, sp]
    }

    #[test]
    fn daily_aggregation_of_hourly_values() {
        let mut hourly = Vec::new();
        for h in 0..48 {
            let t = 273.15 + (h % 24) as f32; // 0 to 23 degrees C
            hourly.extend(hour(t, 273.15, 0.0005, 1e6, 3.0, 4.0, 95_000.0));
        }
        hourly.extend(hour(300.0, 280.0, 0.0, 0.0, 0.0, 0.0, 1.0)); // partial third day
        let days = daily_from_hourly(&hourly);
        assert_eq!(days.len(), 2);
        let d = days[0];
        assert!((d.t_min_c - 0.0).abs() < 1e-4 && (d.t_max_c - 23.0).abs() < 1e-4);
        assert!((d.precipitation_mm - 12.0).abs() < 1e-3);
        assert!((d.solar_radiation_mj - 24.0).abs() < 1e-6);
        assert!((d.vapour_pressure_kpa - 0.6108).abs() < 1e-4);
        assert!((d.wind_2m_ms - wind_at_2m(5.0, 10.0)).abs() < 1e-9);
        assert!((d.pressure_kpa - 95.0).abs() < 1e-9);
    }

    #[test]
    fn scaling_recovers_known_bias_and_leaves_other_variables() {
        let months: Vec<u8> = (0..730).map(|d| (d / 31 % 12 + 1) as u8).collect();
        let reference: Vec<DailyWeather> = (0..730)
            .map(|d| DailyWeather {
                precipitation_mm: (d % 5) as f64,
                t_min_c: (d % 7) as f64,
                t_max_c: 10.0 + (d % 3) as f64,
                ..Default::default()
            })
            .collect();
        let model: Vec<DailyWeather> = reference
            .iter()
            .map(|r| DailyWeather {
                precipitation_mm: r.precipitation_mm * 0.8,
                t_min_c: r.t_min_c - 1.5,
                t_max_c: r.t_max_c + 0.5,
                solar_radiation_mj: 7.0,
                ..*r
            })
            .collect();
        let scaling = LinearScaling::fit(&model, &reference, &months);
        for k in 0..12 {
            assert!((scaling.precipitation_factor[k] - 1.25).abs() < 1e-12);
            assert!((scaling.t_min_shift[k] - 1.5).abs() < 1e-12);
            assert!((scaling.t_max_shift[k] + 0.5).abs() < 1e-12);
        }
        let corrected = scaling.apply(&model[10], months[10]);
        assert!((corrected.precipitation_mm - reference[10].precipitation_mm).abs() < 1e-12);
        assert_eq!(corrected.solar_radiation_mj, 7.0);
    }
}
