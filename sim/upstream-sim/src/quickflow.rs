//! Quick flow of the hourly step by its paths (`docs/modules/subdaily.md`, section 2.4): surface
//! runoff and the outflow of the upper zone leave the land phase as separate fluxes
//! ([`crate::land::Fluxes::surface_runoff`]) and each passes the hours with its own time constant.
//! Every component is a linear reservoir `S' = I - S / K`, solved exactly for an hourly step with
//! the hour's input constant (Chow, Maidment and Mays 1988, Applied Hydrology, section 8.5), so
//! stores of water never become negative:
//!
//! The hours of the rain are first reduced from a point to the area of the unit ([`crate::areal_rain`]).
//!
//! 1. **Surface runoff** (infiltration excess, frozen ground, sealed surfaces) reaches the unit's
//!    outlet through one reservoir with the lag of the overland and channel path, 0.6 times the
//!    time of concentration of Giandotti (1934) ([`crate::subdaily::catchment_lag_hours`]). The infiltration
//!    excess falls in the hours whose rain exceeds the unit's effective capacity
//!    ([`excess_hours`]), the rest in the hours of the rain.
//! 2. **Upper-zone quick flow** passes its own store with the calibrated coefficient `k0` first.
//!    The daily model has already delayed it, so the hourly store takes the water that *entered*
//!    the daily store ([`store_input`]), not what left it: routing the daily outflow through
//!    `24 k0` hours once more (the version of 2026-11-25) delays it twice. The daily store takes
//!    the day's input at once and releases `1 - exp(-1/k0)` of it on the same day; an hourly store
//!    with `24 k0` hours receives it over the day and releases less. Its coefficient is therefore
//!    the one with the same first-day release for an even input ([`even_input_k`]).
//! 3. **Karst**: in the karst share of the unit both feed the conduits (`crate::karst`), an hourly
//!    reservoir with the calibrated conduit coefficient.
//! 4. **Network**: the hourly quick flow of the units upstream passes every reach by
//!    Muskingum-Cunge with the celerity of its channel geometry ([`crate::channel`]) at the mean
//!    discharge of the run so far; the unit's own quick flow joins at the outlet (the lag of
//!    point 1 covers its way along the river). The velocity of the daily routing is an effective
//!    parameter: fitted at a daily step it also stands for hillslope and small-channel storage
//!    (0.10 to 0.20 m/s in most donors, the lower bound of its range), which points 1 to 3 hold
//!    here. A water body passes only the share that bypasses it.
//!
//! The hours of a unit are the daily outflow plus the deviation of its quick flow from the
//! quick flow's daily mean, reduced where an hour would fall below zero: the daily totals are
//! those of the daily model at every outlet, and the water balance is untouched.
//!
//! Units: mm over the unit, m3, hours, days.

use crate::areal_rain;
use crate::channel::{CungeReach, RouteBatch, cunge_parameters, independent_run};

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
    /// Share of an hour's rain that moves to either hour beside it, the areal reduction of the unit
    /// ([`crate::areal_rain`]); empty: the hours are used as they are.
    rain_spread: Vec<f64>,
    /// `k0_days` of every unit and the hourly coefficient made from it ([`even_input_k`]).
    upper_k: Vec<(f64, f64)>,
    /// Upper-zone store of the daily model above its threshold at the end of the last day, mm.
    daily_upper_mm: Vec<f64>,
    /// Hourly stores: upper zone (mm), conduits (mm), overland and channel path (m3).
    upper_mm: Vec<f64>,
    conduit_mm: Vec<f64>,
    surface_m3: Vec<f64>,
    /// Bed slope of every reach ([`crate::channel::reach_slopes`]).
    slope: Vec<f64>,
    /// Channel routing of the quick flow of every reach, and the water in it, m3.
    channel: Vec<Option<CungeReach>>,
    reach_m3: Vec<f64>,
    /// Mean daily outflow of every reach over the days so far, m3/s, and their number.
    mean_m3s: Vec<f64>,
    days: u64,
}

/// Days between two updates of the channel parameters to the mean discharge.
const REFERENCE_DAYS: u64 = 365;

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

