//! Boundary inflows: water that enters the modelled river network from outside it.
//!
//! The upstream part of a catchment can lie outside the modelled region (another country
//! or another model domain). A [`BoundaryInflow`] injects a discharge (m3/s) at the upstream
//! end of one reach; the reach routes it like any other inflow, so the water is accounted
//! for in the basin balance (`BasinDay::boundary_inflow_m3`, entering `ReachInput`).
//!
//! Three kinds of source (the kind says where the numbers come from, the [`Source`] how
//! they are supplied):
//!
//! 1. [`BoundaryKind::Observed`]: a gauge series (m3/s, daily) at the border.
//! 2. [`BoundaryKind::Neighbour`]: the simulated outflow of another catchment's model run,
//!    either as a stored series or live (`Source::Live`, set each day with
//!    [`BoundaryInflows::set_live`], so two basins can be run in lock step).
//! 3. [`BoundaryKind::Scenario`]: a constant or seasonal flow; together with the factor it
//!    represents a treaty or scenario flow.
//!
//! Every inflow has a `factor` (default 1) that the game sets from the society module's
//! `border_flow_factor` (the share of the natural flow a neighbour passes on; a treaty
//! minimum, a hostile cut): [`BoundaryInflows::apply_border_flow_factors`] matches the
//! factors by neighbour id. Series are aligned to the run: entry `k` is the flow on the
//! `k`-th simulated day. Gaps (NaN) are filled with the multi-year mean of the same day of
//! year of the valid values (the overall mean if that day has none); beyond the end of a
//! series the last year is repeated. The number of filled days is kept for reporting.

/// Where the numbers of a boundary inflow come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoundaryKind {
    /// A gauge record at the border.
    Observed,
    /// The simulated outflow of another model run.
    Neighbour,
    /// A scenario or treaty flow.
    Scenario,
}

/// How the daily discharge is supplied.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// Daily series in m3/s, entry `k` for simulated day `k` (gaps already filled).
    Series(Vec<f64>),
    /// Constant discharge, m3/s.
    Constant(f64),
    /// Discharge set from outside before each day with [`BoundaryInflows::set_live`].
    Live,
}

/// One inflow node on the reach network.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundaryInflow {
    pub name: String,
    pub kind: BoundaryKind,
    /// Reach whose upstream end receives the water.
    pub reach: usize,
    pub source: Source,
    /// Id of the neighbour the water comes from (matches `border_flow_factor` entries).
    pub neighbour: Option<String>,
    /// Factor on the natural flow, 1 = unchanged.
    pub factor: f64,
    /// Days of the series that were gaps and have been filled.
    pub filled_days: usize,
    live_m3s: f64,
}

impl BoundaryInflow {
    pub fn new(name: &str, kind: BoundaryKind, reach: usize, source: Source) -> Self {
        Self {
            name: name.to_string(),
            kind,
            reach,
            source,
            neighbour: None,
            factor: 1.0,
            filled_days: 0,
            live_m3s: 0.0,
        }
    }

    /// Inflow from a daily series with gaps (NaN or negative values) filled as described
    /// in the module documentation.
    pub fn from_series(
        name: &str,
        kind: BoundaryKind,
        reach: usize,
        series_m3s: &[f64],
        day_of_year: &[u32],
    ) -> Self {
        let (filled, n) = fill_gaps(series_m3s, day_of_year);
        let mut b = Self::new(name, kind, reach, Source::Series(filled));
        b.filled_days = n;
        b
    }

    /// Names the neighbour this flow comes from.
    pub fn from_neighbour(mut self, id: &str) -> Self {
        self.neighbour = Some(id.to_string());
        self
    }

    /// Discharge on simulated day `day`, m3/s (after the factor).
    pub fn discharge_m3s(&self, day: usize) -> f64 {
        let natural = match &self.source {
            Source::Series(s) => s.get(day).or(s.last()).copied().unwrap_or(0.0),
            Source::Constant(q) => *q,
            Source::Live => self.live_m3s,
        };
        natural.max(0.0) * self.factor.max(0.0)
    }
}

/// A boundary series as the sum of gauge series `plus` minus the sum of `minus` (m3/s per day,
/// aligned): the water of a river section between gauges, such as the Danube above the Inn from
/// the Danube below it minus the Inn (`docs/modules/country.md`). A day with a gap in any input
/// is a gap (NaN, filled later by [`BoundaryInflow::from_series`]); negative differences
/// (timing and rating errors of the gauges) are set to zero.
pub fn combine_series(plus: &[Vec<f64>], minus: &[Vec<f64>]) -> Vec<f64> {
    let days = plus.iter().chain(minus).map(Vec::len).min().unwrap_or(0);
    (0..days)
        .map(|k| {
            let p: f64 = plus.iter().map(|s| s[k]).sum();
            let m: f64 = minus.iter().map(|s| s[k]).sum();
            let v = p - m;
            if v.is_nan() { f64::NAN } else { v.max(0.0) }
        })
        .collect()
}

