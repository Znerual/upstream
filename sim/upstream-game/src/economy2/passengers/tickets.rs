//! Flat-rate ticket for the whole country: who holds it, what it does to the fares and what it costs (`docs/research/klimaticket.md`,
//! sections 4, 10.5 and 11).
//!
//! **Holders.** Yearly spending at ordinary fares is log-normal among the adults, and the ease of a ticket is normal, so the share that buys at
//! the price `P` is `h(P) = M Phi(u - ln(P / P0) / S)`, `M` those whom public transport reaches (derivation in sections 4.1 and 14.3 of the note, not a published model). The holders make the share
//! `q = Phi(Phi^-1(h) + c)` of the km of a market. `u`, `S` and `c` come from the sales and the survey of 2023.
//!
//! **In time.** A quarter of the tickets runs out in a season; the old holders renew unless more people hold a ticket than want one, and new
//! ones are a fixed part of the gap to `h(P)`. Nothing depends on a year of the calendar: the record is only the default of the law.
//!
//! **Travel.** A ride costs a holder no fare. The cost of a mode in a cell is the mean over the holders and the others ([`mixed`]); the base year
//! contains the recorded ticket. Gains follow at once, and after a repeal the trips fall back with the delay of the model (assumption).
//!
//! **Limits.** State tickets stay in the ordinary fares, free tickets are left out, and the effect on travel is not proven: the record allows
//! any value of [`TicketRules::effect`]. Opt-in: `tickets.enabled` of `passengers.toml`.

use serde::{Deserialize, Serialize};
use upstream_sim::weather::numeric::{norm_cdf, norm_inv};

use super::super::csv::Csv;
use super::super::rules::Sourced;
use super::demand::{self, CAR, Prices, TRAIN, TRANSIT};
use super::network::{RAIL, Ways};
use super::{Flow, Input, Passengers, SEASON_DAYS, State};
use crate::data::{Config, PolicyDef, PolicyKind};
use crate::state::{CountryState, PolicyState};

/// Full price; young people and seniors.
const CATEGORIES: usize = 2;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketRules {
    pub enabled: bool,
    /// EUR a year in prices of 2020, and by category the share of the adults that holds a ticket at this price in the long run.
    pub price: Sourced<f64>,
    pub holders: Sourced<[f64; CATEGORIES]>,
    /// Spread `S` of the logarithm of the price at which people buy.
    pub spread: Sourced<f64>,
    /// Share of the population in a category, and the price of a category against the full one.
    pub adults: Sourced<[f64; CATEGORIES]>,
    pub reduced: Sourced<f64>,
    /// Share of the adults that public transport reaches: `reach` times its share `public` in the trips, at most all of them.
    pub reach: Sourced<f64>,
    pub public: Sourced<f64>,
    /// Part of the long-run holders that moves over from another pass in the first season, and part of the gap that joins in each later one.
    pub first: Sourced<f64>,
    pub join: Sourced<f64>,
    /// `c` of the daily and of the long market.
    pub km: Sourced<[f64; 2]>,
    /// Part of the holders' daily and of their long travel that cost nothing before either, because they held a pass for it.
    pub switched: Sourced<[f64; 2]>,
    /// Railway travel gained in the recorded years, against railway travel without the ticket: least and most that the record allows, and the
    /// value of this model for the year 2024.
    pub effect: Sourced<[f64; 2]>,
    pub model_effect: Sourced<f64>,
    pub vat: Sourced<f64>,
    /// Sales and administration, EUR a ticket and year in prices of 2020.
    pub sales_eur: Sourced<f64>,
    /// Consumer prices of the base year of the fares, 2020 = 1.
    pub prices: Sourced<f64>,
}

