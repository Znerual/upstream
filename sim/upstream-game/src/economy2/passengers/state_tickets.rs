//! Flat-rate tickets of the states, each a law of its own (`docs/research/klimaticket.md`, sections 12 and 13).
//!
//! **Holders.** In the recorded years they are the counted ones, and a price or a time of the player moves them by a response; a ticket before its
//! record is drawn from a range ([`super::holders`]) around the model: `T(P) = M Phi(u - ln(P / P0) / S)` of the adults of a state want a ticket
//! that is valid in the whole state. `M` is the share that public transport reaches, `u` gives the tickets of the end of the base year on the
//! recorded way there. Without its law a state has the passes that were sold before: a counted number of them (passes for a route or a zone too),
//! or those who want the old pass for the whole state at its price. Their holders move over to a new ticket at once.
//!
//! **Nobody counts twice.** The holders `n` of the national ticket are spread over all whom public transport reaches, so the state sells `T (1 - n / M)`.
//! Inside a state both kinds together are one group of holders with one share of the km.
//!
//! **Travel.** Only journeys with both ends in the state ([`super::demand::Cell::area`]). In time as the national ticket.
//!
//! **Limits.** Joint tickets of several states and free tickets are left out; a state ticket takes no buyer from the national one; the share of
//! the national holders is the same everywhere. The record of Vienna does not prove an effect on travel. Opt-in: `state_tickets.enabled`,
//! which needs `tickets.enabled`.

use serde::{Deserialize, Serialize};
use upstream_sim::weather::numeric::{norm_cdf, norm_inv};

use super::super::csv::Csv;
use super::super::rules::Sourced;
use super::demand::{self, Areas, CAR, MOST_AREAS, Matrix, Prices, TRAIN, TRANSIT};
use super::holders::{Basis, Case, Counts, Parts, Renewal, Stock, build_up, drawn, middle, total};
use super::network::Ways;
use super::rules::PassengerRules;
use super::tickets::{
    Step, TicketRules, Tickets, cheapest, counted_at, free, part_of_holders, recorded,
};
use super::{Flow, Input, Passengers, SEASON_DAYS, State};
use crate::data::{Config, PolicyDef, PolicyKind};
use crate::state::CountryState;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateTicketRules {
    pub enabled: bool,
    /// Spread `S` of the logarithm of the price at which people buy.
    pub spread: Sourced<f64>,
    /// Spread of the response to a price below the recorded one, and part of the gap that joins in a season of the response. Above the recorded
    /// price the spread is that of the national ticket.
    pub cut_spread: Sourced<f64>,
    pub response_join: Sourced<f64>,
    /// Gain of public transport in Vienna by the price of 2012: least and most that the record allows, and the value of this model.
    pub effect: Sourced<[f64; 2]>,
    pub model_effect: Sourced<f64>,
}

impl StateTicketRules {
    /// What the code relies on; `national`: the national ticket is switched on.
    pub fn fault(&self, national: bool) -> Option<&'static str> {
        let [low, high] = self.effect.value;
        if self.enabled && !national {
            Some("state_tickets: they need tickets.enabled")
        } else if self.spread.get() <= 0.0 || self.cut_spread.get() <= 0.0 {
            Some("state_tickets: spread and cut_spread must be positive")
        } else if !(0.0..=1.0).contains(&self.response_join.get()) {
            Some("state_tickets: response_join must be a share")
        } else if self.model_effect.get() <= 0.0 || low < 0.0 || low > high {
            Some("state_tickets: effect must rise from zero or more, and model_effect be positive")
        } else {
            None
        }
    }
}

