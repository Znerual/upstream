//! Food production, trade and virtual water of the country (roadmap item 19, mechanic 7 of the
//! design, `docs/modules/food-trade.md`).
//!
//! Tonnes per year, water in m3 (green, blue, grey), prices as indices (1 = the trend of the
//! record), money in million EUR at 2020 prices.
//!
//! # Record and groups
//!
//! The country's record (`regions/<region>/food_history.csv`, `pipeline/food_trade.py`: FAOSTAT
//! production and trade, CC BY 4.0, with the global average water footprint per tonne of
//! Mekonnen and Hoekstra 2011, CC BY 3.0) gives per year and product group the production `P_r`
//! and its centred five-year trend `T`, the harvested area `A`, imports `M_r` and exports `X_r`
//! (tonnes and values) and the virtual water of production, imports and exports. Years outside
//! the record take its first or last year.
//!
//! # A harvest year
//!
//! The simulation gives, per crop of the field model (`water_use::irrigation`, rainfed and
//! irrigated fields of every unit), the harvested area, the relative yield `Ya/Ym` (FAO-33 Ky
//! model), the crop evapotranspiration and the irrigation water of the year. Per group with crops:
//!
//! - yield anomaly `a = y / y_n`: the area-weighted relative yield of its crops against their
//!   normal `y_n` (the 1991-2020 mean of the same model, `regions/<region>/food.toml`);
//! - production `P = T a`, after the crop-choice lever: a share `s` of the maize area is sown
//!   with the group `[levers] crop_choice_to` at that group's yield per hectare;
//! - exports take `phi` of the change against the record, `X = max(0, X_r + phi (P - P_r))`,
//!   imports close the record's apparent consumption `C = P_r + M_r - X_r`:
//!   `M = max(0, C - P + X)`; the domestic-sourcing lever cuts both flows by `k`:
//!   `X' = (1 - k) X`, `M' = max(0, M - k X)` (home produce stays at home);
//! - water footprint of the domestic production per tonne: green `10 (ET_c - I) / Y` (mm over
//!   the yield in t/ha), blue the simulated irrigation over the production, grey the record's
//!   (global average) per tonne; groups without crops in the field model keep the record's
//!   footprint per tonne. Imports carry the record's footprint per tonne of imports (the
//!   composition of the year), exports of a grown group the domestic one, the other exports the
//!   record's footprint per tonne of exports.
//!
//! National figures: water footprint of production `WF_p = sum P w`, virtual water import
//! `V_i = sum M w_i` and export `V_e = sum X w`, consumption `WF_c = WF_p + V_i - V_e`, and the
//! dependence on foreign water `D = V_i / (WF_p + V_i)` (the share of the water in the national
//! food supply that lies abroad).
//!
//! # Prices and the society
//!
//! The import price index of a record year is the import unit value of the food groups against
//! its centred five-year mean. It compares a year with its neighbours, so a world crisis with high prices over several
//! years may not show (`crises_not_seen` of the region).
//! After the record a year is a spike by a draw without a cause in the game: a feature of class C ([`card`],
//! `docs/design/food-price-spikes.md`), half of the spike comes again the year after; bad relations with the neighbours add up to `relation_premium`.
//!
//! The domestic price answers the simulated harvest: with the national yield anomaly `A` (the
//! group anomalies weighted by trend production and export unit value) the farm-gate price of the
//! domestic produce changes by `d = k (1 - A / E)` (`domestic_flexibility`, clamped to
//! -0.2..0.3), as the price of a single market follows its harvest and a national shortfall is
//! part of a regional one. `E` is the mean anomaly of the last `domestic_expectation_years`
//! harvests (none before the first harvest: `d = 0`): the price answers the surprise of a
//! harvest, not a lasting level. A lasting change of the yields is met by trade in the single
//! market, and a lasting offset of the simulated anomaly (the small packages, whose fields have
//! other crops than the national normal, run 10 to 13 % above it) would otherwise shift the price
//! of every year. The import price of the record is not touched, so the record years replay it.
//! The consumer food price index is `1 + pass_through ((p - 1) m_v + d (1 - m_v)) (1 - b r)` with
//! the import share of the supply by value `m_v` and the reserve lever `r` (buffer `b`); the farm
//! income index is `sum P u (1 + tau (p - 1) + d) / sum T u` with the export unit values `u`. They
//! drive the households and the farmers (`groups.toml`, drivers `food_price` and `farm_income`).

use std::collections::BTreeMap;

pub mod card;

use serde::Deserialize;

use crate::data::{Config, PolicyKind, Status};
use crate::state::CountryState;
use crate::summary::SeasonSummary;

/// Water components of a footprint.
pub const COMPONENTS: [&str; 3] = ["green", "blue", "grey"];

