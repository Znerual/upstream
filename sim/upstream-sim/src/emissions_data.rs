//! World and country emissions tables from the raw downloads of `pipeline/emissions_download.py`.
//!
//! Inputs (raw files, read as text):
//!
//! - RCMIP v4.0.0 (identical to v5.1.0) emissions and radiative-forcing tables (Nicholls et al. 2021, GMD 14, 5203; wide
//!   CSV, one column per year, `World` region): the scenarios `historical` (1750 to 2014) and the SSP
//!   markers (`ssp126`, `ssp245`, `ssp370`, ... with a value every 5 to 10 years after 2015).
//! - PRIMAP-hist v2.6.1 (Gueschow et al. 2025, CC BY 4.0), country-reported priority series, which
//!   gives the world (`EARTH`) CO2, CH4 and N2O to 2023 and the greenhouse-gas total of a country.
//!
//! Output of [`build_world`] is the baseline table read by
//! [`crate::world_emissions::ScenarioTable`] (`year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2`), output
//! of [`country_history`] the annual emissions of a country in MtCO2e.
//!
//! # Splice (decisions, see `docs/modules/climate-game.md`)
//!
//! Per component (fossil and industrial CO2, land-use CO2, CH4, N2O) `A` is the last year with
//! data of the history of that component and `v(A)` its value:
//!
//! 1. up to the end `H` of the RCMIP history (2014): the RCMIP `historical` values;
//! 2. for components PRIMAP-hist covers (fossil CO2, CH4, N2O) the years `H+1..=L` (`L` = last
//!    PRIMAP-hist year, 2023) are the PRIMAP-hist world values multiplied by `k`, the mean ratio of
//!    the RCMIP history to PRIMAP-hist over the `scale_years` years up to `H`; the two inventories
//!    differ in scope (PRIMAP-hist excludes land use and, for CH4, part of the natural-gas and waste
//!    sources that RCMIP's CEDS-based history carries) and `k` keeps the level of RCMIP while taking
//!    the trend of the newer data;
//!    Land-use CO2 and the forcing of everything but the three gases have no observed series here:
//!    for the years `H+1..=L` they take the path of a reference scenario (SSP2-4.5 by default), with
//!    the same offset rule after `L`, so that the history up to `L` is the same in every baseline
//!    scenario (the scenarios differ from 2015 on, in aerosols and land use above all);
//! 3. after `A` the scenario path `s(y)` (linear interpolation between its anchor years) plus the
//!    offset `v(A) - s(A)` that fades linearly to zero over `fade_years`. The offset keeps the
//!    series continuous and keeps the signs right for land use, which can turn negative;
//! 4. the forcing of everything but CO2, CH4 and N2O is the sum of three parts, all relative to the
//!    pre-industrial state: (a) RCMIP's anthropogenic effective radiative forcing minus the three gas
//!    forcings (aerosols, ozone, halogens, albedo; zero in 1750); (b) the solar forcing minus its mean
//!    over 1750 to 1850; (c) the volcanic forcing minus its median over 1750 to 1850, up to `H`, and
//!    zero after `H`. RCMIP's volcanic series carries a background of about 0.18 W m-2 up to 2014 that
//!    its scenarios drop to zero by 2025; taken as forcing relative to 1750 that step would be a
//!    spurious cooling of 0.2 to 0.3 W m-2 (it made FaIR 0.15 K too cold over 1850 to 2023), so the
//!    background is removed and only eruptions up to 2014 count. Solar follows the row (its cycle
//!    continues in the scenarios). Observed eruptions after 2014 are not included.
//!
//! Units of the output: GtCO2, Mt CH4, Mt N2O per year, W m-2.

use std::collections::BTreeMap;

/// A series by year with the unit string of the source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub unit: String,
    pub values: BTreeMap<i32, f64>,
}

/// RCMIP variable names used by [`ScenarioSeries`].
pub mod rcmip_var {
    pub const FOSSIL: &str = "Emissions|CO2|MAGICC Fossil and Industrial";
    pub const AFOLU: &str = "Emissions|CO2|MAGICC AFOLU";
    pub const CH4: &str = "Emissions|CH4";
    pub const N2O: &str = "Emissions|N2O";
    pub const ERF_AEROSOL: &str = "Effective Radiative Forcing|Anthropogenic|Aerosols";
    pub const ERF_ANTH: &str = "Effective Radiative Forcing|Anthropogenic";
    pub const ERF_SOLAR: &str = "Effective Radiative Forcing|Natural|Solar";
    pub const ERF_VOLCANIC: &str = "Effective Radiative Forcing|Natural|Volcanic";
    pub const ERF_CO2: &str = "Effective Radiative Forcing|Anthropogenic|CO2";
    pub const ERF_CH4: &str = "Effective Radiative Forcing|Anthropogenic|CH4";
    pub const ERF_N2O: &str = "Effective Radiative Forcing|Anthropogenic|N2O";
}

/// Splits one CSV line, honouring double quotes.
fn split_csv(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    fields.push(current);
    fields
}

/// Year columns of a wide header: `(column index, year)`.
fn year_columns(header: &[String]) -> Vec<(usize, i32)> {
    header
        .iter()
        .enumerate()
        .filter_map(|(i, h)| h.trim().parse::<i32>().ok().map(|y| (i, y)))
        .collect()
}

