//! Soil erosion, sediment delivery, transport along the reaches and deposition in lakes and
//! reservoirs (roadmap item 16, `docs/modules/sediment.md`).
//!
//! Per unit and day:
//!
//! 1. **Soil loss** of the land by RUSLE at a daily step, `A = R K LS C P` ([`rusle`]): the daily
//!    erosivity `R` from the day's rain ([`rusle::daily_erosivity`]; no erosion under a snow cover
//!    or from snowfall), the static product `K LS` of every land-cover group of the unit (mean over
//!    its cells on the terrain grid, [`terrain`]), the cover factor `C` of the group (lowered on
//!    cropland by the soil-care programme), the practice factor `P`. Compaction of the fields raises
//!    K through the permeability term of the erodibility nomograph. The group shares follow the
//!    land-cover layer when the basin has one (land-use change acts here), else the shares of the
//!    reference map.
//! 2. **Delivery** to the reach: the same sum with `K LS SDR` (the connectivity-based delivery
//!    ratio of every cell, Borselli et al. 2008 and Vigiak et al. 2012). The karst share of the unit
//!    keeps its sediment underground (sinks and fissures), wetlands keep a share of what drains
//!    through them; glacier runoff adds glacial flour at a fixed concentration.
//! 3. **Transport** through the reach network (upstream first): every reach is a mixed box of
//!    suspended mass with a transport capacity, the simplified Bagnold stream power form of SWAT
//!    (Neitsch et al. 2011, SWAT Theoretical Documentation 2009, section 7:2.2): the concentration
//!    above `c_max = c_sp v^sp_exp` deposits on the bed, a concentration below it takes up the
//!    deposited bed sediment first and then erodes the channel by the channel erodibility. The
//!    velocity is the mean velocity of the downstream hydraulic geometry at the reach's mean flow
//!    (Moody and Troutman 2002) times `(Q / Q_mean)^0.34` at the station (Leopold and Maddock 1953). Water going onto a floodplain or polder leaves its sediment there;
//!    intakes take it with the water.
//! 4. **Lakes and reservoirs**: a mixed box whose settling rate gives the trap efficiency of the
//!    Brune curve in the form of Voeroesmarty et al. (1997) for the residence time of the water body;
//!    the settled mass fills a reservoir at the dry bulk density of the deposits
//!    (`lakes::Reservoir::deposit_sediment`), so the capacity loss follows the catchment instead of
//!    the fixed rate.
//!
//! Units: sediment mass in t (dry), concentrations in mg/L (= g/m3) at the interface and t/m3
//! inside, water in m3, erosivity in MJ mm ha-1 h-1, K in t ha h ha-1 MJ-1 mm-1, areas in km2 and
//! ha, days. The module changes no water: it follows the volumes of the river step.

pub mod channel;
pub mod rusle;
pub mod terrain;

use std::collections::BTreeMap;

use crate::lakes::Waterbody;
use crate::landcover::LandCover;
use crate::quality::mixed_box_step;
use crate::river::{RiverDay, RiverNetwork, upstream_areas};

const DAY_S: f64 = 86_400.0;

/// Water volume below which a reach counts as dry (its sediment settles on the bed), m3.
const DRY_REACH_M3: f64 = 1.0e-3;

/// Transport along the reaches.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransportParams {
    /// `c_sp` of `c_max = c_sp v^sp_exp`, t/m3 at 1 m/s (SWAT `SPCON`, 0.0001 to 0.01).
    pub c_sp: f64,
    /// `sp_exp` (SWAT `SPEXP`, 1 to 2).
    pub sp_exp: f64,
    /// At-a-station exponent of velocity on discharge (Leopold and Maddock 1953: 0.34).
    pub velocity_exponent: f64,
    /// Channel erodibility times channel cover (SWAT `K_CH C_CH`, 0 to 1): share of the unused
    /// capacity taken from the channel itself once the deposited bed sediment is gone, in a reach
    /// of the reference gradient; it scales with the reach gradient (the slope in the bed shear
    /// stress `rho g R S` that drives channel erosion), so steep torrents erode their beds and
    /// banks and large lowland rivers hardly.
    pub channel_erodibility: f64,
    /// Reference channel gradient of `channel_erodibility`, m/m.
    pub reference_slope: f64,
    /// Discharge at which the bed and banks start to erode, as a multiple of the mean flow: the
    /// channel erodes in proportion to the excess shear stress `tau / tau_c - 1` (the excess-shear
    /// form of cohesive bank erosion, Partheniades 1965; Hanson and Simon 2001), with the shear
    /// stress growing with the depth, `h ~ Q^0.4` (Leopold and Maddock 1953), so that `tau / tau_c =
    /// (Q / Q_c)^0.4`.
    pub critical_flow_ratio: f64,
    /// Specific discharge that starts the running mean flow of a reach, mm per day over its
    /// upstream area; the mean then follows the simulated flow.
    pub start_runoff_mm_day: f64,
    /// Time scale of the running mean flow, days.
    pub mean_flow_days: f64,
    /// Share of what the run-of-river impoundments settle that stays on the reach bed, where
    /// floods take it up again (drawdown flushing); the rest is deposited for good. 0..1.
    pub impoundment_bed_share: f64,
    /// What the banks and side slopes hand to a stream, if that limits it.
    #[serde(default)]
    pub supply: channel::ChannelSupply,
}

impl Default for TransportParams {
    fn default() -> Self {
        Self {
            c_sp: 1.0e-4,
            sp_exp: 1.5,
            velocity_exponent: 0.34,
            channel_erodibility: 0.0,
            reference_slope: 0.01,
            critical_flow_ratio: 2.0,
            start_runoff_mm_day: 1.5,
            mean_flow_days: 365.0,
            impoundment_bed_share: 0.0,
            supply: channel::ChannelSupply::default(),
        }
    }
}

