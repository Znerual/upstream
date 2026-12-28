//! Muskingum-Cunge routing of the large reaches of a river network.
//!
//! The small reaches of a network route as linear reservoirs with a calibrated velocity
//! ([`crate::river`]). That velocity is an effective parameter fitted in catchments of a few
//! hundred km2, where it also stands for hillslope and small-channel storage; carried to large
//! rivers it makes their flood waves travel too slowly. Reaches above a size instead route by
//! the Muskingum-Cunge method, whose travel time and diffusion follow from the channel geometry.
//!
//! Units: flows in m3/s, lengths in m, times in s unless named otherwise.
//!
//! Formulation, per reach with the reference discharge `Q` (its mean flow):
//!
//! - **Channel geometry**: width `W = 7.2 Q^0.50` and mean depth `d = 0.27 Q^0.39`, the downstream
//!   hydraulic geometry for mean discharge fitted to rivers worldwide by Moody and Troutman (2002,
//!   Characterization of the spatial variability of channel morphology, Earth Surface Processes
//!   and Landforms 27, 1251-1266), with the exponents of Leopold and Maddock (1953). Mean velocity
//!   `v = Q / (W d)`.
//! - **Celerity**: the kinematic-wave celerity of a wide channel with Manning friction,
//!   `c = (5/3) v` (Ponce 1989, Engineering Hydrology, Prentice Hall, section 9.3).
//! - **Muskingum-Cunge parameters** (Cunge 1969, On the subject of a flood propagation computation
//!   method (Muskingum method), Journal of Hydraulic Research 7, 205-230; Ponce and Yevjevich
//!   1978, Muskingum-Cunge method with variable parameters, Journal of the Hydraulics Division
//!   104, 1663-1667): travel time `K = L / c` and weighting `X = (1/2) (1 - q / (S0 c L))` with
//!   the unit-width discharge `q = Q / W` and the bed slope `S0`, so that the numerical diffusion
//!   of the scheme equals the hydraulic diffusivity `q / (2 S0)` of the diffusion wave. `X` is
//!   held in `[0, 1/2]`: below 0 the reach is more diffusive than the scheme can represent and
//!   routes with `X = 0`.
//! - **Muskingum scheme** (McCarthy 1938): `O2 = C0 I2 + C1 I1 + C2 O1` with
//!   `C0 = (dt - 2KX) / D`, `C1 = (dt + 2KX) / D`, `C2 = (2K(1-X) - dt) / D`,
//!   `D = 2K(1-X) + dt`, with the mean flows of the steps taken as the flows at their middles.
//!   The coefficients are non-negative for `2KX <= dt <= 2K(1-X)`. The day is cut into
//!   [`SUBSTEPS`] steps that pass hydrographs from reach to reach; a reach longer than one
//!   sub-step of travel time is cut into pieces of at most one sub-step, and each piece cuts the
//!   sub-step further until `dt <= K` (the upper bound); `X` is lowered to `dt / (2K)` where the
//!   lower bound would fail (at most to 1/4), which adds a little diffusion.
//! - **Slope**: the fall of the outlet elevations over at least [`SLOPE_LENGTH_KM`] of the river
//!   downstream of the reach (the unit outlets of a digital elevation model are too noisy over
//!   one reach of a large river), at least [`MIN_SLOPE`].
//!
//! The parameters are constant per reach (the constant-parameter method with the mean flow as
//! reference); [`crate::basin::Basin::spin_up`] sets them from the mean outflow of every
//! spin-up cycle. Water is conserved exactly: the reach keeps its storage and the outflow of a
//! step is never more than storage plus inflow.

/// Steps per day at which the large reaches pass their hydrographs downstream.
pub const SUBSTEPS: usize = 24;

/// River length over which the bed slope of a reach is taken, km.
pub const SLOPE_LENGTH_KM: f64 = 20.0;

/// Lowest bed slope (about the fall of the Danube below Vienna and of the impounded Bavarian
/// Danube, 0.0001 to 0.0004).
pub const MIN_SLOPE: f64 = 5e-5;

