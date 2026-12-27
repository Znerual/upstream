//! Share market of the country: a real price index of the listed shares, two sectors and the shares of named firms, tied to the
//! economic model (`docs/modules/market.md`).
//!
//! **Opt-in.** It runs only when `regions/<region>/market.toml` enables it and the economic model runs. It reads the economic
//! model and changes nothing of it, unless a coupling of the rules is on ([`feedback`]). Its random numbers come from streams of
//! its own. In the quarters of the record the index is that of `market_record.csv`; later ones are simulated: one path of many
//! ([`Market::fan`]), not a forecast.

pub mod listed;
pub mod process;
pub mod rules;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::data::Config;
use crate::economy2::cycle::{self, CycleState, GAP};
use crate::economy2::{self, Economy2, Model, estimate};
use crate::rng;
use crate::state::{CountryState, SEASONS_PER_YEAR};
use listed::{Change, LinkLoss, Share, ShareMove};
use process::{Level, Move, News, Process, drawn};
use rules::{CountryRules, RecordRow, Rules};

/// Mixed into the seed of the campaign.
const STREAM: u64 = 0x5AFE_4A2E_2026_1225;
/// Weeks of a season in the display.
pub const WEEKS: usize = 13;

/// The rules, once read; the process follows with the economic model of the package.
#[derive(Clone, Debug)]
pub struct Market {
    pub rules: Rules,
    pub country: CountryRules,
    pub record: Vec<RecordRow>,
    /// Quarters of the record as rows of the history.
    pub past: Vec<Row>,
    /// `None` until the economic model is loaded, and always when the region does not enable the market.
    pub process: Option<Arc<Process>>,
    /// Indices of the listed firms in the table of the named firms.
    pub listed: Vec<usize>,
}

/// The market at the end of a quarter. The levels are 100 at the start of the record.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Row {
    pub quarter: i32,
    pub index: f64,
    pub financials: f64,
    pub others: f64,
    /// Price over profits against its mean, log points.
    pub valuation: f64,
    pub stress: bool,
}

/// What persists between seasons (`CountryState::market`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// Fixed seed of what is only shown.
    seed: u64,
    rng: u64,
    firm_rng: u64,
    pub level: Level,
    /// 100 ln of the index and of the two sectors against the start of the record.
    points: [f64; 3],
    /// Output against its trend in the last two seasons, log points.
    deviation: [f64; 2],
    /// Logarithm of the potential output of the last season.
    potential: Option<f64>,
    /// Return above the growth of the potential output in the last four seasons, oldest first.
    recent: Vec<f64>,
    /// Highest index so far.
    peak: f64,
    /// Simulated quarters.
    pub history: Vec<Row>,
    pub shares: Vec<Share>,
}

/// A listed firm in the report.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Quote {
    pub name: String,
    pub fictional: bool,
    pub index: f64,
}

/// Results of a season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub quarter: String,
    /// False: a quarter of the record.
    pub simulated: bool,
    pub now: Row,
    /// Change of the index and its parts, log points; in the record only the total.
    pub change: Move,
    /// Dividends over the price, percent a year.
    pub dividend_yield: f64,
    pub crisis: bool,
    /// The index is higher than ever before.
    pub high: bool,
    /// Listed firms that failed, and successors listed anew.
    pub failed: Vec<Quote>,
    pub entered: Vec<Quote>,
    /// What moved the shares that were listed before and after the season.
    #[serde(default)]
    pub moves: Vec<ShareMove>,
}

/// One year of the fan: quantiles of the index at its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanYear {
    pub year: i32,
    pub p05: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
}

fn level(points: f64) -> f64 {
    100.0 * (points / 100.0).exp()
}

impl Market {
    /// Reads the rules and the record; `None` without them.
    pub fn parse(common: &str, region: &str, record: &str) -> Result<Option<Self>, String> {
        Ok(
            rules::parse(common, region, record)?.map(|(rules, country, record)| {
                let past = past(&record, country.weight_financials.get());
                Self {
                    rules,
                    country,
                    record,
                    past,
                    process: None,
                    listed: Vec::new(),
                }
            }),
        )
    }

    /// Connects the market with the economic model when the region enables both.
    pub fn attach(&mut self, economy: Option<&Economy2>) {
        let model = economy.and_then(|e| e.model.as_ref());
        self.process = model.filter(|_| self.country.enabled).map(|m| {
            Arc::new(Process::new(
                &self.rules,
                &self.country,
                &self.record,
                &m.tables.residuals,
                &m.cycle,
            ))
        });
        self.listed = model.map_or(Vec::new(), |m| {
            let ids = &self.country.listed.value;
            ids.iter()
                .filter_map(|id| m.tables.firms.iter().position(|f| &f.id == id))
                .collect()
        });
    }

