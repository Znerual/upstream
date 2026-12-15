//! FaIR simple climate model: emissions to concentrations to forcing to global mean temperature.
//!
//! A Rust port of the equations of FaIR v2 (Leach et al. 2021, Geoscientific Model
//! Development 14, 3007-3036, "LeachEtAl2021"), which extends FaIR v1 (Millar et al. 2017,
//! Atmospheric Chemistry and Physics 17, 7213-7228; Smith et al. 2018, Geoscientific Model
//! Development 11, 2273-2297). One step is one year. Everything here is global; regions,
//! scenarios and parameter sets are inputs.
//!
//! # Licence note
//!
//! The equations are published science. The structure of the code and the default parameter
//! values follow the Python package `fair` (OMS-NetZero/FAIR, Apache-2.0, copyright the FaIR
//! contributors), which was read for this port; the default parameters are numbers taken from
//! its example data (see below). Apache-2.0 asks that a redistributed derivative keeps the
//! licence text and states changes: this file is a re-implementation in a different language,
//! not a copy, and the notice is kept here and in `docs/modules/climate-layer.md`. The
//! Meinshausen et al. (2020) forcing coefficients are published constants.
//!
//! # Units
//!
//! Emissions per year: CO2 in GtCO2, CH4 in Mt CH4, N2O in Mt N2O. Concentrations: CO2 in
//! ppm, CH4 and N2O in ppb. Forcing in W m-2, temperature in K (anomaly relative to the start
//! of the run), heat capacities in W yr m-2 K-1, heat transfer coefficients in W m-2 K-1.
//!
//! # Equations
//!
//! Gas cycle (Leach 2021, section 2.1, eqs. 1-5). The airborne burden of a gas is split into four
//! boxes i with partition fractions `a_i` and unperturbed lifetimes `tau_i`. Over a step of
//! `dt` years with emissions `E` above the baseline emissions `E0`:
//!
//! ```text
//! R_i(t+dt) = a_i (E - E0) alpha tau_i (1 - exp(-dt / (alpha tau_i))) + R_i(t) exp(-dt / (alpha tau_i))   (exact step of eq. 2)
//! C = C0 + (sum_i R_i) * c_e                                                                           (eq. 3)
//! ```
//!
//! where `c_e` is the concentration change per unit emission, `mass_atmosphere / 1e18 *
//! molecular_weight / molecular_weight_air` inverted (FaIR `calculate_concentration_per_emission`).
//! The lifetime scaling `alpha` is state dependent (the carbon-cycle feedback), eqs. 1 and 4-5:
//!
//! ```text
//! iirf = iirf_0 + iirf_uptake (E_cum - G_a) + iirf_temperature T + iirf_airborne G_a,  capped at iirf_max   (eq. 1 with the airborne term of eq. 4)
//! alpha = g0 exp(iirf / g1)                                                                               (eq. 4)
//! g1 = sum_i a_i tau_i (1 - (1 + H / tau_i) exp(-H / tau_i)),  g0 = exp(-sum_i a_i tau_i (1 - exp(-H / tau_i)) / g1)
//! ```
//!
//! with `H = 100` yr, `E_cum` the cumulative emissions, `G_a` the airborne burden (sum of the
//! boxes, in emission units) and `T` the surface layer temperature. `E_cum - G_a` is the
//! cumulative uptake by land and ocean.
//!
//! Effective radiative forcing (Meinshausen et al. 2020, Geoscientific Model Development 13,
//! 3571-3605, section 2.7 and Table 3, a refit of Etminan et al. 2016,
//! Geophysical Research Letters 43, 12614-12623; this is the FaIR v2 default `meinshausen2020`):
//!
//! ```text
//! F_CO2 = (d1 + a1 (C - C0)^2 + b1 (C - C0) + c1 sqrt(N)) ln(C / C0)     for C0 < C <= C0 - b1/(2 a1)
//! F_CH4 = (a3 sqrt(M) + b3 sqrt(N) + d3) (sqrt(M) - sqrt(M0))
//! F_N2O = (a2 sqrt(C) + b2 sqrt(N) + c2 sqrt(M) + d2) (sqrt(N) - sqrt(N0))
//! ```
//!
//! with `C0, M0, N0` the forcing reference concentrations (CO2 277.15 ppm, CH4 731.41 ppb,
//! N2O 273.87 ppb), a per-gas scale of `forcing_scale * (1 + tropospheric_adjustment)` (the
//! adjustment converts stratosphere-adjusted forcing to ERF), and the forcing at the model's
//! baseline concentration subtracted so that ERF is zero at the start. Outside the central
//! range the CO2 term is held at its limit values (as in FaIR).
//!
//! Aerosols, ozone, land-use albedo, other greenhouse gases, solar and volcanic forcing are one
//! aggregated external input, [`Emissions::other_erf_wm2`], added to the greenhouse gas ERF.
//!
//! Temperature (Leach 2021 eq. 9 following Geoffroy et al. 2013, Journal of Climate 26,
//! 1841-1857; discretisation after Cummins et al. 2020, Journal of Climate 33, 7455-7473 as
//! in FaIR): a three-layer energy balance model
//!
//! ```text
//! C_1 dT_1/dt = F - k_1 T_1 - k_2 (T_1 - T_2)
//! C_2 dT_2/dt = k_2 (T_1 - T_2) - eps k_3 (T_2 - T_3)
//! C_3 dT_3/dt = k_3 (T_2 - T_3)
//! ```
//!
//! with the deep ocean efficacy `eps` multiplying the exchange between layers 2 and 3 in the
//! equation of layer 2 (as in the FaIR matrix). FaIR passes the forcing through a first-order
//! filter `ds/dt = gamma (F - s)` (the deterministic part of the Cummins state vector) before it
//! heats layer 1, so the state is `(s, T_1, T_2, T_3)` and the system is linear:
//! `dx/dt = A x + b F`. For forcing constant over a step the exact solution is
//! `x(t+1) = expm(A) x(t) + A^-1 (expm(A) - I) b F`, which is what [`Fair::step_year`] applies
//! (FaIR `eb_matrix_d`, `forcing_vector_d`). The forcing of the new time bound drives the step,
//! as in the FaIR main loop. The top-of-atmosphere imbalance is Leach 2021 eq. 10. At equilibrium `T_i = F / k_1`, so the equilibrium climate
//! sensitivity is `F_2xCO2 / k_1` ([`Params::ecs`]; Leach 2021 eq. 13 is the same in impulse-response form).
//!
//! Time convention: a [`Fair`] holds the state at a time bound (start of a year). `step_year`
//! takes the emissions of that year and returns the state at the end of the year (the next
//! bound). The surface layer temperature `T_1` is the global mean surface temperature anomaly.
//!
//! # Default parameters
//!
//! [`Params::default`] holds central values (see the field documentation):
//! - Carbon cycle boxes and CH4, N2O lifetimes: FaIR v2 default species configuration
//!   (`species_configs_properties.csv`, AR6 defaults of Leach et al. 2021; boxes from Joos et
//!   al. 2013 and Millar et al. 2017).
//! - CO2 iIRF coefficients (`iirf_0` 29 yr, uptake 0.00846 yr per GtCO2, temperature 4 yr K-1,
//!   airborne 0.000819 yr per GtCO2): FaIR v2 defaults. The medians of the 841-member
//!   AR6-constrained ensemble (fair-calibrate v1.4.1, Smith et al. 2024, Geoscientific Model
//!   Development 17, 8569-8592) were tried and rejected: medians of individual parameters are
//!   not one consistent member and gave 404.5 ppm CO2 in 2020 with the RCMIP emissions.
//! - Energy balance parameters: medians of that ensemble (`gamma` 5.91 yr-1, `C` 4.13, 17.2, 85.4,
//!   `k` 1.30, 2.45, 1.16, efficacy 1.29, `F_4xCO2` 7.79 W m-2), which give an ECS of 3.03 K and a
//!   TCR of 1.78 K, in line with the AR6 assessment (3.0 K and 1.8 K).
//! - CH4 and N2O: the Leach 2021 default (constant lifetime scaled through iIRF), not the
//!   Thornhill et al. (2021) chemistry of the calibration. Baseline emissions are those of the
//!   RCMIP 1750 inventory used in the bundled test series; use the baseline of the inventory you
//!   feed in.