fn column(header: &[String], name: &str) -> Result<usize, String> {
    header
        .iter()
        .position(|h| h.trim() == name)
        .ok_or_else(|| format!("column {name:?} missing in the header"))
}

/// Reads the rows of an RCMIP wide table for one scenario, the region `World` and the listed
/// variables, in one pass. Empty cells are skipped. Two rows with the same variable (two models)
/// are an error.
pub fn read_rcmip(
    text: &str,
    scenario: &str,
    variables: &[&str],
) -> Result<BTreeMap<String, Series>, String> {
    let mut lines = text.lines();
    let header = split_csv(lines.next().ok_or("empty RCMIP table")?);
    let (c_scn, c_reg, c_var, c_unit) = (
        column(&header, "Scenario")?,
        column(&header, "Region")?,
        column(&header, "Variable")?,
        column(&header, "Unit")?,
    );
    let years = year_columns(&header);
    let mut out = BTreeMap::new();
    for line in lines {
        // Cheap test before the full split: the scenario name must occur in the line.
        if !line.contains(scenario) {
            continue;
        }
        let f = split_csv(line);
        if f.len() <= c_var.max(c_scn).max(c_reg).max(c_unit)
            || f[c_scn] != scenario
            || f[c_reg] != "World"
            || !variables.contains(&f[c_var].as_str())
        {
            continue;
        }
        let mut series = Series {
            unit: f[c_unit].clone(),
            values: BTreeMap::new(),
        };
        for &(i, y) in &years {
            if let Some(cell) = f.get(i)
                && let Ok(v) = cell.trim().parse::<f64>()
                && v.is_finite()
            {
                series.values.insert(y, v);
            }
        }
        if out.insert(f[c_var].clone(), series).is_some() {
            return Err(format!(
                "RCMIP: variable {:?} of scenario {scenario:?} occurs twice",
                f[c_var]
            ));
        }
    }
    for v in variables {
        if !out.contains_key(*v) {
            return Err(format!(
                "RCMIP: no World row {v:?} for scenario {scenario:?}"
            ));
        }
    }
    Ok(out)
}

/// Selection of one PRIMAP-hist series.
pub struct PrimapQuery<'a> {
    /// `scenario (PRIMAP-hist)`: `HISTCR` (country-reported priority) or `HISTTP`.
    pub scenario: &'a str,
    /// ISO3 code of the area, `EARTH` for the world.
    pub area: &'a str,
    /// `entity`, for example `CO2`, `CH4`, `N2O` or `KYOTOGHG (AR6GWP100)`.
    pub entity: &'a str,
    /// `category (IPCC2006_PRIMAP)`, for example `M.0.EL` (national total without LULUCF).
    pub category: &'a str,
}

/// Reads one PRIMAP-hist series (values in the unit of the file, gigagrams per year).
pub fn read_primap(text: &str, q: &PrimapQuery) -> Result<Series, String> {
    let mut lines = text.lines();
    let header = split_csv(lines.next().ok_or("empty PRIMAP-hist table")?);
    let (c_scn, c_area, c_ent, c_unit, c_cat) = (
        column(&header, "scenario (PRIMAP-hist)")?,
        column(&header, "area (ISO3)")?,
        column(&header, "entity")?,
        column(&header, "unit")?,
        column(&header, "category (IPCC2006_PRIMAP)")?,
    );
    let years = year_columns(&header);
    for line in lines {
        if !line.contains(q.area) {
            continue;
        }
        let f = split_csv(line);
        if f.len() <= c_cat
            || f[c_scn] != q.scenario
            || f[c_area] != q.area
            || f[c_ent] != q.entity
            || f[c_cat] != q.category
        {
            continue;
        }
        let mut series = Series {
            unit: f[c_unit].clone(),
            values: BTreeMap::new(),
        };
        for &(i, y) in &years {
            if let Some(cell) = f.get(i)
                && let Ok(v) = cell.trim().parse::<f64>()
                && v.is_finite()
            {
                series.values.insert(y, v);
            }
        }
        return Ok(series);
    }
    Err(format!(
        "PRIMAP-hist: no row for {} {} {} {}",
        q.scenario, q.area, q.entity, q.category
    ))
}

/// Every area's series of one PRIMAP-hist scenario, entity and category in one pass over the
/// table, keyed by the area code (ISO3 countries, `EARTH` and the aggregates such as `EU27BX`).
pub fn read_primap_areas(
    text: &str,
    scenario: &str,
    entity: &str,
    category: &str,
) -> Result<BTreeMap<String, Series>, String> {
    let mut lines = text.lines();
    let header = split_csv(lines.next().ok_or("empty PRIMAP-hist table")?);
    let (c_scn, c_area, c_ent, c_unit, c_cat) = (
        column(&header, "scenario (PRIMAP-hist)")?,
        column(&header, "area (ISO3)")?,
        column(&header, "entity")?,
        column(&header, "unit")?,
        column(&header, "category (IPCC2006_PRIMAP)")?,
    );
    let years = year_columns(&header);
    let mut out = BTreeMap::new();
    for line in lines {
        if !(line.contains(scenario) && line.contains(entity) && line.contains(category)) {
            continue;
        }
        let f = split_csv(line);
        if f.len() <= c_cat || f[c_scn] != scenario || f[c_ent] != entity || f[c_cat] != category {
            continue;
        }
        let mut series = Series {
            unit: f[c_unit].clone(),
            values: BTreeMap::new(),
        };
        for &(i, y) in &years {
            if let Some(cell) = f.get(i)
                && let Ok(v) = cell.trim().parse::<f64>()
                && v.is_finite()
            {
                series.values.insert(y, v);
            }
        }
        out.insert(f[c_area].clone(), series);
    }
    if out.is_empty() {
        return Err(format!(
            "PRIMAP-hist: no rows for {scenario} {entity} {category}"
        ));
    }
    Ok(out)
}

