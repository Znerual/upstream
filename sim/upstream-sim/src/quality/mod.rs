//! Water quality: rivers, lakes, aquifers, drinking-water treatment and health.
//!
//! Roadmap module 6 (docs/design.md section 5.4, docs/research/quality.md section 7). The
//! module is driven by flows and volumes from the hydrology; it owns no water balance. All
//! emission factors, populations, maps and treatment performances are inputs. Defaults in
//! the `Default` impls are literature values, documented where they are used, and are not
//! tuned to any region.
//!
//! Units: concentrations in mg/L (= g/m3), masses in g, volumes in m3, flows in m3/day,
//! temperatures in degrees C, time in days. Faecal coliforms are counted in CFU (mass
//! unit) and reported per 100 mL.
//!
//! Submodules:
//! - [`river`]: reach temperature, BOD, faecal coliforms, TDS, nitrogen, phosphorus.
//! - [`loads`]: domestic, diffuse and conservative loads feeding a reach.
//! - [`lake`]: lake or reservoir phosphorus, chlorophyll, cyanobacteria, oxygen, internal load.
//! - [`lake_start`]: nitrogen and solids of the lakes at the start of a run.
//! - [`aquifer`]: vadose-zone nitrate delay, aquifer nitrate and salinity, geogenic hazards.
//! - [`treatment`]: drinking-water treatment trains and distribution.
//! - [`health`]: diarrhoeal disease by service level and WASH modifiers.
//! - [`sources`]: loads per unit and day (plants, on-site, diffuse nutrients, road salt).
//! - [`boundary`]: nutrients of the water entering from outside the network.
//! - [`industry`]: reported direct releases to water of industrial facilities as point sources.
//! - [`coupling`]: lake quality on reaches and aquifer and karst nitrate for the basin.
//! - [`epidemic`]: cholera (SIWR with drinking-water dose-response), severe epidemics.
//! - [`supply`]: raw water, treatment, tap water and health per demand node.

pub mod aquifer;
pub mod boundary;
pub mod coupling;
pub mod epidemic;
pub mod health;
pub mod industry;
pub mod lake;
pub mod lake_start;
pub mod loads;
pub mod river;
pub mod sources;
pub mod supply;
pub mod treatment;

/// Seconds per day.
pub const DAY_S: f64 = 86_400.0;
/// Water density, kg/m3.
pub const RHO_W: f64 = 1000.0;
/// Specific heat of water, J/(kg K) (DynQual value, Jones et al. 2023).
pub const CP_W: f64 = 4190.0;
/// 100 mL volumes per m3.
pub const PER_100ML_PER_M3: f64 = 1.0e4;

/// Arrhenius temperature correction k(T) = k20 * theta^(T - 20) (Streeter and Phelps
/// 1925 form; Chapra 1997, Surface Water-Quality Modeling). `k20` in 1/day.
pub fn arrhenius(k20: f64, theta: f64, temp_c: f64) -> f64 {
    k20 * theta.powf(temp_c - 20.0)
}

/// phi(x) = (1 - e^-x) / x, with a series for small x.
pub(crate) fn phi(x: f64) -> f64 {
    if x.abs() < 1e-4 {
        1.0 - x / 2.0 + x * x / 6.0
    } else {
        -(-x).exp_m1() / x
    }
}

/// g(x) = (1 - phi(x)) / x, with a series for small x.
fn gfun(x: f64) -> f64 {
    if x.abs() < 1e-4 {
        0.5 - x / 6.0 + x * x / 24.0
    } else {
        (1.0 - phi(x)) / x
    }
}

/// Result of [`mixed_box_step`], all masses in g (or CFU) over the step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxStep {
    /// Mass at the end of the step.
    pub mass: f64,
    /// Mass leaving with the outflow.
    pub out: f64,
    /// Mass removed by first-order decay or loss.
    pub decay: f64,
    /// Mean mass in the box over the step.
    pub mean: f64,
}

/// One step of a well-mixed box with first-order loss and constant forcing.
///
/// Solves dM/dt = L - (q/V + k) M exactly over `dt_days` (the standard completely mixed
/// reactor, Chapra 1997, section 3.1; the exact exponential solution is also used per day
/// by DynQual, Jones et al. 2023, GMD 16, 4481). `load` is the mass entering during the
/// step (g), `volume` the mean box volume (m3), `outflow` the outflow volume during the step
/// (m3) and `k` the loss rate (1/day). The balance `mass = m0 + load - out - decay` holds
/// exactly and the mass cannot become negative for non-negative inputs.
pub fn mixed_box_step(
    m0: f64,
    load: f64,
    volume: f64,
    outflow: f64,
    k: f64,
    dt_days: f64,
) -> BoxStep {
    let v = volume.max(1.0);
    let m0 = m0.max(0.0);
    let load = load.max(0.0);
    let q = outflow.max(0.0) / dt_days;
    let a = q / v + k.max(0.0);
    let l = load / dt_days;
    let x = a * dt_days;
    let m1 = m0 * (-x).exp() + l * dt_days * phi(x);
    // Integral of M over the step.
    let integral = m0 * dt_days * phi(x) + l * dt_days * dt_days * gfun(x);
    let out = q / v * integral;
    let decay = k.max(0.0) * integral;
    BoxStep {
        mass: m1,
        out,
        decay,
        mean: integral / dt_days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_step_balance_and_exponential() {
        // Pure decay: M = M0 exp(-k t).
        let s = mixed_box_step(100.0, 0.0, 10.0, 0.0, 0.3, 1.0);
        assert!((s.mass - 100.0 * (-0.3f64).exp()).abs() < 1e-9);
        assert!((100.0 - s.mass - s.decay).abs() < 1e-9);
        // General balance.
        let s = mixed_box_step(50.0, 20.0, 30.0, 12.0, 0.1, 1.0);
        assert!((50.0 + 20.0 - s.out - s.decay - s.mass).abs() < 1e-9);
        // No loss, no flow: unchanged plus load.
        let s = mixed_box_step(5.0, 2.0, 30.0, 0.0, 0.0, 1.0);
        assert!((s.mass - 7.0).abs() < 1e-12);
    }
}
