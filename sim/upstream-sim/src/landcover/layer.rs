//! Land-cover layer of a basin: class shares per unit, one column per class tile, and the
//! land-use change operation of the game.
//!
//! Approach: sub-grid tiles. Every unit runs one column (snow, soil, upper and lower
//! response zone) per land-cover class and weights the fluxes by the class share, instead of
//! running one column with area-weighted parameters. Justification: the soil store and
//! runoff response are strongly nonlinear in soil wetness (`recharge = input * wetness^beta`),
//! interception and the crop coefficient act before the soil, and impervious runoff bypasses
//! it; a column with averaged parameters would average these nonlinear terms and could not
//! tell a forest from a field with the same mean. Tiles share the unit's forcing, aquifer
//! cell, karst system and river reach (no lateral flow between tiles); the cost is one
//! column per class (a handful), and the unit's own state, [`LandCover::aggregate`], is the
//! share-weighted mean, so storage accounting and every consumer of the unit columns are
//! unchanged.
//!
//! Level and pattern: the calibrated land parameters (field capacity, degree-day factor)
//! describe the basin's reference mix of classes. A class scales the soil store by its
//! rooting depth and the melt factor by its melt scale, each relative to the reference
//! mix, so calibration moves the level while the table keeps the pattern between classes.
//! Two further levels are calibrated: `kc_scale` and `interception_scale`.

use super::params::{ClassParams, ClassTable};
use super::tile::{self, ExternalSnow, TileDay};
use crate::land::{self, Fluxes, Forcing, State};

/// Calibrated levels of the land-cover layer, with bounds for the optimiser.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LandCoverParams {
    /// Multiplier on every class's crop coefficient.
    pub kc_scale: f64,
    /// Multiplier on every class's canopy storage capacity.
    pub interception_scale: f64,
}

impl Default for LandCoverParams {
    fn default() -> Self {
        Self {
            kc_scale: 1.0,
            interception_scale: 1.0,
        }
    }
}

/// Names and calibration bounds of [`LandCoverParams`], in the order of `to_vec`.
pub const LANDCOVER_BOUNDS: [(&str, f64, f64); 2] = [
    ("landcover_kc_scale", 0.5, 1.5),
    ("landcover_interception_scale", 0.25, 3.0),
];

impl LandCoverParams {
    pub fn to_vec(&self) -> Vec<f64> {
        vec![self.kc_scale, self.interception_scale]
    }

    pub fn from_vec(v: &[f64]) -> Self {
        assert_eq!(
            v.len(),
            LANDCOVER_BOUNDS.len(),
            "wrong number of land-cover parameters"
        );
        Self {
            kc_scale: v[0],
            interception_scale: v[1],
        }
    }
}

/// Land-cover layer attached to a [`crate::basin::Basin`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LandCover {
    pub(crate) classes: Vec<ClassParams>,
    pub params: LandCoverParams,
    pub(crate) peak_doy: f64,
    pub(crate) co2_reference_ppm: f64,
    pub(crate) co2_slope_per_ppm: f64,
    /// Share of every unit covered by every land class; each row sums to 1.
    pub(crate) shares: Vec<Vec<f64>>,
    /// Tile state `[unit][class]`: snow over the tile, soil and response zones over its
    /// pervious share.
    pub(crate) tiles: Vec<Vec<State>>,
    /// Basin means over the reference mix.
    pub(crate) reference_root_m: f64,
    pub(crate) reference_melt_scale: f64,
    /// Unit properties for the CO2 factor.
    pub(crate) pressure_kpa: Vec<f64>,
    area_km2: Vec<f64>,
    /// Mean wind at 2 m used in the CO2 factor, m s-1.
    pub wind_2m_ms: f64,
    /// Atmospheric CO2 concentration, ppm.
    pub co2_ppm: f64,
    /// Evapotranspiration of every unit on the last step, mm over its land (interception included).
    pub(crate) last_et: Vec<f64>,
    /// Share of the impervious surface of every unit that drains to soakaways (storm-water
    /// lever, 0 to 1).
    pub(crate) disconnected: Vec<f64>,
    /// Runoff of the connected impervious surfaces of every unit on the last step, mm over its
    /// land (the inflow of a storm-water basin).
    pub(crate) last_sealed: Vec<f64>,
    /// Evapotranspiration of every tile on the last step, `[unit][class]`, mm over the tile.
    pub(crate) last_class_et: Vec<Vec<f64>>,
    /// Skip the tiles without area (their fluxes have weight zero and their stores do not count:
    /// a tile that grows from zero takes the stores of the area it receives, `change_shares`), except in
    /// the units of `step_all`. Off by default: then every tile is stepped, as before.
    pub skip_empty_tiles: bool,
    /// Units whose tiles are all stepped even with `skip_empty_tiles` (the evapotranspiration of every
    /// class is needed there, for example for the land-use change of the moisture feedback).
    pub step_all: Vec<bool>,
}

