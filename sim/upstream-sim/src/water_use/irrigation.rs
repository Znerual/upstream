//! Irrigation of a region: crop fields per unit catchment, daily demand and yield loss.
//!
//! [`crop`](super::crop) simulates one crop on one field. This module builds the fields of a
//! region from three inputs and runs them for all units:
//! - a crop table (FAO-56 parameters, `regions/common/crops.toml`, optionally overridden
//!   per region for the calendar and stage lengths),
//! - a region table (`regions/<country>/irrigation.toml`): soil, irrigation methods and, for
//!   each class name of the land-use data, the crop it stands for and the share of its area
//!   that is irrigated,
//! - the area of every class in every unit (from the land-use raster and the unit labels,
//!   [`unit_class_area_ha`]).
//!
//! Every (unit, crop, method) with an irrigated share gets one irrigated field and, for the
//! rest of the class area, one rainfed field. The irrigated fields ask for water by the
//! scheduling rule of [`crop::Rule`]; the demand of a unit is their gross sum in m3/day.
//! Rainfed fields are simulated for the yield loss only. The caller gives each unit the
//! fraction of its demand that the water system delivered, and the fields apply that.
//!
//! The demand of the unit is meant as one `NodeDemand` of sector agriculture (see
//! [`IrrigationSystem::node_demand`]); its consumptive fraction is the area-weighted
//! application efficiency (the rest percolates or runs off and returns to the river or
//! aquifer through the node's agricultural return share).
//!
//! Units: ha, mm, m3 (1 mm on 1 ha is 10 m3).

use std::collections::BTreeMap;

use toml::Value;

use super::allocate::{NodeDemand, Sector};
use super::crop::{Coefficient, Crop, Field, Method, Rule, Soil, Stages};
use super::level_rule::{LevelRule, RestrictionTable, Standing};

/// Cells of a land-use class raster per unit: area in ha of every class in every unit.
/// `class[c]` is the class index of cell `c` (values `>= classes` are skipped), `labels[c]`
/// its unit (values `>= units` are skipped). Returns `area[unit][class]`.
pub fn unit_class_area_ha(
    labels: &[usize],
    class: &[u8],
    classes: usize,
    units: usize,
    cell_area_ha: f64,
) -> Vec<Vec<f64>> {
    assert_eq!(labels.len(), class.len(), "one class per cell");
    let mut area = vec![vec![0.0; classes]; units];
    for (&u, &c) in labels.iter().zip(class) {
        if u < units && (c as usize) < classes {
            area[u][c as usize] += cell_area_ha;
        }
    }
    area
}

/// What a land-use class means for irrigation.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassRule {
    /// Index into [`RegionIrrigation::crops`].
    pub crop: usize,
    /// Index into [`RegionIrrigation::methods`].
    pub method: usize,
    /// Share of the class area that is irrigated, in [0, 1].
    pub irrigated_share: f64,
}

/// Parsed crop, soil, method and class tables of a region.
#[derive(Clone, Debug)]
pub struct RegionIrrigation {
    pub crop_names: Vec<String>,
    pub crops: Vec<Crop>,
    pub method_names: Vec<String>,
    pub methods: Vec<Method>,
    pub soil: Soil,
    /// Soils of the irrigated fields and their shares of the area (`[[soil_class]]`; without them [`Self::soil`]).
    pub soil_classes: Vec<(Soil, f64)>,
    pub coefficient: Coefficient,
    pub rule: Rule,
    /// Depth of one pass at the well, mm, of the rule and of the crops that have their own (`pass_mm`; 0: no passes).
    pub pass_mm: (f64, Vec<Option<f64>>),
    /// `[crop_rule.<crop>]`: trigger (fraction of RAW) and season limit (mm) of a crop that replace those of [`Self::rule`].
    pub crop_rules: Vec<(Option<f64>, Option<f64>)>,
    /// `[rule] start_lowest_usable_capacity`: the farms start at different states of the soil, spread evenly from the
    /// start of the crop down to this share of the usable water; a farm below 0 never irrigates. `None`: all start
    /// alike, as do the crops with `fixed_start` in their `[crop_rule]` (`fixed_start[crop]`).
    pub lowest_start: Option<f64>,
    pub fixed_start: Vec<bool>,
    /// The irrigated fields keep their soil water over the winter (`[model] winter_carry_over`).
    pub carry_over: bool,
    /// Limits by the groundwater level (`[restriction]`).
    pub restriction: Option<RestrictionTable>,
    /// Land with irrigation equipment in the country, ha: the bound of an irrigation programme
    /// (`[model] irrigable_ha`; `None` = no bound).
    pub irrigable_ha: Option<f64>,
    /// Volume a permit grants in a calendar year, mm at the well over the irrigated land
    /// (`[model] permit_mm_year`); a pumping quota cuts it. `None` = the daily rate of the pumps only.
    pub permit_mm_year: Option<f64>,
    /// Multiplier of every class's irrigated share where no per-unit scale is given: the share
    /// of farmland that lies in an irrigation district (1 = the shares apply everywhere).
    pub default_unit_scale: f64,
    /// Growth of the irrigated area: (year, share of the area of the tables), by year. Empty = the
    /// area of the tables in every year ([`Self::area_share`]).
    pub history: Vec<(i32, f64)>,
    /// Class name -> rule (`None` for a class that is not simulated).
    pub class_names: Vec<String>,
    pub classes: Vec<Option<ClassRule>>,
}

