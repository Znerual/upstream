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
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DailyWeather {
    pub precipitation_mm: f64,
    pub t_min_c: f64,
    pub t_max_c: f64,
    pub vapour_pressure_kpa: f64,
    pub solar_radiation_mj: f64,
    pub wind_2m_ms: f64,
    pub pressure_kpa: f64,
}

/// Precipitation of days that start at hour `start` (UTC) of every UTC day of `hourly`
/// (`hours x HOURLY_VARIABLES`, first hour at 00 UTC), mm, and the part of it from hour `cut`
/// (UTC) on, the hours that belong to the next calendar day of the day's own time zone: for a day of
/// 07:00 to 07:00 CET, `start` 6 and `cut` 23. Days whose hours run past the record are dry.
pub fn split_rain_days(hourly: &[f32], start: usize, cut: usize) -> Vec<(f32, f32)> {
    let hours = hourly.len() / HOURLY_VARIABLES;
    let p = |h: usize| {
        if h < hours {
            f64::from(hourly[h * HOURLY_VARIABLES + 2]).max(0.0) * 1000.0
        } else {
            0.0
        }
    };
    (0..hours / 24)
        .map(|d| {
            let (a, b) = (d * 24 + start, d * 24 + 24 + start);
            let whole: f64 = (a..b).map(p).sum();
            let late: f64 = (d * 24 + cut.max(start)..b).map(p).sum();
            (whole as f32, late as f32)
        })
        .collect()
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

/// A place with a mean temperature: position in km and elevation in m.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub centre_km: (f64, f64),
    pub elevation_m: f64,
}

/// Temperature gradient where the sites around do not give one, K per m (standard atmosphere).
pub const STANDARD_GRADIENT_K_M: f64 = -0.0065;

/// Radius within which sites count for [`elevation_gradient`], km; fewest sites; smallest standard
/// deviation of their elevation, m. The radius was compared with 100 km on units cut in two
/// (docs/validation, 2026-12-26-11); the other two are estimates.
const GRADIENT_RADIUS_KM: f64 = 75.0;
const GRADIENT_SITES: usize = 8;
const GRADIENT_RELIEF_M: f64 = 50.0;

/// Change of the mean temperature with elevation around `at_km`, K per m: least squares on elevation and
/// position over the sites within 75 km, so that a gradient from west to east is not taken for one with height.
/// [`STANDARD_GRADIENT_K_M`] with fewer than 8 sites or without relief.
pub fn elevation_gradient(sites: &[Site], temperature_c: &[f64], at_km: (f64, f64)) -> f64 {
    let near: Vec<[f64; 4]> = sites
        .iter()
        .zip(temperature_c)
        .map(|(s, &t)| {
            let (x, y) = (s.centre_km.0 - at_km.0, s.centre_km.1 - at_km.1);
            [x, y, s.elevation_m, t]
        })
        .filter(|v| v[0].hypot(v[1]) <= GRADIENT_RADIUS_KM && v[3].is_finite())
        .collect();
    if near.len() < GRADIENT_SITES {
        return STANDARD_GRADIENT_K_M;
    }
    let n = near.len() as f64;
    let mean: [f64; 4] = std::array::from_fn(|j| near.iter().map(|v| v[j]).sum::<f64>() / n);
    let cov = |a: usize, b: usize| {
        let product = |v: &[f64; 4]| (v[a] - mean[a]) * (v[b] - mean[b]);
        near.iter().map(product).sum::<f64>() / n
    };
    // Elevation less its part linear in the position, then the temperature on what is left.
    let det = cov(0, 0) * cov(1, 1) - cov(0, 1).powi(2);
    let (a, b) = if det > 1e-6 * cov(0, 0) * cov(1, 1) {
        (
            (cov(0, 2) * cov(1, 1) - cov(1, 2) * cov(0, 1)) / det,
            (cov(1, 2) * cov(0, 0) - cov(0, 2) * cov(0, 1)) / det,
        )
    } else {
        (0.0, 0.0)
    };
    let relief = cov(2, 2) - a * cov(0, 2) - b * cov(1, 2);
    if relief < GRADIENT_RELIEF_M.powi(2) {
        return STANDARD_GRADIENT_K_M;
    }
    (cov(2, 3) - a * cov(0, 3) - b * cov(1, 3)) / relief
}