/// Header line of the table of [`countries_csv`].
pub const COUNTRIES_HEADER: &str = "area,year,mt_co2e,world_mt_co2e";

/// The emissions of every area and the world total of the same entity and category in MtCO2e from
/// `first_year` on (`area,year,mt_co2e,world_mt_co2e`, rows of [`country_history`]); the world is
/// the area `EARTH` of `areas`. `header` lines are prefixed with `# `.
pub fn countries_csv(
    areas: &BTreeMap<String, Series>,
    first_year: i32,
    header: &[String],
) -> Result<String, String> {
    let world = areas.get("EARTH").ok_or("PRIMAP-hist: no EARTH row")?;
    let mut s = String::new();
    for h in header {
        s.push_str(&format!("# {h}\n"));
    }
    s.push_str(COUNTRIES_HEADER);
    s.push('\n');
    for (area, series) in areas {
        for (y, v, w) in country_history(series, world)? {
            if y >= first_year {
                s.push_str(&format!("{area},{y},{v:.4},{w:.1}\n"));
            }
        }
    }
    Ok(s)
}

/// Share of every area of a [`countries_csv`] table in the world total: the mean of the yearly
/// shares over the last `years` years of the area, as [`recent_share`] does for one country.
pub fn recent_shares(csv: &str, years: usize) -> Result<BTreeMap<String, f64>, String> {
    let mut lines = csv.lines().filter(|l| !l.starts_with('#'));
    if lines.next().map(str::trim) != Some(COUNTRIES_HEADER) {
        return Err(format!(
            "country table without the header {COUNTRIES_HEADER}"
        ));
    }
    let mut per_area: BTreeMap<String, Vec<(i32, f64)>> = BTreeMap::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(',').collect();
        let parsed = (
            f.get(1).and_then(|v| v.trim().parse::<i32>().ok()),
            f.get(2).and_then(|v| v.trim().parse::<f64>().ok()),
            f.get(3).and_then(|v| v.trim().parse::<f64>().ok()),
        );
        let (Some(year), Some(value), Some(world)) = parsed else {
            return Err(format!("bad country table line {line:?}"));
        };
        if world <= 0.0 {
            return Err(format!("bad world total in {line:?}"));
        }
        per_area
            .entry(f[0].to_string())
            .or_default()
            .push((year, value / world));
    }
    let mut out = BTreeMap::new();
    for (area, mut shares) in per_area {
        shares.sort_by_key(|s| s.0);
        if years == 0 || shares.len() < years {
            return Err(format!("not enough years for the share of {area}"));
        }
        let recent = &shares[shares.len() - years..];
        out.insert(area, recent.iter().map(|s| s.1).sum::<f64>() / years as f64);
    }
    Ok(out)
}

/// Linear interpolation of a sparse series to every year of its range; outside the range there
/// is no value.
fn at(series: &BTreeMap<i32, f64>, year: i32) -> Option<f64> {
    if let Some(v) = series.get(&year) {
        return Some(*v);
    }
    let before = series.range(..year).next_back()?;
    let after = series.range(year..).next()?;
    let w = f64::from(year - before.0) / f64::from(after.0 - before.0);
    Some(before.1 + w * (after.1 - before.1))
}

/// Emissions and forcing of an RCMIP scenario or of its history, in game units.
#[derive(Clone, Debug, Default)]
pub struct ScenarioSeries {
    /// Fossil fuels and industry, GtCO2 per year.
    pub fossil_gt: BTreeMap<i32, f64>,
    /// Land use, GtCO2 per year.
    pub afolu_gt: BTreeMap<i32, f64>,
    pub ch4_mt: BTreeMap<i32, f64>,
    pub n2o_mt: BTreeMap<i32, f64>,
    /// Anthropogenic forcing of everything but CO2, CH4 and N2O, W m-2, zero in 1750.
    pub other_erf: BTreeMap<i32, f64>,
    /// Aerosol forcing (a part of `other_erf`), W m-2, zero in 1750.
    pub aerosol_erf: BTreeMap<i32, f64>,
    /// Solar forcing relative to its mean over 1750 to 1850, W m-2.
    pub solar_erf: BTreeMap<i32, f64>,
    /// Volcanic forcing relative to its median over 1750 to 1850, W m-2.
    pub volcanic_erf: BTreeMap<i32, f64>,
}