fn num(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

/// A number in a table: either the number itself or a table with `value = x`.
fn get_num(t: &Value, key: &str) -> Option<f64> {
    let v = t.get(key)?;
    num(v).or_else(|| v.get("value").and_then(num))
}

fn get_array(t: &Value, key: &str, n: usize) -> Result<Vec<f64>, String> {
    let v = t.get(key).ok_or(format!("missing {key}"))?;
    let a = v
        .as_array()
        .or_else(|| v.get("value").and_then(Value::as_array))
        .ok_or(format!("{key} is not a list"))?;
    let out: Vec<f64> = a.iter().filter_map(num).collect();
    if out.len() != n {
        return Err(format!("{key} needs {n} numbers"));
    }
    Ok(out)
}

fn need(t: &Value, key: &str) -> Result<f64, String> {
    get_num(t, key).ok_or(format!("missing number {key}"))
}

/// Merges `over` into `base` table by table (scalars and lists of `over` win).
fn merge(base: &mut Value, over: &Value) {
    match (base, over) {
        (Value::Table(b), Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(bv) => merge(bv, v),
                    None => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, o) => *b = o.clone(),
    }
}

impl RegionIrrigation {
    /// Parses the common crop table and the region table (the region overrides crop entries
    /// with the same id, field by field, and may add crops).
    pub fn parse(common_crops: &str, region: &str) -> Result<Self, String> {
        let mut crops_doc: Value = common_crops
            .parse::<toml::Table>()
            .map_err(|e| format!("crop table: {e}"))?
            .into();
        let region_doc: Value = region
            .parse::<toml::Table>()
            .map_err(|e| format!("irrigation table: {e}"))?
            .into();
        if let Some(over) = region_doc.get("crop") {
            if crops_doc.get("crop").is_none() {
                crops_doc
                    .as_table_mut()
                    .ok_or("crop table is not a table")?
                    .insert("crop".into(), Value::Table(Default::default()));
            }
            merge(crops_doc.get_mut("crop").ok_or("crop table")?, over);
        }
        let crop_table = crops_doc
            .get("crop")
            .and_then(Value::as_table)
            .ok_or("no [crop.*] tables")?;
        let (mut crop_names, mut crops) = (Vec::new(), Vec::new());
        for (name, c) in crop_table {
            let stages = get_array(c, "stages_days", 4).map_err(|e| format!("crop {name}: {e}"))?;
            let kc = get_array(c, "kc", 3).map_err(|e| format!("crop {name}: {e}"))?;
            let kcb = get_array(c, "kcb", 3).map_err(|e| format!("crop {name}: {e}"))?;
            let f = |k: &str| need(c, k).map_err(|e| format!("crop {name}: {e}"));
            crops.push(Crop {
                kc: [kc[0], kc[1], kc[2]],
                kcb: [kcb[0], kcb[1], kcb[2]],
                stages: Stages {
                    initial: stages[0] as u32,
                    development: stages[1] as u32,
                    mid: stages[2] as u32,
                    late: stages[3] as u32,
                },
                plant_doy: f("plant_doy")? as u32,
                height_m: f("height_m")?,
                root_ini_m: f("root_ini_m")?,
                root_max_m: f("root_max_m")?,
                depletion_fraction: f("depletion_fraction")?,
                ky: f("ky")?,
            });
            crop_names.push(name.clone());
        }
        let soil_t = region_doc.get("soil").ok_or("no [soil] table")?;
        let soil = Soil {
            theta_fc: need(soil_t, "theta_fc")?,
            theta_wp: need(soil_t, "theta_wp")?,
            evaporation_depth_m: need(soil_t, "evaporation_depth_m")?,
            rew_mm: need(soil_t, "rew_mm")?,
        };
        let mut soil_classes = Vec::new();
        for c in region_doc
            .get("soil_class")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
        {
            let f = |k: &str| need(c, k).map_err(|e| format!("soil_class: {e}"));
            let own = Soil {
                theta_fc: f("theta_fc")?,
                theta_wp: f("theta_wp")?,
                ..soil
            };
            let share = f("share")?;
            if own.theta_fc <= own.theta_wp || share <= 0.0 {
                return Err("soil_class: needs theta_fc above theta_wp and a share above 0".into());
            }
            soil_classes.push((own, share));
        }
        let total: f64 = soil_classes.iter().map(|c| c.1).sum();
        if !soil_classes.is_empty() && (total - 1.0).abs() > 1e-3 {
            return Err(format!("soil_class: the shares add up to {total}, not 1"));
        }
        soil_classes.iter_mut().for_each(|c| c.1 /= total);
        let method_table = region_doc
            .get("method")
            .and_then(Value::as_table)
            .ok_or("no [method.*] tables")?;
        let (mut method_names, mut methods) = (Vec::new(), Vec::new());
        for (name, m) in method_table {
            methods.push(Method {
                efficiency: need(m, "efficiency").map_err(|e| format!("method {name}: {e}"))?,
                wetted_fraction: need(m, "wetted_fraction")
                    .map_err(|e| format!("method {name}: {e}"))?,
            });
            method_names.push(name.clone());
        }
        let coefficient = match region_doc
            .get("model")
            .and_then(|m| m.get("coefficient"))
            .and_then(Value::as_str)
            .unwrap_or("dual")
        {
            "single" => Coefficient::Single,
            "dual" => Coefficient::Dual,
            other => return Err(format!("model.coefficient {other:?}: use single or dual")),
        };
        let mut rule = Rule::default();
        if let Some(r) = region_doc.get("rule") {
            if let Some(v) = get_num(r, "trigger_fraction_of_raw") {
                rule.trigger_fraction_of_raw = v;
            }
            if let Some(v) = get_num(r, "max_net_mm_day") {
                rule.max_net_mm = v;
            }
            if let Some(v) = get_num(r, "season_limit_mm") {
                rule.season_limit_mm = v;
            }
            if let Some(v) = r.get("stop_in_late_stage").and_then(Value::as_bool) {
                rule.stop_in_late_stage = v;
            }
        }
        let mut crop_rules = vec![(None, None); crops.len()];
        let rule_pass = region_doc.get("rule").and_then(|r| get_num(r, "pass_mm"));
        let mut pass_mm = (rule_pass.unwrap_or(0.0).max(0.0), vec![None; crops.len()]);
        for (name, r) in region_doc
            .get("crop_rule")
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
        {
            let c = crop_names
                .iter()
                .position(|n| n == name)
                .ok_or(format!("crop_rule: unknown crop {name}"))?;
            // The usable water left at the start of irrigation, against the readily available share.
            if let Some(v) = get_num(r, "start_at_usable_capacity") {
                if !(0.0..1.0).contains(&v) {
                    return Err(format!("crop_rule {name}: start_at_usable_capacity"));
                }
                crop_rules[c].0 = Some((1.0 - v) / crops[c].depletion_fraction);
            }
            crop_rules[c].1 = get_num(r, "season_limit_mm");
            pass_mm.1[c] = get_num(r, "pass_mm");
        }
        let lowest_start =
            (region_doc.get("rule")).and_then(|r| get_num(r, "start_lowest_usable_capacity"));
        if lowest_start.is_some_and(|v| !(-1.0..1.0).contains(&v)) {
            return Err("rule: start_lowest_usable_capacity must lie from -1 to 1".into());
        }
        let fixed_start = (crop_names.iter())
            .map(|n| {
                (region_doc.get("crop_rule"))
                    .and_then(|r| r.get(n)?.get("fixed_start")?.as_bool())
                    .unwrap_or(false)
            })
            .collect();
        let restriction = RestrictionTable::parse(&region_doc)?;
        if let Some(r) = &restriction {
            let known = |list: &[String], names: &[String]| list.iter().all(|x| names.contains(x));
            if !known(&r.first_year_crops, &crop_names) || !known(&r.exempt_methods, &method_names)
            {
                return Err("restriction: unknown crop or method".into());
            }
        }
        let mut history = Vec::new();
        for h in region_doc
            .get("history")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
        {
            let year = need(h, "year").map_err(|e| format!("history: {e}"))? as i32;
            let share = need(h, "share").map_err(|e| format!("history: {e}"))?;
            if !(0.0..=1.0).contains(&share)
                || history.last().is_some_and(|l: &(i32, f64)| l.0 >= year)
            {
                return Err("history: needs rising years and shares from 0 to 1".into());
            }
            history.push((year, share));
        }
        let (mut class_names, mut classes) = (Vec::new(), Vec::new());
        for c in region_doc
            .get("class")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
        {
            let name = c
                .get("name")
                .and_then(Value::as_str)
                .ok_or("class without name")?;
            let rule = match c.get("crop").and_then(Value::as_str) {
                None => None,
                Some(crop) => {
                    let ci = crop_names
                        .iter()
                        .position(|n| n == crop)
                        .ok_or(format!("class {name}: unknown crop {crop}"))?;
                    let method = c.get("method").and_then(Value::as_str).unwrap_or("");
                    let mi = method_names
                        .iter()
                        .position(|n| n == method)
                        .ok_or(format!("class {name}: unknown method {method:?}"))?;
                    Some(ClassRule {
                        crop: ci,
                        method: mi,
                        irrigated_share: need(c, "irrigated_share")
                            .map_err(|e| format!("class {name}: {e}"))?
                            .clamp(0.0, 1.0),
                    })
                }
            };
            class_names.push(name.to_string());
            classes.push(rule);
        }
        Ok(Self {
            crop_names,
            crops,
            method_names,
            methods,
            soil,
            soil_classes,
            coefficient,
            rule,
            pass_mm,
            crop_rules,
            lowest_start,
            fixed_start,
            carry_over: (region_doc.get("model"))
                .and_then(|m| m.get("winter_carry_over")?.as_bool())
                .unwrap_or(false),
            restriction,
            irrigable_ha: region_doc
                .get("model")
                .and_then(|m| get_num(m, "irrigable_ha")),
            permit_mm_year: region_doc
                .get("model")
                .and_then(|m| get_num(m, "permit_mm_year")),
            default_unit_scale: region_doc
                .get("model")
                .and_then(|m| get_num(m, "default_unit_scale"))
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
            history,
            class_names,
            classes,
        })
    }

    /// Share of the irrigated area of the tables that is irrigated in `year`: linear between the
    /// years of [`Self::history`], constant outside them, 1 without a history.
    pub fn area_share(&self, year: i32) -> f64 {
        area_share(&self.history, year)
    }

    /// Index of a class name in the region table.
    pub fn class_index(&self, name: &str) -> Option<usize> {
        self.class_names.iter().position(|n| n == name)
    }
}

/// See [`RegionIrrigation::area_share`].
pub fn area_share(history: &[(i32, f64)], year: i32) -> f64 {
    let (Some(first), Some(last)) = (history.first(), history.last()) else {
        return 1.0;
    };
    if year <= first.0 {
        return first.1;
    }
    history
        .windows(2)
        .find(|w| year <= w[1].0)
        .map_or(last.1, |w| {
            let f = f64::from(year - w[0].0) / f64::from(w[1].0 - w[0].0);
            w[0].1 + f * (w[1].1 - w[0].1)
        })
}

/// A finished season of one field group.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Harvest {
    pub unit: usize,
    /// Index into [`RegionIrrigation::crops`].
    pub crop: usize,
    pub irrigated: bool,
    pub area_ha: f64,
    /// Relative yield `Ya/Ym` (FAO Paper 33 Ky model).
    pub yield_ratio: f64,
    /// Evapotranspiration and net irrigation of the season, mm.
    pub etc_mm: f64,
    pub irrigation_mm: f64,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct FieldGroup {
    unit: usize,
    crop: usize,
    irrigated: bool,
    area_ha: f64,
    /// Area of the group as built, before the levers ([`IrrigationSystem::set_levers`]).
    base_area_ha: f64,
    field: Field,
    /// What the group loses when its unit is restricted ([`LevelRule`]).
    #[serde(default)]
    standing: Standing,
    /// Net depth requested at the start of today, mm.
    requested_net_mm: f64,
}

/// Water use of one unit on one day, m3.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitDay {
    /// Gross withdrawal requested, m3.
    pub requested_gross_m3: f64,
    /// Net water applied to the root zone, m3.
    pub applied_net_m3: f64,
    /// Gross withdrawal for that, m3.
    pub applied_gross_m3: f64,
    /// Crop evapotranspiration of irrigated and rainfed fields, m3.
    pub etc_m3: f64,
    /// Deep percolation below the root zone, m3.
    pub deep_percolation_m3: f64,
    /// Surface runoff, m3.
    pub runoff_m3: f64,
}