/// Lowest reference discharge, m3/s (a dry reach keeps a finite celerity).
const MIN_REFERENCE_M3S: f64 = 0.1;

const DAY_S: f64 = 86_400.0;

/// Channel width and mean depth at mean discharge `q_m3s`, m (Moody and Troutman 2002).
pub fn hydraulic_geometry(q_m3s: f64) -> (f64, f64) {
    let q = q_m3s.max(MIN_REFERENCE_M3S);
    (7.2 * q.powf(0.50), 0.27 * q.powf(0.39))
}

/// Kinematic-wave celerity at mean discharge `q_m3s`, m/s: `(5/3) Q / (W d)`.
pub fn celerity(q_m3s: f64) -> f64 {
    let q = q_m3s.max(MIN_REFERENCE_M3S);
    let (w, d) = hydraulic_geometry(q);
    5.0 / 3.0 * q / (w * d)
}

/// Muskingum-Cunge travel time `K` (s) and weighting `X` of a reach of `length_m` with bed slope
/// `slope` at reference discharge `q_m3s` (Cunge 1969).
pub fn cunge_parameters(q_m3s: f64, length_m: f64, slope: f64) -> (f64, f64) {
    let q = q_m3s.max(MIN_REFERENCE_M3S);
    let (w, _) = hydraulic_geometry(q);
    let c = celerity(q);
    let length = length_m.max(1.0);
    let x = 0.5 * (1.0 - (q / w) / (slope.max(MIN_SLOPE) * c * length));
    (length / c, x.clamp(0.0, 0.5))
}

/// Bed slope of every reach: the fall from its outlet to the outlet of the first reach at least
/// `SLOPE_LENGTH_KM` downstream (or the network outlet), over that river length, at least
/// [`MIN_SLOPE`]. `outlet_elevation_m` is the elevation of every reach's outlet.
pub fn reach_slopes(reaches: &[crate::river::Reach], outlet_elevation_m: &[f64]) -> Vec<f64> {
    (0..reaches.len())
        .map(|i| {
            let (mut j, mut length_km) = (i, 0.0);
            while length_km < SLOPE_LENGTH_KM {
                match reaches[j].downstream {
                    Some(d) => {
                        length_km += reaches[d].length_km;
                        j = d;
                    }
                    None => break,
                }
            }
            if length_km <= 0.0 {
                return MIN_SLOPE;
            }
            let fall = outlet_elevation_m[i] - outlet_elevation_m[j];
            (fall / (length_km * 1000.0)).max(MIN_SLOPE)
        })
        .collect()
}

/// One reach routed by Muskingum-Cunge, cut into pieces of at most one sub-step of travel time.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CungeReach {
    /// Travel time of the whole reach, s.
    pub k_s: f64,
    /// Pieces of the reach and steps per sub-step of the day.
    pub pieces: usize,
    pub inner: usize,
    /// Weighting of the inflow of every piece, 0 to 1/2 (after the lowering for the step).
    pub x: f64,
    c0: f64,
    c1: f64,
    c2: f64,
    /// Inflow and outflow at the end of the last step (m3/s) and water (m3) of every piece.
    last_in: Vec<f64>,
    last_out: Vec<f64>,
    storage: Vec<f64>,
}