/// Normalises a share vector to sum 1 (equal shares if it is all zero).
fn normalised(v: &[f64]) -> Vec<f64> {
    let clean: Vec<f64> = v.iter().map(|x| x.max(0.0)).collect();
    let total: f64 = clean.iter().sum();
    if total > 0.0 {
        clean.iter().map(|x| x / total).collect()
    } else {
        vec![1.0 / v.len() as f64; v.len()]
    }
}

impl LandCover {
    /// Creates the layer. `shares[unit][land class]` are the initial shares (normalised
    /// here); `reference_shares` define the mix that the calibrated land parameters refer to;
    /// `area_km2` and `elevation_m` are per unit.
    pub fn new(
        table: &ClassTable,
        params: LandCoverParams,
        shares: &[Vec<f64>],
        reference_shares: &[Vec<f64>],
        area_km2: &[f64],
        elevation_m: &[f64],
        initial: &State,
    ) -> Self {
        let classes: Vec<ClassParams> = table.land_classes().into_iter().cloned().collect();
        let n = classes.len();
        assert!(n > 0, "no land classes");
        assert_eq!(shares.len(), area_km2.len(), "one share row per unit");
        assert_eq!(shares.len(), elevation_m.len(), "one elevation per unit");
        assert!(
            shares.iter().all(|s| s.len() == n),
            "one share per land class"
        );
        let total_area: f64 = area_km2.iter().sum();
        let mean_of = |f: &dyn Fn(&ClassParams) -> f64| -> f64 {
            reference_shares
                .iter()
                .zip(area_km2)
                .map(|(s, a)| {
                    normalised(s)
                        .iter()
                        .zip(&classes)
                        .map(|(w, c)| w * f(c))
                        .sum::<f64>()
                        * a
                })
                .sum::<f64>()
                / total_area
        };
        let shares: Vec<Vec<f64>> = shares.iter().map(|s| normalised(s)).collect();
        Self {
            params,
            peak_doy: table.peak_doy,
            co2_reference_ppm: table.co2_reference_ppm,
            co2_slope_per_ppm: table.co2_slope_per_ppm,
            reference_root_m: mean_of(&|c| c.root_depth_m),
            reference_melt_scale: mean_of(&|c| c.melt_scale),
            pressure_kpa: elevation_m
                .iter()
                .map(|&z| crate::pet::pressure_from_elevation(z))
                .collect(),
            area_km2: area_km2.to_vec(),
            tiles: vec![vec![initial.clone(); n]; shares.len()],
            shares,
            classes,
            wind_2m_ms: 2.0,
            co2_ppm: table.co2_reference_ppm,
            last_et: vec![0.0; area_km2.len()],
            disconnected: vec![0.0; area_km2.len()],
            last_sealed: vec![0.0; area_km2.len()],
            last_class_et: vec![vec![0.0; n]; area_km2.len()],
            skip_empty_tiles: false,
            step_all: vec![false; area_km2.len()],
        }
    }