/// A product group of `food.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupDef {
    pub id: String,
    pub name: String,
    /// Crops of the field model (`regions/common/crops.toml`) whose yield moves the group.
    #[serde(default)]
    pub crops: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeParams {
    /// Share of a change of the domestic production that exports take up (the rest changes the
    /// imports).
    pub export_share_of_change: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceParams {
    /// Index above `1 + spike_threshold` makes a record year a spike.
    pub spike_threshold: f64,
    /// Spikes after the record as a scenario card. Off: the frequency of the spike years and their mean size.
    #[serde(default)]
    pub scenario_card: bool,
    /// For measurements only: every campaign at one place of the card's range, from 0 (least chance, smallest size) to 1.
    #[serde(default)]
    pub card_position: Option<f64>,
    /// Share of the import price change in the consumer food price (per unit import share).
    pub pass_through: f64,
    /// Share of the import price change in the farm-gate price.
    pub farm_transmission: f64,
    /// Import price premium at the worst mean relation with the neighbours (-100).
    pub relation_premium: f64,
    /// Change of the domestic farm-gate price per unit shortfall of the national yield (`k` of
    /// the module documentation); 0 switches the link off.
    #[serde(default)]
    pub domestic_flexibility: f64,
    /// Harvests whose mean national anomaly is the expected one `E` of the domestic price
    /// (`d = k (1 - A / E)`); 0: against the normal (`E = 1`).
    #[serde(default)]
    pub domestic_expectation_years: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeverParams {
    /// Crop choice: share of the maize area moved at full level, the group it goes to, and the
    /// premium per hectare moved, EUR per ha and year.
    pub crop_choice_max_shift: f64,
    pub crop_choice_to: String,
    pub crop_choice_eur_per_ha: f64,
    /// Irrigation programme: multiple of the irrigated area added at full level and the support
    /// per added hectare, EUR per ha and year.
    pub irrigation_max_expansion: f64,
    pub irrigation_eur_per_ha: f64,
    /// Domestic sourcing: share of the trade flows cut at full level and the support per tonne
    /// kept at home, EUR per t.
    pub sourcing_max_cut: f64,
    pub sourcing_eur_per_t: f64,
    /// Food reserve: share of a consumer price spike it buffers at full level and its cost,
    /// million EUR per year.
    pub reserve_buffer: f64,
    pub reserve_meur_year: f64,
}

/// `regions/common/food.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoodParams {
    pub trade: TradeParams,
    pub prices: PriceParams,
    pub levers: LeverParams,
    #[serde(rename = "group")]
    pub groups: Vec<GroupDef>,
    pub status: Status,
    pub source: String,
}

/// `regions/<region>/food.toml`: the normal relative yield of the crops of the field model.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoodRegion {
    #[serde(default)]
    pub normal_yield: BTreeMap<String, f64>,
    /// Years of world food crises that the import price of the region does not show as a spike.
    #[serde(default)]
    pub crises_not_seen: Vec<i32>,
    #[serde(default)]
    pub source: String,
}

/// One group in one record year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    pub production_t: f64,
    pub trend_t: f64,
    pub area_ha: f64,
    pub import_t: f64,
    pub export_t: f64,
    pub import_kusd: f64,
    pub export_kusd: f64,
    pub vw_production: [f64; 3],
    pub vw_import: [f64; 3],
    pub vw_export: [f64; 3],
}

/// Parameters and the record.
#[derive(Clone, Debug)]
pub struct FoodConfig {
    pub params: FoodParams,
    pub region: FoodRegion,
    /// Year -> rows in the order of `params.groups`.
    pub history: BTreeMap<i32, Vec<Row>>,
    /// Import price index of the record years.
    pub price_record: BTreeMap<i32, f64>,
    /// Share of the record years that are spikes and their mean index excess.
    pub spike_probability: f64,
    pub spike_size: f64,
    /// The recorded episodes, spike years that follow each other as one.
    pub episodes: Vec<card::Episode>,
}

