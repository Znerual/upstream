//! Glaciers inside the basin model: per-unit glacier state, daily forcing, year-end update and
//! the construction of glacier bands from gridded data.
//!
//! The physics (ice melt, snow on the ice, mass balance, geometry change) lives in
//! [`crate::glacier`]; this module only wires it to the units of a [`crate::basin::Basin`]
//! (see `docs/modules/snow-glacier.md`, integration steps 6 to 8).
//!
//! # Coupling
//!
//! - Every unit has at most one [`Glacier`] (all outlines inside the unit merged; bands of
//!   different glaciers at the same elevation stay separate bands). The unit's land column
//!   covers the non-glacier share `1 - glacier area / unit area`.
//! - Glacier runoff (snow melt, rain through the pack, ice melt) skips soil, karst and aquifer
//!   and enters the unit's reach on the same day.
//! - A year-end hook (see [`GlacierLayer::year_start_doy`]) converts surviving snow to ice,
//!   applies the retreat parameterisation and gives the area back to the land column.
//! - Forcing: with daily weather (ERA5-Land radiation, humidity, wind) the glacier runs the
//!   radiation-aware melt of [`GlacierParams`]; without weather, or with
//!   [`GlacierLayer::use_weather`] off, it runs the temperature-index set
//!   [`GlacierLayer::index_params`] (degree-day snow and ice melt).
//!
//! # Initial ice thickness
//!
//! [`volume_area_thickness`]: the ice volume of a glacier follows the volume-area scaling of
//! Bahr et al. (1997, J. Geophys. Res. 102(B9), 20355-20362), `V = 0.034 A^1.375`
//! (km3, km2), applied to the full outline area. It is distributed over the elevation bands
//! with a perfect-plastic shape, thickness proportional to the square root of the height above
//! the terminus (Nye 1952, J. Glaciol. 2(12), 82-93; Paterson 1994, The Physics of Glaciers,
//! section 11.5), floored at a tenth of the elevation range so the terminus keeps some ice.
//! This is a shippable default that needs only outlines and a DEM. Measured or modelled
//! thickness (for example Farinotti et al. 2019, CC BY-NC-SA, offline only) can replace it
//! through the optional thickness column of the band table.

use crate::climate::DailyWeather;
use crate::glacier::{self, Glacier, GlacierBand, GlacierFluxes, GlacierParams, YearBalance};
use crate::land::Forcing;
use crate::pet::pressure_from_elevation;
use crate::snow::{MeltModel, SnowInput};

/// Glaciers of a basin, one optional [`Glacier`] per unit.
#[derive(Clone, Debug)]
pub struct GlacierLayer {
    /// Parameters used with daily weather (radiation-aware ice melt, any snow melt model).
    pub params: GlacierParams,
    /// Temperature-index parameters used without weather (degree-day snow, ice melt
    /// `temp_factor (T - t_threshold)`).
    pub index_params: GlacierParams,
    /// Use the daily weather when it is given; off forces the temperature-index path.
    pub use_weather: bool,
    /// Glacier of every unit (`None`: no ice).
    pub glaciers: Vec<Option<Glacier>>,
    /// Latitude and mean elevation of every unit: the weather's reference elevation.
    pub latitude_deg: Vec<f64>,
    pub elevation_m: Vec<f64>,
    /// Day of the (365-day) calendar on which the hydrological year starts; the year-end
    /// update runs before the step of that day. 274 is 1 October. Set from the region
    /// configuration, not hard-coded in the model.
    pub year_start_doy: u32,
    /// Glacier area share of every unit (0 to 1); managed by the basin.
    pub(crate) share: Vec<f64>,
    /// Balance of every unit's glacier at the last year-end update (`None` without ice).
    pub last_year: Vec<Option<YearBalance>>,
    /// Identifier of every outline, indexed by [`GlacierBand::outline`] (empty when the bands
    /// are not split into outlines).
    pub outline_ids: Vec<String>,
    /// Observed bare-ice albedo per outline and year (optional; `None` keeps the ice albedo
    /// and degree-day factor of the parameters). Applied by [`GlacierLayer::set_year`].
    pub ice_albedo: Option<crate::glacier_albedo::IceAlbedoSeries>,
    /// Year the band albedos were last set for.
    albedo_year: Option<i32>,
    unit_area_km2: Vec<f64>,
}

/// Summary of one year-end update over all glaciers of the basin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlacierYearEnd {
    /// Area-weighted mean specific balance, mm w.e. over the glacier area before the update.
    pub specific_balance_mm: f64,
    pub area_before_km2: f64,
    pub area_after_km2: f64,
    /// Ice volume change, km3 of ice.
    pub volume_change_km3: f64,
    /// Balance per outline over all units that hold a part of it (identifier, balance, areas).
    pub by_outline: Vec<OutlineYear>,
}