/// Coefficients of the sediment layer (`regions/common/sediment.toml`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SedimentParams {
    pub erosivity: rusle::ErosivityParams,
    /// Snow water equivalent above which the ground is protected (no erosion), mm.
    pub snow_cover_mm: f64,
    /// Cover-management factor C per land-cover group.
    pub cover: BTreeMap<String, f64>,
    /// Support-practice factor P per group (1 if absent).
    pub practice: BTreeMap<String, f64>,
    /// Group whose C the soil-care programme lowers, and the factor on its C at full enrolment.
    pub care_group: String,
    pub care_cover_factor: f64,
    /// Permeability classes of the erodibility nomograph per unit of compaction (0..1).
    pub compaction_classes: f64,
    /// Share of the sediment delivered from the karst part of a unit that stays underground.
    pub karst_retention: f64,
    /// Share of the sediment in the water draining through a wetland that settles there.
    pub wetland_trap: f64,
    /// Suspended sediment in glacier runoff, mg/L.
    pub glacier_ssc_mg_l: f64,
    /// Land-cover groups whose delivery passes the riparian buffer strips of a unit (the fields).
    pub buffer_groups: Vec<String>,
    pub transport: TransportParams,
    /// Dry bulk density of lake and reservoir deposits, t/m3.
    pub deposit_density_t_m3: f64,
    /// Suspended sediment per turbidity unit, mg/L per NTU.
    pub ssc_per_ntu: f64,
    /// Turbidity of karst springs after storms ([`SpringTurbidity`]).
    pub spring: SpringTurbidity,
}

/// Event turbidity of karst springs: water that reaches the spring quickly through the conduits
/// after heavy rain carries sediment flushed from the sinks and resuspended in the conduits, so
/// the spring turns turbid when its discharge rises well above its mean, and clears in the
/// recession. `NTU = base + per_excess * max(0, Q / Q_mean - threshold)`, at most `max_ntu`
/// (`Q_mean` a running mean of the spring discharge).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpringTurbidity {
    pub base_ntu: f64,
    pub threshold: f64,
    pub per_excess_ntu: f64,
    pub max_ntu: f64,
}

impl Default for SpringTurbidity {
    fn default() -> Self {
        Self {
            base_ntu: 0.1,
            threshold: 2.0,
            per_excess_ntu: 2.0,
            max_ntu: 50.0,
        }
    }
}

impl Default for SedimentParams {
    fn default() -> Self {
        let cover = [
            ("forest", 0.001),
            ("shrub", 0.03),
            ("grass", 0.04),
            ("crop", 0.23),
            ("wetland", 0.0),
            ("built", 0.0),
            ("bare", 0.2),
            ("water", 0.0),
            ("ice", 0.0),
        ];
        Self {
            erosivity: rusle::ErosivityParams::default(),
            snow_cover_mm: 5.0,
            cover: cover.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            practice: BTreeMap::new(),
            care_group: "crop".into(),
            care_cover_factor: 0.7,
            compaction_classes: 2.0,
            karst_retention: 1.0,
            wetland_trap: 0.7,
            glacier_ssc_mg_l: 0.0,
            buffer_groups: vec!["crop".into(), "grass".into()],
            transport: TransportParams::default(),
            deposit_density_t_m3: 1.1,
            ssc_per_ntu: 1.5,
            spring: SpringTurbidity::default(),
        }
    }
}

impl SedimentParams {
    /// Reads `[erosivity]`, `[soil]`, `[cover]`, `[practice]`, `[delivery]`, `[transport]` and
    /// `[deposits]` of a sediment table; missing keys keep their defaults. Every number of the
    /// table is a plain number (sources and status are comments in the file).
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut p = Self::default();
        let num = |table: &str, key: &str, slot: &mut f64| -> Result<(), String> {
            let Some(v) = root
                .get(table)
                .and_then(toml::Value::as_table)
                .and_then(|t| t.get(key))
            else {
                return Ok(());
            };
            *slot = v
                .as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or(format!("sediment table: {table}.{key} is not a number"))?;
            Ok(())
        };
        let e = &mut p.erosivity;
        num("erosivity", "alpha_warm", &mut e.alpha_warm)?;
        num("erosivity", "alpha_cool", &mut e.alpha_cool)?;
        num("erosivity", "beta", &mut e.beta)?;
        num("erosivity", "threshold_mm", &mut e.threshold_mm)?;
        let (mut ws, mut we) = (f64::from(e.warm_start_doy), f64::from(e.warm_end_doy));
        num("erosivity", "warm_start_doy", &mut ws)?;
        num("erosivity", "warm_end_doy", &mut we)?;
        e.warm_start_doy = ws as u32;
        e.warm_end_doy = we as u32;
        num("erosivity", "snow_cover_mm", &mut p.snow_cover_mm)?;
        num("soil", "compaction_classes", &mut p.compaction_classes)?;
        num("soil", "care_cover_factor", &mut p.care_cover_factor)?;
        num("delivery", "karst_retention", &mut p.karst_retention)?;
        num("delivery", "wetland_trap", &mut p.wetland_trap)?;
        num("delivery", "glacier_ssc_mg_l", &mut p.glacier_ssc_mg_l)?;
        let t = &mut p.transport;
        num("transport", "c_sp", &mut t.c_sp)?;
        num("transport", "sp_exp", &mut t.sp_exp)?;
        num("transport", "velocity_exponent", &mut t.velocity_exponent)?;
        num(
            "transport",
            "channel_erodibility",
            &mut t.channel_erodibility,
        )?;
        num("transport", "reference_slope", &mut t.reference_slope)?;
        num(
            "transport",
            "critical_flow_ratio",
            &mut t.critical_flow_ratio,
        )?;
        num(
            "transport",
            "start_runoff_mm_day",
            &mut t.start_runoff_mm_day,
        )?;
        num("transport", "mean_flow_days", &mut t.mean_flow_days)?;
        num(
            "transport",
            "impoundment_bed_share",
            &mut t.impoundment_bed_share,
        )?;
        num(
            "channel_supply",
            "t_per_km_year",
            &mut t.supply.t_per_km_year,
        )?;
        num("channel_supply", "stock_years", &mut t.supply.stock_years)?;
        num("deposits", "density_t_m3", &mut p.deposit_density_t_m3)?;
        num("deposits", "ssc_per_ntu", &mut p.ssc_per_ntu)?;
        let k = &mut p.spring;
        num("karst_springs", "base_ntu", &mut k.base_ntu)?;
        num("karst_springs", "threshold", &mut k.threshold)?;
        num("karst_springs", "per_excess_ntu", &mut k.per_excess_ntu)?;
        num("karst_springs", "max_ntu", &mut k.max_ntu)?;
        if let Some(g) = root
            .get("soil")
            .and_then(|t| t.get("care_group"))
            .and_then(toml::Value::as_str)
        {
            p.care_group = g.to_string();
        }
        if let Some(list) = root
            .get("delivery")
            .and_then(|t| t.get("buffer_groups"))
            .and_then(toml::Value::as_array)
        {
            p.buffer_groups = list
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
        for (name, slot) in [("cover", &mut p.cover), ("practice", &mut p.practice)] {
            if let Some(t) = root.get(name).and_then(toml::Value::as_table) {
                for (k, v) in t {
                    let x = v
                        .as_float()
                        .or_else(|| v.as_integer().map(|i| i as f64))
                        .ok_or(format!("sediment table: {name}.{k} is not a number"))?;
                    slot.insert(k.clone(), x);
                }
            }
        }
        p.validate()?;
        Ok(p)
    }