/// A state with a ticket.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// Code of the state.
    pub state: u32,
    /// Thousand people in the base year.
    pub people: f64,
    /// Price of the yearly pass without the law, EUR a year in prices of 2020.
    pub before: Option<f64>,
    /// Share of the adults that held a pass of any kind before the law, where it was counted; it replaces those who want the old pass at `before`.
    pub old: Option<f64>,
    /// Recorded prices of the law by time; the first one is the introduction.
    pub record: Vec<Step>,
    /// Counted holders, shares of the adults.
    pub counts: Counts,
    /// Share of the adults that public transport reaches ([`TicketRules::reached`]).
    pub reached: f64,
    /// `Phi^-1` of the share of those reached that wants a ticket at the price `at`.
    level: f64,
    at: f64,
}

impl Area {
    pub fn recorded(&self, year: i32, season: u32) -> Option<f64> {
        recorded(&self.record, year, season)
    }

    /// The price at which this share of the adults wants a ticket.
    pub fn price_for(&self, spread: f64, wanted: f64) -> f64 {
        self.at * (spread * (self.level - norm_inv(wanted / self.reached))).exp()
    }

    /// Share of the adults that wants a ticket for the whole state in the long run, at the price of its law or, without it, of the old pass.
    pub fn wanted(&self, spread: f64, law: Option<f64>) -> f64 {
        let at =
            |eur: f64| self.reached * norm_cdf(self.level - (eur.max(1.0) / self.at).ln() / spread);
        match (law, self.old) {
            (None, Some(old)) => old,
            _ => law.or(self.before).map_or(0.0, at),
        }
    }

    /// Those of them without the national ticket, which the share `n` of the adults holds: spread over all whom public transport reaches.
    fn left(&self, wanted: f64, n: f64) -> f64 {
        wanted * (1.0 - n / self.reached).max(0.0)
    }
}

/// A state in the table `state_passes.csv` with its prices.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub state: u32,
    /// Thousand people, tickets in force at the end of the base year, and counted passes before the law.
    pub people: f64,
    pub tickets: f64,
    pub old: Option<f64>,
    /// Price of the pass for the whole state before the law.
    pub before: Option<f64>,
    pub record: Vec<Step>,
    pub counts: Counts,
    /// Share of public transport in the trips.
    pub public: f64,
}

/// Bounds of [`Area::level`], and the halvings between them.
const LEVELS: f64 = 8.0;
const HALVINGS: usize = 40;

/// Rules with the tables of the package.
#[derive(Clone, Debug, PartialEq)]
pub struct StateTickets {
    pub rules: StateTicketRules,
    pub areas: Vec<Area>,
}

impl StateTickets {
    /// Below this price a ticket of a state lies outside the record: the lowest price that any of them had.
    pub fn evidence_from(&self) -> f64 {
        cheapest(self.areas.iter().flat_map(|a| &a.record))
    }