impl FoodConfig {
    /// Parses the common table, the region table (may be empty) and the record.
    pub fn parse(common: &str, region: &str, history_csv: &str) -> Result<Self, String> {
        let params: FoodParams = toml::from_str(common).map_err(|e| format!("food.toml: {e}"))?;
        let region: FoodRegion = if region.trim().is_empty() {
            FoodRegion::default()
        } else {
            toml::from_str(region).map_err(|e| format!("region food.toml: {e}"))?
        };
        let mut lines = history_csv
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
        let header: Vec<&str> = lines
            .next()
            .ok_or("food history: empty")?
            .split(',')
            .map(str::trim)
            .collect();
        let col = |n: &str| {
            header
                .iter()
                .position(|h| *h == n)
                .ok_or(format!("food history: no column {n}"))
        };
        let (cy, cg) = (col("year")?, col("group")?);
        let names = [
            "production_t",
            "production_trend_t",
            "area_ha",
            "import_t",
            "export_t",
            "import_kusd",
            "export_kusd",
        ];
        let idx: Vec<usize> = names.iter().map(|n| col(n)).collect::<Result<_, _>>()?;
        let vw = |flow: &str| -> Result<[usize; 3], String> {
            Ok([
                col(&format!("vw_{flow}_green_m3"))?,
                col(&format!("vw_{flow}_blue_m3"))?,
                col(&format!("vw_{flow}_grey_m3"))?,
            ])
        };
        let (vp, vi, ve) = (vw("production")?, vw("import")?, vw("export")?);
        let n_groups = params.groups.len();
        let mut history: BTreeMap<i32, Vec<Row>> = BTreeMap::new();
        for l in lines {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            let num = |i: usize| -> Result<f64, String> {
                f.get(i)
                    .and_then(|x| x.parse::<f64>().ok())
                    .ok_or(format!("food history: bad line {l:?}"))
            };
            let year = num(cy)? as i32;
            let Some(g) = params.groups.iter().position(|d| d.id == f[cg]) else {
                continue;
            };
            let rows = history
                .entry(year)
                .or_insert_with(|| vec![Row::default(); n_groups]);
            let three = |c: [usize; 3]| -> Result<[f64; 3], String> {
                Ok([num(c[0])?, num(c[1])?, num(c[2])?])
            };
            rows[g] = Row {
                production_t: num(idx[0])?,
                trend_t: num(idx[1])?,
                area_ha: num(idx[2])?,
                import_t: num(idx[3])?,
                export_t: num(idx[4])?,
                import_kusd: num(idx[5])?,
                export_kusd: num(idx[6])?,
                vw_production: three(vp)?,
                vw_import: three(vi)?,
                vw_export: three(ve)?,
            };
        }
        if history.is_empty() {
            return Err("food history: no rows of the groups of food.toml".into());
        }
        // Import unit value of every year and its index against the centred five-year mean.
        let uv: BTreeMap<i32, f64> = history
            .iter()
            .filter_map(|(y, rows)| {
                let (v, t) = rows
                    .iter()
                    .fold((0.0, 0.0), |a, r| (a.0 + r.import_kusd, a.1 + r.import_t));
                (t > 0.0 && v > 0.0).then_some((*y, v / t))
            })
            .collect();
        let price_record: BTreeMap<i32, f64> = uv
            .iter()
            .map(|(y, v)| {
                let w: Vec<f64> = (y - 2..=y + 2)
                    .filter_map(|z| uv.get(&z).copied())
                    .collect();
                (*y, v / (w.iter().sum::<f64>() / w.len() as f64))
            })
            .collect();
        let threshold = 1.0 + params.prices.spike_threshold;
        let spikes: Vec<f64> = price_record
            .values()
            .filter(|p| **p > threshold)
            .map(|p| p - 1.0)
            .collect();
        let spike_probability = spikes.len() as f64 / price_record.len().max(1) as f64;
        let spike_size = if spikes.is_empty() {
            0.0
        } else {
            spikes.iter().sum::<f64>() / spikes.len() as f64
        };
        Ok(Self {
            episodes: card::episodes(&price_record, params.prices.spike_threshold),
            params,
            region,
            history,
            price_record,
            spike_probability,
            spike_size,
        })
    }

    /// The record rows of `year` (the nearest record year outside the record).
    pub fn rows(&self, year: i32) -> &[Row] {
        let first = *self.history.keys().next().expect("checked at parse");
        let last = *self.history.keys().next_back().expect("checked at parse");
        &self.history[&year.clamp(first, last)]
    }

    pub fn last_record_year(&self) -> i32 {
        *self.history.keys().next_back().expect("checked at parse")
    }

    pub fn group_index(&self, id: &str) -> Option<usize> {
        self.params.groups.iter().position(|g| g.id == id)
    }
}

/// One crop of the field model over a harvest year (`SeasonSummary::food`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CropHarvest {
    pub crop: String,
    /// Harvested area and the irrigated part of it, ha.
    pub area_ha: f64,
    pub irrigated_ha: f64,
    /// Area-weighted relative yield `Ya/Ym`.
    pub yield_ratio: f64,
    /// Area-weighted crop evapotranspiration and irrigation, mm.
    pub etc_mm: f64,
    pub irrigation_mm: f64,
}

/// What the simulation tells the food system (`SeasonSummary::food`): the finished harvest year,
/// given once, in the season after the last harvest of the year.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FoodSummary {
    pub harvest: Option<(i32, Vec<CropHarvest>)>,
    /// Cropland of the country now over the record's (the land-use changes of the player); 1
    /// without the land-cover layer.
    pub cropland_factor: Option<f64>,
}

/// One group in one game year.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroupYear {
    pub id: String,
    pub production_t: f64,
    pub trend_t: f64,
    pub import_t: f64,
    pub export_t: f64,
    pub consumption_t: f64,
    /// Yield anomaly of the group (1 without crops in the field model).
    pub yield_anomaly: f64,
    /// Water footprint per tonne of the domestic production, m3 (green, blue, grey).
    pub footprint_m3_t: [f64; 3],
    pub vw_import_m3: [f64; 3],
    pub vw_export_m3: [f64; 3],
    pub wf_production_m3: [f64; 3],
}