fn scaled(series: &Series, factor: f64) -> BTreeMap<i32, f64> {
    series
        .values
        .iter()
        .map(|(y, v)| (*y, v * factor))
        .collect()
}

/// Unit factor to the game unit; fails on an unknown unit so that a changed file cannot slip by.
fn factor(series: &Series, expected: &str, factor: f64) -> Result<f64, String> {
    if series.unit == expected {
        Ok(factor)
    } else {
        Err(format!(
            "unit {:?} where {expected:?} was expected",
            series.unit
        ))
    }
}

/// Years that define the pre-industrial reference of the natural forcings.
const PRE_INDUSTRIAL: std::ops::RangeInclusive<i32> = 1750..=1850;

/// The series minus its pre-industrial mean (or median).
fn anomaly(series: &BTreeMap<i32, f64>, median: bool) -> Result<BTreeMap<i32, f64>, String> {
    let mut reference: Vec<f64> = PRE_INDUSTRIAL
        .filter_map(|y| series.get(&y).copied())
        .collect();
    if reference.len() < 50 {
        return Err("forcing series does not cover 1750 to 1850".into());
    }
    let base = if median {
        reference.sort_by(f64::total_cmp);
        reference[reference.len() / 2]
    } else {
        reference.iter().sum::<f64>() / reference.len() as f64
    };
    Ok(series.iter().map(|(y, v)| (*y, v - base)).collect())
}

impl ScenarioSeries {
    /// Builds the series of one RCMIP scenario from the emissions and the forcing table.
    pub fn from_rcmip(
        emissions_csv: &str,
        forcing_csv: &str,
        scenario: &str,
    ) -> Result<Self, String> {
        use rcmip_var::*;
        let e = read_rcmip(emissions_csv, scenario, &[FOSSIL, AFOLU, CH4, N2O])?;
        let f = read_rcmip(
            forcing_csv,
            scenario,
            &[
                ERF_ANTH,
                ERF_CO2,
                ERF_CH4,
                ERF_N2O,
                ERF_SOLAR,
                ERF_VOLCANIC,
                ERF_AEROSOL,
            ],
        )?;
        let g = |m: &BTreeMap<String, Series>, v: &str, unit: &str, k: f64| {
            let s = &m[v];
            factor(s, unit, k).map(|k| scaled(s, k))
        };
        let anthropogenic = &f[ERF_ANTH].values;
        let mut other = BTreeMap::new();
        for (y, t) in anthropogenic {
            let parts = [ERF_CO2, ERF_CH4, ERF_N2O].map(|v| f[v].values.get(y).copied());
            if let [Some(a), Some(b), Some(c)] = parts {
                other.insert(*y, t - a - b - c);
            }
        }
        Ok(Self {
            fossil_gt: g(&e, FOSSIL, "Mt CO2/yr", 1e-3)?,
            afolu_gt: g(&e, AFOLU, "Mt CO2/yr", 1e-3)?,
            ch4_mt: g(&e, CH4, "Mt CH4/yr", 1.0)?,
            n2o_mt: g(&e, N2O, "kt N2O/yr", 1e-3)?,
            other_erf: other,
            aerosol_erf: f[ERF_AEROSOL].values.clone(),
            solar_erf: anomaly(&f[ERF_SOLAR].values, false)?,
            volcanic_erf: anomaly(&f[ERF_VOLCANIC].values, true)?,
        })
    }
}

/// World emissions of PRIMAP-hist in game units.
#[derive(Clone, Debug, Default)]
pub struct ObservedWorld {
    pub fossil_gt: BTreeMap<i32, f64>,
    pub ch4_mt: BTreeMap<i32, f64>,
    pub n2o_mt: BTreeMap<i32, f64>,
}

impl ObservedWorld {
    /// Reads the world CO2, CH4 and N2O series of the category without land use (`category`).
    pub fn from_primap(text: &str, scenario: &str, category: &str) -> Result<Self, String> {
        let q = |entity| PrimapQuery {
            scenario,
            area: "EARTH",
            entity,
            category,
        };
        let co2 = read_primap(text, &q("CO2"))?;
        let ch4 = read_primap(text, &q("CH4"))?;
        let n2o = read_primap(text, &q("N2O"))?;
        Ok(Self {
            fossil_gt: scaled(&co2, factor(&co2, "CO2 * gigagram / yr", 1e-6)?),
            ch4_mt: scaled(&ch4, factor(&ch4, "CH4 * gigagram / yr", 1e-3)?),
            n2o_mt: scaled(&n2o, factor(&n2o, "N2O * gigagram / yr", 1e-3)?),
        })
    }
}

/// Settings of [`build_world`].
#[derive(Clone, Copy, Debug)]
pub struct BuildOptions {
    /// Years over which the offset at the end of the observations fades to zero.
    pub fade_years: i32,
    /// Number of years up to the end of the RCMIP history over which the scale factor of
    /// PRIMAP-hist is averaged.
    pub scale_years: i32,
    pub last_year: i32,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            fade_years: 20,
            scale_years: 3,
            last_year: 2100,
        }
    }
}