/// Fields of all units, run day by day.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct IrrigationSystem {
    groups: Vec<FieldGroup>,
    units: usize,
    /// Crop names of the region table (index = `Harvest::crop`).
    crop_names: Vec<String>,
    harvests: Vec<Harvest>,
    /// Area-weighted application efficiency of the irrigated fields of every unit (constant: the
    /// areas and methods do not change), kept so that the daily lookup does not scan all groups.
    unit_efficiency: Vec<f64>,
}

impl IrrigationSystem {
    /// Builds the fields. `area_ha[unit][class]` is the area of each class table entry per
    /// unit (see [`unit_class_area_ha`]); `unit_scale[unit]` multiplies the irrigated share of
    /// the unit (from the irrigated area of its districts; above 1 where a district irrigates more
    /// than the class shares say, the share itself stays at most 1); without it the table's
    /// `default_unit_scale` applies.
    pub fn new(table: &RegionIrrigation, area_ha: &[Vec<f64>], unit_scale: Option<&[f64]>) -> Self {
        let units = area_ha.len();
        // One group per (unit, crop, method, irrigated).
        let mut sum: BTreeMap<(usize, usize, usize, bool), f64> = BTreeMap::new();
        for (u, row) in area_ha.iter().enumerate() {
            let scale = unit_scale
                .map_or(table.default_unit_scale, |s| s[u])
                .max(0.0);
            for (c, &a) in row.iter().enumerate() {
                let Some(Some(rule)) = table.classes.get(c) else {
                    continue;
                };
                if a <= 0.0 {
                    continue;
                }
                let share = (rule.irrigated_share * scale).clamp(0.0, 1.0);
                for (irrigated, part) in [(true, share), (false, 1.0 - share)] {
                    if part > 0.0 {
                        *sum.entry((u, rule.crop, rule.method, irrigated))
                            .or_default() += a * part;
                    }
                }
            }
        }
        // The irrigated land is split by soil; the rainfed fields keep the mean soil of the region.
        let one = [(table.soil, 1.0)];
        let soils: &[(Soil, f64)] = match table.soil_classes.as_slice() {
            [] => &one,
            s => s,
        };
        let groups = sum
            .into_iter()
            .flat_map(|(key, area)| {
                let split = if key.3 { soils } else { &one[..] };
                let n = split.len();
                let spread = key.3 && table.lowest_start.is_some() && !table.fixed_start[key.1];
                // Place of the farms between the first and the last to start: two groups on every soil, one from
                // the early and one from the late half, so that every soil has the same mean.
                let places = move |s: usize| {
                    let at = |k: usize| Some((k as f64 + 0.5) / (2 * n) as f64);
                    if spread {
                        vec![at(s), at(2 * n - 1 - s)]
                    } else {
                        vec![None]
                    }
                };
                (split.iter().enumerate()).flat_map(move |(s, (soil, share))| {
                    let places = places(s);
                    let part = area * share / places.len() as f64;
                    places.into_iter().map(move |p| (key, *soil, part, p))
                })
            })
            .map(|((unit, crop, method, irrigated), soil, area_ha, place)| {
                let mut rule = table.rule;
                let (trigger, limit) = table.crop_rules[crop];
                rule.trigger_fraction_of_raw = trigger.unwrap_or(rule.trigger_fraction_of_raw);
                if let (Some(place), Some(lowest)) = (place, table.lowest_start) {
                    let p = table.crops[crop].depletion_fraction;
                    let first = 1.0 - rule.trigger_fraction_of_raw * p;
                    let start = first - place * (first - lowest).max(0.0);
                    rule.trigger_fraction_of_raw = (1.0 - start) / p;
                }
                rule.season_limit_mm = limit.unwrap_or(rule.season_limit_mm);
                rule.pass_mm = table.pass_mm.1[crop].unwrap_or(table.pass_mm.0)
                    * table.methods[method].efficiency;
                let standing = match &table.restriction {
                    Some(r) if r.exempt_methods.contains(&table.method_names[method]) => {
                        Standing::Exempt
                    }
                    Some(r) if r.first_year_crops.contains(&table.crop_names[crop]) => {
                        Standing::First
                    }
                    Some(_) => Standing::Later,
                    None => Standing::Exempt,
                };
                if !irrigated {
                    // A rainfed field never irrigates.
                    rule.trigger_fraction_of_raw = f64::INFINITY;
                }
                FieldGroup {
                    unit,
                    crop,
                    irrigated,
                    area_ha,
                    base_area_ha: area_ha,
                    field: {
                        let mut f = Field::new(
                            table.crops[crop].clone(),
                            soil,
                            table.methods[method],
                            table.coefficient,
                            rule,
                        );
                        f.carry_over = irrigated && table.carry_over;
                        f
                    },
                    standing,
                    requested_net_mm: 0.0,
                }
            })
            .collect();
        let groups: Vec<FieldGroup> = groups;
        let (mut a, mut e) = (vec![0.0; units], vec![0.0; units]);
        for g in groups.iter().filter(|g| g.irrigated) {
            a[g.unit] += g.area_ha;
            e[g.unit] += g.area_ha * g.field.method.efficiency;
        }
        let unit_efficiency = a
            .iter()
            .zip(&e)
            .map(|(a, e)| if *a > 0.0 { e / a } else { 1.0 })
            .collect();
        Self {
            groups,
            units,
            crop_names: table.crop_names.clone(),
            harvests: Vec::new(),
            unit_efficiency,
        }
    }