impl TicketRules {
    /// What the code relies on.
    pub fn fault(&self) -> Option<&'static str> {
        let share = |x: &f64| (0.0..1.0).contains(x) && *x > 0.0;
        let checks = [
            (
                self.price.get() > 0.0 && self.spread.get() > 0.0 && self.prices.get() > 0.0,
                "tickets: price, spread and prices must be positive",
            ),
            (
                self.holders.value.iter().all(share)
                    && self.adults.value.iter().all(share)
                    && self
                        .switched
                        .value
                        .iter()
                        .all(|x| (0.0..=1.0).contains(x)),
                "tickets: holders, adults and switched must be shares",
            ),
            (
                self.reach.get() > 0.0
                    && share(&self.public.get())
                    && self
                        .holders
                        .value
                        .iter()
                        .all(|h| *h < self.reached(self.public.get())),
                "tickets: reach must be positive, public a share, and the holders fewer than those reached",
            ),
            (
                self.reduced.get() > 0.0 && (0.0..=1.0).contains(&self.first.get()),
                "tickets: reduced must be positive and first a share",
            ),
            (
                (0.0..=1.0).contains(&self.join.get()),
                "tickets: join must be a share",
            ),
            (
                self.model_effect.get() > 0.0
                    && 0.0 <= self.effect.value[0]
                    && self.effect.value[0] <= self.effect.value[1],
                "tickets: effect must rise from zero or more, and model_effect be positive",
            ),
        ];
        checks.iter().find(|c| !c.0).map(|c| c.1)
    }

    /// Share of the adults of a category that holds a ticket at the full price `eur` in the long run.
    pub(super) fn wanted(&self, category: usize, eur: f64) -> f64 {
        // A free ticket is one of a euro: the logarithm needs a price.
        let most = self.reached(self.public.get());
        let u = norm_inv(self.holders.value[category] / most);
        most * norm_cdf(u - (eur.max(1.0) / self.price.get()).ln() / self.spread.get())
    }

    /// Share of the adults that public transport reaches where it makes the share `public` of the trips.
    pub fn reached(&self, public: f64) -> f64 {
        (self.reach.get() * public).min(1.0)
    }

    /// Shares of the daily and the long travel whose fare falls to nothing, from the shares of the km that the holders make.
    pub(super) fn felt(&self, held: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|k| held[k] * (1.0 - self.switched.value[k]))
    }

    /// Share of the holders without a gain in the daily and in the long travel.
    pub(super) fn no_gain(&self) -> [f64; 2] {
        self.switched.value
    }
}

/// A price of the record: year, season, EUR in prices of 2020.
pub type Step = (i32, u32, f64);

/// Price of a record in a season; `None` before its first step.
pub(super) fn recorded(record: &[Step], year: i32, season: u32) -> Option<f64> {
    let n = record.partition_point(|s| (s.0, s.1) <= (year, season));
    n.checked_sub(1).map(|i| record[i].2)
}

/// The cheapest of these recorded prices, EUR a year in prices of 2020: below it no Austrian ticket stands behind a result. The one place of the
/// threshold; the tables hold the prices as sold over the consumer prices of their year (`pipeline/passenger_tables.py`).
pub(super) fn cheapest<'a>(record: impl IntoIterator<Item = &'a Step>) -> f64 {
    record
        .into_iter()
        .map(|s| s.2)
        .fold(f64::INFINITY, f64::min)
}

/// Rules with the tables of the package.
#[derive(Clone, Debug, PartialEq)]
pub struct Tickets {
    pub rules: TicketRules,
    /// By time; the first one is the introduction.
    pub record: Vec<Step>,
    /// Year and real fares without the ticket against the base year.
    pub fares: Vec<(f64, f64)>,
}

impl Tickets {
    /// `None` with the switch off.
    pub fn parse(
        rules: &TicketRules,
        tickets: impl FnOnce() -> Result<String, String>,
        history: &Csv,
    ) -> Result<Option<Self>, String> {
        if !rules.enabled {
            return Ok(None);
        }
        let t = Csv::parse("passengers/tickets.csv", &tickets()?)?;
        let [year, season, price] = [
            t.numbers("year")?,
            t.numbers("season")?,
            t.numbers("price")?,
        ];
        let record: Vec<Step> = (0..t.len())
            .map(|r| (year[r] as i32, season[r] as u32, price[r]))
            .collect();
        if record.is_empty()
            || !record
                .windows(2)
                .all(|w| (w[0].0, w[0].1) < (w[1].0, w[1].1))
        {
            return Err("passengers/tickets.csv: the seasons must rise".into());
        }
        let (years, fares) = (history.numbers("year")?, history.numbers("ordinary")?);
        Ok(Some(Self {
            rules: rules.clone(),
            record,
            fares: years.into_iter().zip(fares).collect(),
        }))
    }

    /// Below this price the national ticket lies outside the record: its lowest price so far.
    pub fn evidence_from(&self) -> f64 {
        cheapest(&self.record)
    }

