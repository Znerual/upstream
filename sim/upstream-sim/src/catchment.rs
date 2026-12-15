//! Catchment split into elevation bands, each with its own land column.
//!
//! Every band receives its own forcing (precipitation and temperature averaged over the
//! band's cells) and runs the full [`land`] column. Catchment runoff is the area-weighted
//! sum of band runoff, as in the elevation zones of TUWmodel (Parajka et al. 2007).

use crate::land::{self, Fluxes, Forcing, Params, State};

/// One elevation band.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    /// Share of the catchment area, 0 to 1.
    pub fraction: f64,
    /// Mean elevation, m above sea level.
    pub mean_elevation_m: f64,
}

/// A catchment of elevation bands sharing one parameter set.
#[derive(Clone, Debug)]
pub struct Catchment {
    pub bands: Vec<Band>,
    pub params: Params,
    pub states: Vec<State>,
}

impl Catchment {
    /// Creates a catchment with all bands at the given initial state.
    pub fn new(bands: Vec<Band>, params: Params, initial: State) -> Self {
        let total: f64 = bands.iter().map(|b| b.fraction).sum();
        assert!(
            (total - 1.0).abs() < 1e-3,
            "band fractions sum to {total}, not 1"
        );
        let states = vec![initial; bands.len()];
        Self {
            bands,
            params,
            states,
        }
    }

    /// Advances all bands by one day; `forcing[i]` belongs to band `i`.
    /// Returns the area-weighted fluxes of the catchment.
    pub fn step(&mut self, forcing: &[Forcing]) -> Fluxes {
        assert_eq!(forcing.len(), self.bands.len(), "one forcing per band");
        let mut total = Fluxes::default();
        for ((band, state), &f) in self.bands.iter().zip(&mut self.states).zip(forcing) {
            let flux = land::step(&self.params, state, f);
            let w = band.fraction;
            total.rain += w * flux.rain;
            total.snowfall += w * flux.snowfall;
            total.melt += w * flux.melt;
            total.evapotranspiration += w * flux.evapotranspiration;
            total.recharge += w * flux.recharge;
            total.percolation += w * flux.percolation;
            total.fast_runoff += w * flux.fast_runoff;
            total.surface_runoff += w * flux.surface_runoff;
            total.infiltration_excess += w * flux.infiltration_excess;
            total.interflow += w * flux.interflow;
            total.baseflow += w * flux.baseflow;
        }
        total
    }

    /// Area-weighted total storage, mm.
    pub fn storage(&self) -> f64 {
        self.bands
            .iter()
            .zip(&self.states)
            .map(|(b, s)| b.fraction * s.total())
            .sum()
    }

    /// Area-weighted snow water equivalent, mm.
    pub fn snow(&self) -> f64 {
        self.bands
            .iter()
            .zip(&self.states)
            .map(|(b, s)| b.fraction * s.snow)
            .sum()
    }
}

/// Runs a fresh catchment over a forcing series (`forcing[day][band]`) and returns daily
/// catchment runoff in mm. Used by calibration, which needs many independent runs.
pub fn simulate(
    bands: &[Band],
    params: &Params,
    initial: &State,
    forcing: &[Vec<Forcing>],
) -> Vec<f64> {
    let mut catchment = Catchment::new(bands.to_vec(), params.clone(), initial.clone());
    forcing
        .iter()
        .map(|day| catchment.step(day).runoff())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_bands() -> Vec<Band> {
        vec![
            Band {
                fraction: 0.6,
                mean_elevation_m: 500.0,
            },
            Band {
                fraction: 0.4,
                mean_elevation_m: 1500.0,
            },
        ]
    }

    #[test]
    fn water_balance_closes_across_bands() {
        let mut c = Catchment::new(
            two_bands(),
            Params::default(),
            State {
                soil: 80.0,
                ..State::default()
            },
        );
        let start = c.storage();
        let (mut input, mut output) = (0.0, 0.0);
        for day in 0..1000 {
            let warm = 10.0 * ((day as f64) / 58.0).sin();
            let forcing = [
                Forcing {
                    precipitation: (day % 3) as f64 * 5.0,
                    temperature: warm + 3.0,
                    pet: 2.0,
                },
                Forcing {
                    precipitation: (day % 3) as f64 * 7.0,
                    temperature: warm - 4.0,
                    pet: 1.0,
                },
            ];
            let f = c.step(&forcing);
            input += f.input();
            output += f.evapotranspiration + f.runoff();
        }
        let error = start + input - output - c.storage();
        assert!(error.abs() < 1e-6, "balance error {error}");
    }

    #[test]
    fn high_band_keeps_snow_when_low_band_melts() {
        let mut c = Catchment::new(two_bands(), Params::default(), State::default());
        let forcing = [
            Forcing {
                precipitation: 10.0,
                temperature: 3.0,
                pet: 0.0,
            },
            Forcing {
                precipitation: 10.0,
                temperature: -4.0,
                pet: 0.0,
            },
        ];
        c.step(&forcing);
        assert_eq!(c.states[0].snow, 0.0);
        assert!(c.states[1].snow > 10.0);
    }

    #[test]
    #[should_panic(expected = "band fractions")]
    fn rejects_fractions_not_summing_to_one() {
        let bands = vec![Band {
            fraction: 0.5,
            mean_elevation_m: 0.0,
        }];
        Catchment::new(bands, Params::default(), State::default());
    }
}
