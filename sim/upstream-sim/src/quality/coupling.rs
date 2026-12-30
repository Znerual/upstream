//! Quality of lakes on reaches and of aquifers and karst systems, in the form the basin
//! couples to the river quality (`basin::QualityLayer`).
//!
//! No water balance here: the caller passes the day's volumes and flows.
//!
//! Units: masses in g (faecal coliforms in CFU), volumes in m3, concentrations in mg/L
//! (phosphorus in lakes in ug/L), temperatures in degrees C.
//!
//! - [`LakeReach`]: a lake or reservoir at the outlet of a reach. Phosphorus, chlorophyll,
//!   stratification and oxygen follow [`super::lake`]; BOD, faecal coliforms, dissolved
//!   solids and nitrogen are completely mixed boxes ([`super::mixed_box_step`]) with the
//!   river's decay rates at the surface-layer temperature, the settling and net removal
//!   velocities divided by the mean depth. Outflow and withdrawals leave with the lake
//!   concentration.
//! - [`GroundwaterQuality`]: nitrate and dissolved solids of aquifer cells and karst stores.
//!   Leaching of nitrogen (from [`super::sources`]) passes the vadose-zone cascade
//!   ([`super::aquifer::Vadose`], Ascott et al. 2017) before it reaches the saturated
//!   store of the cell; the karst share of a unit leaches directly (thin soil, fast
//!   transport). The mass that drains to the river or is pumped leaves with the store
//!   concentration of the day ([`super::aquifer::AquiferQuality`]).

use super::aquifer::{AquiferDay, AquiferQuality, AquiferWater, Vadose};
use super::lake::{self, LakeDay, LakeParams, LakeState, LakeWater};
use super::loads::Loads;
use super::river::{ConstituentBalance, ReachConcentration, RiverParams};
use super::{PER_100ML_PER_M3, arrhenius, mixed_box_step};

/// Water and mass arriving at a lake on a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LakeInput {
    /// Mass that arrives from the reach above (river box outflow), g.
    pub inflow: Loads,
    /// Mean lake volume of the day, m3.
    pub volume_m3: f64,
    /// Water released downstream, and water withdrawn (intakes), m3.
    pub downstream_m3: f64,
    pub withdrawn_m3: f64,
    /// Daily mean air temperature, degrees C.
    pub air_temp_c: f64,
}

/// Result of a lake day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LakeReachDay {
    pub p: LakeDay,
    pub bod: ConstituentBalance,
    pub fc: ConstituentBalance,
    pub tds: ConstituentBalance,
    pub n: ConstituentBalance,
    /// Mass passed downstream and mass withdrawn.
    pub downstream: Loads,
    pub withdrawn: Loads,
    /// Surface temperature, degrees C.
    pub temp_c: f64,
}

/// Quality state of a lake or reservoir at the outlet of a reach.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LakeReach {
    pub params: LakeParams,
    pub state: LakeState,
    pub river: RiverParams,
    /// Masses in the lake water (`p_g` is not used, phosphorus is in `state`).
    pub mass: Loads,
    /// Masses that left the lake on the last day with outflow (downstream and withdrawn) and the
    /// water that carried them, m3 ([`LakeReach::outflow_concentration`]).
    #[serde(default)]
    pub last_out: Loads,
    #[serde(default)]
    pub last_out_m3: f64,
}

impl LakeReach {
    pub fn new(params: LakeParams, state: LakeState, river: RiverParams) -> Self {
        Self {
            params,
            state,
            river,
            mass: Loads::default(),
            last_out: Loads::default(),
            last_out_m3: 0.0,
        }
    }

    /// A lake from its geometry and the long-term mean outflow (m3/day), starting mixed at
    /// `temp_c` with phosphorus `tp_ug_l`; the sediment holds as much phosphorus as the
    /// water column per m2 of lake at 10 times the water concentration (an assumption).
    pub fn from_geometry(
        area_m2: f64,
        volume_m3: f64,
        mean_outflow_m3_day: f64,
        tp_ug_l: f64,
        temp_c: f64,
    ) -> Self {
        let sediment = 10.0 * tp_ug_l / 1000.0 * volume_m3;
        Self::new(
            LakeParams::new(area_m2, volume_m3, mean_outflow_m3_day),
            LakeState::new(tp_ug_l, volume_m3, temp_c, sediment),
            RiverParams::default(),
        )
    }

    /// Sets the concentrations of the non-phosphorus constituents, for a lake of `volume_m3`.
    pub fn set_concentration(&mut self, c: &ReachConcentration, volume_m3: f64) {
        self.mass = Loads {
            bod_g: c.bod * volume_m3,
            fc_cfu: c.fc_per_100ml * PER_100ML_PER_M3 * volume_m3,
            tds_g: c.tds * volume_m3,
            n_g: c.n * volume_m3,
            p_g: 0.0,
        };
    }

    /// Concentrations in the lake water (phosphorus in mg/L, as in rivers).
    pub fn concentration(&self, volume_m3: f64) -> ReachConcentration {
        let v = volume_m3.max(1.0);
        ReachConcentration {
            temp_c: self.state.t_epi,
            bod: self.mass.bod_g / v,
            fc_per_100ml: self.mass.fc_cfu / v / PER_100ML_PER_M3,
            tds: self.mass.tds_g / v,
            n: self.mass.n_g / v,
            p: self.state.tp_ug_l(v) / 1000.0,
        }
    }

    /// Concentrations of the water that left the lake on the last day with outflow (mass out over
    /// water out), or [`LakeReach::concentration`] at `volume_m3` before any did: as for a reach
    /// ([`super::river::RiverQuality::outflow_concentration`]), a small lake on a large river that
    /// ends a day almost empty does not release its mass over its last cubic metres.
    pub fn outflow_concentration(&self, volume_m3: f64) -> ReachConcentration {
        if self.last_out_m3 < 1.0 {
            return self.concentration(volume_m3);
        }
        let (o, w) = (&self.last_out, self.last_out_m3);
        ReachConcentration {
            temp_c: self.state.t_epi,
            bod: o.bod_g / w,
            fc_per_100ml: o.fc_cfu / w / PER_100ML_PER_M3,
            tds: o.tds_g / w,
            n: o.n_g / w,
            p: o.p_g / w,
        }
    }

    /// Removal rate of nitrogen at `volume_m3` and the surface temperature, 1/day.
    pub fn nitrogen_removal_per_day(&self, volume_m3: f64, temp_c: f64) -> f64 {
        let depth = (volume_m3 / self.params.area_m2.max(1.0)).max(0.1);
        arrhenius(self.river.n_velocity / depth, self.river.n_theta, temp_c)
    }

