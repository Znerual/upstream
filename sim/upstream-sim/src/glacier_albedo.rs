//! Glacier surface albedo from satellite surface reflectance, and observed ice albedo as a model
//! input.
//!
//! Satellite part (used by `upstream-cli glacier albedo`, see `docs/modules/snow-glacier.md`,
//! section "Glacier albedo from satellite imagery"):
//!
//! - [`broadband_albedo`]: narrow-to-broadband conversion of surface reflectance to shortwave
//!   albedo, a linear combination of six bands with sensor-specific coefficients
//!   ([`Sensor::coefficients`]; Liang 2001 for Landsat TM/ETM+ and OLI, Li et al. 2018 for
//!   Sentinel-2 MSI; sources and numbers in the module documentation).
//! - [`slope_aspect`] (Horn 1981), [`cos_incidence`], [`irradiance_ratio`] and
//!   [`in_cast_shadow`]: topographic and illumination correction. The Level-2 reflectance assumes
//!   a horizontal surface; the reflectance of a slope is that value times the ratio of the
//!   irradiance of the horizontal surface to the irradiance of the slope, with the direct beam
//!   on the slope by the incidence angle and the diffuse part by the sky-view factor of the
//!   slope `(1 + cos s) / 2` (isotropic sky), as in Klok et al. (2003, Journal of Glaciology
//!   49(167), 491-502, eq. 3) without their terrain-reflected term. Cells in the cast shadow of
//!   the terrain model are masked. The surface is assumed Lambertian (no anisotropy correction).
//! - [`classify`] and [`snowline`]: snow (and firn) against bare ice by an albedo threshold
//!   (the CLI default 0.4 lies between the ice and firn albedos 0.34 and 0.53 of Oerlemans and
//!   Knap 1998; Klok et al. 2003 used 0.5), and the
//!   transient snowline altitude of a glacier as the elevation that best separates snow above
//!   from ice below (the split with the fewest snow cells below and ice cells above).
//!
//! Model part: [`IceAlbedoSeries`], the late-summer bare-ice albedo per outline and year, read by
//! [`crate::glacier_layer::GlacierLayer`] (`ice_albedo`), interpolated between observed years,
//! extrapolated before the first year with the first value or the fitted linear trend, and held
//! at the last value after the last year.
//!
//! Units: reflectance and albedo dimensionless (0 to 1), angles in degrees in the public
//! structures, elevations and distances in m.

use std::collections::BTreeMap;

use crate::terrain::Grid;

/// Optical sensor of a scene; selects the narrow-to-broadband coefficients.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    /// Landsat 4 and 5 Thematic Mapper.
    Tm,
    /// Landsat 7 Enhanced Thematic Mapper Plus.
    Etm,
    /// Landsat 8 and 9 Operational Land Imager.
    Oli,
    /// Sentinel-2 MultiSpectral Instrument.
    Msi,
}

impl Sensor {
    /// Sensor from the STAC `platform` of a scene (`landsat-5`, `Sentinel-2A`, ...).
    pub fn from_platform(platform: &str) -> Option<Self> {
        let p = platform.to_ascii_lowercase();
        match p.as_str() {
            "landsat-4" | "landsat-5" => Some(Self::Tm),
            "landsat-7" => Some(Self::Etm),
            "landsat-8" | "landsat-9" => Some(Self::Oli),
            _ if p.starts_with("sentinel-2") => Some(Self::Msi),
            _ => None,
        }
    }

    /// Coefficients of blue, green, red, near infrared, shortwave infrared 1 and 2, and the
    /// intercept. Landsat: Liang (2001, Remote Sensing of Environment 76, 213-238, eq. 11),
    /// shortwave albedo of TM/ETM+ `0.356 b1 + 0.130 b3 + 0.373 b4 + 0.085 b5 + 0.072 b7 -
    /// 0.0018`; for OLI the same weights on the equivalent bands 2, 4, 5, 6 and 7 (Naegeli et al.
    /// 2017, Remote Sensing 9, 110, eq. 4; Naegeli et al. 2019, The Cryosphere 13, 397-412,
    /// eq. 1). Sentinel-2: the snow-free shortwave coefficients of Li et al. (2018, Remote
    /// Sensing of Environment 217, 352-365) for bands 2, 3, 4, 8A, 11 and 12, `0.2688 b2 +
    /// 0.0362 b3 + 0.1501 b4 + 0.3045 b8A + 0.1644 b11 + 0.0356 b12 - 0.0049` (as given in the
    /// Copernicus HR-Albedo algorithm theoretical basis document, eqs. 14 to 16).
    pub fn coefficients(self) -> ([f64; 6], f64) {
        match self {
            Self::Tm | Self::Etm | Self::Oli => Self::liang(),
            Self::Msi => ([0.2688, 0.0362, 0.1501, 0.3045, 0.1644, 0.0356], -0.0049),
        }
    }