/// Year-end figures of one outline, summed over the units it spans.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutlineYear {
    pub id: String,
    /// Specific balance, mm w.e. over the area before the update.
    pub specific_balance_mm: f64,
    pub area_before_km2: f64,
    pub area_after_km2: f64,
}

impl GlacierLayer {
    /// `unit_area_km2` is the area of each unit (the reach areas of the basin).
    pub fn new(
        params: GlacierParams,
        glaciers: Vec<Option<Glacier>>,
        latitude_deg: Vec<f64>,
        elevation_m: Vec<f64>,
        unit_area_km2: Vec<f64>,
    ) -> Self {
        let n = glaciers.len();
        assert!(
            latitude_deg.len() == n && elevation_m.len() == n && unit_area_km2.len() == n,
            "one glacier slot, latitude, elevation and area per unit"
        );
        let index_params = temperature_index_params(&params, 3.0, 0.0, 7.0);
        let mut layer = Self {
            params,
            index_params,
            use_weather: true,
            glaciers,
            latitude_deg,
            elevation_m,
            year_start_doy: 274,
            share: vec![0.0; n],
            last_year: vec![None; n],
            outline_ids: Vec::new(),
            ice_albedo: None,
            albedo_year: None,
            unit_area_km2,
        };
        layer.refresh_shares();
        layer
    }

    /// Recomputes the glacier area share of every unit; returns the old shares.
    pub(crate) fn refresh_shares(&mut self) -> Vec<f64> {
        let old = self.share.clone();
        for i in 0..self.share.len() {
            let area = self.glaciers[i].as_ref().map_or(0.0, Glacier::area_km2);
            self.share[i] = (area / self.unit_area_km2[i]).clamp(0.0, 1.0);
        }
        old
    }

    /// Sets the observed ice albedo of every band for calendar year `year` (the melt season of
    /// that year) from [`GlacierLayer::ice_albedo`]; does nothing without a series or when the
    /// year has not changed. Drivers call it with the date of the day before stepping.
    pub fn set_year(&mut self, year: i32) {
        let Some(series) = &self.ice_albedo else {
            return;
        };
        if self.albedo_year == Some(year) {
            return;
        }
        self.albedo_year = Some(year);
        for g in self.glaciers.iter_mut().flatten() {
            for b in &mut g.bands {
                let id = self
                    .outline_ids
                    .get(b.outline as usize)
                    .map_or_else(|| b.outline.to_string(), Clone::clone);
                b.ice_albedo = series.value(&id, year);
            }
        }
    }

    /// Snow albedo per outline: area-weighted albedo state of the snowpack over the bands with at
    /// least `min_swe_mm` of snow, and the share of the outline's area they cover. For checks of
    /// the albedo scheme against satellite snow albedo.
    pub fn snow_albedo_by_outline(&self, min_swe_mm: f64) -> Vec<(String, f64, f64)> {
        let mut acc: std::collections::BTreeMap<u32, (f64, f64, f64)> = Default::default();
        for g in self.glaciers.iter().flatten() {
            for b in g.bands.iter().filter(|b| b.area_km2 > 0.0) {
                let e = acc.entry(b.outline).or_default();
                e.2 += b.area_km2;
                if b.snow.swe >= min_swe_mm {
                    e.0 += b.area_km2 * b.snow.albedo;
                    e.1 += b.area_km2;
                }
            }
        }
        acc.into_iter()
            .map(|(k, (sum, snow, total))| {
                let id = self
                    .outline_ids
                    .get(k as usize)
                    .map_or_else(|| k.to_string(), Clone::clone);
                let albedo = if snow > 0.0 { sum / snow } else { f64::NAN };
                (id, albedo, snow / total)
            })
            .collect()
    }

    /// Glacier share of unit `i`, 0 to 1.
    pub fn share(&self, i: usize) -> f64 {
        self.share[i]
    }

    /// Total glacier area, km2.
    pub fn area_km2(&self) -> f64 {
        self.glaciers.iter().flatten().map(Glacier::area_km2).sum()
    }

    /// Total ice volume, km3 of ice.
    pub fn ice_volume_km3(&self) -> f64 {
        self.glaciers
            .iter()
            .flatten()
            .map(Glacier::ice_volume_km3)
            .sum()
    }

    /// Water in snow and ice net of this year's ice melt, km2 x mm w.e.
    pub fn water_storage_km2_mm(&self) -> f64 {
        self.glaciers
            .iter()
            .flatten()
            .map(Glacier::water_storage_km2_mm)
            .sum()
    }

