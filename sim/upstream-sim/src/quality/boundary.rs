//! Nutrients of the water that enters the network from outside ([`crate::boundary`]): the
//! concentrations measured at the cut, constant over the run. Without them boundary water counts as
//! clean and dilutes the river below it.

use super::loads::Loads;

/// Mean concentrations of the boundary water of a reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoundaryWater {
    /// Nitrogen (as nitrate-N), mg/L.
    pub n_mg_l: f64,
    /// Total phosphorus, mg/L.
    pub p_mg_l: f64,
}

impl BoundaryWater {
    /// Load (g/day) of `inflow_m3` of boundary water a day (mg/L are g/m3).
    pub fn load(&self, inflow_m3: f64) -> Loads {
        let q = inflow_m3.max(0.0);
        Loads {
            n_g: self.n_mg_l.max(0.0) * q,
            p_g: self.p_mg_l.max(0.0) * q,
            ..Loads::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_load_is_concentration_times_water() {
        let b = BoundaryWater {
            n_mg_l: 2.5,
            p_mg_l: 0.05,
        };
        let l = b.load(1.0e6);
        assert_eq!((l.n_g, l.p_g), (2.5e6, 5.0e4));
        assert_eq!((l.bod_g, l.tds_g), (0.0, 0.0));
        assert_eq!(b.load(-1.0), Loads::default());
    }
}