    /// Sets the share of the impervious surface of `unit` that drains to soakaways (0 to 1);
    /// returns the share before. Stores are not touched.
    pub fn set_disconnected(&mut self, unit: usize, share: f64) -> f64 {
        std::mem::replace(&mut self.disconnected[unit], share.clamp(0.0, 1.0))
    }

    /// Share of the impervious surface of `unit` that drains to soakaways.
    pub fn disconnected(&self, unit: usize) -> f64 {
        self.disconnected[unit]
    }

    /// Impervious share of the land of `unit` (class shares times their impervious shares).
    pub fn impervious_share(&self, unit: usize) -> f64 {
        self.classes
            .iter()
            .zip(&self.shares[unit])
            .map(|(c, s)| c.impervious * s)
            .sum()
    }

    /// Runoff of the connected impervious surfaces of every unit on the last step, mm over
    /// its land.
    pub fn last_sealed(&self) -> &[f64] {
        &self.last_sealed
    }

    /// The land classes, in the order of the share vectors.
    pub fn classes(&self) -> &[ClassParams] {
        &self.classes
    }

    /// Class shares of a unit.
    pub fn shares(&self, unit: usize) -> &[f64] {
        &self.shares[unit]
    }

    /// Land area of a unit, km2.
    pub fn unit_area_km2(&self, unit: usize) -> f64 {
        self.area_km2.get(unit).copied().unwrap_or(0.0)
    }

    /// Area-weighted share of every class over the basin.
    pub fn basin_shares(&self) -> Vec<f64> {
        let total: f64 = self.area_km2.iter().sum();
        let mut out = vec![0.0; self.classes.len()];
        for (s, a) in self.shares.iter().zip(&self.area_km2) {
            for (o, x) in out.iter_mut().zip(s) {
                *o += x * a / total;
            }
        }
        out
    }

    /// Share of a unit covered by the classes of a group (for example all forest classes).
    pub fn group_share(&self, unit: usize, group: &str) -> f64 {
        self.classes
            .iter()
            .zip(&self.shares[unit])
            .filter(|(c, _)| c.group == group)
            .map(|(_, s)| s)
            .sum()
    }

    /// Land parameters of a class tile: field capacity scaled by the rooting depth relative
    /// to the reference mix; with the layered soil also the class's rooting depth, root
    /// distribution and surface infiltration factor (the topsoil stays the reference
    /// topsoil, see [`crate::soil::SoilLayers::capacities`]).
    pub(crate) fn tile_params(&self, base: &land::Params, class: &ClassParams) -> land::Params {
        let mut p = base.clone();
        self.set_tile_params(&mut p, base, class);
        p
    }

    /// Turns `p`, the parameters of any tile of the unit with the parameters `base`, into those of `class`.
    fn set_tile_params(&self, p: &mut land::Params, base: &land::Params, class: &ClassParams) {
        p.field_capacity =
            (base.field_capacity * class.root_depth_m / self.reference_root_m).max(1.0);
        if let (Some(layers), Some(base)) = (p.layers.as_mut(), &base.layers) {
            layers.root_depth_m = class.root_depth_m;
            layers.reference_root_depth_m = self.reference_root_m;
            layers.root_beta = class.root_beta;
            layers.infiltration_factor = class.infiltration_factor;
            // The unit's compaction is that of its fields; other classes take their exposure.
            layers.compaction = base.compaction * class.compaction_exposure;
            layers.compaction_reference = base.compaction_reference * class.compaction_exposure;
        }
    }

    /// Rooting depth of the reference mix, m: the depth the calibrated field capacity refers to.
    pub fn reference_root_m(&self) -> f64 {
        self.reference_root_m
    }

    /// The unit's state as the share-weighted mean of its tiles: snow over the unit, the soil
    /// and response zones over the unit area (pervious share times class share).
    pub fn aggregate(&self, unit: usize) -> State {
        let mut out = State::default();
        for ((tile, share), class) in self.tiles[unit]
            .iter()
            .zip(&self.shares[unit])
            .zip(&self.classes)
        {
            let w = share * (1.0 - class.impervious);
            out.snow += share * tile.snow;
            out.frost += share * tile.frost;
            out.soil += w * tile.soil;
            out.subsoil += w * tile.subsoil;
            out.upper += w * tile.upper;
            out.lower += w * tile.lower;
        }
        out
    }

