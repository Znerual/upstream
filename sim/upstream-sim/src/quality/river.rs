//! River-reach water quality: temperature, BOD, faecal coliforms, TDS, nitrogen, phosphorus.
//!
//! Every reach is a completely mixed tank, the same conceptual model as the linear-reservoir
//! reach of [`crate::river`], run once per day. Constituent masses are state; the
//! concentration is mass over reach storage. The mass balance per day is
//! `M1 = M0 + upstream load + local load - outflow - decay` and holds exactly, see
//! [`crate::quality::mixed_box_step`]. This is the "load divided by discharge" arithmetic of
//! WorldQual and DynQual (Voss et al. 2012; Jones et al. 2023, GMD 16, 4481), written as a
//! mixed reactor so that residence time in the reach counts.
//!
//! Equations:
//! - Water temperature, equilibrium-temperature heat exchange (Edinger, Brady and Geyer
//!   1974; Mohseni and Stefan 1999 for the air-water relaxation idea):
//!   dT/dt = (Qin/V)(Tin - T) + K/(rho cp H) (Te - T), with Te = air temperature plus an
//!   offset, K the bulk heat exchange coefficient (W/m2/K), H mean depth. Solved exactly
//!   per day. DynQual solves a full energy balance (Van Beek et al. 2012); this is the
//!   cheap stand-in.
//! - BOD: k = k20 theta^(T-20), k20 = 0.35 1/day, theta = 1.047 (the values used in
//!   DynQual, Jones et al. 2023, citing Van Vliet et al. 2021; verified in the paper text).
//! - Faecal coliforms: k = kd theta^(T-20) + ks I (1 - e^(-ke H)) / (ke H) + v/H, dark
//!   inactivation, sunlight inactivation with depth-averaged light attenuation, and
//!   settling (DynQual, Jones et al. 2023, GMD 16, 4481-4500, eq. 5; after Mancini 1978,
//!   Auer and Niehaus 1993 and Reder et al. 2015). Defaults are DynQual table 1 (page 4486,
//!   "assumed parameter values for fecal coliform modelling"): kd = 0.82 1/day, theta =
//!   1.07, ks = 0.0068 m2/W (per day), ke = 0.0931 TSS + 0.881 1/m (TSS in mg/L, see
//!   [`fc_attenuation_per_m`]; the default uses TSS = 0, the clear-water lower bound),
//!   settling velocity v = 1.656 m/day. Replaced the earlier assumed values (kd20 = 0.7,
//!   ks = 0.005, ke = 1, v = 0.1 m/day).
//! - TDS and chloride: conservative, k = 0 (Jones et al. 2023).
//! - Nitrogen and phosphorus: net in-stream retention k = v/H with a net removal velocity
//!   v (m/day), so that small streams retain more than large rivers (Alexander, Smith and
//!   Schwarz 2000, Nature 403, 758, table 1: first-order loss rates k = 0.455, 0.118, 0.051
//!   and 0.005 1/day for mean flow below 28.3, 28.3 to 283, 283 to 850 and above 850 m3/s,
//!   and "0.45 1/day in small streams to 0.005 1/day in the Mississippi"; these are rates by
//!   size class, not settling velocities. The defaults v_N = 0.1 and v_P = 0.02 m/day are
//!   assumptions (v_N gives k = 0.1/H, for example 0.15 1/day at H = 0.65 m, the depth of a
//!   10 m3/s river by the paper's D = 0.2612 S^0.3966) and must be calibrated; the paper
//!   covers nitrogen only, v_P has no source.)

use super::loads::Loads;
use super::{CP_W, DAY_S, PER_100ML_PER_M3, RHO_W, arrhenius, mixed_box_step, phi};

/// Light attenuation coefficient for faecal coliform sunlight inactivation, 1/m, from the
/// total suspended solids concentration `tss_mg_l` (DynQual, Jones et al. 2023, table 1:
/// ke = 0.0931 TSS + 0.881).
pub fn fc_attenuation_per_m(tss_mg_l: f64) -> f64 {
    0.0931 * tss_mg_l.max(0.0) + 0.881
}

/// Process parameters shared by all reaches.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RiverParams {
    /// BOD decay rate at 20 degrees C, 1/day.
    pub bod_k20: f64,
    /// Arrhenius theta of BOD decay.
    pub bod_theta: f64,
    /// Faecal coliform dark inactivation at 20 degrees C, 1/day.
    pub fc_kd20: f64,
    /// Arrhenius theta of dark inactivation.
    pub fc_theta: f64,
    /// Sunlight inactivation coefficient, m2/W/day.
    pub fc_ks: f64,
    /// Light attenuation coefficient, 1/m.
    pub fc_ke: f64,
    /// Faecal coliform settling velocity, m/day.
    pub fc_settling: f64,
    /// Net nitrogen removal velocity, m/day.
    pub n_velocity: f64,
    /// Arrhenius theta of nitrogen removal (denitrification, Mulholland et al. 2008 range
    /// about 1.05 to 1.1; assumed 1.07).
    pub n_theta: f64,
    /// Net phosphorus settling velocity, m/day.
    pub p_velocity: f64,
    /// Bulk heat exchange coefficient, W/m2/K (Edinger et al. 1974: 15 to 60 typical).
    pub heat_exchange: f64,
    /// Equilibrium temperature minus air temperature, K (radiation, humidity).
    pub equilibrium_offset: f64,
}