impl CungeReach {
    /// A reach with travel time `k_s` and weighting `x` (for the whole reach), holding
    /// `storage_m3` in steady flow. The numerical diffusion of the scheme, `c dx (1/2 - X)`
    /// (Cunge 1969), is kept: the reach is cut into the fewest pieces `p` for which a step
    /// `dt` (the sub-step cut into equal parts) meets `2KX <= dt <= 2K(1-X)` with the travel
    /// time `K / p` and the weighting `1/2 - p (1/2 - X)` of a piece. Where no number of pieces
    /// up to one sub-step of travel time each meets it, the pieces take that size, the step is
    /// cut until `dt <= K / p` and `X` is lowered to `dt / (2K / p)` (at most to 1/4), which
    /// adds diffusion but keeps every coefficient non-negative.
    pub fn new(k_s: f64, x: f64, storage_m3: f64) -> Self {
        let sub = DAY_S / SUBSTEPS as f64;
        let k_total = k_s.max(1.0);
        let x = x.clamp(0.0, 0.5);
        let most = (k_total / sub).ceil().max(1.0) as usize;
        let piece = |p: usize| {
            let k = k_total / p as f64;
            let x = (0.5 - p as f64 * (0.5 - x)).max(0.0);
            // The fewest inner steps with dt <= 2K(1 - X).
            let inner = (sub / (2.0 * k * (1.0 - x))).ceil().max(1.0) as usize;
            let dt = sub / inner as f64;
            (k, x, inner, dt, dt >= 2.0 * k * x * (1.0 - 1e-12))
        };
        let (pieces, (k, x, inner, dt)) = (1..=most)
            .find_map(|p| {
                let (k, x, inner, dt, ok) = piece(p);
                ok.then_some((p, (k, x, inner, dt)))
            })
            .unwrap_or_else(|| {
                let k = k_total / most as f64;
                let x = (0.5 - most as f64 * (0.5 - x)).max(0.0);
                let inner = (sub / k).ceil().max(1.0) as usize;
                let dt = sub / inner as f64;
                (most, (k, x.min(dt / (2.0 * k)), inner, dt))
            });
        let den = 2.0 * k * (1.0 - x) + dt;
        let q = storage_m3.max(0.0) / k_total;
        Self {
            k_s: k_total,
            pieces,
            inner,
            x,
            c0: (dt - 2.0 * k * x) / den,
            c1: (dt + 2.0 * k * x) / den,
            c2: (2.0 * k * (1.0 - x) - dt) / den,
            last_in: vec![q; pieces],
            last_out: vec![q; pieces],
            storage: vec![storage_m3.max(0.0) / pieces as f64; pieces],
        }
    }

    /// Routes one day: `inflow[s]` is the mean inflow of sub-step `s` (m3/s, [`SUBSTEPS`]
    /// values); writes the mean outflow of every sub-step into `outflow` and updates
    /// `storage_m3`, the water of the reach (a change made outside the routing, such as water
    /// given back by a floodplain, goes to the last piece). Returns the outflow volume, m3.
    pub fn route(&mut self, inflow: &[f64], storage_m3: &mut f64, outflow: &mut [f64]) -> f64 {
        let held: f64 = self.storage.iter().sum();
        let last = self.pieces - 1;
        self.storage[last] = (self.storage[last] + *storage_m3 - held).max(0.0);
        let sub = DAY_S / SUBSTEPS as f64;
        let dt = sub / self.inner as f64;
        let mut total = 0.0;
        for (i_s, o_s) in inflow.iter().zip(outflow.iter_mut()) {
            let mut volume = 0.0;
            for _ in 0..self.inner {
                let mut q = i_s.max(0.0);
                for p in 0..self.pieces {
                    let o2 = (self.c0 * q + self.c1 * self.last_in[p] + self.c2 * self.last_out[p])
                        .max(0.0);
                    let available = self.storage[p] + q * dt;
                    let out = (o2 * dt).min(available);
                    self.storage[p] = available - out;
                    self.last_in[p] = q;
                    self.last_out[p] = out / dt;
                    q = out / dt;
                }
                volume += q * dt;
            }
            *o_s = volume / sub;
            total += volume;
        }
        *storage_m3 = self.storage.iter().sum();
        total
    }
}

/// Reaches routed side by side by [`RouteBatch`].
const LANES: usize = 4;

/// One value per lane.
type Lanes = [f64; LANES];

fn lanes(f: impl FnMut(usize) -> f64) -> Lanes {
    std::array::from_fn(f)
}