    /// `None` with the switch off. `read` gives a table of the package by its name.
    pub fn parse(
        rules: &PassengerRules,
        national: Option<&Tickets>,
        read: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Option<Self>, String> {
        let own = &rules.state_tickets;
        let (true, Some(national)) = (own.enabled, national) else {
            return Ok(None);
        };
        let name = "passengers/state_tickets.csv";
        let t = Csv::parse(name, &read("state_tickets.csv")?)?;
        let [state, year, season, price] = [
            t.numbers("state")?,
            t.numbers("year")?,
            t.numbers("season")?,
            t.numbers("price")?,
        ];
        let p = Csv::parse("passengers/state_passes.csv", &read("state_passes.csv")?)?;
        let [code, people, tickets, public] = [
            p.numbers("state")?,
            p.numbers("people_k")?,
            p.numbers("tickets_k")?,
            p.numbers("public")?,
        ];
        let holders = Csv::parse("passengers/holders.csv", &read("holders.csv")?)?;
        let (before, old) = (p.column("before")?, p.column("old_k")?);
        let mut areas = Vec::new();
        for r in 0..p.len() {
            let record: Vec<Step> = (0..t.len())
                .filter(|i| state[*i] == code[r])
                .map(|i| (year[i] as i32, season[i] as u32, price[i]))
                .collect();
            areas.push(Row {
                state: code[r] as u32,
                people: people[r],
                tickets: tickets[r],
                old: p.maybe(r, old)?,
                before: p.maybe(r, before)?,
                record,
                counts: Counts::read(&holders, code[r] as u32, 0)?,
                public: public[r],
            });
        }
        let year = rules.demand.base_year.get();
        Self::new(own, national, year, areas).map(Some)
    }

    pub fn new(
        rules: &StateTicketRules,
        national: &Tickets,
        base_year: i32,
        rows: Vec<Row>,
    ) -> Result<Self, String> {
        if rows.len() > MOST_AREAS {
            return Err(format!(
                "passengers/state_passes.csv: more than {MOST_AREAS} states"
            ));
        }
        let adults: f64 = national.rules.adults.value.iter().sum();
        let areas = rows
            .iter()
            .cloned()
            .map(|row| {
                let (state, record) = (row.state, row.record);
                let rises = record
                    .windows(2)
                    .all(|w| (w[0].0, w[0].1) < (w[1].0, w[1].1));
                let mut a = Area {
                    state,
                    people: row.people,
                    before: row.before,
                    old: row.old.map(|k| k / (row.people * adults)),
                    record,
                    counts: row.counts,
                    reached: national.rules.reached(row.public),
                    level: 0.0,
                    at: 1.0,
                };
                let price = a.recorded(base_year, 3).filter(|p| *p > 0.0);
                match price {
                    Some(at) if rises && a.reached > 0.0 => {
                        a.at = at;
                        Ok(a)
                    }
                    _ => Err(format!(
                        "passengers/state_tickets.csv: the prices or tickets of state {state} do not fit"
                    )),
                }
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut out = Self {
            rules: rules.clone(),
            areas,
        };
        // The level of each state that gives its tickets at the end of the base year on the recorded way there.
        let mut bounds = vec![(-LEVELS, LEVELS); rows.len()];
        for _ in 0..HALVINGS {
            for (a, (low, high)) in out.areas.iter_mut().zip(&bounds) {
                a.level = 0.5 * (low + high);
            }
            let stock = out.modelled(national, base_year + 1);
            for ((row, parts), (low, high)) in rows.iter().zip(&stock).zip(&mut bounds) {
                let mid = 0.5 * (*low + *high);
                if total(parts) * row.people * adults < row.tickets {
                    *low = mid;
                } else {
                    *high = mid;
                }
            }
        }
        match out.areas.iter().find(|a| a.level.abs() > 0.99 * LEVELS) {
            Some(a) => Err(format!(
                "passengers/state_passes.csv: public transport reaches fewer people in state {} than hold a ticket",
                a.state
            )),
            None => {
                // Between the begin of a law and its first count the old passes give way to the ticket.
                let old: Vec<f64> = out.areas.iter().map(|a| out.old(a, 0.0)).collect();
                for (a, old) in out.areas.iter_mut().zip(old) {
                    let (year, season, _) = a.record[0];
                    let start = middle(year, season) - 0.125;
                    a.counts = std::mem::take(&mut a.counts).from(start, old);
                }
                Ok(out)
            }
        }
    }

    /// Marks the cells with both ends in one of the states.
    pub fn place(&self, matrix: &mut Matrix, state: &[u32]) {
        for c in &mut matrix.cells {
            let (a, b) = matrix.pairs[c.pair];
            let at = self.areas.iter().position(|x| x.state == state[a]);
            c.area = at.filter(|_| state[a] == state[b]).map(|i| i as u8);
        }
    }

    /// Share of the adults that holds an old pass where the share `n` has the national ticket.
    fn old(&self, a: &Area, n: f64) -> f64 {
        a.left(a.wanted(self.rules.spread.get(), None), n)
    }

    /// One season of all states. `n`: share of the adults with the national ticket, now and at its recorded prices.
    fn season(
        &self,
        stock: &mut [Stock],
        r: &TicketRules,
        n: [f64; 2],
        (year, season): (i32, u32),
        seed: u64,
        law: &dyn Fn(&Area) -> Option<f64>,
    ) {
        let build_up = Renewal {
            first: r.first.get(),
            join: r.join.get(),
        };
        let response = Renewal {
            join: self.rules.response_join.get(),
            ..build_up
        };
        let spread = self.rules.spread.get();
        for (stock, a) in stock.iter_mut().zip(&self.areas) {
            stock.season(&Case {
                number: 4 * year + season as i32,
                time: middle(year, season),
                price: law(a),
                recorded: a.recorded(year, season),
                counted_at: counted_at(&a.record, &a.counts),
                old: a.wanted(spread, None),
                reached: a.reached,
                counts: &a.counts,
                spread: [r.spread.get(), self.rules.cut_spread.get()],
                response,
                model: &|eur| a.wanted(spread, Some(eur)),
                build_up,
                left: n.map(|n| a.left(1.0, n)),
                factor: drawn(seed, a.state),
            });
            // While a cheap national ticket spreads, the old tickets of the state run on; nobody holds both.
            let have = stock.share();
            if have + n[0] > 1.0 {
                stock.reduce((1.0 - n[0]).max(0.0) / have);
            }
        }
    }

    /// One season of all states in a game. One that begins with the recorded laws in force has their holders already.
    pub(super) fn advance(
        &self,
        stock: &mut Vec<Stock>,
        t: &Tickets,
        n: [f64; 2],
        time: (i32, u32),
        seed: u64,
        law: &dyn Fn(u32) -> Option<f64>,
    ) {
        if stock.len() != self.areas.len() {
            let known = self.areas.iter().any(|a| law(a.state).is_some());
            *stock = if known {
                self.until(t, time.0, time.1)
            } else {
                self.settled(n[0])
            };
        }
        self.season(stock, &t.rules, n, time, seed, &|a| law(a.state));
    }

    /// The report of a state without everything that needs the travel; `n`: share of the adults with the national ticket, `people`: those of the
    /// state against the base year.
    pub(super) fn holders_report(
        &self,
        a: &Area,
        stock: &Stock,
        r: &TicketRules,
        n: f64,
        price: Option<f64>,
        people: f64,
    ) -> StateTicketReport {
        let adults: f64 = r.adults.value.iter().sum();
        // Mean price of the holders: a part of them pays the reduced one.
        let paid = (r.adults.value[0] + r.reduced.get() * r.adults.value[1]) / adults;
        let people = a.people * people * adults;
        let holders = stock.share() * people;
        let eur = price.or(a.before).unwrap_or(0.0);
        StateTicketReport {
            state: a.state,
            price,
            before: a.before,
            holders,
            national: n * people,
            basis: stock.basis(),
            recorded: stock.recorded() * people,
            range: stock.range().map(|r| r.map(|x| x * people)),
            revenue: holders * paid * eur / (1.0 + r.vat.get()) / 4.0 / 1e3,
            beyond_evidence: price.is_some_and(|p| p < self.evidence_from()),
            ..StateTicketReport::default()
        }
    }

    /// First season of any record, counted in seasons, at most `end`.
    fn start(&self, end: i32) -> i32 {
        let first = self.areas.iter().filter_map(|a| a.record.first());
        let starts = first.map(|s| 4 * s.0 + s.1 as i32);
        starts.min().unwrap_or(end).min(end)
    }

    /// Tickets of the model without the counts at the begin of a year, when the laws followed the record from the old passes on.
    fn modelled(&self, national: &Tickets, year: i32) -> Vec<Parts> {
        let r = &national.rules;
        let build = Renewal {
            first: r.first.get(),
            join: r.join.get(),
        };
        let mut both = super::tickets::Holders::default();
        let old = |a: &Area| [[self.old(a, 0.0) / 4.0, 1.0]; 4];
        let mut stock: Vec<Parts> = self.areas.iter().map(old).collect();
        for number in self.start(4 * year)..4 * year {
            let (y, s) = (number.div_euclid(4), number.rem_euclid(4) as u32);
            national.season(&mut both, national.recorded(y, s), (y, s), 0);
            let n = both.mean(r)[0];
            for (parts, a) in stock.iter_mut().zip(&self.areas) {
                let wanted = a.wanted(self.rules.spread.get(), a.recorded(y, s));
                build_up(parts, a.left(wanted, n), build, number);
            }
        }
        stock
    }

    /// Tickets at the begin of a season when the laws followed the record: from the old passes before the first of them on.
    fn until(&self, national: &Tickets, year: i32, season: u32) -> Vec<Stock> {
        let end = 4 * year + season as i32;
        let mut stock = self.settled(0.0);
        let mut both = super::tickets::Holders::default();
        for number in self.start(end)..end {
            let (y, s) = (number.div_euclid(4), number.rem_euclid(4) as u32);
            national.season(&mut both, national.recorded(y, s), (y, s), 0);
            let n = both.mean(&national.rules);
            self.season(&mut stock, &national.rules, n, (y, s), 0, &|a| {
                a.recorded(y, s)
            });
        }
        stock
    }

    /// The old passes.
    fn settled(&self, n: f64) -> Vec<Stock> {
        let areas = self.areas.iter();
        areas.map(|a| Stock::settled(self.old(a, n))).collect()
    }
}

/// Results of a season for a state. Money in million EUR of the season at prices of 2020; it is reported and not booked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StateTicketReport {
    /// Code of the state.
    pub state: u32,
    /// EUR a year, prices of 2020: of the law in force, and of the yearly pass that is sold without it.
    pub price: Option<f64>,
    pub before: Option<f64>,
    /// Thousand persons with the ticket or the old pass of the state, and those who have the national ticket instead.
    pub holders: f64,
    pub national: f64,
    /// What stands behind the holders; the holders at the recorded prices and times, and both ends of the range of a ticket without a record.
    #[serde(default)]
    pub basis: Basis,
    #[serde(default)]
    pub recorded: f64,
    #[serde(default)]
    pub range: Option<[f64; 2]>,
    /// Bn person-km of the holders of the state inside it, by railway and by other public transport.
    pub km: [f64; 2],
    pub revenue: f64,
    /// Ordinary fares that the additional holders would have paid for the travel they would have made anyway; ordinary fares for all travel of the
    /// holders of the state.
    pub lost_fares: f64,
    pub compensation: f64,
    /// Least and most that the record allows, bn person-km against the old pass: public transport gained, travel by car avoided.
    pub public_gained: [f64; 2],
    pub car_avoided: [f64; 2],
    /// The price lies below every price of a ticket of a state in the record ([`StateTickets::evidence_from`]).
    pub beyond_evidence: bool,
}

/// Person-km a day inside a state: of its holders by railway and other public transport, by all modes now and without the law.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Effect {
    holders: [f64; 2],
    now: [f64; 3],
    without: [f64; 3],
    lost: f64,
}

impl Passengers {
    fn both(&self) -> Option<(&StateTickets, &Tickets)> {
        self.state_tickets.as_ref().zip(self.tickets.as_ref())
    }