impl Default for RiverParams {
    fn default() -> Self {
        Self {
            bod_k20: 0.35,
            bod_theta: 1.047,
            fc_kd20: 0.82,
            fc_theta: 1.07,
            fc_ks: 0.0068,
            fc_ke: fc_attenuation_per_m(0.0),
            fc_settling: 1.656,
            n_velocity: 0.1,
            n_theta: 1.07,
            p_velocity: 0.02,
            heat_exchange: 30.0,
            equilibrium_offset: 0.0,
        }
    }
}

impl RiverParams {
    /// Faecal-coliform loss rate, 1/day, at water temperature `temp_c`, mean solar radiation
    /// `solar_w_m2` and depth `depth_m`: dark inactivation, sunlight inactivation averaged
    /// over the depth, and settling (DynQual, Jones et al. 2023, eq. 5).
    pub fn fc_rate(&self, temp_c: f64, solar_w_m2: f64, depth_m: f64) -> f64 {
        let h = depth_m.max(0.05);
        let light = self.fc_ks * solar_w_m2.max(0.0) * phi(self.fc_ke * h);
        arrhenius(self.fc_kd20, self.fc_theta, temp_c) + light + self.fc_settling / h
    }
}

/// Prognostic state of one reach: heat and constituent masses.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReachQuality {
    /// Water temperature, degrees C.
    pub temp_c: f64,
    /// Constituent masses stored in the reach (g, CFU for faecal coliforms).
    pub mass: Loads,
    /// Masses that left the reach on the last day (downstream and abstracted) and the water
    /// that carried them, m3: the concentration of the water leaving the reach, which a gauge
    /// or an intake sees.
    pub last_out: Loads,
    pub last_out_m3: f64,
    /// Local nitrate-N that the reach's local water could not carry yet, g: it waits (in the
    /// snow, the soil and the stream bed) and goes with later water ([`RiverQuality::step`]).
    pub waiting_n_g: f64,
    /// Running means (about one year) of the local nitrate-N load, g/day, and of the local
    /// inflow, m3/day: their ratio is the concentration at which local water carries the load.
    pub mean_local_n_g: f64,
    pub mean_local_m3: f64,
}

/// Memory of the running means of the local load and the local inflow of a reach, days.
const LOCAL_MEAN_DAYS: f64 = 365.0;

/// Water fluxes of one reach and day, from the hydrology (all m3).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReachWater {
    /// Reach storage at the start of the day.
    pub storage_start: f64,
    /// Reach storage at the end of the day.
    pub storage_end: f64,
    /// Volume leaving the reach during the day.
    pub outflow: f64,
    /// Local runoff, interflow and baseflow volume entering the reach during the day (not
    /// the volume from upstream reaches).
    pub local_inflow: f64,
    /// Volume withdrawn from the reach during the day (intakes); it leaves with the reach
    /// concentration but does not go downstream.
    pub abstraction: f64,
}

/// Weather and local water temperature of one reach and day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReachWeather {
    /// Daily mean air temperature, degrees C.
    pub air_temp_c: f64,
    /// Daily mean downward shortwave radiation, W/m2.
    pub solar_w_m2: f64,
    /// Temperature of the local inflow, degrees C (about the soil or groundwater temperature).
    pub local_water_temp_c: f64,
}

/// Mass balance of one constituent in one reach and day (g, CFU for faecal coliforms).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConstituentBalance {
    /// Part of `outflow` that left through intakes instead of downstream.
    pub abstracted: f64,
    pub from_upstream: f64,
    pub local_load: f64,
    pub outflow: f64,
    pub decay: f64,
    pub storage_change: f64,
}

impl ConstituentBalance {
    /// Residual of `in - out - decay - storage change`; zero up to rounding.
    pub fn residual(&self) -> f64 {
        self.from_upstream + self.local_load - self.outflow - self.decay - self.storage_change
    }
}

/// Result of one reach and day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReachDay {
    pub bod: ConstituentBalance,
    pub fc: ConstituentBalance,
    pub tds: ConstituentBalance,
    pub n: ConstituentBalance,
    pub p: ConstituentBalance,
    /// Water temperature at the end of the day, degrees C.
    pub temp_c: f64,
}

/// What leaves a reach towards the downstream reach when a water body at its outlet
/// replaces the plain reach outflow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outlet {
    /// Mass passed downstream (g, CFU).
    pub mass: Loads,
    /// Volume passed downstream, m3.
    pub volume: f64,
    /// Temperature of that water, degrees C.
    pub temp_c: f64,
}