    /// Liang (2001) eq. 11 for any sensor, on its blue, red, near infrared and the two
    /// shortwave infrared bands (for Sentinel-2 as Naegeli et al. 2017 eq. 2, here with band 8A
    /// for the near infrared): one formula across sensors for long series.
    pub fn liang() -> ([f64; 6], f64) {
        ([0.356, 0.0, 0.130, 0.373, 0.085, 0.072], -0.0018)
    }
}

/// Surface reflectance of the six bands used here (dimensionless).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bands {
    pub blue: f64,
    pub green: f64,
    pub red: f64,
    pub nir: f64,
    pub swir1: f64,
    pub swir2: f64,
}

impl Bands {
    fn as_array(&self) -> [f64; 6] {
        [
            self.blue, self.green, self.red, self.nir, self.swir1, self.swir2,
        ]
    }

    /// All bands multiplied by `f` (illumination correction).
    pub fn scaled(&self, f: f64) -> Self {
        Self {
            blue: self.blue * f,
            green: self.green * f,
            red: self.red * f,
            nir: self.nir * f,
            swir1: self.swir1 * f,
            swir2: self.swir2 * f,
        }
    }
}

/// Shortwave broadband albedo from narrowband surface reflectance (see
/// [`Sensor::coefficients`]).
pub fn broadband_albedo(sensor: Sensor, bands: &Bands) -> f64 {
    broadband_with(sensor.coefficients(), bands)
}

/// Broadband albedo with explicit coefficients (six weights and the intercept).
pub fn broadband_with((c, intercept): ([f64; 6], f64), bands: &Bands) -> f64 {
    bands
        .as_array()
        .iter()
        .zip(c)
        .map(|(b, k)| b * k)
        .sum::<f64>()
        + intercept
}

/// Normalised difference snow index `(green - swir1) / (green + swir1)` (Hall et al. 1995,
/// Remote Sensing of Environment 54, 127-140). NaN when both bands are 0.
pub fn ndsi(bands: &Bands) -> f64 {
    (bands.green - bands.swir1) / (bands.green + bands.swir1)
}

/// Sun position: elevation above the horizon and azimuth clockwise from north, degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
}

impl Sun {
    fn zenith(&self) -> f64 {
        (90.0 - self.elevation_deg).to_radians()
    }
}

/// Elevation gradient of cell `index` towards grid east and grid north (m per m) by the
/// third-order finite difference of Horn (1981, Proceedings of the IEEE 69(1), 14-47). Rows run
/// from north to south. `None` at the grid edge or when a neighbour has no elevation (NaN).
pub fn gradient(dem: &Grid<f64>, cell_m: f64, index: usize) -> Option<(f64, f64)> {
    let (r, c) = dem.row_col(index);
    if r == 0 || c == 0 || r + 1 >= dem.rows || c + 1 >= dem.cols {
        return None;
    }
    let z = |dr: isize, dc: isize| {
        dem.data[(r as isize + dr) as usize * dem.cols + (c as isize + dc) as usize]
    };
    let (a, b, cc) = (z(-1, -1), z(-1, 0), z(-1, 1));
    let (d, f) = (z(0, -1), z(0, 1));
    let (g, h, i) = (z(1, -1), z(1, 0), z(1, 1));
    let dzdx = ((cc + 2.0 * f + i) - (a + 2.0 * d + g)) / (8.0 * cell_m);
    let dzdy = ((a + 2.0 * b + cc) - (g + 2.0 * h + i)) / (8.0 * cell_m);
    if !dzdx.is_finite() || !dzdy.is_finite() {
        return None;
    }
    Some((dzdx, dzdy))
}

/// Slope and aspect (radians; aspect clockwise from grid north, the direction the slope
/// faces) of cell `index` from the gradient of [`gradient`] (Horn 1981). `None` at the grid edge
/// or when a neighbour has no elevation (NaN).
pub fn slope_aspect(dem: &Grid<f64>, cell_m: f64, index: usize) -> Option<(f64, f64)> {
    let (dzdx, dzdy) = gradient(dem, cell_m, index)?;
    let slope = dzdx.hypot(dzdy).atan();
    let aspect = (-dzdx).atan2(-dzdy).rem_euclid(std::f64::consts::TAU);
    Some((slope, aspect))
}