    /// Advances one day.
    pub fn step(&mut self, input: &LakeInput) -> LakeReachDay {
        let v = input.volume_m3.max(1.0);
        let total_out = input.downstream_m3.max(0.0) + input.withdrawn_m3.max(0.0);
        let down_share = if total_out > 0.0 {
            input.downstream_m3.max(0.0) / total_out
        } else {
            1.0
        };
        // Phosphorus and temperature.
        let p_day = lake::step(
            &self.params,
            &mut self.state,
            &LakeWater {
                volume: v,
                outflow: total_out,
            },
            input.inflow.p_g,
            input.air_temp_c,
        );
        let t = self.state.t_epi;
        let depth = (v / self.params.area_m2.max(1.0)).max(0.1);
        let r = &self.river;
        let k_bod = arrhenius(r.bod_k20, r.bod_theta, t);
        let k_fc = arrhenius(r.fc_kd20, r.fc_theta, t) + r.fc_settling / depth;
        let k_n = self.nitrogen_removal_per_day(v, t);
        let species = |m0: f64, load: f64, k: f64| {
            let st = mixed_box_step(m0, load, v, total_out, k, 1.0);
            (
                st.mass,
                st.out,
                ConstituentBalance {
                    from_upstream: load,
                    local_load: 0.0,
                    outflow: st.out,
                    abstracted: st.out * (1.0 - down_share),
                    decay: st.decay,
                    storage_change: st.mass - m0,
                },
            )
        };
        let (m_bod, o_bod, b_bod) = species(self.mass.bod_g, input.inflow.bod_g, k_bod);
        let (m_fc, o_fc, b_fc) = species(self.mass.fc_cfu, input.inflow.fc_cfu, k_fc);
        let (m_tds, o_tds, b_tds) = species(self.mass.tds_g, input.inflow.tds_g, 0.0);
        let (m_n, o_n, b_n) = species(self.mass.n_g, input.inflow.n_g, k_n);
        self.mass = Loads {
            bod_g: m_bod,
            fc_cfu: m_fc,
            tds_g: m_tds,
            n_g: m_n,
            p_g: 0.0,
        };
        if total_out >= 1.0 {
            self.last_out = Loads {
                bod_g: o_bod,
                fc_cfu: o_fc,
                tds_g: o_tds,
                n_g: o_n,
                p_g: p_day.outflow,
            };
            self.last_out_m3 = total_out;
        }
        let split = |total: f64| (total * down_share, total * (1.0 - down_share));
        let (p_down, p_abs) = split(p_day.outflow);
        let downstream = Loads {
            bod_g: o_bod * down_share,
            fc_cfu: o_fc * down_share,
            tds_g: o_tds * down_share,
            n_g: o_n * down_share,
            p_g: p_down,
        };
        let withdrawn = Loads {
            bod_g: o_bod - downstream.bod_g,
            fc_cfu: o_fc - downstream.fc_cfu,
            tds_g: o_tds - downstream.tds_g,
            n_g: o_n - downstream.n_g,
            p_g: p_abs,
        };
        LakeReachDay {
            p: p_day,
            bod: b_bod,
            fc: b_fc,
            tds: b_tds,
            n: b_n,
            downstream,
            withdrawn,
            temp_c: t,
        }
    }
}

/// Longest residence time assumed when a store is spun up without outflow, days (200 years).
pub const MAX_RESIDENCE_DAYS: f64 = 200.0 * 365.0;

/// Coefficients of the groundwater quality.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroundwaterParams {
    /// Denitrification rate of aquifers and karst, 1/day (0: conservative). Typical
    /// groundwater half-lives are years to decades; the default is an assumption.
    pub k_denit_per_day: f64,
    /// Number of tanks in the vadose cascade.
    pub vadose_tanks: usize,
}

impl Default for GroundwaterParams {
    fn default() -> Self {
        Self {
            k_denit_per_day: 0.0,
            vadose_tanks: 3,
        }
    }
}

/// Water of one unit's groundwater systems on a day, from the hydrology (volumes m3).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitGroundwater {
    /// Share of the unit that is karst (0..1): its leaching and recharge go to the karst store.
    pub karst_share: f64,
    /// Aquifer cell: mean saturated volume, drain to the river, pumping, and recharge entering.
    pub cell_volume: f64,
    pub cell_drain: f64,
    pub cell_pumping: f64,
    pub cell_recharge: f64,
    /// River water that entered the cell through its riverbed (`crate::river_leakage`), m3, and
    /// its nitrate-N, g (both in addition to the recharge).
    pub cell_leak: f64,
    pub cell_leak_n_g: f64,
    /// Water the cell gives to its neighbouring cells through the aquifer, m3 (the sum of its
    /// outgoing link flows; it carries the cell's nitrate and solids to them).
    pub cell_lateral_out: f64,
    /// Karst store: mean volume, spring flow (all of it, including withdrawals), the part of
    /// it withdrawn at the spring, and the water that entered the store.
    pub karst_volume: f64,
    pub karst_spring: f64,
    pub karst_withdrawn: f64,
    pub karst_input: f64,
}

/// Mass that groundwater of one unit hands to the river and to wells on a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitGroundwaterDay {
    /// Aquifer drain and the unwithdrawn spring flow: nitrogen and dissolved solids, g.
    pub to_river: Loads,
    pub cell: AquiferDay,
    pub karst: AquiferDay,
    /// Nitrogen reaching the water table from the vadose zone, g N.
    pub vadose_out_n_g: f64,
    /// Nitrate-N and dissolved solids the aquifer cell gives to its neighbours with its lateral
    /// outflow, g ([`GroundwaterQuality::receive_lateral`] hands them on).
    pub lateral_n_g: f64,
    pub lateral_tds_g: f64,
}

/// Lateral flow of the aquifer over a day: from cell, to cell, m3.
pub type LateralFlow = (usize, usize, f64);

/// Nitrate and dissolved-solids state of all aquifer cells and karst stores of a basin.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroundwaterQuality {
    pub params: GroundwaterParams,
    pub vadose: Vec<Vadose>,
    pub cell: Vec<AquiferQuality>,
    pub karst: Vec<AquiferQuality>,
    /// Nitrogen leaching of every unit, g N per day (from `sources::unit_day`).
    pub leaching_n_g_day: Vec<f64>,
    /// Dissolved solids of recharge, mg/L (geogenic; from spring conductivity or lithology).
    pub recharge_tds_mg_l: Vec<f64>,
    /// Nitrate-N and dissolved solids put directly into the aquifer cells for the next step
    /// (managed recharge), g; emptied by [`GroundwaterQuality::step_unit`].
    pub injected_n_g: Vec<f64>,
    pub injected_tds_g: Vec<f64>,
    /// Denitrification rate of every aquifer cell, 1/day (empty: `params.k_denit_per_day` for
    /// all); set from the redox type of the unit's rocks (`docs/modules/quality.md`).
    pub k_denit_cell: Vec<f64>,
    /// Nitrate-N and dissolved solids held in the unsaturated zone above a nearly dry aquifer
    /// cell, g: what its tiny volume cannot hold at the concentration of the water entering it.
    /// Released into the cell when it has water again ([`DRY_CELL_M3`]).
    pub held_n_g: Vec<f64>,
    pub held_tds_g: Vec<f64>,
    /// Leached nitrate-N that the recharge of the cell and of the karst store could not carry
    /// yet, g; it goes down with later recharge.
    pub waiting_cell_n_g: Vec<f64>,
    pub waiting_karst_n_g: Vec<f64>,
    /// Concentration of the water that carries the leaching down, mg/L nitrate-N, of every
    /// unit's cell and karst store: the unit's leaching over its mean recharge of the spin-up
    /// (the seepage water's mean concentration; infinite, no limit, before the spin-up or
    /// without recharge).
    pub carrier_cell_mg_l: Vec<f64>,
    pub carrier_karst_mg_l: Vec<f64>,
    /// Mixing volume of every unit's aquifer cell for nitrate and dissolved solids, m3
    /// ([`mixing_volume_m3`]); empty or 0 for a unit: the saturated volume of the hydrology of
    /// the day. The quality box holds its mass in this volume while recharge, drain, pumping
    /// and lateral flow come from the hydrology (`docs/modules/quality.md`, mixing volume).
    #[serde(default)]
    pub mixing_m3: Vec<f64>,
    /// Cells with a reduced part beside the oxic one ([`ReducedPart`]); empty: every cell is one box.
    #[serde(default)]
    pub reduced: Vec<ReducedPart>,
}