    /// Recorded price in a season; `None` before the introduction.
    pub fn recorded(&self, year: i32, season: u32) -> Option<f64> {
        recorded(&self.record, year, season)
    }

    /// The holders at the begin of a season if the recorded ticket was in force until then.
    pub fn until(&self, year: i32, season: u32) -> Holders {
        let mut h = Holders::default();
        let (y, s, _) = self.record[0];
        for n in 4 * y + s as i32..4 * year + season as i32 {
            let price = self.recorded(n.div_euclid(4), n.rem_euclid(4) as u32);
            h.season(&self.rules, price, n);
        }
        h
    }

    /// Shares of the km without a fare in the mean of a year of the record.
    pub fn free_in(&self, year: i32) -> [f64; 2] {
        let mut h = self.until(year, 0);
        let mut sum = 0.0;
        for season in 0..4 {
            h.season(
                &self.rules,
                self.recorded(year, season),
                4 * year + season as i32,
            );
            sum += h.share(0) / 4.0;
        }
        self.rules.felt(free(&self.rules, sum))
    }
}

/// Shares of the km of the daily and the long market that the holders make at ordinary behaviour.
pub(super) fn free(r: &TicketRules, holders: f64) -> [f64; 2] {
    if holders <= 0.0 {
        return [0.0; 2];
    }
    let u = norm_inv(holders.min(1.0 - 1e-9));
    r.km.value.map(|c| norm_cdf(u + c))
}

/// Tickets in force by category: four parts, each bought in another season, with the share that wanted one then.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Holders {
    parts: [Parts; CATEGORIES],
}

impl Holders {
    /// Share of the adults of a category with a ticket.
    pub fn share(&self, category: usize) -> f64 {
        self.parts[category].iter().map(|p| p[0]).sum()
    }

    /// One season; `number` counts the seasons, `price` is `None` without the law.
    pub fn season(&mut self, r: &TicketRules, price: Option<f64>, number: i32) {
        for (k, parts) in self.parts.iter_mut().enumerate() {
            let wanted = price.map_or(0.0, |p| r.wanted(k, p));
            renew(parts, wanted, r, number);
        }
    }

    /// Mean of the categories: share of all adults with a ticket.
    pub(super) fn mean(&self, r: &TicketRules) -> f64 {
        let adults = &r.adults.value;
        let sum: f64 = (0..CATEGORIES).map(|k| self.share(k) * adults[k]).sum();
        sum / adults.iter().sum::<f64>()
    }
}

/// Tickets by the season in which they were bought, with the share that wanted one then.
pub(super) type Parts = [[f64; 2]; 4];

/// One season of a kind of tickets: those of a year ago run out, and a part of the gap to the share that wants one joins.
pub(super) fn renew(parts: &mut Parts, wanted: f64, r: &TicketRules, number: i32) {
    let now = number.rem_euclid(4) as usize;
    let old = parts[now][0];
    let before: f64 = parts.iter().map(|p| p[0]).sum();
    // While more people want a ticket than hold one, the old holders renew.
    let kept = if before > wanted {
        old * wanted / before
    } else {
        old
    };
    parts[now] = [kept, wanted];
    let have: f64 = parts.iter().map(|p| p[0]).sum();
    if have <= 0.0 && wanted > 0.0 {
        // A new ticket: who held a pass before moves over at once; these tickets run out over the next year.
        *parts = [[r.first.get() * wanted / 4.0, wanted]; 4];
    } else {
        parts[now][0] += r.join.get() * (wanted - have).max(0.0);
    }
}

/// Cost of a mode whose fare a part `share` of the travellers does not pay: the weights of both groups in the choice add up.
pub fn mixed(time: f64, fare: f64, share: f64, elasticity: f64) -> f64 {
    let whole = time + fare;
    if share <= 0.0 {
        return whole;
    }
    whole * (1.0 - share + share * (whole / time).powf(elasticity)).powf(-1.0 / elasticity)
}

/// Part of the trips at this cost that a group of holders makes; `all`: the share of the holders of every ticket.
/// `no_gain`: the part of them who pay nothing for the ride before either.
pub(super) fn part_of_holders(
    (time, fare): (f64, f64),
    share: f64,
    all: f64,
    no_gain: f64,
    elasticity: f64,
) -> f64 {
    let gain = 1.0 + (1.0 - no_gain) * (((time + fare) / time).powf(elasticity) - 1.0);
    share * gain / (1.0 - all + all * gain)
}