    /// Rescales the tiles so that their aggregate equals `column`, the unit state kept by the
    /// basin, when something outside the layer changed it (for example a water body took
    /// part of the unit's land). Stores of zero stay zero.
    pub fn sync_to_column(&mut self, unit: usize, column: &State) {
        let now = self.aggregate(unit);
        let ratio = |want: f64, have: f64| if have > 1e-12 { want / have } else { 1.0 };
        let (r_snow, r_soil, r_sub, r_up, r_low) = (
            ratio(column.snow, now.snow),
            ratio(column.soil, now.soil),
            ratio(column.subsoil, now.subsoil),
            ratio(column.upper, now.upper),
            ratio(column.lower, now.lower),
        );
        if [r_snow, r_soil, r_sub, r_up, r_low]
            .iter()
            .all(|r| (r - 1.0).abs() < 1e-12)
        {
            return;
        }
        // Water added to an empty lower zone from outside (floodplain or basin seepage in a
        // basin without an aquifer) is spread evenly over the pervious tiles.
        let fill_lower = now.lower <= 1e-12 && column.lower > 1e-12;
        let pervious: f64 = self.shares[unit]
            .iter()
            .zip(&self.classes)
            .map(|(s, c)| s * (1.0 - c.impervious))
            .sum();
        for t in &mut self.tiles[unit] {
            t.snow *= r_snow;
            t.soil *= r_soil;
            t.subsoil *= r_sub;
            t.upper *= r_up;
            if fill_lower && pervious > 0.0 {
                t.lower = column.lower / pervious;
            } else {
                t.lower *= r_low;
            }
        }
    }

    /// [`tile::phenology`] of the layer's classes on a day.
    pub(crate) fn phenology(&self, day_of_year: u32) -> f64 {
        tile::phenology(day_of_year, self.peak_doy)
    }

    /// Advances all tiles of a unit by one day and returns the share-weighted fluxes, mm over
    /// the unit's land. `external` is the unit's shared snowpack when the basin runs a snow
    /// layer; sublimation of that pack is the caller's to add.
    pub fn step_unit(
        &mut self,
        unit: usize,
        base: &land::Params,
        forcing: &Forcing,
        day_of_year: u32,
        lower_zone: bool,
        external: Option<ExternalSnow>,
    ) -> Fluxes {
        let season = self.phenology(day_of_year);
        self.step_unit_with(
            &mut Vec::new(),
            unit,
            base,
            forcing,
            season,
            lower_zone,
            external,
        )
    }