/// The food system of one game year.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FoodYear {
    pub year: i32,
    pub groups: Vec<GroupYear>,
    pub wf_production_m3: [f64; 3],
    pub vw_import_m3: [f64; 3],
    pub vw_export_m3: [f64; 3],
    /// Share of the water in the national food supply that lies abroad, 0 to 1.
    pub dependence: f64,
    /// Import price index (1 = trend), consumer food price index and farm income index.
    pub price_index: f64,
    pub consumer_index: f64,
    pub farm_income_index: f64,
    /// Whether the year is a price spike (record or drawn).
    pub spike: bool,
    /// National yield anomaly `A` of the groups with crops, weighted by trend production and
    /// export unit value (1 = normal), and the domestic price change `k (1 - A)` it brings.
    #[serde(default)]
    pub yield_anomaly: f64,
    #[serde(default)]
    pub domestic_price_change: f64,
    /// Cost of the food levers, million EUR per year.
    pub programme_meur_year: f64,
    /// Irrigation water of the fields, m3, and the irrigated area, ha (simulated).
    pub irrigation_m3: f64,
    pub irrigated_ha: f64,
    /// Domestic production over consumption of the temperate groups (with crops), 0 to 1+.
    pub self_sufficiency: f64,
}

impl FoodYear {
    pub fn vw_import_total(&self) -> f64 {
        self.vw_import_m3.iter().sum()
    }
    pub fn vw_export_total(&self) -> f64 {
        self.vw_export_m3.iter().sum()
    }
    pub fn wf_production_total(&self) -> f64 {
        self.wf_production_m3.iter().sum()
    }
}

/// Food state of the campaign.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FoodState {
    pub years: Vec<FoodYear>,
    /// Import price excess carried into the next year (half of a drawn spike).
    pub carry: f64,
    /// The draw of the spikes after the record. None in campaigns saved before it existed and with the card off: they keep the
    /// frequency of the spike years, the mean size and the draws they had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<card::Card>,
}

impl FoodState {
    /// The state of a new campaign.
    pub fn start(cfg: &Config, seed: u64) -> Self {
        let on = cfg.food.as_ref().filter(|f| f.params.prices.scenario_card);
        Self {
            card: on.and_then(|f| card::Card::new(f, seed)),
            ..Self::default()
        }
    }

    pub fn last(&self) -> Option<&FoodYear> {
        self.years.last()
    }
}

/// Effective levels of the four food levers, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levers {
    pub crop_choice: f64,
    pub irrigation: f64,
    pub sourcing: f64,
    pub reserve: f64,
}

pub fn levers(cfg: &Config, st: &CountryState) -> Levers {
    let l = |k| crate::policy::effective_by_kind(cfg, st, k).clamp(0.0, 1.0);
    Levers {
        crop_choice: l(PolicyKind::CropChoice),
        irrigation: l(PolicyKind::IrrigationProgramme),
        sourcing: l(PolicyKind::FoodSourcing),
        reserve: l(PolicyKind::FoodReserve),
    }
}

