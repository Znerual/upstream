//! Storm-water basins of the towns of a unit: retention basins (or storage tanks of a combined
//! sewer) that take the runoff of the connected impervious surfaces, release it through a
//! throttle and let part of it infiltrate through the basin floor.
//!
//! Units: volumes in m3, depths in mm, days.
//!
//! Formulation: a store with capacity `V` fed by the day's runoff of the unit's connected
//! impervious surfaces (rain and melt on roofs, roads and yards that are not disconnected,
//! [`crate::landcover::LandCover::last_sealed`]). It drains as a linear reservoir with the
//! emptying time constant `release_days` (the throttled outlet; design rules ask a retention
//! basin to be empty again within about a day, DWA-A 117), loses `seepage_mm_day` over its floor
//! area to the groundwater (an infiltration basin; 0 for a sealed basin) and spills what exceeds
//! `V` on the same day (the emergency overflow).
//!
//! A daily model cannot resolve the throttle itself, which cuts peaks within hours; at the daily
//! step the basin moves part of a storm day's urban runoff to the following day and, with a
//! permeable floor, takes part of it out of the river. Both lower the unit's daily peak only a
//! little where towns are a small share of the land, which is what retention at the scale of a
//! river basin achieves (`docs/modules/stormwater.md`).

/// One storm-water basin (or the sum of the basins of a unit).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DetentionBasin {
    /// Storage volume, m3.
    pub capacity_m3: f64,
    /// Floor area for infiltration, m2.
    pub floor_m2: f64,
    /// Emptying time constant of the throttled outlet, days.
    pub release_days: f64,
    /// Infiltration through the floor, mm per day over the floor area (0 for a sealed basin).
    pub seepage_mm_day: f64,
    /// Water in the basin, m3.
    pub storage_m3: f64,
}

/// Exchanges of a basin on one day, m3.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BasinDay {
    pub inflow_m3: f64,
    /// Throttled release plus overflow, back to the unit's runoff.
    pub outflow_m3: f64,
    /// Overflow part of `outflow_m3`.
    pub overflow_m3: f64,
    /// Infiltration to the groundwater.
    pub seepage_m3: f64,
}

impl DetentionBasin {
    /// An empty basin.
    pub fn new(capacity_m3: f64, floor_m2: f64, release_days: f64, seepage_mm_day: f64) -> Self {
        Self {
            capacity_m3: capacity_m3.max(0.0),
            floor_m2: floor_m2.max(0.0),
            release_days: release_days.max(0.1),
            seepage_mm_day: seepage_mm_day.max(0.0),
            storage_m3: 0.0,
        }
    }

    /// Replaces the size and keeps the stored water up to the new capacity; returns the water
    /// above it, m3.
    pub fn resize(&mut self, capacity_m3: f64, floor_m2: f64) -> f64 {
        self.capacity_m3 = capacity_m3.max(0.0);
        self.floor_m2 = floor_m2.max(0.0);
        let excess = (self.storage_m3 - self.capacity_m3).max(0.0);
        self.storage_m3 -= excess;
        excess
    }

    /// One day with `inflow_m3` of urban runoff. Water is conserved:
    /// `inflow + storage_before = outflow + seepage + storage_after`.
    pub fn step(&mut self, inflow_m3: f64) -> BasinDay {
        let mut day = BasinDay {
            inflow_m3: inflow_m3.max(0.0),
            ..BasinDay::default()
        };
        self.storage_m3 += day.inflow_m3;
        day.seepage_m3 = (self.seepage_mm_day * 1e-3 * self.floor_m2).min(self.storage_m3);
        self.storage_m3 -= day.seepage_m3;
        let release = self.storage_m3 * (1.0 - (-1.0 / self.release_days).exp());
        self.storage_m3 -= release;
        day.overflow_m3 = (self.storage_m3 - self.capacity_m3).max(0.0);
        self.storage_m3 -= day.overflow_m3;
        day.outflow_m3 = release + day.overflow_m3;
        if self.storage_m3 < 1e-9 {
            day.outflow_m3 += self.storage_m3;
            self.storage_m3 = 0.0;
        }
        day
    }
}