/// One year of the baseline table.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldRow {
    pub year: i32,
    pub co2_gtco2: f64,
    pub ch4_mt: f64,
    pub n2o_mt: f64,
    pub other_erf_wm2: f64,
    /// The aerosol part of `other_erf_wm2`.
    pub aerosol_erf_wm2: f64,
    pub source: &'static str,
}

/// One component of the splice: history, an optional observed extension, the scenario.
fn component(
    history: &BTreeMap<i32, f64>,
    observed: Option<&BTreeMap<i32, f64>>,
    scenario: &BTreeMap<i32, f64>,
    opts: &BuildOptions,
    first: i32,
) -> Result<BTreeMap<i32, f64>, String> {
    let hist_end = *history.keys().next_back().ok_or("empty history")?;
    let mut out = BTreeMap::new();
    for y in first..=hist_end {
        out.insert(
            y,
            at(history, y).ok_or_else(|| format!("history has no value for {y}"))?,
        );
    }
    // Anchor of the scenario offset.
    let (anchor, anchor_value) = if let Some(obs) = observed {
        let obs_end = *obs.keys().next_back().ok_or("empty observed series")?;
        // Scale factor: mean ratio history / observed over the last years of the history.
        let ratios: Vec<f64> = ((hist_end - opts.scale_years + 1)..=hist_end)
            .filter_map(|y| {
                let (h, o) = (history.get(&y)?, obs.get(&y)?);
                (o.abs() > 1e-12).then_some(h / o)
            })
            .collect();
        if ratios.is_empty() {
            return Err("history and observations do not overlap".into());
        }
        let k = ratios.iter().sum::<f64>() / ratios.len() as f64;
        for y in (hist_end + 1)..=obs_end {
            out.insert(
                y,
                k * at(obs, y).ok_or_else(|| format!("observations have no value for {y}"))?,
            );
        }
        (obs_end, out[&obs_end])
    } else {
        (hist_end, out[&hist_end])
    };
    let s_anchor = at(scenario, anchor).ok_or("scenario does not cover the anchor year")?;
    let offset = anchor_value - s_anchor;
    for y in (anchor + 1)..=opts.last_year {
        let w = (1.0 - f64::from(y - anchor) / f64::from(opts.fade_years.max(1))).max(0.0);
        let s = at(scenario, y).ok_or_else(|| format!("scenario has no value for {y}"))?;
        out.insert(y, s + offset * w);
    }
    Ok(out)
}

/// Builds the baseline table of a scenario: `history` is the RCMIP `historical` row, `scenario`
/// the SSP row (which also repeats the history), `reference` the scenario whose land use and
/// non-gas forcing fill the years after the history that have observed gas emissions, `observed`
/// PRIMAP-hist's world series.
pub fn build_world(
    history: &ScenarioSeries,
    scenario: &ScenarioSeries,
    reference: &ScenarioSeries,
    observed: &ObservedWorld,
    opts: &BuildOptions,
) -> Result<Vec<WorldRow>, String> {
    let first = *history
        .fossil_gt
        .keys()
        .next()
        .ok_or("history has no fossil CO2")?;
    let fossil = component(
        &history.fossil_gt,
        Some(&observed.fossil_gt),
        &scenario.fossil_gt,
        opts,
        first,
    )?;
    let obs_end = (*observed
        .fossil_gt
        .keys()
        .next_back()
        .ok_or("empty observations")?)
    .min(opts.last_year);
    let hist_end = *history
        .fossil_gt
        .keys()
        .next_back()
        .ok_or("empty fossil history")?;
    // The reference scenario over the observed years (annual).
    let reference_part = |m: &BTreeMap<i32, f64>| -> BTreeMap<i32, f64> {
        (first..=obs_end)
            .filter_map(|y| Some((y, at(m, y)?)))
            .collect()
    };
    let afolu = component(
        &history.afolu_gt,
        Some(&reference_part(&reference.afolu_gt)),
        &scenario.afolu_gt,
        opts,
        first,
    )?;
    let ch4 = component(
        &history.ch4_mt,
        Some(&observed.ch4_mt),
        &scenario.ch4_mt,
        opts,
        first,
    )?;
    let n2o = component(
        &history.n2o_mt,
        Some(&observed.n2o_mt),
        &scenario.n2o_mt,
        opts,
        first,
    )?;
    // Forcing of everything but the three gases: anthropogenic + solar + volcanic (volcanic only up
    // to the end of the history, see the module documentation).
    let other_total = |series: &ScenarioSeries, until: i32| -> BTreeMap<i32, f64> {
        (first..=until)
            .filter_map(|y| {
                let volcanic = if y <= hist_end {
                    at(&series.volcanic_erf, y)?
                } else {
                    0.0
                };
                Some((
                    y,
                    at(&series.other_erf, y)? + at(&series.solar_erf, y)? + volcanic,
                ))
            })
            .collect()
    };
    let other = component(
        &other_total(history, hist_end),
        Some(&other_total(reference, obs_end)),
        &other_total(scenario, opts.last_year),
        opts,
        first,
    )?;
    // Aerosol forcing: same splice as the other forcing (history, reference scenario, scenario).
    let aerosol = component(
        &(first..=hist_end)
            .filter_map(|y| Some((y, at(&history.aerosol_erf, y)?)))
            .collect(),
        Some(&reference_part(&reference.aerosol_erf)),
        &scenario.aerosol_erf,
        opts,
        first,
    )?;
    let mut rows = Vec::new();
    for y in first..=opts.last_year {
        let get = |m: &BTreeMap<i32, f64>, name: &str| {
            m.get(&y)
                .copied()
                .ok_or_else(|| format!("no {name} for {y}"))
        };
        rows.push(WorldRow {
            year: y,
            co2_gtco2: get(&fossil, "fossil CO2")? + get(&afolu, "land-use CO2")?,
            ch4_mt: get(&ch4, "CH4")?,
            n2o_mt: get(&n2o, "N2O")?,
            other_erf_wm2: get(&other, "forcing")?,
            aerosol_erf_wm2: get(&aerosol, "aerosol forcing")?,
            source: if y <= hist_end {
                "rcmip-historical"
            } else if y <= obs_end {
                "primap-hist-scaled"
            } else {
                "scenario"
            },
        });
    }
    Ok(rows)
}