/// Storage coefficient (days) of a continuous linear reservoir that releases on a day the same share
/// of an input spread evenly over it as the daily store with `k_days`, which takes the whole input
/// before its release: `1 - K (1 - exp(-1/K)) = 1 - exp(-1/k)`.
pub fn even_input_k(k_days: f64) -> f64 {
    let kept = (-1.0 / k_days.max(1e-9)).exp();
    // K (1 - exp(-1/K)) grows with K and lies above exp(-1/K): the root is below k.
    let (mut low, mut high) = (0.0, k_days.max(1e-6));
    for _ in 0..40 {
        let mid = 0.5 * (low + high);
        if mid * (1.0 - (-1.0 / mid).exp()) < kept {
            low = mid;
        } else {
            high = mid;
        }
    }
    0.5 * (low + high)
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
    /// Paths for units with the lags `surface_lag_h` (hours) on reaches of bed slope `slope`.
    pub fn new(surface_lag_h: Vec<f64>, slope: Vec<f64>) -> Self {
        let n = surface_lag_h.len();
        Self {
            surface_lag_h,
            rain_spread: Vec::new(),
            upper_k: vec![(0.0, 0.0); n],
            daily_upper_mm: vec![0.0; n],
            upper_mm: vec![0.0; n],
            conduit_mm: vec![0.0; n],
            surface_m3: vec![0.0; n],
            slope,
            channel: vec![None; n],
            mean_m3s: vec![0.0; n],
            days: 0,
            reach_m3: vec![0.0; n],
        }
    }

    /// Reduces the hours of the rain to the mean over every unit's area (km2).
    pub fn with_areal_rain(mut self, area_km2: impl Iterator<Item = f64>) -> Self {
        self.rain_spread = area_km2.map(areal_rain::spread_share).collect();
        self
    }

    /// Water in the hourly stores of unit `u` without its river reach, m3 (`m3_per_mm` its area).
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
        let spread = self.rain_spread.get(u).copied().unwrap_or(0.0);
        let rain_mm = &areal_rain::areal_hours(rain_mm, spread);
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
        if self.upper_k[u].0 != q.k0_days {
            self.upper_k[u] = (q.k0_days, even_input_k(q.k0_days));
        }
        let (upper_k, conduit_k, surface_k) = (
            reservoir_factors(24.0 * self.upper_k[u].1),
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

    /// Quick flow on its way in the river reaches, m3.
    pub fn in_reaches_m3(&self) -> f64 {
        self.reach_m3.iter().sum()
    }

    /// Passes the units' hourly quick flow (`local_m3`) down the network and returns the hourly
    /// quick flow at every outlet, m3. `order` lists the reaches upstream first, `length_km` their
    /// lengths, `bypass` the share of the flow that passes beside a water body (1 without one),
    /// `daily_m3s` the daily outflows, whose mean sets the channel parameters.
    pub fn route(
        &mut self,
        local_m3: &[[f64; 24]],
        order: &[usize],
        downstream: &dyn Fn(usize) -> Option<usize>,
        length_km: &dyn Fn(usize) -> f64,
        bypass: &dyn Fn(usize) -> f64,
        daily_m3s: &[f64],
    ) -> Vec<[f64; 24]> {
        let renew = self.days.is_multiple_of(REFERENCE_DAYS);
        self.days += 1;
        for (m, q) in self.mean_m3s.iter_mut().zip(daily_m3s) {
            *m += (q - *m) / self.days as f64;
        }
        let mut flows = local_m3.to_vec();
        let mut inflow: Vec<Option<[f64; 24]>> = vec![None; flows.len()];
        // Reaches that do not feed each other are routed side by side; what they pass on is added in the
        // order of the network.
        let mut batch = RouteBatch::default();
        let mut fed_in = vec![0; flows.len()];
        let (mut rest, mut run) = (order, 0);
        while !rest.is_empty() {
            run += 1;
            let (now, after) = rest.split_at(independent_run(rest, downstream, &mut fed_in, run));
            rest = after;
            batch.clear();
            for &i in now {
                let Some(mut q) = inflow[i] else { continue };
                if renew || self.channel[i].is_none() {
                    let slope = self.slope.get(i).copied().unwrap_or(0.0);
                    let (k_s, x) = cunge_parameters(self.mean_m3s[i], length_km(i) * 1000.0, slope);
                    self.channel[i] = Some(CungeReach::new(k_s, x, self.reach_m3[i]));
                }
                q.iter_mut().for_each(|x| *x /= 3600.0);
                batch.push(i, q);
            }
            batch.route(&mut self.channel, &mut self.reach_m3);
            let mut routed = 0;
            for &i in now {
                if inflow[i].is_some() {
                    for (f, o) in flows[i].iter_mut().zip(batch.result(routed).1) {
                        *f += o * 3600.0;
                    }
                    routed += 1;
                }
                let pass = bypass(i).clamp(0.0, 1.0);
                flows[i].iter_mut().for_each(|f| *f *= pass);
                if let Some(down) = downstream(i) {
                    let slot = inflow[down].get_or_insert([0.0; 24]);
                    for (x, f) in slot.iter_mut().zip(&flows[i]) {
                        *x += f;
                    }
                }
            }
        }
        flows
    }
}

/// Hourly flow of a reach on a day, m3/s: its daily outflow `daily_m3s` plus the deviation of its
/// quick flow `quick_m3` (m3 per hour) from the day's mean. Where an hour would fall below zero the
/// deviation is reduced as a whole, so the mean stays the daily outflow.
pub fn hours_around_the_day(daily_m3s: f64, quick_m3: &[f64; 24]) -> [f64; 24] {
    let mean = quick_m3.iter().sum::<f64>() / 24.0;
    let daily = daily_m3s.max(0.0);
    let low = (quick_m3.iter().copied().fold(f64::INFINITY, f64::min) - mean) / 3600.0;
    let scale = if low < -daily { daily / -low } else { 1.0 };
    quick_m3.map(|q| (daily + scale * (q - mean) / 3600.0).max(0.0))
}

crate::snapshot! { QuickPaths {
    saved {
        daily_upper_mm: Vec<f64>,
        upper_mm: Vec<f64>,
        conduit_mm: Vec<f64>,
        surface_m3: Vec<f64>,
        channel: Vec<Option<CungeReach>>,
        reach_m3: Vec<f64>,
        mean_m3s: Vec<f64>,
        days: u64,
    }
    fixed { surface_lag_h, rain_spread, slope }
    runtime { upper_k }
} }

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

    /// The hourly upper zone releases an even input day by day as the daily store does, and the two
    /// hold the same water at the end of every day.
    #[test]
    fn the_hourly_upper_zone_follows_the_daily_one_for_an_even_input() {
        let k = even_input_k(1.0);
        assert!((k * (1.0 - (-1.0 / k).exp()) - (-1.0f64).exp()).abs() < 1e-9);
        assert!(even_input_k(0.0) < 1e-6);
        for k0 in [0.5f64, 1.0, 2.0, 5.0] {
            let a = 1.0 - (-1.0 / k0).exp();
            let k = even_input_k(k0);
            assert!(k > 0.0 && k < k0);
            let (decay, gain) = reservoir_factors(24.0 * k);
            let mut hourly = 0.0;
            let out: f64 = (0..24)
                .map(|_| reservoir_step(&mut hourly, 1.0, decay, gain))
                .sum();
            assert!((out - 24.0 * a).abs() < 1e-6, "{k0}: {out} {}", 24.0 * a);
            assert!((hourly - 24.0 * (1.0 - a)).abs() < 1e-6);
        }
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
            let mut p = QuickPaths::new(vec![2.0], vec![0.01]);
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

    /// The areal reduction keeps the water and lowers the peak of a burst.
    #[test]
    fn areal_rain_lowers_the_peak_and_keeps_the_water() {
        let run = |p: QuickPaths| {
            let mut p = p;
            let (mut out, mut peak) = (0.0, 0.0f64);
            for day in 0..20 {
                let q = plain(if day == 3 { 30.0 } else { 0.0 }, 0.0, 1.0);
                let h = p.unit_hours(0, &q, &burst(15, q.surface_mm), 100_000.0, None);
                out += h.iter().sum::<f64>();
                peak = peak.max(h.iter().copied().fold(0.0, f64::max));
            }
            (out + p.stored_m3(0, 100_000.0), peak)
        };
        let paths = || QuickPaths::new(vec![1.5], vec![0.01]);
        let point = run(paths());
        let areal = run(paths().with_areal_rain([100.0].into_iter()));
        assert!((point.0 - areal.0).abs() < 1e-6 * point.0);
        assert!(areal.1 < 0.97 * point.1, "{} {}", areal.1, point.1);
    }

    /// Quick flow that enters the network leaves it, is on its way or is held by a water body; a
    /// flood of a headwater reaches the units below later, at the celerity of the channel; the
    /// hours of every unit keep the daily outflow as their mean.
    #[test]
    fn the_network_passes_the_quick_flow_at_the_channel_celerity() {
        let down = |i: usize| (i < 2).then_some(i + 1);
        let open = |_: usize| 1.0;
        let daily = [6.0, 10.0, 11.0];
        let mut p = QuickPaths::new(vec![1.0; 3], vec![0.005; 3]);
        let event = 300_000.0;
        let local = [burst(6, event), [0.0; 24], [0.0; 24]];
        let flows = p.route(&local, &[0, 1, 2], &down, &|_| 12.0, &open, &daily);
        let out: f64 = flows[2].iter().sum();
        assert!((event - out - p.in_reaches_m3()).abs() < 1e-6 * event);
        // Centre of the wave: two reaches of 12 km at the celerity of about 10 m3/s.
        let centre = |f: &[f64; 24]| {
            let sum: f64 = f.iter().sum();
            f.iter().enumerate().map(|(h, x)| h as f64 * x).sum::<f64>() / sum
        };
        let travel = |q: f64| 12_000.0 / crate::channel::celerity(q) / 3600.0;
        let expected = 6.0 + travel(10.0) + travel(11.0);
        assert!(
            (centre(&flows[2]) - expected).abs() < 0.5,
            "{} {expected}",
            centre(&flows[2])
        );
        for (f, d) in flows.iter().zip(&daily) {
            let hours = hours_around_the_day(*d, f);
            assert!((hours.iter().sum::<f64>() / 24.0 - d).abs() < 1e-9);
            assert!(hours.iter().all(|x| *x >= 0.0));
            assert!(hours.iter().copied().fold(0.0, f64::max) > 1.3 * d);
        }
        // A water body without a bypass stops the wave.
        let mut p = QuickPaths::new(vec![1.0; 3], vec![0.005; 3]);
        let lake = |i: usize| if i == 1 { 0.0 } else { 1.0 };
        let flows = p.route(&local, &[0, 1, 2], &down, &|_| 12.0, &lake, &daily);
        assert_eq!(flows[2], [0.0; 24]);
        assert_eq!(hours_around_the_day(11.0, &flows[2]), [11.0; 24]);
    }
}
