//! Quick flow of the hourly step by its paths (`docs/modules/subdaily.md`, section 2.4): surface
//! runoff and the outflow of the upper zone leave the land phase as separate fluxes
//! ([`crate::land::Fluxes::surface_runoff`]) and each passes the hours with its own time constant.
//! Every component is a linear reservoir `S' = I - S / K`, solved exactly for an hourly step with
//! the hour's input constant (Chow, Maidment and Mays 1988, Applied Hydrology, section 8.5), so
//! stores of water never become negative:
//!
//! 1. **Surface runoff** (infiltration excess, frozen ground, sealed surfaces) reaches the unit's
//!    outlet through one reservoir with the lag of the overland and channel path, 0.6 times the
//!    time of concentration of Kirpich (1940) ([`crate::subdaily::lag_hours`]). The infiltration
//!    excess falls in the hours whose rain exceeds the unit's effective capacity
//!    ([`excess_hours`]), the rest in the hours of the rain.
//! 2. **Upper-zone quick flow** passes its own store with the calibrated coefficient `k0` first.
//!    The daily model has already delayed it, so the hourly store takes the water that *entered*
//!    the daily store ([`store_input`]), not what left it: routing the daily outflow through
//!    `24 k0` hours once more (the version of 2026-11-25) delays it twice.
//! 3. **Karst**: in the karst share of the unit both feed the conduits (`crate::karst`), an hourly
//!    reservoir with the calibrated conduit coefficient.
//! 4. **Network**: the deviation of every unit's quick flow from its daily mean is passed from
//!    reach to reach with the storage coefficient of the daily routing, `K = L / v`
//!    ([`crate::river`]). The routing is linear, so the deviations add to the daily flows. A water
//!    body passes only the share that bypasses it.
//!
//! Only deviations with a daily mean of zero are added to the daily outflow: the daily totals are
//! those of the daily model at every outlet, and the water balance is untouched.
//!
//! Units: mm over the unit, m3, hours, days.

/// The quick-flow paths of one unit on one day, mm over the unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QuickDay {
    /// Surface runoff without the part that went to storm-water basins, and the infiltration
    /// excess in it.
    pub surface_mm: f64,
    pub excess_mm: f64,
    /// Outflow of the upper zone above its threshold (storage coefficient `k0_days`).
    pub upper_mm: f64,
    pub k0_days: f64,
    /// Share of the day's liquid input that is rain (the rest is melt, even over the day), 0 to 1.
    pub rain_share: f64,
    /// Karst share of the unit, the share of its input that reaches the conduits, and their
    /// storage coefficient.
    pub karst_share: f64,
    pub conduit_fraction: f64,
    pub conduit_k_days: f64,
    /// Share of the unit's runoff that passes its wetland, 0 to 1 (1 without one).
    pub pass: f64,
}

/// Parameters and state of the hourly quick-flow paths of a basin.
#[derive(Clone, Debug, Default)]
pub struct QuickPaths {
    /// Lag of the overland and channel path inside every unit, hours.
    pub surface_lag_h: Vec<f64>,
    /// Upper-zone store of the daily model above its threshold at the end of the last day, mm.
    daily_upper_mm: Vec<f64>,
    /// Hourly stores: upper zone (mm), conduits (mm), overland and channel path (m3).
    upper_mm: Vec<f64>,
    conduit_mm: Vec<f64>,
    surface_m3: Vec<f64>,
    /// Deviation of every reach's storage from the daily model's, m3 (may be negative).
    reach_m3: Vec<f64>,
}

/// One hourly step of a linear reservoir with constant inflow: returns the outflow of the hour and
/// updates the store. `k_h` is the storage coefficient in hours.
pub fn reservoir_hour(store: &mut f64, input: f64, k_h: f64) -> f64 {
    let (decay, gain) = reservoir_factors(k_h);
    reservoir_step(store, input, decay, gain)
}

/// `exp(-1/K)` and `K (1 - exp(-1/K))` of [`reservoir_hour`].
fn reservoir_factors(k_h: f64) -> (f64, f64) {
    let k = k_h.max(1e-3);
    let decay = (-1.0 / k).exp();
    (decay, k * (1.0 - decay))
}

fn reservoir_step(store: &mut f64, input: f64, decay: f64, gain: f64) -> f64 {
    let next = *store * decay + input * gain;
    let out = *store + input - next;
    *store = next;
    out
}