    /// Share of the km inside each state that the holders of any ticket make, in the mean of a year of the record.
    pub(super) fn base_areas(&self, year: i32) -> Areas {
        let mut out = [[0.0; 2]; MOST_AREAS];
        let Some((states, t)) = self.both() else {
            return out;
        };
        let (mut stock, mut national) = (states.until(t, year, 0), t.until(year, 0));
        let mut sums = vec![0.0; states.areas.len()];
        for s in 0..4 {
            t.season(&mut national, t.recorded(year, s), (year, s), 0);
            let n = national.mean(&t.rules);
            states.season(&mut stock, &t.rules, n, (year, s), 0, &|a| {
                a.recorded(year, s)
            });
            for (sum, stock) in sums.iter_mut().zip(&stock) {
                *sum += (national.share(0) + stock.share()) / 4.0;
            }
        }
        for (o, sum) in out.iter_mut().zip(sums) {
            *o = t.rules.felt(free(&t.rules, sum));
        }
        out
    }

    /// Tickets after the season, and the shares of the km as people feel them.
    pub(super) fn state_ticket_season(&self, s: &mut State, x: &Input, first: bool, step: f64) {
        let Some((states, t)) = self.both() else {
            return;
        };
        let holders = s.tickets.as_ref();
        let n = holders.map_or([0.0; 2], |h| h.mean(&t.rules));
        let (time, seed) = ((x.year, x.season), s.seed);
        states.advance(&mut s.state_tickets, t, n, time, seed, x.state_ticket);
        let full = s.tickets.as_ref().map_or(0.0, |h| h.share(0));
        let felt = |held: [f64; 2]| t.rules.felt(held);
        let now = self.unions(s, full).map(felt);
        for (felt, now) in s.prices.areas.iter_mut().zip(now) {
            for (felt, now) in felt.iter_mut().zip(now) {
                *felt = if now >= *felt || first {
                    now
                } else {
                    *felt + step * (now - *felt)
                };
            }
        }
    }