    fn validate(&self) -> Result<(), String> {
        let unit = |x: f64| (0.0..=1.0).contains(&x);
        if self
            .cover
            .values()
            .chain(self.practice.values())
            .any(|&x| !unit(x))
        {
            return Err("sediment table: C and P must lie in 0..1".into());
        }
        if !(unit(self.care_cover_factor)
            && unit(self.karst_retention)
            && unit(self.wetland_trap)
            && unit(self.transport.channel_erodibility))
        {
            return Err("sediment table: shares must lie in 0..1".into());
        }
        if self.deposit_density_t_m3 <= 0.0 || self.ssc_per_ntu <= 0.0 || self.transport.c_sp < 0.0
        {
            return Err(
                "sediment table: density, turbidity ratio and c_sp must be positive".into(),
            );
        }
        Ok(())
    }

    fn cover_of(&self, group: &str) -> f64 {
        self.cover.get(group).copied().unwrap_or(0.0)
    }

    fn practice_of(&self, group: &str) -> f64 {
        self.practice.get(group).copied().unwrap_or(1.0)
    }
}

/// Static erosion factors of one land-cover group in a unit.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroupRow {
    /// Share of the unit's land cells in the group on the reference map.
    pub share: f64,
    /// Mean `K LS` and `K LS SDR` of the group's cells.
    pub kls: f64,
    pub klsd: f64,
}

/// Static erosion factors of a unit (`sediment/units.csv` of a package).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitFactors {
    /// Per land-cover group.
    pub groups: BTreeMap<String, GroupRow>,
    /// Mean over all land cells (stands in for a group the reference map lacks).
    pub all: GroupRow,
    /// Mean soil erodibility K of the land cells, t ha h ha-1 MJ-1 mm-1.
    pub k: f64,
    /// Gradient of the unit's reach, m/m (column `channel_slope`; 0 where absent).
    pub channel_slope: f64,
    /// Sediment supply factor of the unit's rocks on the channel erosion (column
    /// `lithology_factor`, the lithology factor L of the BQART model; 1 where absent).
    pub lithology_factor: f64,
    /// Length of the streams of the unit, km, and the share of their cells beside fields
    /// (columns `stream_km`, `field_bank_share`; riparian strips, `crate::land_levers`).
    pub stream_km: f64,
    pub field_bank_share: f64,
    /// Run-of-river impoundments on the unit's reach: their total length, km, and number
    /// (columns `impounded_km`, `impoundments`; 0 where absent).
    pub impounded_km: f64,
    pub impoundments: f64,
    /// Length, km, and total volume, m3, of the impoundments with a published volume (columns
    /// `published_km`, `published_m3`; 0 for none).
    pub published_km: f64,
    pub published_m3: f64,
}

impl UnitFactors {
    fn row(&self, group: &str) -> &GroupRow {
        self.groups.get(group).unwrap_or(&self.all)
    }
}

/// Reads the unit table `unit,group,share,kls,klsd,k[,channel_slope][,lithology_factor]` (group
/// `all` for the unit mean) for `units` units; units without rows get no erosion.
pub fn parse_units(text: &str, units: usize) -> Result<Vec<UnitFactors>, String> {
    let mut out = vec![UnitFactors::default(); units];
    let mut lines = text.lines();
    let header: Vec<&str> = lines
        .next()
        .ok_or("sediment units: empty")?
        .split(',')
        .map(str::trim)
        .collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("sediment units: no column {name}"))
    };
    let (cu, cg, cs, ck, cd, ckk) = (
        col("unit")?,
        col("group")?,
        col("share")?,
        col("kls")?,
        col("klsd")?,
        col("k")?,
    );
    for (n, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let num = |c: usize| -> Result<f64, String> {
            f.get(c)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("sediment units line {}: bad number", n + 2))
        };
        let unit = num(cu)? as usize;
        if unit >= units {
            return Err(format!(
                "sediment units line {}: unit {unit} not in basin",
                n + 2
            ));
        }
        let row = GroupRow {
            share: num(cs)?,
            kls: num(ck)?,
            klsd: num(cd)?,
        };
        let group = f.get(cg).copied().unwrap_or("").to_string();
        if group == "all" {
            out[unit].all = row;
            out[unit].k = num(ckk)?;
            if let Some(c) = header.iter().position(|h| *h == "channel_slope") {
                out[unit].channel_slope = num(c)?;
            }
            out[unit].lithology_factor = match header.iter().position(|h| *h == "lithology_factor")
            {
                Some(c) => num(c)?,
                None => 1.0,
            };
            if let Some(c) = header.iter().position(|h| *h == "stream_km") {
                out[unit].stream_km = num(c)?;
            }
            if let Some(c) = header.iter().position(|h| *h == "field_bank_share") {
                out[unit].field_bank_share = num(c)?;
            }
            if let Some(c) = header.iter().position(|h| *h == "impounded_km") {
                out[unit].impounded_km = num(c)?;
            }
            if let Some(c) = header.iter().position(|h| *h == "impoundments") {
                out[unit].impoundments = num(c)?;
            }
            if let Some(c) = header.iter().position(|h| *h == "published_km") {
                out[unit].published_km = num(c)?;
            }
            if let Some(c) = header.iter().position(|h| *h == "published_m3") {
                out[unit].published_m3 = num(c)?;
            }
        } else {
            out[unit].groups.insert(group, row);
        }
    }
    Ok(out)
}