/// Reduced part of an aquifer cell: `share` of its water, of its recharge and of its outflow. The two
/// parts exchange no water, so the nitrate of the oxic part stays while that of the reduced part decays;
/// one mixed box would let all water lose nitrate. The outflow carries the mix of both.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReducedPart {
    pub share: f64,
    /// Denitrification rate inside the reduced part, 1/day.
    pub k_per_day: f64,
    /// Nitrate-N of the reduced part, g (part of [`AquiferQuality::nitrate_n_g`] of the cell).
    pub nitrate_n_g: f64,
}

/// Mixing volume of an aquifer cell, m3: the part of the unit outside karst (`area_m2` times
/// `1 - karst_share`) times the water depth that mixes, `mixing_water_m` (effective mixing depth
/// times effective porosity, m). At steady state it gives a mean residence time of the volume
/// over the outflow; it does not depend on the storage of the hydrology.
pub fn mixing_volume_m3(area_m2: f64, karst_share: f64, mixing_water_m: f64) -> f64 {
    area_m2.max(0.0) * (1.0 - karst_share.clamp(0.0, 1.0)) * mixing_water_m.max(0.0)
}

/// Saturated volume below which an aquifer cell counts as dry, m3 (about 1 cm of saturated
/// thickness over 20 km2 at a specific yield of 0.05).
pub const DRY_CELL_M3: f64 = 1.0e4;

// How leached nitrogen reaches the stores. Leaching (the unit's long-term N surplus times the
// leached share) moves down with the seepage water: on average at the concentration of the
// unit's leaching in its mean recharge (`carrier_cell_mg_l`, `carrier_karst_mg_l`, set by the
// spin-up). A day's recharge carries at most that concentration; nitrogen that the day's
// water cannot carry waits in the unsaturated zone (`waiting_cell_n_g`, `waiting_karst_n_g`)
// and goes down with later recharge, so the long-term flux is the leaching and no store gets
// the leaching of a whole unit in a few cubic metres of water (a high Alpine unit with a thin
// aquifer did, on the country package: grams per litre in the reaches it drains). The water
// that leaves a store carries its concentration; the steady start of a store assumes the
// outflow of the recharge it gets (an aquifer still filling in the spin-up year had mean
// outflows far below its recharge and started at 4,860 t of nitrate in one cell).

impl GroundwaterQuality {
    /// `leaching_n_g_day[u]` is the long-term leaching of unit `u`, `tau_years[u]` the mean
    /// vadose travel time; [`GroundwaterQuality::spin_up`] fills the stores.
    pub fn new(
        params: GroundwaterParams,
        leaching_n_g_day: Vec<f64>,
        tau_years: &[f64],
        recharge_tds_mg_l: Vec<f64>,
    ) -> Self {
        let n = leaching_n_g_day.len();
        assert!(tau_years.len() == n && recharge_tds_mg_l.len() == n);
        let vadose = (0..n)
            .map(|u| Vadose::new(params.vadose_tanks, tau_years[u]))
            .collect();
        Self {
            params,
            vadose,
            cell: vec![AquiferQuality::default(); n],
            karst: vec![AquiferQuality::default(); n],
            leaching_n_g_day,
            recharge_tds_mg_l,
            injected_n_g: vec![0.0; n],
            injected_tds_g: vec![0.0; n],
            k_denit_cell: Vec::new(),
            held_n_g: vec![0.0; n],
            waiting_cell_n_g: vec![0.0; n],
            waiting_karst_n_g: vec![0.0; n],
            carrier_cell_mg_l: vec![f64::INFINITY; n],
            carrier_karst_mg_l: vec![f64::INFINITY; n],
            held_tds_g: vec![0.0; n],
            mixing_m3: Vec::new(),
            reduced: Vec::new(),
        }
    }

    /// Changes the nitrate of the aquifer cell of `u` to `total` without touching the mix of its parts.
    fn scale_reduced(&mut self, u: usize, before: f64, total: f64) {
        if let Some(r) = self.reduced.get_mut(u) {
            r.nitrate_n_g *= if before > 0.0 { total / before } else { 0.0 };
        }
    }

    /// Volume of the quality box of the aquifer cell of `u`, m3: its mixing volume, or the
    /// saturated volume of the hydrology (`saturated_m3`) without one.
    pub fn cell_box_volume(&self, u: usize, saturated_m3: f64) -> f64 {
        match self.mixing_m3.get(u) {
            Some(&v) if v > 0.0 => v,
            _ => saturated_m3,
        }
    }

    /// Whether the aquifer cell of `u` holds water for its quality box (`saturated_m3`: the
    /// saturated volume of the hydrology): a cell with a mixing volume always does.
    pub fn cell_has_water(&self, u: usize, saturated_m3: f64) -> bool {
        self.cell_box_volume(u, saturated_m3) >= DRY_CELL_M3
    }

    /// Denitrification rate of the aquifer cell of `u`, 1/day.
    pub fn k_cell(&self, u: usize) -> f64 {
        self.k_denit_cell
            .get(u)
            .copied()
            .unwrap_or(self.params.k_denit_per_day)
    }

    /// Adds nitrate-N and dissolved solids (g per unit) to the aquifer cells at the next step.
    pub fn inject(&mut self, n_g: &[f64], tds_g: &[f64]) {
        let cells = self.cell.len();
        self.injected_n_g.resize(cells, 0.0);
        self.injected_tds_g.resize(cells, 0.0);
        for (slot, x) in self.injected_n_g.iter_mut().zip(n_g) {
            *slot += x.max(0.0);
        }
        for (slot, x) in self.injected_tds_g.iter_mut().zip(tds_g) {
            *slot += x.max(0.0);
        }
    }