/// Water that entered a daily linear store on a day, from its outflow: the daily response
/// releases `a = 1 - exp(-1/k)` of the store after the input, so the store before the release was
/// `out / a` and the input `out / a - (1 - a) out_before / a_before`. Interflow and percolation
/// taken from the store in between lower the estimate; it is never negative. `left_before` is what
/// the store held after the release of the day before. Returns the input and the new `left`.
pub fn store_input(out: f64, k_days: f64, left_before: f64) -> (f64, f64) {
    let a = 1.0 - (-1.0 / k_days.max(1e-9)).exp();
    let full = out.max(0.0) / a.max(1e-9);
    ((full - left_before).max(0.0), full * (1.0 - a))
}

/// Hours of an infiltration excess `excess` (mm) of a day with the hourly rain `rain` (mm): the
/// rain above one capacity `f` (mm/h) with `sum (rain_h - f)+ = excess`, the effective capacity
/// of the unit's mosaic of surfaces. All of the rain when the excess is as large.
pub fn excess_hours(rain: &[f64; 24], excess: f64) -> [f64; 24] {
    let total: f64 = rain.iter().sum();
    if excess <= 0.0 || total <= 0.0 {
        return [0.0; 24];
    }
    if excess >= total {
        return rain.map(|r| r * excess / total);
    }
    // The n wettest hours exceed f: f = (sum of them - excess) / n, for the n it is consistent with.
    let mut sorted = *rain;
    sorted.sort_by(|a, b| b.total_cmp(a));
    let (mut sum, mut f) = (0.0, 0.0);
    for n in 0..24 {
        sum += sorted[n];
        f = (sum - excess) / (n + 1) as f64;
        if n == 23 || f >= sorted[n + 1] {
            break;
        }
    }
    let f = f.max(0.0);
    rain.map(|r| (r - f).max(0.0))
}

impl QuickPaths {
    pub fn new(surface_lag_h: Vec<f64>) -> Self {
        let n = surface_lag_h.len();
        Self {
            surface_lag_h,
            daily_upper_mm: vec![0.0; n],
            upper_mm: vec![0.0; n],
            conduit_mm: vec![0.0; n],
            surface_m3: vec![0.0; n],
            reach_m3: vec![0.0; n],
        }
    }

    /// Water in the hourly stores of unit `u`, m3 (`m3_per_mm` its area).
    pub fn stored_m3(&self, u: usize, m3_per_mm: f64) -> f64 {
        (self.upper_mm[u] + self.conduit_mm[u]) * m3_per_mm + self.surface_m3[u]
    }