/// Sediment rating of a boundary inflow: suspended sediment `a (Q / Q_mean)^b` mg/L of the water
/// entering the reach from outside the model (a cut point of the country model).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoundaryRating {
    pub a_mg_l: f64,
    pub b: f64,
    /// Mean discharge of the inflow, m3/s.
    pub q_mean_m3s: f64,
}

impl BoundaryRating {
    /// Suspended sediment of the inflow at `q_m3s`, mg/L.
    pub fn ssc_mg_l(&self, q_m3s: f64) -> f64 {
        if q_m3s <= 0.0 || self.q_mean_m3s <= 0.0 {
            return 0.0;
        }
        self.a_mg_l * (q_m3s / self.q_mean_m3s).powf(self.b)
    }
}

/// Reads `name,reach,a_mg_l,b,q_mean_m3s[,source]` into one optional rating per reach.
pub fn parse_boundary_ratings(
    text: &str,
    reaches: usize,
) -> Result<Vec<Option<BoundaryRating>>, String> {
    let mut out = vec![None; reaches];
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines
        .next()
        .ok_or("sediment boundaries: empty")?
        .split(',')
        .map(str::trim)
        .collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("sediment boundaries: no column {name}"))
    };
    let (cr, ca, cb, cq) = (col("reach")?, col("a_mg_l")?, col("b")?, col("q_mean_m3s")?);
    for line in lines {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let num = |c: usize| -> Result<f64, String> {
            f.get(c)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("sediment boundaries: bad number in {line:?}"))
        };
        let reach = num(cr)? as usize;
        if reach >= reaches {
            return Err(format!(
                "sediment boundaries: reach {reach} not in the basin"
            ));
        }
        out[reach] = Some(BoundaryRating {
            a_mg_l: num(ca)?,
            b: num(cb)?,
            q_mean_m3s: num(cq)?,
        });
    }
    Ok(out)
}

/// Least-squares rating `ln C = ln a + b ln(Q / Q_mean)` of daily loads (t) and discharges (m3/s)
/// with Duan's smearing correction of the back-transformed mean (Ferguson 1986, Water Resources
/// Research 22, 74-76): returns the rating and the number of days used (days with both positive).
pub fn fit_rating(load_t: &[f64], q_m3s: &[f64]) -> Option<(BoundaryRating, usize)> {
    let pairs: Vec<(f64, f64)> = load_t
        .iter()
        .zip(q_m3s)
        .filter(|(l, q)| l.is_finite() && q.is_finite() && **l > 0.0 && **q > 0.0)
        .map(|(l, q)| (*q, l / (q * DAY_S) * 1e6))
        .collect();
    if pairs.len() < 30 {
        return None;
    }
    let q_mean = pairs.iter().map(|p| p.0).sum::<f64>() / pairs.len() as f64;
    let xs: Vec<f64> = pairs.iter().map(|p| (p.0 / q_mean).ln()).collect();
    let ys: Vec<f64> = pairs.iter().map(|p| p.1.ln()).collect();
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    let b = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    let ln_a = my - b * mx;
    let smear = xs
        .iter()
        .zip(&ys)
        .map(|(x, y)| (y - ln_a - b * x).exp())
        .sum::<f64>()
        / n;
    Some((
        BoundaryRating {
            a_mg_l: ln_a.exp() * smear,
            b,
            q_mean_m3s: q_mean,
        },
        pairs.len(),
    ))
}

/// Inputs of one day per unit, from the basin step.
#[derive(Clone, Debug, Default)]
pub struct UnitInput {
    /// Liquid rain on the land of each unit as a gauge measures it (without the catch correction), mm.
    pub rain_mm: Vec<f64>,
    /// Snow water equivalent on the ground, mm.
    pub snow_mm: Vec<f64>,
    /// Share of each unit that is soil (no glacier, wetland or lake), 0..1.
    pub land_share: Vec<f64>,
    /// Karst share of each unit.
    pub karst_share: Vec<f64>,
    /// Share of each unit's runoff that drains through its wetland.
    pub wetland_capture: Vec<f64>,
    /// Glacier runoff of each unit, m3.
    pub glacier_runoff_m3: Vec<f64>,
    /// Compaction of the fields of each unit (0..1) and the reference of the calibration.
    pub compaction: Vec<f64>,
    pub compaction_reference: f64,
    /// Water entering each reach from outside the model (boundary inflows), m3.
    pub boundary_m3: Vec<f64>,
    /// Karst spring discharge of each unit, mm per day over its karst area (empty without karst).
    pub spring_mm: Vec<f64>,
}

/// Results of one day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SedimentDay {
    /// Rainfall erosivity of the day on each unit, MJ mm ha-1 h-1 (0 under snow).
    pub erosivity: Vec<f64>,
    /// Soil eroded on the land of each unit, t.
    pub eroded_t: Vec<f64>,
    /// Sediment reaching each reach from its own unit (land, glacier), t.
    pub delivered_t: Vec<f64>,
    /// Suspended sediment of the water leaving each reach (the lake where there is one), mg/L.
    pub ssc_mg_l: Vec<f64>,
    /// Suspended sediment leaving each reach downstream, t.
    pub outflow_t: Vec<f64>,
    /// Sediment settled in the lake or reservoir of each reach, t.
    pub lake_deposit_t: Vec<f64>,
    /// Turbidity of the karst springs of each unit, NTU (0 without karst).
    pub spring_ntu: Vec<f64>,
}

/// Cumulative budget of the layer since it was built (or since [`SedimentLayer::reset_budget`]),
/// t. Sources: `delivered + glacier + channel`; sinks and storage: everything else.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Budget {
    pub eroded: f64,
    pub hillslope_delivered: f64,
    pub karst_retained: f64,
    pub wetland_trapped: f64,
    /// Into the reaches from the land and the glaciers.
    pub delivered: f64,
    pub glacier: f64,
    pub channel: f64,
    /// Sediment of the boundary inflows.
    pub boundary: f64,
    pub exported: f64,
    pub withdrawn: f64,
    pub floodplain: f64,
    pub lake_deposit: f64,
    /// Settled in run-of-river impoundments.
    pub impounded: f64,
    /// Reservoir volume filled by deposits, m3.
    pub reservoir_fill_m3: f64,
}

