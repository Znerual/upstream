//! Constituent sources per unit catchment and day: domestic wastewater (treatment plants as
//! point sources, unsewered population on site), diffuse agricultural and background
//! nitrogen and phosphorus, road salt and optional atmospheric deposition.
//!
//! Everything region specific is an input: land-use areas, populations, plant lists,
//! per-class nutrient surpluses and all coefficients come from `regions/<country>/loads.toml`
//! and the processed data (`pipeline/build_region.py`, step `loads`). The defaults in
//! [`SourceParams::default`] are generic literature values, not calibrated to a region.
//!
//! Units: masses in g per day (faecal coliforms in CFU per day), areas in ha, lengths in km,
//! runoff in mm per day, nutrient surpluses and export coefficients in kg per ha and year,
//! temperatures in degrees C.
//!
//! Equations and sources:
//! - Domestic: persons times per-capita emission times (1 - removal of the treatment level),
//!   [`super::loads::domestic_load`] (WorldQual, DynQual: Jones et al. 2023, GMD 16, 4481).
//!   Plants are point sources with the population they serve (HydroWASTE, Ehalt Macedo et al.
//!   2022, ESSD 14, 559). The unsewered population is treated by the on-site removal. A share
//!   of the plant load bypasses treatment on days with heavy runoff (combined sewer overflow,
//!   a heuristic; the share and the runoff threshold are inputs). A unit's `overflow_factor`
//!   scales that share: storm-water measures of the game (separated sewers, storage tanks,
//!   disconnected roofs) lower it.
//! - Diffuse nutrients: the soil surplus (inputs minus crop removal; the Eurostat/OECD gross
//!   nutrient balance) splits into a leaching part, which reaches the aquifer and the springs
//!   through the vadose zone ([`super::aquifer::Vadose`]), and a surface delivery part that
//!   enters the river with the runoff ([`super::loads::diffuse_agri_load`], after SPARROW,
//!   Smith et al. 1997, and Global NEWS, Seitzinger et al. 2005). Atmospheric deposition
//!   leaches at a class-independent fraction (optional, zero by default): on all land, or on the land
//!   outside the farms when the surplus is a balance that counts the deposition on farmland already
//!   ([`SourceParams::deposition_on_farmland`]).
//! - Road salt: on days with air temperature below a threshold, the salted road length times
//!   its width times a dose per day enters as dissolved solids (chloride and sodium). The dose
//!   is an input; the order of magnitude follows published Alpine road-salt budgets (about 5
//!   to 20 t NaCl per km and winter).

use super::loads::{Emission, Loads, Removal, diffuse_agri_load, domestic_load};

/// Wastewater treatment level of a plant (HydroWASTE classes primary, secondary, advanced).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TreatmentLevel {
    None,
    Primary,
    Secondary,
    Advanced,
}

impl TreatmentLevel {
    /// The next better level; the best one stays.
    pub fn better(self) -> Self {
        match self {
            Self::None => Self::Primary,
            Self::Primary => Self::Secondary,
            Self::Secondary | Self::Advanced => Self::Advanced,
        }
    }

    /// Parses "none", "primary", "secondary", "advanced" or "tertiary" (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "untreated" => Some(Self::None),
            "primary" => Some(Self::Primary),
            "secondary" => Some(Self::Secondary),
            "advanced" | "tertiary" => Some(Self::Advanced),
            _ => None,
        }
    }

    /// Removal of the level (presets of [`Removal`]).
    pub fn removal(self) -> Removal {
        match self {
            Self::None => Removal::none(),
            Self::Primary => Removal::primary(),
            Self::Secondary => Removal::secondary(),
            Self::Advanced => Removal::tertiary(),
        }
    }
}

/// A wastewater treatment plant discharging into a unit's reach.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plant {
    /// Persons whose wastewater arrives at the plant.
    pub people: f64,
    pub level: TreatmentLevel,
}

/// Nitrogen lost between the soil surplus and the groundwater, after MONERIS as adapted to Austria
/// (STOBIMO Naehrstoffe, final report 2011, sections 4.2.4.3 and 4.3, tables 12 and 16). It takes the place of
/// the leaching share, the water factor and the first-order loss in the aquifer cell.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SubsurfaceLoss {
    /// Water leaving the soil, mm per year.
    pub water_mm: f64,
    /// Exponent of the surplus after the loss in the soil (0.85).
    pub soil_exponent: f64,
    /// Coefficients of the rock: loss factor `1 / (1 + k1 q^k2)` and exponent `b` of the concentration.
    pub k1: f64,
    pub k2: f64,
    pub b: f64,
    /// Share of the seepage concentration in the groundwater; the rest has the base-flow concentration. The
    /// report puts measured groundwater between the two.
    pub seepage_share: f64,
}

impl SubsurfaceLoss {
    /// Nitrogen concentrations of the seepage below the soil and of the base flow, mg N/L, for a surplus in
    /// kg N per ha and year. Neither exceeds the concentration without any loss.
    pub fn concentrations(&self, surplus_kg_ha: f64) -> [f64; 2] {
        let (s, q) = (surplus_kg_ha.max(0.0), self.water_mm.max(1.0));
        let potential = s * 100.0 / q;
        let seepage = s.powf(self.soil_exponent) * 100.0 / q;
        let base_flow = potential.powf(self.b) / (1.0 + self.k1 * q.powf(self.k2));
        [seepage.min(potential), base_flow.min(potential)]
    }

