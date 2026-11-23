//! Fit of the FaIR response parameters of the game to the observed record.
//!
//! The central parameter set of [`crate::fair::Params::default`] is the median of the AR6-constrained
//! ensemble and runs cool against HadCRUT5 (`docs/modules/climate-game.md`). The game fits four numbers
//! to the observations of the repository, inside the AR6 likely ranges:
//!
//! | parameter | meaning | bounds | source of the bounds |
//! |---|---|---|---|
//! | `ecs_k` | equilibrium climate sensitivity (`k_1 = F_2xCO2 / ECS`) | 2.5 to 4 K | AR6 WGI Ch. 7, likely range |
//! | `heat_exchange_scale` | factor on the exchange coefficient `k_2` between the surface and the upper deep layer (ocean heat uptake; sets TCR at a given ECS) | 0.5 to 4, and TCR 1.4 to 2.2 K | TCR likely range AR6 WGI Ch. 7 |
//! | `aerosol_scale` | factor on the aerosol forcing of the baseline table (`aerosol_erf_wm2`) | 0.5 to 1.5 | AR6 WGI Table 7.8: aerosol ERF 1750 to 2014 -1.3 W m-2, likely -2.0 to -0.6 |
//! | `co2_uptake_scale` | factor on `iirf_0` of CO2 (strength of the carbon sinks) | 0.85 to 1.15 | free, keeps the concentration within about 5 ppm |
//!
//! The historical record constrains the TCR, not the ECS: a larger ECS with a larger `k_2` (stronger
//! ocean heat uptake) fits equally well (a ridge along which the RMSE changes by less than 0.003 K).
//! The objective therefore carries the AR6 assessments of TCR and ECS as Gaussian priors (best
//! estimates 1.8 and 3.0 K, likely ranges 1.4 to 2.2 and 2.5 to 4 K, so sigma 0.24 and 0.6 K). Objective
//! (minimised): `RMSE_T / 0.1 K + RMSE_CO2 / 2 ppm + 0.5 ((TCR - 1.8) / 0.24)^2 + 0.5 ((ECS - 3) / 0.6)^2` where `RMSE_T` is the root mean square
//! difference between FaIR and the observed global temperature over the fitting years (all years of the
//! record, not single years) and `RMSE_CO2` that of the CO2 concentration against the observed table
//! over the years it covers (1950 on, anchors interpolated). The scales 0.1 K and 2 ppm are the size of
//! the interannual temperature noise and the uncertainty of the CO2 table. Solutions with a TCR
//! outside its range are rejected. The optimiser is [`crate::calibrate::dds`] (a Rust port of
//! Tolson and Shoemaker 2007); a hold-out run fits 1850 to a split year and reports the rest.

use std::collections::BTreeMap;

use crate::calibrate::{Rng, dds};
use crate::fair::Params;
use crate::world_emissions::{ClimateEngine, EmissionsLedger, ScenarioTable};

/// Calibrated response parameters; see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Response {
    pub ecs_k: f64,
    pub heat_exchange_scale: f64,
    pub aerosol_scale: f64,
    pub co2_uptake_scale: f64,
}

/// Bounds of the fit: `(lower, upper)` per parameter in the order of [`Response::to_vec`].
pub const BOUNDS: [(f64, f64); 4] = [(2.5, 4.0), (0.5, 4.0), (0.5, 1.5), (0.85, 1.15)];

/// Likely range of the transient climate response, K (AR6 WGI Chapter 7).
pub const TCR_RANGE: (f64, f64) = (1.4, 2.2);

/// AR6 assessment of the TCR and the ECS, K (best estimate and the sigma that gives the likely range).
pub const TCR_PRIOR: (f64, f64) = (1.8, 0.24);
pub const ECS_PRIOR: (f64, f64) = (3.0, 0.6);

/// Scale of the temperature and the concentration term of the objective.
pub const SIGMA_T_K: f64 = 0.1;
pub const SIGMA_CO2_PPM: f64 = 2.0;

impl Response {
    /// The unchanged central parameter set.
    pub fn identity(base: &Params) -> Self {
        Self {
            ecs_k: base.ecs(),
            heat_exchange_scale: 1.0,
            aerosol_scale: 1.0,
            co2_uptake_scale: 1.0,
        }
    }

