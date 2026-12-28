//! River routing through a network of reaches, one per unit catchment.
//!
//! Each reach is a linear reservoir with storage coefficient k = L / v (reach length over
//! flow velocity). Over one day with constant inflow I (m3/s) the storage S follows the
//! exact solution S(t) = S0 e^(-t/k) + I k (1 - e^(-t/k)), so the outflow volume is
//! S0 + I dt - S(dt) and storage can never become negative. Reaches are processed
//! upstream first, so water can pass several short reaches in one day. This is the
//! linear-reservoir routing used in many global hydrological models (for example the
//! river routing of WaterGAP, Doell et al. 2003, Journal of Hydrology 270, 105-134);
//! a Muskingum-Cunge or kinematic-wave scheme can replace it later.
//!
//! A reach can end in a lake or reservoir ([`crate::lakes::Waterbody`]), which then
//! regulates what leaves the reach; withdrawals and return flows enter per reach. A reach can
//! have a connected floodplain or retention polder ([`crate::floodplain`]) that takes the flow
//! above a threshold and gives it back after the flood; it acts after the reach's routing and
//! before the water body.

use crate::channel::{ChannelRouting, RouteBatch, SUBSTEPS, independent_run};
use crate::floodplain::Floodplain;
use crate::lakes::{self, Waterbody};

/// One reach of the network.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reach {
    /// Index of the downstream reach, `None` at the network outlet.
    pub downstream: Option<usize>,
    /// Local catchment area draining into this reach, km2.
    pub area_km2: f64,
    /// Reach length to the next outlet, km.
    pub length_km: f64,
}

/// Exponent of the mean flow velocity on the mean discharge in the downstream direction of a river
/// system: `v ~ Q^m`, `m = 0.1` (Leopold and Maddock 1953, The hydraulic geometry of stream channels
/// and some physiographic implications, USGS Professional Paper 252, downstream relations, with
/// width `b = 0.5` and depth `f = 0.4`).
pub const DOWNSTREAM_VELOCITY_EXPONENT: f64 = 0.1;

/// Flow velocity of a reach with `upstream_km2` of upstream area, m/s, from a velocity `v_ms`
/// that holds at `reference_km2` (a donor's calibrated velocity at its gauge catchment), by the
/// downstream hydraulic geometry with mean discharge in proportion to the upstream area:
/// `v (A / A_ref)^0.1` for larger reaches ([`DOWNSTREAM_VELOCITY_EXPONENT`]); reaches up to
/// `reference_km2` keep `v_ms`, so a donor's own catchment runs as calibrated.
pub fn downstream_velocity(v_ms: f64, upstream_km2: f64, reference_km2: f64) -> f64 {
    if reference_km2 > 0.0 && upstream_km2 > reference_km2 {
        v_ms * (upstream_km2 / reference_km2).powf(DOWNSTREAM_VELOCITY_EXPONENT)
    } else {
        v_ms
    }
}

/// Upstream area of every reach's unit (its own area plus all units draining into it), km2.
pub fn upstream_areas(reaches: &[Reach]) -> Vec<f64> {
    let mut total: Vec<f64> = reaches.iter().map(|r| r.area_km2).collect();
    for reach in reaches {
        let mut next = reach.downstream;
        let mut steps = 0;
        while let Some(d) = next {
            total[d] += reach.area_km2;
            next = reaches[d].downstream;
            steps += 1;
            if steps > reaches.len() {
                break; // a cycle; RiverNetwork::new refuses it later
            }
        }
    }
    total
}

/// Velocity of every reach of a network from one velocity `v_ms` at `reference_km2`
/// ([`downstream_velocity`] with each reach's upstream area).
pub fn downstream_velocities(reaches: &[Reach], v_ms: f64, reference_km2: f64) -> Vec<f64> {
    upstream_areas(reaches)
        .into_iter()
        .map(|a| downstream_velocity(v_ms, a, reference_km2))
        .collect()
}

/// Network state: reaches in upstream-first order and their storage.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RiverNetwork {
    pub reaches: Vec<Reach>,
    /// Water stored in each reach, m3.
    pub storage: Vec<f64>,
    /// Lake or reservoir at the outlet of each reach, if any ([`crate::lakes`]).
    pub waterbodies: Vec<Option<Waterbody>>,
    /// Flow velocity of every reach, m/s; `None` uses the velocity passed to
    /// [`RiverNetwork::step_with`] for all reaches. A model assembled from catchments with
    /// different calibrated velocities sets it ([`crate::assembly`]).
    pub reach_velocity_ms: Option<Vec<f64>>,
    /// Floodplain beside each reach, if any ([`crate::floodplain`]). Empty: none.
    pub floodplains: Vec<Option<Floodplain>>,
    /// Controlled retention polder beside each reach, if any (the same store with a higher
    /// threshold, stepped after the floodplain). Empty: none.
    pub polders: Vec<Option<Floodplain>>,
    /// Muskingum-Cunge routing of the large reaches ([`crate::channel`]); `None`: every reach is
    /// a linear reservoir.
    pub channel: Option<ChannelRouting>,
    /// Share of the reach's routed outflow that passes through its water body, 0 to 1 (empty:
    /// all of it). A lake or reservoir on a side stream of its unit takes only the share of its
    /// own catchment ([`RiverNetwork::set_waterbody_share`]); the rest bypasses it.
    pub waterbody_share: Vec<f64>,
    /// Transfer tunnels in service ([`crate::diversion`]).
    pub diversions: Vec<crate::diversion::Diversion>,
    /// Diverted water in transit to every reach, delivered on the next day, m3 (empty: none).
    pub diverted_pending_m3: Vec<f64>,
    /// Water in the local store of every reach, m3 (empty: none; see
    /// [`RiverNetwork::set_local_store`]).
    #[serde(default)]
    pub local_store_m3: Vec<f64>,
    /// Reference discharge of the channel taken from the run itself
    /// ([`RiverNetwork::set_reference_after`]); `None` once taken or without.
    #[serde(default)]
    pub auto_reference: Option<AutoReference>,
    order: Vec<usize>,
}