    /// Initialises every store at its steady state: nitrate and solids from the long-term
    /// mean flows of each unit (`cell_flow_m3_day`: drain and pumping, `karst_flow_m3_day`),
    /// the volumes and the lateral flows between the aquifer cells (`lateral`, m3 a day, from
    /// cell to cell). Cells are taken in the order `upstream_first` (by falling head, so every
    /// cell that feeds a cell comes before it); a cell's lateral inflow brings the steady
    /// concentration of the cell it comes from, its lateral outflow leaves with its own.
    pub fn spin_up(
        &mut self,
        units: &[UnitGroundwater],
        cell_flow_m3_day: &[f64],
        karst_flow_m3_day: &[f64],
        lateral: &[LateralFlow],
        upstream_first: &[usize],
    ) {
        let n = units.len();
        let mut out = vec![0.0; n];
        let mut into: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        for &(a, b, q) in lateral {
            if q > 0.0 && a < n && b < n {
                out[a] += q;
                into[b].push((a, q));
            }
        }
        let order: Vec<usize> = if upstream_first.len() == n {
            upstream_first.to_vec()
        } else {
            (0..n).collect()
        };
        for u in order {
            let w = &units[u];
            let share = w.karst_share.clamp(0.0, 1.0);
            let leach = self.leaching_n_g_day[u];
            let k = self.params.k_denit_per_day;
            let k_cell = self.k_cell(u);
            self.vadose[u].spin_up(leach * (1.0 - share));
            let steady = |inflow_g: f64, q: f64, v: f64, k: f64| {
                // dM/dt = L - (q/V + k) M = 0 -> M = L V / (q + k V). A store without outflow
                // has no steady state: its residence time is capped at MAX_RESIDENCE_DAYS.
                let q = q.max(v / MAX_RESIDENCE_DAYS);
                inflow_g * v / (q + k * v)
            };
            let lateral_in: f64 = into[u]
                .iter()
                .map(|&(a, q)| {
                    q * self.cell[a].nitrate_n_g
                        / self.cell_box_volume(a, units[a].cell_volume).max(1.0)
                })
                .sum();
            // The seepage water's mean concentration carries the leaching down (see above).
            let carrier = |n: f64, water: f64| {
                if water > 0.0 {
                    n / water
                } else {
                    f64::INFINITY
                }
            };
            self.carrier_cell_mg_l[u] = carrier(leach * (1.0 - share), w.cell_recharge);
            self.carrier_karst_mg_l[u] = carrier(leach * share, w.karst_input);
            // Steady state with the outflow of the recharge the store gets (an aquifer that was
            // still filling in the spin-up year drained less than it received).
            let cell_box = self.cell_box_volume(u, w.cell_volume);
            let inflow = leach * (1.0 - share) + lateral_in + w.cell_leak_n_g.max(0.0);
            let through =
                (cell_flow_m3_day[u] + out[u]).max(w.cell_recharge.max(0.0) + w.cell_leak.max(0.0));
            self.cell[u].nitrate_n_g = steady(inflow, through, cell_box.max(1.0), k_cell);
            if let Some(r) = self.reduced.get_mut(u).filter(|r| r.share > 0.0) {
                r.nitrate_n_g =
                    r.share * steady(inflow, through, cell_box.max(1.0), k_cell + r.k_per_day);
                self.cell[u].nitrate_n_g =
                    (1.0 - r.share) * self.cell[u].nitrate_n_g + r.nitrate_n_g;
            }
            self.karst[u].nitrate_n_g = steady(
                leach * share,
                karst_flow_m3_day[u].max(w.karst_input.max(0.0)),
                w.karst_volume.max(1.0),
                k,
            );
            self.cell[u].tds_g = self.recharge_tds_mg_l[u] * cell_box;
            self.karst[u].tds_g = self.recharge_tds_mg_l[u] * w.karst_volume;
        }
    }

    /// Concentrations of the unit's aquifer cell (`volume` in m3): nitrate-N mg/L, TDS mg/L.
    /// With a mixing volume the concentrations are those of the mixing volume, whatever `volume`.
    pub fn cell_concentration(&self, u: usize, volume: f64) -> (f64, f64) {
        let v = self.cell_box_volume(u, volume).max(1.0);
        (self.cell[u].nitrate_n_g / v, self.cell[u].tds_g / v)
    }

    /// Concentrations of the unit's karst store: nitrate-N mg/L, TDS mg/L.
    pub fn karst_concentration(&self, u: usize, volume: f64) -> (f64, f64) {
        let v = volume.max(1.0);
        (self.karst[u].nitrate_n_g / v, self.karst[u].tds_g / v)
    }

    /// Advances unit `u` one day.
    pub fn step_unit(&mut self, u: usize, w: &UnitGroundwater) -> UnitGroundwaterDay {
        let share = w.karst_share.clamp(0.0, 1.0);
        let k = self.params.k_denit_per_day;
        let leach = self.leaching_n_g_day[u];
        let from_vadose = self.vadose[u].step(leach * (1.0 - share));
        // The day's recharge carries the leaching at most at the seepage water's mean
        // concentration; the rest waits above the store for later recharge.
        let carry = |waiting: &mut Vec<f64>, arriving: f64, water_m3: f64, c: f64| -> f64 {
            let Some(w) = waiting.get_mut(u) else {
                return arriving;
            };
            let available = *w + arriving;
            let taken = if c.is_finite() {
                available.min(c * water_m3.max(0.0))
            } else {
                available
            };
            *w = available - taken;
            taken
        };
        let c_cell = self
            .carrier_cell_mg_l
            .get(u)
            .copied()
            .unwrap_or(f64::INFINITY);
        let c_karst = self
            .carrier_karst_mg_l
            .get(u)
            .copied()
            .unwrap_or(f64::INFINITY);
        let to_water_table = carry(
            &mut self.waiting_cell_n_g,
            from_vadose,
            w.cell_recharge,
            c_cell,
        );
        let karst_in = carry(
            &mut self.waiting_karst_n_g,
            leach * share,
            w.karst_input,
            c_karst,
        );
        let tds = self.recharge_tds_mg_l[u];
        let lateral_out = w.cell_lateral_out.max(0.0);
        let cell_out = w.cell_drain + w.cell_pumping + lateral_out;
        let injected_n = self.injected_n_g.get_mut(u).map_or(0.0, std::mem::take);
        let injected_tds = self.injected_tds_g.get_mut(u).map_or(0.0, std::mem::take);
        let mut n_in = to_water_table + injected_n;
        let mut tds_in = w.cell_recharge.max(0.0) * tds + injected_tds;
        let cell_box = self.cell_box_volume(u, w.cell_volume);
        let dry = cell_box < DRY_CELL_M3;
        if !dry {
            // A cell that has water again takes back what was held above it.
            n_in += self.held_n_g.get_mut(u).map_or(0.0, std::mem::take);
            tds_in += self.held_tds_g.get_mut(u).map_or(0.0, std::mem::take);
        }
        let k_cell = self.k_cell(u);
        let water = AquiferWater {
            volume: cell_box.max(1.0),
            outflow: cell_out,
        };
        let cell = match self.reduced.get_mut(u).filter(|r| r.share > 0.0) {
            Some(r) => self.cell[u].step_parts(&water, n_in, tds_in, k_cell, r),
            None => self.cell[u].step(&water, n_in, tds_in, k_cell),
        };
        if dry {
            // A nearly dry cell holds at most the concentration of the water entering it; the
            // rest waits in the unsaturated zone above it.
            let water_in = w.cell_recharge.max(0.0);
            let (c_n, c_tds) = if water_in > 0.0 {
                (n_in / water_in, tds_in / water_in)
            } else {
                (0.0, 0.0)
            };
            let v = cell_box.max(0.0);
            let c = &mut self.cell[u];
            let excess_n = (c.nitrate_n_g - c_n * v).max(0.0);
            let excess_tds = (c.tds_g - c_tds * v).max(0.0);
            let before = c.nitrate_n_g;
            c.nitrate_n_g -= excess_n;
            c.tds_g -= excess_tds;
            let left = c.nitrate_n_g;
            self.scale_reduced(u, before, left);
            if let Some(h) = self.held_n_g.get_mut(u) {
                *h += excess_n;
            }
            if let Some(h) = self.held_tds_g.get_mut(u) {
                *h += excess_tds;
            }
        }
        let karst = self.karst[u].step(
            &AquiferWater {
                volume: w.karst_volume.max(1.0),
                outflow: w.karst_spring,
            },
            karst_in,
            w.karst_input.max(0.0) * tds,
            k,
        );
        let (drain_share, lateral_share) = if cell_out > 0.0 {
            (w.cell_drain / cell_out, lateral_out / cell_out)
        } else {
            (1.0, 0.0)
        };
        let free_share = if w.karst_spring > 0.0 {
            (1.0 - w.karst_withdrawn / w.karst_spring).clamp(0.0, 1.0)
        } else {
            1.0
        };
        UnitGroundwaterDay {
            to_river: Loads {
                n_g: cell.nitrate_out * drain_share + karst.nitrate_out * free_share,
                tds_g: cell.tds_out * drain_share + karst.tds_out * free_share,
                ..Loads::default()
            },
            lateral_n_g: cell.nitrate_out * lateral_share,
            lateral_tds_g: cell.tds_out * lateral_share,
            cell,
            karst,
            vadose_out_n_g: to_water_table,
        }
    }

