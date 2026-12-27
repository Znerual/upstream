//! Accessors of the flat-rate tickets (`upstream_game::economy2::passengers::tickets`) for the tab "Travel this season", for the law window and
//! for the page Why. All of them only read, and all are empty without `tickets.enabled`. The figures of a season stand in `economy_tickets`
//! (`travel_api.rs`); here are the list with one entry for each ticket, the fullest trains, and the outlook of a price.
//!
//! **The outlook** plays the travel alone, on a copy of its state, for [`OUTLOOK_YEARS`] years with the people, jobs and income of today, without
//! closed or slow lines, and reports the last of these years. The law acts at once in it, as in every preview of a law. It draws nothing from the
//! campaign and leaves it as it was.
//!
//! **What a view must say:** the record does not prove an effect on travel. Travel gained and avoided are ranges, and both columns of an outlook
//! rest on the same unknown effect, so low belongs to low and high to high.

use godot::prelude::*;

use upstream_game::data::PolicyKind;
use upstream_game::economy2::{
    self,
    passengers::{
        Input, Passengers, Report, State,
        tickets::{TicketRules, in_force},
        view::LineView,
    },
};
use upstream_game::state::SEASONS_PER_YEAR;

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;

/// The holders settle within two years (`tickets.join`), and most of the travel with them.
const OUTLOOK_YEARS: i32 = 3;
const YEAR: usize = SEASONS_PER_YEAR as usize;

/// A year with a ticket at one price. Money in million EUR a year at prices of 2020, reported and not booked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Outlook {
    /// Thousand persons at the full and at the reduced price, mean of the year.
    pub holders: [f64; 2],
    pub revenue: f64,
    pub lost_fares: f64,
    pub compensation: f64,
    pub sales: f64,
    /// Least and most that the record allows: bn person-km a year, and percent of the travel without the ticket.
    pub rail_gained: [f64; 2],
    pub car_avoided: [f64; 2],
    pub rail_percent: [f64; 2],
    pub car_percent: [f64; 2],
    /// Railway lines with more than 60 % and with all of their seats taken, in the fullest season.
    pub crowded: u32,
    pub full: u32,
    pub beyond_evidence: bool,
}

/// The open railway lines at home with the share of their seats taken on a mean day, as in the report of a ticket.
fn seats_taken<'a>(p: &'a Passengers, s: &State) -> Vec<(f64, LineView<'a>)> {
    let seats = p.rules.supply.seats.get();
    let lines = p.lines_view(s).into_iter();
    lines
        .filter(|l| l.rail && !l.abroad && l.open && l.light > 0.0)
        .map(|l| (l.persons / (2.0 * l.light * seats), l))
        .collect()
}

/// Percent of the travel without the ticket. `km` is the travel with the ticket in the model, `sign` 1 for travel gained and -1 for avoided:
/// the model's own effect lies between the ends of the range and gives the travel without the ticket.
fn percent(range: [f64; 2], km: f64, sign: f64, r: &TicketRules) -> [f64; 2] {
    let own = match r.effect.value[1] {
        most if most > 0.0 => range[1] * r.model_effect.get() / most,
        _ => 0.0,
    };
    let without = km - sign * own;
    range.map(|x| {
        if without > 0.0 {
            100.0 * x / without
        } else {
            0.0
        }
    })
}

/// Percent of the railway travel gained and of the car travel avoided in some seasons.
fn shares(seasons: &[Report], r: &TicketRules) -> [[f64; 2]; 2] {
    let sum = |of: &dyn Fn(&Report) -> f64| seasons.iter().map(of).sum::<f64>();
    let range = |of: fn(&economy2::passengers::tickets::TicketReport) -> [f64; 2]| {
        [0, 1].map(|end| sum(&|s| s.tickets.as_ref().map_or(0.0, |t| of(t)[end])))
    };
    let [car, rail] = [0, 1].map(|m| sum(&|s| s.km[m]));
    [
        percent(range(|t| t.rail_gained), rail, 1.0, r),
        percent(range(|t| t.car_avoided), car, -1.0, r),
    ]
}

/// The last of [`OUTLOOK_YEARS`] years from the season `from` on with a ticket at `price` (`None`: without the law).
pub(crate) fn outlook(
    p: &Passengers,
    state: &State,
    from: &Input,
    price: Option<f64>,
) -> Option<Outlook> {
    let rules = &p.tickets.as_ref()?.rules;
    let mut s = state.clone();
    let mut o = Outlook::default();
    let from_share = p.rules.supply.crowding.value[0];
    let seasons = (0..OUTLOOK_YEARS * SEASONS_PER_YEAR as i32).map(|k| {
        let at = from.season as i32 + k;
        let x = Input {
            year: from.year + at / SEASONS_PER_YEAR as i32,
            season: (at % SEASONS_PER_YEAR as i32) as u32,
            number: from.number + k,
            ticket: price,
            ..from.clone()
        };
        let r = p.season(&mut s, &x);
        if k >= (OUTLOOK_YEARS - 1) * SEASONS_PER_YEAR as i32 {
            // Also without a ticket, so that both columns can be compared.
            let taken = seats_taken(p, &s);
            let above = |share: f64| taken.iter().filter(|l| l.0 > share).count() as u32;
            o.crowded = o.crowded.max(above(from_share));
            o.full = o.full.max(above(1.0));
        }
        r
    });
    let all: Vec<Report> = seasons.collect();
    let last = &all[all.len() - YEAR..];
    for t in last.iter().filter_map(|r| r.tickets.as_ref()) {
        for k in 0..2 {
            o.holders[k] += t.holders[k] / YEAR as f64;
            o.rail_gained[k] += t.rail_gained[k];
            o.car_avoided[k] += t.car_avoided[k];
        }
        o.revenue += t.revenue;
        o.lost_fares += t.lost_fares;
        o.compensation += t.compensation;
        o.sales += t.sales;
        o.beyond_evidence |= t.beyond_evidence;
    }
    [o.rail_percent, o.car_percent] = shares(last, rules);
    Some(o)
}