/// Takes `fallback[k]` where `series[k]` is a gap (an older or neighbouring gauge pair for the
/// same flow, `docs/modules/country.md`); returns the number of days taken from it.
pub fn fill_from(series: &mut [f64], fallback: &[f64]) -> usize {
    let mut taken = 0;
    for (v, f) in series.iter_mut().zip(fallback) {
        if v.is_nan() && f.is_finite() {
            *v = *f;
            taken += 1;
        }
    }
    taken
}

/// Ratio of `series` to `fallback` over the days where both have a value (sum over sum), for a
/// fallback gauge pair that measures a larger or smaller river section than the series (the March
/// at Hohenau for the March above the Thaya, `docs/modules/country.md`); `None` without common days
/// or with a zero fallback sum.
pub fn fit_scale(series: &[f64], fallback: &[f64]) -> Option<f64> {
    let (mut a, mut b, mut n) = (0.0, 0.0, 0usize);
    for (&s, &f) in series.iter().zip(fallback) {
        if s.is_finite() && f.is_finite() {
            a += s;
            b += f;
            n += 1;
        }
    }
    (n > 0 && b > 0.0).then(|| a / b)
}

/// Fills gaps; returns the series and the number of filled entries. `day_of_year[k]` is the
/// calendar day (1 to 366, 366 counts as 365) of entry `k`.
fn fill_gaps(series: &[f64], day_of_year: &[u32]) -> (Vec<f64>, usize) {
    assert_eq!(series.len(), day_of_year.len(), "one day of year per entry");
    let doy = |k: usize| (day_of_year[k].clamp(1, 365) - 1) as usize;
    let (mut sum, mut count) = ([0.0; 365], [0usize; 365]);
    let (mut total, mut n) = (0.0, 0usize);
    for (k, &v) in series.iter().enumerate() {
        if v.is_finite() && v >= 0.0 {
            sum[doy(k)] += v;
            count[doy(k)] += 1;
            total += v;
            n += 1;
        }
    }
    let overall = if n > 0 { total / n as f64 } else { 0.0 };
    let mut filled = 0;
    let out = series
        .iter()
        .enumerate()
        .map(|(k, &v)| {
            if v.is_finite() && v >= 0.0 {
                v
            } else {
                filled += 1;
                let d = doy(k);
                if count[d] > 0 {
                    sum[d] / count[d] as f64
                } else {
                    overall
                }
            }
        })
        .collect();
    (out, filled)
}

/// All boundary inflows of a basin and the day counter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoundaryInflows {
    pub inflows: Vec<BoundaryInflow>,
    day: usize,
}

impl BoundaryInflows {
    pub fn new(inflows: Vec<BoundaryInflow>) -> Self {
        Self { inflows, day: 0 }
    }

    /// Sets the discharge of a [`Source::Live`] inflow for the coming day, m3/s.
    pub fn set_live(&mut self, index: usize, m3s: f64) {
        self.inflows[index].live_m3s = m3s;
    }

    /// Applies the game's factors on the flow entering from each neighbour (society module,
    /// `SimInputs::border_flow_factor`). Inflows without a neighbour id keep their factor.
    pub fn apply_border_flow_factors(&mut self, factors: &[(String, f64)]) {
        for inflow in &mut self.inflows {
            if let Some(id) = &inflow.neighbour
                && let Some((_, f)) = factors.iter().find(|(n, _)| n == id)
            {
                inflow.factor = *f;
            }
        }
    }

    /// Index of the next simulated day.
    pub fn day(&self) -> usize {
        self.day
    }

    /// Sets the index of the next simulated day (a spin-up repeats days and rewinds).
    pub fn set_day(&mut self, day: usize) {
        self.day = day;
    }

    /// Water entering today per reach, m3 (volume of the day's mean discharge); advances
    /// the day counter. `reaches` is the number of reaches of the network.
    pub fn volumes_m3(&mut self, reaches: usize) -> Vec<f64> {
        let mut v = vec![0.0; reaches];
        for inflow in &self.inflows {
            v[inflow.reach] += inflow.discharge_m3s(self.day) * 86_400.0;
        }
        self.day += 1;
        v
    }
}