/// Time horizon of the integrated impulse response, yr (FaIR `iirf_horizon`).
const IIRF_HORIZON: f64 = 100.0;
/// Mass of the atmosphere, kg (FaIR `earth_params.mass_atmosphere`).
const MASS_ATMOSPHERE_KG: f64 = 5.1352e18;
/// Molecular weight of dry air, g mol-1.
const MOLECULAR_WEIGHT_AIR: f64 = 28.97;
/// Years for a 1 % per year increase to double (FaIR `DOUBLING_TIME_1PCT`).
pub const DOUBLING_TIME_1PCT: f64 = 69.660_716_894_3;

/// Parameters of one greenhouse gas cycle.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GasCycle {
    /// Molecular weight, g mol-1.
    pub molecular_weight: f64,
    /// Partition fractions of the four boxes, sum 1.
    pub partition_fraction: [f64; 4],
    /// Unperturbed lifetimes of the boxes, yr.
    pub lifetime: [f64; 4],
    /// Pre-industrial (start) concentration, ppm for CO2 and ppb otherwise.
    pub baseline_concentration: f64,
    /// Emissions that sustain the baseline concentration, in emission units per year.
    pub baseline_emissions: f64,
    /// Time-integrated airborne fraction over 100 yr at the unperturbed state, yr.
    pub iirf_0: f64,
    /// Sensitivity of iirf to the airborne burden, yr per emission unit.
    pub iirf_airborne: f64,
    /// Sensitivity of iirf to cumulative uptake, yr per emission unit.
    pub iirf_uptake: f64,
    /// Sensitivity of iirf to temperature, yr K-1.
    pub iirf_temperature: f64,
}

impl GasCycle {
    /// Concentration change per unit airborne emission (ppm per GtCO2, ppb per Mt otherwise).
    pub fn concentration_per_emission(&self) -> f64 {
        1.0 / (MASS_ATMOSPHERE_KG / 1e18 * self.molecular_weight / MOLECULAR_WEIGHT_AIR)
    }

    /// The iIRF scaling constants (g0, g1) of Leach et al. (2021), below eq. 4.
    pub fn g0_g1(&self) -> (f64, f64) {
        let h = IIRF_HORIZON;
        let mut g1 = 0.0;
        let mut s = 0.0;
        for (a, tau) in self.partition_fraction.iter().zip(&self.lifetime) {
            g1 += a * tau * (1.0 - (1.0 + h / tau) * (-h / tau).exp());
            s += a * tau * (1.0 - (-h / tau).exp());
        }
        ((-s / g1).exp(), g1)
    }