    /// Quick flow of unit `u` at its outlet per hour, m3: `rain_mm` the hours of the day's rain
    /// (zero without), `storm_out_m3` the hourly outflow of its storm-water basins.
    pub fn unit_hours(
        &mut self,
        u: usize,
        q: &QuickDay,
        rain_mm: &[f64; 24],
        m3_per_mm: f64,
        storm_out_m3: Option<&[f64; 24]>,
    ) -> [f64; 24] {
        let (entered, left) = store_input(q.upper_mm, q.k0_days, self.daily_upper_mm[u]);
        self.daily_upper_mm[u] = left;
        let rain: f64 = rain_mm.iter().sum();
        let wet = rain > 0.0;
        let rain_share = if wet {
            q.rain_share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let excess = if wet {
            q.excess_mm.clamp(0.0, q.surface_mm.max(0.0))
        } else {
            0.0
        };
        let excess_h = excess_hours(rain_mm, excess);
        let other = (q.surface_mm - excess).max(0.0);
        let (upper_k, conduit_k, surface_k) = (
            reservoir_factors(24.0 * q.k0_days),
            reservoir_factors(24.0 * q.conduit_k_days),
            reservoir_factors(self.surface_lag_h[u]),
        );
        let mut out = [0.0; 24];
        for (h, slot) in out.iter_mut().enumerate() {
            let shape = if wet { rain_mm[h] / rain } else { 0.0 };
            let part = rain_share * shape + (1.0 - rain_share) / 24.0;
            let upper = reservoir_step(&mut self.upper_mm[u], entered * part, upper_k.0, upper_k.1);
            let quick = excess_h[h] + other * part + upper;
            let spring = if q.karst_share > 0.0 {
                reservoir_step(
                    &mut self.conduit_mm[u],
                    q.karst_share * q.conduit_fraction * quick,
                    conduit_k.0,
                    conduit_k.1,
                )
            } else {
                0.0
            };
            let local = ((1.0 - q.karst_share) * quick + spring) * q.pass * m3_per_mm
                + storm_out_m3.map_or(0.0, |s| s[h]);
            *slot = reservoir_step(&mut self.surface_m3[u], local, surface_k.0, surface_k.1);
        }
        out
    }

    /// Passes the deviations of the units' hourly quick flow (`local_m3`) from their daily means
    /// down the network and returns the hourly outflow of every unit, m3/s. `order` lists the
    /// reaches upstream first, `reach_k_h` their storage coefficients (hours), `bypass` the share
    /// of the flow that passes beside a water body (1 without one), `daily_m3s` the daily
    /// outflows, which the hours keep as their mean.
    pub fn route(
        &mut self,
        local_m3: Vec<[f64; 24]>,
        order: &[usize],
        downstream: &dyn Fn(usize) -> Option<usize>,
        reach_k_h: &dyn Fn(usize) -> f64,
        bypass: &dyn Fn(usize) -> f64,
        daily_m3s: &[f64],
    ) -> Vec<[f64; 24]> {
        let mut inflow = local_m3;
        let mut flows = vec![[0.0; 24]; inflow.len()];
        for &i in order {
            let mut dev = inflow[i];
            remove_mean(&mut dev);
            let (decay, gain) = reservoir_factors(reach_k_h(i));
            let pass = bypass(i).clamp(0.0, 1.0);
            for d in dev.iter_mut() {
                *d = pass * reservoir_step(&mut self.reach_m3[i], *d, decay, gain);
            }
            remove_mean(&mut dev);
            // No hour below zero: the deviation is damped as a whole, so its mean stays zero.
            let mean = daily_m3s[i].max(0.0) * 3600.0;
            let low = dev.iter().copied().fold(0.0, f64::min);
            if low < -mean {
                let scale = mean / -low;
                dev.iter_mut().for_each(|d| *d *= scale);
            }
            for (f, d) in flows[i].iter_mut().zip(&dev) {
                *f = ((mean + d) / 3600.0).max(0.0);
            }
            if let Some(down) = downstream(i) {
                for (x, d) in inflow[down].iter_mut().zip(&dev) {
                    *x += d;
                }
            }
        }
        flows
    }
}

fn remove_mean(x: &mut [f64; 24]) {
    let mean = x.iter().sum::<f64>() / 24.0;
    x.iter_mut().for_each(|v| *v -= mean);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst(hour: usize, mm: f64) -> [f64; 24] {
        let mut r = [0.0; 24];
        r[hour] = mm;
        r
    }

    fn plain(surface: f64, upper: f64, k0: f64) -> QuickDay {
        QuickDay {
            surface_mm: surface,
            upper_mm: upper,
            k0_days: k0,
            rain_share: 1.0,
            pass: 1.0,
            ..QuickDay::default()
        }
    }

    /// Reference value: the response of a linear reservoir to a unit pulse over one hour is
    /// `1 - K (1 - e^(-1/K))` in that hour and decays with `e^(-1/K)` (Chow, Maidment and Mays
    /// 1988, section 8.5, discrete form).
    #[test]
    fn the_hourly_reservoir_gives_the_published_pulse_response() {
        let k = 3.0;
        let mut s = 0.0;
        let first = reservoir_hour(&mut s, 1.0, k);
        assert!((first - (1.0 - 3.0 * (1.0 - (-1.0f64 / 3.0).exp()))).abs() < 1e-12);
        assert!((first - 0.149594).abs() < 1e-6, "{first}");
        let a = reservoir_hour(&mut s, 0.0, k);
        let b = reservoir_hour(&mut s, 0.0, k);
        assert!((b / a - (-1.0f64 / 3.0).exp()).abs() < 1e-12);
        assert!((first + a + b + s - 1.0).abs() < 1e-12);
    }

    /// The input of a daily linear store is recovered from its outflow.
    #[test]
    fn the_input_of_the_daily_store_is_recovered() {
        let k: f64 = 1.7;
        let a = 1.0 - (-1.0 / k).exp();
        let (mut store, mut left) = (0.0, 0.0);
        for day in 0..50 {
            let input = if day % 6 == 1 { 12.0 } else { 0.3 };
            store += input;
            let out = store * a;
            store -= out;
            let (found, next) = store_input(out, k, left);
            assert!((found - input).abs() < 1e-9, "{found} {input}");
            left = next;
        }
        // Without a delay the input is the outflow.
        let (found, left) = store_input(5.0, 0.0, 0.0);
        assert!((found - 5.0).abs() < 1e-12 && left.abs() < 1e-12);
    }

    #[test]
    fn the_excess_falls_in_the_wettest_hours() {
        let mut rain = [1.0; 24];
        rain[10] = 12.0;
        rain[11] = 8.0;
        for excess in [0.5, 4.0, 10.0, 30.0, 42.0, 50.0] {
            let h = excess_hours(&rain, excess);
            assert!((h.iter().sum::<f64>() - excess).abs() < 1e-9, "{excess}");
            assert!(h.iter().all(|x| *x >= 0.0));
        }
        // 4 mm above 8 mm/h all fall in the hour of 12 mm.
        assert!((excess_hours(&rain, 4.0)[10] - 4.0).abs() < 1e-12);
        // 10 mm: (12 - f) + (8 - f) with f = 5.
        let h = excess_hours(&rain, 10.0);
        assert!((h[10] - 7.0).abs() < 1e-12 && (h[11] - 3.0).abs() < 1e-12);
        assert_eq!(excess_hours(&[0.0; 24], 3.0), [0.0; 24]);
    }

    /// Water that enters the hourly paths leaves them or is stored; stores stay non-negative; the
    /// surface path peaks higher than the same water through the upper zone.
    #[test]
    fn the_paths_keep_the_water_and_the_surface_path_is_the_faster() {
        let run = |surface: bool| {
            let mut p = QuickPaths::new(vec![2.0]);
            let k0: f64 = 0.5;
            let a = 1.0 - (-1.0 / k0).exp();
            let (mut store, mut total_in, mut total_out, mut peak) = (0.0, 0.0, 0.0, 0.0f64);
            for day in 0..30 {
                let rain = if day == 5 { 40.0 } else { 0.0 };
                let mut q = plain(0.0, 0.0, k0);
                if surface {
                    q.surface_mm = rain;
                    q.excess_mm = 0.5 * rain;
                } else {
                    store += rain;
                    q.upper_mm = store * a;
                    store -= q.upper_mm;
                }
                q.karst_share = 0.4;
                q.conduit_fraction = 1.0;
                q.conduit_k_days = 0.6;
                let h = p.unit_hours(0, &q, &burst(15, rain), 10_000.0, None);
                total_in += rain * 10_000.0;
                total_out += h.iter().sum::<f64>();
                peak = peak.max(h.iter().copied().fold(0.0, f64::max));
                assert!(h.iter().all(|x| *x >= 0.0));
                assert!(p.upper_mm[0] >= 0.0 && p.conduit_mm[0] >= 0.0 && p.surface_m3[0] >= 0.0);
            }
            let error = total_in - total_out - p.stored_m3(0, 10_000.0);
            assert!(error.abs() < 1e-6 * total_in, "{error}");
            peak
        };
        assert!(run(true) > 1.5 * run(false), "{} {}", run(true), run(false));
    }

    /// The routed hours keep the daily outflow as their mean and never fall below zero; a reach
    /// delays and damps the deviation; a water body without a bypass stops it.
    #[test]
    fn routed_hours_keep_the_daily_outflow() {
        let down = |i: usize| (i < 2).then_some(i + 1);
        let pass = |i: usize| if i == 2 { 0.0 } else { 1.0 };
        let mut p = QuickPaths::new(vec![1.0; 3]);
        let daily = [6.0, 10.0, 11.0];
        let local = vec![burst(6, 300_000.0), [0.0; 24], [0.0; 24]];
        let flows = p.route(local, &[0, 1, 2], &down, &|_| 3.0, &pass, &daily);
        for (f, d) in flows.iter().zip(&daily) {
            assert!((f.iter().sum::<f64>() / 24.0 - d).abs() < 1e-9, "{f:?}");
            assert!(f.iter().all(|x| *x >= 0.0));
        }
        let top = |f: &[f64; 24]| {
            f.iter()
                .enumerate()
                .fold((0, 0.0), |m, (h, x)| if *x > m.1 { (h, *x) } else { m })
        };
        let (h0, q0) = top(&flows[0]);
        let (h1, q1) = top(&flows[1]);
        assert!(h1 >= h0 && q1 - daily[1] < q0 - daily[0]);
        assert!(
            q1 > daily[1] + 1.0,
            "the peak of unit 0 reaches unit 1: {q1}"
        );
        assert!((top(&flows[2]).1 - daily[2]).abs() < 1e-9);
    }
}