    /// Hands the lateral outflow of every aquifer cell of the day (`days`, from
    /// [`GroundwaterQuality::step_unit`]) to the cells it flows to (`lateral`), in proportion to
    /// the flows; the mass enters at the end of the day. Mass is conserved.
    pub fn receive_lateral(
        &mut self,
        lateral: &[LateralFlow],
        days: &[UnitGroundwaterDay],
        water: &[UnitGroundwater],
    ) {
        for &(a, b, q) in lateral {
            let total = water.get(a).map_or(0.0, |w| w.cell_lateral_out);
            if q <= 0.0 || total <= 0.0 || b >= self.cell.len() {
                continue;
            }
            let share = q / total;
            self.cell[b].nitrate_n_g += days[a].lateral_n_g * share;
            if let Some(r) = self.reduced.get_mut(b) {
                r.nitrate_n_g += days[a].lateral_n_g * share * r.share;
            }
            self.cell[b].tds_g += days[a].lateral_tds_g * share;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seasonal(day: usize) -> f64 {
        10.0 + 12.0 * (2.0 * std::f64::consts::PI * (day as f64 - 110.0) / 365.0).sin()
    }

    fn lake() -> LakeReach {
        let area = 4.0e6;
        let v = area * 15.0;
        LakeReach::from_geometry(area, v, v / 500.0, 15.0, 6.0)
    }

    #[test]
    fn a_reduced_part_loses_its_own_nitrate_only_and_the_mass_balances() {
        let (volume, outflow, leach) = (1.0e7, 5.0e3, 1.0e5);
        let w = UnitGroundwater {
            cell_volume: volume,
            cell_recharge: outflow,
            cell_drain: outflow,
            ..UnitGroundwater::default()
        };
        let run = |share: f64, k: f64| {
            let mut g = GroundwaterQuality::new(
                GroundwaterParams::default(),
                vec![leach],
                &[0.5],
                vec![0.0],
            );
            g.reduced = vec![ReducedPart {
                share,
                k_per_day: k,
                nitrate_n_g: 0.0,
            }];
            g.spin_up(&[w], &[outflow], &[0.0], &[], &[]);
            let start = g.cell[0].nitrate_n_g;
            for _ in 0..3650 {
                let before = g.cell[0].nitrate_n_g;
                let d = g.step_unit(0, &w).cell;
                let r = d.nitrate_in - d.nitrate_out - d.nitrate_denitrified;
                assert!((g.cell[0].nitrate_n_g - before - r).abs() < 1e-6 * before);
                let part = g.reduced[0].nitrate_n_g;
                assert!(part >= 0.0 && part <= g.cell[0].nitrate_n_g);
            }
            assert!((g.cell[0].nitrate_n_g / start - 1.0).abs() < 0.01);
            g.cell[0].nitrate_n_g / volume
        };
        let oxic = run(0.0, 0.0);
        let k = std::f64::consts::LN_2 / (2.5 * 365.25);
        let residence = volume / outflow;
        let wanted = oxic * (0.54 + 0.46 / (1.0 + k * residence));
        let both = run(0.46, k);
        assert!((both / wanted - 1.0).abs() < 0.02, "{both} {wanted}");
        assert!(both > 0.54 * oxic, "the oxic part keeps its load");
        // Without a rate the parts are one box.
        assert!((run(0.46, 0.0) / oxic - 1.0).abs() < 1e-9);
    }

    #[test]
    fn lake_mass_balance_closes_for_all_constituents() {
        let mut l = lake();
        let v = 4.0e6 * 15.0;
        l.set_concentration(
            &ReachConcentration {
                bod: 2.0,
                fc_per_100ml: 50.0,
                tds: 200.0,
                n: 1.0,
                ..Default::default()
            },
            v,
        );
        let start = l.mass;
        let p0 = l.state.tp_g + l.state.sediment_p_g;
        let mut sum = (Loads::default(), Loads::default(), Loads::default(), 0.0);
        for d in 0..(365 * 2) {
            let inflow = Loads {
                bod_g: 4.0e4,
                fc_cfu: 5.0e12,
                tds_g: 1.0e6,
                n_g: 2.0e4,
                p_g: 800.0,
            };
            let day = l.step(&LakeInput {
                inflow,
                volume_m3: v,
                downstream_m3: v / 500.0 * 0.9,
                withdrawn_m3: v / 500.0 * 0.1,
                air_temp_c: seasonal(d % 365),
            });
            for b in [&day.bod, &day.fc, &day.tds, &day.n] {
                assert!(b.residual().abs() < 1e-6 * (1.0 + b.from_upstream), "{b:?}");
            }
            assert!(day.p.residual().abs() < 1e-6 * (1.0 + day.p.load_in));
            sum.0 += inflow;
            sum.1 += day.downstream + day.withdrawn;
            sum.2 += Loads {
                bod_g: day.bod.decay,
                fc_cfu: day.fc.decay,
                tds_g: 0.0,
                n_g: day.n.decay,
                p_g: day.p.buried,
            };
            sum.3 += day.p.buried;
            assert!(l.mass.is_valid() && l.state.tp_g >= 0.0);
        }
        // Whole-run budget of TDS (conservative) and nitrogen (with decay).
        let tds_err = start.tds_g + sum.0.tds_g - sum.1.tds_g - l.mass.tds_g;
        assert!(tds_err.abs() < 1e-6 * sum.0.tds_g);
        let n_err = start.n_g + sum.0.n_g - sum.1.n_g - sum.2.n_g - l.mass.n_g;
        assert!(n_err.abs() < 1e-6 * sum.0.n_g);
        let p_err = p0 + sum.0.p_g - sum.1.p_g - sum.3 - (l.state.tp_g + l.state.sediment_p_g);
        assert!(p_err.abs() < 1e-6 * sum.0.p_g, "{p_err}");
    }

    #[test]
    fn lake_conservative_steady_state_equals_inflow_concentration() {
        // TDS in = out at steady state: lake concentration equals inflow concentration.
        let mut l = lake();
        let v = 4.0e6 * 15.0;
        let q = v / 500.0;
        let c_in = 120.0; // mg/L = g/m3
        for d in 0..(365 * 12) {
            l.step(&LakeInput {
                inflow: Loads {
                    tds_g: c_in * q,
                    ..Loads::default()
                },
                volume_m3: v,
                downstream_m3: q,
                withdrawn_m3: 0.0,
                air_temp_c: seasonal(d % 365),
            });
        }
        let c = l.concentration(v).tds;
        assert!((c - c_in).abs() / c_in < 1e-3, "{c}");
    }

    /// A small lake on a large river that ends the day almost empty reports what flowed out, not its
    /// mass over the last cubic metres (a 0.4 hm3 lake on a river of 3 m3/s had shown ten times the
    /// nitrate of its inflow).
    #[test]
    fn lake_outflow_concentration_is_mass_out_over_water_out() {
        let mut l = LakeReach::from_geometry(3.1e5, 4.1e5, 2.5e5, 15.0, 6.0);
        // Before any outflow: the lake water.
        assert_eq!(l.outflow_concentration(4.1e5), l.concentration(4.1e5));
        let inflow = Loads {
            tds_g: 2.5e8,
            ..Default::default()
        };
        for _ in 0..10 {
            l.step(&LakeInput {
                inflow,
                volume_m3: 2.0e5,
                downstream_m3: 2.5e5,
                withdrawn_m3: 0.0,
                air_temp_c: 10.0,
            });
        }
        // Conservative solids: the outflow carries the 1,000 mg/L of the inflow.
        let out = l.outflow_concentration(100.0);
        assert!((out.tds - 1000.0).abs() < 1.0, "{}", out.tds);
        assert!(l.concentration(100.0).tds > 100.0 * out.tds);
    }

    #[test]
    fn lake_withdrawal_leaves_with_lake_concentration() {
        let mut l = lake();
        let v = 4.0e6 * 15.0;
        l.set_concentration(
            &ReachConcentration {
                tds: 90.0,
                ..Default::default()
            },
            v,
        );
        let day = l.step(&LakeInput {
            inflow: Loads::default(),
            volume_m3: v,
            downstream_m3: 1.0e4,
            withdrawn_m3: 3.0e3,
            air_temp_c: 5.0,
        });
        let c_down = day.downstream.tds_g / 1.0e4;
        let c_abs = day.withdrawn.tds_g / 3.0e3;
        assert!((c_down - c_abs).abs() < 1e-9 * c_down.max(1.0));
        assert!((c_down - 90.0).abs() < 1.0);
    }

    #[test]
    fn lake_dilutes_and_retains_phosphorus_like_vollenweider() {
        // Retention from the coupled lake equals 1 / (1 + 1/sqrt(tau)) at steady state.
        let area = 1.0e7;
        let v = area * 10.0;
        let tau_yr: f64 = 2.0;
        let q = v / (tau_yr * 365.0);
        let load = 600.0 * area / 1000.0 / 365.0;
        let mut l = LakeReach::from_geometry(area, v, q, 1.0, 4.0);
        let mut last = LakeReachDay::default();
        for _ in 0..(365 * 30) {
            last = l.step(&LakeInput {
                inflow: Loads {
                    p_g: load,
                    ..Loads::default()
                },
                volume_m3: v,
                downstream_m3: q,
                withdrawn_m3: 0.0,
                air_temp_c: 4.0,
            });
        }
        let retention = 1.0 - last.downstream.p_g / load;
        assert!(
            (retention - 1.0 / (1.0 + 1.0 / tau_yr.sqrt())).abs() < 2e-3,
            "{retention}"
        );
    }

    fn unit(share: f64) -> UnitGroundwater {
        UnitGroundwater {
            karst_share: share,
            cell_volume: 5.0e6,
            cell_drain: 3.0e3,
            cell_pumping: 500.0,
            cell_recharge: 6.0e3,
            karst_volume: 2.0e6,
            karst_spring: 8.0e3,
            karst_withdrawn: 1.0e3,
            karst_input: 8.0e3,
            cell_lateral_out: 0.0,
            ..UnitGroundwater::default()
        }
    }

    /// After the spin-up the recharge carries the leaching at the seepage water's mean
    /// concentration: a day with little recharge takes little nitrogen down, the rest waits
    /// and goes down with later water; over the years the store gets the leaching.
    #[test]
    fn leaching_moves_with_the_seepage_water() {
        let leach = 5.0e4;
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![leach],
            &[8.0],
            vec![150.0],
        );
        let mean = unit(0.5);
        g.spin_up(
            &[mean],
            &[mean.cell_drain + mean.cell_pumping],
            &[mean.karst_spring],
            &[],
            &[],
        );
        let c = g.carrier_karst_mg_l[0];
        assert!((c - leach * 0.5 / mean.karst_input).abs() < 1e-9);
        // A dry spell: little water, little nitrogen; the rest waits.
        let dry = UnitGroundwater {
            karst_input: 30.0,
            ..mean
        };
        let d = g.step_unit(0, &dry);
        assert!(d.karst.nitrate_out >= 0.0);
        assert!(g.waiting_karst_n_g[0] > 0.0);
        // Wet days take it down again.
        let wet = UnitGroundwater {
            karst_input: 4.0 * mean.karst_input,
            ..mean
        };
        for _ in 0..10 {
            g.step_unit(0, &wet);
        }
        assert_eq!(g.waiting_karst_n_g[0], 0.0);
    }

    /// A nearly dry cell (no saturated volume to speak of, no outflow) keeps at most the
    /// concentration of the water entering it; the rest is held above it and returns when the
    /// cell fills again. Before, such cells reached 1e9 mg/L.
    #[test]
    fn a_dry_cell_holds_its_nitrate_above_it_until_it_fills() {
        let leach = 1.0e4;
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![leach],
            &[0.01],
            vec![100.0],
        );
        let dry = UnitGroundwater {
            cell_volume: 50.0,
            cell_recharge: 2.0e3,
            ..UnitGroundwater::default()
        };
        let total = |g: &GroundwaterQuality| {
            g.cell[0].nitrate_n_g + g.held_n_g[0] + g.vadose.iter().map(Vadose::total).sum::<f64>()
        };
        let start = total(&g);
        for _ in 0..200 {
            g.step_unit(0, &dry);
            let (c, _) = g.cell_concentration(0, dry.cell_volume);
            assert!(c <= leach / dry.cell_recharge + 1e-9, "{c}");
        }
        assert!((total(&g) - start - 200.0 * leach).abs() < 1e-6 * leach * 200.0);
        assert!(g.held_n_g[0] > 0.0);
        // Wet again: the held nitrate enters the cell.
        let wet = UnitGroundwater {
            cell_volume: 1.0e7,
            cell_recharge: 2.0e3,
            cell_drain: 2.0e3,
            ..UnitGroundwater::default()
        };
        let before = g.cell[0].nitrate_n_g;
        g.step_unit(0, &wet);
        assert_eq!(g.held_n_g[0], 0.0);
        assert!(g.cell[0].nitrate_n_g > before + 100.0 * leach);
    }