/// The mean outflow of the first days of a run as the reference discharge of the channel, for
/// runs without a spin-up (a catchment calibration, whose first year is its warm-up).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AutoReference {
    /// Days to average.
    pub days: u32,
    /// Days averaged so far.
    pub seen: u32,
    /// Sum of the daily mean outflow of every reach so far, m3/s.
    pub sum_m3s: Vec<f64>,
}

/// Exponent of the mean flow velocity on the discharge at a station, `v ~ Q^m`, `m = 0.34` (Leopold and
/// Maddock 1953, USGS Professional Paper 252, average at-a-station relations, with width `b = 0.26` and
/// depth `f = 0.40`).
pub const STATION_VELOCITY_EXPONENT: f64 = 0.34;

/// Steps per day of a local store whose velocity follows its flow.
const LOCAL_STEPS: usize = 6;

/// One day of the local store of a reach: `storage_m3` takes `runoff_m3` evenly over the day and gives
/// back the returned volume, m3. `k_s` is the storage coefficient (length over the velocity of the
/// parameter set). With `exponent = 0` or no reference flow the store is linear. Otherwise the velocity
/// grows with the store's outflow, `v = v_set (Q / Q_ref)^m`, so `S = k Q_ref^m Q^(1-m)`: a flood leaves
/// the hillslopes and small channels faster than the mean flow does. The store is solved in
/// [`LOCAL_STEPS`] steps, each linear with the coefficient `S / Q` of its start (after half its inflow),
/// so it never falls below zero and keeps the water exactly.
pub fn local_store_day(
    storage_m3: &mut f64,
    runoff_m3: f64,
    k_s: f64,
    exponent: f64,
    reference_m3s: f64,
) -> f64 {
    let linear = |s0: f64, inflow: f64, k: f64, dt: f64| {
        let decay = (-dt / k).exp();
        let s1 = s0 * decay + inflow / dt * k * (1.0 - decay);
        (s0 + inflow - s1).max(0.0)
    };
    if exponent <= 0.0 || reference_m3s <= 0.0 {
        let out = linear(*storage_m3, runoff_m3, k_s, DAY_S);
        *storage_m3 = *storage_m3 + runoff_m3 - out;
        return out;
    }
    let m = exponent.min(0.9);
    let dt = DAY_S / LOCAL_STEPS as f64;
    let inflow = runoff_m3 / LOCAL_STEPS as f64;
    let mut total = 0.0;
    for _ in 0..LOCAL_STEPS {
        // Q / Q_ref = (S / (k Q_ref))^(1/(1-m)), so S / Q = k (S / (k Q_ref))^(-m/(1-m)).
        let relative = (*storage_m3 + 0.5 * inflow) / (k_s * reference_m3s);
        let k = k_s * relative.clamp(1e-3, 1e6).powf(-m / (1.0 - m));
        let out = linear(*storage_m3, inflow, k.max(1.0), dt).min(*storage_m3 + inflow);
        *storage_m3 = *storage_m3 + inflow - out;
        total += out;
    }
    total
}

/// Exchanges of one reach on one day besides its local runoff.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReachInput {
    /// Precipitation on a water body at the reach outlet, mm.
    pub precip_mm: f64,
    /// Open-water evaporation from that water body, mm.
    pub evaporation_mm: f64,
    /// Requested withdrawal from the reach (or its water body), m3.
    pub withdrawal_m3: f64,
    /// Downstream demand a reservoir is asked to release for, m3.
    pub demand_m3: f64,
    /// Return flow entering the reach (effluent, irrigation return), m3.
    pub return_m3: f64,
    /// Water entering from outside the modelled network ([`crate::boundary`]), m3.
    pub boundary_m3: f64,
}

/// Result of one day of the network.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RiverDay {
    /// Mean outflow of every reach (after water bodies and withdrawals), m3/s.
    pub outflow: Vec<f64>,
    /// Withdrawal actually supplied per reach, m3.
    pub withdrawn_m3: Vec<f64>,
    /// Water-body evaporation and precipitation per reach, m3.
    pub evaporation_m3: Vec<f64>,
    pub precipitation_m3: Vec<f64>,
    /// Water in the reach and its water body at the start and end of the day, m3.
    pub storage_start_m3: Vec<f64>,
    pub storage_end_m3: Vec<f64>,
    /// Local inflow (runoff of the reach's own catchment plus return flow), m3.
    pub local_inflow_m3: Vec<f64>,
    /// Water body at the reach outlet (zeros without one): volume that arrived from the
    /// reach, and its storage at the start and end of the day, m3. The reach's own storage
    /// is `storage_*_m3` minus these.
    pub body_inflow_m3: Vec<f64>,
    pub body_storage_start_m3: Vec<f64>,
    pub body_storage_end_m3: Vec<f64>,
    /// Floodplain and polder exchanges per reach (zeros without one), m3: taken from the river, given back,
    /// evaporated and seeped to the groundwater. `storage_*_m3` do not include the floodplain;
    /// the reach's routed outflow is `outflow (or body inflow) + floodplain_inflow -
    /// floodplain_release`.
    pub floodplain_inflow_m3: Vec<f64>,
    pub floodplain_release_m3: Vec<f64>,
    pub floodplain_evaporation_m3: Vec<f64>,
    pub floodplain_seepage_m3: Vec<f64>,
    /// Water taken by transfer tunnels from each reach, m3.
    pub diverted_out_m3: Vec<f64>,
    /// Water delivered by transfer tunnels to each reach (or its water body), m3.
    pub diverted_in_m3: Vec<f64>,
}

/// Seconds per day.
const DAY_S: f64 = 86_400.0;

/// Sub-step outflow of a reach without Muskingum-Cunge routing.
const NO_SHAPE: [f64; SUBSTEPS] = [0.0; SUBSTEPS];

impl RiverNetwork {
    /// Builds the network; panics if the downstream links contain a cycle.
    pub fn new(reaches: Vec<Reach>) -> Self {
        let n = reaches.len();
        let mut inflows = vec![0usize; n];
        for r in &reaches {
            if let Some(d) = r.downstream {
                inflows[d] += 1;
            }
        }
        let mut order: Vec<usize> = (0..n).filter(|&i| inflows[i] == 0).collect();
        let mut k = 0;
        while k < order.len() {
            if let Some(d) = reaches[order[k]].downstream {
                inflows[d] -= 1;
                if inflows[d] == 0 {
                    order.push(d);
                }
            }
            k += 1;
        }
        assert_eq!(order.len(), n, "river network contains a cycle");
        Self {
            waterbodies: vec![None; n],
            storage: vec![0.0; n],
            reach_velocity_ms: None,
            floodplains: Vec::new(),
            polders: Vec::new(),
            channel: None,
            waterbody_share: Vec::new(),
            diversions: Vec::new(),
            diverted_pending_m3: Vec::new(),
            local_store_m3: Vec::new(),
            auto_reference: None,
            reaches,
            order,
        }
    }