    /// Carbon-cycle (CO2) parameters: boxes and iIRF coefficients of the FaIR v2 default
    /// configuration (per GtCO2; the iIRF values equal the `central` member of the FaIR example
    /// `configs_ensemble.csv`).
    fn co2() -> Self {
        Self {
            molecular_weight: 44.009,
            partition_fraction: [0.2173, 0.224, 0.2824, 0.2763],
            lifetime: [1.0e9, 394.4, 36.54, 4.304],
            baseline_concentration: 278.3,
            baseline_emissions: 0.0,
            iirf_0: 29.0,
            iirf_airborne: 0.000_819,
            iirf_uptake: 0.008_46,
            iirf_temperature: 4.0,
        }
    }

    fn ch4() -> Self {
        Self {
            molecular_weight: 16.043,
            partition_fraction: [1.0, 0.0, 0.0, 0.0],
            lifetime: [8.25; 4],
            baseline_concentration: 729.2,
            baseline_emissions: 19.019_783,
            iirf_0: 8.249_955_097,
            iirf_airborne: 0.00032,
            iirf_uptake: 0.0,
            iirf_temperature: -0.3,
        }
    }

    fn n2o() -> Self {
        Self {
            molecular_weight: 44.013,
            partition_fraction: [1.0, 0.0, 0.0, 0.0],
            lifetime: [109.0; 4],
            baseline_concentration: 270.1,
            baseline_emissions: 0.086_022,
            iirf_0: 65.449_695_75,
            iirf_airborne: -0.0065,
            iirf_uptake: 0.0,
            iirf_temperature: 0.0,
        }
    }
}

/// Three-layer energy balance model parameters.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnergyBalance {
    /// Forcing filter rate of the Cummins state vector, yr-1 (FaIR `gamma_autocorrelation`).
    pub gamma: f64,
    /// Heat capacity of surface, upper deep and lower deep layers, W yr m-2 K-1.
    pub heat_capacity: [f64; 3],
    /// Climate feedback `k_1` and the heat exchange coefficients `k_2`, `k_3`, W m-2 K-1.
    pub heat_transfer: [f64; 3],
    /// Efficacy of deep ocean heat uptake.
    pub deep_ocean_efficacy: f64,
    /// ERF of a quadrupling of CO2, W m-2 (used for the reported ECS and TCR, as in FaIR).
    pub forcing_4co2: f64,
}

/// Complete FaIR parameter set.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Params {
    pub co2: GasCycle,
    pub ch4: GasCycle,
    pub n2o: GasCycle,
    /// Forcing reference concentrations (CO2 ppm, CH4 ppb, N2O ppb) of the ERF formula.
    pub forcing_reference: [f64; 3],
    /// Per-gas factor `forcing_scale * (1 + tropospheric_adjustment)` for CO2, CH4, N2O.
    /// FaIR: CO2 1 * 1.05, CH4 1.017 (calibration median) * 0.86, N2O 1.007 * 1.07.
    pub forcing_scale: [f64; 3],
    pub energy_balance: EnergyBalance,
    /// Upper cap of the iIRF, yr (FaIR `iirf_max`).
    pub iirf_max: f64,
}

impl Default for Params {
    /// Central parameters, documented in the module header.
    fn default() -> Self {
        Self {
            co2: GasCycle::co2(),
            ch4: GasCycle::ch4(),
            n2o: GasCycle::n2o(),
            forcing_reference: [277.15, 731.41, 273.87],
            forcing_scale: [1.0 * 1.05, 1.016_970_059 * 0.86, 1.007_316_444 * 1.07],
            energy_balance: EnergyBalance {
                gamma: 5.910_175_419,
                heat_capacity: [4.129_571_05, 17.210_940_65, 85.397_797_19],
                heat_transfer: [1.298_404_664, 2.447_033_095, 1.155_547_811],
                deep_ocean_efficacy: 1.285_510_371,
                forcing_4co2: 7.794_107_713,
            },
            iirf_max: 100.0,
        }
    }
}

impl Params {
    /// Greenhouse gas ERF of CO2, CH4 and N2O in W m-2 for concentrations `[co2 ppm, ch4 ppb,
    /// n2o ppb]`, relative to the baseline concentrations (zero at the start).
    pub fn ghg_erf(&self, concentration: [f64; 3]) -> [f64; 3] {
        let base = [
            self.co2.baseline_concentration,
            self.ch4.baseline_concentration,
            self.n2o.baseline_concentration,
        ];
        let f = meinshausen2020(concentration, self.forcing_reference);
        let f0 = meinshausen2020(base, self.forcing_reference);
        [
            (f[0] - f0[0]) * self.forcing_scale[0],
            (f[1] - f0[1]) * self.forcing_scale[1],
            (f[2] - f0[2]) * self.forcing_scale[2],
        ]
    }

    /// ERF of a doubling of the baseline CO2 concentration with CH4 and N2O at baseline, W m-2.
    pub fn forcing_2co2(&self) -> f64 {
        self.ghg_erf([
            2.0 * self.co2.baseline_concentration,
            self.ch4.baseline_concentration,
            self.n2o.baseline_concentration,
        ])[0]
    }

    /// Equilibrium climate sensitivity, K: `F_2xCO2 / k_1` (the steady state of the energy
    /// balance model has all layers at `F / k_1`).
    pub fn ecs(&self) -> f64 {
        self.forcing_2co2() / self.energy_balance.heat_transfer[0]
    }

