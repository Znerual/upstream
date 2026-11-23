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

/// One reach of the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    /// Index of the downstream reach, `None` at the network outlet.
    pub downstream: Option<usize>,
    /// Local catchment area draining into this reach, km2.
    pub area_km2: f64,
    /// Reach length to the next outlet, km.
    pub length_km: f64,
}

/// Network state: reaches in upstream-first order and their storage.
#[derive(Clone, Debug)]
pub struct RiverNetwork {
    pub reaches: Vec<Reach>,
    /// Water stored in each reach, m3.
    pub storage: Vec<f64>,
    order: Vec<usize>,
}

/// Seconds per day.
const DAY_S: f64 = 86_400.0;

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
            storage: vec![0.0; n],
            reaches,
            order,
        }
    }

    /// Total water in the river network, m3.
    pub fn total_storage(&self) -> f64 {
        self.storage.iter().sum()
    }

    /// Advances one day. `local_runoff_mm[i]` is the runoff generated in reach `i`'s own
    /// catchment. Returns the mean outflow of every reach in m3/s.
    pub fn step(&mut self, local_runoff_mm: &[f64], velocity_ms: f64) -> Vec<f64> {
        assert_eq!(
            local_runoff_mm.len(),
            self.reaches.len(),
            "one runoff value per reach"
        );
        let n = self.reaches.len();
        let mut upstream_volume = vec![0.0; n];
        let mut outflow = vec![0.0; n];
        for &i in &self.order {
            let reach = &self.reaches[i];
            // mm over km2 to m3: 1 mm * 1 km2 = 1000 m3.
            let inflow_volume =
                local_runoff_mm[i].max(0.0) * reach.area_km2 * 1000.0 + upstream_volume[i];
            let inflow_rate = inflow_volume / DAY_S;
            let k = (reach.length_km * 1000.0 / velocity_ms.max(1e-6)).max(1.0);
            let decay = (-DAY_S / k).exp();
            let s0 = self.storage[i];
            let s1 = s0 * decay + inflow_rate * k * (1.0 - decay);
            let out_volume = (s0 + inflow_volume - s1).max(0.0);
            self.storage[i] = s0 + inflow_volume - out_volume;
            outflow[i] = out_volume / DAY_S;
            if let Some(d) = reach.downstream {
                upstream_volume[d] += out_volume;
            }
        }
        outflow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
