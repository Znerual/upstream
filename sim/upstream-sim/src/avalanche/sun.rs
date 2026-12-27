//! Sun on slopes of 38 degrees under a clear sky without air: shares of the two halves of the day and the ratio of the slope to flat
//! ground. Declination and distance of the sun as in Allen et al. 1998 (FAO-56), eq. 23 and 24.

/// Sun of a day of the year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sun {
    /// Radiation on flat ground outside the atmosphere, MJ m-2.
    pub flat_mj: f64,
    /// Share of the radiation in the first and second half of the day.
    pub share: [f64; 2],
    /// Direct sun on the slopes facing north, east, south and west against flat ground, forenoon and afternoon.
    pub ratio: [[f64; 2]; 4],
}

const SOLAR_CONSTANT: f64 = 1361.0;
const SLOPE: f64 = 38.0;

/// The table for the days of the year 0 to 366 at a latitude; `offset_h` is the solar time minus the time of the weather, hours.
pub fn table(latitude_deg: f64, offset_h: f64) -> Vec<Sun> {
    (0..367)
        .map(|day| of_day(f64::from(day), latitude_deg.to_radians(), offset_h))
        .collect()
}

fn of_day(day: f64, latitude: f64, offset_h: f64) -> Sun {
    use std::f64::consts::TAU;
    let declination = 0.409 * (TAU * day / 365.0 - 1.39).sin();
    let distance = 1.0 + 0.033 * (TAU * day / 365.0).cos();
    let (tilt_sin, tilt_cos) = SLOPE.to_radians().sin_cos();
    // Half-hourly sums in blocks of six hours.
    let (mut flat, mut slope) = ([0.0; 4], [[0.0; 4]; 4]);
    for k in 0..48 {
        let hour = 0.25 + 0.5 * f64::from(k);
        let angle = (15.0 * (hour + offset_h - 12.0)).to_radians();
        let up =
            latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * angle.cos();
        if up <= 0.0 {
            continue;
        }
        let east = -declination.cos() * angle.sin();
        let north =
            latitude.cos() * declination.sin() - latitude.sin() * declination.cos() * angle.cos();
        let block = k as usize / 12;
        flat[block] += up;
        for (aspect, s) in slope.iter_mut().enumerate() {
            let (sin, cos) = (aspect as f64 * TAU / 4.0).sin_cos();
            s[block] += (up * tilt_cos + tilt_sin * (north * cos + east * sin)).max(0.0);
        }
    }
    let sum: f64 = flat.iter().sum();
    let ratio = |s: f64, f: f64| if f > 0.3 { (s / f).min(4.0) } else { 0.0 };
    Sun {
        flat_mj: SOLAR_CONSTANT * distance * sum * 1800.0 / 1e6,
        share: if sum > 0.0 {
            [(flat[0] + flat[1]) / sum, (flat[2] + flat[3]) / sum]
        } else {
            [0.5; 2]
        },
        ratio: slope.map(|s| [ratio(s[1], flat[1]), ratio(s[2], flat[2])]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_extraterrestrial_radiation_of_fao_56() {
        // FAO-56, example 8: 3 September (day 246) at 20 degrees south, 32.2 MJ m-2 with a solar constant of 1367 W m-2.
        let s = table(-20.0, 0.0)[246];
        assert!(
            (s.flat_mj * 1367.0 / SOLAR_CONSTANT - 32.2).abs() < 0.2,
            "{}",
            s.flat_mj
        );
    }

    #[test]
    fn the_south_gets_the_winter_sun_and_the_north_none() {
        let s = table(47.0, 0.0)[10];
        let day = |a: usize| s.ratio[a][0] * s.share[0] + s.ratio[a][1] * s.share[1];
        assert!(day(2) > 2.0 && day(0) == 0.0);
        assert!(s.ratio[1][0] > s.ratio[1][1] && s.ratio[3][1] > s.ratio[3][0]);
        assert!((s.share[0] - 0.5).abs() < 1e-9);
    }
}