impl DetentionBasin {
    /// One day by the hour (the sub-daily step, [`crate::subdaily`]): `inflow_m3` per hour; the
    /// throttle releases `1 - exp(-1 / (24 T))` of the store each hour, the floor takes a 24th
    /// of the daily seepage, and the store spills above its volume within the hour. Returns the
    /// day's totals and the outflow of every hour (release plus overflow), m3. Water is conserved.
    pub fn step_hours(&mut self, inflow_m3: &[f64; 24]) -> (BasinDay, [f64; 24]) {
        let mut day = BasinDay::default();
        let mut out = [0.0; 24];
        let keep = (-1.0 / (24.0 * self.release_days)).exp();
        let seep = self.seepage_mm_day * 1e-3 * self.floor_m2 / 24.0;
        for (t, q) in inflow_m3.iter().enumerate() {
            let q = q.max(0.0);
            day.inflow_m3 += q;
            self.storage_m3 += q;
            let s = seep.min(self.storage_m3);
            self.storage_m3 -= s;
            day.seepage_m3 += s;
            let release = self.storage_m3 * (1.0 - keep);
            self.storage_m3 -= release;
            let spill = (self.storage_m3 - self.capacity_m3).max(0.0);
            self.storage_m3 -= spill;
            day.overflow_m3 += spill;
            out[t] = release + spill;
            day.outflow_m3 += out[t];
        }
        if self.storage_m3 < 1e-9 {
            out[23] += self.storage_m3;
            day.outflow_m3 += self.storage_m3;
            self.storage_m3 = 0.0;
        }
        (day, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By the hour the throttle cuts the peak of a cloudburst: the outflow of the wettest hour is
    /// a small part of its inflow, the water leaves over the following hours, the volume is kept.
    #[test]
    fn the_hourly_throttle_cuts_the_urban_peak() {
        let mut b = DetentionBasin::new(20_000.0, 0.0, 1.0, 0.0);
        let mut inflow = [0.0; 24];
        inflow[15] = 9_000.0;
        inflow[16] = 3_000.0;
        let (d, out) = b.step_hours(&inflow);
        let peak_out = out.iter().copied().fold(0.0, f64::max);
        assert!(peak_out < 0.1 * 9_000.0, "{peak_out}");
        assert!((d.inflow_m3 - d.outflow_m3 - b.storage_m3).abs() < 1e-6);
        // A basin too small spills within the hour: the peak passes.
        let mut small = DetentionBasin::new(2_000.0, 0.0, 1.0, 0.0);
        let (_, out) = small.step_hours(&inflow);
        assert!(out[15] > 0.7 * 9_000.0 - 2_000.0);
    }

    #[test]
    fn water_is_conserved_and_the_basin_stays_within_its_volume() {
        let mut b = DetentionBasin::new(5_000.0, 2_500.0, 1.0, 50.0);
        let (mut input, mut output) = (0.0, 0.0);
        for d in 0..300u32 {
            let q = if d.is_multiple_of(9) {
                20_000.0
            } else {
                500.0 * (d % 4) as f64
            };
            let day = b.step(q);
            input += q;
            output += day.outflow_m3 + day.seepage_m3;
            assert!(b.storage_m3 >= 0.0 && b.storage_m3 <= b.capacity_m3 + 1e-9);
        }
        assert!((input - output - b.storage_m3).abs() < 1e-6 * input);
    }

    /// A storm day: the basin passes `1 - exp(-1/T)` of what it holds after infiltration, keeps
    /// the rest for the next day (spilling above its volume), so the storm day's outflow is
    /// lower and the next day's higher.
    #[test]
    fn a_basin_spreads_a_storm_over_the_next_day() {
        let mut b = DetentionBasin::new(10_000.0, 0.0, 1.0, 0.0);
        let storm = b.step(8_000.0);
        let keep = (-1.0f64).exp();
        assert!((storm.outflow_m3 - 8_000.0 * (1.0 - keep)).abs() < 1e-6);
        let next = b.step(0.0);
        assert!((next.outflow_m3 - 8_000.0 * keep * (1.0 - keep)).abs() < 1e-6);
        // A storm larger than the basin spills the rest on the same day.
        let mut small = DetentionBasin::new(1_000.0, 0.0, 1.0, 0.0);
        let d = small.step(8_000.0);
        assert!((d.outflow_m3 - 7_000.0).abs() < 1e-6 && d.overflow_m3 > 0.0);
    }

    #[test]
    fn a_permeable_floor_takes_water_out_of_the_river() {
        let mut b = DetentionBasin::new(10_000.0, 2_000.0, 1.0, 500.0);
        let d = b.step(4_000.0);
        assert!((d.seepage_m3 - 1_000.0).abs() < 1e-9);
        assert!(d.outflow_m3 < 3_000.0);
    }
}