/// Annual emissions of a country and of the world on the same basis (same entity and category) in
/// MtCO2e from two PRIMAP-hist series in gigagrams CO2e: `(year, country, world)` for the years
/// both have.
pub fn country_history(series: &Series, world: &Series) -> Result<Vec<(i32, f64, f64)>, String> {
    let k = factor(series, "CO2 * gigagram / yr", 1e-3)?;
    let kw = factor(world, "CO2 * gigagram / yr", 1e-3)?;
    Ok(series
        .values
        .iter()
        .filter_map(|(y, v)| Some((*y, v * k, world.values.get(y)? * kw)))
        .collect())
}

/// Share of the country in the world total, the mean of the yearly shares over the last `years`
/// years of a table written by [`country_csv`].
pub fn recent_share(csv: &str, years: usize) -> Result<f64, String> {
    let mut shares = Vec::new();
    for line in csv.lines().filter(|l| !l.starts_with('#')).skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let (country, world) = match (
            f.get(1).and_then(|v| v.trim().parse::<f64>().ok()),
            f.get(2).and_then(|v| v.trim().parse::<f64>().ok()),
        ) {
            (Some(c), Some(w)) if w > 0.0 => (c, w),
            _ => return Err(format!("bad country table line {line:?}")),
        };
        shares.push(country / world);
    }
    if years == 0 || shares.len() < years {
        return Err("not enough years for the share".into());
    }
    Ok(shares[shares.len() - years..].iter().sum::<f64>() / years as f64)
}

/// The baseline table as CSV with a comment header (`header` lines are prefixed with `# `).
pub fn world_csv(rows: &[WorldRow], header: &[String]) -> String {
    let mut s = String::new();
    for h in header {
        s.push_str(&format!("# {h}\n"));
    }
    s.push_str("year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2,aerosol_erf_wm2,source\n");
    for r in rows {
        s.push_str(&format!(
            "{},{:.4},{:.3},{:.5},{:.4},{:.4},{}\n",
            r.year, r.co2_gtco2, r.ch4_mt, r.n2o_mt, r.other_erf_wm2, r.aerosol_erf_wm2, r.source
        ));
    }
    s
}