    pub fn dividend_yield(&self, valuation: f64) -> f64 {
        self.rules.dividends.yield_percent.get() * (-valuation / 100.0).exp()
    }

    /// All quarters so far: the record up to the simulated ones, then those.
    pub fn history(&self, st: &CountryState) -> Vec<Row> {
        let own = st.market.as_ref().map_or(&[][..], |s| &s.history);
        let first = own.first().map_or_else(|| now(st), |r| r.quarter);
        let past = self.past.iter().filter(|r| r.quarter < first);
        past.chain(own).copied().collect()
    }

    /// Points of the weeks of the last season from `before` to `row`, for the display only: a random bridge with the
    /// deviation of the regime. The last point is the index of the quarter. The same for every call; it draws nothing from the
    /// campaign.
    pub fn weekly(&self, seed: u64, before: f64, row: &Row) -> [f64; WEEKS] {
        let p = &self.rules.process;
        let deviation = if row.stress {
            p.stress_deviation.get()
        } else {
            p.calm_deviation.get()
        } / (WEEKS as f64).sqrt();
        let mut rng = seed ^ (row.quarter as u64).rotate_left(23);
        rng::next_u64(&mut rng);
        let mut walk = [0.0; WEEKS];
        let mut sum = 0.0;
        for w in &mut walk {
            // Sum of twelve uniform numbers, close to a normal one.
            let z = (0..12).map(|_| rng::next_f64(&mut rng)).sum::<f64>() - 6.0;
            sum += deviation * z;
            *w = sum;
        }
        let change = 100.0 * (row.index / before.max(1e-9)).ln();
        std::array::from_fn(|k| {
            let t = (k + 1) as f64 / WEEKS as f64;
            before * ((t * change + walk[k] - t * sum) / 100.0).exp()
        })
    }

    /// The fan of the index: quantiles at the end of every year from the season after the last on, over the paths of the rules.
    /// It continues the state of the campaign, assumes the potential growth of the outlook and draws nothing from the campaign.
    pub fn fan(&self, m: &Model, st: &CountryState, years: usize) -> Vec<FanYear> {
        let (Some(p), Some(s), Some(e)) = (&self.process, &st.market, &st.economy2) else {
            return Vec::new();
        };
        let next = now(st);
        let per = SEASONS_PER_YEAR as i32;
        let quarters = ((per - next.rem_euclid(per)) + (years as i32 - 1) * per) as usize;
        let paths: Vec<Vec<(f64, f64)>> = (0..self.rules.display.fan_paths.get())
            .map(|k| {
                let mut rng = s.seed ^ STREAM.rotate_left(11) ^ (k as u64) << 8 ^ next as u64;
                rng::next_u64(&mut rng);
                let start = (e.cycle, s.level, s.points[0], s.deviation);
                path(m, p, start, (next, quarters), &mut rng)
            })
            .collect();
        (0..years)
            .filter_map(|y| {
                let at = (per - 1 - next.rem_euclid(per)) as usize + y * per as usize;
                let mut v: Vec<f64> = paths.iter().filter_map(|x| Some(x.get(at)?.0)).collect();
                v.sort_by(f64::total_cmp);
                let q = |p| level(estimate::quantile(&v, p));
                (!v.is_empty()).then(|| FanYear {
                    year: next.div_euclid(per) + y as i32,
                    p05: q(0.05),
                    p25: q(0.25),
                    p50: q(0.5),
                    p75: q(0.75),
                    p95: q(0.95),
                })
            })
            .collect()
    }
}

/// Index of the quarter that the next season simulates.
fn now(st: &CountryState) -> i32 {
    st.year() * SEASONS_PER_YEAR as i32 + st.season_of_year() as i32
}

/// The record as rows.
fn past(record: &[RecordRow], weight: f64) -> Vec<Row> {
    let mut p = [0.0; 3];
    record
        .iter()
        .map(|r| {
            p[0] += r.total;
            p[1] += r.total + (1.0 - weight) * r.relative;
            p[2] += r.total - weight * r.relative;
            Row {
                quarter: r.quarter,
                index: level(p[0]),
                financials: level(p[1]),
                others: level(p[2]),
                valuation: r.valuation.unwrap_or(0.0),
                stress: false,
            }
        })
        .collect()
}

