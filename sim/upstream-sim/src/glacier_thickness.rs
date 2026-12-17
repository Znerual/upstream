//! Ice volume and thickness of surveyed outlines from regional data.
//!
//! The default start thickness of a band table ([`crate::glacier_layer::volume_area_thickness`]) takes the
//! global volume-area scaling of Bahr et al. (1997) and a thickness that grows from the terminus to the
//! top. Where a region has measurements, both can be replaced (`upstream-cli glaciers
//! --volume-scaling C,GAMMA --thickness-profile CSV`, which writes the thickness into the band table):
//!
//! - [`VolumeScaling`]: `V = c A^gamma` fitted to glaciers of the region, for example `V = 0.0285 A^1.357` (km3,
//!   km2) for the Alps (Chen and Ohmura 1990, IAHS Publ. 193, 127-135).
//! - [`Profile`]: mean thickness over the mean of the glacier by normalised elevation (0 at the top, 1 at the
//!   terminus). Mapped ice is thin below the headwalls and thickest in the lower half, so a tongue
//!   outlasts the first decades of a retreat (`docs/modules/snow-glacier.md`, "Geometry that keeps its
//!   tongues").
//!
//! [`profile_accumulation`] uses the same kind of profile for the snow: the accumulation of a band over the mean of its
//! glacier, from measured winter balances.

use crate::glacier::{BAHR_C_KM, BAHR_GAMMA};

/// Volume-area scaling `V = c A^gamma`, km3 and km2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumeScaling {
    pub c: f64,
    pub gamma: f64,
}

impl Default for VolumeScaling {
    /// Bahr et al. (1997), as [`crate::glacier::bahr_volume_km3`].
    fn default() -> Self {
        Self {
            c: BAHR_C_KM,
            gamma: BAHR_GAMMA,
        }
    }
}

impl VolumeScaling {
    /// Reads `C,GAMMA`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (c, gamma) = text
            .split_once(',')
            .and_then(|(c, g)| Some((c.trim().parse().ok()?, g.trim().parse().ok()?)))
            .filter(|(c, g): &(f64, f64)| *c > 0.0 && *g > 0.0)
            .ok_or(format!("volume scaling {text:?} is not C,GAMMA"))?;
        Ok(Self { c, gamma })
    }

    pub fn volume_km3(&self, area_km2: f64) -> f64 {
        self.c * area_km2.max(0.0).powf(self.gamma)
    }
}

/// Relative thickness at normalised elevations, linear in between and constant outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile(Vec<(f64, f64)>);

impl Profile {
    /// Reads `position,relative_thickness` rows (header first, `#` comments), positions rising.
    pub fn parse(text: &str) -> Result<Self, String> {
        let points: Vec<(f64, f64)> = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .skip(1)
            .map(|l| {
                let (x, y) = l.split_once(',')?;
                Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
            })
            .collect::<Option<_>>()
            .ok_or("thickness profile: position,relative_thickness expected")?;
        if points.is_empty()
            || points.iter().any(|p| p.1 <= 0.0)
            || points.windows(2).any(|w| w[0].0 >= w[1].0)
        {
            return Err("thickness profile: positions must rise and thickness be positive".into());
        }
        Ok(Self(points))
    }

    /// Relative thickness at `position` (0 at the top, 1 at the terminus).
    pub fn at(&self, position: f64) -> f64 {
        let p = &self.0;
        match p.iter().position(|q| q.0 >= position) {
            Some(0) => p[0].1,
            None => p[p.len() - 1].1,
            Some(k) => {
                let (a, b) = (p[k - 1], p[k]);
                a.1 + (b.1 - a.1) * (position - a.0) / (b.0 - a.0)
            }
        }
    }

    /// The profile at the bands `(elevation m, area km2)` of one outline, by their place in its elevation range.
    fn over(&self, bands: &[(f64, f64)]) -> Vec<f64> {
        let low = bands.iter().map(|b| b.0).fold(f64::INFINITY, f64::min);
        let high = bands.iter().map(|b| b.0).fold(f64::NEG_INFINITY, f64::max);
        let range = (high - low).max(1.0);
        bands
            .iter()
            .map(|b| self.at((high - b.0) / range))
            .collect()
    }
}