/// Concentrations in a reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReachConcentration {
    pub temp_c: f64,
    /// mg/L.
    pub bod: f64,
    /// CFU per 100 mL.
    pub fc_per_100ml: f64,
    /// mg/L.
    pub tds: f64,
    /// mg N/L.
    pub n: f64,
    /// mg P/L.
    pub p: f64,
}

/// Quality state of a reach network.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RiverQuality {
    pub params: RiverParams,
    /// Mean depth of each reach, m.
    pub depth_m: Vec<f64>,
    pub state: Vec<ReachQuality>,
    downstream: Vec<Option<usize>>,
    order: Vec<usize>,
}

impl RiverQuality {
    /// `downstream[i]` is the index of the reach below `i`; `depth_m[i]` its mean depth.
    /// The order is upstream first, as in [`crate::river::RiverNetwork`].
    pub fn new(downstream: Vec<Option<usize>>, depth_m: Vec<f64>, params: RiverParams) -> Self {
        let n = downstream.len();
        assert_eq!(depth_m.len(), n, "one depth per reach");
        let mut inflows = vec![0usize; n];
        for d in downstream.iter().flatten() {
            inflows[*d] += 1;
        }
        let mut order: Vec<usize> = (0..n).filter(|&i| inflows[i] == 0).collect();
        let mut k = 0;
        while k < order.len() {
            if let Some(d) = downstream[order[k]] {
                inflows[d] -= 1;
                if inflows[d] == 0 {
                    order.push(d);
                }
            }
            k += 1;
        }
        assert_eq!(order.len(), n, "river network contains a cycle");
        Self {
            params,
            depth_m,
            state: vec![ReachQuality::default(); n],
            downstream,
            order,
        }
    }

    /// Reach below each reach, and the reaches from the sources down.
    pub fn network(&self) -> (&[Option<usize>], &[usize]) {
        (&self.downstream, &self.order)
    }

    /// Sets the initial state of reach `i` from concentrations and the reach storage (m3).
    pub fn set_concentration(&mut self, i: usize, c: &ReachConcentration, storage_m3: f64) {
        self.state[i] = ReachQuality {
            temp_c: c.temp_c,
            mass: Loads {
                bod_g: c.bod * storage_m3,
                fc_cfu: c.fc_per_100ml * PER_100ML_PER_M3 * storage_m3,
                tds_g: c.tds * storage_m3,
                n_g: c.n * storage_m3,
                p_g: c.p * storage_m3,
            },
            ..ReachQuality::default()
        };
    }

    /// Concentrations of reach `i` for a given storage (m3).
    pub fn concentration(&self, i: usize, storage_m3: f64) -> ReachConcentration {
        let v = storage_m3.max(1.0);
        let s = &self.state[i];
        ReachConcentration {
            temp_c: s.temp_c,
            bod: s.mass.bod_g / v,
            fc_per_100ml: s.mass.fc_cfu / v / PER_100ML_PER_M3,
            tds: s.mass.tds_g / v,
            n: s.mass.n_g / v,
            p: s.mass.p_g / v,
        }
    }

    /// Concentrations of the water that left reach `i` on the last day with outflow (mass out
    /// over water out), or [`RiverQuality::concentration`] at `storage_m3` before any did. The box
    /// concentration of a reach that holds almost no water at the end of a day (a short reach,
    /// a dry stream) is not what flows out of it: mass over an end-of-day storage of a few m3
    /// gave grams per litre in the Alpine headwaters of the country package.
    pub fn outflow_concentration(&self, i: usize, storage_m3: f64) -> ReachConcentration {
        let s = &self.state[i];
        if s.last_out_m3 < 1.0 {
            return self.concentration(i, storage_m3);
        }
        let w = s.last_out_m3;
        ReachConcentration {
            temp_c: s.temp_c,
            bod: s.last_out.bod_g / w,
            fc_per_100ml: s.last_out.fc_cfu / w / PER_100ML_PER_M3,
            tds: s.last_out.tds_g / w,
            n: s.last_out.n_g / w,
            p: s.last_out.p_g / w,
        }
    }

    /// Sum of constituent masses in all reaches.
    pub fn total_mass(&self) -> Loads {
        self.state.iter().fold(Loads::default(), |a, s| a + s.mass)
    }

    /// Advances one day. All slices have one entry per reach. `water` must come from the
    /// same day of the hydrology; its `outflow` is the volume handed to the downstream
    /// reach. Returns the balances per reach.
    pub fn step(
        &mut self,
        water: &[ReachWater],
        weather: &[ReachWeather],
        local: &[Loads],
    ) -> Vec<ReachDay> {
        self.step_with_outlets(water, weather, local, &mut |_, _, _| None)
    }

