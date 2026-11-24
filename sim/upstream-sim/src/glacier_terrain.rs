//! Terrain factor of the shortwave radiation on glacier bands: slope, aspect, self-shading and
//! the shading by the surrounding terrain, from the terrain model.
//!
//! The radiation of the forcing (ERA5-Land, per unit) belongs to a horizontal surface without a
//! horizon. A glacier band receives more or less: a south-facing slope more, a north-facing cirque
//! less, and a band below a ridge loses the hours the sun is behind the ridge. The factor of a
//! band is the radiation it receives per unit of map area over that of an open horizontal
//! surface, for the 15th day of every month; the model interpolates daily values in between
//! ([`daily_from_monthly`]).
//!
//! # Equations
//!
//! - Sun vector (east, north, up) for latitude `phi`, declination `delta` (FAO-56, Allen et al.
//!   1998, eq. 24) and hour angle `omega`: `(-cos delta sin omega, cos phi sin delta - sin phi
//!   cos delta cos omega, sin phi sin delta + cos phi cos delta cos omega)`.
//! - Direct radiation per unit of map area on a cell with the elevation gradient `(g_e, g_n)`
//!   (Horn 1981): `S (s_up - g_e s_e - g_n s_n)`, the incidence cosine on the surface divided by
//!   the cosine of the slope (a sloping cell has `1 / cos(slope)` of surface per map area);
//!   negative values (the sun behind the slope) count as zero, and so do the moments the sun is
//!   lower than the horizon of the cell in its direction.
//! - Horizon: elevation angle of the highest terrain in [`DIRECTIONS`] directions up to
//!   [`HORIZON_DISTANCE_M`], marching outwards by one cell, beyond 50 cells by 2 % of the
//!   distance (a ridge narrower than the step can be missed far away).
//! - The day is integrated in [`HOUR_STEPS`] hour-angle steps; the direct factor of a band is the
//!   sum over its cells and steps over that of an open horizontal surface (extraterrestrial
//!   geometry, no change of the atmospheric path with the sun's elevation, as the daily `R_b` of
//!   Klein 1977, Solar Energy 19, 325-329).
//! - Diffuse radiation: isotropic, reduced by the sky-view factor of a horizontal surface below
//!   the horizon, `V = mean over directions of cos^2(h)` (Dozier and Frew 1990, IEEE Transactions on
//!   Geoscience and Remote Sensing 28(5), 963-969, eq. for a horizontal surface; the tilt of the
//!   cell itself is left out).
//! - Factor `(1 - d) R_b + d V` with the diffuse share `d` ([`crate::glacier::TERRAIN_DIFFUSE_FRACTION`]).
//!
//! Simplifications: one diffuse share for all days (a clear-sky value: on overcast days the
//! terrain matters less than the factor says, but they bring little melt), no radiation reflected
//! by the surrounding terrain, no grid convergence of the projection (under 1 degree in EPSG:3035
//! over Austria).

use crate::terrain::Grid;

/// Day of the 365-day calendar of the monthly values (the 15th of every month).
pub const MONTH_DAYS: [u32; 12] = [15, 46, 74, 105, 135, 166, 196, 227, 258, 288, 319, 349];
/// Number of horizon directions.
pub const DIRECTIONS: usize = 32;
/// Distance up to which the horizon is searched, m.
pub const HORIZON_DISTANCE_M: f64 = 10_000.0;
/// Hour-angle steps per day.
pub const HOUR_STEPS: usize = 144;

/// Solar declination of day `day` of the year (FAO-56 eq. 24), radians.
fn declination(day: u32) -> f64 {
    0.409 * (std::f64::consts::TAU * f64::from(day) / 365.0 - 1.39).sin()
}