    /// Mean snow water equivalent on the glacier of unit `i`, mm over the glacier area.
    pub fn mean_snow_mm(&self, i: usize) -> f64 {
        self.glaciers[i].as_ref().map_or(0.0, |g| {
            let a = g.area_km2();
            if a > 0.0 {
                g.bands
                    .iter()
                    .map(|b| b.area_km2 * b.snow.water())
                    .sum::<f64>()
                    / a
            } else {
                0.0
            }
        })
    }

    /// One day of the glacier of unit `i`; `None` without ice. `weather` is the unit's daily
    /// weather (if available), `forcing` the corrected-precipitation and temperature forcing
    /// of the unit (authoritative for both, as for the snow layer).
    pub fn step_unit(
        &mut self,
        i: usize,
        forcing: &Forcing,
        weather: Option<&DailyWeather>,
        day_of_year: u32,
    ) -> Option<GlacierFluxes> {
        let reference = self.elevation_m[i];
        let radiation = self.use_weather && weather.is_some();
        let (params, input) = match (radiation, weather) {
            (true, Some(w)) => {
                let mut input = SnowInput::from_weather(
                    w,
                    self.latitude_deg[i],
                    day_of_year,
                    reference,
                    1.0,
                    self.params.ice.albedo,
                );
                input.precipitation_mm = forcing.precipitation.max(0.0);
                input.temperature_c = forcing.temperature;
                (&self.params, input)
            }
            _ => (
                &self.index_params,
                SnowInput {
                    precipitation_mm: forcing.precipitation.max(0.0),
                    temperature_c: forcing.temperature,
                    shortwave_mj: 0.0,
                    clear_sky_mj: 0.0,
                    vapour_pressure_kpa: 0.6,
                    wind_ms: 2.0,
                    pressure_kpa: pressure_from_elevation(reference),
                    underlying_albedo: self.index_params.ice.albedo,
                },
            ),
        };
        let g = self.glaciers[i].as_mut()?;
        Some(g.step(params, &input, reference))
    }

    /// Closes the hydrological year for every glacier and refreshes the area shares.
    /// Returns the old shares (for the basin's land rescaling) and the summary.
    pub fn end_of_year(&mut self) -> (Vec<f64>, GlacierYearEnd) {
        let mut sum = GlacierYearEnd::default();
        let mut weighted = 0.0;
        let mut outlines: std::collections::BTreeMap<u32, (f64, f64, f64)> = Default::default();
        for (g, last) in self.glaciers.iter_mut().zip(&mut self.last_year) {
            let Some(g) = g else { continue };
            let b: YearBalance = g.end_of_year(&self.params);
            for (id, y) in &b.by_outline {
                let e = outlines.entry(*id).or_default();
                e.0 += y.specific_balance_mm * y.area_before_km2;
                e.1 += y.area_before_km2;
                e.2 += y.area_after_km2;
            }
            *last = Some(b.clone());
            weighted += b.specific_balance_mm * b.area_before_km2;
            sum.area_before_km2 += b.area_before_km2;
            sum.area_after_km2 += b.area_after_km2;
            sum.volume_change_km3 += b.volume_change_km3;
        }
        if sum.area_before_km2 > 0.0 {
            sum.specific_balance_mm = weighted / sum.area_before_km2;
        }
        sum.by_outline = outlines
            .into_iter()
            .filter(|(_, e)| e.1 > 0.0)
            .map(|(id, e)| OutlineYear {
                id: self
                    .outline_ids
                    .get(id as usize)
                    .cloned()
                    .unwrap_or_else(|| id.to_string()),
                specific_balance_mm: e.0 / e.1,
                area_before_km2: e.1,
                area_after_km2: e.2,
            })
            .collect();
        (self.refresh_shares(), sum)
    }
}

/// Temperature-index variant of `base`: snow melts by a degree-day factor, ice by
/// `ice_factor (T - t_melt)` without radiation. Rain/snow limits and the other settings of
/// `base` are kept.
pub fn temperature_index_params(
    base: &GlacierParams,
    snow_factor: f64,
    t_melt: f64,
    ice_factor: f64,
) -> GlacierParams {
    let mut p = base.clone();
    p.snow.melt = MeltModel::DegreeDay {
        factor: snow_factor,
        t_melt,
    };
    p.ice.temp_factor = ice_factor;
    p.ice.shortwave_factor = 0.0;
    p.ice.t_threshold = t_melt;
    p
}

/// Switches the surface type feedback on in both parameter sets of `layer`: snow-free firn
/// melts with the mean of the snow and ice degree-day factors (Huss and Hock 2015, section
/// 3.1.4), so relative to the ice factor `(f_snow + f_ice) / (2 f_ice)`. The radiation-aware
/// parameter set takes the same ratio, with the ice factor of the temperature-index set.
pub fn enable_firn(layer: &mut GlacierLayer, snow_factor: f64, ice_factor: f64) {
    let ratio = 0.5 * (1.0 + snow_factor / ice_factor);
    layer.params.ice.firn_melt_ratio = Some(ratio);
    layer.index_params.ice.firn_melt_ratio = Some(ratio);
}

