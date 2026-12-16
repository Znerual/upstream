//! Nitrogen and dissolved solids of the lakes at the start of a run: the steady state of the mixed
//! box for the mean load and flow. A deep lake renews its water in years to decades (Attersee: 7
//! years); started empty it would hold almost no nitrate for the first part of a run.

use super::coupling::LakeReach;
use super::loads::Loads;

/// Mean daily load and flow of every reach.
pub struct MeanLoad<'a> {
    /// Nitrogen and dissolved solids entering each reach from its unit, g/day.
    pub local: &'a [Loads],
    /// Outflow of each reach, m3/day.
    pub outflow_m3: &'a [f64],
    /// Reach below, and the reaches from the sources down.
    pub downstream: &'a [Option<usize>],
    pub order: &'a [usize],
}

/// Sets nitrogen and solids of every lake to the steady state `M = L / (Q / V + k)` of its box
/// (`volume_m3` per reach), with the lake's removal at `temp_c`. The loads pass down the network;
/// the removal in the reaches between the lakes is left out.
pub fn fill(
    lakes: &mut [Option<LakeReach>],
    volume_m3: &[f64],
    temp_c: &[f64],
    mean: &MeanLoad<'_>,
) {
    let mut n_g: Vec<f64> = mean.local.iter().map(|l| l.n_g.max(0.0)).collect();
    let mut tds_g: Vec<f64> = mean.local.iter().map(|l| l.tds_g.max(0.0)).collect();
    for &i in mean.order {
        if let Some(lake) = lakes.get_mut(i).and_then(Option::as_mut) {
            let (v, q) = (volume_m3[i].max(1.0), mean.outflow_m3[i].max(1.0));
            let k = lake.nitrogen_removal_per_day(v, temp_c[i]);
            lake.mass.n_g = n_g[i] / (q / v + k);
            lake.mass.tds_g = tds_g[i] / (q / v);
            n_g[i] = lake.mass.n_g * q / v;
        }
        if let Some(d) = mean.downstream[i] {
            n_g[d] += n_g[i];
            tds_g[d] += tds_g[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::coupling::LakeInput;

    /// A lake filled for its mean load stays where it is when that load goes on, also below
    /// another lake.
    #[test]
    fn a_filled_lake_is_in_steady_state() {
        let (area, v, q) = (4.0e7, 2.0e9, 1.0e6);
        let lake = || {
            let mut l = LakeReach::from_geometry(area, v, q, 5.0, 10.0);
            l.river.n_theta = 1.0;
            Some(l)
        };
        let mut lakes = vec![lake(), lake()];
        let load = Loads {
            n_g: 6.0e5,
            tds_g: 2.0e8,
            ..Loads::default()
        };
        let mean = MeanLoad {
            local: &[load, Loads::default()],
            outflow_m3: &[q, q],
            downstream: &[Some(1), None],
            order: &[0, 1],
        };
        fill(&mut lakes, &[v, v], &[10.0, 10.0], &mean);
        let upper = lakes[0].as_ref().unwrap().mass;
        let lower = lakes[1].as_ref().unwrap().mass;
        assert!(upper.n_g / v < 0.6 && upper.n_g / v > 0.0);
        assert!(lower.n_g < upper.n_g);
        assert!((lower.tds_g / v - 200.0).abs() < 1e-6);
        let mut l = lakes[0].take().unwrap();
        for _ in 0..3650 {
            l.step(&LakeInput {
                inflow: load,
                volume_m3: v,
                downstream_m3: q,
                withdrawn_m3: 0.0,
                air_temp_c: 10.0,
            });
        }
        assert!((l.mass.n_g / upper.n_g - 1.0).abs() < 1e-3);
        assert!((l.mass.tds_g / upper.tds_g - 1.0).abs() < 1e-3);
    }
}