/// Parses a boundary table: CSV with the header `name,kind,reach,neighbour,series` where
/// `kind` is `observed`, `neighbour` or `scenario`, `reach` is the unit index, `neighbour`
/// an optional neighbour id (may be empty) and `series` a path (resolved by the caller)
/// to a CSV with `date,<value>` rows, or a constant discharge in m3/s for a scenario, or
/// `live` for a live coupling. Returns the raw rows; building the series is left to the
/// caller, which knows the run's dates.
pub fn parse_table(text: &str) -> Result<Vec<TableRow>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty boundary table")?;
    let names: Vec<&str> = header.split(',').map(str::trim).collect();
    let col = |n: &str| {
        names
            .iter()
            .position(|&x| x == n)
            .ok_or(format!("boundary table: missing column {n}"))
    };
    let (cn, ck, cr, cb, cs) = (
        col("name")?,
        col("kind")?,
        col("reach")?,
        col("neighbour")?,
        col("series")?,
    );
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        if f.len() < names.len() {
            return Err(format!("boundary table: short row {line:?}"));
        }
        let kind = match f[ck] {
            "observed" => BoundaryKind::Observed,
            "neighbour" => BoundaryKind::Neighbour,
            "scenario" => BoundaryKind::Scenario,
            other => return Err(format!("boundary table: unknown kind {other:?}")),
        };
        rows.push(TableRow {
            name: f[cn].to_string(),
            kind,
            reach: f[cr]
                .parse()
                .map_err(|_| format!("boundary table: bad reach {:?}", f[cr]))?,
            neighbour: (!f[cb].is_empty()).then(|| f[cb].to_string()),
            series: f[cs].to_string(),
        });
    }
    Ok(rows)
}

/// One row of the boundary table.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    pub name: String,
    pub kind: BoundaryKind,
    pub reach: usize,
    pub neighbour: Option<String>,
    pub series: String,
}

crate::snapshot! { BoundaryInflow {
    saved { factor: f64, live_m3s: f64 }
    fixed { name, kind, reach, source, neighbour, filled_days }
} }

