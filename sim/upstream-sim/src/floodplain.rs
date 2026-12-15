//! Floodplain and retention-polder storage beside a river reach.
//!
//! A reach can have a connected floodplain: land beside the channel that the river floods when
//! its flow passes a threshold, holds the water for days and gives it back when the river falls.
//! The same store with a higher threshold and a deeper basin is a controlled retention polder,
//! whose inlet opens only for large floods.
//!
//! Units: volumes in m3, flows in m3/s, depths in m (storage) and mm (fluxes per day), days.
//!
//! Formulation (one store per reach, stepped inside the daily routing after the reach's linear
//! reservoir and before a lake or reservoir at the reach outlet):
//!
//! - **Spill**: with the routed daily outflow `Q` above the threshold `Q_t`, the share `a` of the
//!   overbank volume `(Q - Q_t) * 86400` enters the floodplain, up to the free storage. This is the
//!   bankfull-threshold exchange of overbank storage models: CaMa-Flood and the floodplain routine
//!   of HYPE fill the floodplain with the river water above the bankfull storage (Yamazaki et al.
//!   2011, Water Resources Research 47, W04501; Lindstroem et al. 2010, Hydrology Research 41,
//!   295-319); the share `a` stands for the part of the overbank flow that is held in still water
//!   instead of being conveyed downstream over the floodplain (`a = 1` for a polder whose inlet
//!   takes the whole flow above the opening flow).
//! - **Threshold**: for a reconnected floodplain the bankfull flow, about the 1.5-year flood of
//!   the annual maximum series (Leopold, Wolman and Miller 1964, Fluvial Processes in
//!   Geomorphology; Williams 1978, Water Resources Research 14, 1141-1154, found a wide spread
//!   around it); for a polder the opening flow of its operation rule. The game sets both from the
//!   flood statistics of the unit.
//! - **Return**: once the river is below the threshold the store drains back as a linear reservoir
//!   with time constant `release_days` (the outflow rule of the SWAT impoundments, Neitsch et al.
//!   2011, section 8:1.2, as in [`crate::wetland`]), never so much that the river rises above the
//!   threshold again. The last centimetre of mean depth drains on one day, so that the store does
//!   empty (a linear reservoir alone never does) and the flooded days count real inundation.
//! - **Losses**: the flooded part of the area is `A * S / S_max` (flooded area proportional to the
//!   stored volume, a prismatic floodplain); it loses open-water evaporation and seepage through
//!   its bed at `seepage_mm_day` to the groundwater below. Seepage is held as pending recharge and
//!   handed to the aquifer (or the conceptual lower zone) on the next day by
//!   [`crate::basin::Basin`], because the aquifer of a day is stepped before the routing.
//!
//! The floodplain is land of the unit; rain on it is counted by the unit's land column, so the
//! store has no precipitation term. Its water counts in [`crate::river::RiverNetwork::total_storage`].

/// Seconds per day.
const DAY_S: f64 = 86_400.0;

/// Mean depth below which the remaining water drains back at once, m.
const RESIDUAL_DEPTH_M: f64 = 0.01;

/// Parameters of one floodplain or polder.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloodplainParams {
    /// Connected area that the river can flood, m2.
    pub area_m2: f64,
    /// Mean water depth over the area when the store is full, m.
    pub max_depth_m: f64,
    /// River flow above which water spills into the store, m3/s.
    pub threshold_m3s: f64,
    /// Share of the overbank volume that the store takes, 0 to 1.
    pub inflow_share: f64,
    /// Time constant of the return flow to the river, days.
    pub release_days: f64,
    /// Seepage through the flooded bed to the groundwater, mm per day over the flooded area.
    pub seepage_mm_day: f64,
}

impl FloodplainParams {
    /// Storage at full depth, m3.
    pub fn capacity_m3(&self) -> f64 {
        self.area_m2.max(0.0) * self.max_depth_m.max(0.0)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.area_m2 >= 0.0
            && self.max_depth_m >= 0.0
            && self.threshold_m3s >= 0.0
            && (0.0..=1.0).contains(&self.inflow_share)
            && self.release_days >= 1.0
            && self.seepage_mm_day >= 0.0)
        {
            return Err("floodplain parameter out of range".into());
        }
        Ok(())
    }
}

/// A floodplain store with its state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Floodplain {
    pub params: FloodplainParams,
    /// Water on the floodplain, m3.
    pub storage_m3: f64,
    /// Seepage of the last day not yet handed to the groundwater, m3.
    pub pending_seepage_m3: f64,
    /// Days with water on the floodplain since the store was made (habitat indicator).
    pub flooded_days: u32,
    /// Days stepped since the store was made (the period of `flooded_days`).
    pub days: u32,
}