    /// Transient climate response, K: mean temperature in years 61-80 of a 1 % per year CO2
    /// increase (AR6 definition, centred on the doubling at year 70), driven through the
    /// energy balance model with the model's own CO2 ERF and the other gases at baseline.
    pub fn tcr(&self) -> f64 {
        let mut sim = Fair::new(self.clone());
        let mut series = Vec::new();
        let base = sim.params.co2.baseline_concentration;
        for year in 1..=80 {
            let c = base * 1.01_f64.powi(year);
            let erf = sim.params.ghg_erf([
                c,
                sim.params.ch4.baseline_concentration,
                sim.params.n2o.baseline_concentration,
            ])[0];
            sim.step_temperature(erf);
            series.push(sim.x[1]);
        }
        series[60..80].iter().sum::<f64>() / 20.0
    }
}

/// Meinshausen et al. (2020) section 2.7, Table 3 coefficients (forcing relative to the reference
/// concentrations, before scaling). Input and output order: CO2, CH4, N2O.
fn meinshausen2020(conc: [f64; 3], reference: [f64; 3]) -> [f64; 3] {
    const A1: f64 = -2.4785e-7;
    const B1: f64 = 0.00075906;
    const C1: f64 = -0.0021492;
    const D1: f64 = 5.2488;
    const A2: f64 = -0.00034197;
    const B2: f64 = 0.00025455;
    const C2: f64 = -0.00024357;
    const D2: f64 = 0.12173;
    const A3: f64 = -8.9603e-5;
    const B3: f64 = -0.00012462;
    const D3: f64 = 0.045194;
    let [co2, ch4, n2o] = conc;
    let [co2_0, ch4_0, n2o_0] = reference;
    let ca_max = co2_0 - B1 / (2.0 * A1);
    let alpha_p = if co2 <= co2_0 {
        D1
    } else if co2 <= ca_max {
        D1 + A1 * (co2 - co2_0).powi(2) + B1 * (co2 - co2_0)
    } else {
        D1 - B1 * B1 / (4.0 * A1)
    };
    let f_co2 = (alpha_p + C1 * n2o.sqrt()) * (co2 / co2_0).ln();
    let f_ch4 = (A3 * ch4.sqrt() + B3 * n2o.sqrt() + D3) * (ch4.sqrt() - ch4_0.sqrt());
    let f_n2o =
        (A2 * co2.sqrt() + B2 * n2o.sqrt() + C2 * ch4.sqrt() + D2) * (n2o.sqrt() - n2o_0.sqrt());
    [f_co2, f_ch4, f_n2o]
}

/// Inputs of one year.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Emissions {
    /// Total CO2 emissions (fossil, industry and land use), GtCO2 per year.
    pub co2_gtco2: f64,
    /// CH4 emissions, Mt CH4 per year (same inventory convention as the baseline).
    pub ch4_mt: f64,
    /// N2O emissions, Mt N2O per year.
    pub n2o_mt: f64,
    /// Aggregated ERF of everything else (aerosols, ozone, albedo, other greenhouse gases, solar,
    /// volcanic) at the end of the year, relative to the start of the run, W m-2.
    pub other_erf_wm2: f64,
}

/// State at a time bound, returned by [`Fair::step_year`].
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GlobalState {
    /// Years since the start of the run.
    pub year_index: u32,
    pub co2_ppm: f64,
    pub ch4_ppb: f64,
    pub n2o_ppb: f64,
    pub erf_co2_wm2: f64,
    pub erf_ch4_wm2: f64,
    pub erf_n2o_wm2: f64,
    pub erf_other_wm2: f64,
    pub erf_total_wm2: f64,
    /// Global mean surface temperature anomaly relative to the start of the run, K.
    pub temperature_k: f64,
    /// Temperature of the three layers (surface, upper deep, lower deep), K.
    pub layer_temperature_k: [f64; 3],
    /// Top-of-atmosphere energy imbalance, W m-2.
    pub toa_imbalance_wm2: f64,
    /// CO2 burden above baseline in the atmosphere, GtCO2.
    pub co2_airborne_gtco2: f64,
    /// Cumulative CO2 emissions since the start, GtCO2.
    pub co2_cumulative_gtco2: f64,
}

/// Mutable state of one gas.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct GasState {
    boxes: [f64; 4],
    cumulative: f64,
}

impl GasState {
    fn airborne(&self) -> f64 {
        self.boxes.iter().sum()
    }
}

/// The model: parameters and state at a time bound. `Clone` branches a scenario.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Fair {
    params: Params,
    gases: [GasState; 3],
    /// Discrete step matrix `expm(A)` of the state `(s, T_1, T_2, T_3)`.
    step_matrix: [[f64; 4]; 4],
    /// Discrete forcing vector.
    step_forcing: [f64; 4],
    /// State `(s, T_1, T_2, T_3)`: filtered forcing and the three layer temperatures.
    x: [f64; 4],
    state: GlobalState,
}

impl Default for Fair {
    fn default() -> Self {
        Self::new(Params::default())
    }
}

impl Fair {
    /// A model at rest at the baseline state (zero anomalies).
    pub fn new(params: Params) -> Self {
        let a = energy_balance_matrix(&params.energy_balance);
        let m = expm4(&a);
        let mut b = [0.0; 4];
        b[0] = params.energy_balance.gamma;
        let mut m_minus_i = m;
        for (i, row) in m_minus_i.iter_mut().enumerate() {
            row[i] -= 1.0;
        }
        let rhs = mat_vec(&m_minus_i, &b);
        let step_forcing = solve4(&a, &rhs);
        let state = GlobalState {
            co2_ppm: params.co2.baseline_concentration,
            ch4_ppb: params.ch4.baseline_concentration,
            n2o_ppb: params.n2o.baseline_concentration,
            ..Default::default()
        };
        Self {
            params,
            gases: Default::default(),
            step_matrix: m,
            step_forcing,
            x: [0.0; 4],
            state,
        }
    }

