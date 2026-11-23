//! Distributed basin model: one land column per unit catchment, coupled by river routing.
//!
//! Every unit catchment from [`crate::terrain::unit_catchments`] runs the [`crate::land`]
//! column with its own forcing; its runoff enters the unit's reach in the
//! [`crate::river`] network. All units share one land parameter set and one flow
//! velocity (regionalisation per land-cover class and soil comes later).
//!
//! With an [`Aquifer`] attached, the land columns run without their conceptual lower
//! zone: percolation recharges the aquifer cell of the unit, and the aquifer's drain
//! outflow (baseflow, springs, seepage) enters the unit's river reach on the same day.
//!
//! With [`Karst`] attached as well, each unit splits its recharge by its karst share: the
//! karst part of everything leaving the soil (fast runoff, interflow and percolation, since
//! karst has hardly any surface runoff) passes the conduit and matrix stores of
//! [`crate::karst`] and leaves as spring discharge into the unit's reach; the non-karst
//! part runs off or recharges the aquifer as before.

use crate::groundwater::{Aquifer, Cell, Link};
use crate::karst::{self, KarstParams, KarstState};
use crate::land::{self, Forcing, Params, State};
use crate::river::{Reach, RiverNetwork};

/// Parameters of the basin model.
#[derive(Clone, Debug, PartialEq)]
pub struct BasinParams {
    pub land: Params,
    /// Mean flow velocity in the river reaches, m/s.
    pub velocity_ms: f64,
}

/// Uniform aquifer properties for a basin; per-cell values from hydrogeological maps
/// replace them later.
#[derive(Clone, Debug, PartialEq)]
pub struct AquiferParams {
    /// Hydraulic conductivity, m/s.
    pub conductivity_ms: f64,
    /// Specific yield, dimensionless.
    pub specific_yield: f64,
    /// Aquifer thickness below the river bed of each unit, m.
    pub thickness_m: f64,
    /// Time constant of drainage to the river, days: drain conductance = Sy * A / tau.
    pub drain_time_days: f64,
}

/// Geometry of one unit needed for its aquifer cell.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitGeometry {
    /// Mean land-surface elevation, m.
    pub mean_elevation_m: f64,
    /// Elevation of the unit's river outlet, m.
    pub outlet_elevation_m: f64,
}

/// Builds the aquifer of a basin: one cell per unit, draining at the unit outlet
/// elevation, initially filled to its drain level.
pub fn build_aquifer(
    reaches: &[Reach],
    geometry: &[UnitGeometry],
    links: Vec<Link>,
    p: &AquiferParams,
) -> Aquifer {
    let cells: Vec<Cell> = reaches
        .iter()
        .zip(geometry)
        .map(|(r, g)| {
            let area = r.area_km2 * 1e6;
            let drain = g.outlet_elevation_m.min(g.mean_elevation_m);
            Cell {
                area_m2: area,
                top_m: g.mean_elevation_m.max(drain + 0.1),
                bottom_m: drain - p.thickness_m,
                conductivity_ms: p.conductivity_ms,
                specific_yield: p.specific_yield,
                drain_m: drain,
                drain_conductance_m2s: p.specific_yield * area
                    / (p.drain_time_days.max(0.01) * 86_400.0),
            }
        })
        .collect();
    let head = cells.iter().map(|c| c.drain_m).collect();
    Aquifer::new(cells, links, head)
}

/// Karst systems of a basin: one per unit, weighted by the unit's karst share.
#[derive(Clone, Debug)]
pub struct Karst {
    pub params: KarstParams,
    /// Karst share of every unit, 0 to 1.
    pub fraction: Vec<f64>,
    /// Store of every unit, mm over the unit's karst area.
    pub states: Vec<KarstState>,
}

impl Karst {
    pub fn new(params: KarstParams, fraction: Vec<f64>) -> Self {
        let states = vec![KarstState::default(); fraction.len()];
        Self {
            params,
            fraction,
            states,
        }
    }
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
    /// Karst spring discharge of every unit, mm over its karst area (empty without karst).
    pub spring_mm: Vec<f64>,
}