/// Cosine of the solar incidence angle on a slope: `cos Z cos s + sin Z sin s cos(phi - a)`
/// with `Z` the solar zenith angle, `s` the slope, `phi` the solar azimuth and `a` the aspect.
pub fn cos_incidence(slope: f64, aspect: f64, sun: &Sun) -> f64 {
    let z = sun.zenith();
    z.cos() * slope.cos() + z.sin() * slope.sin() * (sun.azimuth_deg.to_radians() - aspect).cos()
}

/// Ratio of the shortwave irradiance on a slope to the irradiance on a horizontal surface,
/// for a global irradiance with the diffuse fraction `diffuse` (of the horizontal surface):
/// `((1 - d) max(cos i, 0) + d (1 + cos s) / 2) / ((1 - d) cos Z + d)`.
pub fn irradiance_ratio(cos_i: f64, slope: f64, sun: &Sun, diffuse: f64) -> f64 {
    let d = diffuse.clamp(0.0, 1.0);
    let flat = (1.0 - d) * sun.zenith().cos().max(0.0) + d;
    let slope_e = (1.0 - d) * cos_i.max(0.0) + d * 0.5 * (1.0 + slope.cos());
    if flat > 0.0 { slope_e / flat } else { 0.0 }
}

/// True when the terrain between cell `index` and the sun rises above the sun ray: marches
/// from the cell towards the sun azimuth in steps of one cell up to `max_distance_m`.
/// Cells without elevation (NaN) do not shade. Azimuth relative to grid north.
pub fn in_cast_shadow(
    dem: &Grid<f64>,
    cell_m: f64,
    index: usize,
    sun: &Sun,
    max_distance_m: f64,
) -> bool {
    let (r0, c0) = dem.row_col(index);
    let z0 = dem.data[index];
    if !z0.is_finite() || sun.elevation_deg <= 0.0 {
        return sun.elevation_deg <= 0.0;
    }
    let tan_e = sun.elevation_deg.to_radians().tan();
    let az = sun.azimuth_deg.to_radians();
    let (de, dn) = (az.sin(), az.cos());
    let steps = (max_distance_m / cell_m).ceil() as usize;
    for k in 1..=steps {
        let d = k as f64;
        let rr = r0 as f64 - dn * d;
        let cc = c0 as f64 + de * d;
        let (rr, cc) = (rr.round(), cc.round());
        if rr < 0.0 || cc < 0.0 || rr >= dem.rows as f64 || cc >= dem.cols as f64 {
            return false;
        }
        let z = dem.data[rr as usize * dem.cols + cc as usize];
        if z.is_finite() && z > z0 + d * cell_m * tan_e {
            return true;
        }
    }
    false
}

/// Surface class of a glacier cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Snow,
    Ice,
    /// Neither snow nor ice (debris, rock or a misplaced outline): NDSI below the limit.
    Other,
}

/// Classification thresholds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    /// Albedo at and above which a glacier cell is snow (or firn), below it bare ice.
    pub snow_albedo: f64,
    /// NDSI below which a cell is neither snow nor ice.
    pub ndsi_min: f64,
}

/// Classifies one glacier cell from its broadband albedo and NDSI.
pub fn classify(albedo: f64, ndsi: f64, t: &Thresholds) -> Surface {
    if ndsi.is_nan() || ndsi < t.ndsi_min {
        Surface::Other
    } else if albedo >= t.snow_albedo {
        Surface::Snow
    } else {
        Surface::Ice
    }
}

/// Transient snowline of one glacier in one scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snowline {
    /// Elevation of the line, m.
    At(f64),
    /// No bare ice: the line is below the lowest classified cell (elevation given).
    Below(f64),
    /// No snow: the line is above the highest classified cell (elevation given).
    Above(f64),
}