/// Elevation of a mean surface pressure, m: hypsometric equation with the mean temperature of the air at the
/// surface, the standard gradient below it and 1015 hPa at sea level (mean of central Europe, estimate). It serves
/// differences between places, in which the pressure at sea level nearly cancels.
pub fn elevation_from_pressure(pressure_kpa: f64, mean_temperature_c: f64) -> f64 {
    let g = -STANDARD_GRADIENT_K_M;
    let exponent = g * 287.05 / 9.80665;
    (mean_temperature_c + 273.15) / g * ((101.5 / pressure_kpa).powf(exponent) - 1.0)
}

/// Daily unit means of one border unit in two gridded datasets over the days both have (the
/// `second` dataset is matched to the `first`), with the unit's centroid in km.
#[derive(Clone, Debug, Default)]
pub struct BorderSeries {
    pub centre_km: (f64, f64),
    pub second: Vec<DailyWeather>,
    pub first: Vec<DailyWeather>,
    /// Month (1-12) of every day.
    pub month: Vec<u8>,
}

/// Matching of a second gridded dataset to the first across a national border, where the two never
/// cover the same cells (HYRAS-DE ends where SPARTACUS begins): a unit that straddles the border
/// has a mean over each dataset's cells, and on the days both exist the two differ by the
/// datasets' different station networks, interpolation and undercatch treatment as well as by the
/// climate of the two halves. For every target (centroid in km) the monthly linear scaling of the
/// second dataset to the first ([`LinearScaling::fit`]: precipitation sums as a ratio, temperature
/// means as a shift, the method of the reanalysis scaling) is fitted on the pooled days of the
/// border units within `radius_km`, else of the nearest one; pooling over a stretch of border
/// averages out the climate gradient across single units. `None` without border units.
pub fn border_scaling(
    targets_km: &[(f64, f64)],
    border: &[BorderSeries],
    radius_km: f64,
) -> Vec<Option<LinearScaling>> {
    let distance = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    targets_km
        .iter()
        .map(|&t| {
            let mut near: Vec<&BorderSeries> = border
                .iter()
                .filter(|b| distance(b.centre_km, t) <= radius_km)
                .collect();
            if near.is_empty() {
                near.extend(
                    border.iter().min_by(|a, b| {
                        distance(a.centre_km, t).total_cmp(&distance(b.centre_km, t))
                    }),
                );
            }
            if near.is_empty() {
                return None;
            }
            let (mut second, mut first, mut month) = (Vec::new(), Vec::new(), Vec::new());
            for b in near {
                second.extend_from_slice(&b.second);
                first.extend_from_slice(&b.first);
                month.extend_from_slice(&b.month);
            }
            Some(LinearScaling::fit(&second, &first, &month))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain gradient of 5 K per km, with 2 K more in the west: the position must not leak into the gradient, and
    /// without relief or with few sites the standard one is taken.
    #[test]
    fn gradient_of_the_sites_around() {
        let site = |i: usize| Site {
            centre_km: ((i % 5) as f64 * 10.0, (i / 5) as f64 * 10.0),
            elevation_m: 400.0 + (i % 5) as f64 * 150.0 + (i * 7 % 11) as f64 * 60.0,
        };
        let sites: Vec<Site> = (0..20).map(site).collect();
        let t: Vec<f64> = sites
            .iter()
            .map(|s| 15.0 - 0.005 * s.elevation_m - 0.05 * s.centre_km.0)
            .collect();
        assert!((elevation_gradient(&sites, &t, (20.0, 20.0)) + 0.005).abs() < 1e-9);
        assert_eq!(
            elevation_gradient(&sites[..7], &t[..7], (20.0, 20.0)),
            STANDARD_GRADIENT_K_M
        );
        assert_eq!(
            elevation_gradient(&sites, &t, (500.0, 0.0)),
            STANDARD_GRADIENT_K_M
        );
        let flat: Vec<Site> = sites
            .iter()
            .map(|s| Site {
                elevation_m: 300.0 + s.elevation_m * 0.01,
                ..*s
            })
            .collect();
        assert_eq!(
            elevation_gradient(&flat, &t, (20.0, 20.0)),
            STANDARD_GRADIENT_K_M
        );
    }

    #[test]
    fn elevation_of_a_mean_pressure() {
        // Standard atmosphere: 1000 m at 89.87 kPa and 8.5 C, with 101.325 kPa at sea level; 14 m more from 101.5.
        let z = elevation_from_pressure(89.87, 8.5);
        assert!((z - 1014.0).abs() < 5.0, "{z}");
    }

    /// A day of 07:00 to 07:00 CET (06 to 06 UTC) and the part after midnight CET (from 23 UTC).
    #[test]
    fn rain_days_split_at_the_hour_of_the_day_start() {
        let mut hourly = vec![0f32; 72 * HOURLY_VARIABLES];
        // 1 mm (0.001 m) in each hour 10 to 33 UTC: 14 mm on day 0 before 06 UTC of day 1 ...
        for h in 10..34 {
            hourly[h * HOURLY_VARIABLES + 2] = 0.001;
        }
        let days = split_rain_days(&hourly, 6, 23);
        assert_eq!(days.len(), 3);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // Day 0: hours 6..30 -> 10..30 wet = 20 mm, of which hours 23..30 = 7 mm after midnight CET.
        assert!(
            close(days[0].0, 20.0) && close(days[0].1, 7.0),
            "{:?}",
            days[0]
        );
        // Day 1: hours 30..54 -> 30..34 wet = 4 mm, none after 47 UTC.
        assert!(
            close(days[1].0, 4.0) && close(days[1].1, 0.0),
            "{:?}",
            days[1]
        );
        // Day 2 runs past the record: its missing hours are dry.
        assert!(close(days[2].0, 0.0));
    }

    /// The second dataset 25 % wetter and 0.5 C warmer than the first along the border: the
    /// scaling brings it back; a target out of range takes its nearest border unit.
    #[test]
    fn border_scaling_matches_the_second_dataset_to_the_first() {
        let unit = |centre_km: (f64, f64), wet: f64| {
            let first: Vec<DailyWeather> = (0..730)
                .map(|d| DailyWeather {
                    precipitation_mm: (d % 7) as f64,
                    t_min_c: -2.0 + (d % 11) as f64,
                    t_max_c: 6.0 + (d % 13) as f64,
                    ..Default::default()
                })
                .collect();
            let second = first
                .iter()
                .map(|w| DailyWeather {
                    precipitation_mm: w.precipitation_mm * wet,
                    t_min_c: w.t_min_c + 0.5,
                    t_max_c: w.t_max_c + 0.5,
                    ..Default::default()
                })
                .collect();
            BorderSeries {
                centre_km,
                second,
                first,
                month: (0..730).map(|d| (d / 31 % 12 + 1) as u8).collect(),
            }
        };
        let border = [
            unit((0.0, 0.0), 1.25),
            unit((20.0, 0.0), 1.25),
            unit((500.0, 0.0), 2.0),
        ];
        let s = border_scaling(&[(10.0, 5.0), (480.0, 0.0), (900.0, 0.0)], &border, 50.0);
        let near = s[0].as_ref().unwrap();
        assert!(
            near.precipitation_factor
                .iter()
                .all(|f| (f - 0.8).abs() < 1e-9)
        );
        assert!(near.t_min_shift.iter().all(|t| (t + 0.5).abs() < 1e-9));
        assert!(near.t_max_shift.iter().all(|t| (t + 0.5).abs() < 1e-9));
        let far = s[2].as_ref().unwrap();
        assert!(
            far.precipitation_factor
                .iter()
                .all(|f| (f - 0.5).abs() < 1e-9)
        );
        assert!(border_scaling(&[(0.0, 0.0)], &[], 50.0)[0].is_none());
        let day = DailyWeather {
            precipitation_mm: 10.0,
            ..Default::default()
        };
        assert!((near.apply(&day, 3).precipitation_mm - 8.0).abs() < 1e-9);
    }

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