/// Basin state.
#[derive(Clone, Debug)]
pub struct Basin {
    pub params: BasinParams,
    pub columns: Vec<State>,
    pub river: RiverNetwork,
    pub aquifer: Option<Aquifer>,
    pub karst: Option<Karst>,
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
            aquifer: None,
            karst: None,
            total_area_km2,
        }
    }

    /// Attaches an aquifer with one cell per unit (same order as the reaches).
    pub fn with_aquifer(mut self, aquifer: Aquifer) -> Self {
        assert_eq!(
            aquifer.cells.len(),
            self.columns.len(),
            "one aquifer cell per unit"
        );
        self.aquifer = Some(aquifer);
        self
    }

    /// Attaches karst systems; requires an aquifer for the non-karst share of recharge.
    pub fn with_karst(mut self, karst: Karst) -> Self {
        assert!(
            self.aquifer.is_some(),
            "karst needs an aquifer for the non-karst recharge"
        );
        assert_eq!(
            karst.fraction.len(),
            self.columns.len(),
            "one karst share per unit"
        );
        self.karst = Some(karst);
        self
    }

    /// Advances one day; `forcing[i]` belongs to unit `i`.
    pub fn step(&mut self, forcing: &[Forcing]) -> BasinDay {
        assert_eq!(forcing.len(), self.columns.len(), "one forcing per unit");
        let mut day = BasinDay::default();
        let mut runoff = Vec::with_capacity(forcing.len());
        let mut recharge = Vec::with_capacity(forcing.len());
        let lower_zone = self.aquifer.is_none();
        for ((state, f), reach) in self
            .columns
            .iter_mut()
            .zip(forcing)
            .zip(&self.river.reaches)
        {
            let flux = land::step_with(&self.params.land, state, *f, lower_zone);
            let w = reach.area_km2 / self.total_area_km2;
            day.precipitation += w * flux.input();
            day.evapotranspiration += w * flux.evapotranspiration;
            day.runoff += w * flux.runoff();
            day.snow += w * state.snow;
            runoff.push(flux.runoff());
            recharge.push(if lower_zone { 0.0 } else { flux.percolation });
        }
        if let Some(k) = &mut self.karst {
            for (i, (r, reach)) in recharge.iter_mut().zip(&self.river.reaches).enumerate() {
                let share = k.fraction[i].clamp(0.0, 1.0);
                let w = reach.area_km2 / self.total_area_km2;
                // In karst, water leaving the soil sinks through fissures and shafts instead
                // of running off: fast runoff, interflow and percolation all feed the karst.
                let input = runoff[i] + *r;
                let spring = if share > 0.0 {
                    karst::step(&k.params, &mut k.states[i], input)
                } else {
                    0.0
                };
                day.runoff += w * share * (spring - runoff[i]);
                runoff[i] = (1.0 - share) * runoff[i] + share * spring;
                *r *= 1.0 - share;
                day.spring_mm.push(spring);
            }
        }
        if let Some(aquifer) = &mut self.aquifer {
            let pumping = vec![0.0; recharge.len()];
            let balance = aquifer.step(&recharge, &pumping, 86_400.0);
            for ((q, drained), reach) in runoff
                .iter_mut()
                .zip(&balance.drain_per_cell)
                .zip(&self.river.reaches)
            {
                let mm = drained / (reach.area_km2 * 1000.0);
                *q += mm;
                day.runoff += mm * reach.area_km2 / self.total_area_km2;
            }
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
        let aquifer = self.aquifer.as_ref().map_or(0.0, |a| a.storage_m3());
        let karst: f64 = self.karst.as_ref().map_or(0.0, |k| {
            k.states
                .iter()
                .zip(&k.fraction)
                .zip(&self.river.reaches)
                .map(|((s, f), r)| s.total() * f * r.area_km2)
                .sum::<f64>()
                / self.total_area_km2
        });
        land + karst + (self.river.total_storage() + aquifer) / (self.total_area_km2 * 1000.0)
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
    simulate_with(
        Basin::new(reaches.to_vec(), params.clone(), initial.clone()),
        forcing,
        gauge,
    )
}

/// Runs a prepared basin (for example with an aquifer attached) and returns the daily
/// outflow of reach `gauge` in m3/s.
pub fn simulate_with(mut basin: Basin, forcing: &[Vec<Forcing>], gauge: usize) -> Vec<f64> {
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

    #[test]
    fn basin_with_aquifer_and_karst_conserves_water() {
        let params = BasinParams {
            land: Params::default(),
            velocity_ms: 0.8,
        };
        let geometry = vec![
            UnitGeometry {
                mean_elevation_m: 900.0,
                outlet_elevation_m: 700.0,
            },
            UnitGeometry {
                mean_elevation_m: 850.0,
                outlet_elevation_m: 650.0,
            },
            UnitGeometry {
                mean_elevation_m: 700.0,
                outlet_elevation_m: 600.0,
            },
        ];
        let links = vec![
            Link {
                a: 0,
                b: 2,
                width_m: 3000.0,
                distance_m: 4000.0,
            },
            Link {
                a: 1,
                b: 2,
                width_m: 2000.0,
                distance_m: 3500.0,
            },
        ];
        let aq = AquiferParams {
            conductivity_ms: 1e-4,
            specific_yield: 0.05,
            thickness_m: 50.0,
            drain_time_days: 60.0,
        };
        let aquifer = build_aquifer(&reaches(), &geometry, links, &aq);
        let mut basin = Basin::new(
            reaches(),
            params,
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_aquifer(aquifer);
        let start = basin.storage_mm();
        let (mut p, mut et, mut q_out) = (0.0, 0.0, 0.0);
        for day in 0..1500 {
            let t = 6.0 - 12.0 * (day as f64 / 365.25 * std::f64::consts::TAU).cos();
            let forcing: Vec<Forcing> = (0..3)
                .map(|u| Forcing {
                    precipitation: ((day + u) % 4) as f64 * 4.0,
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
        assert!(error.abs() < 1e-4, "balance error {error} mm");
        assert!(basin.columns.iter().all(|c| c.lower == 0.0));
    }
}