    /// Denitrification of one cell: steady state L / (q + k V).
    #[test]
    fn denitrification_of_a_cell_lowers_its_steady_nitrate() {
        let leach = 1.0e4;
        let w = UnitGroundwater {
            cell_volume: 1.0e7,
            cell_recharge: 2.0e3,
            cell_drain: 2.0e3,
            ..UnitGroundwater::default()
        };
        let steady = |k: f64| {
            let mut g = GroundwaterQuality::new(
                GroundwaterParams::default(),
                vec![leach],
                &[0.01],
                vec![0.0],
            );
            g.k_denit_cell = vec![k];
            g.spin_up(&[w], &[2.0e3], &[0.0], &[], &[]);
            g.cell_concentration(0, w.cell_volume).0
        };
        let k = std::f64::consts::LN_2 / (2.5 * 365.0);
        assert!((steady(0.0) - leach / 2.0e3).abs() < 1e-9);
        let c = steady(k);
        assert!((c - leach / (2.0e3 + k * 1.0e7)).abs() < 1e-9, "{c}");
    }

    /// With a mixing volume the cell's nitrate no longer follows the saturated volume of the
    /// hydrology: two runs whose storage differs by a factor of 50 (and one that falls nearly
    /// dry every summer) give the same concentrations, the steady state takes the mixing volume
    /// in the denitrification term, and the budget closes.
    #[test]
    fn mixing_volume_sets_the_nitrate_whatever_the_storage() {
        let (leach, q, mixing) = (2.0e4, 4.0e3, 6.0e6);
        let k = 0.05 * std::f64::consts::LN_2 / (2.5 * 365.25);
        let run = |volume: &dyn Fn(usize) -> f64| {
            let mut g = GroundwaterQuality::new(
                GroundwaterParams::default(),
                vec![leach],
                &[0.5],
                vec![200.0],
            );
            g.k_denit_cell = vec![k];
            g.mixing_m3 = vec![mixing];
            let w = |day: usize| UnitGroundwater {
                cell_volume: volume(day),
                cell_recharge: q,
                cell_drain: q,
                ..UnitGroundwater::default()
            };
            g.spin_up(&[w(0)], &[q], &[0.0], &[], &[]);
            let steady = g.cell_concentration(0, w(0).cell_volume).0;
            let start = g.cell[0].nitrate_n_g + g.vadose[0].total() + g.waiting_cell_n_g[0];
            let (mut out, mut denit, mut c) = (0.0, 0.0, Vec::new());
            for day in 0..3000 {
                let d = g.step_unit(0, &w(day));
                out += d.cell.nitrate_out;
                denit += d.cell.nitrate_denitrified;
                c.push(g.cell_concentration(0, w(day).cell_volume).0);
            }
            let end = g.cell[0].nitrate_n_g + g.vadose[0].total() + g.waiting_cell_n_g[0];
            let err = start + 3000.0 * leach - out - denit - end;
            assert!(err.abs() < 1e-9 * 3000.0 * leach, "{err}");
            (steady, c)
        };
        let (s_large, c_large) = run(&|_| 5.0e7);
        let (s_small, c_small) = run(&|_| 1.0e6);
        let (s_dry, c_dry) = run(&|day| {
            if (day % 365) > 200 && (day % 365) < 300 {
                5.0e3
            } else {
                1.0e6
            }
        });
        let expected = leach / (q + k * mixing);
        for s in [s_large, s_small, s_dry] {
            assert!((s - expected).abs() < 1e-9 * expected, "{s} {expected}");
        }
        assert_eq!(c_large, c_small);
        assert_eq!(c_large, c_dry);
        // A store without a mixing volume follows its storage.
        let mut g =
            GroundwaterQuality::new(GroundwaterParams::default(), vec![leach], &[0.5], vec![0.0]);
        g.k_denit_cell = vec![k];
        let w = UnitGroundwater {
            cell_volume: 1.0e6,
            cell_recharge: q,
            cell_drain: q,
            ..UnitGroundwater::default()
        };
        g.spin_up(&[w], &[q], &[0.0], &[], &[]);
        let own = g.cell_concentration(0, w.cell_volume).0;
        assert!((own - leach / (q + k * 1.0e6)).abs() < 1e-9 * own);
        assert!(g.cell_has_water(0, w.cell_volume) && !g.cell_has_water(0, 10.0));
    }