    /// Crop names of the region table (index = [`Harvest::crop`]).
    pub fn crop_names(&self) -> &[String] {
        &self.crop_names
    }

    /// Area of every crop as built (before the levers), ha, indexed like [`Self::crop_names`].
    pub fn base_area_by_crop(&self) -> Vec<f64> {
        let mut a = vec![0.0; self.crop_names.len()];
        for g in &self.groups {
            a[g.crop] += g.base_area_ha;
        }
        a
    }

    /// The system with the irrigated fields and the rainfed fields of the crops `keep` accepts
    /// (by name): the rainfed fields ask for no water, they are kept for their yield and
    /// evapotranspiration (the food system of the game, `upstream_game::food`).
    pub fn irrigated_and_crops(mut self, keep: impl Fn(&str) -> bool) -> Self {
        let names = self.crop_names.clone();
        self.groups
            .retain(|g| g.irrigated || keep(names[g.crop].as_str()));
        self
    }

    /// Applies the levers to the areas as built: `crop_factor[crop]` scales the area of every
    /// field of a crop (crop choice; missing entries count 1), and `irrigation_expansion` adds
    /// that multiple of the irrigated area of every (unit, crop) to it, taken from the rainfed
    /// field of the same unit and crop as far as it has area (an irrigation programme). A negative
    /// expansion (down to -1) gives that share of the irrigated area back to the rainfed fields (the
    /// years before the irrigation was built, [`RegionIrrigation::area_share`]).
    pub fn set_levers(&mut self, crop_factor: &[f64], irrigation_expansion: f64) {
        let e = irrigation_expansion.max(-1.0);
        let factor = |c: usize| crop_factor.get(c).copied().unwrap_or(1.0).max(0.0);
        // Rainfed area available per (unit, crop) and the area the irrigated fields ask for.
        let mut rainfed: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        let mut wanted: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for g in &self.groups {
            let a = g.base_area_ha * factor(g.crop);
            let key = (g.unit, g.crop);
            if g.irrigated {
                *wanted.entry(key).or_default() += a * e;
            } else {
                *rainfed.entry(key).or_default() += a;
            }
        }
        // Share of the wanted expansion each (unit, crop) can take from its rainfed area.
        let take: BTreeMap<(usize, usize), f64> = wanted
            .iter()
            .map(|(k, w)| {
                let r = rainfed.get(k).copied().unwrap_or(0.0);
                let take = if *w > 0.0 {
                    (r / w).min(1.0)
                } else if *w < 0.0 {
                    1.0
                } else {
                    0.0
                };
                (*k, take)
            })
            .collect();
        for g in &mut self.groups {
            let a = g.base_area_ha * factor(g.crop);
            let key = (g.unit, g.crop);
            g.area_ha = if g.irrigated {
                a * (1.0 + e * take.get(&key).copied().unwrap_or(0.0))
            } else {
                let moved = wanted.get(&key).copied().unwrap_or(0.0)
                    * take.get(&key).copied().unwrap_or(0.0);
                let r = rainfed.get(&key).copied().unwrap_or(0.0);
                if r > 0.0 {
                    a * (1.0 - moved / r).max(0.0)
                } else {
                    a
                }
            };
        }
    }

