//! Rules of the share market: `regions/common/market.toml` ([`Rules`]), `regions/<region>/market.toml` ([`CountryRules`]) and the
//! record `market_record.csv` of the region ([`RecordRow`]).

use serde::Deserialize;

use crate::economy2::csv::Csv;
use crate::economy2::cycle::quarter_index;
use crate::economy2::rules::Sourced;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Couplings {
    /// Consumption follows the return of the last four seasons.
    pub wealth: Sourced<bool>,
}

/// The index: log points are 100 x natural logarithm.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessRules {
    /// Growth of the profits per percent of GDP growth of the same and of the last quarter.
    pub profit_on_growth: Sourced<[f64; 2]>,
    /// Log points per point of the surprise in euro-area growth, and per ten points of that in industry confidence.
    pub return_on_growth_surprise: Sourced<f64>,
    pub return_on_confidence_surprise: Sourced<f64>,
    /// Share of the valuation that is left after a quarter.
    pub valuation_persistence: Sourced<f64>,
    pub calm_deviation: Sourced<f64>,
    pub stress_deviation: Sourced<f64>,
    pub stress_start: Sourced<f64>,
    pub stress_end: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectorRules {
    /// Change of the financial shares over the others per change of the index.
    pub extra_beta: Sourced<f64>,
    pub persistence: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DividendRules {
    /// Dividends over the price at the mean valuation, percent a year.
    pub yield_percent: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListedRules {
    pub own_deviation: Sourced<f64>,
    pub own_persistence: Sourced<f64>,
    pub output_loading: Sourced<f64>,
    pub equity_loading: Sourced<f64>,
    /// Seasons from a failure to the listing of the successor.
    pub return_seasons: Sourced<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WealthRules {
    /// Percent of consumption growth per log point of the mean return of the last four quarters.
    pub consumption_on_return: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayRules {
    pub fan_paths: Sourced<usize>,
    /// Change of the index in a season from which it is news, log points.
    pub crash: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub couplings: Couplings,
    pub process: ProcessRules,
    pub sectors: SectorRules,
    pub dividends: DividendRules,
    pub listed: ListedRules,
    pub wealth: WealthRules,
    pub display: DisplayRules,
}

/// The layer of a country.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryRules {
    pub enabled: bool,
    pub index_name: String,
    /// Weight of the financial shares in the index.
    pub weight_financials: Sourced<f64>,
    /// Ids of the listed firms in the table of the named firms.
    pub listed: Sourced<Vec<String>>,
}

/// A quarter of the record, log points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordRow {
    pub quarter: i32,
    /// Real change of prices.
    pub total: f64,
    /// Change of the financial shares over that of the others.
    pub relative: f64,
    /// Price over profits against the mean; unknown in the first quarters.
    pub valuation: Option<f64>,
}

/// Reads the texts of the three files; `None` when one of the two tables is empty.
pub fn parse(
    common: &str,
    region: &str,
    record: &str,
) -> Result<Option<(Rules, CountryRules, Vec<RecordRow>)>, String> {
    if common.trim().is_empty() || region.trim().is_empty() {
        return Ok(None);
    }
    let e = |e: toml::de::Error| format!("market.toml: {e}");
    let rules: Rules = toml::from_str(common).map_err(e)?;
    let country: CountryRules = toml::from_str(region).map_err(e)?;
    check(&rules, &country)?;
    Ok(Some((rules, country, parse_record(record)?)))
}

fn parse_record(text: &str) -> Result<Vec<RecordRow>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let t = Csv::parse("market_record.csv", text)?;
    let (q, total) = (t.column("quarter")?, t.numbers("total")?);
    let (relative, valuation) = (t.numbers("relative")?, t.column("valuation")?);
    let rows = (0..t.len())
        .map(|r| {
            Ok(RecordRow {
                quarter: quarter_index(t.text(r, q)).ok_or("market_record.csv: quarter")?,
                total: total[r],
                relative: relative[r],
                valuation: t.maybe(r, valuation)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if rows.windows(2).any(|w| w[1].quarter != w[0].quarter + 1) {
        return Err("market_record.csv: quarters are missing".into());
    }
    Ok(rows)
}

fn check(r: &Rules, c: &CountryRules) -> Result<(), String> {
    let bad = |what: &str| Err(format!("market.toml: bad value of {what}"));
    let p = &r.process;
    for (name, x) in [
        ("valuation_persistence", p.valuation_persistence.value),
        ("stress_start", p.stress_start.value),
        ("stress_end", p.stress_end.value),
        ("sectors.persistence", r.sectors.persistence.value),
        ("listed.own_persistence", r.listed.own_persistence.value),
        ("weight_financials", c.weight_financials.value),
    ] {
        if !(0.0..=1.0).contains(&x) {
            return bad(name);
        }
    }
    if p.stress_start.value + p.stress_end.value <= 0.0
        || p.calm_deviation.value <= 0.0
        || p.stress_deviation.value < p.calm_deviation.value
    {
        return bad("process");
    }
    if r.display.fan_paths.value == 0 || r.dividends.yield_percent.value <= 0.0 {
        return bad("fan_paths");
    }
    let sources = [
        &r.couplings.wealth.source,
        &p.profit_on_growth.source,
        &p.return_on_growth_surprise.source,
        &p.return_on_confidence_surprise.source,
        &p.valuation_persistence.source,
        &p.calm_deviation.source,
        &p.stress_deviation.source,
        &p.stress_start.source,
        &p.stress_end.source,
        &r.sectors.extra_beta.source,
        &r.sectors.persistence.source,
        &r.dividends.yield_percent.source,
        &r.listed.own_deviation.source,
        &r.listed.own_persistence.source,
        &r.listed.output_loading.source,
        &r.listed.equity_loading.source,
        &r.listed.return_seasons.source,
        &r.wealth.consumption_on_return.source,
        &r.display.fan_paths.source,
        &r.display.crash.source,
        &c.weight_financials.source,
        &c.listed.source,
    ];
    if sources.iter().any(|s| s.trim().is_empty()) {
        return Err("market.toml: a value without a source".into());
    }
    Ok(())
}