/// One row of the glacier band table (one elevation band of one outline inside one unit).
#[derive(Clone, Debug, PartialEq)]
pub struct BandRow {
    pub unit: usize,
    /// Opaque identifier of the outline the band belongs to (bands of one outline share the
    /// ice volume of the volume-area scaling).
    pub glacier: String,
    /// Mean surface elevation of the band, m.
    pub elevation_m: f64,
    /// Band area inside the unit, km2.
    pub area_km2: f64,
    /// Area of the whole outline, km2 (also the part outside the catchment).
    pub outline_area_km2: f64,
    /// Measured or modelled mean ice thickness, m; `None` uses the volume-area default.
    pub thickness_m: Option<f64>,
}

/// Mean ice thickness per band from volume-area scaling for one outline.
///
/// `bands` are (elevation m, area km2) inside the catchment; `outline_area_km2` is the whole
/// outline. The volume `V = 0.034 A^1.375` of the whole outline gives the mean thickness
/// `V / A`; the shape follows a perfect-plastic profile (thickness proportional to the square
/// root of the height above the terminus plus a floor of a tenth of the elevation range) and is
/// scaled so that the bands' mean thickness equals the whole outline's mean.
pub fn volume_area_thickness(bands: &[(f64, f64)], outline_area_km2: f64) -> Vec<f64> {
    let area: f64 = bands.iter().map(|b| b.1).sum();
    if area <= 0.0 || outline_area_km2 <= 0.0 {
        return vec![0.0; bands.len()];
    }
    let mean_thickness_m = glacier::bahr_volume_km3(outline_area_km2) / outline_area_km2 * 1000.0;
    let zmin = bands.iter().map(|b| b.0).fold(f64::INFINITY, f64::min);
    let zmax = bands.iter().map(|b| b.0).fold(f64::NEG_INFINITY, f64::max);
    let range = (zmax - zmin).max(1.0);
    let shape: Vec<f64> = bands
        .iter()
        .map(|b| ((b.0 - zmin) / range + 0.1).sqrt())
        .collect();
    let mean_shape = shape.iter().zip(bands).map(|(s, b)| s * b.1).sum::<f64>() / area;
    shape
        .iter()
        .map(|s| mean_thickness_m * s / mean_shape)
        .collect()
}