    /// The system without its rainfed fields: they never ask for water, so a caller that uses only
    /// the demand, the efficiency and the irrigated area (the game) need not step them. Their harvests
    /// and evapotranspiration are then missing from [`IrrigationSystem::step`].
    pub fn irrigated_only(mut self) -> Self {
        self.groups.retain(|g| g.irrigated);
        self
    }

    pub fn units(&self) -> usize {
        self.units
    }

    /// Irrigated area of each unit, ha.
    pub fn irrigated_area_ha(&self) -> Vec<f64> {
        let mut a = vec![0.0; self.units];
        for g in self.groups.iter().filter(|g| g.irrigated) {
            a[g.unit] += g.area_ha;
        }
        a
    }

    /// Area of each unit that got water in the season now running or last finished (at least 1 mm), ha: the
    /// irrigated area of the calendar year when read in autumn or winter.
    pub fn watered_area_ha(&self) -> Vec<f64> {
        let mut a = vec![0.0; self.units];
        for g in self.groups.iter().filter(|g| g.irrigated) {
            if g.field.season_irrigation_mm() >= 1.0 {
                a[g.unit] += g.area_ha;
            }
        }
        a
    }

    /// Irrigated area of each unit as built, before the levers, ha.
    pub fn base_irrigated_ha(&self) -> Vec<f64> {
        let mut a = vec![0.0; self.units];
        for g in self.groups.iter().filter(|g| g.irrigated) {
            a[g.unit] += g.base_area_ha;
        }
        a
    }

    /// Gross demand of every unit today, m3/day, from the state at the start of the day.
    /// Call once per day before [`IrrigationSystem::step`]; the requests are kept for the step.
    pub fn demand_m3d(&mut self, doy: u32) -> Vec<f64> {
        self.demand_under(doy, 0, None)
    }

    /// [`Self::demand_m3d`] on a day of `year` with the limits of `rule`: the barred share of a field asks for nothing.
    pub fn demand_under(&mut self, doy: u32, year: i32, rule: Option<&LevelRule>) -> Vec<f64> {
        let mut d = vec![0.0; self.units];
        for g in &mut self.groups {
            let open = 1.0 - rule.map_or(0.0, |r| r.barred_share(g.unit, g.standing, year));
            g.requested_net_mm = if g.irrigated && open > 0.0 {
                open * g.field.net_demand_mm(doy)
            } else {
                0.0
            };
            d[g.unit] += g.field.gross_mm(g.requested_net_mm) * g.area_ha * 10.0;
        }
        d
    }

    /// Area-weighted application efficiency of the irrigated fields of `unit` (1 without any),
    /// the consumptive fraction of the unit's irrigation demand.
    pub fn efficiency(&self, unit: usize) -> f64 {
        self.unit_efficiency.get(unit).copied().unwrap_or(1.0)
    }

    /// The unit's irrigation as a demand of the allocation module: `demand_m3d` from
    /// [`IrrigationSystem::demand_m3d`], consumptive fraction = efficiency, self-supplied.
    pub fn node_demand(&self, unit: usize, demand_m3d: f64, seniority: u32) -> NodeDemand {
        NodeDemand {
            sector: Sector::Agriculture,
            demand_m3d,
            consumptive_fraction: self.efficiency(unit),
            public: false,
            permit_m3d: None,
            seniority,
        }
    }