/// [`CungeReach::route`] of [`LANES`] reaches with the same pieces and inner steps, whose inflows do not
/// depend on each other. Every lane does the operations of the single reach in their order, so the results
/// have the same bits; the steps of a reach wait for each other, those of different reaches do not.
/// `state` is working space.
fn route_lanes(
    reaches: &mut [&mut CungeReach; LANES],
    inflow: [&[f64; SUBSTEPS]; LANES],
    storage_m3: &mut Lanes,
    outflow: &mut [Lanes; SUBSTEPS],
    state: &mut Vec<[Lanes; 3]>,
) -> Lanes {
    let (pieces, inner) = (reaches[0].pieces, reaches[0].inner);
    for (r, s) in reaches.iter_mut().zip(&*storage_m3) {
        let held: f64 = r.storage.iter().sum();
        r.storage[pieces - 1] = (r.storage[pieces - 1] + *s - held).max(0.0);
    }
    state.clear();
    state.extend((0..pieces).map(|p| {
        [
            lanes(|l| reaches[l].last_in[p]),
            lanes(|l| reaches[l].last_out[p]),
            lanes(|l| reaches[l].storage[p]),
        ]
    }));
    let c0 = lanes(|l| reaches[l].c0);
    let c1 = lanes(|l| reaches[l].c1);
    let c2 = lanes(|l| reaches[l].c2);
    let sub = DAY_S / SUBSTEPS as f64;
    let dt = sub / inner as f64;
    let mut total = [0.0; LANES];
    for (s, o_s) in outflow.iter_mut().enumerate() {
        let entering = lanes(|l| inflow[l][s].max(0.0));
        let mut volume = [0.0; LANES];
        for _ in 0..inner {
            let mut q = entering;
            for [last_in, last_out, storage] in state.iter_mut() {
                let o2 =
                    lanes(|l| (c0[l] * q[l] + c1[l] * last_in[l] + c2[l] * last_out[l]).max(0.0));
                let available = lanes(|l| storage[l] + q[l] * dt);
                let out = lanes(|l| (o2[l] * dt).min(available[l]));
                *storage = lanes(|l| available[l] - out[l]);
                *last_in = q;
                q = lanes(|l| out[l] / dt);
                *last_out = q;
            }
            volume = lanes(|l| volume[l] + q[l] * dt);
        }
        *o_s = lanes(|l| volume[l] / sub);
        total = lanes(|l| total[l] + volume[l]);
    }
    for (p, [last_in, last_out, storage]) in state.iter().enumerate() {
        for (l, r) in reaches.iter_mut().enumerate() {
            r.last_in[p] = last_in[l];
            r.last_out[p] = last_out[l];
            r.storage[p] = storage[l];
        }
    }
    for (r, s) in reaches.iter().zip(storage_m3) {
        *s = r.storage.iter().sum();
    }
    total
}

/// Muskingum-Cunge routing of a day for reaches that do not feed each other, [`LANES`] at a time.
/// The result of each is that of [`CungeReach::route`], bit for bit.
#[derive(Default)]
pub(crate) struct RouteBatch {
    /// Reaches of the batch, their inflow and then their outflow per sub-step, m3/s.
    reach: Vec<usize>,
    inflow: Vec<[f64; SUBSTEPS]>,
    outflow: Vec<[f64; SUBSTEPS]>,
    /// Outflow volume of every reach of the batch, m3.
    volume: Vec<f64>,
    /// Places in the batch by pieces and inner steps.
    sorted: Vec<((usize, usize), usize)>,
    state: Vec<[Lanes; 3]>,
}

impl RouteBatch {
    pub(crate) fn clear(&mut self) {
        self.reach.clear();
        self.inflow.clear();
    }

    /// Adds reach `i` with the mean inflow of every sub-step, m3/s.
    pub(crate) fn push(&mut self, i: usize, inflow: [f64; SUBSTEPS]) {
        self.reach.push(i);
        self.inflow.push(inflow);
    }

    /// Outflow volume (m3) and mean outflow of every sub-step (m3/s) of place `k` of the batch.
    pub(crate) fn result(&self, k: usize) -> (f64, &[f64; SUBSTEPS]) {
        (self.volume[k], &self.outflow[k])
    }