/// Outline identifiers of a band table in the order of [`GlacierBand::outline`] (sorted).
pub fn outline_ids(rows: &[BandRow]) -> Vec<String> {
    let mut ids: Vec<String> = rows.iter().map(|r| r.glacier.clone()).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Builds the per-unit glaciers from a band table. Thickness is taken from the row when given,
/// else from [`volume_area_thickness`] over all rows of the same outline.
pub fn glaciers_from_rows(rows: &[BandRow], n_units: usize) -> Vec<Option<Glacier>> {
    let ids = outline_ids(rows);
    let mut by_outline: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
    for (k, r) in rows.iter().enumerate() {
        by_outline.entry(r.glacier.as_str()).or_default().push(k);
    }
    let mut thickness = vec![0.0; rows.len()];
    for idx in by_outline.values() {
        let bands: Vec<(f64, f64)> = idx
            .iter()
            .map(|&k| (rows[k].elevation_m, rows[k].area_km2))
            .collect();
        let default = volume_area_thickness(&bands, rows[idx[0]].outline_area_km2);
        for (&k, d) in idx.iter().zip(default) {
            thickness[k] = rows[k].thickness_m.unwrap_or(d);
        }
    }
    let mut bands: Vec<Vec<GlacierBand>> = vec![Vec::new(); n_units];
    for (r, &h) in rows.iter().zip(&thickness) {
        if r.unit < n_units && r.area_km2 > 0.0 && h > 0.0 {
            let outline = ids.iter().position(|id| *id == r.glacier).unwrap_or(0) as u32;
            bands[r.unit].push(
                GlacierBand::new(r.elevation_m, r.area_km2, h)
                    .with_outline(outline, r.outline_area_km2),
            );
        }
    }
    bands
        .into_iter()
        .map(|b| (!b.is_empty()).then(|| Glacier::new(b)))
        .collect()
}

/// Glacierised cells aggregated to (unit, outline, elevation band): one entry per combination.
#[derive(Clone, Debug, PartialEq)]
pub struct CellBand {
    pub unit: usize,
    /// Index of the outline in the glacier raster (1-based; 0 means no glacier).
    pub glacier: u32,
    /// Mean elevation of the cells in the band, m.
    pub elevation_m: f64,
    pub area_km2: f64,
}

/// Intersects a glacier raster with the unit labels and cuts every (unit, outline) into
/// elevation bands of `band_m` metres from the terrain model.
///
/// All rasters share one grid. `label[k]` is the unit of cell `k` (`usize::MAX` outside the
/// catchment), `glacier[k]` the outline index (0 for none), `elevation[k]` the surface
/// elevation in m (NaN skipped), `cell_area_km2` the area of one cell. Returns the bands sorted
/// by unit, outline and elevation.
pub fn aggregate_cells(
    label: &[usize],
    glacier: &[u32],
    elevation: &[f64],
    cell_area_km2: f64,
    band_m: f64,
) -> Vec<CellBand> {
    assert!(label.len() == glacier.len() && label.len() == elevation.len());
    let mut acc: std::collections::BTreeMap<(usize, u32, i64), (f64, usize)> = Default::default();
    for ((&u, &g), &z) in label.iter().zip(glacier).zip(elevation) {
        if g == 0 || u == usize::MAX || !z.is_finite() {
            continue;
        }
        let e = acc
            .entry((u, g, (z / band_m).floor() as i64))
            .or_insert((0.0, 0));
        e.0 += z;
        e.1 += 1;
    }
    acc.into_iter()
        .map(|((unit, glacier, _), (sum, n))| CellBand {
            unit,
            glacier,
            elevation_m: sum / n as f64,
            area_km2: n as f64 * cell_area_km2,
        })
        .collect()
}

/// Parses a band table with the header
/// `unit,glacier,elevation_m,area_km2,outline_area_km2[,thickness_m]`.
pub fn parse_band_rows(text: &str) -> Result<Vec<BandRow>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<&str> = lines
        .next()
        .ok_or("empty glacier band table")?
        .split(',')
        .collect();
    let col = |name: &str| header.iter().position(|h| h.trim() == name);
    let need = |name: &str| col(name).ok_or(format!("glacier band table lacks column {name}"));
    let (cu, cg, ce, ca, co) = (
        need("unit")?,
        need("glacier")?,
        need("elevation_m")?,
        need("area_km2")?,
        need("outline_area_km2")?,
    );
    let ct = col("thickness_m");
    lines
        .map(|line| {
            let f: Vec<&str> = line.split(',').collect();
            let num = |k: usize| {
                f.get(k)
                    .ok_or(format!("short row {line:?}"))?
                    .trim()
                    .parse::<f64>()
                    .map_err(|e| format!("{line:?}: {e}"))
            };
            Ok(BandRow {
                unit: num(cu)? as usize,
                glacier: f[cg].trim().to_string(),
                elevation_m: num(ce)?,
                area_km2: num(ca)?,
                outline_area_km2: num(co)?,
                thickness_m: match ct.and_then(|k| f.get(k)) {
                    Some(t) if !t.trim().is_empty() => Some(
                        t.trim()
                            .parse::<f64>()
                            .map_err(|e| format!("{line:?}: {e}"))?,
                    ),
                    _ => None,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thickness_reproduces_the_bahr_volume() {
        // Whole outline inside the catchment: the band volumes sum to V = 0.034 A^1.375.
        let bands: Vec<(f64, f64)> = (0..10)
            .map(|i| (2800.0 + 50.0 * i as f64, 0.3 + 0.05 * i as f64))
            .collect();
        let area: f64 = bands.iter().map(|b| b.1).sum();
        let h = volume_area_thickness(&bands, area);
        let volume: f64 = bands.iter().zip(&h).map(|(b, h)| b.1 * h / 1000.0).sum();
        let reference = 0.034 * area.powf(1.375);
        assert!((volume - reference).abs() < 1e-9 * reference);
        // Thinnest at the terminus, thicker up-glacier.
        assert!(h[0] < h[9] && h.iter().all(|&x| x > 0.0));
    }

    #[test]
    fn published_reference_hintereisferner_like_size() {
        // Bahr et al. 1997: a 10 km2 glacier holds 0.81 km3, mean thickness 81 m.
        let h = volume_area_thickness(&[(3000.0, 10.0)], 10.0);
        assert!((h[0] - 81.0).abs() < 1.5, "{h:?}");
    }

    #[test]
    fn partly_outside_outline_keeps_the_mean_thickness_of_the_whole() {
        let h = volume_area_thickness(&[(3000.0, 2.0)], 8.0);
        let mean = glacier::bahr_volume_km3(8.0) / 8.0 * 1000.0;
        assert!((h[0] - mean).abs() < 1e-9);
    }

    #[test]
    fn cells_aggregate_into_bands_per_unit_and_outline() {
        // Six cells: two outlines, two units, one cell outside the catchment, one without DEM.
        let label = [0, 0, 0, 1, usize::MAX, 1, 0];
        let glacier = [1, 1, 1, 2, 2, 2, 0];
        let elevation = [3010.0, 3020.0, 3070.0, 2900.0, 2900.0, f64::NAN, 3000.0];
        let bands = aggregate_cells(&label, &glacier, &elevation, 0.000625, 50.0);
        assert_eq!(bands.len(), 3);
        assert_eq!((bands[0].unit, bands[0].glacier), (0, 1));
        assert!((bands[0].elevation_m - 3015.0).abs() < 1e-12);
        assert!((bands[0].area_km2 - 0.00125).abs() < 1e-15);
        assert!((bands[1].elevation_m - 3070.0).abs() < 1e-12);
        assert_eq!((bands[2].unit, bands[2].glacier), (1, 2));
        let total: f64 = bands.iter().map(|b| b.area_km2).sum();
        assert!((total - 4.0 * 0.000625).abs() < 1e-15);
    }

    #[test]
    fn rows_make_one_glacier_per_unit_and_respect_given_thickness() {
        let text = "unit,glacier,elevation_m,area_km2,outline_area_km2,thickness_m\n\
                    0,a,3000,1.0,3.0,\n0,a,3100,2.0,3.0,\n1,b,2900,0.5,0.5,40\n";
        let rows = parse_band_rows(text).unwrap();
        let g = glaciers_from_rows(&rows, 3);
        assert!(g[2].is_none());
        assert_eq!(g[0].as_ref().unwrap().bands.len(), 2);
        assert!((g[1].as_ref().unwrap().bands[0].ice_thickness_m - 40.0).abs() < 1e-12);
        let v = g[0].as_ref().unwrap().ice_volume_km3();
        assert!((v - 0.034 * 3f64.powf(1.375)).abs() < 1e-9);
    }

    #[test]
    fn outlines_of_one_unit_keep_their_own_balance_and_name() {
        let text = "unit,glacier,elevation_m,area_km2,outline_area_km2\n\
                    0,2133,3000,1.0,2.0\n0,2133,3100,1.0,2.0\n0,2125,2900,0.5,0.5\n";
        let rows = parse_band_rows(text).unwrap();
        assert_eq!(outline_ids(&rows), ["2125", "2133"]);
        let mut layer = GlacierLayer::new(
            GlacierParams::default(),
            glaciers_from_rows(&rows, 1),
            vec![47.0],
            vec![2800.0],
            vec![10.0],
        );
        layer.outline_ids = outline_ids(&rows);
        // Melt 300 mm of ice in the 2133 bands and none in the 2125 band.
        for b in &mut layer.glaciers[0].as_mut().unwrap().bands {
            if b.elevation_m > 2950.0 {
                b.ice_melt_year_mm = 300.0;
            }
        }
        let (_, year) = layer.end_of_year();
        let by: std::collections::BTreeMap<_, _> = year
            .by_outline
            .iter()
            .map(|o| (o.id.as_str(), o.specific_balance_mm))
            .collect();
        assert!(
            (by["2133"] + 300.0).abs() < 1e-9 && by["2125"].abs() < 1e-9,
            "{by:?}"
        );
        let mean = (-300.0 * 2.0) / 2.5;
        assert!((year.specific_balance_mm - mean).abs() < 1e-9);
    }

    // --- coupling tests -------------------------------------------------------------------

    use crate::basin::{Basin, BasinParams};
    use crate::glacier::{DeltaHClass, Retreat};
    use crate::land::{Params, State};
    use crate::river::Reach;
    use crate::snow::SnowParams;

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

    fn glacier_bands(scale: f64) -> Vec<Option<Glacier>> {
        let band = |z: f64, a: f64, h: f64| GlacierBand::new(z, a * scale, h);
        vec![
            Some(Glacier::new(vec![
                band(2700.0, 1.0, 30.0),
                band(2900.0, 1.2, 60.0),
                band(3100.0, 0.8, 50.0),
            ])),
            Some(Glacier::new(vec![
                band(2800.0, 0.6, 25.0),
                band(3000.0, 0.4, 35.0),
            ])),
            None,
        ]
    }

    fn layer(retreat: Retreat, scale: f64, radiation: bool) -> GlacierLayer {
        let params = GlacierParams {
            retreat,
            snow: SnowParams::default(),
            precipitation_gradient: 0.0002,
            ..GlacierParams::default()
        };
        let mut l = GlacierLayer::new(
            params,
            glacier_bands(scale),
            vec![47.0; 3],
            vec![2300.0, 2200.0, 1500.0],
            vec![12.0, 8.0, 5.0],
        );
        l.use_weather = radiation;
        l
    }

    fn day_inputs(day: usize, u: usize, warming: f64) -> (Forcing, DailyWeather) {
        let phase = day as f64 / 365.0 * std::f64::consts::TAU;
        let t = -2.0 - 9.0 * phase.cos() + warming - 0.5 * u as f64;
        let precip = if (day * 7 + u * 3) % 5 < 2 { 9.0 } else { 0.0 };
        let sun = 14.0 - 11.0 * phase.cos();
        (
            Forcing {
                precipitation: precip,
                temperature: t,
                pet: (0.2 * t).max(0.0),
            },
            DailyWeather {
                precipitation_mm: precip,
                t_min_c: t - 4.0,
                t_max_c: t + 4.0,
                vapour_pressure_kpa: 0.45,
                solar_radiation_mj: sun,
                wind_2m_ms: 2.0,
                pressure_kpa: 80.0,
            },
        )
    }

    fn basin(layer: GlacierLayer) -> Basin {
        Basin::new(
            reaches(),
            BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State {
                soil: 60.0,
                ..State::default()
            },
        )
        .with_glaciers(layer)
    }

    /// Runs `years` years; returns the balance error in mm and the basin for inspection.
    fn run_balance(mut b: Basin, years: usize, warming: f64, radiation: bool) -> (f64, Basin) {
        let start = b.storage_mm();
        let (mut p, mut et, mut q) = (0.0, 0.0, 0.0);
        for day in 0..years * 365 {
            let (f, w): (Vec<_>, Vec<_>) = (0..3).map(|u| day_inputs(day, u, warming)).unzip();
            let d = if radiation {
                b.step_weather(&f, Some(&w))
            } else {
                b.step(&f)
            };
            p += d.precipitation;
            et += d.evapotranspiration;
            q += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
        }
        (start + p - et - q - b.storage_mm(), b)
    }

    #[test]
    fn basin_water_balance_closes_with_glaciers_including_ice_and_retreat() {
        for radiation in [true, false] {
            for retreat in [
                Retreat::DeltaH(DeltaHClass::Small),
                Retreat::VolumeArea { gamma: 1.375 },
            ] {
                // Strong warming: bands melt out and the area share changes every year.
                let (error, b) =
                    run_balance(basin(layer(retreat, 1.0, radiation)), 25, 6.0, radiation);
                assert!(
                    error.abs() < 1e-6,
                    "{retreat:?} radiation {radiation}: {error} mm"
                );
                let g = b.glaciers.as_ref().unwrap();
                assert!(
                    g.area_km2() < 4.0 - 1.0,
                    "glaciers must retreat, area {}",
                    g.area_km2()
                );
            }
        }
    }

    /// Observed ice albedo off (no series) and a series equal to the reference albedo give
    /// bit-identical runs in both melt models; darker observed ice melts more and the basin water
    /// balance still closes.
    #[test]
    fn observed_ice_albedo_off_is_bit_identical_and_dark_ice_melts_more() {
        use crate::glacier_albedo::{Before, IceAlbedoSeries};
        let series = |a: f64| {
            IceAlbedoSeries::parse(
                &format!("glacier,year,albedo\nall,1990,{a}\nall,1995,{a}\n"),
                "all",
                Before::First,
            )
            .unwrap()
        };
        let run = |albedo: Option<f64>, radiation: bool| {
            let mut l = layer(Retreat::DeltaH(DeltaHClass::Small), 1.0, radiation);
            l.ice_albedo = albedo.map(series);
            let mut b = basin(l);
            let start = b.storage_mm();
            let (mut p, mut et, mut q) = (0.0, 0.0, 0.0);
            let mut outflow = Vec::new();
            let mut ice_melt = 0.0;
            for day in 0..6 * 365 {
                b.glaciers
                    .as_mut()
                    .unwrap()
                    .set_year(1988 + (day / 365) as i32);
                let (f, w): (Vec<_>, Vec<_>) = (0..3).map(|u| day_inputs(day, u, 3.0)).unzip();
                let d = if radiation {
                    b.step_weather(&f, Some(&w))
                } else {
                    b.step(&f)
                };
                p += d.precipitation;
                et += d.evapotranspiration;
                q += d.outflow[2] * 86_400.0 / (25.0 * 1000.0);
                ice_melt += d.glacier_melt;
                outflow.push(d.outflow[2]);
            }
            (outflow, ice_melt, start + p - et - q - b.storage_mm())
        };
        for radiation in [true, false] {
            let (off, melt_off, _) = run(None, radiation);
            let (same, _, _) = run(Some(0.34), radiation);
            assert!(off == same, "radiation {radiation}: not bit-identical");
            let (_, melt_dark, error) = run(Some(0.2), radiation);
            assert!(melt_dark > melt_off * 1.05, "{melt_dark} vs {melt_off}");
            assert!(error.abs() < 1e-6, "balance error {error} mm");
        }
    }

    #[test]
    fn year_end_runs_once_a_year_on_the_configured_day() {
        let mut l = layer(Retreat::DeltaH(DeltaHClass::Medium), 1.0, true);
        l.year_start_doy = 100;
        let mut b = basin(l);
        let mut days = Vec::new();
        for day in 0..3 * 365 {
            let (f, w): (Vec<_>, Vec<_>) = (0..3).map(|u| day_inputs(day, u, 0.0)).unzip();
            if b.step_weather(&f, Some(&w)).glacier_year_end.is_some() {
                days.push(day);
            }
        }
        // The basin clock starts at day 1, so doy 100 is the 100th day (index 99).
        assert_eq!(days, vec![99, 99 + 365, 99 + 730]);
    }

    #[test]
    fn glacier_area_leaves_the_land_column_and_returns_when_ice_retreats() {
        let mut b = basin(layer(Retreat::DeltaH(DeltaHClass::Small), 1.0, true));
        let g = b.glaciers.as_ref().unwrap();
        assert!((g.share(0) - 3.0 / 12.0).abs() < 1e-12);
        assert!((g.share(1) - 1.0 / 8.0).abs() < 1e-12);
        assert_eq!(g.share(2), 0.0);
        let before = b.storage_mm();
        for day in 0..10 * 365 {
            let (f, w): (Vec<_>, Vec<_>) = (0..3).map(|u| day_inputs(day, u, 8.0)).unzip();
            b.step_weather(&f, Some(&w));
        }
        let g = b.glaciers.as_ref().unwrap();
        assert!(g.share(0) < 3.0 / 12.0, "share {}", g.share(0));
        assert!(b.storage_mm() < before + 1000.0);
    }

    #[test]
    fn temperature_index_ice_melt_equals_factor_times_temperature() {
        // Reference: degree-day ice melt M = DDF * T on bare ice. One unit, one band at the
        // unit's reference elevation, no precipitation, T = 5 C: 7 mm/K/day gives 35 mm/day.
        let mut l = GlacierLayer::new(
            GlacierParams::default(),
            vec![Some(Glacier::new(vec![GlacierBand::new(
                2000.0, 2.0, 100.0,
            )]))],
            vec![47.0],
            vec![2000.0],
            vec![10.0],
        );
        l.index_params.snow.t_rain = 2.0;
        let f = Forcing {
            precipitation: 0.0,
            temperature: 5.0,
            pet: 1.0,
        };
        let gf = l.step_unit(0, &f, None, 200).unwrap();
        assert!((gf.ice_melt - 7.0 * 5.0).abs() < 1e-9, "{}", gf.ice_melt);
        assert!((gf.runoff - 35.0).abs() < 1e-9);
        // Through the basin: 20 % of the unit is ice, so 7 mm over the unit.
        let mut b = Basin::new(
            vec![Reach {
                downstream: None,
                area_km2: 10.0,
                length_km: 3.0,
            }],
            BasinParams {
                land: Params::default(),
                velocity_ms: 0.8,
            },
            State::default(),
        )
        .with_glaciers(l);
        let d = b.step(&[f]);
        assert!((d.glacier_melt - 7.0).abs() < 1e-9, "{}", d.glacier_melt);
        assert!((d.glacier_area_km2 - 2.0).abs() < 1e-12);
    }

    #[test]
    fn glaciers_raise_late_summer_flow_in_a_warm_year() {
        let run = |with: bool| {
            let mut b = Basin::new(
                reaches(),
                BasinParams {
                    land: Params::default(),
                    velocity_ms: 0.8,
                },
                State {
                    soil: 60.0,
                    ..State::default()
                },
            );
            if with {
                b = b.with_glaciers(layer(Retreat::DeltaH(DeltaHClass::Medium), 1.0, true));
            }
            let mut summer = 0.0;
            for day in 0..3 * 365 {
                let (f, w): (Vec<_>, Vec<_>) = (0..3).map(|u| day_inputs(day, u, 3.0)).unzip();
                let d = b.step_weather(&f, Some(&w));
                if day >= 730 && (210..273).contains(&(day % 365)) {
                    summer += d.outflow[2];
                }
            }
            summer
        };
        // The glacier covers 4 km2 of 25 km2 in the glacierised units; its melt adds flow
        // that the ice-free land does not have, although the land share is smaller.
        let (with, without) = (run(true), run(false));
        assert!(with > without, "with {with}, without {without}");
    }
}