    /// Advances all fields one day. `et0_mm[u]` and `precipitation_mm[u]` are the unit's
    /// reference evapotranspiration and precipitation, `delivered_fraction[u]` the share of
    /// today's demand that the water system delivered (1 where all was delivered).
    pub fn step(
        &mut self,
        doy: u32,
        et0_mm: &[f64],
        precipitation_mm: &[f64],
        delivered_fraction: &[f64],
    ) -> Vec<UnitDay> {
        let mut out = vec![UnitDay::default(); self.units];
        for g in &mut self.groups {
            let u = g.unit;
            let frac = delivered_fraction[u].clamp(0.0, 1.0);
            let net = g.requested_net_mm * frac;
            let (day, season) = g.field.step(doy, et0_mm[u], precipitation_mm[u], net);
            let m3 = g.area_ha * 10.0;
            let o = &mut out[u];
            o.requested_gross_m3 += g.field.gross_mm(g.requested_net_mm) * m3;
            o.applied_net_m3 += day.irrigation_mm * m3;
            o.applied_gross_m3 += g.field.gross_mm(day.irrigation_mm) * m3;
            o.etc_m3 += day.etc_mm * m3;
            o.deep_percolation_m3 += day.deep_percolation_mm * m3;
            o.runoff_m3 += day.runoff_mm * m3;
            if let Some(s) = season {
                self.harvests.push(Harvest {
                    unit: u,
                    crop: g.crop,
                    irrigated: g.irrigated,
                    area_ha: g.area_ha,
                    yield_ratio: s.yield_ratio,
                    etc_mm: s.etc_mm,
                    irrigation_mm: s.irrigation_mm,
                });
            }
            g.requested_net_mm = 0.0;
        }
        out
    }