    /// Reach indices in upstream-first order (every reach before its downstream reach).
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Total water in the river network, m3.
    pub fn total_storage(&self) -> f64 {
        let bodies: f64 = self
            .waterbodies
            .iter()
            .flatten()
            .map(Waterbody::storage_m3)
            .sum();
        let plains: f64 = self
            .floodplains
            .iter()
            .chain(&self.polders)
            .flatten()
            .map(Floodplain::water_m3)
            .sum();
        self.storage.iter().sum::<f64>()
            + bodies
            + plains
            + self.diverted_pending_m3.iter().sum::<f64>()
            + self.local_store_m3.iter().sum::<f64>()
    }

    /// Water in the local store of reach `i`, m3 (0 without one).
    pub fn local_store(&self, i: usize) -> f64 {
        self.local_store_m3.get(i).copied().unwrap_or(0.0)
    }

    /// Puts a transfer tunnel in service (from the next step on).
    pub fn add_diversion(&mut self, d: crate::diversion::Diversion) {
        assert!(d.from < self.reaches.len() && d.to < self.reaches.len());
        if self.diverted_pending_m3.len() != self.reaches.len() {
            self.diverted_pending_m3 = vec![0.0; self.reaches.len()];
        }
        self.diversions.push(d);
    }

    /// Floodplain of `reach`, if any.
    pub fn floodplain(&self, reach: usize) -> Option<&Floodplain> {
        self.floodplains.get(reach).and_then(Option::as_ref)
    }

    /// Polder of `reach`, if any.
    pub fn polder(&self, reach: usize) -> Option<&Floodplain> {
        self.polders.get(reach).and_then(Option::as_ref)
    }

    /// Sets the floodplain of `reach` (`None` removes it). An existing floodplain keeps its
    /// water up to the new capacity; water above it, and all water of a removed floodplain,
    /// goes back into the reach.
    pub fn set_floodplain(
        &mut self,
        reach: usize,
        params: Option<crate::floodplain::FloodplainParams>,
    ) {
        let n = self.reaches.len();
        Self::set_store(&mut self.floodplains, &mut self.storage, n, reach, params);
    }

    /// Sets the retention polder of `reach` (`None` removes it), as [`Self::set_floodplain`].
    pub fn set_polder(
        &mut self,
        reach: usize,
        params: Option<crate::floodplain::FloodplainParams>,
    ) {
        let n = self.reaches.len();
        Self::set_store(&mut self.polders, &mut self.storage, n, reach, params);
    }

    fn set_store(
        stores: &mut Vec<Option<Floodplain>>,
        storage: &mut [f64],
        n: usize,
        reach: usize,
        params: Option<crate::floodplain::FloodplainParams>,
    ) {
        if stores.len() != n {
            *stores = vec![None; n];
        }
        match (params, stores[reach].as_mut()) {
            (Some(p), Some(f)) => storage[reach] += f.set_params(p),
            (Some(p), None) => stores[reach] = Some(Floodplain::new(p)),
            (None, _) => {
                if let Some(f) = stores[reach].take() {
                    storage[reach] += f.water_m3();
                }
            }
        }
    }

    /// Hands over the pending seepage of the floodplains and polders of every reach, m3 (empty
    /// without either).
    pub fn take_floodplain_seepage(&mut self) -> Vec<f64> {
        if self.floodplains.is_empty() && self.polders.is_empty() {
            return Vec::new();
        }
        let n = self.reaches.len();
        let mut out = vec![0.0; n];
        for stores in [&mut self.floodplains, &mut self.polders] {
            for (o, f) in out.iter_mut().zip(stores.iter_mut()) {
                *o += f.as_mut().map_or(0.0, Floodplain::take_seepage);
            }
        }
        out
    }

    /// Places a lake or reservoir at the outlet of `reach` (for example when the player
    /// builds a dam). The topological order is unchanged, so no rebuild is needed.
    pub fn set_waterbody(&mut self, reach: usize, body: Waterbody) {
        self.waterbodies[reach] = Some(body);
    }

    /// Sets the share of the routed outflow of `reach` that passes through its water body
    /// (clamped to 0..1; 1 for a body on the reach's main river). The water body sits at the
    /// reach outlet; a body on a side stream receives the share of its own catchment, the
    /// rest of the reach's water flows past it and joins its outflow.
    pub fn set_waterbody_share(&mut self, reach: usize, share: f64) {
        if self.waterbody_share.len() != self.reaches.len() {
            self.waterbody_share = vec![1.0; self.reaches.len()];
        }
        self.waterbody_share[reach] = share.clamp(0.0, 1.0);
    }

    /// Removes the water body at `reach` and returns the water it held, m3.
    pub fn remove_waterbody(&mut self, reach: usize) -> f64 {
        if let Some(s) = self.waterbody_share.get_mut(reach) {
            *s = 1.0;
        }
        self.waterbodies[reach]
            .take()
            .map_or(0.0, |b| b.storage_m3())
    }

    /// Advances one day. `local_runoff_mm[i]` is the runoff generated in reach `i`'s own
    /// catchment. Returns the mean outflow of every reach in m3/s.
    pub fn step(&mut self, local_runoff_mm: &[f64], velocity_ms: f64) -> Vec<f64> {
        let inputs = vec![ReachInput::default(); self.reaches.len()];
        self.step_with(local_runoff_mm, velocity_ms, &inputs, 1)
            .outflow
    }