    /// Nitrogen that the water leaving the soil carries, kg per ha and year.
    pub fn load_kg_ha(&self, surplus_kg_ha: f64) -> f64 {
        let [seepage, base_flow] = self.concentrations(surplus_kg_ha);
        let w = self.seepage_share.clamp(0.0, 1.0);
        (w * seepage + (1.0 - w) * base_flow) * self.water_mm.max(1.0) / 100.0
    }
}

/// Static description of the sources in one unit catchment.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitSources {
    /// Resident population of the unit.
    pub people: f64,
    /// Share of the population connected to a sewer (0..1).
    pub sewer_connection: f64,
    pub plants: Vec<Plant>,
    /// Constant industrial load of the unit (direct releases to water of industrial
    /// facilities, [`super::industry::unit_loads`]), g per day. Not part of `domestic`.
    pub industry: Loads,
    /// Multiplier on the people served by the plants (population change since the plant list
    /// was compiled); 1 keeps the list.
    pub plant_scale: f64,
    pub cropland_ha: f64,
    pub grassland_ha: f64,
    /// All other land (forest, shrub, bare, snow, wetland) for deposition and background.
    pub other_land_ha: f64,
    /// Atmospheric nitrogen deposition on the other land, kg N per ha and year; `None` takes
    /// [`SourceParams::deposition_n`].
    #[serde(default)]
    pub other_deposition_n: Option<f64>,
    /// Loss between the soil and the groundwater; `None`: the leaching share and the water factor.
    #[serde(default)]
    pub subsurface_loss: Option<SubsurfaceLoss>,
    /// Length of salted roads, km.
    pub salted_road_km: f64,
    /// Factor on the overflow share of the plant load on heavy-runoff days (storm-water
    /// measures), 0 to 1; 1 keeps the regional share.
    pub overflow_factor: f64,
    /// Factor on the nitrogen surplus of the unit's crop and grassland (a fertiliser law in
    /// force there), dimensionless; 1 = none.
    pub n_surplus_multiplier: f64,
    /// Share of the surface delivery of nitrogen and phosphorus from the fields held back by
    /// riparian buffer strips (`crate::land_levers::LeverParams::buffer_retention`), 0..1.
    pub buffer_n_retention: f64,
    pub buffer_p_retention: f64,
    /// Share of the nitrogen leaching from the fields (and the peat) that field drains carry to
    /// the river on the same day instead of the vadose zone: drained share times drain capture.
    pub drained_leaching_share: f64,
    /// Nitrate leached from the unit's peat soils, kg N per year
    /// (`crate::land_levers::PeatUnit::nitrogen_kg`).
    pub peat_n_kg_year: f64,
    /// Factor of the water on the leached share of the nitrogen (fields, peat, deposition), 0..1:
    /// where little water percolates, more of the surplus stays in the soil and is denitrified
    /// (`leaching_water_factor`); 1 = the share of a wet climate.
    pub leaching_water_factor: f64,
    /// Regional factors on the nitrogen surplus of the unit's cropland and of its grassland relative to
    /// the national values of [`SourceParams`] ([`regional_surplus_factor`]), dimensionless.
    #[serde(default = "even")]
    pub regional_n_surplus: [f64; 2],
    /// Share of the leached nitrogen that leaves the soil with the interflow to the river instead
    /// of the recharge of the groundwater ([`interflow_share`]), 0..1.
    #[serde(default)]
    pub interflow_leaching_share: f64,
}

fn even() -> [f64; 2] {
    [1.0; 2]
}

impl UnitSources {
    /// Nitrogen surplus of the unit's fields before any law, kg per hectare and year, of cropland and
    /// of grassland.
    pub fn n_surplus_kg_ha(&self, p: &SourceParams) -> [f64; 2] {
        let [crop, grass] = self.regional_n_surplus;
        [
            p.crop_n_surplus.max(0.0) * crop.max(0.0),
            p.grass_n_surplus.max(0.0) * grass.max(0.0),
        ]
    }
}

/// Factor on the national nitrogen surplus per hectare for a unit, from the livestock around it:
/// the gross balance of its country over the national one, of which the part `livestock_share`
/// (0..1) follows the manure nitrogen per hectare of farmland and the rest is even,
/// `balance / national * (1 - s + s * manure / mean manure of the country)`. With the country's
/// farmland as weights the mean of the bracket is 1, so the country keeps its balance.
pub fn regional_surplus_factor(
    country_balance_kg_ha: f64,
    national_balance_kg_ha: f64,
    manure_kg_ha: f64,
    country_manure_kg_ha: f64,
    livestock_share: f64,
) -> f64 {
    let ratio = |a: f64, b: f64| if b > 0.0 { a.max(0.0) / b } else { 1.0 };
    let s = livestock_share.clamp(0.0, 1.0);
    ratio(country_balance_kg_ha, national_balance_kg_ha)
        * (1.0 - s + s * ratio(manure_kg_ha, country_manure_kg_ha))
}

