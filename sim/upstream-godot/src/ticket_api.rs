//! Accessors of the flat-rate tickets (`upstream_game::economy2::passengers::tickets`) for the tab "Travel this season", for the law window and
//! for the page Why. All of them only read, and all are empty without a model of the tickets: with the travel of persons
//! (`tickets.enabled`) or, as shipped, of the holders alone (`holders.enabled`; then nothing about travel is in any of them). The figures of a season stand in `economy_tickets`
//! (`travel_api.rs`); here are the list with one entry for each ticket, the fullest trains, and the outlook of a price.
//!
//! **The outlook** plays the travel alone, on a copy of its state, for [`OUTLOOK_YEARS`] years with the people, jobs and income of today, without
//! closed or slow lines, and reports the last of these years. The law acts at once in it, as in every preview of a law. It draws nothing from the
//! campaign and leaves it as it was.
//!
//! **What a view must say:** the record does not prove an effect on travel. Travel gained and avoided are ranges, and both columns of an outlook
//! rest on the same unknown effect, so low belongs to low and high to high.

use godot::prelude::*;

use upstream_game::data::{Config, PolicyDef, PolicyKind};
use upstream_game::economy2::{
    self, TicketModel,
    passengers::{
        Input, Passengers, Report, State,
        holders::Basis,
        holders_only::{self, HoldersOnly},
        state_tickets::{self, StateTicketReport},
        tickets::{Step, TicketReport, TicketRules, in_force},
        view::LineView,
    },
};
use upstream_game::state::SEASONS_PER_YEAR;

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;

/// The holders settle within two years (`tickets.join`), and most of the travel with them.
const OUTLOOK_YEARS: i32 = 3;
const YEAR: usize = SEASONS_PER_YEAR as usize;

/// The law whose ticket is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Which {
    National,
    /// Code of the state.
    State(u32),
}

/// The ticket behind a law.
fn which(law: &PolicyDef) -> Option<Which> {
    match law.kind {
        PolicyKind::NationalTicket => Some(Which::National),
        PolicyKind::StateTicket => law.state.map(Which::State),
        _ => None,
    }
}

pub(crate) fn law_of(cfg: &Config, ticket: Which) -> Option<&PolicyDef> {
    cfg.policies.iter().find(|l| which(l) == Some(ticket))
}

/// A year with a ticket at one price. Money in million EUR a year at prices of 2020, reported and not booked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Outlook {
    /// Thousand persons at the full and at the reduced price, mean of the year; the model counts both together for a state (first place).
    pub holders: [f64; 2],
    /// Thousand persons with the other kind of ticket: all states for the national one, the national one inside the state for that of a state.
    pub others: f64,
    /// What stands behind the holders at the end, and for a ticket without a record both ends of their range against the holders: the draw of the
    /// campaign shows in no outlook, so a view scales every figure of the ticket to both ends.
    pub basis: Basis,
    pub spread: Option<[f64; 2]>,
    pub revenue: f64,
    pub lost_fares: f64,
    pub compensation: f64,
    pub sales: f64,
    /// Least and most that the record allows: bn person-km a year, and percent of the travel without the ticket. For a state `rail_gained` holds
    /// all public transport inside it, and the percent are not known: the report has no travel by state.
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

/// Both ends of a range of holders against the holders.
fn spread(range: Option<[f64; 2]>, holders: f64) -> Option<[f64; 2]> {
    range
        .filter(|_| holders > 0.0)
        .map(|r| r.map(|x| x / holders))
}

/// The last of [`OUTLOOK_YEARS`] years from the season `from` on, with the prices of `from` in force all the time. `None` without the model of `ticket`.
pub(crate) fn outlook(
    p: &Passengers,
    state: &State,
    from: &Input,
    ticket: Which,
) -> Option<Outlook> {
    if let Which::State(code) = ticket {
        let states = p.state_tickets.as_ref()?;
        states.areas.iter().find(|a| a.state == code)?;
    }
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
    let reports: Vec<_> = last
        .iter()
        .map(|r| (r.tickets.as_ref(), r.state_tickets.as_slice()))
        .collect();
    year_of(&mut o, &reports, ticket);
    if ticket == Which::National {
        [o.rail_percent, o.car_percent] = shares(last, rules);
    }
    Some(o)
}