    /// Shares of the km inside the states that the holders of both kinds make now; `n`: share of the adults with the national ticket.
    pub(super) fn unions(&self, s: &State, n: f64) -> Areas {
        let mut out = [[0.0; 2]; MOST_AREAS];
        if let Some((_, t)) = self.both() {
            for (o, stock) in out.iter_mut().zip(&s.state_tickets) {
                *o = free(&t.rules, n + stock.share());
            }
        }
        out
    }

    /// The shares without a fare if there were no national ticket: its holders take the ticket of the state as often as the others do.
    pub(super) fn without_national(&self, s: &State) -> Areas {
        let mut out = [[0.0; 2]; MOST_AREAS];
        if let Some((states, t)) = self.both() {
            let n = s.tickets.as_ref().map_or(0.0, |h| h.mean(&t.rules)[0]);
            let stock = states.areas.iter().zip(&s.state_tickets);
            for (o, (a, stock)) in out.iter_mut().zip(stock) {
                let own = stock.share();
                let left = (1.0 - n / a.reached).max(1e-9);
                let alone = (own / left).min(a.reached).max(own);
                *o = t.rules.felt(free(&t.rules, alone));
            }
        }
        out
    }

    /// What the laws of the states do to the travel inside them, at the times and prices that people know.
    pub(super) fn state_ticket_effect(
        &self,
        known: &[Ways; 2],
        felt: &[f64],
        s: &State,
        grown: &[[f64; 3]],
        trips: &[[f64; 3]],
    ) -> Vec<Effect> {
        let Some((states, t)) = self.both() else {
            return Vec::new();
        };
        let n = s.tickets.as_ref().map_or(0.0, |h| h.share(0));
        let mut areas = [[0.0; 2]; MOST_AREAS];
        for (o, a) in areas.iter_mut().zip(&states.areas) {
            *o = free(&t.rules, n + states.old(a, n));
        }
        let all = self.unions(s, n);
        let national = free(&t.rules, n);
        let without = Prices {
            areas: areas.map(|held| t.rules.felt(held)),
            ..s.prices
        };
        let d = &self.rules.demand;
        let cost = self.costs(known, felt, without, s.trains);
        let (base, _) = self.choice(grown, &cost, s.trains);
        let offers = self.offers(known, felt, s.trains);
        let mut out = vec![Effect::default(); states.areas.len()];
        for (i, c) in self.matrix.cells.iter().enumerate() {
            let Some(a) = c.area.map(usize::from) else {
                continue;
            };
            let e = &mut out[a];
            for m in [CAR, TRAIN, TRANSIT] {
                e.now[m] += trips[i][m] * c.km[m];
                e.without[m] += base[i][m] * c.km[m];
            }
            let (from, to) = self.matrix.pairs[c.pair];
            let legs = demand::legs(c, from == to, &offers[c.pair], s.prices, d);
            for (k, m) in [TRAIN, TRANSIT].into_iter().enumerate() {
                let market = demand::free_market(c.market, m);
                if legs[m].0.is_finite() {
                    let own = (all[a][market] - national[market]).max(0.0);
                    let elasticity = d.elasticity.get();
                    let part = part_of_holders(
                        legs[m],
                        own,
                        all[a][market],
                        t.rules.no_gain()[market],
                        elasticity,
                    );
                    e.holders[k] += trips[i][m] * part * c.km[m];
                    let more = (all[a][market] - areas[a][market]).max(0.0);
                    e.lost += base[i][m] * more * c.km[m];
                }
            }
        }
        out
    }

