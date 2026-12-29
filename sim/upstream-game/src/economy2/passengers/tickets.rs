//! Flat-rate ticket for the whole country: who holds it, what it does to the fares and what it costs (`docs/research/klimaticket.md`,
//! sections 4, 10.5 and 11).
//!
//! **Holders.** In the recorded years they are the counted ones, and a price or a time of the player moves them by a response; a ticket before its
//! record is drawn from a range ([`super::holders`]). The model behind both: yearly spending at ordinary fares is log-normal among the adults and
//! the ease of a ticket is normal, so the share that buys at the price `P` is `h(P) = M Phi(u - ln(P / P0) / S)`, `M` those whom public transport
//! reaches (derivation in sections 4.1 and 14.3 of the note, not a published model). The holders make the share `q = Phi(Phi^-1(h) + c)` of the
//! km of a market. `u`, `S` and `c` come from the sales and the survey of 2023.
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
use super::holders::{Basis, Case, Counts, Renewal, Stock, drawn, middle};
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
    /// The same in the response to a price below the recorded one, from the price cuts of passes elsewhere.
    pub cut_spread: Sourced<f64>,
    /// Share of the population in a category, and the price of a category against the full one.
    pub adults: Sourced<[f64; CATEGORIES]>,
    pub reduced: Sourced<f64>,
    /// Share of the adults that public transport reaches: `reach` times its share `public` in the trips, at most all of them.
    pub reach: Sourced<f64>,
    pub public: Sourced<f64>,
    /// Part of the long-run holders that moves over from another pass in the first season, and part of the gap that joins in each later one.
    pub first: Sourced<f64>,
    pub join: Sourced<f64>,
    /// The same part in the response to another price or time than the recorded one.
    pub response_join: Sourced<f64>,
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
                [&self.price, &self.spread, &self.cut_spread, &self.prices]
                    .iter()
                    .all(|x| x.get() > 0.0),
                "tickets: price, spread, cut_spread and prices must be positive",
            ),
            (
                self.holders.value.iter().all(share)
                    && self.adults.value.iter().all(share)
                    && self.switched.value.iter().all(|x| (0.0..=1.0).contains(x)),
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
                [&self.join, &self.response_join]
                    .iter()
                    .all(|x| (0.0..=1.0).contains(&x.get())),
                "tickets: join and response_join must be shares",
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
    /// Counted holders by category.
    pub counts: [Counts; CATEGORIES],
    /// Year and real fares without the ticket against the base year.
    pub fares: Vec<(f64, f64)>,
}

