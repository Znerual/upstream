//! Share market of the front end (`upstream_game::market`, `docs/modules/market.md`): the index with its past, the sectors, the
//! listed firms and the fan. Everything is empty when the game does not run the market. All values after the record are simulated,
//! and so is the share of every named firm: the interface has to say so. Written for a tab "Market" of the Economy window
//! (`frontend/scripts/economy.gd`), in the manner of `economy2_view_api.rs`: `time` is the year plus quarter / 4.

use godot::prelude::*;

use upstream_game::economy2::Model;
use upstream_game::economy2::cycle::quarter_name;
use upstream_game::market::{self, Market, Quote, Report, listed};
use upstream_game::state::{CountryState, SEASONS_PER_YEAR};

use crate::actions_api::UpstreamActions;
use crate::explain::Words;

fn s(text: &str) -> GString {
    GString::from(text)
}

fn column<T>(rows: &[T], f: impl Fn(&T) -> f64) -> PackedFloat64Array {
    PackedFloat64Array::from(rows.iter().map(f).collect::<Vec<f64>>().as_slice())
}

/// Year plus quarter / 4, as in `economy_season`.
fn time(quarter: i32) -> f64 {
    f64::from(quarter) / f64::from(SEASONS_PER_YEAR)
}

fn quotes(list: &[Quote]) -> Array<VarDictionary> {
    list.iter()
        .map(|q| {
            let mut x = VarDictionary::new();
            x.set("name", &s(&q.name));
            x.set("fictional", q.fictional);
            x
        })
        .collect()
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game runs the share market (its tab exists only then).
    #[func]
    fn market_on(&self) -> bool {
        let c = self.campaign.as_ref();
        c.is_some_and(|c| market::active(c.config()).is_some())
    }

    /// The market at the end of the last season: `name` of the index, `time`, `quarter`, `simulated` (false: a quarter of the record),
    /// `index`, `financials` and `others` (real, 100 before the first quarter of the record), `change` in percent and its parts in log points
    /// (`profits`, `reversion`, `surprises`, `unexplained`; zero in the record), `valuation` (price over profits against the mean, percent),
    /// `dividend_yield` in percent a year, `stress`, `crisis`, `high` (never higher before), and `failed` and `entered` listed firms (`name`, `fictional`).
    #[func]
    fn market_season(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((m, _, _, r)) = self.share_market() else {
            return d;
        };
        d.set("name", &s(&m.country.index_name));
        d.set("time", time(r.now.quarter));
        d.set("quarter", &s(&r.quarter));
        d.set("simulated", r.simulated);
        d.set("index", r.now.index);
        d.set("financials", r.now.financials);
        d.set("others", r.now.others);
        let percent = |points: f64| 100.0 * ((points / 100.0).exp() - 1.0);
        d.set("change", percent(r.change.total));
        d.set("profits", r.change.profits);
        d.set("reversion", r.change.reversion);
        d.set("surprises", r.change.surprises);
        d.set("unexplained", r.change.unexplained);
        d.set("valuation", percent(r.now.valuation));
        d.set("dividend_yield", r.dividend_yield);
        d.set("stress", r.now.stress);
        d.set("crisis", r.crisis);
        d.set("high", r.high);
        d.set("failed", &quotes(&r.failed));
        d.set("entered", &quotes(&r.entered));
        d
    }

    /// The past of the index, one entry a quarter: `time`, `quarter` (names), `index`, `financials`, `others`, `valuation` (percent against the
    /// mean), `dividend_yield`, and `simulated_from`, the first entry that is simulated (the number of entries when none is).
    /// `weeks`: the 13 weekly points of the last quarter, a drawing between the two quarters and not a result of the model.
    #[func]
    fn market_history(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((m, _, st, _)) = self.share_market() else {
            return d;
        };
        let rows = m.history(st);
        let names: PackedStringArray = rows.iter().map(|r| s(&quarter_name(r.quarter))).collect();
        d.set("time", &column(&rows, |r| time(r.quarter)));
        d.set("quarter", &names);
        d.set("index", &column(&rows, |r| r.index));
        d.set("financials", &column(&rows, |r| r.financials));
        d.set("others", &column(&rows, |r| r.others));
        let percent = |x: f64| 100.0 * ((x / 100.0).exp() - 1.0);
        d.set("valuation", &column(&rows, |r| percent(r.valuation)));
        d.set(
            "dividend_yield",
            &column(&rows, |r| m.dividend_yield(r.valuation)),
        );
        if let Some(own) = &st.market {
            d.set("simulated_from", (rows.len() - own.history.len()) as i64);
            if let [.., a, b] = rows[..] {
                d.set(
                    "weeks",
                    &column(&m.weekly(own.display_seed(), a.index, &b), |x| *x),
                );
            }
        }
        d
    }

    /// The listed firms, once the simulated years have begun: `name`, `fictional` (a generated name), `product`, `industry` (its name), `state`, `financial`, `index` (100 at its
    /// listing, 0 after a failure), `failed`, `from` (`time` of the first entry) and `history` (one entry a season). The past and the future of
    /// every share are simulated, also those under a real name: `label` has the word to print beside it. `moves`: what moved the share in
    /// the last season, log points that add up to its change (`sector`, `business`: output of its industry and its equity, `links`:
    /// failed counterparts, `own`: chance); empty in the season of a listing and after a failure.
    #[func]
    fn market_firms(&self) -> Array<VarDictionary> {
        let Some((_, model, st, r)) = self.share_market() else {
            return Array::new();
        };
        let shares = st.market.iter().flat_map(|x| &x.shares);
        shares
            .map(|x| {
                let (name, fictional) = model.firm_name(x.firm, x.generation);
                let mut d = VarDictionary::new();
                d.set("name", &s(&name));
                d.set("fictional", fictional);
                d.set("label", &s("(simulated)"));
                let firm = &model.tables.firms[x.firm];
                let product = &model.tables.products[firm.product];
                d.set("product", &s(product));
                let industry = Words::table().text(&format!("industry.{product}"), &[]);
                d.set("industry", &s(&industry));
                d.set("state", &s(&model.tables.states[firm.state].name));
                d.set("financial", listed::sector(model, x.firm) == 0);
                d.set("index", x.index);
                d.set("failed", x.failed.is_some());
                d.set("from", time(x.from));
                let mut moves = VarDictionary::new();
                if let Some(m) = r.moves.iter().find(|m| m.firm == x.firm) {
                    moves.set("sector", m.sector);
                    moves.set("business", m.business);
                    moves.set("links", m.links);
                    moves.set("own", m.own);
                }
                d.set("moves", &moves);
                let history: Vec<f32> = x.history.clone();
                d.set("history", &PackedFloat32Array::from(history.as_slice()));
                d
            })
            .collect()
    }

    /// The fan of the index for `years`: arrays `year` and the quantiles `p05`, `p25`, `p50`, `p75`, `p95` at the end of the year. A
    /// spread, not a forecast; it changes nothing of the campaign.
    #[func]
    fn market_fan(&self, years: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((m, model, st, _)) = self.share_market() else {
            return d;
        };
        let fan = m.fan(model, st, years.clamp(1, 100) as usize);
        d.set("year", &column(&fan, |y| f64::from(y.year)));
        d.set("p05", &column(&fan, |y| y.p05));
        d.set("p25", &column(&fan, |y| y.p25));
        d.set("p50", &column(&fan, |y| y.p50));
        d.set("p75", &column(&fan, |y| y.p75));
        d.set("p95", &column(&fan, |y| y.p95));
        d
    }
}

impl UpstreamActions {
    pub(crate) fn share_market(&self) -> Option<(&Market, &Model, &CountryState, &Report)> {
        let c = self.campaign.as_ref()?;
        let (m, _, model) = market::active(c.config())?;
        Some((m, model, c.state(), c.last()?.turn.market.as_ref()?))
    }
}