/// Results of a season, only with a ticket in force or holders left. Money in million EUR of the season at prices of 2020; it is reported and not booked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TicketReport {
    /// EUR a year, prices of 2020; `None` after a repeal.
    pub price: Option<f64>,
    /// Thousand persons at the full and at the reduced price.
    pub holders: [f64; CATEGORIES],
    /// Bn person-km of the holders by railway and by other public transport.
    pub km: [f64; 2],
    pub revenue: f64,
    /// Ordinary fares that the holders would have paid for the travel they would have made anyway; paid to the railways and associations for all
    /// their travel; sales and administration.
    pub lost_fares: f64,
    pub compensation: f64,
    pub sales: f64,
    /// Least and most that the record allows, bn person-km: railway travel gained, travel by car avoided.
    pub rail_gained: [f64; 2],
    pub car_avoided: [f64; 2],
    /// Railway lines at home with more than 60 % and with all of their seats taken.
    pub crowded: u32,
    pub full: u32,
    /// The price lies below every price of the national ticket in the record ([`Tickets::evidence_from`]).
    pub beyond_evidence: bool,
}

/// Person-km a day of a flow: of the holders by railway and other public transport, and without the ticket by all three modes.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Effect {
    holders: [f64; 2],
    without: [f64; 3],
    /// What the holders travelled at ordinary fares.
    before: f64,
}

impl Passengers {
    /// Shares of the holders after the season, and the prices as people feel them.
    pub(super) fn ticket_season(&self, s: &mut State, x: &Input, first: bool, step: f64) {
        let Some(t) = &self.tickets else {
            return;
        };
        let number = 4 * x.year + x.season as i32;
        let h = s.tickets.get_or_insert_with(|| {
            // A game that begins with the recorded ticket in force has its holders already.
            let known = first && x.ticket.is_some() && t.recorded(x.year, x.season) == x.ticket;
            if known {
                t.until(x.year, x.season)
            } else {
                Holders::default()
            }
        });
        h.season(&t.rules, x.ticket, number);
        let now = t.rules.felt(free(&t.rules, h.share(0)));
        for (felt, now) in s.prices.free.iter_mut().zip(now) {
            *felt = if now >= *felt || first {
                now
            } else {
                *felt + step * (now - *felt)
            };
        }
    }

    /// What the ticket does to the travel of a flow, at the times and prices that people know.
    pub(super) fn ticket_effect(
        &self,
        known: &[Ways; 2],
        felt: &[f64],
        (s, x): (&State, &Input),
        grown: &[[f64; 3]],
        trips: &[[f64; 3]],
    ) -> Option<Effect> {
        // Who holds a ticket now: after a repeal people travel as before for a while, but pay again.
        let rules = &self.tickets.as_ref()?.rules;
        let held = free(rules, s.tickets.as_ref().map_or(0.0, |h| h.share(0)));
        let d = &self.rules.demand;
        let n = s.tickets.as_ref().map_or(0.0, |h| h.share(0));
        let without = Prices {
            free: [0.0; 2],
            areas: self.without_national(s, x),
            ..s.prices
        };
        let cost = self.costs(known, felt, without, s.trains);
        let (base, _) = self.choice(grown, &cost, s.trains);
        let offers = self.offers(known, felt, s.trains);
        let both = self.unions(s, n);
        let mut e = Effect::default();
        for (i, c) in self.matrix.cells.iter().enumerate() {
            let (a, b) = self.matrix.pairs[c.pair];
            let legs = demand::legs(c, a == b, &offers[c.pair], s.prices, d);
            for m in [CAR, TRAIN, TRANSIT] {
                e.without[m] += base[i][m] * c.km[m];
            }
            for (k, m) in [TRAIN, TRANSIT].into_iter().enumerate() {
                let share = held[demand::free_market(c.market, m)];
                if share > 0.0 && legs[m].0.is_finite() {
                    let all = c.area.map_or(share, |a| {
                        both[usize::from(a)][demand::free_market(c.market, m)]
                    });
                    let part = part_of_holders(
                        legs[m],
                        share,
                        all,
                        rules.no_gain()[demand::free_market(c.market, m)],
                        d.elasticity.get(),
                    );
                    e.holders[k] += trips[i][m] * part * c.km[m];
                    e.before += base[i][m] * share * c.km[m];
                }
            }
        }
        Some(e)
    }