/// Both outlooks: with the law as it is now, and at `price`. The people, jobs and income are those the season before used
/// (`Model::travel` of `upstream_game::economy2`).
fn outlooks(c: &Campaign, price: Option<f64>) -> Option<[Outlook; 2]> {
    let (cfg, st) = (c.config(), c.state());
    let m = economy2::model(cfg)?;
    let p = m.passengers.as_ref()?;
    let own = st.economy2.as_ref()?;
    let state = own.passengers.as_ref()?;
    let d = &p.rules.demand;
    let base = f64::from(d.base_year.get()) + 0.5;
    let now = f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / 4.0;
    let nation = st.population / d.base_people.get();
    let people = |code: u32| {
        let path = cfg.population.as_ref();
        nation * path.map_or(1.0, |x| x.share_index(code, base, now))
    };
    let products = m.tables.persons.len() / m.tables.states.len().max(1);
    let jobs = |code: u32| {
        let place = m.tables.states.iter().position(|s| s.code == code);
        people(code)
            * place.map_or(1.0, |k| {
                let cells = k * products..(k + 1) * products;
                let all: f64 = m.tables.persons[cells.clone()].iter().sum();
                let more: f64 = cells.map(|c| m.tables.persons[c] * own.jobs[c]).sum();
                1.0 + more / all.max(1e-9)
            })
    };
    let gdp = cfg
        .gdp
        .as_ref()
        .map_or(1.0, |g| st.gdp_meur_year / g.at(base));
    let from = Input {
        year: st.year(),
        season: st.season_of_year(),
        number: st.season as i32,
        seed: 0,
        people: &people,
        jobs: &jobs,
        income: gdp / nation,
        gdp,
        closed: &[],
        slow: &[],
        warming_k: 0.0,
        ticket: None,
    };
    let of = |price| outlook(p, state, &from, price);
    Some([of(in_force(cfg, st))?, of(price)?])
}

/// Since when a law stands as it is now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Passed {
    /// The player passed it or set its price; else it is the recorded one.
    pub own: bool,
    /// Year of the decision.
    pub year: i32,
    /// Year and season (0 winter to 3 autumn) from which it acts.
    pub since: (i32, u32),
}

/// `None` while no decision and no record stands behind a ticket.
pub(crate) fn passed(c: &Campaign, id: &str) -> Option<Passed> {
    let decisions = &c.run().state.decisions;
    let own = decisions
        .iter()
        .rev()
        .find(|d| d.kind == "law" && d.id == id && !d.in_effect.is_empty());
    if let Some(d) = own {
        let (code, year) = d.in_effect.split_once(' ')?;
        let season = ["DJF", "MAM", "JJA", "SON"]
            .iter()
            .position(|s| *s == code)?;
        return Some(Passed {
            own: true,
            year: d.year,
            since: (year.parse().ok()?, season as u32),
        });
    }
    let t = economy2::model(c.config())?.passengers.as_ref()?;
    let &(year, season, _) = t.tickets.as_ref()?.record.first()?;
    Some(Passed {
        own: false,
        // The recorded ticket begins with the winter that holds its first weeks; that winter begins in the year before.
        year: year - i32::from(season == 0),
        since: (year, season),
    })
}

fn range(d: &mut VarDictionary, name: &str, [low, high]: [f64; 2]) {
    let mut r = VarDictionary::new();
    r.set("low", low.min(high));
    r.set("high", low.max(high));
    d.set(name, &r);
}

fn outlook_dict(o: &Outlook, price: Option<f64>) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("price", price.unwrap_or(-1.0));
    d.set("holders_k", o.holders[0]);
    d.set("reduced_k", o.holders[1]);
    d.set("revenue_meur", o.revenue);
    d.set("lost_fares_meur", o.lost_fares);
    d.set("compensation_meur", o.compensation);
    d.set("sales_meur", o.sales);
    range(&mut d, "rail_gained", o.rail_gained);
    range(&mut d, "car_avoided", o.car_avoided);
    range(&mut d, "rail_percent", o.rail_percent);
    range(&mut d, "car_percent", o.car_percent);
    d.set("crowded", i64::from(o.crowded));
    d.set("full", i64::from(o.full));
    d.set("beyond_evidence", o.beyond_evidence);
    d
}