/// Season sums per unit and reach for the game.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SedimentSeason {
    pub days: u32,
    pub eroded_t: Vec<f64>,
    pub delivered_t: Vec<f64>,
    /// Sum of the daily suspended sediment of each reach (mean = sum / days) and its maximum, mg/L.
    pub ssc_sum: Vec<f64>,
    pub ssc_max: Vec<f64>,
    pub outflow_t: Vec<f64>,
    pub lake_deposit_t: Vec<f64>,
}

impl SedimentSeason {
    fn new(n: usize) -> Self {
        Self {
            days: 0,
            eroded_t: vec![0.0; n],
            delivered_t: vec![0.0; n],
            ssc_sum: vec![0.0; n],
            ssc_max: vec![0.0; n],
            outflow_t: vec![0.0; n],
            lake_deposit_t: vec![0.0; n],
        }
    }

    /// Mean suspended sediment of reach `i` over the season, mg/L.
    pub fn ssc_mean(&self, i: usize) -> f64 {
        if self.days == 0 {
            0.0
        } else {
            self.ssc_sum[i] / f64::from(self.days)
        }
    }
}

/// Sediment state of a basin.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SedimentLayer {
    pub params: SedimentParams,
    pub units: Vec<UnitFactors>,
    /// Suspended sediment in the water of each reach (without its lake), t.
    pub reach_t: Vec<f64>,
    /// Sediment deposited on the bed of each reach that floods can take up again, t.
    pub bed_t: Vec<f64>,
    /// Suspended sediment in the lake or reservoir of each reach, t.
    pub lake_t: Vec<f64>,
    /// Running mean flow through each reach and into its water body, m3 per day.
    pub mean_flow_m3d: Vec<f64>,
    pub mean_body_inflow_m3d: Vec<f64>,
    /// Running means of the suspended mass of each water body, t, and of its product with the
    /// outflow, t m3 per day: their ratio is the outflow the suspended sediment meets.
    pub mean_body_mass_t: Vec<f64>,
    pub mean_body_mass_flow: Vec<f64>,
    /// Running mean storage of each reservoir, m3.
    pub mean_body_volume_m3: Vec<f64>,
    /// Volume of the run-of-river impoundments of each unit filled by deposits, m3.
    pub impounded_fill_m3: Vec<f64>,
    /// Share of the care group's area of each unit under the soil-care programme (0..1).
    pub soil_care: Vec<f64>,
    /// Share of the sediment delivered from the fields of each unit that riparian buffer strips
    /// hold back (`crate::land_levers::LeverParams::buffer_retention`), 0..1.
    pub buffer_trap: Vec<f64>,
    /// Sediment rating of the boundary inflow of each reach (`None`: clear water).
    pub boundary: Vec<Option<BoundaryRating>>,
    /// Running mean karst spring discharge of each unit, mm per day.
    pub spring_mean_mm: Vec<f64>,
    pub budget: Budget,
    season: SedimentSeason,
    /// Loose material on the banks and the bed of each reach that floods can erode, t (only with a
    /// limited supply, [`channel::ChannelSupply`]; empty before the first day).
    #[serde(default)]
    pub channel_t: Vec<f64>,
    /// Sediment in the water that transfer tunnels and canals took yesterday, by the reach it arrives in today, t (empty
    /// without one).
    #[serde(default)]
    pub diverted_t: Vec<f64>,
}

impl SedimentLayer {
    /// Layer for `network` with the unit factors; the running mean flows start at the start
    /// runoff of the transport parameters.
    pub fn new(params: SedimentParams, units: Vec<UnitFactors>, network: &RiverNetwork) -> Self {
        let n = network.reaches.len();
        assert_eq!(units.len(), n, "one row of factors per unit");
        let start = params.transport.start_runoff_mm_day;
        let mean_flow_m3d: Vec<f64> = upstream_areas(&network.reaches)
            .iter()
            .map(|a| (start * a * 1000.0).max(1.0))
            .collect();
        Self {
            params,
            units,
            reach_t: vec![0.0; n],
            bed_t: vec![0.0; n],
            lake_t: vec![0.0; n],
            mean_body_inflow_m3d: mean_flow_m3d.clone(),
            mean_flow_m3d,
            impounded_fill_m3: vec![0.0; n],
            mean_body_mass_t: vec![0.0; n],
            mean_body_mass_flow: vec![0.0; n],
            mean_body_volume_m3: vec![0.0; n],
            soil_care: vec![0.0; n],
            buffer_trap: vec![0.0; n],
            boundary: vec![None; n],
            spring_mean_mm: vec![f64::NAN; n],
            budget: Budget::default(),
            season: SedimentSeason::new(n),
            channel_t: Vec::new(),
            diverted_t: Vec::new(),
        }
    }

    /// Sediment stored in reaches, beds and lakes (not the deposits), t.
    pub fn stored_t(&self) -> f64 {
        self.reach_t
            .iter()
            .chain(&self.bed_t)
            .chain(&self.lake_t)
            .chain(&self.diverted_t)
            .sum()
    }

    /// Clears the budget and the season (after a spin-up), keeping the state.
    pub fn reset_budget(&mut self) {
        self.budget = Budget::default();
        self.season = SedimentSeason::new(self.reach_t.len());
    }

    /// The season so far, and a fresh one.
    pub fn take_season(&mut self) -> SedimentSeason {
        std::mem::replace(&mut self.season, SedimentSeason::new(self.reach_t.len()))
    }

    /// The season so far.
    pub fn season(&self) -> &SedimentSeason {
        &self.season
    }