    /// Advances one day with water bodies, withdrawals and return flows.
    ///
    /// Per reach, upstream first: inflow = local runoff + upstream outflow + return flow;
    /// the reach routes it as a linear reservoir; a water body at the outlet then stores
    /// and releases (and supplies the withdrawal), otherwise the withdrawal is taken from
    /// the routed outflow, never more than is there.
    pub fn step_with(
        &mut self,
        local_runoff_mm: &[f64],
        velocity_ms: f64,
        inputs: &[ReachInput],
        day_of_year: u32,
    ) -> RiverDay {
        let n = self.reaches.len();
        assert!(
            local_runoff_mm.len() == n && inputs.len() == n,
            "one value per reach"
        );
        let mut upstream_volume = vec![0.0; n];
        let mut day = RiverDay {
            outflow: vec![0.0; n],
            withdrawn_m3: vec![0.0; n],
            evaporation_m3: vec![0.0; n],
            precipitation_m3: vec![0.0; n],
            storage_start_m3: vec![0.0; n],
            storage_end_m3: vec![0.0; n],
            local_inflow_m3: vec![0.0; n],
            body_inflow_m3: vec![0.0; n],
            body_storage_start_m3: vec![0.0; n],
            body_storage_end_m3: vec![0.0; n],
            floodplain_inflow_m3: vec![0.0; n],
            floodplain_release_m3: vec![0.0; n],
            floodplain_evaporation_m3: vec![0.0; n],
            floodplain_seepage_m3: vec![0.0; n],
            diverted_out_m3: vec![0.0; n],
            diverted_in_m3: vec![0.0; n],
        };
        // Sub-step inflow hydrographs of the Muskingum-Cunge reaches (m3/s, SUBSTEPS per reach),
        // from the Muskingum-Cunge reaches upstream of them.
        let routed = |c: &Option<ChannelRouting>, i: usize| {
            c.as_ref()
                .is_some_and(|c| c.reaches.get(i).is_some_and(Option::is_some))
        };
        let any_routed = self
            .channel
            .as_ref()
            .is_some_and(|c| c.reaches.iter().any(Option::is_some));
        let mut hydrograph = vec![0.0; if any_routed { n * SUBSTEPS } else { 0 }];
        // Diverted water of yesterday arrives today; today's diversions arrive tomorrow.
        let arriving = if self.diversions.is_empty() {
            Vec::new()
        } else {
            std::mem::replace(&mut self.diverted_pending_m3, vec![0.0; n])
        };
        let arrive = |i: usize| arriving.get(i).copied().unwrap_or(0.0);
        let sub_s = DAY_S / SUBSTEPS as f64;
        let local_store = self.channel.as_ref().is_some_and(|c| c.local_store);
        if local_store && self.local_store_m3.len() != n {
            self.local_store_m3 = vec![0.0; n];
        }
        // Reaches that do not feed each other are computed side by side: first their inflow, then the
        // routing, then the outlet with what they pass on, each in the order of the network.
        let mut batch = RouteBatch::default();
        let mut linear_out = vec![0.0; n];
        let mut fed_in = vec![0; n];
        let (mut rest, mut run) = (self.order.as_slice(), 0);
        while !rest.is_empty() {
            run += 1;
            let downstream = |i: usize| self.reaches[i].downstream;
            let (now, after) = rest.split_at(independent_run(rest, downstream, &mut fed_in, run));
            rest = after;
            batch.clear();
            for &i in now {
                let reach = &self.reaches[i];
                let input = &inputs[i];
                // mm over km2 to m3: 1 mm * 1 km2 = 1000 m3.
                let mut runoff = local_runoff_mm[i].max(0.0) * reach.area_km2 * 1000.0;
                let reach_velocity_ms = self
                    .reach_velocity_ms
                    .as_ref()
                    .map_or(velocity_ms, |v| v[i]);
                if local_store && routed(&self.channel, i) {
                    // The runoff of the reach's own catchment passes its local store, a linear
                    // reservoir with the calibrated velocity (hillslope and small channels), before
                    // it joins the channel; the channel carries the water from upstream.
                    let k = (reach.length_km * 1000.0 / reach_velocity_ms.max(1e-6)).max(1.0);
                    let (exponent, reference) = (self.channel.as_ref())
                        .and_then(|c| c.local_velocity.as_ref())
                        .and_then(|v| Some((v.exponent, *v.reference_m3s.get(i)?)))
                        .unwrap_or((0.0, 0.0));
                    runoff = local_store_day(
                        &mut self.local_store_m3[i],
                        runoff,
                        k,
                        exponent,
                        reference,
                    );
                }
                let local = runoff + input.return_m3.max(0.0) + input.boundary_m3.max(0.0);
                let routed_in: f64 = if any_routed {
                    hydrograph[i * SUBSTEPS..(i + 1) * SUBSTEPS]
                        .iter()
                        .sum::<f64>()
                        * sub_s
                } else {
                    0.0
                };
                // Diverted water enters the water body directly, or the reach without one.
                day.diverted_in_m3[i] = arrive(i);
                let to_reach = if self.waterbodies[i].is_none() {
                    arrive(i)
                } else {
                    0.0
                };
                let local = local + to_reach;
                let inflow_volume = local + upstream_volume[i] + routed_in;
                day.local_inflow_m3[i] = local;
                day.storage_start_m3[i] = self.storage[i]
                    + self.waterbodies[i]
                        .as_ref()
                        .map_or(0.0, Waterbody::storage_m3);
                if routed(&self.channel, i) {
                    // Muskingum-Cunge reach: the day's even inflow plus the hydrographs of the
                    // routed reaches upstream.
                    let even = (local + upstream_volume[i]) / DAY_S;
                    let mut inflow = [even; SUBSTEPS];
                    for (q, h) in inflow
                        .iter_mut()
                        .zip(&hydrograph[i * SUBSTEPS..(i + 1) * SUBSTEPS])
                    {
                        *q += h;
                    }
                    batch.push(i, inflow);
                } else {
                    let inflow_rate = inflow_volume / DAY_S;
                    let k = (reach.length_km * 1000.0 / reach_velocity_ms.max(1e-6)).max(1.0);
                    let decay = (-DAY_S / k).exp();
                    let s0 = self.storage[i];
                    let s1 = s0 * decay + inflow_rate * k * (1.0 - decay);
                    let out = (s0 + inflow_volume - s1).max(0.0);
                    self.storage[i] = s0 + inflow_volume - out;
                    linear_out[i] = out;
                }
            }
            if let Some(c) = self.channel.as_mut() {
                batch.route(&mut c.reaches, &mut self.storage);
            }
            let mut place = 0;
            for &i in now {
                let (reach, input) = (&self.reaches[i], &inputs[i]);
                let (mut out_volume, shape) = if routed(&self.channel, i) {
                    place += 1;
                    batch.result(place - 1)
                } else {
                    (linear_out[i], &NO_SHAPE)
                };
                let routed_out = out_volume;
                for store in [self.floodplains.get_mut(i), self.polders.get_mut(i)] {
                    if let Some(plain) = store.and_then(Option::as_mut) {
                        let (out, fd) = plain.step(out_volume, input.evaporation_mm);
                        out_volume = out;
                        day.floodplain_inflow_m3[i] += fd.inflow_m3;
                        day.floodplain_release_m3[i] += fd.release_m3;
                        day.floodplain_evaporation_m3[i] += fd.evaporation_m3;
                        day.floodplain_seepage_m3[i] += fd.seepage_m3;
                    }
                }
                if let Some(body) = self.waterbodies[i].as_mut() {
                    // The outlet structure (water body and bypass) takes the reach's outflow; the
                    // quality boxes treat it as one outlet.
                    day.body_inflow_m3[i] = out_volume;
                    day.body_storage_start_m3[i] = body.storage_m3();
                    let share = self.waterbody_share.get(i).copied().unwrap_or(1.0);
                    let bypass = out_volume * (1.0 - share);
                    let o = body.step(
                        &lakes::Forcing {
                            inflow_m3: out_volume - bypass + arrive(i),
                            precip_mm: input.precip_mm,
                            evaporation_mm: input.evaporation_mm,
                            withdrawal_m3: input.withdrawal_m3,
                            demand_m3: input.demand_m3,
                        },
                        day_of_year,
                    );
                    out_volume = o.outflow_m3 + bypass;
                    day.withdrawn_m3[i] = o.withdrawal_m3;
                    day.evaporation_m3[i] = o.evaporation_m3;
                    day.precipitation_m3[i] = o.precipitation_m3;
                    day.body_storage_end_m3[i] = body.storage_m3();
                } else {
                    let taken = input.withdrawal_m3.max(0.0).min(out_volume);
                    out_volume -= taken;
                    day.withdrawn_m3[i] = taken;
                }
                for d in self.diversions.iter().filter(|d| d.from == i) {
                    let take = d.take_m3(out_volume);
                    out_volume -= take;
                    day.diverted_out_m3[i] += take;
                    self.diverted_pending_m3[d.to] += take;
                }
                day.outflow[i] = out_volume / DAY_S;
                day.storage_end_m3[i] = self.storage[i]
                    + self.waterbodies[i]
                        .as_ref()
                        .map_or(0.0, Waterbody::storage_m3);
                if let Some(d) = reach.downstream {
                    if routed(&self.channel, i)
                        && routed(&self.channel, d)
                        && self.waterbodies[i].is_none()
                        && routed_out > 0.0
                    {
                        // The hydrograph goes on, scaled by what the floodplain and withdrawals left.
                        let scale = out_volume / routed_out;
                        for (h, q) in hydrograph[d * SUBSTEPS..(d + 1) * SUBSTEPS]
                            .iter_mut()
                            .zip(shape)
                        {
                            *h += q * scale;
                        }
                    } else {
                        upstream_volume[d] += out_volume;
                    }
                }
            }
        }
        if let Some(a) = self.auto_reference.as_mut() {
            a.sum_m3s.resize(n, 0.0);
            for (s, q) in a.sum_m3s.iter_mut().zip(&day.outflow) {
                *s += q;
            }
            a.seen += 1;
            if a.seen >= a.days {
                let mean: Vec<f64> = a.sum_m3s.iter().map(|s| s / f64::from(a.seen)).collect();
                self.auto_reference = None;
                self.set_channel_reference(&mean);
            }
        }
        day
    }