/// Horizon elevation angles (radians, 0 or more) of cell `index` in [`DIRECTIONS`] directions,
/// clockwise from grid north. Cells without elevation (NaN) do not block.
pub fn horizon(dem: &Grid<f64>, cell_m: f64, index: usize) -> Vec<f64> {
    let (r0, c0) = dem.row_col(index);
    let z0 = dem.data[index];
    (0..DIRECTIONS)
        .map(|k| {
            let azimuth = std::f64::consts::TAU * k as f64 / DIRECTIONS as f64;
            let (de, dn) = (azimuth.sin(), azimuth.cos());
            let mut best: f64 = 0.0;
            let mut d = cell_m;
            while d <= HORIZON_DISTANCE_M {
                let r = r0 as f64 - dn * d / cell_m;
                let c = c0 as f64 + de * d / cell_m;
                if r < 0.0 || c < 0.0 {
                    break;
                }
                let (r, c) = (r.round() as usize, c.round() as usize);
                if r >= dem.rows || c >= dem.cols {
                    break;
                }
                let z = dem.data[r * dem.cols + c];
                if z.is_finite() {
                    best = best.max(((z - z0) / d).atan());
                }
                d += (0.02 * d).max(cell_m);
            }
            best
        })
        .collect()
}

/// Sky-view factor of a horizontal surface below the horizon `h` (radians):
/// the mean of `cos^2 h` over the directions (Dozier and Frew 1990).
pub fn sky_view(h: &[f64]) -> f64 {
    if h.is_empty() {
        return 1.0;
    }
    h.iter().map(|a| a.cos().powi(2)).sum::<f64>() / h.len() as f64
}

/// Direct radiation of day `day` on a cell with gradient `(g_e, g_n)` at `latitude_deg` below the
/// horizon `h` (empty: none), and on an open horizontal surface, both as sums over the hour-angle
/// steps of the sun's vertical component (arbitrary units; their ratio is the direct factor).
pub fn direct_sums(latitude_deg: f64, gradient: (f64, f64), h: &[f64], day: u32) -> (f64, f64) {
    let phi = latitude_deg.to_radians();
    let delta = declination(day);
    let (mut cell, mut flat) = (0.0, 0.0);
    for k in 0..HOUR_STEPS {
        let omega =
            -std::f64::consts::PI + std::f64::consts::TAU * (k as f64 + 0.5) / HOUR_STEPS as f64;
        let up = phi.sin() * delta.sin() + phi.cos() * delta.cos() * omega.cos();
        if up <= 0.0 {
            continue;
        }
        let east = -delta.cos() * omega.sin();
        let north = phi.cos() * delta.sin() - phi.sin() * delta.cos() * omega.cos();
        flat += up;
        if !h.is_empty() {
            let azimuth = east.atan2(north).rem_euclid(std::f64::consts::TAU);
            let j = (azimuth / std::f64::consts::TAU * h.len() as f64).round() as usize % h.len();
            if up.asin() <= h[j] {
                continue;
            }
        }
        cell += (up - gradient.0 * east - gradient.1 * north).max(0.0);
    }
    (cell, flat)
}

/// Accumulates the monthly radiation of the cells of one band.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BandRadiation {
    direct: [f64; 12],
    flat: [f64; 12],
    sky_view: f64,
    cells: usize,
}

impl BandRadiation {
    /// Adds a cell with gradient `(g_e, g_n)` at `latitude_deg` below the horizon `h`.
    pub fn add(&mut self, latitude_deg: f64, gradient: (f64, f64), h: &[f64]) {
        for (m, &day) in MONTH_DAYS.iter().enumerate() {
            let (c, f) = direct_sums(latitude_deg, gradient, h, day);
            self.direct[m] += c;
            self.flat[m] += f;
        }
        self.sky_view += sky_view(h);
        self.cells += 1;
    }

    /// Monthly terrain factors `(1 - d) R_b + d V`; `None` without cells.
    pub fn factors(&self, diffuse: f64) -> Option<[f64; 12]> {
        if self.cells == 0 {
            return None;
        }
        let v = self.sky_view / self.cells as f64;
        Some(std::array::from_fn(|m| {
            let rb = if self.flat[m] > 0.0 {
                self.direct[m] / self.flat[m]
            } else {
                1.0
            };
            (1.0 - diffuse) * rb + diffuse * v
        }))
    }
}