    /// Group shares of the land of unit `u` and their compaction exposure: from the land-cover
    /// layer when there is one, else from the reference map of the factors.
    fn group_shares(&self, u: usize, cover: Option<&LandCover>) -> Vec<(String, f64, f64)> {
        let default_exposure = |g: &str| {
            if g == self.params.care_group {
                1.0
            } else {
                0.0
            }
        };
        match cover {
            Some(lc) => {
                let mut by: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
                for (class, &s) in lc.classes().iter().zip(lc.shares(u)) {
                    if !class.land || s <= 0.0 {
                        continue;
                    }
                    let e = by.entry(class.group.as_str()).or_default();
                    e.0 += s;
                    e.1 += s * class.compaction_exposure;
                }
                let total: f64 = by.values().map(|v| v.0).sum();
                by.into_iter()
                    .map(|(g, (s, e))| {
                        let share = if total > 0.0 { s / total } else { 0.0 };
                        (g.to_string(), share, if s > 0.0 { e / s } else { 0.0 })
                    })
                    .collect()
            }
            None => self.units[u]
                .groups
                .iter()
                .map(|(g, r)| (g.clone(), r.share, default_exposure(g)))
                .collect(),
        }
    }

    /// Soil eroded on the land of unit `u` and the part delivered towards the river, t per ha of
    /// land, for an erosivity `r` (MJ mm ha-1 h-1) and the compaction `c` against its reference.
    pub fn soil_loss_t_ha(
        &self,
        u: usize,
        r: f64,
        c: f64,
        c_ref: f64,
        cover: Option<&LandCover>,
    ) -> (f64, f64) {
        // Without erosive rain nothing is lost (the usual day: rain below the threshold or snow
        // cover), and the per-group terms are all zero.
        if r <= 0.0 {
            return (0.0, 0.0);
        }
        self.group_loss_t_ha(u, r, c, c_ref, cover)
            .iter()
            .fold((0.0, 0.0), |(a, b), g| (a + g.1 * g.2, b + g.1 * g.3))
    }