    /// [`LandCover::step_unit`] with the day's [`tile::phenology`] at hand and the factors of every class
    /// in the unit stepped before: many units share the parameters they are made from.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_unit_with(
        &mut self,
        factors: &mut Vec<land::Factors>,
        unit: usize,
        base: &land::Params,
        forcing: &Forcing,
        phenology: f64,
        lower_zone: bool,
        external: Option<ExternalSnow>,
    ) -> Fluxes {
        factors.resize(self.classes.len(), land::Factors::default());
        let mut drainage = land::Factors::default();
        drainage.set_drainage(base);
        let mut params = base.clone();
        let co2 = crate::pet::Resistance::new(
            forcing.temperature,
            self.pressure_kpa[unit],
            self.wind_2m_ms,
        );
        let mut total = Fluxes::default();
        let mut sealed = 0.0;
        let skip = self.skip_empty_tiles && !self.step_all.get(unit).copied().unwrap_or(false);
        for (k, factors) in factors.iter_mut().enumerate() {
            let share = self.shares[unit][k];
            if skip && share == 0.0 {
                self.last_class_et[unit][k] = 0.0;
                continue;
            }
            let class = &self.classes[k];
            self.set_tile_params(&mut params, base, class);
            factors.take_drainage(&drainage);
            factors.set_layers(&params);
            let day = TileDay {
                forcing: *forcing,
                phenology,
                kc_scale: self.params.kc_scale,
                interception_scale: self.params.interception_scale,
                co2_factor: tile::co2_factor_at(
                    &co2,
                    self.co2_ppm,
                    self.co2_reference_ppm,
                    self.co2_slope_per_ppm,
                    class.co2_sensitivity,
                ),
                melt_factor_scale: class.melt_scale / self.reference_melt_scale,
                lower_zone,
                disconnected: self.disconnected[unit],
            };
            let (f, sealed_mm) = tile::step_with_sealed(
                &params,
                factors,
                class,
                &mut self.tiles[unit][k],
                &day,
                external,
            );
            sealed += share * sealed_mm;
            self.last_class_et[unit][k] = f.evapotranspiration;
            total.rain += share * f.rain;
            total.snowfall += share * f.snowfall;
            total.melt += share * f.melt;
            total.evapotranspiration += share * f.evapotranspiration;
            total.recharge += share * f.recharge;
            total.percolation += share * f.percolation;
            total.fast_runoff += share * f.fast_runoff;
            total.surface_runoff += share * f.surface_runoff;
            total.infiltration_excess += share * f.infiltration_excess;
            total.interflow += share * f.interflow;
            total.baseflow += share * f.baseflow;
        }
        self.last_et[unit] = total.evapotranspiration;
        self.last_sealed[unit] = sealed;
        total
    }

    /// Evapotranspiration of every unit on the last step, mm over its land.
    pub fn last_et(&self) -> &[f64] {
        &self.last_et
    }

    /// Evapotranspiration of every tile of a unit on the last step, mm over the tile (one value per
    /// land class, also for classes without area unless `skip_empty_tiles` skips them: then 0). The unit's value is the
    /// share-weighted sum, so `sum_c (s_new[c] - s_old[c]) * et[c]` is the change a different mix
    /// would have had on the same day.
    pub fn last_class_et(&self, unit: usize) -> &[f64] {
        &self.last_class_et[unit]
    }

    /// Effective albedo of a unit: share-weighted, snow-covered tiles with the class's snow
    /// albedo, others with the snow-free albedo.
    pub fn effective_albedo(&self, unit: usize) -> f64 {
        self.classes
            .iter()
            .zip(&self.shares[unit])
            .zip(&self.tiles[unit])
            .map(|((c, s), t)| {
                s * if t.snow > 0.5 {
                    c.albedo_snow
                } else {
                    c.albedo_free
                }
            })
            .sum()
    }

    /// Share-weighted snow-free albedo of a unit.
    pub fn ground_albedo(&self, unit: usize) -> f64 {
        self.classes
            .iter()
            .zip(&self.shares[unit])
            .map(|(c, s)| s * c.albedo_free)
            .sum()
    }

    /// Changes the class shares of a unit with conservation of every store and returns the
    /// water that has no tile to stay in, mm over the unit (to be added to the river).
    ///
    /// For each store the water of shrinking tiles (their mean store times the area they give
    /// up) goes into a pool that growing tiles receive in proportion to their gain. New area
    /// inherits the pool's mean, so it can be drier than the old tile. When the pervious area
    /// shrinks overall (for example fields turned into town), the surplus is released.
    pub fn change_shares(&mut self, unit: usize, new_shares: &[f64]) -> f64 {
        assert_eq!(
            new_shares.len(),
            self.classes.len(),
            "one share per land class"
        );
        let new = normalised(new_shares);
        let old = self.shares[unit].clone();
        let n = self.classes.len();
        // Store weights: snow lives on the whole tile, the others on its pervious share.
        let w_snow = |s: &[f64], k: usize| s[k];
        let w_soil = |s: &[f64], k: usize, c: &[ClassParams]| s[k] * (1.0 - c[k].impervious);
        let mut released = 0.0;
        for store in 0..5 {
            let weight = |s: &[f64], k: usize| {
                if store == 0 {
                    w_snow(s, k)
                } else {
                    w_soil(s, k, &self.classes)
                }
            };
            let get = |t: &State| match store {
                0 => t.snow,
                1 => t.soil,
                2 => t.upper,
                3 => t.lower,
                _ => t.subsoil,
            };
            let mut pool = 0.0;
            let mut loss_total = 0.0;
            let mut gain_total = 0.0;
            for k in 0..n {
                let (wo, wn) = (weight(&old, k), weight(&new, k));
                if wn < wo {
                    pool += (wo - wn) * get(&self.tiles[unit][k]);
                    loss_total += wo - wn;
                } else {
                    gain_total += wn - wo;
                }
            }
            // New area inherits the mean store of the area given up; if more area is gained
            // than lost, the pool is spread over it, if less, the rest is released.
            let pool_mean = if loss_total > 1e-15 {
                pool / loss_total
            } else {
                0.0
            };
            let scale = if gain_total > loss_total && gain_total > 0.0 {
                loss_total / gain_total
            } else {
                1.0
            };
            let mut taken = 0.0;
            let mut result = vec![0.0; n];
            for (k, slot) in result.iter_mut().enumerate() {
                let (wo, wn) = (weight(&old, k), weight(&new, k));
                if wn <= 1e-15 {
                    continue;
                }
                let kept = wo.min(wn) * get(&self.tiles[unit][k]);
                let received = if wn > wo {
                    (wn - wo) * pool_mean * scale
                } else {
                    0.0
                };
                taken += received;
                *slot = (kept + received) / wn;
            }
            released += pool - taken;
            for (t, &r) in self.tiles[unit].iter_mut().zip(&result) {
                match store {
                    0 => t.snow = r,
                    1 => t.soil = r,
                    2 => t.upper = r,
                    3 => t.lower = r,
                    _ => t.subsoil = r,
                }
            }
        }
        self.shares[unit] = new;
        released
    }

    /// Area of a unit, km2.
    pub fn area_km2(&self, unit: usize) -> f64 {
        self.area_km2[unit]
    }

    /// Areas of all units, km2.
    pub fn area_km2s(&self) -> &[f64] {
        &self.area_km2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = include_str!("../../../../regions/common/landcover.toml");

    fn layer(shares: Vec<Vec<f64>>) -> LandCover {
        let table = ClassTable::parse(COMMON).unwrap();
        let n = shares.len();
        LandCover::new(
            &table,
            LandCoverParams::default(),
            &shares,
            &shares,
            &vec![25.0; n],
            &vec![500.0; n],
            &State {
                soil: 60.0,
                upper: 5.0,
                lower: 30.0,
                snow: 4.0,
                ..State::default()
            },
        )
    }

    fn mixed() -> Vec<f64> {
        // forest_conifer, forest_broadleaf, shrub, grass, crop, wetland, built, bare
        vec![0.3, 0.2, 0.05, 0.2, 0.15, 0.02, 0.06, 0.02]
    }

    #[test]
    fn aggregate_of_equal_tiles_is_the_initial_state_over_the_pervious_share() {
        let l = layer(vec![mixed()]);
        let a = l.aggregate(0);
        let pervious: f64 = l
            .classes()
            .iter()
            .zip(l.shares(0))
            .map(|(c, s)| s * (1.0 - c.impervious))
            .sum();
        assert!((a.snow - 4.0).abs() < 1e-12);
        assert!((a.soil - 60.0 * pervious).abs() < 1e-9);
    }

    #[test]
    fn land_use_change_conserves_every_store() {
        let mut l = layer(vec![mixed()]);
        // Give the tiles different stores first.
        let p = land::Params::default();
        for d in 0..120 {
            let f = Forcing {
                precipitation: if d % 4 == 0 { 15.0 } else { 0.0 },
                temperature: 8.0,
                pet: 2.0,
            };
            l.step_unit(0, &p, &f, 100 + d % 200, true, None);
        }
        let before = l.aggregate(0);
        // Fields and grass to town: pervious area shrinks, surplus is released.
        let mut s = mixed();
        s[3] -= 0.15;
        s[4] -= 0.1;
        s[6] += 0.25;
        let released = l.change_shares(0, &s);
        let after = l.aggregate(0);
        assert!(released > 0.0);
        let total_before = before.total();
        let total_after = after.total() + released;
        assert!(
            (total_before - total_after).abs() < 1e-9,
            "{total_before} vs {total_after}"
        );
        // And the reverse: town to forest needs no release, stores still balance.
        let before = l.aggregate(0);
        let mut s2 = l.shares(0).to_vec();
        s2[6] -= 0.1;
        s2[0] += 0.1;
        let released = l.change_shares(0, &s2);
        assert!(released.abs() < 1e-9);
        assert!((before.total() - l.aggregate(0).total()).abs() < 1e-9);
    }

    #[test]
    fn unit_water_balance_closes_with_tiles_and_a_mid_run_change() {
        let mut l = layer(vec![mixed()]);
        l.co2_ppm = 420.0;
        let p = land::Params::default();
        let start = l.aggregate(0).total();
        let (mut input, mut out, mut released) = (0.0, 0.0, 0.0);
        for d in 0..1500usize {
            let f = Forcing {
                precipitation: if d % 3 == 0 { 14.0 } else { 0.0 },
                temperature: 6.0 - 12.0 * (d as f64 / 365.25 * std::f64::consts::TAU).cos(),
                pet: (2.0 - 2.0 * (d as f64 / 365.25 * std::f64::consts::TAU).cos()).max(0.0),
            };
            if d == 700 {
                let mut s = mixed();
                s[0] += 0.2;
                s[4] -= 0.15;
                s[3] -= 0.05;
                released += l.change_shares(0, &s);
            }
            let flux = l.step_unit(0, &p, &f, (d % 365) as u32 + 1, true, None);
            input += flux.input();
            out += flux.evapotranspiration + flux.runoff();
        }
        let error = start + input - out - released - l.aggregate(0).total();
        assert!(error.abs() < 1e-6, "balance error {error} mm");
    }

    #[test]
    fn forest_transpires_and_intercepts_more_than_grass_in_summer() {
        let table = ClassTable::parse(COMMON).unwrap();
        let n = table.land_classes().len();
        let only = |name: &str| {
            let mut v = vec![0.0; n];
            let i = table.land_names().iter().position(|c| *c == name).unwrap();
            v[i] = 1.0;
            v
        };
        let p = land::Params::default();
        let run = |name: &str| {
            let mut l = layer(vec![only(name)]);
            let mut et = 0.0;
            for d in 150..250usize {
                let f = Forcing {
                    precipitation: if d % 3 == 0 { 9.0 } else { 0.0 },
                    temperature: 18.0,
                    pet: 4.0,
                };
                et += l
                    .step_unit(0, &p, &f, d as u32, true, None)
                    .evapotranspiration;
            }
            et
        };
        let forest = run("forest_conifer");
        let grass = run("grass");
        let bare = run("bare");
        assert!(forest > grass && grass > bare, "{forest} {grass} {bare}");
    }

    #[test]
    fn higher_co2_lowers_evapotranspiration() {
        let p = land::Params::default();
        let run = |ppm: f64| {
            let mut l = layer(vec![mixed()]);
            l.co2_ppm = ppm;
            let mut et = 0.0;
            for d in 100..300usize {
                let f = Forcing {
                    precipitation: if d % 2 == 0 { 8.0 } else { 0.0 },
                    temperature: 16.0,
                    pet: 4.0,
                };
                et += l
                    .step_unit(0, &p, &f, d as u32, true, None)
                    .evapotranspiration;
            }
            et
        };
        let (low, high) = (run(300.0), run(800.0));
        assert!(high < low && high > 0.9 * low, "{low} {high}");
    }
}
