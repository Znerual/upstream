//! Shares of the listed firms: an index per firm that starts at 100 with the simulated years. Always simulated, never the price
//! of a real share (`docs/modules/market.md`, section 3).
//!
//! `100 ln(share) = sector + a ln(output of its industry over the economy) + b ln(equity over its start) + own`, against the day
//! of the listing. `own` is an autoregression with normal shocks. A firm that fails is worth nothing; after some seasons its
//! successor is listed, always with a generated name.

use super::rules::ListedRules;
use crate::economy2::{self, Model};
use crate::rng;

/// What the deliveries between firms do to a listed firm in a season: log points on its price, usually negative. The network of
/// the firms (sales and purchases by counterpart) can fill it; without it nothing is lost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkLoss {
    /// Index in the table of the named firms.
    pub firm: usize,
    pub points: f64,
}

/// The share of a firm.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Share {
    /// Index in the table of the named firms.
    pub firm: usize,
    pub generation: u16,
    /// Seasons since the failure; `None` while listed.
    pub failed: Option<u32>,
    /// 100 at the listing, 0 after a failure.
    pub index: f64,
    own: f64,
    /// Level at the listing, log points, and the equity then, percent of the balance sheet.
    start: f64,
    equity: f64,
    /// First quarter of `history`, one value a season.
    pub from: i32,
    pub history: Vec<f32>,
}

/// What moved a share in a season, log points; the parts add up to the change of 100 ln(share).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShareMove {
    /// Index in the table of the named firms.
    pub firm: usize,
    /// The index of its sector.
    pub sector: f64,
    /// Output of its industry against the economy, and its equity.
    pub business: f64,
    /// Failed counterparts ([`LinkLoss`]).
    pub links: f64,
    /// Its own part, drawn by chance.
    pub own: f64,
}

/// What happened to a share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    None,
    Failed,
    Entered,
}

fn normal(seed: &mut u64) -> f64 {
    let (u, v) = (1.0 - rng::next_f64(seed), rng::next_f64(seed));
    (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
}

/// The part of the level that the simulated economy gives, log points.
fn fundamentals(
    m: &Model,
    s: &economy2::State,
    cells: &[f64],
    firm: usize,
    equity: f64,
    r: &ListedRules,
) -> f64 {
    let f = &m.tables.firms[firm];
    let cell = f.state * m.tables.products.len() + f.product;
    let all: f64 = cells.iter().zip(&m.weight).map(|(x, w)| x * w).sum();
    let output = (cells.get(cell).copied().unwrap_or(1.0).max(0.05) / all.max(0.05)).ln();
    // Banks and insurers have no balance sheet in the model.
    let health = if m.firms.named_group[firm].is_some() {
        (s.firms.equity[firm].max(1.0) / equity.max(1.0))
            .ln()
            .clamp(-3.0, 1.0)
    } else {
        0.0
    };
    100.0 * (r.output_loading.get() * output.clamp(-1.0, 1.0) + r.equity_loading.get() * health)
}

/// Sector of a named firm: 0 banks and insurers (section K), 1 all others.
pub fn sector(m: &Model, firm: usize) -> usize {
    usize::from(!m.tables.products[m.tables.firms[firm].product].starts_with('K'))
}

impl Share {
    /// Listing of `firm` in `quarter`; `level` is that of its sector.
    pub fn new(
        m: &Model,
        s: &economy2::State,
        cells: &[f64],
        (firm, quarter): (usize, i32),
        level: f64,
        r: &ListedRules,
    ) -> Self {
        let mut out = Self {
            firm,
            generation: 0,
            failed: None,
            index: 100.0,
            own: 0.0,
            start: 0.0,
            equity: 0.0,
            from: quarter,
            history: vec![100.0],
        };
        out.list(m, s, cells, level, r);
        out
    }

    fn list(&mut self, m: &Model, s: &economy2::State, cells: &[f64], level: f64, r: &ListedRules) {
        self.generation = s.firms.generation[self.firm];
        self.failed = None;
        self.index = 100.0;
        self.own = 0.0;
        self.equity = s.firms.equity[self.firm];
        self.start = level + fundamentals(m, s, cells, self.firm, self.equity, r);
    }

    /// The parts of the last step, from the `index` and [`Share::own`] before it, the change of the sector and the loss by its
    /// counterparts. `None` when the share was not listed before and after the step.
    pub fn moved(&self, (index, own): (f64, f64), sector: f64, links: f64) -> Option<ShareMove> {
        if index <= 0.0 || self.index <= 0.0 || self.failed.is_some() {
            return None;
        }
        let own = self.own - own - links;
        Some(ShareMove {
            firm: self.firm,
            sector,
            business: 100.0 * (self.index / index).ln() - sector - links - own,
            links,
            own,
        })
    }

    /// The own part of the level, log points.
    pub fn own(&self) -> f64 {
        self.own
    }

    /// One season. `link` is the loss by its counterparts. Draws two numbers in every season, listed or not.
    pub fn step(
        &mut self,
        (m, s, cells): (&Model, &economy2::State, &[f64]),
        level: f64,
        link: f64,
        r: &ListedRules,
        seed: &mut u64,
    ) -> Change {
        let shock = r.own_deviation.get() * normal(seed);
        let mut change = Change::None;
        match self.failed {
            None if s.firms.generation[self.firm] != self.generation => {
                self.failed = Some(0);
                self.index = 0.0;
                change = Change::Failed;
            }
            None => {
                self.own = r.own_persistence.get() * self.own + shock + link;
                let now = level + fundamentals(m, s, cells, self.firm, self.equity, r) + self.own;
                self.index = 100.0 * ((now - self.start) / 100.0).exp();
            }
            Some(k) if k + 1 >= r.return_seasons.get() => {
                self.list(m, s, cells, level, r);
                change = Change::Entered;
            }
            Some(k) => self.failed = Some(k + 1),
        }
        self.history.push(self.index as f32);
        change
    }
}