/// Snowline altitude from classified cells `(elevation m, is_snow)`: the elevation `z` that
/// minimises the number of snow cells below `z` plus ice cells above `z` (the split of the
/// sorted cells with the fewest misclassified cells; ties take the lowest split). With fewer
/// than `min_share` of the cells in the minority class the glacier is reported as all snow
/// ([`Snowline::Below`]) or all ice ([`Snowline::Above`]). `None` without cells.
pub fn snowline(cells: &mut [(f64, bool)], min_share: f64) -> Option<Snowline> {
    if cells.is_empty() {
        return None;
    }
    cells.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = cells.len();
    let snow: usize = cells.iter().filter(|c| c.1).count();
    let (lo, hi) = (cells[0].0, cells[n - 1].0);
    if (snow as f64) < min_share * n as f64 {
        return Some(Snowline::Above(hi));
    }
    if ((n - snow) as f64) < min_share * n as f64 {
        return Some(Snowline::Below(lo));
    }
    // errors(k) = snow among the k lowest + ice among the rest.
    let mut snow_below = 0usize;
    let mut ice_above = n - snow;
    let (mut best, mut best_k) = (ice_above, 0usize);
    for k in 1..=n {
        if cells[k - 1].1 {
            snow_below += 1;
        } else {
            ice_above -= 1;
        }
        if snow_below + ice_above < best {
            best = snow_below + ice_above;
            best_k = k;
        }
    }
    Some(match best_k {
        0 => Snowline::Below(lo),
        k if k == n => Snowline::Above(hi),
        k => Snowline::At(0.5 * (cells[k - 1].0 + cells[k].0)),
    })
}

/// Root mean square difference, mean difference (bias, `a - b`) and number of pairs.
pub fn bias_rmse(pairs: &[(f64, f64)]) -> (f64, f64, usize) {
    let n = pairs.len();
    if n == 0 {
        return (f64::NAN, f64::NAN, 0);
    }
    let bias = pairs.iter().map(|(a, b)| a - b).sum::<f64>() / n as f64;
    let rmse = (pairs.iter().map(|(a, b)| (a - b).powi(2)).sum::<f64>() / n as f64).sqrt();
    (bias, rmse, n)
}

/// Least-squares line `a + b x` through `(x, y)`; `None` with fewer than two distinct x.
pub fn linear_fit(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = points.len() as f64;
    if points.len() < 2 {
        return None;
    }
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if sxx <= 0.0 {
        return None;
    }
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let b = sxy / sxx;
    Some((my - b * mx, b))
}

/// How the series is continued before its first observed year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Before {
    /// The first observed value.
    First,
    /// The least-squares linear trend of the observed years, extrapolated.
    Trend,
}

/// Observed late-summer bare-ice albedo per outline and year (dimensionless).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceAlbedoSeries {
    /// Observed (year, albedo) per outline identifier (the identifiers of the band table).
    pub by_outline: BTreeMap<String, Vec<(i32, f64)>>,
    /// Series for outlines without their own (for example the mean of all glaciers).
    pub fallback: Vec<(i32, f64)>,
    pub before: Before,
    /// Lower and upper limit of any value, also of the extrapolated trend.
    pub limits: (f64, f64),
}