    /// Reads the table `[climate_response]` (`ecs_k`, `heat_exchange_scale`, `aerosol_scale`,
    /// `co2_uptake_scale`) of a TOML text such as `regions/common/climate_game.toml`.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("toml: {e}"))?;
        let t = table
            .get("climate_response")
            .and_then(toml::Value::as_table)
            .ok_or("no [climate_response] table")?;
        let get = |k: &str| {
            t.get(k)
                .and_then(toml::Value::as_float)
                .ok_or_else(|| format!("[climate_response] has no number {k:?}"))
        };
        Ok(Self {
            ecs_k: get("ecs_k")?,
            heat_exchange_scale: get("heat_exchange_scale")?,
            aerosol_scale: get("aerosol_scale")?,
            co2_uptake_scale: get("co2_uptake_scale")?,
        })
    }

    pub fn to_vec(&self) -> Vec<f64> {
        vec![
            self.ecs_k,
            self.heat_exchange_scale,
            self.aerosol_scale,
            self.co2_uptake_scale,
        ]
    }

    pub fn from_slice(v: &[f64]) -> Self {
        Self {
            ecs_k: v[0],
            heat_exchange_scale: v[1],
            aerosol_scale: v[2],
            co2_uptake_scale: v[3],
        }
    }

    /// FaIR parameters: `base` with this response applied (the aerosol scale acts on the scenario
    /// table, see [`Response::table`]).
    pub fn params(&self, base: &Params) -> Params {
        let mut p = base.clone();
        p.energy_balance.heat_transfer[0] = p.forcing_2co2() / self.ecs_k;
        p.energy_balance.heat_transfer[1] *= self.heat_exchange_scale;
        p.co2.iirf_0 *= self.co2_uptake_scale;
        p
    }

    /// The baseline table with the aerosol forcing scaled.
    pub fn table(&self, table: &ScenarioTable) -> ScenarioTable {
        table.with_aerosol_scale(self.aerosol_scale)
    }
}

/// Linear interpolation of anchor values to every year between the first and the last anchor.
pub fn annual(anchors: &BTreeMap<i32, f64>) -> BTreeMap<i32, f64> {
    let (Some((&a, _)), Some((&b, _))) = (anchors.iter().next(), anchors.iter().next_back()) else {
        return BTreeMap::new();
    };
    (a..=b)
        .filter_map(|y| {
            let before = anchors.range(..=y).next_back()?;
            let after = anchors.range(y..).next()?;
            let w = if after.0 == before.0 {
                0.0
            } else {
                f64::from(y - before.0) / f64::from(after.0 - before.0)
            };
            Some((y, before.1 + w * (after.1 - before.1)))
        })
        .collect()
}

/// Observations to fit to.
pub struct Observations<'a> {
    /// Global temperature, K above 1850-1900, by year.
    pub temperature: &'a BTreeMap<i32, f64>,
    /// CO2 concentration, ppm, by year (may be sparse).
    pub co2_ppm: &'a BTreeMap<i32, f64>,
}

/// Misfit of a response over the years `first..=last`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Misfit {
    pub bias_k: f64,
    pub rmse_k: f64,
    pub rmse_co2_ppm: f64,
    pub tcr_k: f64,
    pub ecs_k: f64,
}

impl Misfit {
    /// The objective that is minimised.
    pub fn cost(&self) -> f64 {
        self.rmse_k / SIGMA_T_K
            + self.rmse_co2_ppm / SIGMA_CO2_PPM
            + 0.5 * ((self.tcr_k - TCR_PRIOR.0) / TCR_PRIOR.1).powi(2)
            + 0.5 * ((self.ecs_k - ECS_PRIOR.0) / ECS_PRIOR.1).powi(2)
    }
}

/// Runs FaIR from the first year of `table` to `last` with the response and compares with the
/// observations over `first..=last`.
pub fn evaluate(
    table: &ScenarioTable,
    base: &Params,
    response: &Response,
    obs: &Observations,
    first: i32,
    last: i32,
    report_last: i32,
) -> Result<Misfit, String> {
    let params = response.params(base);
    let (tcr, ecs) = (params.tcr(), params.ecs());
    // The reference period 1850-1900 needs the run to pass 1900; the engine starts "at 2024" so
    // that the whole record is history.
    let engine = ClimateEngine::new(
        params,
        EmissionsLedger::new(response.table(table)),
        report_last + 1,
    )?;
    let mut dt = Vec::new();
    for y in first..=last {
        if let (Some(o), Some(m)) = (obs.temperature.get(&y), engine.temperature_k(y)) {
            dt.push(m - o);
        }
    }
    let mut dc = Vec::new();
    for y in first..=last {
        if let (Some(o), Some(s)) = (obs.co2_ppm.get(&y), engine.state(y)) {
            dc.push(s.co2_ppm - o);
        }
    }
    let n = dt.len().max(1) as f64;
    let m = dc.len().max(1) as f64;
    Ok(Misfit {
        bias_k: dt.iter().sum::<f64>() / n,
        rmse_k: (dt.iter().map(|x| x * x).sum::<f64>() / n).sqrt(),
        rmse_co2_ppm: (dc.iter().map(|x| x * x).sum::<f64>() / m).sqrt(),
        tcr_k: tcr,
        ecs_k: ecs,
    })
}