/// Exchanges of one floodplain on one day, m3.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloodplainDay {
    /// Taken from the river.
    pub inflow_m3: f64,
    /// Given back to the river.
    pub release_m3: f64,
    pub evaporation_m3: f64,
    /// Seepage of the day (handed to the groundwater on the next day).
    pub seepage_m3: f64,
}

impl Floodplain {
    /// An empty floodplain.
    pub fn new(params: FloodplainParams) -> Self {
        Self {
            params,
            storage_m3: 0.0,
            pending_seepage_m3: 0.0,
            flooded_days: 0,
            days: 0,
        }
    }

    /// Mean flooded days per year since the store was made (365.25 days a year); `None` before
    /// a whole season (90 days) has passed, when the mean says nothing yet.
    pub fn flooded_days_per_year(&self) -> Option<f64> {
        (self.days >= 90).then(|| f64::from(self.flooded_days) * 365.25 / f64::from(self.days))
    }

    /// Water held: the store plus the pending seepage, m3.
    pub fn water_m3(&self) -> f64 {
        self.storage_m3 + self.pending_seepage_m3
    }

    /// Flooded area at the present storage, m2.
    pub fn flooded_area_m2(&self) -> f64 {
        let cap = self.params.capacity_m3();
        if cap <= 0.0 {
            return 0.0;
        }
        self.params.area_m2 * (self.storage_m3 / cap).clamp(0.0, 1.0)
    }

    /// Hands over the pending seepage, m3.
    pub fn take_seepage(&mut self) -> f64 {
        std::mem::take(&mut self.pending_seepage_m3)
    }

    /// Replaces the parameters and keeps the stored water up to the new capacity; returns the
    /// water above it (m3), which the caller puts back into the river.
    pub fn set_params(&mut self, params: FloodplainParams) -> f64 {
        self.params = params;
        let cap = self.params.capacity_m3();
        let excess = (self.storage_m3 - cap).max(0.0);
        self.storage_m3 -= excess;
        excess
    }