    /// Like [`RiverQuality::step`], with a hook per reach that can replace what leaves the
    /// reach box towards the downstream reach: `outlet(reach, mass, temp_c)` receives the mass
    /// (g, CFU) and temperature that leave the reach box downstream and may return an
    /// [`Outlet`] to take its place (a lake at the reach outlet, see `quality::coupling`).
    /// A reach with a lake passes the river-only storage and outflow in `water`.
    pub fn step_with_outlets(
        &mut self,
        water: &[ReachWater],
        weather: &[ReachWeather],
        local: &[Loads],
        outlet: &mut dyn FnMut(usize, &Loads, f64) -> Option<Outlet>,
    ) -> Vec<ReachDay> {
        let n = self.state.len();
        assert!(
            water.len() == n && weather.len() == n && local.len() == n,
            "one entry per reach"
        );
        let p = self.params;
        let mut up_mass = vec![Loads::default(); n];
        let mut up_vol = vec![0.0; n];
        let mut up_heat = vec![0.0; n];
        let mut days = vec![ReachDay::default(); n];
        for &i in &self.order {
            let w = &water[i];
            let wx = &weather[i];
            let h = self.depth_m[i].max(0.05);
            let v_mean = (0.5 * (w.storage_start + w.storage_end)).max(1.0);
            let s = &mut self.state[i];

            // Temperature.
            let inflow_vol = up_vol[i] + w.local_inflow.max(0.0);
            let t_in = if inflow_vol > 0.0 {
                (up_heat[i] + w.local_inflow.max(0.0) * wx.local_water_temp_c) / inflow_vol
            } else {
                s.temp_c
            };
            let k_heat = p.heat_exchange * DAY_S / (RHO_W * CP_W * h);
            let a = inflow_vol / v_mean + k_heat;
            let b = inflow_vol / v_mean * t_in + k_heat * (wx.air_temp_c + p.equilibrium_offset);
            let t1 = (s.temp_c * (-a).exp() + b * phi(a)).max(0.0);
            s.temp_c = t1;

            // Rates at the new temperature.
            let k_bod = arrhenius(p.bod_k20, p.bod_theta, t1);
            let k_fc = p.fc_rate(t1, wx.solar_w_m2, h);
            let k_n = arrhenius(p.n_velocity / h, p.n_theta, t1);
            let k_p = p.p_velocity / h;

            let up = up_mass[i];
            // Local nitrogen reaches the river with the local water: at most at the mean
            // concentration of the reach's local loads in its local inflow (running means over
            // about a year). What a day's water cannot carry (a frozen or dry headwater whose
            // sources keep emitting, a near-empty reach) waits and goes with later water, so the
            // long-term flux is the load and no reach gets a season's nitrogen in a few litres.
            let mut loc = local[i];
            let a = 1.0 / LOCAL_MEAN_DAYS;
            if s.mean_local_m3 <= 0.0 && s.mean_local_n_g <= 0.0 {
                s.mean_local_n_g = loc.n_g.max(0.0);
                s.mean_local_m3 = w.local_inflow.max(0.0);
            } else {
                s.mean_local_n_g += a * (loc.n_g.max(0.0) - s.mean_local_n_g);
                s.mean_local_m3 += a * (w.local_inflow.max(0.0) - s.mean_local_m3);
            }
            let arriving = loc.n_g.max(0.0) + s.waiting_n_g;
            loc.n_g = if s.mean_local_m3 > 0.0 {
                arriving.min(s.mean_local_n_g / s.mean_local_m3 * w.local_inflow.max(0.0))
            } else {
                arriving
            };
            s.waiting_n_g = arriving - loc.n_g;
            let species = |m0: f64, up_m: f64, loc_m: f64, k: f64| {
                let total_out = w.outflow.max(0.0) + w.abstraction.max(0.0);
                let st = mixed_box_step(m0, up_m + loc_m, v_mean, total_out, k, 1.0);
                // Share of the leaving mass that goes downstream; the rest is abstracted.
                let downstream_share = if total_out > 0.0 {
                    w.outflow.max(0.0) / total_out
                } else {
                    1.0
                };
                (
                    st.mass,
                    st.out * downstream_share,
                    ConstituentBalance {
                        from_upstream: up_m,
                        local_load: loc_m,
                        outflow: st.out,
                        abstracted: st.out * (1.0 - downstream_share),
                        decay: st.decay,
                        storage_change: st.mass - m0,
                    },
                )
            };
            let (m_bod, o_bod, d_bod) = species(s.mass.bod_g, up.bod_g, loc.bod_g, k_bod);
            let (m_fc, o_fc, d_fc) = species(s.mass.fc_cfu, up.fc_cfu, loc.fc_cfu, k_fc);
            let (m_tds, o_tds, d_tds) = species(s.mass.tds_g, up.tds_g, loc.tds_g, 0.0);
            let (m_n, o_n, d_n) = species(s.mass.n_g, up.n_g, loc.n_g, k_n);
            let (m_p, o_p, d_p) = species(s.mass.p_g, up.p_g, loc.p_g, k_p);
            s.mass = Loads {
                bod_g: m_bod,
                fc_cfu: m_fc,
                tds_g: m_tds,
                n_g: m_n,
                p_g: m_p,
            };
            // The water that left the reach and its masses; a day without outflow keeps the
            // last day that had some (a dry or frozen reach shows what it last carried).
            let out_m3 = w.outflow.max(0.0) + w.abstraction.max(0.0);
            if out_m3 >= 1.0 {
                s.last_out = Loads {
                    bod_g: d_bod.outflow,
                    fc_cfu: d_fc.outflow,
                    tds_g: d_tds.outflow,
                    n_g: d_n.outflow,
                    p_g: d_p.outflow,
                };
                s.last_out_m3 = out_m3;
            }
            days[i] = ReachDay {
                bod: d_bod,
                fc: d_fc,
                tds: d_tds,
                n: d_n,
                p: d_p,
                temp_c: t1,
            };
            let mut down = Loads {
                bod_g: o_bod,
                fc_cfu: o_fc,
                tds_g: o_tds,
                n_g: o_n,
                p_g: o_p,
            };
            let (mut down_vol, mut down_temp) = (w.outflow.max(0.0), t1);
            if let Some(o) = outlet(i, &down, t1) {
                down = o.mass;
                down_vol = o.volume.max(0.0);
                down_temp = o.temp_c;
            }
            if let Some(d) = self.downstream[i] {
                up_mass[d] += down;
                up_vol[d] += down_vol;
                up_heat[d] += down_vol * down_temp;
            }
        }
        days
    }
}