/// The country history as CSV (`year,mt_co2e,world_mt_co2e`).
pub fn country_csv(rows: &[(i32, f64, f64)], header: &[String]) -> String {
    let mut s = String::new();
    for h in header {
        s.push_str(&format!("# {h}\n"));
    }
    s.push_str("year,mt_co2e,world_mt_co2e\n");
    for (y, v, w) in rows {
        s.push_str(&format!("{y},{v:.3},{w:.1}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(i32, f64)]) -> BTreeMap<i32, f64> {
        pairs.iter().copied().collect()
    }

    fn series(f: f64) -> ScenarioSeries {
        ScenarioSeries {
            fossil_gt: map(&[(2000, 25.0 * f), (2010, 35.0 * f), (2030, 40.0 * f)]),
            afolu_gt: map(&[(2000, 4.0), (2010, 4.0), (2030, 2.0)]),
            ch4_mt: map(&[(2000, 300.0), (2010, 340.0), (2030, 360.0)]),
            n2o_mt: map(&[(2000, 8.0), (2010, 9.0), (2030, 10.0)]),
            other_erf: map(&[(2000, -0.5), (2010, -0.4), (2020, -0.3), (2030, -0.2)]),
            aerosol_erf: map(&[(2000, -0.4), (2010, -0.3), (2030, -0.1)]),
            solar_erf: map(&[(2000, 0.1), (2010, 0.0), (2030, 0.0)]),
            volcanic_erf: map(&[(2000, 0.0), (2010, -0.2), (2030, -0.3)]),
        }
    }

    #[test]
    fn interpolation_is_linear_and_does_not_extrapolate() {
        let s = map(&[(2000, 0.0), (2010, 10.0)]);
        assert_eq!(at(&s, 2005), Some(5.0));
        assert_eq!(at(&s, 2010), Some(10.0));
        assert_eq!(at(&s, 1999), None);
        assert_eq!(at(&s, 2011), None);
    }

    #[test]
    fn splice_is_continuous_scaled_and_fades_to_the_scenario() {
        // History to 2010 (scenario repeats it); the "observations" run to 2015 at half the
        // level and with the trend of +1 per year.
        let history = ScenarioSeries {
            fossil_gt: map(&[(2000, 25.0), (2005, 30.0), (2010, 35.0)]),
            afolu_gt: map(&[(2000, 4.0), (2010, 4.0)]),
            ch4_mt: map(&[(2000, 300.0), (2010, 340.0)]),
            n2o_mt: map(&[(2000, 8.0), (2010, 9.0)]),
            other_erf: map(&[(2000, -0.5), (2010, -0.4)]),
            aerosol_erf: map(&[(2000, -0.4), (2010, -0.3), (2030, -0.1)]),
            solar_erf: map(&[(2000, 0.1), (2010, 0.0)]),
            volcanic_erf: map(&[(2000, 0.0), (2010, -0.2)]),
        };
        let scenario = series(1.0);
        let observed = ObservedWorld {
            fossil_gt: map(&[
                (2008, 16.0),
                (2009, 16.5),
                (2010, 17.5),
                (2011, 18.5),
                (2015, 22.5),
            ]),
            ch4_mt: map(&[(2008, 300.0), (2010, 340.0), (2015, 340.0)]),
            n2o_mt: map(&[(2008, 8.0), (2010, 9.0), (2015, 9.0)]),
        };
        let opts = BuildOptions {
            fade_years: 10,
            scale_years: 1,
            last_year: 2030,
        };
        let rows = build_world(&history, &scenario, &scenario, &observed, &opts).unwrap();
        let co2 = |y: i32| rows.iter().find(|r| r.year == y).unwrap().co2_gtco2;
        // History to 2010: 35 + 4.
        assert!((co2(2010) - 39.0).abs() < 1e-9);
        // 2011 to 2015: observed times k = 35 / 17.5 = 2, land use from the scenario.
        assert!((co2(2011) - (37.0 + at(&scenario.afolu_gt, 2011).unwrap())).abs() < 1e-9);
        assert!((co2(2015) - (45.0 + at(&scenario.afolu_gt, 2015).unwrap())).abs() < 1e-9);
        // After 2015 the scenario plus a fading offset: at 2016 nine tenths of the offset.
        let s15 = at(&scenario.fossil_gt, 2015).unwrap();
        let offset = 45.0 - s15;
        let s16 = at(&scenario.fossil_gt, 2016).unwrap();
        let afolu16 = at(&scenario.afolu_gt, 2016).unwrap();
        assert!((co2(2016) - (s16 + 0.9 * offset + afolu16)).abs() < 1e-9);
        // Past the fade the scenario is untouched.
        let s30 = at(&scenario.fossil_gt, 2030).unwrap();
        assert!((co2(2030) - (s30 + at(&scenario.afolu_gt, 2030).unwrap())).abs() < 1e-9);
        // Forcing: anthropogenic + solar + volcanic up to the end of the history, no volcanic after.
        assert!((rows[0].other_erf_wm2 - (-0.5 + 0.1)).abs() < 1e-9);
        let f = |y: i32| rows.iter().find(|r| r.year == y).unwrap().other_erf_wm2;
        assert!((f(2010) - (-0.4 + 0.0 - 0.2)).abs() < 1e-9);
        assert!((f(2020) - (-0.3 + 0.0)).abs() < 1e-9);
        assert_eq!(rows[0].year, 2000);
        // No gap in the years.
        assert_eq!(rows.len(), 31);
    }

    #[test]
    fn the_history_up_to_the_observed_end_is_the_same_in_every_scenario() {
        let history = ScenarioSeries {
            fossil_gt: map(&[(2000, 25.0), (2010, 35.0)]),
            afolu_gt: map(&[(2000, 4.0), (2010, 4.0)]),
            ch4_mt: map(&[(2000, 300.0), (2010, 340.0)]),
            n2o_mt: map(&[(2000, 8.0), (2010, 9.0)]),
            other_erf: map(&[(2000, -0.5), (2010, -0.4)]),
            aerosol_erf: map(&[(2000, -0.4), (2010, -0.3), (2030, -0.1)]),
            solar_erf: map(&[(2000, 0.0), (2010, 0.0)]),
            volcanic_erf: map(&[(2000, 0.0), (2010, 0.0)]),
        };
        let observed = ObservedWorld {
            fossil_gt: map(&[(2008, 34.0), (2010, 35.0), (2014, 37.0)]),
            ch4_mt: map(&[(2008, 330.0), (2010, 340.0), (2014, 350.0)]),
            n2o_mt: map(&[(2008, 8.5), (2010, 9.0), (2014, 9.5)]),
        };
        let reference = series(1.0);
        let other = series(0.5);
        let opts = BuildOptions {
            fade_years: 10,
            scale_years: 1,
            last_year: 2030,
        };
        let a = build_world(&history, &reference, &reference, &observed, &opts).unwrap();
        let b = build_world(&history, &other, &reference, &observed, &opts).unwrap();
        for y in 2000..=2014 {
            let (ra, rb) = (&a[(y - 2000) as usize], &b[(y - 2000) as usize]);
            assert_eq!(ra, rb, "{y}");
        }
        // The scenarios differ afterwards.
        assert_ne!(a[20].co2_gtco2, b[20].co2_gtco2);
    }

    #[test]
    fn rcmip_rows_are_selected_by_scenario_region_and_variable() {
        let text = "Model,Scenario,Region,Variable,Unit,Mip_Era,Activity_Id,2000,2010\n\
            m,ssp245,World,Emissions|CH4,Mt CH4/yr,CMIP6,x,300,\"340\"\n\
            m,ssp245,Austria,Emissions|CH4,Mt CH4/yr,CMIP6,x,1,2\n\
            m,ssp126,World,Emissions|CH4,Mt CH4/yr,CMIP6,x,5,6\n";
        let r = read_rcmip(text, "ssp245", &["Emissions|CH4"]).unwrap();
        assert_eq!(
            r["Emissions|CH4"].values,
            map(&[(2000, 300.0), (2010, 340.0)])
        );
        assert!(read_rcmip(text, "ssp245", &["Emissions|N2O"]).is_err());
        let twice = format!("{text}m2,ssp245,World,Emissions|CH4,Mt CH4/yr,CMIP6,x,1,2\n");
        assert!(read_rcmip(&twice, "ssp245", &["Emissions|CH4"]).is_err());
    }

    #[test]
    fn primap_row_is_selected_and_units_are_checked() {
        let text = "\"source\",\"scenario (PRIMAP-hist)\",\"provenance\",\"area (ISO3)\",\"entity\",\"unit\",\"category (IPCC2006_PRIMAP)\",\"2000\",\"2001\"\n\
            \"s\",\"HISTCR\",\"derived\",\"AUT\",\"KYOTOGHG (AR6GWP100)\",\"CO2 * gigagram / yr\",\"M.0.EL\",\"80000\",\"81000\"\n\
            \"s\",\"HISTTP\",\"derived\",\"AUT\",\"KYOTOGHG (AR6GWP100)\",\"CO2 * gigagram / yr\",\"M.0.EL\",\"1\",\"2\"\n";
        let s = read_primap(
            text,
            &PrimapQuery {
                scenario: "HISTCR",
                area: "AUT",
                entity: "KYOTOGHG (AR6GWP100)",
                category: "M.0.EL",
            },
        )
        .unwrap();
        let world = Series {
            unit: s.unit.clone(),
            values: map(&[(2000, 80000.0 * 100.0), (2001, 81000.0 * 50.0)]),
        };
        let h = country_history(&s, &world).unwrap();
        assert_eq!(h, vec![(2000, 80.0, 8000.0), (2001, 81.0, 4050.0)]);
        let csv = country_csv(&h, &[]);
        // Mean of 1 % and 2 %.
        assert!((recent_share(&csv, 2).unwrap() - 0.015).abs() < 1e-12);
        assert!((recent_share(&csv, 1).unwrap() - 0.02).abs() < 1e-12);
        assert!(recent_share(&csv, 3).is_err());
        let bad = Series {
            unit: "CH4 * gigagram / yr".into(),
            values: BTreeMap::new(),
        };
        assert!(country_history(&bad, &bad).is_err());
        // All areas in one pass; the table of every area gives the same share as the country table.
        let world_row = "\"s\",\"HISTCR\",\"derived\",\"EARTH\",\"KYOTOGHG (AR6GWP100)\",\"CO2 * gigagram / yr\",\"M.0.EL\",\"8000000\",\"4050000\"\n";
        let areas = read_primap_areas(
            &format!("{text}{world_row}"),
            "HISTCR",
            "KYOTOGHG (AR6GWP100)",
            "M.0.EL",
        )
        .unwrap();
        assert_eq!(areas.keys().collect::<Vec<_>>(), ["AUT", "EARTH"]);
        let table = countries_csv(&areas, 2001, &["test".to_string()]).unwrap();
        assert!(
            table.starts_with("# test\narea,year,mt_co2e,world_mt_co2e\nAUT,2001,81.0000,4050.0\n")
        );
        let shares = recent_shares(&table, 1).unwrap();
        assert!((shares["AUT"] - 0.02).abs() < 1e-12);
        assert!((shares["EARTH"] - 1.0).abs() < 1e-12);
        assert!(recent_shares(&table, 2).is_err());
    }

    #[test]
    fn world_table_reads_back_as_a_scenario() {
        let rows = vec![
            WorldRow {
                year: 2000,
                co2_gtco2: 30.0,
                ch4_mt: 300.0,
                n2o_mt: 8.0,
                other_erf_wm2: 0.0,
                aerosol_erf_wm2: -0.1,
                source: "x",
            },
            WorldRow {
                year: 2001,
                co2_gtco2: 31.0,
                ch4_mt: 301.0,
                n2o_mt: 8.1,
                other_erf_wm2: 0.1,
                aerosol_erf_wm2: -0.1,
                source: "x",
            },
        ];
        let csv = world_csv(&rows, &["test".to_string()]);
        let t = crate::world_emissions::ScenarioTable::parse(&csv).unwrap();
        assert_eq!(t.last_year(), 2001);
        assert!((t.get(2001).unwrap().co2_gtco2 - 31.0).abs() < 1e-9);
    }
}