    /// Routes the reaches with at least `min_upstream_km2` of upstream area by Muskingum-Cunge
    /// ([`crate::channel`]) once [`RiverNetwork::set_channel_reference`] gives their reference
    /// discharge; `None` routes every reach as a linear reservoir again. `outlet_elevation_m`
    /// is the outlet elevation of every reach (for the bed slopes).
    pub fn set_channel_routing(
        &mut self,
        min_upstream_km2: Option<f64>,
        outlet_elevation_m: &[f64],
    ) {
        self.channel =
            min_upstream_km2.map(|a| ChannelRouting::new(&self.reaches, outlet_elevation_m, a));
    }

    /// Sets the reference discharge of the channel ([`RiverNetwork::set_channel_reference`]) to
    /// the mean outflow of the next `days` days; until then the routed reaches are linear
    /// reservoirs. For runs without a spin-up.
    pub fn set_reference_after(&mut self, days: u32) {
        self.auto_reference = Some(AutoReference {
            days: days.max(1),
            seen: 0,
            sum_m3s: Vec::new(),
        });
    }

    /// With `on`, the runoff of the own catchment of every Muskingum-Cunge reach first passes a
    /// linear reservoir with the reach's calibrated velocity (its local store), and the channel
    /// routes only what arrives at it: the calibrated velocity then stands for the hillslope and
    /// the small channels of one unit, not for the travel of a flood through the units below.
    /// Nothing without [`RiverNetwork::set_channel_routing`]; with a threshold of 0 every reach
    /// is routed so.
    pub fn set_local_store(&mut self, on: bool) {
        if let Some(c) = self.channel.as_mut() {
            c.local_store = on;
        }
    }

    /// Lets the velocity of the local stores follow their flow with this exponent ([`local_store_day`]; 0:
    /// linear stores) from the next reference discharge on; nothing without
    /// [`RiverNetwork::set_channel_routing`].
    pub fn set_local_exponent(&mut self, exponent: f64) {
        if let Some(c) = self.channel.as_mut() {
            c.local_velocity = (exponent > 0.0).then(|| crate::channel::LocalVelocity {
                exponent,
                reference_m3s: Vec::new(),
            });
        }
    }