impl RiverQuality {
    /// Routes a passive tracer that decays like the faecal coliforms (the pathogen carried by
    /// the faecal contamination: Vibrio cholerae shed by infected people, see
    /// [`super::epidemic`]) through the reach network with the mixed box of every reach.
    /// `mass[i]` is the tracer in reach `i` (state, any unit), `local[i]` the load of the
    /// day, `water` the fluxes of the whole reach including a water body at its outlet (the
    /// tracer has no separate lake box) and `factor` multiplies the faecal-coliform loss rate
    /// (1: the same kinetics). The water temperature is the reach state after
    /// [`RiverQuality::step`] of the same day. Returns the balances per reach; each closes
    /// like the other constituents.
    pub fn route_tracer(
        &self,
        water: &[ReachWater],
        weather: &[ReachWeather],
        local: &[f64],
        factor: f64,
        mass: &mut [f64],
    ) -> Vec<ConstituentBalance> {
        let n = self.state.len();
        assert!(
            water.len() == n && weather.len() == n && local.len() == n && mass.len() == n,
            "one entry per reach"
        );
        let mut up = vec![0.0; n];
        let mut out = vec![ConstituentBalance::default(); n];
        for &i in &self.order {
            let w = &water[i];
            let v_mean = (0.5 * (w.storage_start + w.storage_end)).max(1.0);
            let k = factor.max(0.0)
                * self
                    .params
                    .fc_rate(self.state[i].temp_c, weather[i].solar_w_m2, self.depth_m[i]);
            let total_out = w.outflow.max(0.0) + w.abstraction.max(0.0);
            let m0 = mass[i];
            let st = mixed_box_step(m0, up[i] + local[i].max(0.0), v_mean, total_out, k, 1.0);
            let downstream_share = if total_out > 0.0 {
                w.outflow.max(0.0) / total_out
            } else {
                1.0
            };
            mass[i] = st.mass;
            out[i] = ConstituentBalance {
                from_upstream: up[i],
                local_load: local[i].max(0.0),
                outflow: st.out,
                abstracted: st.out * (1.0 - downstream_share),
                decay: st.decay,
                storage_change: st.mass - m0,
            };
            if let Some(d) = self.downstream[i] {
                up[d] += st.out * downstream_share;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn y_network() -> RiverQuality {
        RiverQuality::new(
            vec![Some(2), Some(2), None],
            vec![0.5, 0.8, 1.5],
            RiverParams::default(),
        )
    }

    fn weather(air: f64) -> Vec<ReachWeather> {
        vec![
            ReachWeather {
                air_temp_c: air,
                solar_w_m2: 150.0,
                local_water_temp_c: 10.0,
            };
            3
        ]
    }

    #[test]
    fn closed_reach_decays_exponentially() {
        // No flow: C = C0 exp(-k t) with the temperature-corrected rate.
        let mut rq = RiverQuality::new(vec![None], vec![1.0], RiverParams::default());
        rq.set_concentration(
            0,
            &ReachConcentration {
                temp_c: 20.0,
                bod: 10.0,
                tds: 300.0,
                ..Default::default()
            },
            1000.0,
        );
        let w = ReachWater {
            abstraction: 0.0,
            storage_start: 1000.0,
            storage_end: 1000.0,
            outflow: 0.0,
            local_inflow: 0.0,
        };
        // Air at 20 C and water at 20 C: temperature stays at 20.
        let wx = ReachWeather {
            air_temp_c: 20.0,
            solar_w_m2: 0.0,
            local_water_temp_c: 20.0,
        };
        for _ in 0..5 {
            rq.step(&[w], &[wx], &[Loads::default()]);
        }
        let c = rq.concentration(0, 1000.0);
        assert!((c.bod - 10.0 * (-0.35f64 * 5.0).exp()).abs() < 1e-9);
        assert!((c.tds - 300.0).abs() < 1e-9, "TDS is conservative");
        assert!((c.temp_c - 20.0).abs() < 1e-9);
    }

    /// Defaults of the faecal coliform and BOD decay are the published DynQual values
    /// (Jones et al. 2023, table 1 and eq. 4).
    #[test]
    fn decay_defaults_follow_dynqual() {
        let p = RiverParams::default();
        assert_eq!(p.bod_k20, 0.35);
        assert_eq!(p.bod_theta, 1.047);
        assert_eq!(p.fc_kd20, 0.82);
        assert_eq!(p.fc_theta, 1.07);
        assert_eq!(p.fc_ks, 0.0068);
        assert_eq!(p.fc_settling, 1.656);
        assert!((fc_attenuation_per_m(0.0) - 0.881).abs() < 1e-12);
        assert!((fc_attenuation_per_m(10.0) - 1.812).abs() < 1e-12);
        assert_eq!(p.fc_ke, fc_attenuation_per_m(0.0));
        // Dark plus settling decay at 20 degrees C in a 1 m deep reach without light.
        let k = arrhenius(p.fc_kd20, p.fc_theta, 20.0) + p.fc_settling / 1.0;
        assert!((k - (0.82 + 1.656)).abs() < 1e-12);
    }

    /// A reach that ends the day almost empty (a short reach whose water left during the day)
    /// reports the concentration of what flowed out, not its mass over a few cubic metres.
    #[test]
    fn outflow_concentration_is_mass_out_over_water_out() {
        let mut rq = RiverQuality::new(vec![None], vec![1.0], RiverParams::default());
        let w = ReachWater {
            abstraction: 0.0,
            storage_start: 3000.0,
            storage_end: 2.0,
            outflow: 10_000.0,
            local_inflow: 7_002.0,
        };
        let wx = ReachWeather {
            air_temp_c: 10.0,
            solar_w_m2: 0.0,
            local_water_temp_c: 10.0,
        };
        let load = Loads {
            tds_g: 3.0e6,
            ..Default::default()
        };
        rq.step(&[w], &[wx], &[load]);
        let out = rq.outflow_concentration(0, 2.0);
        // Conservative TDS: what left is at most the load over the water that carried it.
        assert!(
            out.tds > 0.0 && out.tds <= 3.0e6 / 10_000.0 + 1e-9,
            "{}",
            out.tds
        );
        // Mass over the end-of-day storage of 2 m3 would be far above it.
        assert!(rq.concentration(0, 2.0).tds > 10.0 * out.tds);
        // Without water out, the box concentration is the fallback.
        let mut dry = rq.clone();
        dry.state[0].last_out_m3 = 0.0;
        assert_eq!(
            dry.outflow_concentration(0, 500.0),
            dry.concentration(0, 500.0)
        );
    }

    /// Local nitrogen on days without local water waits and goes with the next water, at the
    /// mean concentration of the local loads in the local inflow; the mass is kept.
    #[test]
    fn local_nitrogen_goes_with_local_water() {
        let mut rq = RiverQuality::new(vec![None], vec![1.0], RiverParams::default());
        rq.params.n_velocity = 0.0;
        let wx = ReachWeather {
            air_temp_c: 10.0,
            solar_w_m2: 0.0,
            local_water_temp_c: 10.0,
        };
        let load = Loads {
            n_g: 1.0e4,
            ..Default::default()
        };
        let wet = ReachWater {
            abstraction: 0.0,
            storage_start: 1.0e3,
            storage_end: 1.0e3,
            outflow: 1.0e3,
            local_inflow: 1.0e3,
        };
        // A year of wet days: the mean concentration is 10 g/m3.
        for _ in 0..365 {
            rq.step(&[wet], &[wx], &[load]);
        }
        assert!(rq.state[0].waiting_n_g < 1e-6);
        // Frozen days: no local water, the load waits.
        let frozen = ReachWater {
            outflow: 1.0,
            local_inflow: 0.0,
            ..wet
        };
        for _ in 0..10 {
            let d = rq.step(&[frozen], &[wx], &[load]);
            assert_eq!(d[0].n.local_load, 0.0);
        }
        let waiting = rq.state[0].waiting_n_g;
        assert!((waiting - 1.0e5).abs() < 1e-6);
        // The melt carries it at the mean concentration of the local water.
        let melt = ReachWater {
            outflow: 2.0e4,
            local_inflow: 2.0e4,
            ..wet
        };
        let d = rq.step(&[melt], &[wx], &[load]);
        let c = rq.state[0].mean_local_n_g / rq.state[0].mean_local_m3;
        assert!(d[0].n.local_load <= c * 2.0e4 + 1e-6);
        assert!((d[0].n.local_load + rq.state[0].waiting_n_g - (waiting + 1.0e4)).abs() < 1e-6);
    }

    #[test]
    fn steady_state_matches_mixed_reactor() {
        // C_ss = L / (Q + k V) for constant forcing; here k V << Q.
        let mut rq = RiverQuality::new(vec![None], vec![1.0], RiverParams::default());
        let v = 5000.0;
        let q = 20_000.0; // m3/day
        let load = Loads {
            bod_g: 400_000.0,
            ..Default::default()
        };
        let w = ReachWater {
            abstraction: 0.0,
            storage_start: v,
            storage_end: v,
            outflow: q,
            local_inflow: q,
        };
        let wx = ReachWeather {
            air_temp_c: 20.0,
            solar_w_m2: 0.0,
            local_water_temp_c: 20.0,
        };
        rq.state[0].temp_c = 20.0;
        for _ in 0..200 {
            rq.step(&[w], &[wx], &[load]);
        }
        let k = 0.35;
        let expected = load.bod_g / (q + k * v);
        let c = rq.concentration(0, v);
        assert!(
            (c.bod - expected).abs() / expected < 1e-6,
            "{} {}",
            c.bod,
            expected
        );
    }

    #[test]
    fn plug_flow_limit_along_a_chain() {
        // A chain of many small tanks approaches C = C0 exp(-k t) with t = V_total / Q.
        let n = 200;
        let mut down: Vec<Option<usize>> = (1..n).map(Some).collect();
        down.push(None);
        let mut rq = RiverQuality::new(down, vec![1.0; n], RiverParams::default());
        let q = 10_000.0;
        let v_each = 50.0; // total 10 000 m3, one day of residence
        let c0 = 8.0;
        let wx = ReachWeather {
            air_temp_c: 20.0,
            solar_w_m2: 0.0,
            local_water_temp_c: 20.0,
        };
        let mut last = 0.0;
        for _ in 0..30 {
            let water: Vec<ReachWater> = (0..n)
                .map(|i| ReachWater {
                    abstraction: 0.0,
                    storage_start: v_each,
                    storage_end: v_each,
                    outflow: q,
                    local_inflow: if i == 0 { q } else { 0.0 },
                })
                .collect();
            let mut local = vec![Loads::default(); n];
            local[0].bod_g = c0 * q;
            let wxs = vec![wx; n];
            let d = rq.step(&water, &wxs, &local);
            last = d[n - 1].bod.outflow / q;
        }
        let expected = c0 * (-0.35f64 * 1.0).exp();
        assert!(
            (last - expected).abs() / expected < 0.02,
            "{last} {expected}"
        );
    }

    #[test]
    fn mass_is_conserved_and_nonnegative() {
        // Network budget of every constituent: local load = outlet outflow + decay +
        // storage change, summed over reaches and days.
        let mut rq = y_network();
        rq.state[1].mass.bod_g = 1000.0;
        rq.state[2].mass.p_g = 50.0;
        let start = rq.total_mass();
        let mut input = Loads::default();
        let mut outlet = Loads::default();
        let mut decay = Loads::default();
        for day in 0..120 {
            let q = 2000.0 + 1500.0 * ((day as f64) / 10.0).sin().abs();
            let water: Vec<ReachWater> = (0..3)
                .map(|i| ReachWater {
                    abstraction: 0.0,
                    storage_start: 3000.0 + 500.0 * i as f64,
                    storage_end: 3200.0 + 500.0 * i as f64,
                    outflow: q * (1.0 + i as f64),
                    local_inflow: q * 0.5,
                })
                .collect();
            let local = vec![
                Loads {
                    bod_g: 50_000.0,
                    fc_cfu: 1e13,
                    tds_g: 1e5,
                    n_g: 8000.0,
                    p_g: 900.0,
                };
                3
            ];
            input += local.iter().fold(Loads::default(), |a, l| a + *l);
            let d = rq.step(&water, &weather(5.0 + day as f64 * 0.1), &local);
            for x in &d {
                for b in [&x.bod, &x.fc, &x.tds, &x.n, &x.p] {
                    assert!(b.residual().abs() < 1e-6 * (1.0 + b.local_load));
                }
                decay += Loads {
                    bod_g: x.bod.decay,
                    fc_cfu: x.fc.decay,
                    tds_g: x.tds.decay,
                    n_g: x.n.decay,
                    p_g: x.p.decay,
                };
            }
            outlet += Loads {
                bod_g: d[2].bod.outflow,
                fc_cfu: d[2].fc.outflow,
                tds_g: d[2].tds.outflow,
                n_g: d[2].n.outflow,
                p_g: d[2].p.outflow,
            };
            for s in &rq.state {
                assert!(s.mass.is_valid() && s.temp_c >= 0.0);
            }
        }
        let end = rq.total_mass();
        let check = |i: f64, s0: f64, o: f64, dec: f64, s1: f64| {
            assert!(
                (s0 + i - o - dec - s1).abs() < 1e-8 * (s0 + i),
                "{i} {o} {dec} {s1}"
            );
        };
        check(
            input.bod_g,
            start.bod_g,
            outlet.bod_g,
            decay.bod_g,
            end.bod_g,
        );
        check(
            input.fc_cfu,
            start.fc_cfu,
            outlet.fc_cfu,
            decay.fc_cfu,
            end.fc_cfu,
        );
        check(
            input.tds_g,
            start.tds_g,
            outlet.tds_g,
            decay.tds_g,
            end.tds_g,
        );
        check(input.n_g, start.n_g, outlet.n_g, decay.n_g, end.n_g);
        check(input.p_g, start.p_g, outlet.p_g, decay.p_g, end.p_g);
        assert!(decay.bod_g > 0.0 && decay.tds_g == 0.0);
    }

    #[test]
    fn network_budget_for_conservative_tracer() {
        let mut rq = y_network();
        let (mut input, mut output) = (0.0, 0.0);
        for day in 0..60 {
            let water: Vec<ReachWater> = (0..3)
                .map(|i| ReachWater {
                    abstraction: 0.0,
                    storage_start: 2000.0,
                    storage_end: 2000.0,
                    outflow: 1000.0 + 300.0 * ((day + i) % 5) as f64,
                    local_inflow: 600.0,
                })
                .collect();
            let local = vec![
                Loads {
                    tds_g: 1e5,
                    ..Default::default()
                };
                3
            ];
            input += 3e5;
            let d = rq.step(&water, &weather(10.0), &local);
            output += d[2].tds.outflow;
        }
        let stored = rq.total_mass().tds_g;
        assert!((input - output - stored).abs() < 1e-6 * input);
    }

    #[test]
    fn dilution_at_high_flow_and_warm_summer_decay() {
        // Same load, ten times the flow: concentration drops by about ten.
        let run = |q: f64| {
            let mut rq = RiverQuality::new(vec![None], vec![1.0], RiverParams::default());
            rq.state[0].temp_c = 15.0;
            let w = ReachWater {
                abstraction: 0.0,
                storage_start: 4000.0,
                storage_end: 4000.0,
                outflow: q,
                local_inflow: q,
            };
            let wx = ReachWeather {
                air_temp_c: 15.0,
                solar_w_m2: 100.0,
                local_water_temp_c: 15.0,
            };
            let load = Loads {
                tds_g: 1e6,
                p_g: 1e4,
                ..Default::default()
            };
            for _ in 0..100 {
                rq.step(&[w], &[wx], &[load]);
            }
            rq.concentration(0, 4000.0)
        };
        let low = run(5_000.0);
        let high = run(50_000.0);
        assert!(low.tds / high.tds > 9.0 && low.tds / high.tds < 11.0);
        assert!(low.p > high.p);
        // Decay rate rises with temperature.
        let p = RiverParams::default();
        assert!(arrhenius(p.bod_k20, p.bod_theta, 25.0) > arrhenius(p.bod_k20, p.bod_theta, 5.0));
    }

    #[test]
    fn temperature_relaxes_to_air_and_is_damped_by_flow() {
        let wx = ReachWeather {
            air_temp_c: 25.0,
            solar_w_m2: 0.0,
            local_water_temp_c: 8.0,
        };
        let run = |q: f64| {
            let mut rq = RiverQuality::new(vec![None], vec![1.0], RiverParams::default());
            rq.state[0].temp_c = 8.0;
            let w = ReachWater {
                abstraction: 0.0,
                storage_start: 2000.0,
                storage_end: 2000.0,
                outflow: q,
                local_inflow: q,
            };
            for _ in 0..30 {
                rq.step(&[w], &[wx], &[Loads::default()]);
            }
            rq.state[0].temp_c
        };
        // Closed reach goes to the air temperature.
        let closed = run(0.0);
        assert!((closed - 25.0).abs() < 1e-3);
        // High flow keeps the water near the source temperature.
        let flowing = run(2_000_000.0);
        assert!(flowing < 9.0 && flowing > 8.0 - 1e-9);
        let moderate = run(20_000.0);
        assert!(moderate > flowing && moderate < closed);
    }

    /// The pathogen tracer closes its balance in every reach, reaches the outlet from an
    /// upstream load only, and decays like the faecal coliforms (factor 1) or faster.
    #[test]
    fn tracer_is_routed_downstream_and_conserved() {
        let q = y_network();
        let w = |storage: f64, outflow: f64| ReachWater {
            storage_start: storage,
            storage_end: storage,
            outflow,
            local_inflow: outflow,
            abstraction: 0.0,
        };
        let water = vec![w(5.0e4, 1.0e5), w(5.0e4, 1.0e5), w(2.0e5, 2.0e5)];
        let wx = weather(15.0);
        let local = vec![1.0e12, 0.0, 0.0];
        let mut mass = vec![0.0; 3];
        let mut out = 0.0;
        for _ in 0..30 {
            let b = q.route_tracer(&water, &wx, &local, 1.0, &mut mass);
            for d in &b {
                assert!(d.residual().abs() <= 1e-9 * 1.0e12, "{d:?}");
            }
            assert_eq!(b[1].from_upstream + b[1].local_load, 0.0);
            out = b[2].outflow;
        }
        assert!(mass[2] > 0.0 && out > 0.0 && mass[1] == 0.0);
        // Faster loss, less at the outlet.
        let mut fast = vec![0.0; 3];
        let mut out_fast = 0.0;
        for _ in 0..30 {
            out_fast = q.route_tracer(&water, &wx, &local, 3.0, &mut fast)[2].outflow;
        }
        assert!(out_fast < out);
    }
}