/// Mean ice thickness (m) of the bands `(elevation m, area km2)` of one outline of the whole area
/// `outline_area_km2`: the mean of the bands is that of the whole outline by `scaling`, shaped by `profile`.
pub fn profile_thickness(
    bands: &[(f64, f64)],
    outline_area_km2: f64,
    scaling: VolumeScaling,
    profile: &Profile,
) -> Vec<f64> {
    let area: f64 = bands.iter().map(|b| b.1).sum();
    if area <= 0.0 || outline_area_km2 <= 0.0 {
        return vec![0.0; bands.len()];
    }
    let mean_m = scaling.volume_km3(outline_area_km2) / outline_area_km2 * 1000.0;
    let shape = profile.over(bands);
    let mean_shape = shape.iter().zip(bands).map(|(s, b)| s * b.1).sum::<f64>() / area;
    shape.iter().map(|s| mean_m * s / mean_shape).collect()
}

/// Relative accumulation of the bands `(elevation m, area km2)` of one outline by `profile`, with an
/// area-weighted mean of 1: wind and avalanches move snow within the glacier, they do not add any.
pub fn profile_accumulation(bands: &[(f64, f64)], profile: &Profile) -> Vec<f64> {
    let area: f64 = bands.iter().map(|b| b.1).sum();
    let shape = profile.over(bands);
    let mean = shape.iter().zip(bands).map(|(s, b)| s * b.1).sum::<f64>() / area;
    if mean > 0.0 {
        shape.iter().map(|s| s / mean).collect()
    } else {
        vec![1.0; bands.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chen_and_ohmura_give_the_published_volume_of_a_hintereisferner_sized_glacier() {
        // 28.5 A^1.357 in 10^6 m3: 10 km2 hold 0.648 km3, a mean thickness of 65 m.
        let s = VolumeScaling::parse("0.0285,1.357").unwrap();
        assert!((s.volume_km3(10.0) - 0.648).abs() < 0.001);
        assert_eq!(
            VolumeScaling::default().volume_km3(7.3),
            crate::glacier::bahr_volume_km3(7.3)
        );
        assert!(VolumeScaling::parse("0.0285").is_err());
    }

    #[test]
    fn the_profile_keeps_the_volume_and_puts_the_ice_where_it_says() {
        let p =
            Profile::parse("# source\nposition,relative_thickness\n0.0,0.5\n0.7,1.2\n1.0,0.8\n")
                .unwrap();
        assert!((p.at(0.35) - 0.85).abs() < 1e-12);
        assert_eq!((p.at(-1.0), p.at(2.0)), (0.5, 0.8));
        let bands: Vec<(f64, f64)> = (0..10)
            .map(|k| (2500.0 + 100.0 * f64::from(k), 0.2 + 0.1 * f64::from(k)))
            .collect();
        let area: f64 = bands.iter().map(|b| b.1).sum();
        let s = VolumeScaling::default();
        let h = profile_thickness(&bands, area, s, &p);
        let volume: f64 = h.iter().zip(&bands).map(|(h, b)| h * b.1 / 1000.0).sum();
        assert!((volume - s.volume_km3(area)).abs() < 1e-12);
        assert!(h[3] > h[0] && h[0] > h[9]);
        assert!(Profile::parse("position,relative_thickness\n0.5,1\n0.2,1\n").is_err());
    }

    #[test]
    fn the_accumulation_profile_moves_snow_within_the_glacier_and_adds_none() {
        let p = Profile::parse("relative_elevation,factor\n0.0,0.8\n0.5,1.1\n1.0,0.7\n").unwrap();
        let bands: Vec<(f64, f64)> = (0..9)
            .map(|k| (2600.0 + 100.0 * f64::from(k), 0.3 + 0.1 * f64::from(k)))
            .collect();
        let f = profile_accumulation(&bands, &p);
        let area: f64 = bands.iter().map(|b| b.1).sum();
        let mean = f.iter().zip(&bands).map(|(f, b)| f * b.1).sum::<f64>() / area;
        assert!((mean - 1.0).abs() < 1e-12);
        // Top to middle and terminus to middle as in the profile, whatever the area of the bands.
        assert!((f[8] / f[4] - 0.8 / 1.1).abs() < 1e-12);
        assert!((f[0] / f[4] - 0.7 / 1.1).abs() < 1e-12);
        assert_eq!(profile_accumulation(&[(3000.0, 0.04)], &p), vec![1.0]);
    }
}