/// Adds the reports of a year to an outlook: means of the holders, sums of the rest.
fn year_of(
    o: &mut Outlook,
    last: &[(Option<&TicketReport>, &[StateTicketReport])],
    ticket: Which,
) {
    if let Which::State(code) = ticket {
        let rows = last.iter().flat_map(|r| r.1);
        for t in rows.filter(|t| t.state == code) {
            o.holders[0] += t.holders / YEAR as f64;
            o.others += t.national / YEAR as f64;
            for k in 0..2 {
                o.rail_gained[k] += t.public_gained[k];
                o.car_avoided[k] += t.car_avoided[k];
            }
            o.revenue += t.revenue;
            o.lost_fares += t.lost_fares;
            o.compensation += t.compensation;
            o.beyond_evidence |= t.beyond_evidence;
            (o.basis, o.spread) = (t.basis, spread(t.range, t.holders));
        }
        return;
    }
    let states = last.iter().flat_map(|r| r.1);
    o.others = states.map(|t| t.holders).sum::<f64>() / YEAR as f64;
    for t in last.iter().filter_map(|r| r.0) {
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
        (o.basis, o.spread) = (t.basis, spread(t.range, t.holders.iter().sum()));
    }
}

/// The same outlook of the holders alone; everything about travel stays zero.
pub(crate) fn holders_outlook(
    m: &HoldersOnly,
    state: &holders_only::State,
    from: &holders_only::Input,
    ticket: Which,
) -> Option<Outlook> {
    if let Which::State(code) = ticket {
        m.states.as_ref()?.areas.iter().find(|a| a.state == code)?;
    }
    let mut s = state.clone();
    let all: Vec<_> = (0..OUTLOOK_YEARS * SEASONS_PER_YEAR as i32)
        .map(|k| {
            let at = from.season as i32 + k;
            let x = holders_only::Input {
                year: from.year + at / SEASONS_PER_YEAR as i32,
                season: (at % SEASONS_PER_YEAR as i32) as u32,
                ..*from
            };
            m.season(&mut s, &x)
        })
        .collect();
    let last: Vec<_> = all[all.len() - YEAR..]
        .iter()
        .map(|r| (r.tickets.as_ref(), r.state_tickets.as_slice()))
        .collect();
    let mut o = Outlook::default();
    year_of(&mut o, &last, ticket);
    Some(o)
}