    /// Per land-cover group of unit `u`: (group, share of the land, soil loss and delivery in t
    /// per ha of the group) for an erosivity `r`.
    pub fn group_loss_t_ha(
        &self,
        u: usize,
        r: f64,
        c: f64,
        c_ref: f64,
        cover: Option<&LandCover>,
    ) -> Vec<(String, f64, f64, f64)> {
        let p = &self.params;
        let f = &self.units[u];
        let mut out = Vec::new();
        for (g, share, exposure) in self.group_shares(u, cover) {
            let row = f.row(&g);
            let mut cf = p.cover_of(&g);
            if g == p.care_group {
                cf *= 1.0 - self.soil_care[u].clamp(0.0, 1.0) * (1.0 - p.care_cover_factor);
            }
            // Compaction: slower permeability raises K (nomograph term), relative to the soil
            // of the reference period.
            let dk = rusle::permeability_k_shift(p.compaction_classes * exposure * (c - c_ref));
            let kf = if f.k > 0.0 {
                ((f.k + dk) / f.k).max(0.0)
            } else {
                1.0
            };
            let x = r.max(0.0) * cf * p.practice_of(&g) * kf;
            // Riparian strips hold back part of what the fields deliver.
            let strip = if p.buffer_groups.contains(&g) {
                1.0 - self
                    .buffer_trap
                    .get(u)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0)
            } else {
                1.0
            };
            out.push((g, share, x * row.kls, x * row.klsd * strip));
        }
        out
    }

    /// Advances one day after the river step: erosion and delivery per unit, transport through
    /// the reaches of `network` with the volumes of `river`, settling in its water bodies (the
    /// settled volume fills the reservoirs).
    pub fn step(
        &mut self,
        input: &UnitInput,
        cover: Option<&LandCover>,
        river: &RiverDay,
        network: &mut RiverNetwork,
        default_velocity_ms: f64,
        day_of_year: u32,
    ) -> SedimentDay {
        let n = network.reaches.len();
        let mut day = SedimentDay {
            erosivity: vec![0.0; n],
            eroded_t: vec![0.0; n],
            delivered_t: vec![0.0; n],
            ssc_mg_l: vec![0.0; n],
            outflow_t: vec![0.0; n],
            lake_deposit_t: vec![0.0; n],
            spring_ntu: vec![0.0; n],
        };
        // 1-2. Hillslopes.
        for u in 0..n {
            let at = |v: &Vec<f64>| v.get(u).copied().unwrap_or(0.0);
            let snow = at(&input.snow_mm);
            let r = if snow > self.params.snow_cover_mm {
                0.0
            } else {
                rusle::daily_erosivity(at(&input.rain_mm), day_of_year, &self.params.erosivity)
            };
            let land_ha =
                network.reaches[u].area_km2 * 100.0 * at(&input.land_share).clamp(0.0, 1.0);
            let (gross, net) = self.soil_loss_t_ha(
                u,
                r,
                at(&input.compaction),
                input.compaction_reference,
                cover,
            );
            let eroded = gross * land_ha;
            let mut delivered = net * land_ha;
            let karst =
                delivered * at(&input.karst_share).clamp(0.0, 1.0) * self.params.karst_retention;
            delivered -= karst;
            let wetland =
                delivered * at(&input.wetland_capture).clamp(0.0, 1.0) * self.params.wetland_trap;
            delivered -= wetland;
            let glacier =
                at(&input.glacier_runoff_m3).max(0.0) * self.params.glacier_ssc_mg_l * 1e-6;
            // Water from outside the model brings the sediment of its rating.
            let inflow_m3 = at(&input.boundary_m3).max(0.0);
            let boundary = match self.boundary.get(u).copied().flatten() {
                Some(r) if inflow_m3 > 0.0 => r.ssc_mg_l(inflow_m3 / DAY_S) * inflow_m3 * 1e-6,
                _ => 0.0,
            };
            self.budget.boundary += boundary;
            // Karst springs turn turbid when their discharge rises well above its mean.
            if let Some(&q) = input.spring_mm.get(u)
                && at(&input.karst_share) > 0.0
            {
                let mean = &mut self.spring_mean_mm[u];
                if !mean.is_finite() {
                    *mean = q.max(1e-6);
                }
                *mean += (q - *mean) / self.params.transport.mean_flow_days.max(1.0);
                let k = &self.params.spring;
                let excess = (q / mean.max(1e-9) - k.threshold).max(0.0);
                day.spring_ntu[u] = (k.base_ntu + k.per_excess_ntu * excess).min(k.max_ntu);
            }
            let b = &mut self.budget;
            b.eroded += eroded;
            b.hillslope_delivered += net * land_ha;
            b.karst_retained += karst;
            b.wetland_trapped += wetland;
            b.delivered += delivered;
            b.glacier += glacier;
            day.erosivity[u] = r;
            day.eroded_t[u] = eroded;
            day.delivered_t[u] = delivered + glacier + boundary;
        }
        // 3-4. Reaches, upstream first.
        let t = self.params.transport.clone();
        let supply: Vec<f64> = self.units.iter().map(|u| t.supply.yearly_t(u)).collect();
        t.supply.refill(&mut self.channel_t, &supply);
        let mut from_upstream = vec![0.0; n];
        // The water of tunnels and canals arrives a day later (`RiverNetwork::diversions`), its sediment with it.
        let arriving = std::mem::replace(&mut self.diverted_t, vec![0.0; n]);
        let arriving = |i: usize| arriving.get(i).copied().unwrap_or(0.0);
        let order: Vec<usize> = network.order().to_vec();
        for &i in &order {
            let has_body = network.waterbodies[i].is_some();
            let plain_in = river.floodplain_inflow_m3[i];
            let plain_back = river.floodplain_release_m3[i];
            // Water that passed the reach box today (before floodplain and water body).
            let passed = if has_body {
                river.body_inflow_m3[i] + plain_in - plain_back
            } else {
                river.outflow[i] * DAY_S
                    + river.diverted_out_m3[i]
                    + river.withdrawn_m3[i]
                    + plain_in
                    - plain_back
            }
            .max(0.0);
            let kept = if has_body {
                river.storage_end_m3[i] - river.body_storage_end_m3[i]
            } else {
                river.storage_end_m3[i]
            }
            .max(0.0);
            let water = passed + kept;
            let mut mass = self.reach_t[i] + from_upstream[i] + day.delivered_t[i];
            if !has_body {
                mass += arriving(i);
            }
            // Transport capacity at today's flow.
            let q = passed / DAY_S;
            let mean = &mut self.mean_flow_m3d[i];
            *mean += (passed - *mean) / t.mean_flow_days.max(1.0);
            // Mean velocity at the mean flow from the downstream hydraulic geometry of Moody and
            // Troutman (2002; `channel::hydraulic_geometry`), not the routing velocity of the
            // hydrology (an effective parameter of the donor calibrations).
            let q_bar = (*mean / DAY_S).max(1e-3);
            let (w, d) = crate::channel::hydraulic_geometry(q_bar);
            let v_ref = q_bar / (w * d).max(1e-9);
            let _ = default_velocity_ms;
            let v = v_ref
                * (q / (*mean / DAY_S).max(1e-9))
                    .max(0.0)
                    .powf(t.velocity_exponent);
            let c_max = t.c_sp * v.max(0.0).powf(t.sp_exp);
            // A reach losing all its water can keep a denormal remainder (1e-310 m3), whose
            // concentration overflows: below a litre it counts as dry.
            let wet = water > DRY_REACH_M3;
            if wet {
                let c = mass / water;
                if c > c_max {
                    let dep = (c - c_max) * water;
                    self.bed_t[i] += dep;
                    mass -= dep;
                } else {
                    let room = (c_max - c) * water;
                    let up = room.min(self.bed_t[i]);
                    self.bed_t[i] -= up;
                    let gradient = self.units[i].channel_slope / t.reference_slope.max(1e-9);
                    let q_c = t.critical_flow_ratio * self.mean_flow_m3d[i] / DAY_S;
                    let excess = ((q / q_c.max(1e-9)).powf(0.4) - 1.0).max(0.0);
                    let rock = self.units[i].lithology_factor;
                    let channel =
                        (room - up) * (t.channel_erodibility * gradient * excess * rock).min(1.0);
                    let channel = t.supply.take(&mut self.channel_t[i], channel);
                    self.budget.channel += channel;
                    mass += up + channel;
                }
            } else {
                // A dry reach: everything settles.
                self.bed_t[i] += mass;
                mass = 0.0;
            }
            let c = if wet { mass / water } else { 0.0 };
            self.reach_t[i] = c * kept;
            let mut moving = c * passed;
            // Floodplains and polders keep the sediment of the water they take.
            let to_plain = (c * plain_in).min(moving);
            moving -= to_plain;
            self.budget.floodplain += to_plain;
            let water_after_plain = (passed - plain_in + plain_back).max(0.0);
            let share = network
                .waterbody_share
                .get(i)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let leaving = if let Some(body) = network.waterbodies[i].as_mut() {
                // Only the water body's own catchment share passes it; the rest bypasses it with
                // its sediment (`RiverNetwork::waterbody_share`).
                let bypass_m3 = river.body_inflow_m3[i] * (1.0 - share);
                let bypass_t = moving * (1.0 - share);
                // Diverted water comes straight into the water body.
                let moving = moving - bypass_t + arriving(i);
                let inflow = river.body_inflow_m3[i] - bypass_m3 + river.diverted_in_m3[i];
                let mb = &mut self.mean_body_inflow_m3d[i];
                *mb += (inflow - *mb) / t.mean_flow_days.max(1.0);
                let volume = 0.5 * (river.body_storage_start_m3[i] + river.body_storage_end_m3[i]);
                let out_m3 = (river.outflow[i] * DAY_S + river.diverted_out_m3[i] - bypass_m3)
                    .max(0.0)
                    + river.withdrawn_m3[i];
                let vbar = &mut self.mean_body_volume_m3[i];
                if *vbar <= 0.0 {
                    *vbar = volume;
                }
                *vbar += (volume - *vbar) / t.mean_flow_days.max(1.0);
                let v_ref = match body {
                    Waterbody::Lake(l) => {
                        l.params.bathymetry.volume_at_level(l.params.sill_level_m)
                    }
                    Waterbody::Reservoir(_) => *vbar,
                };
                let tau_days = v_ref / mb.max(1.0);
                let te = rusle::trap_efficiency(tau_days / 365.0).min(0.999);
                // Settling rate that keeps the share `te` of the long-term load: the curve is of
                // loads over years, most of which pass in floods.
                let q_mass = if self.mean_body_mass_t[i] > 0.0 {
                    self.mean_body_mass_flow[i] / self.mean_body_mass_t[i]
                } else {
                    *mb
                };
                // Where the air or the users take the water, less leaves than comes in. The residence time of the curve is that of the
                // inflow, so the settling goes on at least at its rate; by the outflow alone a lake without one would fill with mud.
                let q_mass = q_mass.max(*mb);
                let k = te / (1.0 - te) * q_mass.max(1.0) / volume.max(1.0);
                let s = mixed_box_step(self.lake_t[i], moving, volume, out_m3, k, 1.0);
                self.lake_t[i] = s.mass;
                // Mean suspended mass over the day, also on a day without outflow: a mass of 0 there would raise the rate at once
                // when a lake falls below its sill, and settle more than the share of the curve.
                let m = s.mean;
                let w = 1.0 / t.mean_flow_days.max(1.0);
                self.mean_body_mass_t[i] += (m - self.mean_body_mass_t[i]) * w;
                self.mean_body_mass_flow[i] += (m * out_m3 - self.mean_body_mass_flow[i]) * w;
                if let Waterbody::Reservoir(r) = body {
                    let m3 = r.deposit_sediment(s.decay / self.params.deposit_density_t_m3);
                    self.budget.reservoir_fill_m3 += m3;
                }
                self.budget.lake_deposit += s.decay;
                day.lake_deposit_t[i] = s.decay;
                let taken = if out_m3 > 0.0 {
                    s.out * river.withdrawn_m3[i] / out_m3
                } else {
                    0.0
                };
                self.budget.withdrawn += taken;
                day.ssc_mg_l[i] = self.lake_t[i] / volume.max(1.0) * 1e6;
                s.out - taken + bypass_t
            } else {
                // Run-of-river impoundments of the reach keep the share of Churchill's index at
                // the day's flow in the volume their deposits have left, until the pool is filled
                // up to the normal depth of the river (`impounded_volume_m3`).
                let u = &self.units[i];
                if u.impounded_km > 0.0 && moving > 0.0 {
                    let (volume, pool) = impounded_volume_m3(u, q_bar);
                    let fill = self.impounded_fill_m3[i].min(pool);
                    let te =
                        rusle::churchill_trap_efficiency(volume - fill, u.impounded_km * 1000.0, q);
                    let density = self.params.deposit_density_t_m3;
                    let room_t = (pool - fill) * density;
                    let bed_share = t.impoundment_bed_share.clamp(0.0, 1.0);
                    let kept = (moving * te).min(room_t);
                    moving -= kept;
                    let mobile = kept * bed_share;
                    self.bed_t[i] += mobile;
                    self.impounded_fill_m3[i] += (kept - mobile) / density;
                    self.budget.impounded += kept - mobile;
                }
                let taken = if water_after_plain > 0.0 {
                    moving * (river.withdrawn_m3[i] / water_after_plain).min(1.0)
                } else {
                    0.0
                };
                self.budget.withdrawn += taken;
                day.ssc_mg_l[i] = c * 1e6;
                moving - taken
            };
            let leaving = leaving - self.divert(i, leaving, river, network);
            day.outflow_t[i] = leaving;
            match network.reaches[i].downstream {
                Some(d) => from_upstream[d] += leaving,
                None => self.budget.exported += leaving,
            }
        }
        let s = &mut self.season;
        s.days += 1;
        for i in 0..n {
            s.eroded_t[i] += day.eroded_t[i];
            s.delivered_t[i] += day.delivered_t[i];
            s.ssc_sum[i] += day.ssc_mg_l[i];
            s.ssc_max[i] = s.ssc_max[i].max(day.ssc_mg_l[i]);
            s.outflow_t[i] += day.outflow_t[i];
            s.lake_deposit_t[i] += day.lake_deposit_t[i];
        }
        day
    }

    /// Hands the tunnels and canals of reach `i` their share of the sediment `leaving` it, by the water they took, and
    /// returns that mass, t.
    fn divert(&mut self, i: usize, leaving: f64, river: &RiverDay, network: &RiverNetwork) -> f64 {
        if river.diverted_out_m3[i] <= 0.0 {
            return 0.0;
        }
        let whole = river.outflow[i] * DAY_S + river.diverted_out_m3[i];
        // In the order of `RiverNetwork::step_with`, each from what the ones before left.
        let (mut water, mut sum) = (whole, 0.0);
        for d in network.diversions.iter().filter(|d| d.from == i) {
            let take = d.take_m3(water);
            water -= take;
            let t = leaving * take / whole;
            self.diverted_t[d.to] += t;
            sum += t;
        }
        sum
    }
}