crate::snapshot! { BoundaryInflows {
    saved { day: usize }
    nested { inflows: Vec<BoundaryInflow> }
} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitted_scale_uses_only_common_days() {
        let series = [2.0, f64::NAN, 4.0, f64::NAN];
        let fallback = [4.0, 10.0, 8.0, f64::NAN];
        assert_eq!(fit_scale(&series, &fallback), Some(0.5));
        assert_eq!(fit_scale(&[f64::NAN], &[1.0]), None);
        assert_eq!(fit_scale(&[1.0], &[0.0]), None);
    }

    #[test]
    fn gaps_are_filled_with_the_day_of_year_mean() {
        let s = [1.0, 2.0, f64::NAN, 2.0, 3.0, 4.0];
        let (f, n) = fill_gaps(&s, &[364, 365, 1, 2, 3, 4]);
        assert_eq!(n, 1);
        // entry 2 is day 366 -> day 1 of the next year, no other valid day-1 entry: overall mean
        assert!((f[2] - 2.4).abs() < 1e-12, "{}", f[2]);
        let (f, n) = fill_gaps(&[5.0, f64::NAN, 7.0], &[1, 1, 1]);
        assert_eq!(n, 1);
        assert!((f[1] - 6.0).abs() < 1e-12);
    }

    #[test]
    fn factor_scales_and_series_repeats_last_value() {
        let mut b =
            BoundaryInflow::from_series("a", BoundaryKind::Observed, 0, &[1.0, 3.0], &[1, 2])
                .from_neighbour("x");
        assert_eq!(b.discharge_m3s(1), 3.0);
        assert_eq!(b.discharge_m3s(10), 3.0);
        let mut set = BoundaryInflows::new(vec![b.clone()]);
        set.apply_border_flow_factors(&[("y".into(), 0.1), ("x".into(), 0.5)]);
        assert_eq!(set.inflows[0].discharge_m3s(0), 0.5);
        b.factor = 0.0;
        assert_eq!(b.discharge_m3s(0), 0.0);
    }

    #[test]
    fn volumes_advance_the_day_and_sum_per_reach() {
        let mut set = BoundaryInflows::new(vec![
            BoundaryInflow::new("a", BoundaryKind::Scenario, 1, Source::Constant(2.0)),
            BoundaryInflow::new("b", BoundaryKind::Scenario, 1, Source::Constant(1.0)),
            BoundaryInflow::new("c", BoundaryKind::Neighbour, 0, Source::Live),
        ]);
        set.set_live(2, 4.0);
        let v = set.volumes_m3(3);
        assert_eq!(v, vec![4.0 * 86_400.0, 3.0 * 86_400.0, 0.0]);
        assert_eq!(set.day(), 1);
    }

    #[test]
    fn combined_series_subtracts_and_keeps_gaps() {
        let s = combine_series(
            &[vec![10.0, 12.0, f64::NAN, 5.0]],
            &[vec![4.0, 2.0, 1.0, 7.0]],
        );
        assert_eq!(s[..2], [6.0, 10.0]);
        assert!(s[2].is_nan());
        assert_eq!(s[3], 0.0, "negative difference set to zero");
    }

    #[test]
    fn fallback_fills_only_gaps() {
        let mut s = vec![1.0, f64::NAN, 3.0, f64::NAN];
        assert_eq!(fill_from(&mut s, &[9.0, 2.0, 9.0, f64::NAN]), 1);
        assert_eq!(s[..3], [1.0, 2.0, 3.0]);
        assert!(s[3].is_nan());
    }

    #[test]
    fn table_parses() {
        let rows = parse_table(
            "name,kind,reach,neighbour,series\nup,observed,3,,q.csv\nnb,scenario,0,AT,2.5\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].kind, BoundaryKind::Observed);
        assert_eq!(rows[1].neighbour.as_deref(), Some("AT"));
        assert!(parse_table("name,kind,reach,neighbour,series\nx,foo,0,,1\n").is_err());
    }

    use crate::basin::{Basin, BasinParams};
    use crate::land::{self, Forcing, State};
    use crate::river::Reach;

    fn reach(downstream: Option<usize>, area: f64, length: f64) -> Reach {
        Reach {
            downstream,
            area_km2: area,
            length_km: length,
        }
    }

    fn basin(reaches: Vec<Reach>) -> Basin {
        let params = BasinParams {
            land: land::Params::default(),
            velocity_ms: 0.8,
        };
        Basin::new(reaches, params, State::default())
    }

    fn weather(day: usize, units: usize) -> Vec<Forcing> {
        (0..units)
            .map(|u| Forcing {
                precipitation: ((day * 7 + u * 3) % 5) as f64 * 3.0,
                temperature: 8.0 + 8.0 * (day as f64 / 58.0).sin(),
                pet: 1.5,
            })
            .collect()
    }

    #[test]
    fn boundary_water_enters_the_balance() {
        let mut b = basin(vec![reach(Some(1), 30.0, 4.0), reach(None, 20.0, 3.0)]);
        b = b.with_boundary(BoundaryInflows::new(vec![BoundaryInflow::from_series(
            "gauge",
            BoundaryKind::Observed,
            0,
            &(0..400).map(|d| 2.0 + (d % 11) as f64).collect::<Vec<_>>(),
            &(0..400).map(|d| d % 365 + 1).collect::<Vec<u32>>(),
        )]));
        let m3_per_mm = b.total_area_km2() * 1000.0;
        let start = b.storage_mm();
        let mut balance = 0.0;
        let mut boundary = 0.0;
        for day in 0..400 {
            let d = b.step(&weather(day, 2));
            balance += d.precipitation - d.evapotranspiration - d.outflow[1] * 86_400.0 / m3_per_mm;
            boundary += d.boundary_inflow_m3;
        }
        assert!(boundary > 0.0);
        let error = start + balance + boundary / m3_per_mm - b.storage_mm();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    #[test]
    fn live_coupling_of_two_basins_equals_the_combined_basin() {
        // Combined: reaches 0 (headwater) -> 1 -> 2. Split: [0] and [1 -> 2] with the
        // outflow of the first fed live into the second.
        let mut whole = basin(vec![
            reach(Some(1), 40.0, 5.0),
            reach(Some(2), 25.0, 3.0),
            reach(None, 15.0, 2.0),
        ]);
        let mut upper = basin(vec![reach(None, 40.0, 5.0)]);
        let mut lower = basin(vec![reach(Some(1), 25.0, 3.0), reach(None, 15.0, 2.0)])
            .with_boundary(BoundaryInflows::new(vec![BoundaryInflow::new(
                "up",
                BoundaryKind::Neighbour,
                0,
                Source::Live,
            )]));
        for day in 0..600 {
            let w = weather(day, 3);
            let q_whole = whole.step(&w).outflow[2];
            let q_up = upper.step(&w[..1]).outflow[0];
            lower.boundary.as_mut().unwrap().set_live(0, q_up);
            let q_split = lower.step(&w[1..]).outflow[1];
            assert!(
                (q_whole - q_split).abs() < 1e-9,
                "day {day}: {q_whole} vs {q_split}"
            );
        }
    }

    #[test]
    fn treaty_factor_scales_the_inflow_and_the_outflow_responds() {
        let run = |factor: f64| {
            let mut b =
                basin(vec![reach(None, 20.0, 3.0)]).with_boundary(BoundaryInflows::new(vec![
                    BoundaryInflow::new("n", BoundaryKind::Scenario, 0, Source::Constant(10.0))
                        .from_neighbour("up"),
                ]));
            b.boundary
                .as_mut()
                .unwrap()
                .apply_border_flow_factors(&[("up".to_string(), factor)]);
            let mut q = 0.0;
            for day in 0..300 {
                q = b.step(&weather(day, 1)).outflow[0];
            }
            q
        };
        assert!(
            run(0.5) < run(1.0) - 4.0,
            "half the border flow lowers the outlet by about 5 m3/s"
        );
    }
}