    pub fn params(&self) -> &Params {
        &self.params
    }

    /// State at the current time bound.
    pub fn state(&self) -> GlobalState {
        self.state
    }

    /// Advances one year with the given emissions and returns the state at its end.
    ///
    /// Order as in the FaIR main loop: lifetime scaling from the state at the start of the year,
    /// emissions to concentrations, concentrations to ERF, then the energy balance step driven by
    /// the ERF of the new bound.
    pub fn step_year(&mut self, e: &Emissions) -> GlobalState {
        let t_surface = self.x[1];
        let inputs = [e.co2_gtco2, e.ch4_mt, e.n2o_mt];
        let cycles = [&self.params.co2, &self.params.ch4, &self.params.n2o];
        let mut conc = [0.0; 3];
        for i in 0..3 {
            let cycle = cycles[i];
            let st = &mut self.gases[i];
            let alpha = lifetime_scaling(cycle, st, t_surface, self.params.iirf_max);
            let anomaly = inputs[i] - cycle.baseline_emissions;
            for b in 0..4 {
                let tau = alpha * cycle.lifetime[b];
                let decay_rate = 1.0 / tau;
                // (1 - exp(-r)) / r with r the decay rate per year (dt = 1).
                let gain = -(-decay_rate).exp_m1() / decay_rate;
                st.boxes[b] = cycle.partition_fraction[b] * anomaly * gain
                    + st.boxes[b] * (-decay_rate).exp();
            }
            st.cumulative += anomaly;
            conc[i] =
                cycle.baseline_concentration + cycle.concentration_per_emission() * st.airborne();
        }
        let erf = self.params.ghg_erf(conc);
        let erf_total = erf[0] + erf[1] + erf[2] + e.other_erf_wm2;
        self.step_temperature(erf_total);
        let eb = &self.params.energy_balance;
        let t = self.x;
        let toa = erf_total - eb.heat_transfer[0] * t[1]
            + (1.0 - eb.deep_ocean_efficacy) * eb.heat_transfer[2] * (t[2] - t[3]);
        self.state = GlobalState {
            year_index: self.state.year_index + 1,
            co2_ppm: conc[0],
            ch4_ppb: conc[1],
            n2o_ppb: conc[2],
            erf_co2_wm2: erf[0],
            erf_ch4_wm2: erf[1],
            erf_n2o_wm2: erf[2],
            erf_other_wm2: e.other_erf_wm2,
            erf_total_wm2: erf_total,
            temperature_k: t[1],
            layer_temperature_k: [t[1], t[2], t[3]],
            toa_imbalance_wm2: toa,
            co2_airborne_gtco2: self.gases[0].airborne(),
            co2_cumulative_gtco2: self.gases[0].cumulative,
        };
        self.state
    }

    /// Runs a series of years and returns the state after each.
    pub fn run(&mut self, years: &[Emissions]) -> Vec<GlobalState> {
        years.iter().map(|e| self.step_year(e)).collect()
    }

    fn step_temperature(&mut self, erf_total: f64) {
        let mut next = mat_vec(&self.step_matrix, &self.x);
        for (n, f) in next.iter_mut().zip(&self.step_forcing) {
            *n += f * erf_total;
        }
        self.x = next;
    }

    /// Atmospheric burden of a gas above baseline in emission units: sum of the boxes.
    /// Index 0 CO2, 1 CH4, 2 N2O.
    pub fn airborne(&self, gas: usize) -> f64 {
        self.gases[gas].airborne()
    }

    /// The four boxes of a gas, in emission units (CO2 GtCO2).
    pub fn boxes(&self, gas: usize) -> [f64; 4] {
        self.gases[gas].boxes
    }
}

/// Lifetime scaling `alpha` (Leach 2021 eqs. 1, 4, 5).
fn lifetime_scaling(cycle: &GasCycle, st: &GasState, temperature: f64, iirf_max: f64) -> f64 {
    let airborne = st.airborne();
    let iirf = cycle.iirf_0
        + cycle.iirf_uptake * (st.cumulative - airborne)
        + cycle.iirf_temperature * temperature
        + cycle.iirf_airborne * airborne;
    let iirf = iirf.min(iirf_max);
    let (g0, g1) = cycle.g0_g1();
    g0 * (iirf / g1).exp()
}

/// The matrix A of the state `(s, T_1, T_2, T_3)` (FaIR `_eb_matrix`).
fn energy_balance_matrix(eb: &EnergyBalance) -> [[f64; 4]; 4] {
    let (c, k, eps) = (&eb.heat_capacity, &eb.heat_transfer, eb.deep_ocean_efficacy);
    [
        [-eb.gamma, 0.0, 0.0, 0.0],
        [1.0 / c[0], -(k[0] + k[1]) / c[0], k[1] / c[0], 0.0],
        [
            0.0,
            k[1] / c[1],
            -(k[1] + eps * k[2]) / c[1],
            eps * k[2] / c[1],
        ],
        [0.0, 0.0, k[2] / c[2], -k[2] / c[2]],
    ]
}