    /// Without a mixing volume (the default: `mixing_m3` empty, or 0 for the unit) the cell is the
    /// box over the saturated volume of the hydrology, as before the tool: the steady state is
    /// `leach / (q + k V)` with the storage, the concentration of every day is the cell's mass
    /// over the day's storage, and an empty table and a 0 entry give the same series.
    #[test]
    fn without_a_mixing_volume_the_cell_keeps_the_hydrology_volume() {
        let (leach, q) = (2.0e4, 4.0e3);
        let k = 0.05 * std::f64::consts::LN_2 / (2.5 * 365.25);
        let volume = |day: usize| 1.0e6 + 4.0e5 * (day as f64 * 0.0172).sin();
        let run = |mixing: Vec<f64>| {
            let mut g = GroundwaterQuality::new(
                GroundwaterParams::default(),
                vec![leach],
                &[0.5],
                vec![0.0],
            );
            g.k_denit_cell = vec![k];
            g.mixing_m3 = mixing;
            let w = |day: usize| UnitGroundwater {
                cell_volume: volume(day),
                cell_recharge: q,
                cell_drain: q,
                ..UnitGroundwater::default()
            };
            g.spin_up(&[w(0)], &[q], &[0.0], &[], &[]);
            let steady = g.cell_concentration(0, w(0).cell_volume).0;
            assert!((steady - leach / (q + k * volume(0))).abs() < 1e-9 * steady);
            let mut c = Vec::new();
            for day in 0..1000 {
                g.step_unit(0, &w(day));
                let own = g.cell_concentration(0, w(day).cell_volume).0;
                assert_eq!(own, g.cell[0].nitrate_n_g / w(day).cell_volume);
                assert_eq!(g.cell_box_volume(0, w(day).cell_volume), w(day).cell_volume);
                c.push(own);
            }
            c
        };
        assert_eq!(run(Vec::new()), run(vec![0.0]));
    }

    /// Reference value: a completely mixed box answers a step of its input with the time
    /// constant V / Q, its mean residence time (Chapra 1997, Surface Water-Quality Modeling,
    /// section 3.1). A mixing water depth of 1.5 m under a recharge of 300 mm a year renews in
    /// 5 years: one residence time after the leaching doubles, the concentration has gone
    /// 1 - 1/e of the way to its new steady state.
    #[test]
    fn mixing_volume_responds_with_its_residence_time() {
        let area = 1.0e7;
        let mixing = mixing_volume_m3(area, 0.0, 1.5);
        assert!((mixing - 1.5e7).abs() < 1e-6);
        assert!((mixing_volume_m3(area, 0.4, 1.5) - 0.6 * 1.5e7).abs() < 1e-6);
        let q = 0.3 * area / 365.25;
        let leach = 10.0 * q; // 10 mg N/L in the seepage water
        let mut g = GroundwaterQuality::new(
            GroundwaterParams {
                vadose_tanks: 1,
                ..GroundwaterParams::default()
            },
            vec![leach],
            &[1e-3],
            vec![0.0],
        );
        g.mixing_m3 = vec![mixing];
        let w = UnitGroundwater {
            cell_volume: 2.0e5,
            cell_recharge: q,
            cell_drain: q,
            ..UnitGroundwater::default()
        };
        g.spin_up(&[w], &[q], &[0.0], &[], &[]);
        let c0 = g.cell_concentration(0, w.cell_volume).0;
        assert!((c0 - 10.0).abs() < 1e-9, "{c0}");
        g.leaching_n_g_day[0] = 2.0 * leach;
        g.carrier_cell_mg_l[0] = 20.0;
        let days = (5.0 * 365.25) as usize;
        for _ in 0..days {
            g.step_unit(0, &w);
        }
        let share = (g.cell_concentration(0, w.cell_volume).0 - 10.0) / 10.0;
        let expected = 1.0 - (-1.0f64).exp();
        assert!((share - expected).abs() < 0.01, "{share} {expected}");
    }