    /// One day: `river_m3` is the routed outflow volume of the reach, `evaporation_mm` the
    /// open-water evaporation of the day. Returns the outflow volume after the exchange and the
    /// exchanges. Water is conserved: `river_m3 + storage_before = out + storage_after +
    /// evaporation + seepage`.
    pub fn step(&mut self, river_m3: f64, evaporation_mm: f64) -> (f64, FloodplainDay) {
        let mut day = FloodplainDay::default();
        let p = &self.params;
        // Losses of the water standing on the floodplain.
        let area = self.flooded_area_m2();
        day.seepage_m3 = (p.seepage_mm_day * 1e-3 * area).min(self.storage_m3);
        self.storage_m3 -= day.seepage_m3;
        day.evaporation_m3 = (evaporation_mm.max(0.0) * 1e-3 * area).min(self.storage_m3);
        self.storage_m3 -= day.evaporation_m3;
        self.pending_seepage_m3 += day.seepage_m3;
        // Exchange with the river.
        let river_m3 = river_m3.max(0.0);
        let threshold_m3 = p.threshold_m3s * DAY_S;
        let mut out = river_m3;
        if river_m3 > threshold_m3 {
            let free = (p.capacity_m3() - self.storage_m3).max(0.0);
            day.inflow_m3 = (p.inflow_share * (river_m3 - threshold_m3)).min(free);
            self.storage_m3 += day.inflow_m3;
            out -= day.inflow_m3;
        } else if self.storage_m3 > 0.0 {
            let drain = self.storage_m3 * (1.0 - (-1.0 / p.release_days).exp());
            day.release_m3 = drain.min(threshold_m3 - river_m3).max(0.0);
            self.storage_m3 -= day.release_m3;
            out += day.release_m3;
        }
        if self.storage_m3 < RESIDUAL_DEPTH_M * p.area_m2 && river_m3 <= threshold_m3 {
            // The last centimetre runs back through the channels on the same day (a linear
            // reservoir would never quite empty the floodplain).
            out += self.storage_m3;
            day.release_m3 += self.storage_m3;
            self.storage_m3 = 0.0;
        }
        if self.storage_m3 > 0.0 {
            self.flooded_days += 1;
        }
        self.days += 1;
        (out, day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> FloodplainParams {
        FloodplainParams {
            area_m2: 1.0e6,
            max_depth_m: 1.0,
            threshold_m3s: 10.0,
            inflow_share: 0.5,
            release_days: 5.0,
            seepage_mm_day: 20.0,
        }
    }

    #[test]
    fn water_is_conserved_and_stores_stay_in_bounds() {
        let mut f = Floodplain::new(params());
        let (mut input, mut output) = (0.0, 0.0);
        for d in 0..400 {
            let q = 5.0 + 40.0 * ((d as f64) * 0.13).sin().max(0.0).powi(3);
            let river = q * DAY_S;
            let (out, day) = f.step(river, 3.0);
            input += river;
            output += out + day.evaporation_m3 + f.take_seepage();
            assert!(f.storage_m3 >= 0.0 && f.storage_m3 <= f.params.capacity_m3() + 1e-6);
            assert!(out >= 0.0);
        }
        let error = input - output - f.water_m3();
        assert!(error.abs() < 1e-6 * input, "balance error {error} m3");
    }

    #[test]
    fn below_the_threshold_nothing_happens() {
        let mut f = Floodplain::new(params());
        let river = 9.0 * DAY_S;
        let (out, day) = f.step(river, 3.0);
        assert_eq!(out, river);
        assert_eq!(day, FloodplainDay::default());
    }

    /// The overbank volume is shared by `inflow_share` until the store is full: with a share of 1
    /// (a polder) the outflow is held exactly at the opening flow while there is room.
    #[test]
    fn a_polder_caps_the_flow_at_its_opening_flow_until_full() {
        let mut f = Floodplain::new(FloodplainParams {
            inflow_share: 1.0,
            max_depth_m: 2.0,
            seepage_mm_day: 0.0,
            ..params()
        });
        // 30 m3/s for a day: 20 m3/s above the opening flow = 1.728e6 m3, room for 2e6 m3.
        let (out, day) = f.step(30.0 * DAY_S, 0.0);
        assert!((out / DAY_S - 10.0).abs() < 1e-9, "{}", out / DAY_S);
        assert!((day.inflow_m3 - 20.0 * DAY_S).abs() < 1e-6);
        // The next day only 0.272e6 m3 of room is left.
        let (out, day) = f.step(30.0 * DAY_S, 0.0);
        assert!((day.inflow_m3 - (2.0e6 - 20.0 * DAY_S)).abs() < 1e-3);
        assert!(out / DAY_S > 26.0);
    }

    /// After the flood the store empties as a linear reservoir: the release of a day is
    /// `S (1 - exp(-1 / T))` while the river has room below the threshold.
    #[test]
    fn the_return_flow_is_a_linear_reservoir() {
        let mut f = Floodplain::new(FloodplainParams {
            seepage_mm_day: 0.0,
            ..params()
        });
        f.storage_m3 = 5.0e5;
        let (out, day) = f.step(0.0, 0.0);
        let expected = 5.0e5 * (1.0 - (-1.0f64 / 5.0).exp());
        assert!((day.release_m3 - expected).abs() < 1e-6);
        assert!((out - expected).abs() < 1e-6);
        // The release never lifts the river above the threshold.
        f.storage_m3 = 5.0e5;
        let (out, _) = f.step(9.99 * DAY_S, 0.0);
        assert!(out <= 10.0 * DAY_S + 1e-6);
    }

    #[test]
    fn standing_water_seeps_and_evaporates_over_the_flooded_area() {
        let mut f = Floodplain::new(params());
        f.storage_m3 = 5.0e5; // half full: 0.5 km2 flooded
        let (_, day) = f.step(10.0 * DAY_S, 4.0);
        assert!((day.seepage_m3 - 0.02 * 5.0e5).abs() < 1e-6);
        assert!((day.evaporation_m3 - 0.004 * 5.0e5).abs() < 1e-6);
        assert!((f.take_seepage() - day.seepage_m3).abs() < 1e-9);
        assert_eq!(f.pending_seepage_m3, 0.0);
    }

    /// The flooded days count the days that end with water on the store; their yearly mean is
    /// given only after a season, and new parameters keep the counters.
    #[test]
    fn flooded_days_per_year_count_the_days_with_water() {
        let mut f = Floodplain::new(params());
        // 100 days: a flood on day 0 and day 50, low flow otherwise; the store empties in between.
        for d in 0..100 {
            let q = if d % 50 == 0 { 40.0 } else { 2.0 };
            f.step(q * DAY_S, 0.0);
            if d == 50 {
                assert!(f.flooded_days_per_year().is_none());
            }
        }
        assert_eq!(f.days, 100);
        assert!(
            f.flooded_days >= 10 && f.flooded_days < 80,
            "{}",
            f.flooded_days
        );
        let per_year = f.flooded_days_per_year().unwrap();
        assert!((per_year - f64::from(f.flooded_days) * 3.6525).abs() < 1e-9);
        f.set_params(params());
        assert_eq!(f.days, 100);
        // Below the threshold all year: never flooded.
        let mut dry = Floodplain::new(params());
        for _ in 0..365 {
            dry.step(1.0 * DAY_S, 0.0);
        }
        assert_eq!(dry.flooded_days_per_year(), Some(0.0));
    }

    #[test]
    fn a_smaller_store_returns_the_water_above_its_capacity() {
        let mut f = Floodplain::new(params());
        f.storage_m3 = 8.0e5;
        let excess = f.set_params(FloodplainParams {
            area_m2: 5.0e5,
            ..params()
        });
        assert!((excess - 3.0e5).abs() < 1e-6);
        assert!((f.storage_m3 - 5.0e5).abs() < 1e-6);
    }
}