    pub(super) fn ticket_report(
        &self,
        s: &State,
        x: &Input,
        f: &Flow,
        open: &[bool],
    ) -> Option<TicketReport> {
        let (t, h, e) = (self.tickets.as_ref()?, s.tickets.as_ref()?, f.tickets?);
        let r = &t.rules;
        if x.ticket.is_none() && h.share(0) <= 0.0 {
            return None;
        }
        let bn = f64::from(SEASON_DAYS) / 1e9;
        let mut now = [0.0; 3];
        for (c, t) in self.matrix.cells.iter().zip(&f.trips) {
            (0..3).for_each(|m| now[m] += t[m] * c.km[m]);
        }
        let people = self.rules.demand.base_people.get() * x.gdp / x.income;
        let holders: [f64; CATEGORIES] =
            std::array::from_fn(|k| h.share(k) * r.adults.value[k] * people / 1e3);
        // A quarter of the yearly price and km; EUR of 2020.
        let price = x.ticket.unwrap_or(0.0);
        let paid = holders[0] + r.reduced.get() * holders[1];
        let fare = self.rules.demand.fare_eur_km.get() / r.prices.get();
        let range = r.effect.value.map(|x| x / r.model_effect.get());
        let seats = self.rules.supply.seats.get();
        let taken = |share: f64| {
            let lines = self.network.lines.iter().zip(&f.use_of).zip(open);
            lines
                .filter(|((l, u), open)| {
                    l.mode == RAIL && !l.abroad && **open && u.persons > share * 2.0 * u.own * seats
                })
                .count() as u32
        };
        Some(TicketReport {
            price: x.ticket,
            holders,
            km: e.holders.map(|km| km * bn),
            revenue: paid * price / (1.0 + r.vat.get()) / 4.0 / 1e3,
            lost_fares: e.before * bn * fare * 1e3,
            compensation: e.holders.iter().sum::<f64>() * bn * fare * 1e3,
            sales: holders.iter().sum::<f64>() * r.sales_eur.get() / 4.0 / 1e3,
            rail_gained: range.map(|x| x * (now[TRAIN] - e.without[TRAIN]) * bn),
            car_avoided: range.map(|x| x * (e.without[CAR] - now[CAR]) * bn),
            crowded: taken(self.rules.supply.crowding.value[0]),
            full: taken(1.0),
            beyond_evidence: x.ticket.is_some_and(|p| p < t.evidence_from()),
        })
    }
}

/// Price of the national ticket in force, EUR a year in prices of 2020. Everybody who buys pays it, so no compliance acts on it.
pub fn in_force(cfg: &Config, st: &CountryState) -> Option<f64> {
    let def = cfg
        .policies
        .iter()
        .find(|p| p.kind == PolicyKind::NationalTicket)?;
    let law = st.policy(&def.id)?;
    law.in_force(def).then_some(law.level)
}

/// The recorded ticket as the law of the country: it comes by itself in its season, and its price follows the record until the player sets
/// another one. A game that begins later has it in force. Returns the law when it comes into force.
pub fn follow_record(cfg: &Config, st: &mut CountryState) -> Option<String> {
    let t = super::super::model(cfg)?
        .passengers
        .as_ref()?
        .tickets
        .as_ref()?;
    let def = cfg
        .policies
        .iter()
        .find(|p| p.kind == PolicyKind::NationalTicket)?;
    let (time, start) = ((st.year(), st.season_of_year()), st.season == 0);
    let law = st.policies.iter_mut().find(|p| p.id == def.id)?;
    default_law(&t.record, law, def, time, start).then(|| def.id.clone())
}

/// True when a record brings its law into force in this season. The price follows the record until the player sets another one.
pub(super) fn default_law(
    record: &[Step],
    law: &mut PolicyState,
    def: &PolicyDef,
    (year, season): (i32, u32),
    start: bool,
) -> bool {
    let Some(now) = recorded(record, year, season) else {
        return false;
    };
    if !law.in_force(def) {
        let comes = start || (record[0].0, record[0].1) == (year, season);
        if comes {
            law.level = now;
            law.pending = None;
        }
        return comes;
    }
    let before = match season {
        0 => recorded(record, year - 1, 3),
        _ => recorded(record, year, season - 1),
    };
    if before == Some(law.level) {
        law.level = now;
    }
    false
}