impl UpstreamActions {
    fn ticket_model(&self) -> Option<(&Campaign, &Passengers)> {
        let c = self.campaign.as_ref()?;
        let p = economy2::model(c.config())?.passengers.as_ref()?;
        p.tickets.as_ref()?;
        Some((c, p))
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game runs the model of the flat-rate tickets (`tickets.enabled`).
    #[func]
    fn economy_tickets_on(&self) -> bool {
        self.ticket_model().is_some()
    }

    /// The tickets that somebody holds or can buy, one entry each: everything of `economy_tickets` for the last season, and `id` and `name` of
    /// the law, `own` (the player passed it or set its price; else the recorded one), `passed` (year of the decision), `since_year` and
    /// `since_season` (0 winter to 3 autumn) from which it acts, `evidence_from` (EUR a year; cheaper lies outside the Austrian evidence),
    /// `rail_percent` and `car_percent` (travel gained and avoided in percent of the travel without the ticket, each `low` and `high`).
    #[func]
    fn economy_ticket_list(&self) -> Array<VarDictionary> {
        let mut list = Array::new();
        let mut d = self.economy_tickets();
        let (Some((c, p)), false) = (self.ticket_model(), d.is_empty()) else {
            return list;
        };
        let laws = &c.config().policies;
        let law = laws.iter().find(|l| l.kind == PolicyKind::NationalTicket);
        let last = c.last().and_then(|o| o.turn.economy2.as_ref());
        let report = last.and_then(|r| r.passengers.as_ref());
        let (Some(law), Some(report), Some(t)) = (law, report, &p.tickets) else {
            return list;
        };
        d.set("id", &GString::from(&law.id));
        d.set("name", &GString::from(&law.name));
        d.set("evidence_from", t.rules.evidence_from.get());
        if let Some(x) = passed(c, &law.id) {
            d.set("own", x.own);
            d.set("passed", x.year);
            d.set("since_year", x.since.0);
            d.set("since_season", i64::from(x.since.1));
        }
        let [rail, car] = shares(std::slice::from_ref(report), &t.rules);
        range(&mut d, "rail_percent", rail);
        range(&mut d, "car_percent", car);
        list.push(&d);
        list
    }

    /// The open railway lines at home by the share of their seats taken, the fullest first: `id`, `from`, `to`, `taken` (1 = every seat, on a mean
    /// day), `persons` (a day, both directions), `counted` and `new` as in `economy_travel_lines`, `crowded` (above the share from which a full
    /// train feels longer). It does not say which part of the travellers a ticket brought: the model has no such figure for one line.
    #[func]
    fn economy_ticket_lines(&self) -> Array<VarDictionary> {
        let mut out = Array::new();
        let Some((c, p)) = self.ticket_model() else {
            return out;
        };
        let own = c.state().economy2.as_ref();
        let transport = economy2::model(c.config()).and_then(|m| m.transport.as_ref());
        let (Some(s), Some(t)) = (own.and_then(|e| e.passengers.as_ref()), transport) else {
            return out;
        };
        let nodes = &t.transport.graph.nodes;
        let mut lines = seats_taken(p, s);
        lines.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (taken, l) in lines {
            let mut d = VarDictionary::new();
            d.set("id", l.id);
            d.set("from", &GString::from(&nodes[l.ends.0].name));
            d.set("to", &GString::from(&nodes[l.ends.1].name));
            d.set("taken", taken);
            d.set("persons", l.persons);
            d.set("counted", l.counted);
            d.set("new", l.new);
            d.set("crowded", taken > p.rules.supply.crowding.value[0]);
            out.push(&d);
        }
        out
    }

    /// The outlook of a price of the ticket `id` before the law is passed (EUR a year in prices of 2020; the default of the law or more means no
    /// ticket): `now` with the law as it is and `then` with the price, each with `price` (-1 without a ticket), holders, money and ranges as in
    /// `economy_ticket_list` but for a whole year, `years` (the figures are those of the last of so many
    /// years) and `evidence_from` as in the list. Empty without the model,
    /// before the first season and for another law. It runs the travel of 24 seasons: ask on a click.
    #[func]
    fn economy_ticket_preview(&self, id: GString, price: f64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, p)) = self.ticket_model() else {
            return d;
        };
        let laws = &c.config().policies;
        let Some(law) = laws
            .iter()
            .find(|l| l.kind == PolicyKind::NationalTicket && *l.id == id.to_string())
        else {
            return d;
        };
        let then = (price < law.default).then_some(price.max(0.0));
        let Some([a, b]) = outlooks(c, then) else {
            return d;
        };
        d.set("years", OUTLOOK_YEARS);
        let rules = p.tickets.as_ref().map(|t| &t.rules);
        d.set(
            "evidence_from",
            rules.map_or(0.0, |r| r.evidence_from.get()),
        );
        d.set("now", &outlook_dict(&a, in_force(c.config(), c.state())));
        d.set("then", &outlook_dict(&b, then));
        d
    }
}

#[cfg(test)]
#[path = "ticket_tests.rs"]
mod tests;