/// Both outlooks of `ticket`: with the laws as they are now, and with this one at `price`. The people, jobs and income are those the season before used
/// (`Model::travel` of `upstream_game::economy2`).
fn outlooks(c: &Campaign, ticket: Which, price: Option<f64>) -> Option<[Outlook; 2]> {
    let (cfg, st) = (c.config(), c.state());
    let m = economy2::model(cfg)?;
    let rules = m.tickets()?.rules;
    let own = st.economy2.as_ref()?;
    let d = &rules.demand;
    let base = f64::from(d.base_year.get()) + 0.5;
    let now = f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / 4.0;
    let nation = st.population / d.base_people.get();
    let people = |code: u32| {
        let path = cfg.population.as_ref();
        nation * path.map_or(1.0, |x| x.share_index(code, base, now))
    };
    let changed = |code: u32| match ticket == Which::State(code) {
        true => price,
        false => state_tickets::in_force(cfg, st, code),
    };
    let national = match ticket {
        Which::National => price,
        Which::State(_) => in_force(cfg, st),
    };
    if let Some(m) = &m.holders {
        let state = own.holders.as_ref()?;
        let from = holders_only::Input {
            year: st.year(),
            season: st.season_of_year(),
            nation: st.population,
            people: &people,
            ticket: in_force(cfg, st),
            state_ticket: &|code| state_tickets::in_force(cfg, st, code),
        };
        let then = holders_only::Input {
            ticket: national,
            state_ticket: &changed,
            ..from
        };
        return Some([
            holders_outlook(m, state, &from, ticket)?,
            holders_outlook(m, state, &then, ticket)?,
        ]);
    }
    let p = m.passengers.as_ref()?;
    let state = own.passengers.as_ref()?;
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
        ticket: in_force(cfg, st),
        state_ticket: &|code| state_tickets::in_force(cfg, st, code),
    };
    let then = Input {
        ticket: national,
        state_ticket: &changed,
        ..from.clone()
    };
    Some([
        outlook(p, state, &from, ticket)?,
        outlook(p, state, &then, ticket)?,
    ])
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
pub(crate) fn passed(c: &Campaign, id: &str, record: &[Step]) -> Option<Passed> {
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
    let &(year, season, _) = record.first()?;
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

/// `states`: whether the game runs the tickets of the states.
/// `travel`: whether it runs the travel of persons; without it nothing about travel is in the dictionary.
fn outlook_dict(
    o: &Outlook,
    price: Option<f64>,
    ticket: Which,
    (states, travel): (bool, bool),
) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("price", price.unwrap_or(-1.0));
    d.set("travel", travel);
    d.set("holders_k", o.holders[0]);
    d.set("revenue_meur", o.revenue);
    d.set("beyond_evidence", o.beyond_evidence);
    d.set("basis", o.basis.name());
    if let Some(ends) = o.spread {
        range(&mut d, "spread", ends);
    }
    if ticket == Which::National {
        d.set("reduced_k", o.holders[1]);
        d.set("sales_meur", o.sales);
        if states {
            d.set("states_k", o.others);
        }
    } else {
        d.set("national_k", o.others);
    }
    if !travel {
        return d;
    }
    d.set("lost_fares_meur", o.lost_fares);
    d.set("compensation_meur", o.compensation);
    range(&mut d, "car_avoided", o.car_avoided);
    if ticket == Which::National {
        range(&mut d, "rail_gained", o.rail_gained);
        range(&mut d, "rail_percent", o.rail_percent);
        range(&mut d, "car_percent", o.car_percent);
    } else {
        range(&mut d, "public_gained", o.rail_gained);
    }
    d.set("crowded", i64::from(o.crowded));
    d.set("full", i64::from(o.full));
    d
}