    /// Seasons finished since the last call (for the society module: yield loss by crop).
    pub fn take_harvests(&mut self) -> Vec<Harvest> {
        std::mem::take(&mut self.harvests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CROPS: &str = r#"
[crop.maize]
kc = [0.30, 1.20, 0.60]
kcb = [0.15, 1.15, 0.50]
stages_days = [30, 40, 50, 30]
plant_doy = 110
height_m = 2.0
root_ini_m = 0.3
root_max_m = 1.0
depletion_fraction = 0.55
ky = 1.25
[crop.grass]
kc = [0.4, 0.95, 0.85]
kcb = [0.3, 0.9, 0.8]
stages_days = [10, 20, 100, 60]
plant_doy = 90
height_m = 0.3
root_ini_m = 0.3
root_max_m = 1.0
depletion_fraction = 0.6
ky = 1.1
"#;

    const REGION: &str = r#"
[soil]
theta_fc = 0.25
theta_wp = 0.12
evaporation_depth_m = 0.10
rew_mm = 9.0
[method.sprinkler]
efficiency = 0.75
wetted_fraction = 1.0
[method.drip]
efficiency = 0.9
wetted_fraction = 0.35
[crop.maize]
plant_doy = 120
[[class]]
name = "A"
crop = "maize"
method = "sprinkler"
irrigated_share = 0.5
[[class]]
name = "B"
crop = "grass"
method = "drip"
irrigated_share = 0.0
[[class]]
name = "C"
"#;

    fn table() -> RegionIrrigation {
        RegionIrrigation::parse(CROPS, REGION).unwrap()
    }

    /// The shipped tables parse, every class names a crop and a method, values are plausible.
    #[test]
    fn shipped_region_tables_parse() {
        let common = include_str!("../../../../regions/common/crops.toml");
        let austria = include_str!("../../../../regions/austria/irrigation.toml");
        let t = RegionIrrigation::parse(common, austria).unwrap();
        assert!(t.crops.len() >= 10 && t.classes.len() > 30);
        for (name, c) in t.crop_names.iter().zip(&t.crops) {
            let days = c.stages.total();
            assert!((60..=300).contains(&days), "{name}: {days} days");
            assert!(
                c.depletion_fraction > 0.1 && c.depletion_fraction < 0.8,
                "{name}"
            );
            assert!(
                c.root_max_m >= c.root_ini_m && c.ky > 0.5 && c.ky < 1.5,
                "{name}"
            );
            assert!(
                c.kcb[1] <= c.kc[1] + 1e-9 && c.kcb[1] > 0.5,
                "{name}: Kcb mid above Kc mid"
            );
        }
        assert!(
            t.classes
                .iter()
                .flatten()
                .all(|r| (0.0..=1.0).contains(&r.irrigated_share))
        );
        assert!(t.class_index("WEIN").is_some());
        assert_eq!(t.coefficient, Coefficient::Dual);
    }

    #[test]
    fn region_table_overrides_the_common_crop_field_by_field() {
        let t = table();
        let m = t.crop_names.iter().position(|n| n == "maize").unwrap();
        assert_eq!(t.crops[m].plant_doy, 120);
        assert_eq!(t.crops[m].ky, 1.25);
        assert_eq!(t.classes.len(), 3);
        assert!(t.classes[2].is_none());
        assert!(RegionIrrigation::parse(CROPS, "[soil]\n").is_err());
    }

    #[test]
    fn class_areas_per_unit_from_raster_and_labels() {
        let labels = [0, 0, 1, 1, 1, usize::MAX];
        let class = [0u8, 1, 0, 0, 255, 0];
        let a = unit_class_area_ha(&labels, &class, 2, 2, 0.0625);
        assert_eq!(a, vec![vec![0.0625, 0.0625], vec![0.125, 0.0]]);
    }

    #[test]
    fn irrigated_area_splits_by_share_and_conserves_the_class_area() {
        let t = table();
        let sys = IrrigationSystem::new(&t, &[vec![100.0, 40.0, 7.0], vec![0.0, 0.0, 0.0]], None);
        let irrigated = sys.irrigated_area_ha();
        assert!((irrigated[0] - 50.0).abs() < 1e-9 && irrigated[1] == 0.0);
        let total: f64 = sys.groups.iter().map(|g| g.area_ha).sum();
        assert!((total - 140.0).abs() < 1e-9, "class C is not simulated");
        // Scaling the unit's share (a map of irrigable land) scales the irrigated area.
        let scaled = IrrigationSystem::new(&t, &[vec![100.0, 0.0, 0.0]], Some(&[0.2]));
        assert!((scaled.irrigated_area_ha()[0] - 10.0).abs() < 1e-9);
        // The table default applies without a per-unit scale.
        let mut t2 = table();
        t2.default_unit_scale = 0.1;
        let dflt = IrrigationSystem::new(&t2, &[vec![100.0, 0.0, 0.0]], None);
        assert!((dflt.irrigated_area_ha()[0] - 5.0).abs() < 1e-9);
    }

    /// Runs `days` days of dry weather for one unit and returns the gross demand series.
    fn dry_run(sys: &mut IrrigationSystem, days: u32, deliver: f64) -> Vec<f64> {
        (0..days)
            .map(|k| {
                let doy = (100 + k) % 365 + 1;
                let d = sys.demand_m3d(doy);
                sys.step(doy, &[5.0], &[0.0], &[deliver]);
                d[0]
            })
            .collect()
    }

    #[test]
    fn farms_start_at_different_states_of_the_soil_and_some_never() {
        let mut region: toml::Table = REGION.parse().unwrap();
        let rule: toml::Table = "start_lowest_usable_capacity = -0.45".parse().unwrap();
        region.insert("rule".into(), Value::Table(rule));
        let t = RegionIrrigation::parse(CROPS, &region.to_string()).unwrap();
        let area = [vec![100.0, 0.0, 0.0]];
        let sys = IrrigationSystem::new(&t, &area, None);
        assert!((sys.irrigated_area_ha()[0] - 50.0).abs() < 1e-9);
        // Starts of the crop: 45 % of the usable water left; spread down to -45 %: one farm of two never starts.
        let raw = |g: &FieldGroup| 1.0 - g.field.rule.trigger_fraction_of_raw * 0.55;
        let starts: Vec<f64> = (sys.groups.iter())
            .filter(|g| g.irrigated)
            .map(raw)
            .collect();
        assert_eq!(starts.len(), 2);
        assert!((starts[0] - 0.225).abs() < 1e-9 && (starts[1] + 0.225).abs() < 1e-9);
        let use_of = |t: &RegionIrrigation| -> f64 {
            dry_run(&mut IrrigationSystem::new(t, &area, None), 200, 1.0)
                .iter()
                .sum()
        };
        let all = use_of(&table());
        assert!(use_of(&t) > 0.0 && use_of(&t) < 0.6 * all);
        // A crop of contracts keeps its start.
        let fixed: toml::Table = "[maize]\nfixed_start = true".parse().unwrap();
        region.insert("crop_rule".into(), Value::Table(fixed));
        let t = RegionIrrigation::parse(CROPS, &region.to_string()).unwrap();
        assert!((use_of(&t) - all).abs() < 1e-6 * all);
    }

    #[test]
    fn demand_scales_with_area_and_water_flows_in_m3() {
        let t = table();
        let mut one = IrrigationSystem::new(&t, &[vec![100.0, 0.0, 0.0]], None);
        let mut two = IrrigationSystem::new(&t, &[vec![200.0, 0.0, 0.0]], None);
        let a = dry_run(&mut one, 150, 1.0);
        let b = dry_run(&mut two, 150, 1.0);
        let (sa, sb): (f64, f64) = (a.iter().sum(), b.iter().sum());
        assert!(sa > 0.0);
        assert!((sb / sa - 2.0).abs() < 1e-9);
        // 50 ha irrigated: gross depth per ha is the sum over 10 m3 per mm per ha.
        let gross_mm = sa / (50.0 * 10.0);
        assert!(
            gross_mm > 50.0 && gross_mm < 600.0,
            "season gross {gross_mm} mm"
        );
    }

    #[test]
    fn water_shortage_lowers_the_yield_of_irrigated_fields() {
        let t = table();
        let run = |deliver: f64| {
            let mut sys = IrrigationSystem::new(&t, &[vec![100.0, 0.0, 0.0]], None);
            dry_run(&mut sys, 200, deliver);
            let h = sys.take_harvests();
            assert!(sys.take_harvests().is_empty());
            let irrigated = h.iter().find(|x| x.irrigated).unwrap().yield_ratio;
            let rainfed = h.iter().find(|x| !x.irrigated).unwrap().yield_ratio;
            (irrigated, rainfed)
        };
        let (full, rainfed) = run(1.0);
        let (half, rainfed2) = run(0.5);
        let (none, _) = run(0.0);
        // Half deliveries are topped up on the following days, so the loss is small, but
        // never below the rainfed yield and never above the fully supplied one.
        assert!(full >= half - 0.02 && half > none, "{full} {half} {none}");
        assert!(full > none + 0.5);
        assert!((rainfed - rainfed2).abs() < 1e-12 && rainfed < full);
        assert!(
            (none - rainfed).abs() < 1e-9,
            "no water is the rainfed yield"
        );
    }

    #[test]
    fn efficiency_is_the_area_weighted_consumptive_fraction() {
        let t = table();
        let sys = IrrigationSystem::new(&t, &[vec![100.0, 0.0, 0.0], vec![0.0, 10.0, 0.0]], None);
        assert!((sys.efficiency(0) - 0.75).abs() < 1e-12);
        assert_eq!(sys.efficiency(1), 1.0);
        let d = sys.node_demand(0, 12.0, 1900);
        assert_eq!(
            (d.sector, d.demand_m3d, d.seniority),
            (Sector::Agriculture, 12.0, 1900)
        );
    }

    /// Before the irrigation was built its area is rainfed: the crop area stays, the irrigated
    /// area follows the history of the table.
    #[test]
    fn the_history_gives_irrigated_area_back_to_the_rainfed_fields() {
        let region = format!(
            "{REGION}\n[[history]]\nyear = 1960\nshare = 0.1\n[[history]]\nyear = 1980\nshare = 0.9\n"
        );
        let t = RegionIrrigation::parse(CROPS, &region).unwrap();
        assert_eq!((t.area_share(1950), t.area_share(2000)), (0.1, 0.9));
        assert!((t.area_share(1970) - 0.5).abs() < 1e-12);
        assert_eq!(table().area_share(1950), 1.0);
        let falling = region.replace("year = 1980", "year = 1950");
        assert!(RegionIrrigation::parse(CROPS, &falling).is_err());
        // Class A irrigates half of its area at scale 1; a scale of 1.5 gives three quarters, and
        // the share never passes the area of the class.
        for (scale, share) in [(1.5, 0.75), (4.0, 1.0)] {
            let mut sys = IrrigationSystem::new(&t, &[vec![100.0, 0.0, 0.0]], Some(&[scale]));
            assert!((sys.irrigated_area_ha()[0] - 100.0 * share).abs() < 1e-9);
            sys.set_levers(&[], t.area_share(1950) - 1.0);
            assert!((sys.irrigated_area_ha()[0] - 10.0 * share).abs() < 1e-9);
            let rainfed: f64 = sys
                .groups
                .iter()
                .filter(|g| !g.irrigated)
                .map(|g| g.area_ha)
                .sum();
            if share < 1.0 {
                assert!((rainfed - 92.5).abs() < 1e-9);
            }
        }
    }

    /// With a daily depth a field asks for what the equipment can apply, day after day, and not
    /// for the whole refill again and again: what is asked is what is applied, and the season
    /// still gets most of the depth of the full refill.
    #[test]
    fn a_daily_depth_spreads_the_refill_and_is_asked_once() {
        let mut t = table();
        t.rule.season_limit_mm = 100.0;
        let run = |t: &RegionIrrigation, wells_mm: f64| {
            let mut sys = IrrigationSystem::new(t, &[vec![100.0, 0.0, 0.0]], None);
            let (mut asked, mut got) = (0.0, 0.0);
            for doy in 100..280 {
                let d = sys.demand_m3d(doy)[0];
                let supply = wells_mm * 10.0 * sys.irrigated_area_ha()[0];
                let f = if d > 0.0 { (supply / d).min(1.0) } else { 1.0 };
                asked += d;
                got += sys.step(doy, &[5.0], &[0.5], &[f])[0].applied_gross_m3;
            }
            (asked, got)
        };
        let (asked, got) = run(&t, 10.0);
        assert!(got < 0.6 * asked, "{got} of {asked}");
        t.rule.max_net_mm = 7.5;
        let (asked_daily, got_daily) = run(&t, 10.0);
        assert!((got_daily / asked_daily - 1.0).abs() < 1e-9);
        assert!((got_daily / got - 1.0).abs() < 0.1, "{got_daily} {got}");
    }

    #[test]
    fn the_levers_move_area_between_crops_and_into_irrigation() {
        let t = table();
        let mut sys = IrrigationSystem::new(&t, &[vec![100.0, 40.0, 0.0]], None);
        let crops = sys.base_area_by_crop();
        let total: f64 = crops.iter().sum();
        let irrigated = sys.irrigated_area_ha()[0];
        // Doubling the irrigated area takes it from the rainfed fields of the same crops: the
        // total stays.
        sys.set_levers(&[], 1.0);
        let after: f64 = sys.groups.iter().map(|g| g.area_ha).sum();
        assert!((after - total).abs() < 1e-9);
        assert!(sys.irrigated_area_ha()[0] > irrigated * 1.5);
        // A crop factor scales its fields; back to the build at level zero.
        let mut factor = vec![1.0; crops.len()];
        factor[0] = 0.5;
        sys.set_levers(&factor, 0.0);
        let now: f64 = sys
            .groups
            .iter()
            .filter(|g| g.crop == 0)
            .map(|g| g.area_ha)
            .sum();
        assert!((now - 0.5 * crops[0]).abs() < 1e-9);
        sys.set_levers(&[], 0.0);
        assert!((sys.irrigated_area_ha()[0] - irrigated).abs() < 1e-9);
        // The rainfed fields of a crop can be dropped by name.
        let names = sys.crop_names().to_vec();
        let kept = IrrigationSystem::new(&t, &[vec![100.0, 40.0, 0.0]], None)
            .irrigated_and_crops(|c| c == names[0].as_str());
        assert!(kept.groups.iter().all(|g| g.irrigated || g.crop == 0));
    }

    #[test]
    fn a_crop_rule_sets_the_start_and_a_restriction_bars_the_named_crops() {
        use crate::water_use::level_rule::Levels;
        let region = REGION.replace("irrigated_share = 0.0", "irrigated_share = 1.0")
            + r#"
[model]
irrigable_ha = 900
permit_mm_year = 133
[crop_rule.maize]
start_at_usable_capacity = 0.3
season_limit_mm = 80
[restriction]
from_year = 1998
first_year_crops = ["maize"]
exempt_methods = ["drip"]
"#;
        let t = RegionIrrigation::parse(CROPS, &region).unwrap();
        let m = t.crop_names.iter().position(|n| n == "maize").unwrap();
        assert!((t.crop_rules[m].0.unwrap() - 0.7 / 0.55).abs() < 1e-9);
        assert_eq!(t.crop_rules[m].1, Some(80.0));
        assert_eq!(t.crop_rules[1 - m], (None, None));
        assert_eq!(
            (t.irrigable_ha, t.permit_mm_year),
            (Some(900.0), Some(133.0))
        );
        let bad = region.replace("[crop_rule.maize]", "[crop_rule.rice]");
        assert!(RegionIrrigation::parse(CROPS, &bad).is_err());

        let demand = |maize_ha: f64, rule: Option<&LevelRule>| -> f64 {
            let mut sys = IrrigationSystem::new(&t, &[vec![maize_ha, 40.0, 0.0]], None);
            (100..250)
                .map(|doy| {
                    let d = sys.demand_under(doy, 2022, rule)[0];
                    sys.step(doy, &[5.0], &[0.0], &[1.0]);
                    d
                })
                .sum()
        };
        let levels = Levels {
            limit_m: 10.0,
            warning_m: 11.0,
        };
        let mut rule = LevelRule::new(vec![Some(levels)], vec![true], 1998);
        let free = demand(100.0, Some(&rule));
        assert_eq!(free, demand(100.0, None));
        rule.update(&[9.0], 2022, |_| 0.0);
        let barred = demand(100.0, Some(&rule));
        // Only the drip lines of the grass keep their water.
        assert!(barred < free && (barred - demand(0.0, None)).abs() < 1e-6);
    }
}