impl Tickets {
    /// `None` with the switch off.
    pub fn parse(
        rules: &TicketRules,
        read: impl Fn(&str) -> Result<String, String>,
        history: &Csv,
    ) -> Result<Option<Self>, String> {
        if !rules.enabled {
            return Ok(None);
        }
        let t = Csv::parse("passengers/tickets.csv", &read("tickets.csv")?)?;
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
        let holders = Csv::parse("passengers/holders.csv", &read("holders.csv")?)?;
        let counts = [Counts::read(&holders, 0, 0)?, Counts::read(&holders, 0, 1)?];
        let (years, fares) = (history.numbers("year")?, history.numbers("ordinary")?);
        Ok(Some(Self {
            rules: rules.clone(),
            record,
            counts,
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

    /// One season of the holders; `price` is `None` without the law.
    pub fn season(
        &self,
        h: &mut Holders,
        price: Option<f64>,
        (year, season): (i32, u32),
        seed: u64,
    ) {
        let r = &self.rules;
        let build_up = Renewal {
            first: r.first.get(),
            join: r.join.get(),
        };
        let response = Renewal {
            join: r.response_join.get(),
            ..build_up
        };
        let reached = r.reached(r.public.get());
        for (k, stock) in h.stocks.iter_mut().enumerate() {
            stock.season(&Case {
                number: 4 * year + season as i32,
                time: middle(year, season),
                price,
                recorded: self.recorded(year, season),
                counted_at: counted_at(&self.record, &self.counts[k]),
                old: 0.0,
                reached,
                counts: &self.counts[k],
                spread: [r.spread.get(), r.cut_spread.get()],
                response,
                model: &|eur| r.wanted(k, eur),
                build_up,
                left: [1.0; 2],
                factor: drawn(seed, 0),
            });
        }
    }

    /// One season of the holders of a game; `first`: its first one, and with the recorded ticket in force it has its holders already.
    pub(super) fn advance<'a>(
        &self,
        h: &'a mut Option<Holders>,
        price: Option<f64>,
        time: (i32, u32),
        seed: u64,
        first: bool,
    ) -> &'a Holders {
        let h = h.get_or_insert_with(|| match price {
            Some(_) if first => self.until(time.0, time.1),
            _ => Holders::default(),
        });
        self.season(h, price, time, seed);
        h
    }

    /// The report without everything that needs the travel; `people`: those of the country. `None` without a ticket and its last holders.
    pub(super) fn holders_report(
        &self,
        h: &Holders,
        price: Option<f64>,
        people: f64,
    ) -> Option<TicketReport> {
        if price.is_none() && h.share(0) <= 0.0 {
            return None;
        }
        let r = &self.rules;
        let holders: [f64; CATEGORIES] =
            std::array::from_fn(|k| h.share(k) * r.adults.value[k] * people / 1e3);
        // A quarter of the yearly price; EUR of 2020.
        let paid = holders[0] + r.reduced.get() * holders[1];
        Some(TicketReport {
            price,
            holders,
            basis: h.basis(),
            recorded: h.sum(r, Stock::recorded) * people / 1e3,
            range: h.stocks[0].range().map(|_| {
                [0, 1].map(|end| h.sum(r, |s| s.range().map_or(0.0, |x| x[end])) * people / 1e3)
            }),
            revenue: paid * price.unwrap_or(0.0) / (1.0 + r.vat.get()) / 4.0 / 1e3,
            sales: holders.iter().sum::<f64>() * r.sales_eur.get() / 4.0 / 1e3,
            beyond_evidence: price.is_some_and(|p| p < self.evidence_from()),
            ..TicketReport::default()
        })
    }

    /// The holders at the begin of a season if the recorded ticket was in force until then.
    pub fn until(&self, year: i32, season: u32) -> Holders {
        let mut h = Holders::default();
        let (y, s, _) = self.record[0];
        for n in 4 * y + s as i32..4 * year + season as i32 {
            let time = (n.div_euclid(4), n.rem_euclid(4) as u32);
            self.season(&mut h, self.recorded(time.0, time.1), time, 0);
        }
        h
    }

    /// Shares of the km without a fare in the mean of a year of the record.
    pub fn free_in(&self, year: i32) -> [f64; 2] {
        let mut h = self.until(year, 0);
        let mut sum = 0.0;
        for season in 0..4 {
            self.season(&mut h, self.recorded(year, season), (year, season), 0);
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

/// Recorded price at the time of the last count.
pub(super) fn counted_at(record: &[Step], counts: &Counts) -> f64 {
    let end = counts.end();
    let price = recorded(record, end as i32, (4.0 * end.fract()) as u32);
    price.unwrap_or(record[0].2)
}

/// Tickets in force by category.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Holders {
    stocks: [Stock; CATEGORIES],
}

impl Holders {
    /// Share of the adults of a category with a ticket.
    pub fn share(&self, category: usize) -> f64 {
        self.stocks[category].share()
    }

    /// What stands behind the numbers.
    pub fn basis(&self) -> Basis {
        self.stocks[0].basis()
    }

    fn sum(&self, r: &TicketRules, of: impl Fn(&Stock) -> f64) -> f64 {
        let all = self.stocks.iter().zip(&r.adults.value);
        all.map(|(s, adults)| of(s) * adults).sum()
    }

    /// Shares of all adults with a ticket: now, and at the recorded prices.
    pub(super) fn mean(&self, r: &TicketRules) -> [f64; 2] {
        let adults: f64 = r.adults.value.iter().sum();
        [self.sum(r, Stock::share), self.sum(r, Stock::recorded)].map(|x| x / adults)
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
    /// What stands behind the holders. In thousand persons of both prices: the holders at the recorded prices and times, and both ends of the
    /// range of a ticket without a record.
    #[serde(default)]
    pub basis: Basis,
    #[serde(default)]
    pub recorded: f64,
    #[serde(default)]
    pub range: Option<[f64; 2]>,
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
        let seed = s.seed;
        let h = t.advance(&mut s.tickets, x.ticket, (x.year, x.season), seed, first);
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
        s: &State,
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
            areas: self.without_national(s),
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
        let people = self.rules.demand.base_people.get() * x.gdp / x.income;
        let own = t.holders_report(h, x.ticket, people)?;
        let bn = f64::from(SEASON_DAYS) / 1e9;
        let mut now = [0.0; 3];
        for (c, t) in self.matrix.cells.iter().zip(&f.trips) {
            (0..3).for_each(|m| now[m] += t[m] * c.km[m]);
        }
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
            km: e.holders.map(|km| km * bn),
            lost_fares: e.before * bn * fare * 1e3,
            compensation: e.holders.iter().sum::<f64>() * bn * fare * 1e3,
            rail_gained: range.map(|x| x * (now[TRAIN] - e.without[TRAIN]) * bn),
            car_avoided: range.map(|x| x * (e.without[CAR] - now[CAR]) * bn),
            crowded: taken(self.rules.supply.crowding.value[0]),
            full: taken(1.0),
            ..own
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
    let t = super::super::model(cfg)?.tickets()?.tickets;
    let def = cfg
        .policies
        .iter()
        .find(|p| p.kind == PolicyKind::NationalTicket)?;
    let (time, start) = ((st.year(), st.season_of_year()), st.season == 0);
    let law = st.policies.iter_mut().find(|p| p.id == def.id)?;
    default_law(&t.record, law, def, time, start).then(|| def.id.clone())
}

/// Laws on tickets that a save from before them does not know. They come with the price of the record, as in a game that begins now.
pub fn join_saved(cfg: &Config, st: &mut CountryState) {
    let Some(m) = super::super::model(cfg).and_then(|m| m.tickets()) else {
        return;
    };
    for def in &cfg.policies {
        let Some(record) = m.record(def) else {
            continue;
        };
        if st.policy(&def.id).is_none() {
            let mut law = PolicyState::new(def);
            default_law(
                record,
                &mut law,
                def,
                (st.year(), st.season_of_year()),
                true,
            );
            st.policies.push(law);
        }
    }
}

/// Why a ticket cannot be passed now: before its record nobody was counted, and no test supports a number for it.
pub fn refused(cfg: &Config, st: &CountryState, def: &PolicyDef) -> Option<&'static str> {
    let record = super::super::model(cfg)?.tickets()?.record(def)?;
    recorded(record, st.year(), st.season_of_year())
        .is_none()
        .then_some("nobody has counted the holders of this ticket yet, so the game cannot say how many people would buy it")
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