/// Levels of the index and output against its trend (log points) over `quarters` from `next` on, on a path of the cycle of its own.
pub fn path(
    m: &Model,
    p: &Process,
    (cycle, mut level, mut points, deviation): (CycleState, Level, f64, [f64; 2]),
    (next, quarters): (i32, usize),
    rng: &mut u64,
) -> Vec<(f64, f64)> {
    let mut s = cycle;
    let offset = s.now[GAP] - deviation[0];
    let mut d = [deviation[0], deviation[1], 0.0];
    (0..quarters)
        .map(|t| {
            let last = s;
            let quarter = m.cycle.step(&mut s, rng, &[0.0; cycle::SHOCKS]);
            let (surprise, _) = drawn(&m.cycle, &last, &s);
            d = [s.now[GAP] - offset, d[0], d[1]];
            let year = (next + t as i32).div_euclid(SEASONS_PER_YEAR as i32);
            let trend = &m.tables.trend;
            let i = trend.partition_point(|r| r.0 <= year).max(1) - 1;
            let news = News {
                profit: trend.get(i).map_or(0.0, |r| r.1) / f64::from(SEASONS_PER_YEAR)
                    + p.profit(d),
                surprise,
                quarter,
                crisis: quarter.is_some_and(|q| m.cycle.quarters.1.contains(&q)),
            };
            points += p.step(&mut level, &news, rng).total;
            (points, d[0])
        })
        .collect()
}

/// Whether the game runs the market.
pub fn active(cfg: &Config) -> Option<(&Market, &Arc<Process>, &Arc<Model>)> {
    let market = cfg.market.as_ref()?;
    Some((market, market.process.as_ref()?, economy2::model(cfg)?))
}

/// The cycle before the season, for [`step`]: taken before the step of the economic model.
pub fn before(cfg: &Config, st: &CountryState) -> Option<CycleState> {
    active(cfg)?;
    st.economy2.as_ref().map(|s| s.cycle)
}