    pub(super) fn state_ticket_report(
        &self,
        s: &State,
        x: &Input,
        f: &Flow,
    ) -> Vec<StateTicketReport> {
        let Some((states, t)) = self.both() else {
            return Vec::new();
        };
        let r = &t.rules;
        let bn = f64::from(SEASON_DAYS) / 1e9;
        let fare = self.rules.demand.fare_eur_km.get() / r.prices.get();
        let range = states
            .rules
            .effect
            .value
            .map(|x| x / states.rules.model_effect.get());
        let n = s.tickets.as_ref().map_or(0.0, |h| h.mean(r)[0]);
        let rows = states.areas.iter().zip(&s.state_tickets);
        rows.zip(&f.state_tickets)
            .map(|((a, stock), e)| {
                let price = (x.state_ticket)(a.state);
                let gained = e.now[TRAIN] + e.now[TRANSIT] - e.without[TRAIN] - e.without[TRANSIT];
                StateTicketReport {
                    km: e.holders.map(|km| km * bn),
                    lost_fares: e.lost * bn * fare * 1e3,
                    compensation: e.holders.iter().sum::<f64>() * bn * fare * 1e3,
                    public_gained: range.map(|x| x * gained * bn),
                    car_avoided: range.map(|x| x * (e.without[CAR] - e.now[CAR]) * bn),
                    ..states.holders_report(a, stock, r, n, price, (x.people)(a.state))
                }
            })
            .collect()
    }
}

/// The law of a state among the policies.
fn law_of(cfg: &Config, state: u32) -> Option<&PolicyDef> {
    let mut laws = cfg.policies.iter();
    laws.find(|p| p.kind == PolicyKind::StateTicket && p.state == Some(state))
}

/// Price of the ticket of a state in force, EUR a year in prices of 2020. Everybody who buys pays it, so no compliance acts on it.
pub fn in_force(cfg: &Config, st: &CountryState, state: u32) -> Option<f64> {
    let def = law_of(cfg, state)?;
    let law = st.policy(&def.id)?;
    law.in_force(def).then_some(law.level)
}

/// The recorded tickets as laws of the states, as [`super::tickets::follow_record`]. Returns the laws that come into force.
pub fn follow_record(cfg: &Config, st: &mut CountryState) -> Vec<String> {
    let states = super::super::model(cfg)
        .and_then(|m| m.tickets())
        .and_then(|t| t.states);
    let (time, start) = ((st.year(), st.season_of_year()), st.season == 0);
    let mut came = Vec::new();
    for a in states.iter().flat_map(|s| &s.areas) {
        let Some(def) = law_of(cfg, a.state) else {
            continue;
        };
        let law = st.policies.iter_mut().find(|p| p.id == def.id);
        if law.is_some_and(|law| super::tickets::default_law(&a.record, law, def, time, start)) {
            came.push(def.id.clone());
        }
    }
    came
}