    /// Two aquifer cells: an upland cell with fields and a well but no drain gives its recharge
    /// to a valley cell that drains to the river. The nitrate leaves the upland cell with the
    /// lateral flow (before, only the drain and the well took mass out, so the upland cell
    /// concentrated its leaching in the well's small outflow: the tap water of Haag on the Ybbs
    /// had 158 mg NO3/L while its river had 20).
    #[test]
    fn lateral_aquifer_flow_carries_nitrate_downhill() {
        let leach = 1.0e5; // g N a day on the upland cell
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![leach, 0.0],
            &[0.01, 0.01],
            vec![100.0, 100.0],
        );
        let upland = UnitGroundwater {
            cell_volume: 4.0e7,
            cell_pumping: 500.0,
            cell_recharge: 1.0e4,
            cell_lateral_out: 9.5e3,
            ..UnitGroundwater::default()
        };
        let valley = UnitGroundwater {
            cell_volume: 2.0e7,
            cell_drain: 1.5e4,
            cell_recharge: 5.5e3,
            ..UnitGroundwater::default()
        };
        let water = [upland, valley];
        let lateral = [(0, 1, 9.5e3)];
        g.spin_up(&water, &[500.0, 1.5e4], &[0.0, 0.0], &lateral, &[0, 1]);
        // Steady state: the upland leaching leaves with all its outflow (well and lateral).
        let c_up = g.cell_concentration(0, upland.cell_volume).0;
        assert!((c_up - leach / 1.0e4).abs() < 1e-6 * c_up, "{c_up}");
        let c_valley = g.cell_concentration(1, valley.cell_volume).0;
        assert!(
            (c_valley - leach * 0.95 / 1.5e4).abs() < 1e-6 * c_valley,
            "{c_valley}"
        );
        // Daily steps keep the steady state and conserve mass.
        let start: f64 = g.cell.iter().map(|c| c.nitrate_n_g).sum::<f64>()
            + g.vadose.iter().map(Vadose::total).sum::<f64>();
        let (mut river, mut wells) = (0.0, 0.0);
        let days = 3000;
        for _ in 0..days {
            let d: Vec<UnitGroundwaterDay> = (0..2).map(|u| g.step_unit(u, &water[u])).collect();
            g.receive_lateral(&lateral, &d, &water);
            river += d.iter().map(|x| x.to_river.n_g).sum::<f64>();
            wells += d[0].cell.nitrate_out - d[0].to_river.n_g - d[0].lateral_n_g;
        }
        let end: f64 = g.cell.iter().map(|c| c.nitrate_n_g).sum::<f64>()
            + g.vadose.iter().map(Vadose::total).sum::<f64>();
        let err = start + leach * f64::from(days) - river - wells - end;
        assert!(err.abs() < 1e-6 * leach * f64::from(days), "{err}");
        let c_up_end = g.cell_concentration(0, upland.cell_volume).0;
        assert!((c_up_end - c_up).abs() < 0.01 * c_up);
        // The well draws the upland water, not leaching / pumping (200 times more).
        assert!(c_up < 0.1 * leach / upland.cell_pumping);
    }

    #[test]
    fn groundwater_nitrogen_budget_closes() {
        let mut g = GroundwaterQuality::new(
            GroundwaterParams {
                k_denit_per_day: 1e-4,
                vadose_tanks: 3,
            },
            vec![2.0e4],
            &[8.0],
            vec![150.0],
        );
        let w = unit(0.5);
        let start_n = g.vadose[0].total() + g.cell[0].nitrate_n_g + g.karst[0].nitrate_n_g;
        let mut leached = 0.0;
        let (mut out, mut denit) = (0.0, 0.0);
        for _ in 0..(365 * 20) {
            let d = g.step_unit(0, &w);
            leached += 2.0e4;
            out += d.cell.nitrate_out + d.karst.nitrate_out;
            denit += d.cell.nitrate_denitrified + d.karst.nitrate_denitrified;
        }
        let end_n = g.vadose[0].total()
            + g.cell[0].nitrate_n_g
            + g.karst[0].nitrate_n_g
            + g.waiting_cell_n_g[0]
            + g.waiting_karst_n_g[0];
        let err = start_n + leached - out - denit - end_n;
        assert!(err.abs() < 1e-6 * leached, "{err}");
        assert!(g.cell[0].nitrate_n_g >= 0.0 && g.karst[0].tds_g >= 0.0);
    }

    #[test]
    fn spun_up_groundwater_is_in_steady_state() {
        let w = unit(0.3);
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![1.5e4],
            &[6.0],
            vec![200.0],
        );
        // Steady-state flows: cell outflow = recharge, karst spring = input.
        let mut w2 = w;
        w2.cell_drain = w.cell_recharge - w.cell_pumping;
        g.spin_up(
            &[w2],
            &[w2.cell_drain + w2.cell_pumping],
            &[w2.karst_spring],
            &[],
            &[],
        );
        let before = (
            g.cell[0].nitrate_n_g,
            g.karst[0].nitrate_n_g,
            g.cell[0].tds_g,
        );
        for _ in 0..365 {
            g.step_unit(0, &w2);
        }
        let after = (
            g.cell[0].nitrate_n_g,
            g.karst[0].nitrate_n_g,
            g.cell[0].tds_g,
        );
        assert!(
            (after.0 - before.0).abs() < 1e-6 * before.0,
            "{before:?} {after:?}"
        );
        assert!((after.1 - before.1).abs() < 1e-6 * before.1);
        assert!((after.2 - before.2).abs() < 1e-6 * before.2);
    }

    #[test]
    fn spin_up_of_a_store_without_outflow_stays_finite() {
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![1.0e4],
            &[5.0],
            vec![100.0],
        );
        let mut w = unit(0.0);
        w.cell_drain = 0.0;
        w.cell_pumping = 0.0;
        g.spin_up(&[w], &[0.0], &[0.0], &[], &[]);
        let c = g.cell_concentration(0, w.cell_volume).0;
        // L / (V / T) per m3: 1e4 g/day * 73000 days / 5e6 m3 = 146 mg/L at most.
        assert!(c.is_finite() && c <= 1.0e4 * MAX_RESIDENCE_DAYS / w.cell_volume * 1.0001);
    }

    #[test]
    fn halved_leaching_lowers_nitrate_only_after_the_vadose_delay() {
        let flow = unit(0.0);
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![2.0e4],
            &[15.0],
            vec![0.0],
        );
        let mut w = flow;
        w.cell_drain = w.cell_recharge - w.cell_pumping;
        g.spin_up(&[w], &[w.cell_recharge], &[1.0], &[], &[]);
        let c0 = g.cell_concentration(0, w.cell_volume).0;
        g.leaching_n_g_day[0] *= 0.5;
        for _ in 0..(365 * 2) {
            g.step_unit(0, &w);
        }
        let c2 = g.cell_concentration(0, w.cell_volume).0;
        assert!(c2 > 0.95 * c0, "no change expected for years: {c0} {c2}");
        for _ in 0..(365 * 80) {
            g.step_unit(0, &w);
        }
        let c80 = g.cell_concentration(0, w.cell_volume).0;
        assert!(c80 < 0.6 * c0, "{c0} {c80}");
    }

    #[test]
    fn karst_spring_carries_nitrate_and_withdrawal_reduces_river_share() {
        let mut g = GroundwaterQuality::new(
            GroundwaterParams::default(),
            vec![1.0e4],
            &[5.0],
            vec![100.0],
        );
        let mut w = unit(1.0);
        w.cell_drain = 0.0;
        g.karst[0].nitrate_n_g = 3.0 * w.karst_volume;
        let a = g.step_unit(0, &w);
        w.karst_withdrawn = 0.0;
        g.karst[0].nitrate_n_g = 3.0 * w.karst_volume;
        let b = g.step_unit(0, &w);
        assert!(b.to_river.n_g > a.to_river.n_g);
        assert!(a.to_river.n_g > 0.0);
    }
}