/// Share of the leached nitrogen that leaves with the interflow: the part of the water leaving the soil
/// that never was groundwater, 1 - recharge / water leaving the soil (mm per year), times the weight of
/// the slope. Nitrate is dissolved and takes the paths of the water; water moves sideways in the soil
/// where the ground slopes (Sloan and Moore 1984, Water Resour. Res. 20, 1815), so the weight rises from
/// 0 at `slope_range[0]` to 1 at `slope_range[1]` percent.
pub fn interflow_share(
    recharge_mm: f64,
    quick_runoff_mm: f64,
    slope_pct: f64,
    slope_range: [f64; 2],
) -> f64 {
    let (r, q) = (recharge_mm.max(0.0), quick_runoff_mm.max(0.0));
    let [from, full] = slope_range;
    let weight = ((slope_pct - from) / (full - from).max(1e-6)).clamp(0.0, 1.0);
    if r + q > 0.0 {
        weight * q / (r + q)
    } else {
        0.0
    }
}

impl Default for UnitSources {
    fn default() -> Self {
        Self {
            people: 0.0,
            sewer_connection: 0.0,
            plants: Vec::new(),
            industry: Loads::default(),
            plant_scale: 1.0,
            cropland_ha: 0.0,
            grassland_ha: 0.0,
            other_land_ha: 0.0,
            other_deposition_n: None,
            subsurface_loss: None,
            salted_road_km: 0.0,
            overflow_factor: 1.0,
            n_surplus_multiplier: 1.0,
            buffer_n_retention: 0.0,
            buffer_p_retention: 0.0,
            drained_leaching_share: 0.0,
            peat_n_kg_year: 0.0,
            leaching_water_factor: 1.0,
            regional_n_surplus: [1.0; 2],
            interflow_leaching_share: 0.0,
        }
    }
}

impl UnitSources {
    /// Land area counted for nutrients, ha.
    pub fn land_ha(&self) -> f64 {
        self.cropland_ha + self.grassland_ha + self.other_land_ha
    }

    /// Atmospheric nitrogen on the land that the surplus does not hold yet, kg per year.
    pub fn deposition_kg(&self, p: &SourceParams) -> f64 {
        let general = p.deposition_n.max(0.0);
        let farmland = if p.deposition_on_farmland {
            general * (self.cropland_ha + self.grassland_ha)
        } else {
            0.0
        };
        farmland + self.other_deposition_n.unwrap_or(general).max(0.0) * self.other_land_ha
    }
}

/// Coefficients of the sources (region inputs; defaults are generic literature values).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceParams {
    pub emission: Emission,
    /// Removal of unsewered (on-site) treatment: septic tank plus soil passage.
    pub onsite: Removal,
    /// Nitrogen soil surplus, kg N per ha and year, of cropland and of grassland.
    pub crop_n_surplus: f64,
    pub grass_n_surplus: f64,
    /// Phosphorus soil surplus, kg P per ha and year (negative balances count as zero).
    pub crop_p_surplus: f64,
    pub grass_p_surplus: f64,
    /// Share of the nitrogen surplus that leaches to the aquifer.
    pub n_leaching: f64,
    /// Share of the nitrogen surplus delivered to the river with surface runoff and interflow.
    pub n_surface_delivery: f64,
    /// Share of the phosphorus surplus delivered to the river.
    pub p_delivery: f64,
    /// Phosphorus export of all land that is not agricultural surplus, kg P per ha and year.
    pub p_background: f64,
    /// Atmospheric nitrogen deposition on land, kg N per ha and year (0 switches it off), and
    /// the share that leaches to groundwater.
    pub deposition_n: f64,
    pub deposition_leaching: f64,
    /// Whether the deposition also falls on cropland and grassland. False when the surplus is a gross
    /// nutrient balance, whose inputs include it (Eurostat aei_pr_gnb, item I_OTH_DEP).
    pub deposition_on_farmland: bool,
    /// Upper bound of the runoff scaling of surface delivery (see `diffuse_agri_load`).
    pub max_runoff_scale: f64,
    /// Road salt (as dissolved solids) per salted day, g per m2 of road surface; the road
    /// width in m; salting happens when the air temperature is below `salt_below_c`.
    pub salt_dose_g_m2: f64,
    pub road_width_m: f64,
    pub salt_below_c: f64,
    /// Share of the plant load that bypasses treatment when runoff exceeds
    /// `bypass_runoff_ratio` times the long-term mean runoff.
    pub bypass_share: f64,
    pub bypass_runoff_ratio: f64,
}

impl Default for SourceParams {
    fn default() -> Self {
        Self {
            emission: Emission::default(),
            onsite: Removal {
                bod: 0.6,
                fc_log10: 1.0,
                tds: 0.0,
                n: 0.2,
                p: 0.3,
            },
            crop_n_surplus: 40.0,
            grass_n_surplus: 25.0,
            crop_p_surplus: 3.0,
            grass_p_surplus: 1.0,
            n_leaching: 0.3,
            n_surface_delivery: 0.05,
            p_delivery: 0.1,
            p_background: 0.05,
            deposition_n: 0.0,
            deposition_leaching: 0.25,
            deposition_on_farmland: true,
            max_runoff_scale: 8.0,
            salt_dose_g_m2: 10.0,
            road_width_m: 7.0,
            salt_below_c: 1.0,
            bypass_share: 0.0,
            bypass_runoff_ratio: 5.0,
        }
    }
}