/// One season, after the step of the economic model and of the output: changes `st.market` and gives the report. `None` when the
/// game does not run the market, and in years before the record.
pub fn step(
    cfg: &Config,
    st: &mut CountryState,
    before: Option<CycleState>,
    economy: Option<&economy2::Report>,
    links: &[LinkLoss],
) -> Option<Report> {
    let Some((market, process, model)) = active(cfg) else {
        st.market = None;
        return None;
    };
    let quarter = now(st);
    let e = st.economy2.as_deref()?;
    let r = economy?;
    let end = model.tables.record.last().map_or(i32::MIN, |r| r.0);
    let known = market.past.iter().find(|r| r.quarter == quarter);
    let first = market.past.first().map_or(end + 1, |r| r.quarter);
    if quarter < first {
        return None;
    }
    let mut s = st.market.take().unwrap_or_else(|| {
        let mut seed = st.rng ^ STREAM;
        rng::next_u64(&mut seed);
        // A campaign that starts after the record goes on from its last quarter.
        let last = market.past.iter().rev().find(|r| r.quarter < quarter);
        let points = |x: f64| 100.0 * (x / 100.0).ln();
        let p = last.map_or([0.0; 3], |r| [r.index, r.financials, r.others].map(points));
        Box::new(State {
            seed,
            rng: rng::next_u64(&mut seed),
            firm_rng: rng::next_u64(&mut seed),
            level: Level {
                valuation: last.map_or(0.0, |r| r.valuation),
                relative: p[1] - p[2],
                stress: false,
            },
            points: p,
            deviation: [0.0; 2],
            potential: None,
            recent: Vec::new(),
            peak: last.map_or(0.0, |r| {
                let before = market.past.iter().filter(|x| x.quarter <= r.quarter);
                before.map(|x| x.index).fold(0.0, f64::max)
            }),
            history: Vec::new(),
            shares: Vec::new(),
        })
    });
    // Output against its trend: demand, losses and firms, whether or not the game uses them.
    let deviation = if e.active {
        r.gap + 100.0 * ((1.0 - r.shock_loss).max(0.05) * (1.0 + r.firm_effect)).ln()
    } else {
        0.0
    };
    let potential = st.potential_gdp_meur_year.max(1.0).ln();
    let trend = 100.0 * (potential - s.potential.unwrap_or(potential));
    s.potential = Some(potential);
    let (change, sectors, crisis) = if let Some(row) = known {
        let points = |x: f64| 100.0 * (x / 100.0).ln();
        let to = [row.index, row.financials, row.others].map(points);
        let change: [f64; 3] = std::array::from_fn(|k| to[k] - s.points[k]);
        s.level.valuation = row.valuation;
        s.level.relative = to[1] - to[2];
        let moved = Move {
            total: change[0],
            relative: change[1] - change[2],
            ..Move::default()
        };
        (moved, [change[1], change[2]], false)
    } else {
        // The first simulated quarter starts from the end of the record.
        let last = before
            .filter(|c| c.now != [0.0; cycle::VARIABLES])
            .or_else(|| {
                let now = model.tables.record.last()?.1;
                Some(CycleState {
                    now,
                    crisis_left: 0,
                })
            });
        let (surprise, source) = last.map_or(((0.0, 0.0), None), |last| {
            drawn(&model.cycle, &last, &e.cycle)
        });
        let news = News {
            profit: trend + process.profit([deviation, s.deviation[0], s.deviation[1]]),
            surprise,
            quarter: source.map(|q| q.0),
            crisis: source.is_some_and(|q| q.1),
        };
        let m = process.step(&mut s.level, &news, &mut s.rng);
        (m, process.sectors(&m), news.crisis)
    };
    s.deviation = [deviation, s.deviation[0]];
    s.points[0] += change.total;
    s.points[1] += sectors[0];
    s.points[2] += sectors[1];
    let row = Row {
        quarter,
        index: level(s.points[0]),
        financials: level(s.points[1]),
        others: level(s.points[2]),
        valuation: s.level.valuation,
        stress: s.level.stress,
    };
    if known.is_none() {
        s.history.push(row);
    }
    s.recent.push(change.total - trend);
    if s.recent.len() > SEASONS_PER_YEAR as usize {
        s.recent.remove(0);
    }
    let high = s.peak > 0.0 && row.index > s.peak;
    s.peak = s.peak.max(row.index);
    let mut out = Report {
        quarter: cycle::quarter_name(quarter),
        simulated: known.is_none(),
        now: row,
        change,
        dividend_yield: market.dividend_yield(row.valuation),
        crisis,
        high,
        failed: Vec::new(),
        entered: Vec::new(),
        moves: Vec::new(),
    };
    // No share of a real firm in years that are known.
    if e.active {
        let rules = &market.rules.listed;
        let levels = [s.points[1], s.points[2]];
        let of = |firm: usize| levels[listed::sector(model, firm)];
        if s.shares.is_empty() {
            let new = |&f: &usize| Share::new(model, e, &r.cells, (f, quarter), of(f), rules);
            s.shares = market.listed.iter().map(new).collect();
        } else {
            for share in &mut s.shares {
                let was = share.generation;
                let losses = links.iter().filter(|l| l.firm == share.firm);
                let link = losses.map(|l| l.points).sum();
                let old = (share.index, share.own());
                let data = (&**model, e, r.cells.as_slice());
                let change = share.step(data, of(share.firm), link, rules, &mut s.firm_rng);
                let sector = sectors[listed::sector(model, share.firm)];
                out.moves.extend(share.moved(old, sector, link));
                let quote = |generation| {
                    let (name, fictional) = model.firm_name(share.firm, generation);
                    Quote {
                        name,
                        fictional,
                        index: share.index,
                    }
                };
                match change {
                    Change::Failed => out.failed.push(quote(was)),
                    Change::Entered => out.entered.push(quote(share.generation)),
                    Change::None => {}
                }
            }
        }
    }
    st.market = Some(s);
    Some(out)
}

/// The feedback of the market into the economy, after [`step`]; nothing with the couplings of the rules off. The wealth effect
/// adds to the consumption of the season, from where the cycle of the next season goes on.
pub fn feedback(cfg: &Config, st: &mut CountryState) {
    let Some((market, _, model)) = active(cfg) else {
        return;
    };
    let on = market.rules.couplings.wealth.get();
    let (Some(s), Some(e)) = (st.market.as_ref(), st.economy2.as_mut()) else {
        return;
    };
    if !on || !e.active || s.recent.is_empty() {
        return;
    }
    let mean = s.recent.iter().sum::<f64>() / s.recent.len() as f64;
    let x = market.rules.wealth.consumption_on_return.get() * mean;
    let gdp = model.cycle.weights[0] * x;
    e.cycle.now[cycle::CONSUMPTION] += x;
    e.cycle.now[cycle::GDP] += gdp;
    e.cycle.now[GAP] += gdp;
    e.levels[economy2::split::CONSUMPTION] += x;
}

impl State {
    /// Seed of the weekly points.
    pub fn display_seed(&self) -> u64 {
        self.seed
    }
}