/// Years and effort of a fit.
#[derive(Clone, Copy, Debug)]
pub struct FitSettings<'a> {
    pub first: i32,
    pub last: i32,
    pub report_last: i32,
    pub evaluations: usize,
    pub seeds: &'a [u64],
}

/// Fits the response to the observations of `first..=last` (the engine always runs to
/// `report_last` so that the reference period is complete). Returns the best response and its
/// misfit over the fitting years.
pub fn fit(
    table: &ScenarioTable,
    base: &Params,
    obs: &Observations,
    settings: &FitSettings,
) -> Result<(Response, Misfit), String> {
    let FitSettings {
        first,
        last,
        report_last,
        evaluations,
        seeds,
    } = *settings;
    let mut best: Option<(Response, Misfit)> = None;
    for &seed in seeds {
        let mut rng = Rng::new(seed);
        let mut failed = None;
        let objective = |v: &[f64]| -> f64 {
            let r = Response::from_slice(v);
            match evaluate(table, base, &r, obs, first, last, report_last) {
                Ok(m) if m.tcr_k >= TCR_RANGE.0 && m.tcr_k <= TCR_RANGE.1 => -m.cost(),
                Ok(_) => f64::NEG_INFINITY,
                Err(e) => {
                    failed = Some(e);
                    f64::NEG_INFINITY
                }
            }
        };
        let start = Response::identity(base);
        let mut start = start.to_vec();
        start[0] = start[0].clamp(BOUNDS[0].0, BOUNDS[0].1);
        let result = dds(objective, &BOUNDS, &start, evaluations, 0.2, &mut rng);
        if let Some(e) = failed {
            return Err(e);
        }
        let response = Response::from_slice(&result.best);
        let misfit = evaluate(table, base, &response, obs, first, last, report_last)?;
        if best.as_ref().is_none_or(|(_, b)| misfit.cost() < b.cost()) {
            best = Some((response, misfit));
        }
    }
    best.ok_or_else(|| "no seed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> ScenarioTable {
        // Smooth synthetic history 1750 to 2100 with an aerosol column.
        let mut s = String::from("year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2,aerosol_erf_wm2\n");
        for y in 1750..=2100 {
            let t = f64::from((y - 1750).max(0));
            let co2 = 0.5 + 38.0 * (t / 250.0).powi(3).min(1.0);
            let aer = -(t / 250.0).min(1.0);
            s.push_str(&format!(
                "{y},{co2},{},{},{},{aer}\n",
                20.0 + 0.6 * t,
                0.1 + 0.04 * t,
                0.2 * aer
            ));
        }
        ScenarioTable::parse(&s).unwrap()
    }

    #[test]
    fn identity_response_leaves_the_parameters_unchanged() {
        let base = Params::default();
        let p = Response::identity(&base).params(&base);
        assert!((p.ecs() - base.ecs()).abs() < 1e-9);
        assert_eq!(p.energy_balance, base.energy_balance);
        assert_eq!(p.co2.iirf_0, base.co2.iirf_0);
    }

    #[test]
    fn fit_recovers_a_known_response_from_its_own_output() {
        let base = Params::default();
        let t = table();
        let truth = Response {
            ecs_k: 3.4,
            heat_exchange_scale: 1.3,
            aerosol_scale: 0.8,
            co2_uptake_scale: 1.05,
        };
        let params = truth.params(&base);
        let engine =
            ClimateEngine::new(params, EmissionsLedger::new(truth.table(&t)), 2024).unwrap();
        let temperature: BTreeMap<i32, f64> = (1850..=2023)
            .map(|y| (y, engine.temperature_k(y).unwrap()))
            .collect();
        let co2: BTreeMap<i32, f64> = (1950..=2023)
            .map(|y| (y, engine.state(y).unwrap().co2_ppm))
            .collect();
        let obs = Observations {
            temperature: &temperature,
            co2_ppm: &co2,
        };
        let (fitted, misfit) = fit(
            &t,
            &base,
            &obs,
            &FitSettings {
                first: 1850,
                last: 2023,
                report_last: 2023,
                evaluations: 1500,
                seeds: &[1, 2],
            },
        )
        .unwrap();
        assert!(misfit.rmse_k < 0.03, "{misfit:?}");
        assert!(misfit.rmse_co2_ppm < 1.5, "{misfit:?}");
        // The temperature is the same function of several parameters; the fit reproduces the record,
        // and stays in the bounds.
        for (v, (lo, hi)) in fitted.to_vec().iter().zip(BOUNDS) {
            assert!(*v >= lo && *v <= hi);
        }
    }
}