/// Volume of the run-of-river impoundments of a unit at the mean flow `q_mean_m3s` before any
/// deposits, and the part of it deposits can fill, m3: length times the channel width of the
/// downstream hydraulic geometry (Moody and Troutman 2002) times the mean depth of a level pool on
/// the sloping bed, the normal depth plus half the head `S L_i` of an impoundment of mean length
/// `L_i` (the water surface is level, so the depth grows from the normal depth at the head of the
/// pool to the normal depth plus `S L_i` at the weir). Impoundments with a published volume take
/// that. Deposits fill the pool above the normal depth;
/// the river then runs through its former pool at its own depth and carries the load on (the
/// equilibrium bed of the reservoirs of the Inn).
pub fn impounded_volume_m3(u: &UnitFactors, q_mean_m3s: f64) -> (f64, f64) {
    if u.impounded_km <= 0.0 {
        return (0.0, 0.0);
    }
    let length_m = u.impounded_km * 1000.0;
    let each_m = length_m / u.impoundments.max(1.0);
    let (w, d) = crate::channel::hydraulic_geometry(q_mean_m3s);
    let published_m = (u.published_km * 1000.0).min(length_m);
    let pool = (length_m - published_m) * w * 0.5 * u.channel_slope.max(0.0) * each_m
        + (u.published_m3 - published_m * w * d).max(0.0);
    (length_m * w * d + pool, pool)
}

#[cfg(test)]
mod tests;