/// Sources of one unit and day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitDay {
    /// Loads entering the unit's reach (plants, on-site, surface delivery, road salt).
    pub to_river: Loads,
    /// Part of `to_river` that is domestic.
    pub domestic: Loads,
    /// Part of `to_river` that is industrial (direct releases of facilities).
    pub industry: Loads,
    /// Nitrogen leaching to the vadose zone and aquifer or karst, g N per day.
    pub leaching_n_g: f64,
}

/// Loads of a unit on a day with `runoff_mm` of runoff (long-term mean `mean_runoff_mm`) and
/// daily air temperature `air_c`. Total nitrogen from surface delivery is added to `n_g`.
pub fn unit_day(
    u: &UnitSources,
    p: &SourceParams,
    runoff_mm: f64,
    mean_runoff_mm: f64,
    air_c: f64,
) -> UnitDay {
    let heavy = mean_runoff_mm > 0.0 && runoff_mm > p.bypass_runoff_ratio * mean_runoff_mm;
    let bypass = if heavy {
        p.bypass_share.clamp(0.0, 1.0) * u.overflow_factor.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut domestic = Loads::default();
    for plant in &u.plants {
        let people = plant.people * u.plant_scale.max(0.0);
        domestic += domestic_load(people * (1.0 - bypass), &p.emission, &plant.level.removal());
        domestic += domestic_load(people * bypass, &p.emission, &Removal::none());
    }
    let unsewered = u.people.max(0.0) * (1.0 - u.sewer_connection.clamp(0.0, 1.0));
    domestic += domestic_load(unsewered, &p.emission, &p.onsite);

    let surplus =
        |crop: f64, grass: f64| crop.max(0.0) * u.cropland_ha + grass.max(0.0) * u.grassland_ha;
    let [crop_n, grass_n] = u.n_surplus_kg_ha(p);
    let n_surplus_kg = surplus(crop_n, grass_n) * u.n_surplus_multiplier.max(0.0);
    let p_surplus_kg = surplus(p.crop_p_surplus, p.grass_p_surplus);
    // `diffuse_agri_load` takes kg/ha and ha; pass the area-weighted total as one block.
    // Riparian strips hold back part of what the fields deliver at the surface.
    let n_surface = diffuse_agri_load(
        n_surplus_kg,
        1.0,
        p.n_surface_delivery,
        runoff_mm,
        mean_runoff_mm,
        p.max_runoff_scale,
    ) * (1.0 - u.buffer_n_retention.clamp(0.0, 1.0));
    let p_surface = diffuse_agri_load(
        p_surplus_kg,
        1.0,
        p.p_delivery,
        runoff_mm,
        mean_runoff_mm,
        p.max_runoff_scale,
    ) * (1.0 - u.buffer_p_retention.clamp(0.0, 1.0))
        + diffuse_agri_load(
            p.p_background * u.land_ha(),
            1.0,
            1.0,
            runoff_mm,
            mean_runoff_mm,
            p.max_runoff_scale,
        );
    let deposition_surface = diffuse_agri_load(
        u.deposition_kg(p),
        1.0,
        p.n_surface_delivery,
        runoff_mm,
        mean_runoff_mm,
        p.max_runoff_scale,
    );
    let salt = if air_c < p.salt_below_c {
        u.salted_road_km.max(0.0) * 1000.0 * p.road_width_m.max(0.0) * p.salt_dose_g_m2.max(0.0)
    } else {
        0.0
    };
    // Leaching of the fields and the peat; field drains carry their share to the river.
    let water = u.leaching_water_factor.clamp(0.0, 1.0);
    let (field_leach_g, deposition_leach_g) = match &u.subsurface_loss {
        Some(loss) if u.land_ha() > 0.0 => {
            // The law is not linear: it takes the mean surplus of the unit, and the parts share the result.
            let field = n_surplus_kg + u.peat_n_kg_year.max(0.0);
            let total = field + u.deposition_kg(p);
            let kept = if total > 0.0 {
                loss.load_kg_ha(total / u.land_ha()) * u.land_ha() / total
            } else {
                0.0
            };
            (
                field * kept * 1000.0 / 365.0,
                u.deposition_kg(p) * kept * 1000.0 / 365.0,
            )
        }
        _ => (
            (n_surplus_kg * p.n_leaching.clamp(0.0, 1.0) + u.peat_n_kg_year.max(0.0))
                * water
                * 1000.0
                / 365.0,
            u.deposition_kg(p) * p.deposition_leaching.clamp(0.0, 1.0) * water * 1000.0 / 365.0,
        ),
    };
    let drained_g = field_leach_g * u.drained_leaching_share.clamp(0.0, 1.0);
    let seeping_g = field_leach_g - drained_g + deposition_leach_g;
    // The seeping nitrogen takes the paths of the water: the interflow part follows the day's runoff.
    let interflow = u.interflow_leaching_share.clamp(0.0, 1.0);
    let interflow_g = diffuse_agri_load(
        seeping_g * 365.0 / 1000.0,
        1.0,
        interflow,
        runoff_mm,
        mean_runoff_mm,
        p.max_runoff_scale,
    );
    let leaching_n_g = seeping_g * (1.0 - interflow);
    let diffuse = Loads {
        n_g: n_surface + deposition_surface + drained_g + interflow_g,
        p_g: p_surface,
        tds_g: salt,
        ..Loads::default()
    };
    UnitDay {
        to_river: domestic + diffuse + u.industry,
        domestic,
        industry: u.industry,
        leaching_n_g,
    }
}

/// How the water a unit has acts on the leached share of its nitrogen surplus
/// ([`UnitSources::leaching_water_factor`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LeachingWater {
    /// The same share everywhere.
    Constant,
    /// IPCC 2019 Refinement, Vol. 4, ch. 11, Tier 1: the leaching share applies where the annual
    /// precipitation exceeds the potential evapotranspiration (wet climate, P / PET > 1) and is
    /// zero in a dry climate.
    Ipcc,
    /// MITERRA-Europe (Velthof et al. 2009, J. Environ. Qual. 38, 402): a factor of the annual
    /// precipitation surplus, a step table of `[surplus mm, factor]` rows (from that surplus on).
    Surplus(Vec<[f64; 2]>),
}