impl UpstreamActions {
    fn ticket_model(&self) -> Option<(&Campaign, TicketModel<'_>)> {
        let c = self.campaign.as_ref()?;
        Some((c, economy2::model(c.config())?.tickets()?))
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game runs a model of the flat-rate tickets (`tickets.enabled`, or `holders.enabled` for the holders alone).
    #[func]
    fn economy_tickets_on(&self) -> bool {
        self.ticket_model().is_some()
    }

    /// Whether the game also runs the tickets of the states (`state_tickets.enabled`).
    #[func]
    fn economy_state_tickets_on(&self) -> bool {
        self.ticket_model()
            .is_some_and(|(_, m)| m.states.is_some())
    }

    /// The tickets that somebody holds or can buy, one entry each, the national one first: everything of `economy_tickets` for the last season, and `id` and `name` of
    /// the law, `own` (the player passed it or set its price; else the recorded one), `passed` (year of the decision), `since_year` and
    /// `since_season` (0 winter to 3 autumn) from which it acts, `evidence_from` (EUR a year in prices of 2020: the lowest recorded price of the
    /// national ticket, for a state the lowest of any ticket of a state; cheaper lies outside the Austrian evidence),
    /// `rail_percent` and `car_percent` (travel gained and avoided in percent of the travel without the ticket, each `low` and `high`).
    /// Then the tickets of the states, in the order of their table: everything of `economy_state_tickets` instead (`state` tells them apart), for the
    /// laws in force and for those that the player repealed; without the law the figures are those of the old yearly pass (`before`).
    #[func]
    fn economy_ticket_list(&self) -> Array<VarDictionary> {
        let mut list = Array::new();
        let Some((c, m)) = self.ticket_model() else {
            return list;
        };
        let Some((_, state_rows)) = self.ticket_reports() else {
            return list;
        };
        let last = c.last().and_then(|o| o.turn.economy2.as_ref());
        let travel = last.and_then(|r| r.passengers.as_ref());
        let t = m.tickets;
        let complete = |d: &mut VarDictionary, law: &PolicyDef, x: Option<Passed>, from: f64| {
            d.set("id", &GString::from(&law.id));
            d.set("name", &GString::from(&law.name));
            d.set("evidence_from", from);
            if let Some(x) = x {
                d.set("own", x.own);
                d.set("passed", x.year);
                d.set("since_year", x.since.0);
                d.set("since_season", i64::from(x.since.1));
            }
        };
        let mut d = self.economy_tickets();
        if let (Some(law), false) = (law_of(c.config(), Which::National), d.is_empty()) {
            let x = passed(c, &law.id, &t.record);
            complete(&mut d, law, x, t.evidence_from());
            if let Some(report) = travel {
                let [rail, car] = shares(std::slice::from_ref(report), &t.rules);
                range(&mut d, "rail_percent", rail);
                range(&mut d, "car_percent", car);
            }
            list.push(&d);
        }
        let Some(states) = m.states else {
            return list;
        };
        for (row, r) in self
            .economy_state_tickets()
            .iter_shared()
            .zip(state_rows)
        {
            let area = states.areas.iter().find(|a| a.state == r.state);
            let (Some(area), Some(law)) = (area, law_of(c.config(), Which::State(r.state))) else {
                continue;
            };
            let x = passed(c, &law.id, &area.record);
            // Before its first law a state only sells its old pass: that is no flat-rate ticket.
            if r.price.is_none() && !(x.as_ref().is_some_and(|x| x.own) && r.holders > 0.0) {
                continue;
            }
            let mut d: VarDictionary = row.to();
            complete(&mut d, law, x, states.evidence_from());
            list.push(&d);
        }
        list
    }

    /// The open railway lines at home by the share of their seats taken, the fullest first: `id`, `from`, `to`, `taken` (1 = every seat, on a mean
    /// day), `persons` (a day, both directions), `counted` and `new` as in `economy_travel_lines`, `crowded` (above the share from which a full
    /// train feels longer). It does not say which part of the travellers a ticket brought: the model has no such figure for one line.
    #[func]
    fn economy_ticket_lines(&self) -> Array<VarDictionary> {
        let mut out = Array::new();
        let Some((c, _)) = self.ticket_model() else {
            return out;
        };
        let Some(p) = economy2::model(c.config()).and_then(|m| m.passengers.as_ref()) else {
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
    /// `economy_ticket_list` but for a whole year (for the national ticket also `states_k`, the holders of all state tickets, where the game runs
    /// them; `basis` as in `economy_tickets`, and for "range" `spread`: factors `low` and `high` that take every figure of the ticket to the ends of its range; for a state `national_k`, those who have the national ticket in its place, and `before`, the price of the old pass), `years` (the figures are those of the last of so many
    /// years) and `evidence_from` as in the list. Empty without the model,
    /// before the first season and for a law on something else. It runs the travel of 24 seasons: ask on a click.
    #[func]
    fn economy_ticket_preview(&self, id: GString, price: f64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, m)) = self.ticket_model() else {
            return d;
        };
        let (cfg, id) = (c.config(), id.to_string());
        let law = cfg.policies.iter().find(|l| l.id == id);
        let Some((law, ticket)) = law.and_then(|l| Some((l, which(l)?))) else {
            return d;
        };
        let then = (price < law.default).then_some(price.max(0.0));
        let Some([a, b]) = outlooks(c, ticket, then) else {
            return d;
        };
        d.set("years", OUTLOOK_YEARS);
        let states = m.states;
        let travel = economy2::model(cfg).is_some_and(|m| m.passengers.is_some());
        let from = match ticket {
            Which::National => Some(m.tickets.evidence_from()),
            Which::State(_) => states.map(|s| s.evidence_from()),
        };
        d.set("evidence_from", from.unwrap_or(0.0));
        let (now, before) = match ticket {
            Which::National => (in_force(cfg, c.state()), None),
            Which::State(code) => {
                let area = states.and_then(|s| s.areas.iter().find(|a| a.state == code));
                let now = state_tickets::in_force(cfg, c.state(), code);
                (now, area.and_then(|a| a.before))
            }
        };
        for (key, o, price) in [("now", a, now), ("then", b, then)] {
            let mut x = outlook_dict(&o, price, ticket, (states.is_some(), travel));
            x.set("before", before.unwrap_or(-1.0));
            d.set(key, &x);
        }
        d
    }
}

#[cfg(test)]
#[path = "ticket_tests.rs"]
mod tests;