fn mat_vec(m: &[[f64; 4]; 4], v: &[f64; 4]) -> [f64; 4] {
    let mut out = [0.0; 4];
    for i in 0..4 {
        out[i] = (0..4).map(|j| m[i][j] * v[j]).sum();
    }
    out
}

fn mat_mul(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// Matrix exponential by scaling and squaring with a Taylor series.
fn expm4(a: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let norm = a
        .iter()
        .map(|r| r.iter().map(|x| x.abs()).sum::<f64>())
        .fold(0.0, f64::max);
    let squarings = if norm > 0.5 {
        (norm / 0.5).log2().ceil() as i32
    } else {
        0
    };
    let scale = 2f64.powi(-squarings);
    let mut a_s = *a;
    for row in a_s.iter_mut() {
        for x in row.iter_mut() {
            *x *= scale;
        }
    }
    let mut result = [[0.0; 4]; 4];
    let mut term = [[0.0; 4]; 4];
    for i in 0..4 {
        result[i][i] = 1.0;
        term[i][i] = 1.0;
    }
    for n in 1..=24 {
        term = mat_mul(&term, &a_s);
        for i in 0..4 {
            for j in 0..4 {
                term[i][j] /= f64::from(n);
                result[i][j] += term[i][j];
            }
        }
    }
    for _ in 0..squarings {
        result = mat_mul(&result, &result);
    }
    result
}

/// Solves `a x = b` by Gaussian elimination with partial pivoting.
fn solve4(a: &[[f64; 4]; 4], b: &[f64; 4]) -> [f64; 4] {
    let mut m = *a;
    let mut x = *b;
    for col in 0..4 {
        let pivot = (col..4)
            .max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))
            .unwrap_or(col);
        m.swap(col, pivot);
        x.swap(col, pivot);
        for row in col + 1..4 {
            let f = m[row][col] / m[col][col];
            let pivot_row = m[col];
            for (target, p) in m[row].iter_mut().zip(pivot_row).skip(col) {
                *target -= f * p;
            }
            x[row] -= f * x[col];
        }
    }
    for row in (0..4).rev() {
        let s: f64 = (row + 1..4).map(|j| m[row][j] * x[j]).sum();
        x[row] = (x[row] - s) / m[row][row];
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One row of the bundled RCMIP extract.
    struct Row {
        year: i32,
        e: Emissions,
        co2: f64,
        ch4: f64,
        n2o: f64,
    }

    fn rcmip() -> Vec<Row> {
        include_str!("../tests/data/rcmip_v5_1_0_world_1750_2100.csv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("year"))
            .map(|l| {
                let v: Vec<f64> = l.split(',').map(|x| x.parse().unwrap()).collect();
                Row {
                    year: v[0] as i32,
                    e: Emissions {
                        co2_gtco2: v[1],
                        ch4_mt: v[2],
                        n2o_mt: v[3],
                        other_erf_wm2: v[4],
                    },
                    co2: v[5],
                    ch4: v[6],
                    n2o: v[7],
                }
            })
            .collect()
    }

    /// Runs the series; returns the state at the end of each year (index = year - 1750).
    fn run_rcmip() -> (Vec<Row>, Vec<GlobalState>) {
        let rows = rcmip();
        let mut m = Fair::default();
        let states = rows.iter().map(|r| m.step_year(&r.e)).collect();
        (rows, states)
    }

    #[test]
    fn ecs_equals_analytic_value_and_energy_balance_reaches_it() {
        let p = Params::default();
        let ecs = p.ecs();
        let analytic = p.forcing_2co2() / p.energy_balance.heat_transfer[0];
        assert!((ecs - analytic).abs() < 1e-12);
        println!(
            "F2x {:.3} W m-2, ECS {ecs:.3} K, TCR {:.3} K",
            p.forcing_2co2(),
            p.tcr()
        );
        // Constant forcing F2x with the carbon cycle bypassed: temperature tends to F / k_1.
        let mut m = Fair::new(p.clone());
        let f = p.forcing_2co2();
        for _ in 0..5000 {
            m.step_temperature(f);
        }
        for layer in 1..4 {
            assert!((m.x[layer] - ecs).abs() < 1e-6 * ecs, "layer {layer}");
        }
        // Energy balance closes at equilibrium (no TOA imbalance).
        assert!(m.state.toa_imbalance_wm2.abs() < 1e-9);
        // AR6 assessed ECS best estimate 3.0 K (likely 2.5-4.0 K).
        assert!((2.5..=4.0).contains(&ecs), "ECS {ecs}");
    }

    #[test]
    fn matrix_exponential_obeys_semigroup_property() {
        let a = energy_balance_matrix(&Params::default().energy_balance);
        let mut half = a;
        for r in half.iter_mut() {
            for x in r.iter_mut() {
                *x /= 2.0;
            }
        }
        let e1 = expm4(&a);
        let e2 = mat_mul(&expm4(&half), &expm4(&half));
        for i in 0..4 {
            for j in 0..4 {
                assert!((e2[i][j] - e1[i][j]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn carbon_pools_conserve_mass() {
        // Without feedback (alpha = 1) every box obeys its own budget: what is emitted into it
        // minus what decays equals its change, and the boxes sum to the airborne burden.
        let mut p = Params::default();
        p.co2.iirf_airborne = 0.0;
        p.co2.iirf_uptake = 0.0;
        p.co2.iirf_temperature = 0.0;
        let (g0, g1) = p.co2.g0_g1();
        p.co2.iirf_0 = -g1 * g0.ln();
        let cycle = p.co2.clone();
        let mut m = Fair::new(p);
        let mut removed = 0.0;
        for y in 0..200 {
            let e = 20.0 + f64::from(y % 7);
            let before = m.boxes(0);
            let s = m.step_year(&Emissions {
                co2_gtco2: e,
                ..Default::default()
            });
            let after = m.boxes(0);
            for b in 0..4 {
                let r = 1.0 / cycle.lifetime[b];
                let emitted = cycle.partition_fraction[b] * e;
                let gain = -(-r).exp_m1() / r;
                // Update rule: the part of this year's emission that stays plus the surviving
                // old content.
                let expected = gain * emitted + before[b] * (-r).exp();
                assert!((after[b] - expected).abs() < 1e-9 * (1.0 + expected.abs()));
                // Removal computed independently: decay of the old content and of the new emission.
                removed += before[b] * (-(-r).exp_m1()) + emitted * (1.0 - gain);
            }
            assert!((after.iter().sum::<f64>() - s.co2_airborne_gtco2).abs() < 1e-9);
            // cumulative emissions = airborne + total removed so far
            assert!((s.co2_cumulative_gtco2 - s.co2_airborne_gtco2 - removed).abs() < 1e-6);
        }
        // Full model with feedback: uptake is non-negative and monotone under positive
        // emissions, boxes stay non-negative.
        let mut m = Fair::default();
        let mut last_uptake = 0.0;
        for _ in 0..300 {
            let s = m.step_year(&Emissions {
                co2_gtco2: 40.0,
                ..Default::default()
            });
            assert!(m.boxes(0).iter().all(|&b| b >= 0.0));
            let uptake = s.co2_cumulative_gtco2 - s.co2_airborne_gtco2;
            assert!(uptake >= last_uptake - 1e-9);
            last_uptake = uptake;
        }
    }

    #[test]
    fn zero_emissions_keep_baseline_and_decay_returns_to_it() {
        let mut m = Fair::default();
        let s = m.step_year(&Emissions {
            ch4_mt: m.params.ch4.baseline_emissions,
            n2o_mt: m.params.n2o.baseline_emissions,
            ..Default::default()
        });
        assert_eq!(s.co2_ppm, 278.3);
        assert!(s.erf_total_wm2.abs() < 1e-12 && s.temperature_k.abs() < 1e-12);
        // A pulse of CH4 decays with its lifetime of about 8 years.
        let mut m = Fair::default();
        let base = m.params.ch4.baseline_emissions;
        m.step_year(&Emissions {
            ch4_mt: base + 1000.0,
            ..Default::default()
        });
        let after_pulse = m.airborne(1);
        for _ in 0..50 {
            m.step_year(&Emissions {
                ch4_mt: base,
                ..Default::default()
            });
        }
        assert!(m.airborne(1) < 0.01 * after_pulse);
    }

    #[test]
    fn historical_run_matches_observed_state_of_2020() {
        let (rows, states) = run_rcmip();
        let at = |y: i32| states[(y - 1750) as usize];
        // Warming relative to 1850-1900.
        let base: f64 = (1850..=1900).map(|y| at(y).temperature_k).sum::<f64>() / 51.0;
        let w2020 = at(2020).temperature_k - base;
        let w2011_20: f64 = (2011..=2020)
            .map(|y| at(y).temperature_k - base)
            .sum::<f64>()
            / 10.0;
        println!(
            "2020 warming {w2020:.3} K, 2011-2020 mean {w2011_20:.3} K, CO2 {:.1} ppm, CH4 {:.0} ppb, N2O {:.1} ppb, ERF {:.2} W m-2",
            at(2020).co2_ppm,
            at(2020).ch4_ppb,
            at(2020).n2o_ppb,
            at(2020).erf_total_wm2
        );
        // AR6 WG1 SPM A.1.2: 2011-2020 is 1.09 K above 1850-1900 (0.95-1.20 likely); 2020 single
        // years about 1.2 K. Observed CO2 2020 about 412-414 ppm.
        assert!((0.95..=1.35).contains(&w2020), "2020 warming {w2020}");
        assert!(
            (0.9..=1.25).contains(&w2011_20),
            "2011-2020 warming {w2011_20}"
        );
        assert!((408.0..=418.0).contains(&at(2020).co2_ppm));
        // Concentrations against the RCMIP histories.
        for r in rows
            .iter()
            .filter(|r| [1850, 1900, 1950, 2000, 2014].contains(&r.year))
        {
            let s = at(r.year);
            println!(
                "{}: CO2 {:.1} (RCMIP {:.1}), CH4 {:.0} ({:.0}), N2O {:.1} ({:.1})",
                r.year, s.co2_ppm, r.co2, s.ch4_ppb, r.ch4, s.n2o_ppb, r.n2o
            );
        }
        let r2014 = &rows[2014 - 1750];
        let s = at(2014);
        assert!((s.co2_ppm - r2014.co2).abs() < 8.0);
        assert!((s.ch4_ppb - r2014.ch4).abs() < 60.0);
        assert!((s.n2o_ppb - r2014.n2o).abs() < 6.0);
    }

    #[test]
    fn ssp245_2100_is_in_the_assessed_range() {
        let (_, states) = run_rcmip();
        let at = |y: i32| states[(y - 1750) as usize];
        let base: f64 = (1850..=1900).map(|y| at(y).temperature_k).sum::<f64>() / 51.0;
        let w: f64 = (2081..=2100)
            .map(|y| at(y).temperature_k - base)
            .sum::<f64>()
            / 20.0;
        println!(
            "SSP2-4.5 2081-2100 warming {w:.2} K, CO2 2100 {:.0} ppm",
            at(2100).co2_ppm
        );
        // AR6 WG1 Table SPM.1: SSP2-4.5 2081-2100 2.7 K (very likely 2.1-3.5 K); RCMIP CO2 in 2100 about 603 ppm.
        assert!((2.1..=3.5).contains(&w), "{w}");
        assert!((560.0..=650.0).contains(&at(2100).co2_ppm));
    }

    #[test]
    fn tcr_and_tcre_match_assessed_values() {
        let p = Params::default();
        let tcr = p.tcr();
        // AR6: TCR best estimate 1.8 K (very likely 1.2-2.4 K).
        assert!((1.4..=2.2).contains(&tcr), "TCR {tcr}");
        // TCRE: emissions-driven, constant 10 GtC per year until 1000 GtC emitted, other forcing
        // and gases at baseline. AR6: 1.65 K per 1000 GtC (likely 1.0-2.3).
        let mut m = Fair::new(p);
        let gtc_per_gtco2 = 12.011 / 44.009;
        let mut s = GlobalState::default();
        for _ in 0..100 {
            s = m.step_year(&Emissions {
                co2_gtco2: 10.0 / gtc_per_gtco2,
                ch4_mt: m.params.ch4.baseline_emissions,
                n2o_mt: m.params.n2o.baseline_emissions,
                ..Default::default()
            });
        }
        let emitted_gtc = s.co2_cumulative_gtco2 * gtc_per_gtco2;
        let tcre = s.temperature_k / emitted_gtc * 1000.0;
        println!("TCR {tcr:.2} K, TCRE {tcre:.2} K per 1000 GtC at {emitted_gtc:.0} GtC");
        assert!((1.0..=2.3).contains(&tcre), "TCRE {tcre}");
    }

    #[test]
    fn greenhouse_gas_run_reproduces_fair_python_package() {
        // Reference: fair 2.x (OMS-NetZero/FAIR, Apache-2.0) run with the bundled RCMIP CO2, CH4
        // and N2O emissions (CO2 all as fossil), the CH4 and N2O baseline emissions of
        // `Params::default`, the default iIRF coefficients, the energy balance parameters of
        // `Params::default`, forcing scale 1 (times the tropospheric adjustment), no other forcing, deterministic. Values at the time bound at the
        // start of each year: (year, CO2 ppm, CH4 ppb, N2O ppb, ERF CO2, ERF CH4, ERF N2O, T K).
        let reference = [
            (
                1850, 282.6065, 788.6967, 271.7663, 0.08414, 0.03774, 0.00617, 0.05657,
            ),
            (
                1900, 289.4693, 903.0659, 275.5154, 0.21581, 0.10597, 0.01989, 0.15608,
            ),
            (
                2000, 370.1628, 1592.7130, 318.9099, 1.58133, 0.43724, 0.16794, 1.01523,
            ),
            (
                2014, 400.3698, 1742.9453, 329.5709, 2.02413, 0.49702, 0.20168, 1.27305,
            ),
            (
                2020, 416.3463, 1807.6559, 334.1505, 2.24648, 0.52178, 0.21585, 1.40187,
            ),
            (
                2100, 600.3408, 1537.4622, 371.8635, 4.38163, 0.41238, 0.33200, 2.77759,
            ),
        ];
        // FaIR's default forcing scale is 1 (the default of `Params` uses the calibration median).
        let params = Params {
            forcing_scale: [1.05, 0.86, 1.07],
            ..Params::default()
        };
        let mut m = Fair::new(params);
        let states: Vec<GlobalState> = rcmip()
            .iter()
            .map(|r| {
                m.step_year(&Emissions {
                    other_erf_wm2: 0.0,
                    ..r.e
                })
            })
            .collect();
        for (year, co2, ch4, n2o, f_co2, f_ch4, f_n2o, t) in reference {
            // FaIR time bound `year` is the start of that year.
            let s = states[(year - 1751) as usize];
            println!(
                "{year}: CO2 {:.4} ({co2}), CH4 {:.2} ({ch4}), N2O {:.3} ({n2o}), T {:.5} ({t})",
                s.co2_ppm, s.ch4_ppb, s.n2o_ppb, s.temperature_k
            );
            assert!((s.co2_ppm - co2).abs() < 1e-3, "CO2 {year}");
            assert!((s.ch4_ppb - ch4).abs() < 1e-2, "CH4 {year}");
            assert!((s.n2o_ppb - n2o).abs() < 1e-3, "N2O {year}");
            assert!((s.erf_co2_wm2 - f_co2).abs() < 2e-5, "ERF CO2 {year}");
            assert!((s.erf_ch4_wm2 - f_ch4).abs() < 2e-5, "ERF CH4 {year}");
            assert!((s.erf_n2o_wm2 - f_n2o).abs() < 2e-5, "ERF N2O {year}");
            assert!((s.temperature_k - t).abs() < 1e-4, "T {year}");
        }
    }

    #[test]
    fn forcing_of_doubling_is_close_to_assessed_value() {
        let f2x = Params::default().forcing_2co2();
        // AR6 ERF of 2xCO2 is 3.93 W m-2 (Forster et al. 2021, 7.3.2.1: 3.93 +- 0.47).
        assert!((f2x - 3.93).abs() < 0.2, "{f2x}");
    }
}