    /// Routes every reach of the batch; `channel` and `storage_m3` are those of the network.
    pub(crate) fn route(&mut self, channel: &mut [Option<CungeReach>], storage_m3: &mut [f64]) {
        let n = self.reach.len();
        self.outflow.clear();
        self.outflow.resize(n, [0.0; SUBSTEPS]);
        self.volume.clear();
        self.volume.resize(n, 0.0);
        self.sorted.clear();
        self.sorted
            .extend(self.reach.iter().enumerate().map(|(k, &i)| {
                let r = channel[i].as_ref().expect("a routed reach");
                ((r.pieces, r.inner), k)
            }));
        self.sorted.sort_unstable();
        let mut rest = self.sorted.as_slice();
        while let Some(&(shape, k)) = rest.first() {
            if let Some((four, after)) = rest.split_first_chunk::<LANES>()
                && four[LANES - 1].0 == shape
                && let Ok(slots) = channel.get_disjoint_mut(four.map(|(_, k)| self.reach[k]))
            {
                let mut reaches = slots.map(|r| r.as_mut().expect("a routed reach"));
                let mut storage = four.map(|(_, k)| storage_m3[self.reach[k]]);
                let mut out = [[0.0; LANES]; SUBSTEPS];
                let volume = route_lanes(
                    &mut reaches,
                    four.map(|(_, k)| &self.inflow[k]),
                    &mut storage,
                    &mut out,
                    &mut self.state,
                );
                for (l, &(_, k)) in four.iter().enumerate() {
                    storage_m3[self.reach[k]] = storage[l];
                    self.volume[k] = volume[l];
                    for (o, x) in self.outflow[k].iter_mut().zip(&out) {
                        *o = x[l];
                    }
                }
                rest = after;
            } else {
                let i = self.reach[k];
                let r = channel[i].as_mut().expect("a routed reach");
                self.volume[k] = r.route(&self.inflow[k], &mut storage_m3[i], &mut self.outflow[k]);
                rest = &rest[1..];
            }
        }
    }
}

/// The longest start of `order` (reaches upstream first) in which no reach flows into another one: these can
/// be computed side by side. `fed_in` (one entry per reach) and `run` mark what the start feeds; take
/// another number for every call on the same day.
pub(crate) fn independent_run(
    order: &[usize],
    downstream: impl Fn(usize) -> Option<usize>,
    fed_in: &mut [usize],
    run: usize,
) -> usize {
    for (k, &i) in order.iter().enumerate() {
        if fed_in[i] == run {
            return k;
        }
        if let Some(d) = downstream(i) {
            fed_in[d] = run;
        }
    }
    order.len()
}

/// Range of the mean specific runoff of a unit, m3/s per km2 (60 and 2,500 mm a year): bounds of
/// [`local_reference`] where a lake, a tunnel or an inflow from outside hides the unit's own runoff.
const LOCAL_SPECIFIC_M3S_KM2: (f64, f64) = (0.002, 0.08);

/// Mean flow of every reach's own catchment, m3/s: its mean outflow less that of the reaches above it,
/// within [`LOCAL_SPECIFIC_M3S_KM2`] of its area.
pub fn local_reference(reaches: &[crate::river::Reach], q_m3s: &[f64]) -> Vec<f64> {
    let mut own = q_m3s.to_vec();
    for (r, q) in reaches.iter().zip(q_m3s) {
        if let Some(d) = r.downstream {
            own[d] -= q;
        }
    }
    let (low, high) = LOCAL_SPECIFIC_M3S_KM2;
    (own.iter().zip(reaches))
        .map(|(q, r)| q.clamp(low * r.area_km2, high * r.area_km2))
        .collect()
}

/// Velocity of the local stores as a function of their flow, `v = v_set (Q / Q_ref)^m`
/// ([`crate::river::local_store_day`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LocalVelocity {
    /// The exponent `m`, above 0.
    pub exponent: f64,
    /// Mean flow of the local store of every reach, m3/s: the velocity of the parameter set holds at it.
    /// Empty before the first reference: linear until then.
    pub reference_m3s: Vec<f64>,
}