impl IceAlbedoSeries {
    /// Parses `glacier,year,albedo` rows (header first; other columns ignored). The rows of
    /// glacier `fallback_id` become the fallback series.
    pub fn parse(text: &str, fallback_id: &str, before: Before) -> Result<Self, String> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        let header: Vec<&str> = lines
            .next()
            .ok_or("empty ice albedo table")?
            .split(',')
            .map(str::trim)
            .collect();
        let col = |name: &str| {
            header
                .iter()
                .position(|h| *h == name)
                .ok_or(format!("ice albedo table lacks column {name}"))
        };
        let (g, y, a) = (col("glacier")?, col("year")?, col("albedo")?);
        let mut by_outline: BTreeMap<String, Vec<(i32, f64)>> = BTreeMap::new();
        for line in lines {
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            let get = |i: usize| f.get(i).copied().ok_or(format!("short row {line:?}"));
            let albedo: f64 = get(a)?
                .parse()
                .map_err(|_| format!("bad albedo in {line:?}"))?;
            if !albedo.is_finite() {
                continue;
            }
            let year: i32 = get(y)?
                .parse()
                .map_err(|_| format!("bad year in {line:?}"))?;
            by_outline
                .entry(get(g)?.to_string())
                .or_default()
                .push((year, albedo));
        }
        for v in by_outline.values_mut() {
            v.sort_by_key(|p| p.0);
        }
        let fallback = by_outline.remove(fallback_id).unwrap_or_default();
        if fallback.is_empty() && by_outline.is_empty() {
            return Err("ice albedo table has no values".into());
        }
        Ok(Self {
            by_outline,
            fallback,
            before: Before::First,
            limits: (0.05, 0.6),
        }
        .with_before(before))
    }

    fn with_before(mut self, before: Before) -> Self {
        self.before = before;
        self
    }

    /// Albedo of outline `id` in calendar year `year` (the melt season of that year).
    pub fn value(&self, id: &str, year: i32) -> Option<f64> {
        let s = match self.by_outline.get(id) {
            Some(s) if !s.is_empty() => s,
            _ if !self.fallback.is_empty() => &self.fallback,
            _ => return None,
        };
        let (lo, hi) = self.limits;
        let (first, last) = (s[0], s[s.len() - 1]);
        let v = if year < first.0 {
            match self.before {
                Before::First => first.1,
                Before::Trend => {
                    let pts: Vec<(f64, f64)> = s.iter().map(|&(y, a)| (y as f64, a)).collect();
                    linear_fit(&pts).map_or(first.1, |(a, b)| a + b * year as f64)
                }
            }
        } else if year >= last.0 {
            last.1
        } else {
            let k = s.partition_point(|p| p.0 <= year);
            let (p0, p1) = (s[k - 1], s[k]);
            if p0.0 == year {
                p0.1
            } else {
                p0.1 + (p1.1 - p0.1) * (year - p0.0) as f64 / (p1.0 - p0.0) as f64
            }
        };
        Some(v.clamp(lo, hi))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liang_coefficients_reproduce_the_published_formula() {
        // Liang (2001): 0.356 b1 + 0.130 b3 + 0.373 b4 + 0.085 b5 + 0.072 b7 - 0.0018.
        let b = Bands {
            blue: 0.5,
            green: 0.45,
            red: 0.4,
            nir: 0.3,
            swir1: 0.05,
            swir2: 0.04,
        };
        let expected =
            0.356 * 0.5 + 0.130 * 0.4 + 0.373 * 0.3 + 0.085 * 0.05 + 0.072 * 0.04 - 0.0018;
        assert!((broadband_albedo(Sensor::Tm, &b) - expected).abs() < 1e-12);
        assert_eq!(Sensor::from_platform("landsat-8"), Some(Sensor::Oli));
        assert_eq!(Sensor::from_platform("Sentinel-2B"), Some(Sensor::Msi));
        // The weights of both formulas sum to about one: a flat spectrum of reflectance r gives
        // an albedo close to r.
        for s in [Sensor::Tm, Sensor::Msi] {
            let flat = Bands {
                blue: 0.6,
                green: 0.6,
                red: 0.6,
                nir: 0.6,
                swir1: 0.6,
                swir2: 0.6,
            };
            assert!((broadband_albedo(s, &flat) - 0.6).abs() < 0.04, "{s:?}");
        }
    }

    #[test]
    fn incidence_and_irradiance_on_flat_and_sloping_ground() {
        let sun = Sun {
            elevation_deg: 50.0,
            azimuth_deg: 150.0,
        };
        // Flat ground: incidence equals the zenith angle and the ratio is 1.
        let ci = cos_incidence(0.0, 0.0, &sun);
        assert!((ci - 40f64.to_radians().cos()).abs() < 1e-12);
        assert!((irradiance_ratio(ci, 0.0, &sun, 0.15) - 1.0).abs() < 1e-12);
        // A 40 degree slope facing the sun is normal to the beam: cos i = 1.
        let facing = cos_incidence(40f64.to_radians(), 150f64.to_radians(), &sun);
        assert!((facing - 1.0).abs() < 1e-12);
        // Facing away receives less than the flat ground.
        let away = cos_incidence(30f64.to_radians(), 330f64.to_radians(), &sun);
        assert!(irradiance_ratio(away, 30f64.to_radians(), &sun, 0.15) < 1.0);
    }

    fn ramp(rows: usize, cols: usize, f: impl Fn(usize, usize) -> f64) -> Grid<f64> {
        let mut data = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            for c in 0..cols {
                data.push(f(r, c));
            }
        }
        Grid::new(rows, cols, data)
    }

    #[test]
    fn horn_slope_and_aspect_of_a_plane() {
        // Elevation rises to the north by 1 m per 10 m: slope atan(0.1), facing south (pi).
        let dem = ramp(5, 5, |r, _| 100.0 - r as f64);
        let (s, a) = slope_aspect(&dem, 10.0, dem.index(2, 2)).unwrap();
        assert!((s - 0.1f64.atan()).abs() < 1e-12);
        assert!((a - std::f64::consts::PI).abs() < 1e-12);
        // Rising to the west: faces east (pi / 2).
        let dem = ramp(5, 5, |_, c| 100.0 - c as f64);
        let (_, a) = slope_aspect(&dem, 10.0, dem.index(2, 2)).unwrap();
        assert!((a - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!(slope_aspect(&dem, 10.0, 0).is_none());
    }

    #[test]
    fn a_ridge_casts_a_shadow_towards_the_north() {
        // A 300 m wall three cells south of the cell, sun in the south at 30 degrees.
        let dem = ramp(20, 5, |r, _| if r == 13 { 300.0 } else { 0.0 });
        let sun = Sun {
            elevation_deg: 30.0,
            azimuth_deg: 180.0,
        };
        assert!(in_cast_shadow(&dem, 25.0, dem.index(10, 2), &sun, 2000.0));
        // Far enough north the ray clears the wall: 300 m / tan 30 = 520 m = 21 cells.
        let dem = ramp(40, 5, |r, _| if r == 35 { 300.0 } else { 0.0 });
        assert!(!in_cast_shadow(&dem, 25.0, dem.index(5, 2), &sun, 2000.0));
        // Sun from the north: no shadow from the southern wall.
        let north = Sun {
            elevation_deg: 30.0,
            azimuth_deg: 0.0,
        };
        let dem = ramp(20, 5, |r, _| if r == 13 { 300.0 } else { 0.0 });
        assert!(!in_cast_shadow(
            &dem,
            25.0,
            dem.index(10, 2),
            &north,
            2000.0
        ));
    }

    #[test]
    fn snowline_separates_snow_above_from_ice_below() {
        let mut cells: Vec<(f64, bool)> = (0..100)
            .map(|k| {
                let z = 2500.0 + 10.0 * k as f64;
                (z, z > 3000.0)
            })
            .collect();
        // Two misclassified cells do not move the line.
        cells[10].1 = true;
        cells[90].1 = false;
        match snowline(&mut cells, 0.02).unwrap() {
            Snowline::At(z) => assert!((z - 3005.0).abs() < 1e-9, "{z}"),
            other => panic!("{other:?}"),
        }
        let mut all_snow: Vec<(f64, bool)> = (0..50).map(|k| (3000.0 + k as f64, true)).collect();
        assert_eq!(snowline(&mut all_snow, 0.02), Some(Snowline::Below(3000.0)));
        let mut all_ice: Vec<(f64, bool)> = (0..50).map(|k| (3000.0 + k as f64, false)).collect();
        assert_eq!(snowline(&mut all_ice, 0.02), Some(Snowline::Above(3049.0)));
        assert_eq!(snowline(&mut [], 0.02), None);
    }

    #[test]
    fn classification_by_threshold() {
        let t = Thresholds {
            snow_albedo: 0.45,
            ndsi_min: 0.4,
        };
        assert_eq!(classify(0.7, 0.9, &t), Surface::Snow);
        assert_eq!(classify(0.3, 0.7, &t), Surface::Ice);
        assert_eq!(classify(0.15, 0.1, &t), Surface::Other);
        assert_eq!(classify(0.15, f64::NAN, &t), Surface::Other);
    }

    #[test]
    fn ice_albedo_series_interpolates_and_extrapolates() {
        let text = "glacier,year,albedo,scenes\n1,1990,0.40,2\n1,1994,0.32,1\n1,2000,0.30,3\nall,1990,0.35,5\nall,2000,0.25,5\n";
        let s = IceAlbedoSeries::parse(text, "all", Before::First).unwrap();
        assert_eq!(s.value("1", 1990), Some(0.40));
        assert!((s.value("1", 1992).unwrap() - 0.36).abs() < 1e-12);
        assert_eq!(s.value("1", 1970), Some(0.40));
        assert_eq!(s.value("1", 2030), Some(0.30));
        // Unknown outline: the fallback series.
        assert!((s.value("9", 1995).unwrap() - 0.30).abs() < 1e-12);
        // Trend before the first year: the fitted line, limited.
        let s = IceAlbedoSeries::parse(text, "all", Before::Trend).unwrap();
        let (a, b) = linear_fit(&[(1990.0, 0.40), (1994.0, 0.32), (2000.0, 0.30)]).unwrap();
        assert!((s.value("1", 1980).unwrap() - (a + b * 1980.0)).abs() < 1e-12);
        assert_eq!(s.value("1", 1700), Some(0.6));
    }

    #[test]
    fn bias_and_rmse() {
        let (b, r, n) = bias_rmse(&[(0.5, 0.4), (0.3, 0.4)]);
        assert!(b.abs() < 1e-12 && (r - 0.1).abs() < 1e-12 && n == 2);
    }
}