/// Daily factors (365 days) from the monthly values of [`MONTH_DAYS`], linear in between and
/// across the turn of the year.
pub fn daily_from_monthly(monthly: &[f64; 12]) -> Vec<f32> {
    (1..=365u32)
        .map(|day| {
            let k = MONTH_DAYS.iter().rposition(|&d| d <= day);
            let (a, b) = match k {
                Some(11) | None => (11, 0),
                Some(k) => (k, k + 1),
            };
            let (da, db) = (MONTH_DAYS[a], MONTH_DAYS[b]);
            let span = (db + 365 - da) % 365;
            let pos = (day + 365 - da) % 365;
            let w = f64::from(pos) / f64::from(span);
            (monthly[a] * (1.0 - w) + monthly[b] * w) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_flat_ground_has_factor_one() {
        let mut b = BandRadiation::default();
        b.add(47.0, (0.0, 0.0), &[0.0; DIRECTIONS]);
        let f = b.factors(0.15).unwrap();
        assert!(f.iter().all(|x| (x - 1.0).abs() < 1e-12), "{f:?}");
        let d = daily_from_monthly(&[1.0; 12]);
        assert!(d.len() == 365 && d.iter().all(|&x| x == 1.0));
    }

    #[test]
    fn equator_facing_slope_matches_klein_1977() {
        // Daily beam ratio of a surface tilted by beta towards the equator (Klein 1977, Solar
        // Energy 19, 325-329): R_b = (cos(phi - beta) cos d sin ws' + ws' sin(phi - beta) sin d)
        // / (cos phi cos d sin ws + ws sin phi sin d), ws' = min(ws, acos(-tan(phi - beta) tan d)),
        // per unit of surface; per map area divide by cos(beta). Rising to the north faces south.
        let (phi_deg, beta_deg) = (47.0f64, 30.0f64);
        let (phi, beta) = (phi_deg.to_radians(), beta_deg.to_radians());
        for day in [15u32, 80, 172, 266, 355] {
            let (c, f) = direct_sums(phi_deg, (0.0, beta.tan()), &[], day);
            let d = declination(day);
            let ws = (-phi.tan() * d.tan()).acos();
            let ws2 = ws.min((-(phi - beta).tan() * d.tan()).acos());
            let rb = ((phi - beta).cos() * d.cos() * ws2.sin()
                + ws2 * (phi - beta).sin() * d.sin())
                / (phi.cos() * d.cos() * ws.sin() + ws * phi.sin() * d.sin());
            let expected = rb / beta.cos();
            assert!(
                (c / f - expected).abs() < 1e-2 * expected,
                "day {day}: {} against {expected}",
                c / f
            );
        }
    }

    #[test]
    fn a_ridge_to_the_south_shades_the_cell_in_winter() {
        // A 600 m wall 1 km south of the cell, 5 km wide: the winter sun at 47 N (noon elevation
        // about 20 degrees, rising and setting within 55 degrees of south) stays behind it, the
        // summer sun (66 degrees at noon) does not.
        let (rows, cols, cell) = (200, 201, 25.0);
        let mut data = vec![0.0; rows * cols];
        for r in 139..142 {
            for c in 0..cols {
                data[r * cols + c] = 600.0;
            }
        }
        let dem = Grid::new(rows, cols, data);
        let index = dem.index(100, 100);
        let h = horizon(&dem, cell, index);
        assert!((h[DIRECTIONS / 2] - (600.0f64 / 1000.0).atan()).abs() < 0.03);
        assert!(h[0] == 0.0);
        let (winter, flat_w) = direct_sums(47.0, (0.0, 0.0), &h, 355);
        let (summer, flat_s) = direct_sums(47.0, (0.0, 0.0), &h, 172);
        assert!(winter / flat_w < 0.05, "{}", winter / flat_w);
        assert!(summer / flat_s > 0.8, "{}", summer / flat_s);
        // The sky-view factor below the wall is less than 1.
        let v = sky_view(&h);
        assert!(v < 1.0 && v > 0.8, "{v}");
    }

    #[test]
    fn daily_values_interpolate_between_months() {
        let mut m = [1.0; 12];
        m[5] = 2.0; // 15 June
        let d = daily_from_monthly(&m);
        assert_eq!(d[165], 2.0);
        assert!((d[150] - (1.0 + 16.0 / 31.0) as f32).abs() < 1e-6);
        // Across the turn of the year: 15 December to 15 January.
        let mut m = [1.0; 12];
        m[11] = 3.0;
        let d = daily_from_monthly(&m);
        assert_eq!(d[348], 3.0);
        assert!(d[0] > 1.0 && d[0] < 3.0 && d[14] == 1.0);
    }
}