/// Import price index of `year`: the record, else drawn (module documentation). Returns the
/// index, whether it is a spike and the carry for the next year.
pub fn price_index(f: &FoodConfig, year: i32, carry: f64, seed: u64) -> (f64, bool, f64) {
    if let Some(p) = f.price_record.get(&year) {
        return (*p, *p > 1.0 + f.params.prices.spike_threshold, 0.0);
    }
    if year < *f.price_record.keys().next().unwrap_or(&year) {
        return (1.0, false, 0.0);
    }
    let mut s = seed ^ (year as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let spike = crate::rng::next_f64(&mut s) < f.spike_probability;
    let excess = if spike { f.spike_size } else { 0.0 };
    (1.0 + excess + carry, spike, 0.5 * excess)
}

/// The food system of a harvest year (module documentation). `relation` is the mean relation
/// with the neighbours (-100 to 100).
pub fn food_year(
    f: &FoodConfig,
    year: i32,
    harvest: &[CropHarvest],
    lv: Levers,
    price: (f64, bool),
    relation: f64,
) -> FoodYear {
    food_year_expecting(f, year, harvest, lv, price, relation, None)
}

/// The expected national yield anomaly of the next harvest: the mean of the last
/// `domestic_expectation_years` harvests of the state, `None` without the setting (the normal,
/// 1) or before the first harvest (then the domestic price does not move).
pub fn expected_anomaly(f: &FoodConfig, st: &FoodState) -> Option<f64> {
    let n = f.params.prices.domestic_expectation_years;
    if n == 0 {
        return None;
    }
    let last: Vec<f64> = st
        .years
        .iter()
        .rev()
        .map(|y| y.yield_anomaly)
        .filter(|a| *a > 0.0)
        .take(n)
        .collect();
    Some(if last.is_empty() {
        f64::NAN
    } else {
        last.iter().sum::<f64>() / last.len() as f64
    })
}

/// [`food_year`] with the expected national anomaly `E` of the domestic price (`None`: 1; NaN:
/// none known yet, the domestic price does not move).
pub fn food_year_expecting(
    f: &FoodConfig,
    year: i32,
    harvest: &[CropHarvest],
    lv: Levers,
    price: (f64, bool),
    relation: f64,
    expected: Option<f64>,
) -> FoodYear {
    let p = &f.params;
    let rows = f.rows(year);
    let crop = |name: &str| harvest.iter().find(|h| h.crop == name);
    // Yield anomaly, evapotranspiration and irrigation per group from its crops.
    struct Field {
        anomaly: f64,
        etc_mm: f64,
        irrigation_mm_on_area: f64,
        irrigation_m3: f64,
    }
    let fields: Vec<Option<Field>> = p
        .groups
        .iter()
        .map(|g| {
            let (mut a, mut y, mut yn, mut et, mut irr) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for c in &g.crops {
                if let Some(h) = crop(c).filter(|h| h.area_ha > 0.0) {
                    let n = f.region.normal_yield.get(c).copied().unwrap_or(1.0);
                    a += h.area_ha;
                    y += h.area_ha * h.yield_ratio;
                    yn += h.area_ha * n;
                    et += h.area_ha * h.etc_mm;
                    irr += h.area_ha * h.irrigation_mm;
                }
            }
            (a > 0.0 && yn > 0.0).then(|| Field {
                anomaly: y / yn,
                etc_mm: et / a,
                irrigation_mm_on_area: irr / a,
                irrigation_m3: 10.0 * irr,
            })
        })
        .collect();
    let maize = f.group_index("maize");
    let target = f.group_index(&p.levers.crop_choice_to);
    let shift = lv.crop_choice * p.levers.crop_choice_max_shift;
    let mut out = FoodYear {
        year,
        ..FoodYear::default()
    };
    let (mut value_import, mut value_domestic, mut income, mut income_ref) = (0.0, 0.0, 0.0, 0.0);
    let (mut temperate_p, mut temperate_c) = (0.0, 0.0);
    let price_with_premium =
        price.0 * (1.0 + p.prices.relation_premium * (-relation / 100.0).clamp(0.0, 1.0));
    // National yield anomaly of the groups with crops, weighted by trend production and export
    // unit value, and the domestic price change it brings.
    let (mut a_num, mut a_den) = (0.0, 0.0);
    for (r, field) in rows.iter().zip(&fields) {
        if let Some(x) = field {
            let u = if r.export_t > 0.0 {
                r.export_kusd / r.export_t
            } else if r.import_t > 0.0 {
                r.import_kusd / r.import_t
            } else {
                1.0
            };
            a_num += r.trend_t * u * x.anomaly;
            a_den += r.trend_t * u;
        }
    }
    let national = if a_den > 0.0 { a_num / a_den } else { 1.0 };
    let surprise = match expected {
        None => national,
        Some(e) if e > 0.0 => national / e,
        Some(_) => 1.0,
    };
    let domestic = (p.prices.domestic_flexibility * (1.0 - surprise)).clamp(-0.2, 0.3);
    let farm_price = 1.0 + p.prices.farm_transmission * (price_with_premium - 1.0) + domestic;
    let mut moved_ha = 0.0;
    let mut kept_t = 0.0;
    for (g, (def, r)) in p.groups.iter().zip(rows).enumerate() {
        let field = fields[g].as_ref();
        let anomaly = field.map_or(1.0, |x| x.anomaly);
        let mut production = r.trend_t * anomaly;
        let mut area = r.area_ha;
        if Some(g) == maize {
            moved_ha = shift * r.area_ha;
            production *= 1.0 - shift;
            area *= 1.0 - shift;
        }
        if Some(g) == target
            && let Some(m) = maize
        {
            let yield_t_ha = if r.area_ha > 0.0 {
                r.trend_t / r.area_ha
            } else {
                0.0
            };
            production += shift * rows[m].area_ha * yield_t_ha * anomaly;
            area += shift * rows[m].area_ha;
        }
        let consumption = (r.production_t + r.import_t - r.export_t).max(0.0);
        let mut export =
            (r.export_t + p.trade.export_share_of_change * (production - r.production_t)).max(0.0);
        let mut import = (consumption - production + export).max(0.0);
        let k = lv.sourcing * p.levers.sourcing_max_cut;
        let cut = k * export;
        export -= cut;
        let kept = cut.min(import);
        import -= kept;
        kept_t += kept;
        // Footprint per tonne of the domestic production.
        let per_t =
            |v: [f64; 3], t: f64| -> [f64; 3] { if t > 0.0 { v.map(|x| x / t) } else { [0.0; 3] } };
        let record = per_t(r.vw_production, r.production_t);
        let footprint = match field {
            Some(x) if production > 0.0 && area > 0.0 => {
                let yield_t_ha = production / area;
                [
                    10.0 * (x.etc_mm - x.irrigation_mm_on_area).max(0.0) / yield_t_ha,
                    10.0 * x.irrigation_mm_on_area / yield_t_ha,
                    record[2],
                ]
            }
            _ => record,
        };
        let w_import = per_t(r.vw_import, r.import_t);
        // Exports of a group the field model grows carry the domestic footprint; the others
        // (processed food, beverages, re-exports of tropical goods) the record's per tonne.
        let w_export = if field.is_some() && production > 0.0 {
            footprint
        } else {
            per_t(r.vw_export, r.export_t)
        };
        let gy = GroupYear {
            id: def.id.clone(),
            production_t: production,
            trend_t: r.trend_t,
            import_t: import,
            export_t: export,
            consumption_t: consumption,
            yield_anomaly: anomaly,
            footprint_m3_t: footprint,
            vw_import_m3: w_import.map(|w| w * import),
            vw_export_m3: w_export.map(|w| w * export),
            wf_production_m3: footprint.map(|w| w * production),
        };
        for c in 0..3 {
            out.wf_production_m3[c] += gy.wf_production_m3[c];
            out.vw_import_m3[c] += gy.vw_import_m3[c];
            out.vw_export_m3[c] += gy.vw_export_m3[c];
        }
        let uv_import = if r.import_t > 0.0 {
            r.import_kusd / r.import_t
        } else {
            0.0
        };
        let uv_export = if r.export_t > 0.0 {
            r.export_kusd / r.export_t
        } else {
            uv_import
        };
        value_import += import * uv_import * price_with_premium;
        value_domestic += (production - export).max(0.0) * uv_export;
        income += production * uv_export * farm_price;
        income_ref += r.trend_t * uv_export;
        if field.is_some() {
            temperate_p += production;
            temperate_c += consumption;
        }
        if let Some(x) = field {
            out.irrigation_m3 += x.irrigation_m3;
        }
        out.groups.push(gy);
    }
    out.irrigated_ha = harvest.iter().map(|h| h.irrigated_ha).sum();
    let wf = out.wf_production_total();
    let vi = out.vw_import_total();
    out.dependence = if wf + vi > 0.0 { vi / (wf + vi) } else { 0.0 };
    out.price_index = price_with_premium;
    out.spike = price.1;
    out.yield_anomaly = national;
    out.domestic_price_change = domestic;
    let import_share = if value_import + value_domestic > 0.0 {
        value_import / (value_import + value_domestic)
    } else {
        0.0
    };
    // Written so that without the domestic term the index is bit for bit the one before the link.
    out.consumer_index = 1.0
        + (p.prices.pass_through * (price_with_premium - 1.0) * import_share
            + p.prices.pass_through * domestic * (1.0 - import_share))
            * (1.0 - p.levers.reserve_buffer * lv.reserve);
    out.farm_income_index = if income_ref > 0.0 {
        income / income_ref
    } else {
        1.0
    };
    out.self_sufficiency = if temperate_c > 0.0 {
        temperate_p / temperate_c
    } else {
        1.0
    };
    let irrigated_base: f64 = harvest.iter().map(|h| h.irrigated_ha).sum::<f64>()
        / (1.0 + lv.irrigation * p.levers.irrigation_max_expansion);
    let added_ha = irrigated_base * lv.irrigation * p.levers.irrigation_max_expansion;
    out.programme_meur_year = (moved_ha * p.levers.crop_choice_eur_per_ha
        + added_ha * p.levers.irrigation_eur_per_ha
        + kept_t * p.levers.sourcing_eur_per_t)
        / 1e6
        + lv.reserve * p.levers.reserve_meur_year;
    out
}

/// Runs the food system of a finished harvest year (the summary carries it once a year) and
/// keeps it in the state; returns it.
pub fn step(cfg: &Config, st: &mut CountryState, s: &SeasonSummary) -> Option<FoodYear> {
    let f = cfg.food.as_ref()?;
    let (year, harvest) = s.food.harvest.as_ref()?;
    let (p, spike, carry) = match &st.food.card {
        Some(c) if *year > f.last_record_year() => c.price_index(f, *year, st.food.carry),
        _ => price_index(f, *year, st.food.carry, st.rng),
    };
    st.food.carry = carry;
    let relation = if st.neighbours.is_empty() {
        0.0
    } else {
        st.neighbours.iter().map(|n| n.relation).sum::<f64>() / st.neighbours.len() as f64
    };
    let expected = expected_anomaly(f, &st.food);
    let mut y = food_year_expecting(
        f,
        *year,
        harvest,
        levers(cfg, st),
        (p, spike),
        relation,
        expected,
    );
    if let Some(k) = s.food.cropland_factor {
        scale_cropland(f, &mut y, k);
    }
    st.food.years.push(y.clone());
    Some(y)
}

/// Scales the production of the groups with crops by the cropland factor `k` of the player's
/// land-use changes; the trade closes the difference as in [`food_year`] (exports take their
/// share, imports the rest) and the water follows.
pub fn scale_cropland(f: &FoodConfig, y: &mut FoodYear, k: f64) {
    if (k - 1.0).abs() < 1e-9 {
        return;
    }
    let phi = f.params.trade.export_share_of_change;
    let mut d_wf = [0.0; 3];
    let mut d_import = [0.0; 3];
    let mut d_export = [0.0; 3];
    for (g, def) in y.groups.iter_mut().zip(&f.params.groups) {
        if def.crops.is_empty() {
            continue;
        }
        let change = g.production_t * (k - 1.0);
        let w_import = if g.import_t > 0.0 {
            g.vw_import_m3.map(|v| v / g.import_t)
        } else {
            g.footprint_m3_t
        };
        g.production_t += change;
        let new_export = (g.export_t + phi * change).max(0.0);
        let new_import = (g.consumption_t - g.production_t + new_export).max(0.0);
        for c in 0..3 {
            d_wf[c] += change * g.footprint_m3_t[c];
            d_export[c] += (new_export - g.export_t) * g.footprint_m3_t[c];
            d_import[c] += (new_import - g.import_t) * w_import[c];
            g.wf_production_m3[c] += change * g.footprint_m3_t[c];
            g.vw_export_m3[c] += (new_export - g.export_t) * g.footprint_m3_t[c];
            g.vw_import_m3[c] += (new_import - g.import_t) * w_import[c];
        }
        g.export_t = new_export;
        g.import_t = new_import;
    }
    for c in 0..3 {
        y.wf_production_m3[c] += d_wf[c];
        y.vw_import_m3[c] += d_import[c];
        y.vw_export_m3[c] += d_export[c];
    }
    let wf = y.wf_production_total();
    let vi = y.vw_import_total();
    y.dependence = if wf + vi > 0.0 { vi / (wf + vi) } else { 0.0 };
}

/// Cost of the food levers this season, million EUR (a quarter of the last year's).
pub fn programme_meur(st: &CountryState) -> f64 {
    st.food.last().map_or(0.0, |y| y.programme_meur_year / 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../regions/common/food.toml"
    ));
    const REGION: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../regions/austria/food.toml"
    ));
    const HISTORY: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../regions/austria/food_history.csv"
    ));

    pub(in crate::food) fn config() -> FoodConfig {
        FoodConfig::parse(COMMON, REGION, HISTORY).unwrap()
    }

    fn normal_harvest(f: &FoodConfig, factor: f64) -> Vec<CropHarvest> {
        f.region
            .normal_yield
            .iter()
            .map(|(c, n)| CropHarvest {
                crop: c.clone(),
                area_ha: 1000.0,
                irrigated_ha: 10.0,
                yield_ratio: n * factor,
                etc_mm: 450.0,
                irrigation_mm: 2.0,
            })
            .collect()
    }

    #[test]
    fn the_record_parses_and_the_spikes_are_found() {
        let f = config();
        assert!(f.history.contains_key(&1961) && f.history.contains_key(&2019));
        assert!(f.rows(1950) == f.rows(1961));
        // The years 1974, 2008 and 2011 are above the trend.
        for y in [1974, 2008, 2011] {
            assert!(f.price_record[&y] > 1.0, "{y}: {}", f.price_record[&y]);
        }
        assert!(f.spike_probability > 0.02 && f.spike_probability < 0.5);
        assert!(f.spike_size > f.params.prices.spike_threshold);
    }

    #[test]
    fn a_normal_year_reproduces_the_trend_and_a_drought_raises_imports() {
        let f = config();
        let normal = food_year(
            &f,
            2019,
            &normal_harvest(&f, 1.0),
            Levers::default(),
            (1.0, false),
            0.0,
        );
        let dry = food_year(
            &f,
            2019,
            &normal_harvest(&f, 0.8),
            Levers::default(),
            (1.0, false),
            0.0,
        );
        let g = f.group_index("cereals").unwrap();
        assert!((normal.groups[g].production_t / normal.groups[g].trend_t - 1.0).abs() < 1e-9);
        assert!(dry.groups[g].production_t < normal.groups[g].production_t);
        assert!(dry.vw_import_total() > normal.vw_import_total());
        assert!(dry.dependence > normal.dependence);
        assert!(dry.farm_income_index < normal.farm_income_index);
        // The national balance closes: consumption = production + imports - exports.
        let wf_c =
            normal.wf_production_total() + normal.vw_import_total() - normal.vw_export_total();
        assert!(wf_c > 0.0 && normal.dependence > 0.0 && normal.dependence < 1.0);
    }

    /// A poor national harvest raises the domestic price, and with it the consumer food price
    /// and part of the farm income, even when the world price is at its trend; a normal harvest
    /// and the record's import price leave both as before.
    #[test]
    fn a_poor_harvest_raises_the_domestic_price() {
        let f = config();
        let k = f.params.prices.domestic_flexibility;
        assert!(k > 0.0 && k < 0.5);
        let normal = food_year(
            &f,
            2019,
            &normal_harvest(&f, 1.0),
            Levers::default(),
            (1.0, false),
            0.0,
        );
        assert!((normal.yield_anomaly - 1.0).abs() < 1e-12);
        assert_eq!(normal.domestic_price_change, 0.0);
        assert!((normal.consumer_index - 1.0).abs() < 1e-12);
        let dry = food_year(
            &f,
            2019,
            &normal_harvest(&f, 0.8),
            Levers::default(),
            (1.0, false),
            0.0,
        );
        assert!((dry.yield_anomaly - 0.8).abs() < 1e-9);
        assert!((dry.domestic_price_change - k * 0.2).abs() < 1e-9);
        let rise = dry.consumer_index - 1.0;
        assert!(rise > 0.0 && rise < f.params.prices.pass_through * k * 0.2 + 1e-12);
        // Without the link the drought leaves the consumer price at 1 and cuts the farm income
        // by more.
        let mut off = f.clone();
        off.params.prices.domestic_flexibility = 0.0;
        let dry_off = food_year(
            &off,
            2019,
            &normal_harvest(&off, 0.8),
            Levers::default(),
            (1.0, false),
            0.0,
        );
        assert!((dry_off.consumer_index - 1.0).abs() < 1e-12);
        assert!(dry.farm_income_index > dry_off.farm_income_index);
        // A good harvest lowers it; the import price index stays the record's.
        let good = food_year(
            &f,
            2008,
            &normal_harvest(&f, 1.1),
            Levers::default(),
            (f.price_record[&2008], true),
            0.0,
        );
        assert!(good.domestic_price_change < 0.0);
        assert_eq!(good.price_index, f.price_record[&2008]);
        // Against the expectation of the last harvests: a lasting offset of the anomaly moves
        // nothing, a harvest below the recent ones raises the price; no harvest yet, no change.
        let mut fx = f.clone();
        fx.params.prices.domestic_expectation_years = 5;
        let mut st = FoodState::default();
        assert!(expected_anomaly(&fx, &st).is_some_and(f64::is_nan));
        let first = food_year_expecting(
            &fx,
            2019,
            &normal_harvest(&fx, 0.8),
            Levers::default(),
            (1.0, false),
            0.0,
            expected_anomaly(&fx, &st),
        );
        assert_eq!(first.domestic_price_change, 0.0);
        for _ in 0..5 {
            st.years.push(food_year_expecting(
                &fx,
                2019,
                &normal_harvest(&fx, 1.1),
                Levers::default(),
                (1.0, false),
                0.0,
                expected_anomaly(&fx, &st),
            ));
        }
        let e = expected_anomaly(&fx, &st).expect("set");
        assert!((e - 1.1).abs() < 1e-9);
        let level = food_year_expecting(
            &fx,
            2019,
            &normal_harvest(&fx, 1.1),
            Levers::default(),
            (1.0, false),
            0.0,
            Some(e),
        );
        assert!(level.domestic_price_change.abs() < 1e-9);
        let poor = food_year_expecting(
            &fx,
            2019,
            &normal_harvest(&fx, 0.88),
            Levers::default(),
            (1.0, false),
            0.0,
            Some(e),
        );
        assert!(
            (poor.domestic_price_change - fx.params.prices.domestic_flexibility * 0.2).abs() < 1e-9
        );
    }

    #[test]
    fn the_levers_act() {
        let f = config();
        let h = normal_harvest(&f, 1.0);
        let base = food_year(&f, 2019, &h, Levers::default(), (1.3, true), 0.0);
        let m = f.group_index("maize").unwrap();
        let t = f.group_index(&f.params.levers.crop_choice_to).unwrap();
        let choice = food_year(
            &f,
            2019,
            &h,
            Levers {
                crop_choice: 1.0,
                ..Levers::default()
            },
            (1.3, true),
            0.0,
        );
        assert!(choice.groups[m].production_t < base.groups[m].production_t);
        assert!(choice.groups[t].production_t > base.groups[t].production_t);
        assert!(choice.programme_meur_year > 0.0);
        let sourcing = food_year(
            &f,
            2019,
            &h,
            Levers {
                sourcing: 1.0,
                ..Levers::default()
            },
            (1.3, true),
            0.0,
        );
        assert!(sourcing.vw_import_total() < base.vw_import_total());
        assert!(sourcing.vw_export_total() < base.vw_export_total());
        assert!(sourcing.dependence < base.dependence);
        let reserve = food_year(
            &f,
            2019,
            &h,
            Levers {
                reserve: 1.0,
                ..Levers::default()
            },
            (1.3, true),
            0.0,
        );
        assert!(base.consumer_index > 1.0);
        assert!(reserve.consumer_index < base.consumer_index);
        // Bad relations make imports dearer.
        let hostile = food_year(&f, 2019, &h, Levers::default(), (1.3, true), -100.0);
        assert!(hostile.price_index > base.price_index);
    }

    #[test]
    fn less_cropland_lowers_the_harvest_and_raises_the_imports() {
        let f = config();
        let h = normal_harvest(&f, 1.0);
        let base = food_year(&f, 2019, &h, Levers::default(), (1.0, false), 0.0);
        let mut less = base.clone();
        scale_cropland(&f, &mut less, 0.8);
        let g = f.group_index("cereals").unwrap();
        let t = f.group_index("tropical").unwrap();
        assert!((less.groups[g].production_t / base.groups[g].production_t - 0.8).abs() < 1e-9);
        assert_eq!(less.groups[t], base.groups[t]);
        assert!(less.groups[g].import_t > base.groups[g].import_t);
        assert!(less.wf_production_total() < base.wf_production_total());
        assert!(less.dependence > base.dependence);
        let mut same = base.clone();
        scale_cropland(&f, &mut same, 1.0);
        assert_eq!(same, base);
    }

    #[test]
    fn drawn_prices_are_deterministic_and_spike_with_the_record_frequency() {
        let f = config();
        let year = f.last_record_year() + 1;
        let a = price_index(&f, year, 0.0, 42);
        assert_eq!(a, price_index(&f, year, 0.0, 42));
        let spikes = (0..2000)
            .filter(|k| price_index(&f, year + k, 0.0, 7).1)
            .count() as f64
            / 2000.0;
        assert!((spikes - f.spike_probability).abs() < 0.03, "{spikes}");
        // A record year is the record.
        assert_eq!(price_index(&f, 2008, 0.0, 1).0, f.price_record[&2008]);
    }
}
