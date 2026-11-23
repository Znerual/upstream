//! Distributed basin model: one land column per unit catchment, coupled by river routing.
//!
//! Every unit catchment from [`crate::terrain::unit_catchments`] runs the [`crate::land`]
//! column with its own forcing; its runoff enters the unit's reach in the
//! [`crate::river`] network. All units share one land parameter set and one flow
//! velocity (regionalisation per land-cover class and soil comes later).

use crate::land::{self, Forcing, Params, State};
use crate::river::{Reach, RiverNetwork};

/// Parameters of the basin model.
#[derive(Clone, Debug, PartialEq)]
pub struct BasinParams {
    pub land: Params,
    /// Mean flow velocity in the river reaches, m/s.
    pub velocity_ms: f64,
}

/// Result of one day for the whole basin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BasinDay {
    /// Mean outflow of every reach, m3/s.
    pub outflow: Vec<f64>,
    /// Area-weighted basin means, mm.
    pub precipitation: f64,
    pub evapotranspiration: f64,
    pub runoff: f64,
    pub snow: f64,
}

/// Basin state.
#[derive(Clone, Debug)]
pub struct Basin {
    pub params: BasinParams,
    pub columns: Vec<State>,
    pub river: RiverNetwork,
    total_area_km2: f64,
}

impl Basin {
    pub fn new(reaches: Vec<Reach>, params: BasinParams, initial: State) -> Self {
        let total_area_km2 = reaches.iter().map(|r| r.area_km2).sum();
        let columns = vec![initial; reaches.len()];
        Self {
            params,
            columns,
            river: RiverNetwork::new(reaches),
            total_area_km2,
        }
    }

    /// Advances one day; `forcing[i]` belongs to unit `i`.
    pub fn step(&mut self, forcing: &[Forcing]) -> BasinDay {
        assert_eq!(forcing.len(), self.columns.len(), "one forcing per unit");
        let mut day = BasinDay::default();
        let mut runoff = Vec::with_capacity(forcing.len());
        for ((state, f), reach) in self
            .columns
            .iter_mut()
            .zip(forcing)
            .zip(&self.river.reaches)
        {
            let flux = land::step(&self.params.land, state, *f);
            let w = reach.area_km2 / self.total_area_km2;
            day.precipitation += w * flux.input();
            day.evapotranspiration += w * flux.evapotranspiration;
            day.runoff += w * flux.runoff();
            day.snow += w * state.snow;
            runoff.push(flux.runoff());
        }
        day.outflow = self.river.step(&runoff, self.params.velocity_ms);
        day
    }

    /// Water in land columns and rivers, expressed as mm over the basin.
    pub fn storage_mm(&self) -> f64 {
        let land: f64 = self
            .columns
            .iter()
            .zip(&self.river.reaches)
            .map(|(s, r)| s.total() * r.area_km2)
            .sum::<f64>()
            / self.total_area_km2;
        land + self.river.total_storage() / (self.total_area_km2 * 1000.0)
    }
}

/// Runs a fresh basin over `forcing[day][unit]` and returns the daily outflow of reach
/// `gauge` in m3/s.
pub fn simulate(
    reaches: &[Reach],
    params: &BasinParams,
    initial: &State,
    forcing: &[Vec<Forcing>],
    gauge: usize,
) -> Vec<f64> {
    let mut basin = Basin::new(reaches.to_vec(), params.clone(), initial.clone());
    forcing
        .iter()
        .map(|day| basin.step(day).outflow[gauge])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reaches() -> Vec<Reach> {
        vec![
            Reach {
                downstream: Some(2),
                area_km2: 12.0,
                length_km: 4.0,
            },
            Reach {
                downstream: Some(2),
                area_km2: 8.0,
                length_km: 3.0,
            },
            Reach {
                downstream: None,
                area_km2: 5.0,
                length_km: 2.0,
            },
        ]
    }

    #[test]
    fn basin_water_balance_closes() {
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        );
        let start = basin.storage_mm();
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in 0..1500 {
            let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 3.0,
                    temperature: t - u as f64,
                    pet: 1.5,
                })
                .collect();
            let d = basin.step(&forcing);
            p += d.precipitation;
            et += d.evapotranspiration;
            q_out += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        }
        let error = start + p - et - q_out - basin.storage_mm();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }
}