/// Muskingum-Cunge routing of the reaches of a network with at least `min_upstream_km2` of
/// upstream area (see the module documentation).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChannelRouting {
    pub min_upstream_km2: f64,
    /// Bed slope of every reach.
    pub slope: Vec<f64>,
    /// Whether each reach is large enough.
    pub large: Vec<bool>,
    /// The routing of every large reach once a reference discharge is set; `None`: the reach
    /// routes as a linear reservoir.
    pub reaches: Vec<Option<CungeReach>>,
    /// Whether the runoff of a routed reach's own catchment first passes the reach's linear
    /// reservoir ([`crate::river::RiverNetwork::set_local_store`]).
    #[serde(default)]
    pub local_store: bool,
    /// Reference discharge of every reach last set, m3/s (empty before).
    pub reference_m3s: Vec<f64>,
    /// The velocity of the local stores follows their flow; none: linear stores. Left out of a save when
    /// none, so the saves of the linear stores keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_velocity: Option<LocalVelocity>,
}

impl ChannelRouting {
    /// Routing for the reaches with at least `min_upstream_km2` upstream; the large reaches stay
    /// linear reservoirs until [`ChannelRouting::set_reference`] is called.
    pub fn new(
        reaches: &[crate::river::Reach],
        outlet_elevation_m: &[f64],
        min_upstream_km2: f64,
    ) -> Self {
        let upstream = crate::river::upstream_areas(reaches);
        Self {
            min_upstream_km2,
            slope: reach_slopes(reaches, outlet_elevation_m),
            large: upstream.iter().map(|&a| a >= min_upstream_km2).collect(),
            reaches: vec![None; reaches.len()],
            reference_m3s: Vec::new(),
            local_store: false,
            local_velocity: None,
        }
    }