    /// Sets the Muskingum-Cunge parameters of the large reaches from their reference (mean)
    /// discharge, m3/s per reach; nothing without [`RiverNetwork::set_channel_routing`].
    pub fn set_channel_reference(&mut self, q_m3s: &[f64]) {
        if let Some(c) = self.channel.as_mut() {
            c.set_reference(&self.reaches, q_m3s, &self.storage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_grows_with_upstream_area_by_the_downstream_hydraulic_geometry() {
        assert_eq!(downstream_velocity(0.5, 100.0, 300.0), 0.5);
        assert_eq!(downstream_velocity(0.5, 300.0, 300.0), 0.5);
        // Ten times the area: 10^0.1 = 1.259 times the velocity.
        assert!((downstream_velocity(0.5, 3000.0, 300.0) - 0.5 * 1.258_925).abs() < 1e-6);
        assert_eq!(downstream_velocity(0.5, 3000.0, 0.0), 0.5);
    }

    /// Closed balance, no negative store, and the linear solution for the exponent 0.
    #[test]
    fn local_store_keeps_the_water_with_and_without_the_exponent() {
        for exponent in [0.0, STATION_VELOCITY_EXPONENT, 0.8] {
            let (mut store, mut given, mut returned) = (0.0, 0.0, 0.0);
            for day in 0..400 {
                let runoff = [0.0, 1e5, 0.0, 4e7, 3.0][day % 5];
                given += runoff;
                let out = local_store_day(&mut store, runoff, 1.2 * DAY_S, exponent, 5.0);
                assert!(out >= 0.0 && store >= 0.0, "{out} {store}");
                returned += out;
            }
            assert!((given - returned - store).abs() < 1e-6 * given);
        }
        let mut store = 1e6;
        let out = local_store_day(&mut store, 0.0, DAY_S, 0.0, 5.0);
        assert!((out - 1e6 * (1.0 - (-1.0f64).exp())).abs() < 1e-6);
    }

    /// At a steady flow the store holds the travel time of `v ~ Q^m` (Leopold and Maddock 1953): `k` at the
    /// reference flow, `k 10^-0.34 = 0.457 k` at ten times of it.
    #[test]
    fn local_store_velocity_follows_the_at_a_station_relation() {
        let k = 1.5 * DAY_S;
        for (relative, expected) in [(1.0, 1.0), (10.0, 0.457_088)] {
            let q = 4.0 * relative;
            let mut store = 0.0;
            for _ in 0..400 {
                local_store_day(&mut store, q * DAY_S, k, STATION_VELOCITY_EXPONENT, 4.0);
            }
            let travel = store / q / k;
            // The coefficient is taken after half the inflow of a step: within 4 %.
            assert!(
                (travel / expected - 1.0).abs() < 0.04,
                "{travel} {expected}"
            );
        }
    }

    /// Two headwater reaches joining into one outlet reach.
    fn y_network() -> RiverNetwork {
        RiverNetwork::new(vec![
            Reach {
                downstream: Some(2),
                area_km2: 10.0,
                length_km: 3.0,
            },
            Reach {
                downstream: Some(2),
                area_km2: 20.0,
                length_km: 5.0,
            },
            Reach {
                downstream: None,
                area_km2: 5.0,
                length_km: 2.0,
            },
        ])
    }

    #[test]
    fn mass_is_conserved() {
        let mut net = y_network();
        let (mut input, mut output) = (0.0, 0.0);
        for day in 0..200 {
            let runoff = [(day % 7) as f64, 2.0, if day < 50 { 10.0 } else { 0.0 }];
            input += runoff
                .iter()
                .zip(&net.reaches)
                .map(|(r, x)| r * x.area_km2 * 1000.0)
                .sum::<f64>();
            output += net.step(&runoff, 0.5)[2] * DAY_S;
        }
        let error = input - output - net.total_storage();
        assert!(error.abs() < 1e-3 * input, "balance error {error} m3");
    }

    #[test]
    fn steady_input_gives_steady_outflow_equal_to_input() {
        let mut net = y_network();
        let runoff = [1.0, 1.0, 1.0];
        let mut q = 0.0;
        for _ in 0..365 {
            q = net.step(&runoff, 1.0)[2];
        }
        let expected = 35.0 * 1000.0 / DAY_S; // 1 mm/day over 35 km2
        assert!((q - expected).abs() < 1e-9, "q {q}, expected {expected}");
    }

    #[test]
    fn slower_rivers_attenuate_a_flood_peak() {
        let peak = |velocity: f64| {
            let mut net = RiverNetwork::new(vec![
                Reach {
                    downstream: Some(1),
                    area_km2: 100.0,
                    length_km: 60.0,
                },
                Reach {
                    downstream: None,
                    area_km2: 1.0,
                    length_km: 60.0,
                },
            ]);
            (0..30)
                .map(|day| net.step(&[if day == 0 { 50.0 } else { 0.0 }, 0.0], velocity)[1])
                .fold(0.0, f64::max)
        };
        assert!(peak(0.2) < peak(2.0));
    }

    /// A chain of ten 10 km reaches below a 3000 km2 headwater: the reaches with at least
    /// `min_km2` upstream route by Muskingum-Cunge once a reference discharge is set.
    fn large_river(min_km2: Option<f64>, reference: bool) -> RiverNetwork {
        let mut reaches = vec![Reach {
            downstream: Some(1),
            area_km2: 3000.0,
            length_km: 10.0,
        }];
        reaches.extend((1..11).map(|i| Reach {
            downstream: (i < 10).then_some(i + 1),
            area_km2: 50.0,
            length_km: 10.0,
        }));
        let mut net = RiverNetwork::new(reaches);
        let outlet: Vec<f64> = (0..11).map(|i| 400.0 - 4.0 * i as f64).collect();
        net.set_channel_routing(min_km2, &outlet);
        if reference {
            net.set_channel_reference(&[100.0; 11]);
        }
        net
    }

    /// Runoff of a two-day storm on the headwater after a steady base flow; returns the outlet
    /// series and the balance error, m3.
    fn storm(net: &mut RiverNetwork, velocity_ms: f64) -> (Vec<f64>, f64) {
        let area: Vec<f64> = net.reaches.iter().map(|r| r.area_km2).collect();
        let (mut input, mut output, start) = (0.0, 0.0, net.total_storage());
        let mut series = Vec::new();
        for day in 0..40 {
            let mut runoff = vec![1.0; 11];
            if (20..22).contains(&day) {
                runoff[0] = 30.0;
            }
            input += runoff
                .iter()
                .zip(&area)
                .map(|(r, a)| r * a * 1000.0)
                .sum::<f64>();
            let q = net.step(&runoff, velocity_ms)[10];
            output += q * DAY_S;
            series.push(q);
        }
        (series, start + input - output - net.total_storage())
    }

    #[test]
    fn muskingum_cunge_reaches_conserve_water_and_keep_small_reaches_unchanged() {
        // Without a reference discharge the large reaches stay linear reservoirs: no change.
        let (plain, _) = storm(&mut large_river(None, false), 0.3);
        let (unset, _) = storm(&mut large_river(Some(1000.0), false), 0.3);
        assert_eq!(plain, unset);
        // A threshold above every reach changes nothing either.
        let (above, _) = storm(&mut large_river(Some(1e6), true), 0.3);
        assert_eq!(plain, above);
        // Routed: the balance closes.
        let mut net = large_river(Some(1000.0), true);
        assert!(
            net.channel
                .as_ref()
                .unwrap()
                .reaches
                .iter()
                .all(Option::is_some)
        );
        let (routed, error) = storm(&mut net, 0.3);
        let total: f64 = routed.iter().sum::<f64>() * DAY_S;
        assert!(error.abs() < 1e-9 * total, "balance error {error} m3");
    }

    #[test]
    fn muskingum_cunge_carries_a_flood_at_the_channel_celerity() {
        // 100 km of a 100 m3/s river: celerity about 1.4 m/s, under a day of travel. A linear
        // reservoir chain with a calibrated 0.3 m/s needs about four days and spreads the flood.
        let c = crate::channel::celerity(100.0);
        assert!((1.0..2.0).contains(&c), "celerity {c}");
        let (slow, _) = storm(&mut large_river(None, false), 0.3);
        let (routed, _) = storm(&mut large_river(Some(1000.0), true), 0.3);
        let centroid = |h: &[f64]| {
            let base = h[19];
            let w: Vec<f64> = h.iter().map(|q| (q - base).max(0.0)).collect();
            w.iter().enumerate().map(|(t, q)| t as f64 * q).sum::<f64>() / w.iter().sum::<f64>()
        };
        assert!(centroid(&routed) < centroid(&slow) - 2.0);
        let peak = |h: &[f64]| h.iter().copied().fold(0.0, f64::max);
        assert!(peak(&routed) > peak(&slow));
    }

    /// The local store: the headwater's own runoff passes its linear reservoir before the
    /// Muskingum-Cunge channel, so the flood arrives later and lower than without it but earlier
    /// than through the linear-reservoir chain; the store is part of the balance.
    #[test]
    fn local_store_delays_a_routed_reach_and_conserves_water() {
        let (direct, _) = storm(&mut large_river(Some(1.0), true), 0.3);
        let mut net = large_river(Some(1.0), true);
        net.set_local_store(true);
        let (stored, error) = storm(&mut net, 0.3);
        assert!(error.abs() < 1e-6 * 3.0e7, "balance error {error} m3");
        assert!(net.local_store(0) > 0.0);
        let peak = |h: &[f64]| h.iter().copied().fold(0.0, f64::max);
        assert!(peak(&stored) < peak(&direct));
        let (slow, _) = storm(&mut large_river(None, false), 0.3);
        let argmax = |h: &[f64]| (0..h.len()).max_by(|&a, &b| h[a].total_cmp(&h[b])).unwrap();
        assert!(argmax(&stored) <= argmax(&slow));
        // Without channel routing the switch changes nothing.
        let mut plain = large_river(None, false);
        plain.set_local_store(true);
        assert_eq!(storm(&mut plain, 0.3).0, slow);
    }

    /// The reference discharge of the routed reaches is set from the mean outflow of the first
    /// days when asked for.
    #[test]
    fn the_channel_reference_follows_the_first_days() {
        let mut net = large_river(Some(1000.0), false);
        net.set_reference_after(5);
        let before = storm(&mut large_river(Some(1000.0), false), 0.3).0;
        let after = storm(&mut net, 0.3).0;
        // Until day 5 the reaches are linear reservoirs, then Muskingum-Cunge with the mean.
        assert_eq!(before[..5], after[..5]);
        assert_ne!(before[25..], after[25..]);
    }

    /// A floodplain on the headwater reach lowers the flood peak at the outlet, gives the water
    /// back after the flood and keeps the network balance (evaporation and seepage leave).
    #[test]
    fn a_floodplain_lowers_the_downstream_peak_and_conserves_water() {
        use crate::floodplain::FloodplainParams;
        let run = |plain: bool| {
            let mut net = y_network();
            if plain {
                net.set_floodplain(
                    1,
                    Some(FloodplainParams {
                        area_m2: 2.0e6,
                        max_depth_m: 1.0,
                        threshold_m3s: 0.5,
                        inflow_share: 0.5,
                        release_days: 5.0,
                        seepage_mm_day: 10.0,
                    }),
                );
            }
            let start = net.total_storage();
            let (mut input, mut output, mut peak) = (0.0, 0.0, 0.0f64);
            let inputs = [ReachInput {
                evaporation_mm: 2.0,
                ..Default::default()
            }; 3];
            for day in 0..120u32 {
                let storm = if (10..13).contains(&day) { 60.0 } else { 1.0 };
                let runoff = [1.0, storm, 1.0];
                let d = net.step_with(&runoff, 0.5, &inputs, day + 1);
                input += runoff
                    .iter()
                    .zip(&net.reaches)
                    .map(|(r, x)| r * x.area_km2 * 1000.0)
                    .sum::<f64>();
                output += d.outflow[2] * DAY_S
                    + d.floodplain_evaporation_m3.iter().sum::<f64>()
                    + net.take_floodplain_seepage().iter().sum::<f64>();
                peak = peak.max(d.outflow[2]);
            }
            let error = start + input - output - net.total_storage();
            assert!(error.abs() < 1e-6 * input, "balance error {error} m3");
            peak
        };
        let (open, with) = (run(false), run(true));
        assert!(with < 0.95 * open, "{with} vs {open}");
    }

    #[test]
    #[should_panic(expected = "cycle")]
    fn rejects_cycles() {
        RiverNetwork::new(vec![
            Reach {
                downstream: Some(1),
                area_km2: 1.0,
                length_km: 1.0,
            },
            Reach {
                downstream: Some(0),
                area_km2: 1.0,
                length_km: 1.0,
            },
        ]);
    }

    #[test]
    fn balance_closes_with_reservoir_withdrawals_and_returns() {
        use crate::lakes::{Bathymetry, ReleasePolicy, Reservoir, ReservoirParams, RuleCurve};
        let mut net = y_network();
        let params = ReservoirParams {
            capacity_m3: 2.0e6,
            dead_storage_m3: 1.0e5,
            bathymetry: Bathymetry::from_volume_area(2.0e6, 4.0e5, 1.5),
            min_release_m3s: 0.05,
            max_release_m3s: 2.0,
            sedimentation_per_year: 0.0,
            policy: ReleasePolicy::RuleCurve {
                curve: RuleCurve::constant(0.7),
                flood_release_days: 10.0,
                hedging_exponent: 1.0,
            },
        };
        net.set_waterbody(1, Waterbody::Reservoir(Reservoir::new(params, 5.0e5)));
        let start = net.total_storage();
        let (mut input, mut output) = (0.0, 0.0);
        for day in 0..400u32 {
            let runoff = [(day % 7) as f64, 2.0, if day < 50 { 10.0 } else { 0.0 }];
            let inputs = [
                ReachInput {
                    withdrawal_m3: 3_000.0,
                    return_m3: 500.0,
                    ..Default::default()
                },
                ReachInput {
                    precip_mm: 2.0,
                    evaporation_mm: 3.0,
                    withdrawal_m3: 8_000.0,
                    ..Default::default()
                },
                ReachInput {
                    withdrawal_m3: 1.0e9,
                    ..Default::default()
                },
            ];
            let d = net.step_with(&runoff, 0.5, &inputs, day % 365 + 1);
            input += runoff
                .iter()
                .zip(&net.reaches)
                .map(|(r, x)| r * x.area_km2 * 1000.0)
                .sum::<f64>()
                + 500.0
                + d.precipitation_m3.iter().sum::<f64>();
            output += d.outflow[2] * DAY_S
                + d.withdrawn_m3.iter().sum::<f64>()
                + d.evaporation_m3.iter().sum::<f64>();
            assert!(d.withdrawn_m3[0] <= 3_000.0 + 1e-9);
        }
        let error = start + input - output - net.total_storage();
        assert!(error.abs() < 1e-6 * input, "balance error {error} m3");
    }

    /// A lake on a side stream of its reach takes only its share of the reach's water: the
    /// balance closes, a share of 0 changes nothing and a smaller share attenuates less.
    #[test]
    fn a_side_stream_lake_takes_its_share_and_conserves_water() {
        use crate::lakes::{Bathymetry, Lake, LakeParams};
        let lake = || {
            Waterbody::Lake(Lake::new(LakeParams {
                bathymetry: Bathymetry::from_volume_area(4.0e6, 1.0e6, 1.5),
                sill_level_m: 4.0,
                weir_width_m: 2.0,
                weir_coefficient: 1.8,
            }))
        };
        let run = |share: Option<f64>| {
            let mut net = y_network();
            if let Some(f) = share {
                net.set_waterbody(2, lake());
                net.set_waterbody_share(2, f);
            }
            let start = net.total_storage();
            let (mut input, mut output, mut peak) = (0.0, 0.0, 0.0_f64);
            for day in 0..120 {
                let runoff = [if day == 10 { 40.0 } else { 1.0 }, 1.0, 1.0];
                input += runoff
                    .iter()
                    .zip(&net.reaches)
                    .map(|(r, x)| r * x.area_km2 * 1000.0)
                    .sum::<f64>();
                let q = net.step(&runoff, 0.5)[2];
                output += q * DAY_S;
                peak = peak.max(q);
            }
            let error = start + input - output - net.total_storage();
            assert!(error.abs() < 1e-6 * input, "balance error {error} m3");
            peak
        };
        let none = run(None);
        assert!((run(Some(0.0)) - none).abs() < 1e-9);
        let (half, full) = (run(Some(0.5)), run(Some(1.0)));
        assert!(full < half && half < none, "peaks {full} {half} {none}");
    }

    /// A transfer tunnel takes water from one headwater into the lake of the other: the water
    /// arrives on the next day, the balance closes with the water in transit, and the source
    /// gives no more than the capacity.
    #[test]
    fn a_transfer_tunnel_feeds_a_lake_and_conserves_water() {
        use crate::diversion::Diversion;
        use crate::lakes::{Bathymetry, Lake, LakeParams};
        let mut net = y_network();
        net.set_waterbody(
            1,
            Waterbody::Lake(Lake::new(LakeParams {
                bathymetry: Bathymetry::from_volume_area(4.0e6, 1.0e6, 1.5),
                sill_level_m: 4.0,
                weir_width_m: 2.0,
                weir_coefficient: 1.8,
            })),
        );
        net.add_diversion(Diversion {
            id: "t".into(),
            name: "Tunnel".into(),
            year: 1960,
            from: 0,
            to: 1,
            capacity_m3s: 0.1,
            share: 0.8,
        });
        let start = net.total_storage();
        let (mut input, mut output) = (0.0, 0.0);
        let inputs = vec![ReachInput::default(); 3];
        for day in 0..60u32 {
            let runoff = [if day % 5 == 0 { 20.0 } else { 2.0 }, 1.0, 1.0];
            input += runoff
                .iter()
                .zip(&net.reaches)
                .map(|(r, x)| r * x.area_km2 * 1000.0)
                .sum::<f64>();
            let d = net.step_with(&runoff, 0.5, &inputs, day + 1);
            output += d.outflow[2] * DAY_S + d.evaporation_m3.iter().sum::<f64>()
                - d.precipitation_m3.iter().sum::<f64>();
            assert!(d.diverted_out_m3[0] <= 0.1 * DAY_S + 1e-9);
            if day == 0 {
                assert_eq!(d.diverted_in_m3[1], 0.0, "nothing arrives on the first day");
            } else {
                assert!(d.diverted_in_m3[1] > 0.0);
            }
        }
        let error = start + input - output - net.total_storage();
        assert!(error.abs() < 1e-6 * input, "balance error {error} m3");
    }
}