impl LeachingWater {
    /// Factor of a unit with annual precipitation `p_mm`, potential evapotranspiration `pet_mm`
    /// and precipitation surplus (water leaving the soil, runoff and percolation) `surplus_mm`.
    pub fn factor(&self, p_mm: f64, pet_mm: f64, surplus_mm: f64) -> f64 {
        match self {
            Self::Constant => 1.0,
            Self::Ipcc => {
                if p_mm > pet_mm {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Surplus(table) => table
                .iter()
                .take_while(|r| surplus_mm >= r[0])
                .last()
                .map_or_else(|| table.first().map_or(1.0, |r| r[1]), |r| r[1])
                .clamp(0.0, 1.0),
        }
    }
}

/// Running mean of a unit's precipitation surplus, mm per year: the exponential mean over
/// `tau_days` updated with the surplus of one day `day_mm` (mm). The leaching rule takes the
/// surplus of the years the nitrogen leaches in, not of a single start year.
pub fn running_surplus_mm(mean_mm_year: f64, day_mm: f64, tau_days: f64) -> f64 {
    let year = day_mm.max(0.0) * 365.25;
    mean_mm_year + (year - mean_mm_year) / tau_days.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The running surplus follows the water of the recent years: from a dry start year (40 mm)
    /// three wetter years (0.3 mm a day, 110 mm a year) lift it to their level within a tenth,
    /// and the step factor of MITERRA follows.
    #[test]
    fn running_surplus_follows_the_recent_years() {
        let rule =
            LeachingWater::Surplus(vec![[0.0, 0.25], [50.0, 0.5], [100.0, 0.75], [300.0, 1.0]]);
        let mut mean = 40.0;
        assert_eq!(rule.factor(0.0, 0.0, mean), 0.25);
        for _ in 0..(3 * 365) {
            mean = running_surplus_mm(mean, 0.3, 365.0);
        }
        assert!((mean - 109.6).abs() < 0.1 * 109.6, "{mean}");
        assert_eq!(rule.factor(0.0, 0.0, mean), 0.75);
        // A constant surplus is a fixed point.
        assert!((running_surplus_mm(109.575, 0.3, 365.0) - 109.575).abs() < 1e-9);
    }

    #[test]
    fn leaching_falls_where_little_water_percolates() {
        let table =
            LeachingWater::Surplus(vec![[0.0, 0.25], [50.0, 0.5], [100.0, 0.75], [300.0, 1.0]]);
        assert_eq!(table.factor(600.0, 700.0, 30.0), 0.25);
        assert_eq!(table.factor(600.0, 700.0, 50.0), 0.5);
        assert_eq!(table.factor(900.0, 600.0, 250.0), 0.75);
        assert_eq!(table.factor(1500.0, 500.0, 900.0), 1.0);
        assert_eq!(LeachingWater::Ipcc.factor(550.0, 650.0, 40.0), 0.0);
        assert_eq!(LeachingWater::Ipcc.factor(900.0, 650.0, 250.0), 1.0);
        assert_eq!(LeachingWater::Constant.factor(0.0, 900.0, 0.0), 1.0);
        let p = SourceParams::default();
        let wet = unit();
        let dry = UnitSources {
            leaching_water_factor: 0.25,
            ..unit()
        };
        let a = unit_day(&wet, &p, 1.0, 1.0, 10.0).leaching_n_g;
        let b = unit_day(&dry, &p, 1.0, 1.0, 10.0).leaching_n_g;
        assert!(a > 0.0 && (b - 0.25 * a).abs() < 1e-9 * a);
    }

    fn unit() -> UnitSources {
        UnitSources {
            people: 3000.0,
            sewer_connection: 0.9,
            plants: vec![Plant {
                people: 2500.0,
                level: TreatmentLevel::Advanced,
            }],
            cropland_ha: 100.0,
            grassland_ha: 400.0,
            other_land_ha: 1500.0,
            salted_road_km: 10.0,
            ..UnitSources::default()
        }
    }

    #[test]
    fn industry_adds_to_the_river_and_not_to_the_domestic_part() {
        let p = SourceParams::default();
        let mut u = unit();
        let before = unit_day(&u, &p, 2.0, 2.0, 10.0);
        u.industry = Loads {
            bod_g: 1000.0,
            n_g: 200.0,
            p_g: 20.0,
            ..Loads::default()
        };
        let after = unit_day(&u, &p, 2.0, 2.0, 10.0);
        assert_eq!(after.domestic, before.domestic);
        assert_eq!(after.industry, u.industry);
        assert!((after.to_river.bod_g - before.to_river.bod_g - 1000.0).abs() < 1e-9);
        assert!((after.to_river.n_g - before.to_river.n_g - 200.0).abs() < 1e-9);
        assert!((after.to_river.p_g - before.to_river.p_g - 20.0).abs() < 1e-9);
    }

    #[test]
    fn the_n_surplus_multiplier_scales_only_the_farm_nitrogen() {
        let p = SourceParams::default();
        let mut u = unit();
        let full = unit_day(&u, &p, 2.0, 2.0, 10.0);
        u.n_surplus_multiplier = 0.5;
        let half = unit_day(&u, &p, 2.0, 2.0, 10.0);
        // Leaching is proportional to the surplus; deposition and domestic loads stay.
        assert!(half.leaching_n_g < full.leaching_n_g);
        assert!(half.to_river.n_g < full.to_river.n_g);
        assert_eq!(half.domestic, full.domestic);
        assert_eq!(half.to_river.p_g, full.to_river.p_g);
        u.n_surplus_multiplier = 1.0;
        assert_eq!(unit_day(&u, &p, 2.0, 2.0, 10.0).to_river, full.to_river);
    }

    /// The factor spreads a country's balance over its farmland without changing its total, and a country
    /// with twice the national balance has twice the surplus everywhere.
    #[test]
    fn the_regional_surplus_keeps_the_balance_of_the_country() {
        // Farmland shares and manure of three regions; their mean is the country's manure.
        let (land, manure) = ([0.5, 0.3, 0.2], [20.0, 60.0, 160.0]);
        let mean: f64 = land.iter().zip(&manure).map(|(a, m)| a * m).sum();
        for share in [0.0, 0.5, 1.0] {
            let total: f64 = land
                .iter()
                .zip(&manure)
                .map(|(a, m)| a * regional_surplus_factor(40.0, 40.0, *m, mean, share))
                .sum();
            assert!((total - 1.0).abs() < 1e-12);
        }
        assert_eq!(regional_surplus_factor(80.0, 40.0, 10.0, 60.0, 0.0), 2.0);
        assert!(regional_surplus_factor(40.0, 40.0, 120.0, 60.0, 0.5) > 1.0);
        assert_eq!(regional_surplus_factor(40.0, 40.0, 0.0, 60.0, 1.0), 0.0);
        // The factor acts on the fields as a law does, and not on deposition or sewage.
        let p = SourceParams::default();
        let region = UnitSources {
            regional_n_surplus: [2.0; 2],
            ..unit()
        };
        let (a, b) = (
            unit_day(&unit(), &p, 1.0, 1.0, 10.0),
            unit_day(&region, &p, 1.0, 1.0, 10.0),
        );
        assert!((b.leaching_n_g - 2.0 * a.leaching_n_g).abs() < 1e-9 * a.leaching_n_g);
        assert_eq!(a.domestic, b.domestic);
        assert_eq!(a.to_river.p_g, b.to_river.p_g);
    }

    /// The leached nitrogen is divided like the water: what the recharge does not take reaches the
    /// river with the runoff, and over a year of changing runoff nothing is lost.
    #[test]
    fn leached_nitrogen_takes_the_paths_of_the_water() {
        let range = [8.0, 30.0];
        assert_eq!(interflow_share(100.0, 300.0, 45.0, range), 0.75);
        assert_eq!(interflow_share(100.0, 300.0, 19.0, range), 0.375);
        assert_eq!(interflow_share(100.0, 300.0, 2.0, range), 0.0);
        assert_eq!(interflow_share(0.0, 0.0, 45.0, range), 0.0);
        assert_eq!(interflow_share(200.0, -5.0, 45.0, range), 0.0);
        let p = SourceParams {
            deposition_n: 12.0,
            ..SourceParams::default()
        };
        let split = UnitSources {
            interflow_leaching_share: 0.75,
            ..unit()
        };
        let (mut whole, mut divided, mut ground) = (0.0, 0.0, 0.0);
        for day in 0..365 {
            // Mean 2 mm; a negative runoff would count as 0 and shift the mean.
            let runoff = f64::from(day % 5);
            let a = unit_day(&unit(), &p, runoff, 2.0, 10.0);
            let b = unit_day(&split, &p, runoff, 2.0, 10.0);
            whole += a.to_river.n_g + a.leaching_n_g;
            divided += b.to_river.n_g + b.leaching_n_g;
            ground += b.leaching_n_g / a.leaching_n_g / 365.0;
        }
        assert!((whole - divided).abs() < 1e-9 * whole, "{whole} {divided}");
        assert!((ground - 0.25).abs() < 1e-12);
    }

    #[test]
    fn domestic_is_plant_plus_onsite_loads() {
        let p = SourceParams::default();
        let d = unit_day(&unit(), &p, 2.0, 2.0, 10.0).domestic;
        let plant = domestic_load(2500.0, &p.emission, &Removal::tertiary());
        let onsite = domestic_load(300.0, &p.emission, &p.onsite);
        assert!((d.bod_g - plant.bod_g - onsite.bod_g).abs() < 1e-6);
        assert!((d.n_g - plant.n_g - onsite.n_g).abs() < 1e-6);
        // Advanced treatment keeps 5 % BOD: the plant is a small share of the raw load.
        assert!(plant.bod_g < 0.06 * 2500.0 * p.emission.bod_g);
    }

    #[test]
    fn higher_treatment_level_lowers_loads() {
        let p = SourceParams::default();
        let mut u = unit();
        let load = |u: &UnitSources| unit_day(u, &p, 2.0, 2.0, 10.0).to_river;
        u.plants[0].level = TreatmentLevel::Primary;
        let primary = load(&u);
        u.plants[0].level = TreatmentLevel::Advanced;
        let advanced = load(&u);
        assert!(advanced.bod_g < primary.bod_g);
        assert!(advanced.p_g < primary.p_g);
        assert!(advanced.fc_cfu < primary.fc_cfu);
    }

    #[test]
    fn yearly_diffuse_loads_match_surplus_times_delivery_at_mean_runoff() {
        let p = SourceParams {
            p_background: 0.0,
            ..SourceParams::default()
        };
        let u = unit();
        let day = unit_day(&u, &p, 3.0, 3.0, 10.0);
        let n_kg_year = (100.0 * 40.0 + 400.0 * 25.0) * 0.05;
        assert!(
            (day.to_river.n_g * 365.0 / 1000.0 - n_kg_year - day.domestic.n_g * 365.0 / 1000.0)
                .abs()
                < 1e-6
        );
        let leach_kg_year = (100.0 * 40.0 + 400.0 * 25.0) * 0.3;
        assert!((day.leaching_n_g * 365.0 / 1000.0 - leach_kg_year).abs() < 1e-6);
        // Surface delivery plus leaching never exceeds the surplus.
        assert!(p.n_surface_delivery + p.n_leaching <= 1.0);
    }

    #[test]
    fn road_salt_only_when_cold_and_scales_with_road_length() {
        let p = SourceParams::default();
        let u = unit();
        let cold = unit_day(&u, &p, 1.0, 2.0, -3.0).to_river.tds_g;
        let warm = unit_day(&u, &p, 1.0, 2.0, 8.0).to_river.tds_g;
        assert_eq!(warm, 0.0);
        assert!((cold - 10.0 * 1000.0 * 7.0 * 10.0).abs() < 1e-6);
        let mut u2 = u.clone();
        u2.salted_road_km = 20.0;
        assert!((unit_day(&u2, &p, 1.0, 2.0, -3.0).to_river.tds_g - 2.0 * cold).abs() < 1e-6);
    }

    #[test]
    fn heavy_rain_bypass_raises_pathogen_load() {
        let p = SourceParams {
            bypass_share: 0.1,
            ..SourceParams::default()
        };
        let u = unit();
        let calm = unit_day(&u, &p, 2.0, 2.0, 10.0).to_river;
        let storm = unit_day(&u, &p, 30.0, 2.0, 10.0).to_river;
        assert!(storm.fc_cfu > 5.0 * calm.fc_cfu);
        // Storm-water measures scale the overflow: none left, the storm day is as calm.
        let separated = UnitSources {
            overflow_factor: 0.0,
            ..u.clone()
        };
        let sep = unit_day(&separated, &p, 30.0, 2.0, 10.0).to_river;
        assert!((sep.fc_cfu - calm.fc_cfu).abs() < 1e-6 * calm.fc_cfu.max(1.0));
        let half = UnitSources {
            overflow_factor: 0.5,
            ..u.clone()
        };
        let h = unit_day(&half, &p, 30.0, 2.0, 10.0).to_river.fc_cfu;
        assert!((h - 0.5 * (storm.fc_cfu + calm.fc_cfu)).abs() < 1e-6 * storm.fc_cfu);
    }

    #[test]
    fn deposition_is_optional() {
        let mut p = SourceParams::default();
        let u = unit();
        let off = unit_day(&u, &p, 2.0, 2.0, 10.0);
        p.deposition_n = 10.0;
        let on = unit_day(&u, &p, 2.0, 2.0, 10.0);
        assert!(on.leaching_n_g > off.leaching_n_g);
        assert!(on.to_river.n_g > off.to_river.n_g);
    }

    /// The Austrian MONERIS law, hand-computed for weakly permeable loose rock (k1 68,561.63, k2 -1.96, b 0.64),
    /// 25 kg N/ha and 173 mm: potential 14.45 mg N/L, seepage 25^0.85 x 100 / 173 = 8.92, base flow
    /// 14.45^0.64 / (1 + 2.813) = 1.449.
    #[test]
    fn the_subsurface_loss_follows_the_austrian_moneris_law() {
        let mut loss = SubsurfaceLoss {
            water_mm: 173.0,
            soil_exponent: 0.85,
            k1: 68_561.63,
            k2: -1.96,
            b: 0.64,
            seepage_share: 0.0,
        };
        let [seepage, base_flow] = loss.concentrations(25.0);
        assert!((seepage - 8.92).abs() < 0.01, "{seepage}");
        assert!((base_flow - 1.449).abs() < 0.01, "{base_flow}");
        assert!((loss.load_kg_ha(25.0) - base_flow * 1.73).abs() < 1e-9);
        loss.seepage_share = 1.0;
        assert!((loss.load_kg_ha(25.0) - seepage * 1.73).abs() < 1e-9);
        assert_eq!(loss.load_kg_ha(0.0), 0.0);
        // Never more than the surplus, also where the exponent would raise it.
        assert!(loss.load_kg_ha(0.5) <= 0.5 + 1e-12);
        // In a unit the law replaces the leaching share.
        let u = UnitSources {
            subsurface_loss: Some(loss),
            ..unit()
        };
        let p = SourceParams::default();
        let day = unit_day(&u, &p, 2.0, 2.0, 10.0);
        let surplus = (100.0 * 40.0 + 400.0 * 25.0) / 2000.0;
        let want = loss.load_kg_ha(surplus) * 2000.0 * 1000.0 / 365.0;
        assert!((day.leaching_n_g - want).abs() < 1e-6 * want);
    }

    /// A balance that counts the deposition of the farmland gets none on top; the other land takes its own
    /// value where one is given (hand-computed: 1,500 ha of other land, 500 ha of farmland).
    #[test]
    fn deposition_is_not_counted_twice_on_farmland() {
        let mut p = SourceParams {
            deposition_n: 10.0,
            ..SourceParams::default()
        };
        let mut u = unit();
        assert_eq!(u.deposition_kg(&p), 20_000.0);
        p.deposition_on_farmland = false;
        assert_eq!(u.deposition_kg(&p), 15_000.0);
        u.other_deposition_n = Some(18.0);
        assert_eq!(u.deposition_kg(&p), 27_000.0);
        p.deposition_on_farmland = true;
        assert_eq!(u.deposition_kg(&p), 32_000.0);
        // Leaching: (surplus x 0.3 + deposition x 0.25) / 365.
        let day = unit_day(&u, &p, 2.0, 2.0, 10.0);
        let surplus_kg = 100.0 * 40.0 + 400.0 * 25.0;
        let want = (surplus_kg * 0.3 + 32_000.0 * 0.25) * 1000.0 / 365.0;
        assert!((day.leaching_n_g - want).abs() < 1e-6 * want);
    }

    #[test]
    fn level_parser_accepts_hydrowaste_names() {
        assert_eq!(
            TreatmentLevel::parse("Advanced"),
            Some(TreatmentLevel::Advanced)
        );
        assert_eq!(
            TreatmentLevel::parse("secondary"),
            Some(TreatmentLevel::Secondary)
        );
        assert_eq!(TreatmentLevel::parse("xyz"), None);
        assert!(
            unit_day(&unit(), &SourceParams::default(), 1.0, 1.0, 5.0)
                .to_river
                .is_valid()
        );
    }

    #[test]
    fn buffers_drains_and_peat_change_the_nitrogen_paths() {
        let p = SourceParams::default();
        let base = unit_day(&unit(), &p, 3.0, 1.0, 10.0);
        // Strips hold back half of the surface delivery of the fields.
        let strips = UnitSources {
            buffer_n_retention: 0.5,
            buffer_p_retention: 0.5,
            ..unit()
        };
        let b = unit_day(&strips, &p, 3.0, 1.0, 10.0);
        assert!(b.to_river.n_g < base.to_river.n_g && b.to_river.p_g < base.to_river.p_g);
        assert_eq!(b.leaching_n_g, base.leaching_n_g);
        // Drains move leaching to the river; the total nitrogen is unchanged.
        let drained = UnitSources {
            drained_leaching_share: 0.4,
            ..unit()
        };
        let d = unit_day(&drained, &p, 3.0, 1.0, 10.0);
        assert!(d.leaching_n_g < base.leaching_n_g);
        let total = |x: &UnitDay| x.to_river.n_g + x.leaching_n_g;
        assert!((total(&d) - total(&base)).abs() < 1e-6 * total(&base));
        // Drained peat adds its mineralised nitrogen to the leaching.
        let peat = UnitSources {
            peat_n_kg_year: 365.0,
            ..unit()
        };
        let q = unit_day(&peat, &p, 3.0, 1.0, 10.0);
        assert!((q.leaching_n_g - base.leaching_n_g - 1000.0).abs() < 1e-6);
    }
}