    /// Sets the parameters of every large reach from its reference discharge (m3/s), keeping the
    /// water it holds (`storage_m3`).
    pub fn set_reference(
        &mut self,
        reaches: &[crate::river::Reach],
        q_m3s: &[f64],
        storage_m3: &[f64],
    ) {
        self.reference_m3s = q_m3s.to_vec();
        if let Some(v) = self.local_velocity.as_mut() {
            v.reference_m3s = local_reference(reaches, q_m3s);
        }
        for i in 0..reaches.len() {
            self.reaches[i] = self.large[i].then(|| {
                let (k, x) =
                    cunge_parameters(q_m3s[i], reaches[i].length_km * 1000.0, self.slope[i]);
                CungeReach::new(k, x, storage_m3[i])
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::river::Reach;

    #[test]
    fn geometry_and_celerity_follow_moody_and_troutman() {
        // A Danube-sized river, 1900 m3/s: about 314 m wide and 5 m deep, 1.2 m/s.
        let (w, d) = hydraulic_geometry(1900.0);
        assert!((w - 7.2 * 1900f64.sqrt()).abs() < 1e-9);
        assert!((d - 0.27 * 1900f64.powf(0.39)).abs() < 1e-9);
        let v = 1900.0 / (w * d);
        assert!((celerity(1900.0) - 5.0 / 3.0 * v).abs() < 1e-9);
        assert!((1.0..1.4).contains(&v));
        // Celerity grows slowly with discharge: Q^0.11.
        assert!(celerity(100.0) < celerity(1000.0));
    }

    #[test]
    fn cunge_weighting_falls_with_flatter_slopes() {
        let (k, x_steep) = cunge_parameters(300.0, 5000.0, 0.002);
        assert!((k - 5000.0 / celerity(300.0)).abs() < 1e-9);
        let (_, x_flat) = cunge_parameters(300.0, 5000.0, 0.0002);
        assert!(x_steep > x_flat && x_steep <= 0.5);
        // Flat and wide: more diffusion than the scheme gives, held at 0.
        let (_, x) = cunge_parameters(2000.0, 2000.0, MIN_SLOPE);
        assert_eq!(x, 0.0);
    }

    #[test]
    fn slope_is_taken_over_the_river_downstream() {
        // A chain of 5 km reaches falling 2 m each: slope 0.0004 everywhere but the outlet.
        let reaches: Vec<Reach> = (0..8)
            .map(|i| Reach {
                downstream: (i < 7).then_some(i + 1),
                area_km2: 50.0,
                length_km: 5.0,
            })
            .collect();
        let z: Vec<f64> = (0..8).map(|i| 300.0 - 2.0 * i as f64).collect();
        let s = reach_slopes(&reaches, &z);
        assert!((s[0] - 0.0004).abs() < 1e-12);
        assert!((s[5] - 0.0004).abs() < 1e-12); // two reaches left: 10 km
        assert_eq!(s[7], MIN_SLOPE);
    }

    /// Routes a triangular flood wave through `n` reaches and returns the outflow hydrograph of
    /// the last reach (one value per sub-step) and the water left in the reaches.
    fn route_wave(n: usize, k_s: f64, x: f64, days: usize) -> (Vec<f64>, Vec<f64>, f64) {
        let mut reaches: Vec<CungeReach> = (0..n).map(|_| CungeReach::new(k_s, x, 0.0)).collect();
        let mut storage = vec![0.0; n];
        let (mut inflow_all, mut outflow_all) = (Vec::new(), Vec::new());
        for day in 0..days {
            let mut hydro: Vec<f64> = (0..SUBSTEPS)
                .map(|s| {
                    let t = (day * SUBSTEPS + s) as f64; // hours
                    100.0 * (1.0 - (t - 24.0).abs() / 12.0).max(0.0)
                })
                .collect();
            inflow_all.extend_from_slice(&hydro);
            for (r, st) in reaches.iter_mut().zip(storage.iter_mut()) {
                let mut out = vec![0.0; SUBSTEPS];
                r.route(&hydro, st, &mut out);
                hydro = out;
            }
            outflow_all.extend_from_slice(&hydro);
        }
        (inflow_all, outflow_all, storage.iter().sum())
    }

    fn centroid(h: &[f64]) -> f64 {
        h.iter().enumerate().map(|(t, q)| t as f64 * q).sum::<f64>() / h.iter().sum::<f64>()
    }

    #[test]
    fn a_flood_wave_travels_at_the_reach_time_and_conserves_water() {
        // 10 reaches of 2 h each: the wave arrives 20 h later.
        let (inflow, outflow, left) = route_wave(10, 7200.0, 0.3, 6);
        let vin: f64 = inflow.iter().sum::<f64>() * 3600.0;
        let vout: f64 = outflow.iter().sum::<f64>() * 3600.0;
        assert!((vin - vout - left).abs() < 1e-6 * vin);
        let lag = centroid(&outflow) - centroid(&inflow);
        assert!((lag - 20.0).abs() < 1.0, "lag {lag} h");
        assert!(outflow.iter().all(|&q| q >= 0.0));
        // Attenuated, not amplified.
        let peak = |h: &[f64]| h.iter().copied().fold(0.0, f64::max);
        assert!(peak(&outflow) < peak(&inflow));
    }

    #[test]
    fn a_smaller_weighting_attenuates_more() {
        let peak = |h: &[f64]| h.iter().copied().fold(0.0, f64::max);
        let (_, diffusive, _) = route_wave(10, 7200.0, 0.0, 6);
        let (_, sharp, _) = route_wave(10, 7200.0, 0.45, 6);
        assert!(peak(&diffusive) < peak(&sharp));
    }

    #[test]
    fn short_reaches_take_inner_steps_and_long_reaches_pieces() {
        // A 10-minute reach inside hourly sub-steps: six inner steps of one travel time.
        let r = CungeReach::new(600.0, 0.5, 0.0);
        assert_eq!((r.pieces, r.inner), (1, 6));
        assert!((r.x - 0.5).abs() < 1e-12);
        let (_, outflow, _) = route_wave(3, 600.0, 0.5, 3);
        assert!(outflow.iter().all(|&q| q >= 0.0));
        // A 10-hour reach with little diffusion: pieces, each with the weighting of its length.
        let r = CungeReach::new(36_000.0, 0.48, 0.0);
        assert!(r.pieces > 1 && r.pieces <= 10);
        let x_piece = 0.5 - r.pieces as f64 * 0.02;
        assert!(r.x <= x_piece + 1e-12 && r.x >= x_piece.min(0.25) - 1e-12);
        // A diffusive reach of two hours (X = 0) stays one piece with hourly steps.
        let r = CungeReach::new(7200.0, 0.0, 0.0);
        assert_eq!((r.pieces, r.inner, r.x), (1, 1, 0.0));
        assert!(r.c0 >= 0.0 && r.c1 >= 0.0 && r.c2 >= 0.0);
        // The same travel time either way.
        let (inflow, outflow, _) = route_wave(1, 36_000.0, 0.48, 4);
        let lag = centroid(&outflow) - centroid(&inflow);
        assert!((lag - 10.0).abs() < 1.0, "lag {lag} h");
    }

    /// Reaches of many shapes, alone and in a batch, over days with floods, dry days and water added from outside.
    #[test]
    fn a_batch_routes_every_reach_bit_for_bit_as_alone() {
        let make = || -> Vec<Option<CungeReach>> {
            (0..61)
                .map(|i| {
                    let k_s = [500.0, 2_000.0, 9_000.0, 40_000.0][i % 4] * (1.0 + (i / 8) as f64);
                    (i != 7).then(|| CungeReach::new(k_s, 0.07 * (i % 7) as f64, 1e4 * i as f64))
                })
                .collect()
        };
        let (mut alone, mut together) = (make(), make());
        let mut stored: Vec<f64> = (0..61).map(|i| 1e4 * i as f64).collect();
        let mut stored_batch = stored.clone();
        let mut batch = RouteBatch::default();
        for day in 0..40usize {
            batch.clear();
            let mut single = Vec::new();
            for i in (0..61).filter(|i| *i != 7) {
                let inflow: [f64; SUBSTEPS] = std::array::from_fn(|s| {
                    let wave = ((day * 24 + s + 5 * i) as f64 / 37.0).sin() - 0.3;
                    if day % 9 == 4 { -0.0 } else { 80.0 * wave }
                });
                if (day + i) % 11 == 0 {
                    stored[i] += 1234.5;
                    stored_batch[i] += 1234.5;
                }
                let mut out = [0.0; SUBSTEPS];
                let reach = alone[i].as_mut().unwrap();
                let volume = reach.route(&inflow, &mut stored[i], &mut out);
                single.push((volume, out));
                batch.push(i, inflow);
            }
            batch.route(&mut together, &mut stored_batch);
            for (k, (volume, out)) in single.iter().enumerate() {
                let (v, o) = batch.result(k);
                assert_eq!(v.to_bits(), volume.to_bits());
                assert_eq!(o.map(f64::to_bits), out.map(f64::to_bits));
            }
            let bits = |x: &[f64]| x.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&stored), bits(&stored_batch));
        }
        assert_eq!(alone, together);
    }

    #[test]
    fn a_run_ends_before_the_first_reach_it_feeds() {
        // 0 and 1 flow into 3, 3 and 2 into 4.
        let down = [Some(3), Some(3), Some(4), Some(4), None];
        let order = [0, 1, 2, 3, 4];
        let mut fed = [0; 5];
        assert_eq!(independent_run(&order, |i| down[i], &mut fed, 1), 3);
        assert_eq!(independent_run(&order[3..], |i| down[i], &mut fed, 2), 1);
        assert_eq!(independent_run(&order[4..], |i| down[i], &mut fed, 3), 1);
    }

    #[test]
    fn steady_flow_passes_unchanged() {
        let mut r = CungeReach::new(7200.0, 0.2, 7200.0 * 50.0);
        let mut storage = 7200.0 * 50.0;
        let mut out = vec![0.0; SUBSTEPS];
        r.route(&[50.0; SUBSTEPS], &mut storage, &mut out);
        assert!(out.iter().all(|&q| (q - 50.0).abs() < 1e-9));
        assert!((storage - 7200.0 * 50.0).abs() < 1e-6);
    }
}
