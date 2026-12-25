//! What lies behind the danger level of a region, for the player: the main avalanche problem, where the snow is weakest, and the weather.
//!
//! The problem types are those of the European warning services without gliding snow. Their order follows Reuter et al. 2022 (Cold Reg. Sci.
//! Technol. 194, 103462, section 3.4): wet snow once the pack holds enough water, wind slab where snow drifted, new snow after a snowfall, else an old
//! weak layer. The limits are fitted to the first problem of 512 days of Tyrolean bulletins (`docs/research/avalanche.md`, section 19). The level itself does
//! not depend on any of this.

use super::danger::RegionSnow;
use super::{Cell, CellDay};

/// Smallest share of the release terrain of a region that a place must hold to be named.
const LEAST_SHARE: f64 = 0.02;
/// Elevation bands that are told apart.
const BANDS: usize = 8;

/// Limits between the problems (`[snow.problem]` of `regions/common/avalanche.toml`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProblemParams {
    /// Liquid share of the volume of the snow from which it is a wet-snow problem.
    pub wet: f64,
    /// Drifted snow of three days on the most loaded aspect, mean of the region, mm.
    pub drift_mm: f64,
    /// Snowfall of three days, mm: a new-snow problem without drift, and one beside drift when it is also `over_drift` times the drifted snow.
    pub snow_mm: f64,
    pub large_snow_mm: f64,
    pub over_drift: f64,
}

/// Main avalanche problem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Problem {
    #[default]
    None,
    NewSnow,
    WindSlab,
    OldSnow,
    WetSnow,
}

impl Problem {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::NewSnow,
        Self::WindSlab,
        Self::OldSnow,
        Self::WetSnow,
    ];
}

/// Behind the level of a region on a day. Depths are water equivalents.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Behind {
    /// [`Problem::None`] at level 1.
    pub problem: Problem,
    /// Elevation band and aspect (0 north, 1 east, 2 south, 3 west) where the problem is largest.
    pub band: usize,
    pub aspect: usize,
    /// Snowfall of the day and of three days, drifted snow of three days on the most loaded aspect, and rain, mm.
    pub snow_1d: f64,
    pub snow_3d: f64,
    pub drift_3d: f64,
    pub rain: f64,
    /// Mean temperature of the air at the slopes, degrees C, and wind on the crests, m s-1.
    pub air_c: f64,
    pub wind: f64,
    /// Depth of the snow, m, and liquid share of its volume.
    pub depth_m: f64,
    pub wet: f64,
}

/// `parts`: cells of the region with their weights; `memory`: the two days before; `level`: 0 without one.
pub fn behind(
    p: &ProblemParams,
    parts: &[(usize, f64)],
    (cells, days): (&[Cell], &[CellDay]),
    memory: &RegionSnow,
    level: u8,
) -> Behind {
    let mut b = Behind {
        snow_3d: memory.earlier_snow(),
        drift_3d: memory.earlier_drift(),
        ..Behind::default()
    };
    // By place: weight, and sums of the ratios with a skier, of old weak layers, of the wetness and of the drifted snow of the day.
    let mut places = [[[0.0; 5]; 4]; BANDS];
    for &(c, weight) in parts {
        let (cell, day) = (&cells[c], &days[c]);
        b.snow_1d += weight * day.new_snow;
        b.snow_3d += weight * day.new_snow;
        b.drift_3d += weight * day.means.drift;
        b.rain += weight * day.rain;
        b.air_c += weight * day.air_c;
        b.wind += weight * day.crest_wind;
        b.depth_m += weight * day.means.depth;
        b.wet += weight * day.means.wet;
        let area: f64 = cell.release_km2.iter().sum();
        let band = &mut places[cell.band.min(BANDS - 1)];
        for ((place, slope), km2) in band.iter_mut().zip(&day.slopes).zip(cell.release_km2) {
            let w = weight * km2 / area;
            let s = &slope.stability;
            for (sum, x) in
                place
                    .iter_mut()
                    .zip([1.0, s.skier, s.persistent, s.wetness, slope.drift])
            {
                *sum += w * x;
            }
        }
    }
    b.problem = if level < 2 {
        Problem::None
    } else if b.wet >= p.wet {
        Problem::WetSnow
    } else if b.snow_3d >= p.large_snow_mm && b.snow_3d > p.over_drift * b.drift_3d {
        Problem::NewSnow
    } else if b.drift_3d >= p.drift_mm {
        Problem::WindSlab
    } else if b.snow_3d >= p.snow_mm {
        Problem::NewSnow
    } else {
        Problem::OldSnow
    };
    let measure = match b.problem {
        Problem::WetSnow => 3,
        Problem::OldSnow => 2,
        // On a day without drift the slab of the days before lies where the snow is weakest.
        Problem::WindSlab if places.iter().flatten().any(|s| s[4] > 0.0) => 4,
        _ => 1,
    };
    let mut most = f64::NEG_INFINITY;
    for (band, aspects) in places.iter().enumerate() {
        for (aspect, sums) in aspects.iter().enumerate() {
            if sums[0] >= LEAST_SHARE && sums[measure] / sums[0] > most {
                most = sums[measure] / sums[0];
                (b.band, b.aspect) = (band, aspect);
            }
        }
    }
    b
}
