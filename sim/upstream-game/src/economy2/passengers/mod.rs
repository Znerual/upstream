//! Passenger travel between the nodes of the transport links (`docs/research/mobility-model.md`): trips by market and mode, the load of roads
//! and railways, and what closures, slow lines and the condition of the lines do to it.
//!
//! **Base year from the record, changes from the model** ([`demand`]). The load of a line in the base year is a count where there is one; the
//! model gives its change. Travel reacts to new times and prices with a delay ([`State::felt`]), and to a closure at once.
//!
//! **A season** ([`Passengers::season`]): lines that open, times and prices as people know them, ways, three rounds of choice and road times, sets
//! of closed lines, slow lines, faults, maintenance and repair. No draw is made except for the faults.
//!
//! **Limits.** Loads of single roads without a count, new lines (the Koralm line comes out 1.7 times too strong) and single faults are not
//! facts. Travellers from abroad are only in the counts. Travel inside a node has no congestion.
//!
//! **Opt-in.** Only with the coupling `passengers` of `economy2.toml` and the folder `transport/passengers/` in the package.

pub mod condition;
pub mod demand;
pub mod holders;
pub mod holders_only;
#[cfg(test)]
mod holders_only_tests;
pub mod network;
pub mod rules;
#[cfg(test)]
mod state_ticket_tests;
pub mod state_tickets;
#[cfg(test)]
mod tests;
pub mod ticket_record;
#[cfg(test)]
mod ticket_tests;
pub mod tickets;
pub mod view;

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::csv::Csv;
use super::transport::graph::Graph;
use condition::{Damage, Fault, Money};
use demand::{CAR, Matrix, Offer, Prices, TRAIN, TRANSIT};
use network::{Line, Network, RAIL, ROAD, Use, Ways};
use rules::PassengerRules;
use state_tickets::{StateTicketReport, StateTickets};
use tickets::{Holders, TicketReport, Tickets};
use upstream_sim::population::interpolate;

/// Days of a season, as in the freight model.
pub const SEASON_DAYS: i32 = 91;

/// Longest extra time that a trip not made counts with, minutes.
const MOST_LOSS: f64 = 120.0;

/// Tables of a package with what is derived from them once.
#[derive(Debug)]
pub struct Passengers {
    pub rules: PassengerRules,
    pub network: Network,
    pub matrix: Matrix,
    /// Year, real price of fuel, real fares, passenger train-km; against the base year.
    pub history: Vec<(f64, [f64; 3])>,
    /// After-effect of the pandemic by year: public transport against the base year at equal people, trains, fares and income. Recorded as a
    /// shock (`docs/research/klimaticket.md`, section 14.3); the first and the last year hold beyond the ends, none is 1.
    pub after: Vec<(i32, f64)>,
    /// State of every node, 0 for none.
    state: Vec<u32>,
    /// Generalised cost of every cell in the base year, and persons a day on every line.
    base_cost: Vec<[f64; 3]>,
    /// Persons a day of the matrix on the lines in the base year.
    pub base_load: Vec<f64>,
    /// Railway trips for a car trip at equal cost, by market ([`demand::first_railway`]).
    first: [f64; 3],
    /// The flat-rate ticket; `None` with its switch off.
    pub tickets: Option<Tickets>,
    /// The tickets of the states; `None` with their switch off.
    pub state_tickets: Option<StateTickets>,
}

/// What the game gives a season. Factors are against the base year.
#[derive(Clone)]
pub struct Input<'a> {
    pub year: i32,
    /// 0 winter to 3 autumn.
    pub season: u32,
    /// Counts the seasons of the campaign.
    pub number: i32,
    /// Used in the first season; the state keeps it.
    pub seed: u64,
    /// By code of a state.
    pub people: &'a dyn Fn(u32) -> f64,
    pub jobs: &'a dyn Fn(u32) -> f64,
    /// Real GDP per head, and real GDP.
    pub income: f64,
    pub gdp: f64,
    /// Closed links of the freight graph with their cause; days from the start of the season.
    pub closed: &'a [(usize, Damage, f64, f64)],
    pub slow: &'a [Slow],
    /// Warming of the extremes against the years of the fault record, K.
    pub warming_k: f64,
    /// Price of the national ticket in force, EUR a year in prices of 2020; read only with `tickets.enabled`.
    pub ticket: Option<f64>,
    /// Price of the law of a state (code) in force; read only with `state_tickets.enabled`.
    pub state_ticket: &'a dyn Fn(u32) -> Option<f64>,
}

/// A slow link of the freight graph, as the freight model reports it. The effect of a lower capacity is in the speed
/// ([`Passengers::crowding`]). On roads persons and goods lose the same time; passenger trains have their own loss ([`rules::WeatherRules`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slow {
    pub link: usize,
    pub weather: Weather,
    pub days: f64,
    /// Mean share of the usual speed on these days, and least share of the capacity.
    pub speed: f64,
    pub capacity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Snow,
    Heat,
    /// Cold: passenger and goods trains lose the same time.
    Other,
}

/// What persists between seasons.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Hours of every line as people know them; 0: not open yet.
    pub felt: Vec<f64>,
    prices: Prices,
    /// Trains offered against the base year, as people know them.
    trains: f64,
    /// Condition of every line, 1 new to 0 worn out; 0 for a line that is not open.
    pub condition: Vec<f64>,
    /// Persons a day on every line in the last season, without closures.
    pub load: Vec<f64>,
    /// Light and heavy vehicles, or passenger and goods trains, on every line in the last season, and the hours with them.
    traffic: Vec<[f64; 2]>,
    hours: Vec<f64>,
    /// Days closed, days slow and million person-hours lost on every line in the last season.
    trouble: Vec<[f64; 3]>,
    /// What moved the travel in the last five seasons, the oldest first ([`view`]).
    past: Vec<Drivers>,
    /// Seed of the faults.
    seed: u64,
    /// Reach of the states in the first season of the forecast, for the effect on output.
    reach: Vec<f64>,
    /// Holders of the national ticket; absent from the save without the switch.
    #[serde(skip_serializing_if = "Option::is_none")]
    tickets: Option<Holders>,
    /// Holders of the tickets of the states, in the order of the table; absent from the save without the switch.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    state_tickets: Vec<holders::Stock>,
}

fn none_left() -> f64 {
    1.0
}

fn is_one(x: &f64) -> bool {
    *x == 1.0
}

/// What moves the amount of travel in a season, apart from the times of the lines.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Drivers {
    /// By code of a state, against the base year.
    people: Vec<(u32, f64)>,
    jobs: Vec<(u32, f64)>,
    income: f64,
    prices: Prices,
    trains: f64,
    /// [`Passengers::after`]; absent from the save where it is 1.
    #[serde(default = "none_left", skip_serializing_if = "is_one")]
    after: f64,
    /// The results: [`Report::trips`] and [`Report::km`].
    trips: [f64; 3],
    km: [f64; 3],
}

impl State {
    /// Draws the next faults from another stream.
    pub fn reseed(&mut self, seed: u64) {
        self.seed = seed;
    }
}

/// A line in the report, with the days it was closed and the hours that travellers lost by it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trouble {
    pub line: String,
    pub days: f64,
    pub hours: f64,
}

/// Results of a season.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// Million trips and bn person-km in the season by car, railway and other public transport.
    pub trips: [f64; 3],
    pub km: [f64; 3],
    /// Bn km of light vehicles on the lines at home.
    pub vehicle_km: f64,
    /// Million person-hours lost by dense traffic on roads, by closures, by slow lines and by faults.
    pub congestion_hours: f64,
    pub closure_hours: f64,
    pub slow_hours: f64,
    pub fault_hours: f64,
    /// Thousand trips that closures prevented, and that took another mode.
    pub lost: f64,
    pub switched: f64,
    /// Value of the time and trips lost by closures, slow lines and faults, million EUR.
    pub cost_meur: f64,
    /// Share of the capacity in use on the fullest road and railway at home, with its name.
    pub fullest: [(String, f64); 2],
    /// Goods trains a day that find no path, all lines together.
    pub freight_without_path: f64,
    pub faults: [u32; 2],
    /// Lines with the largest loss of time, at most five.
    pub trouble: Vec<Trouble>,
    pub money: Money,
    /// Mean condition by class: railway, motorway and expressway, other road.
    pub condition: [f64; 3],
    /// Reach of a state (code) to the travel it had in the base year: 1.01 is as if all costs were 1 % lower.
    pub reach: Vec<(u32, f64)>,
    /// Factor on the output of the country by the reach; applied only with `productivity.enabled`.
    pub productivity: f64,
    /// The flat-rate ticket; absent without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tickets: Option<TicketReport>,
    /// The tickets of the states; absent without their switch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state_tickets: Vec<StateTicketReport>,
}

/// Everything about the traffic of a season without closures.
struct Flow {
    ways: [Ways; 2],
    trips: Vec<[f64; 3]>,
    /// `sum s w` of the cells ([`demand::respond`]).
    reach: Vec<f64>,
    use_of: Vec<Use>,
    hours: Vec<f64>,
    tickets: Option<tickets::Effect>,
    state_tickets: Vec<state_tickets::Effect>,
}

fn read(dir: &Path, name: &str) -> Result<String, String> {
    let p = dir.join(name);
    std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
}

impl Passengers {
    /// Reads `transport/passengers/` of a package; `dir` is the folder `transport/`.
    pub fn load(dir: &Path, graph: &Graph, rules: PassengerRules) -> Result<Self, String> {
        let own = dir.join("passengers");
        let network = Network::parse(
            graph,
            &read(&own, "links.csv")?,
            &read(&own, "openings.csv")?,
        )?;
        let matrix = Matrix::parse(graph, &read(&own, "pairs.csv")?)?;
        let t = Csv::parse("passengers/history.csv", &read(&own, "history.csv")?)?;
        let columns = ["year", "fuel", "fare", "trains"]
            .map(|c| t.numbers(c))
            .into_iter()
            .collect::<Result<Vec<_>, String>>()?;
        let history = (0..t.len())
            .map(|r| (columns[0][r], [columns[1][r], columns[2][r], columns[3][r]]))
            .collect();
        let state = graph.nodes.iter().map(|n| n.state).collect();
        let tickets = Tickets::parse(&rules.tickets, |name| read(&own, name), &t)?;
        let states = StateTickets::parse(&rules, tickets.as_ref(), |name| read(&own, name))?;
        let mut p =
            Self::with_state_tickets(rules, network, matrix, history, state, tickets, states)?;
        // A package from before the column has none.
        if let Ok(after) = t.numbers("after") {
            let years = p.history.iter().map(|h| h.0 as i32);
            p.after = years.zip(after).collect();
        }
        Ok(p)
    }

    pub fn new(
        rules: PassengerRules,
        network: Network,
        matrix: Matrix,
        history: Vec<(f64, [f64; 3])>,
        state: Vec<u32>,
    ) -> Result<Self, String> {
        Self::with_tickets(rules, network, matrix, history, state, None)
    }

    pub fn with_tickets(
        rules: PassengerRules,
        network: Network,
        matrix: Matrix,
        history: Vec<(f64, [f64; 3])>,
        state: Vec<u32>,
        tickets: Option<Tickets>,
    ) -> Result<Self, String> {
        Self::with_state_tickets(rules, network, matrix, history, state, tickets, None)
    }

    pub fn with_state_tickets(
        rules: PassengerRules,
        network: Network,
        mut matrix: Matrix,
        history: Vec<(f64, [f64; 3])>,
        state: Vec<u32>,
        tickets: Option<Tickets>,
        state_tickets: Option<StateTickets>,
    ) -> Result<Self, String> {
        if history.is_empty() || !history.windows(2).all(|w| w[0].0 < w[1].0) {
            return Err("passengers/history.csv: the years must rise".into());
        }
        if let Some(t) = &state_tickets {
            t.place(&mut matrix, &state);
        }
        let mut p = Self {
            base_cost: Vec::new(),
            base_load: Vec::new(),
            first: [0.0; 3],
            rules,
            network,
            matrix,
            history,
            after: Vec::new(),
            state,
            tickets,
            state_tickets,
        };
        let year = p.rules.demand.base_year.get();
        let open = p.open(year, 0);
        let hours: Vec<f64> = p.network.lines.iter().map(|l| l.hours).collect();
        let ways = p.ways(&hours, &open);
        // The travel of the base year contains the ticket of its record.
        let free = p.tickets.as_ref().map_or([0.0; 2], |t| t.free_in(year));
        let areas = p.base_areas(year);
        let prices = Prices {
            free,
            areas,
            ..Prices::default()
        };
        p.base_cost = p.costs(&ways, &hours, prices, 1.0);
        let between = p.matrix.cells.iter().map(|c| {
            let (a, b) = p.matrix.pairs[c.pair];
            let of = |m: usize| ways[m].timed(c.pair, &hours);
            if a == b {
                [0.0; 2]
            } else {
                [of(ROAD), of(RAIL)]
            }
        });
        let between: Vec<[f64; 2]> = between.collect();
        let d = &p.rules.demand;
        p.first = demand::first_railway(&p.matrix.cells, &p.base_cost, &between, d);
        demand::ride_elsewhere(&mut p.matrix.cells, &p.base_cost, &between, p.first, d);
        let trips: Vec<_> = p.matrix.cells.iter().map(|c| c.trips).collect();
        p.base_load = p.persons(&ways, &trips);
        Ok(p)
    }

    fn open(&self, year: i32, season: u32) -> Vec<bool> {
        let lines = self.network.lines.iter();
        lines.map(|l| l.open(year, season)).collect()
    }

    fn ways(&self, hours: &[f64], open: &[bool]) -> [Ways; 2] {
        [ROAD, RAIL].map(|m| self.network.ways(m, &self.matrix.pairs, hours, open))
    }

    /// What the network offers the pairs on given ways with given times of the lines.
    fn offers(&self, ways: &[Ways; 2], hours: &[f64], trains: f64) -> Vec<Offer> {
        (0..self.matrix.pairs.len())
            .map(|i| {
                let least = ways[RAIL].lines(i).iter();
                let least = least.map(|l| self.network.lines[usize::from(*l)].own);
                Offer {
                    hours: [ways[ROAD].timed(i, hours), ways[RAIL].timed(i, hours)],
                    km: [ways[ROAD].km[i], ways[RAIL].km[i]],
                    trains: trains * least.fold(f64::INFINITY, f64::min),
                }
            })
            .collect()
    }

    /// Cost of the cells on given ways with given times of the lines.
    fn costs(&self, ways: &[Ways; 2], hours: &[f64], p: Prices, trains: f64) -> Vec<[f64; 3]> {
        let offers = self.offers(ways, hours, trains);
        self.matrix
            .cells
            .iter()
            .map(|c| {
                let (a, b) = self.matrix.pairs[c.pair];
                demand::cost(c, a == b, &offers[c.pair], p, &self.rules.demand)
            })
            .collect()
    }

    /// Persons a day on the lines, both directions.
    fn persons(&self, ways: &[Ways; 2], trips: &[[f64; 3]]) -> Vec<f64> {
        let mut by_pair = vec![[0.0; 2]; self.matrix.pairs.len()];
        for (c, t) in self.matrix.cells.iter().zip(trips) {
            by_pair[c.pair][ROAD] += t[CAR];
            by_pair[c.pair][RAIL] += t[TRAIN];
        }
        let mut out = vec![0.0; self.network.lines.len()];
        for (i, persons) in by_pair.iter().enumerate() {
            for m in [ROAD, RAIL] {
                for l in ways[m].lines(i) {
                    out[usize::from(*l)] += persons[m];
                }
            }
        }
        out
    }

    /// Traffic on the lines: the record of the base year and the change of the model. The counted cars that the matrix does not hold (within
    /// a node, from abroad, in transit) change by `rest`.
    fn uses(&self, load: &[f64], trains: f64, heavy: f64, rest: f64) -> Vec<Use> {
        let persons_car = self.persons_in_a_car();
        self.network
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                if l.mode == RAIL {
                    return Use {
                        own: l.own * trains,
                        heavy: l.heavy * heavy,
                        persons: load[i],
                    };
                }
                let base = self.base_load[i] / persons_car;
                // Where the matrix holds more than the count, its change counts in proportion.
                let part = if base > l.own { l.own / base } else { 1.0 };
                let own = (l.own - part * base) * rest + part * load[i] / persons_car;
                Use {
                    own,
                    heavy: l.heavy * heavy,
                    persons: own * persons_car,
                }
            })
            .collect()
    }

    /// Mean of the markets, weighted by the car trips of the base year.
    fn persons_in_a_car(&self) -> f64 {
        let mut sums = [0.0; 2];
        for c in &self.matrix.cells {
            sums[0] += c.trips[CAR] * c.km[CAR];
            sums[1] += c.trips[CAR] * c.km[CAR] / self.rules.demand.occupants.value[c.market];
        }
        if sums[1] > 0.0 {
            sums[0] / sums[1]
        } else {
            1.0
        }
    }

    /// Prices and trains of a time against the base year; the last year of the record holds after it.
    fn history(&self, time: f64) -> (Prices, f64) {
        let at = |k: usize| {
            let series: Vec<_> = self.history.iter().map(|h| (h.0 + 0.5, h.1[k])).collect();
            interpolate(&series, time).unwrap_or(1.0)
        };
        // Without the switch the index of all fares holds the ticket.
        let fare = self.tickets.as_ref().map(|t| {
            let series: Vec<_> = t.fares.iter().map(|f| (f.0 + 0.5, f.1)).collect();
            interpolate(&series, time).unwrap_or(1.0)
        });
        (
            Prices {
                fuel: at(0),
                fare: fare.unwrap_or_else(|| at(1)),
                ..Prices::default()
            },
            at(2),
        )
    }

    /// [`Passengers::after`] of a year.
    fn after(&self, year: i32) -> f64 {
        let n = self.after.partition_point(|a| a.0 <= year);
        let at = self.after.get(n.saturating_sub(1));
        at.map_or(1.0, |a| a.1)
    }

    /// Times of the lines with their load against those of the base year.
    fn times(&self, use_of: &[Use], base: &[Use]) -> Vec<f64> {
        let r = &self.rules.supply;
        let lines = self.network.lines.iter().zip(use_of.iter().zip(base));
        lines
            .map(|(l, (now, base))| {
                l.hours * network::load_factor(l, *now, 1.0, r)
                    / network::load_factor(l, *base, 1.0, r)
            })
            .collect()
    }

    /// One season; changes `s`.
    pub fn season(&self, s: &mut State, x: &Input) -> Report {
        let d = &self.rules.demand;
        let lines = &self.network.lines;
        let open = self.open(x.year, x.season);
        let (prices, trains) = self.history(f64::from(x.year) + (f64::from(x.season) + 0.5) / 4.0);
        let heavy = x.gdp.powf(self.rules.supply.heavy_with_gdp.get());
        let first = s.felt.len() != lines.len();
        if first {
            *s = State {
                felt: lines
                    .iter()
                    .zip(&open)
                    .map(|(l, o)| if *o { l.hours } else { 0.0 })
                    .collect(),
                prices,
                trains,
                seed: x.seed,
                ..State::default()
            };
        }
        let c = &self.rules.condition;
        s.condition.resize(lines.len(), 0.0);
        for (i, l) in lines.iter().enumerate().filter(|x| open[x.0]) {
            if s.condition[i] <= 0.0 {
                s.condition[i] = if first { c.start.value[l.class] } else { 1.0 };
            }
        }
        // For the amount of travel a new line begins as the way that was there before it.
        for (i, l) in lines.iter().enumerate() {
            if open[i] && s.felt[i] <= 0.0 {
                let known: Vec<bool> = s.felt.iter().map(|h| *h > 0.0).collect();
                let old = self.network.between(l.mode, l.a, l.b, &s.felt, &known);
                s.felt[i] = if old.is_finite() {
                    old.max(l.hours)
                } else {
                    l.hours
                };
            }
        }
        let step = 1.0 - (1.0 - d.adjust_per_year.get()).powf(0.25);
        s.prices.fuel += step * (prices.fuel - s.prices.fuel);
        s.prices.fare += step * (prices.fare - s.prices.fare);
        s.trains += step * (trains - s.trains);
        self.ticket_season(s, x, first, step);
        self.state_ticket_season(s, x, first, step);

        let flow = self.flow(s, x, &open, trains, heavy);
        s.load = flow.use_of.iter().map(|u| u.persons).collect();
        s.traffic = flow.use_of.iter().map(|u| [u.own, u.heavy]).collect();
        s.hours.clone_from(&flow.hours);
        for (felt, now) in s.felt.iter_mut().zip(&flow.hours) {
            if *felt > 0.0 {
                *felt += step * (now - *felt);
            }
        }

        let mut r = Report {
            productivity: 1.0,
            ..Report::default()
        };
        self.totals(&flow, &open, &mut r);
        r.tickets = self.ticket_report(s, x, &flow, &open);
        r.state_tickets = self.state_ticket_report(s, x, &flow);
        self.remember(s, x, &r);
        let mut hours_by = vec![0.0; lines.len()];
        let mut days_by = vec![0.0; lines.len()];
        let at = |link: usize| lines.iter().position(|l| l.link == Some(link));
        let mut closed = Vec::new();
        for (link, damage, from, until) in x.closed {
            let (from, until) = (from.max(0.0), until.min(f64::from(SEASON_DAYS)));
            let Some(l) = at(*link).filter(|_| until > from) else {
                continue;
            };
            days_by[l] += until - from;
            // Blocked by snow for some hours: people wait, as at a fault. Longer closures change the way.
            if *damage == Damage::None && until - from <= 1.0 {
                let hours = self.waiting(flow.use_of[l].persons, (until - from) * 24.0);
                r.closure_hours += hours;
                r.cost_meur += hours * self.mean_value_of_time();
                hours_by[l] += hours;
                continue;
            }
            closed.push((l, from, until));
            let meur = condition::repair(lines[l].class, *damage, until - from, &self.rules);
            match damage {
                Damage::Flood => r.money.repair_flood += meur,
                Damage::Debris => r.money.repair_debris += meur,
                Damage::None => {}
            }
        }
        self.closures(&flow, s, &closed, &open, &mut r, &mut hours_by);
        let mut slow_by = vec![0.0; lines.len()];
        let mut slow = Vec::new();
        for w in x.slow {
            if let Some(l) = at(w.link).filter(|l| open[*l]) {
                slow_by[l] += w.days;
                slow.push((l, w.days, self.longer(lines[l].mode, w)));
            }
        }
        self.slow(&flow, &slow, &mut r, &mut hours_by);
        let faults = condition::faults(
            lines,
            &s.condition,
            s.seed,
            x.number,
            x.season,
            x.warming_k,
            &self.rules,
        );
        self.faults(&flow, &faults, &mut r, &mut hours_by);
        self.maintenance(s, &open, &mut r);
        s.trouble = (0..lines.len())
            .map(|l| [days_by[l], slow_by[l], hours_by[l]])
            .collect();

        let mut worst: Vec<usize> = (0..lines.len()).filter(|l| hours_by[*l] > 0.0).collect();
        worst.sort_by(|a, b| hours_by[*b].total_cmp(&hours_by[*a]).then(a.cmp(b)));
        r.trouble = worst
            .iter()
            .take(5)
            .map(|l| Trouble {
                line: lines[*l].id.clone(),
                days: days_by[*l],
                hours: hours_by[*l],
            })
            .collect();
        r
    }

    /// Longer time on a link of the freight graph with a share of its capacity, over that with all of it, in the traffic of the last season
    /// (of the base year before the first one): what the freight needs for its slow lines.
    pub fn crowding(&self, s: Option<&State>) -> impl Fn(usize, f64) -> f64 + '_ {
        let lines = self.network.lines.iter();
        let mut of: Vec<(usize, usize, Use)> = Vec::new();
        let base = self.uses(&self.base_load, 1.0, 1.0, 1.0);
        for (i, l) in lines.enumerate() {
            let last = s.and_then(|s| s.traffic.get(i));
            let u = last.map_or(base[i], |[own, heavy]| Use {
                own: *own,
                heavy: *heavy,
                persons: 0.0,
            });
            of.extend(l.link.map(|link| (link, i, u)));
        }
        move |link, share| {
            let Some((_, i, u)) = of.iter().find(|x| x.0 == link) else {
                return 1.0;
            };
            let (l, r) = (&self.network.lines[*i], &self.rules.supply);
            network::load_factor(l, *u, share, r) / network::load_factor(l, *u, 1.0, r)
        }
    }

    /// Trips of the cells with the people, jobs, income and after-effect of the pandemic of a time, at the costs of the base year.
    fn grown(
        &self,
        people: &dyn Fn(u32) -> f64,
        jobs: &dyn Fn(u32) -> f64,
        income: f64,
        after: f64,
    ) -> Vec<[f64; 3]> {
        let people: Vec<f64> = self.state.iter().map(|c| people(*c)).collect();
        let jobs: Vec<f64> = self.state.iter().map(|c| jobs(*c)).collect();
        let cells = self.matrix.cells.iter();
        cells
            .map(|c| {
                let ends = self.matrix.pairs[c.pair];
                let f = demand::growth(c, ends, &people, &jobs, income, &self.rules.demand);
                [
                    c.trips[CAR] * f,
                    c.trips[TRAIN] * f * after,
                    c.trips[TRANSIT] * f * after,
                ]
            })
            .collect()
    }

    /// Trips at new costs, and the reach of the cells. `trains`: offer against the base year.
    fn choice(
        &self,
        grown: &[[f64; 3]],
        cost: &[[f64; 3]],
        trains: f64,
    ) -> (Vec<[f64; 3]>, Vec<f64>) {
        let d = &self.rules.demand;
        // More trains in the country draw more travellers than the shorter waiting on the lines explains: later and earlier trains, more stops.
        let service = trains.max(1e-9).powf(-d.service.get() / d.elasticity.get());
        let cells = self.matrix.cells.iter().zip(&self.base_cost);
        let all = grown.iter().zip(cells).zip(cost);
        all.map(|((t, (c, before)), now)| {
            let now = &[now[CAR], now[TRAIN] * service, now[TRANSIT]];
            demand::respond(t, before, now, self.first[c.market], d)
        })
        .unzip()
    }

    /// Travel without closures: ways, then rounds of choice and of road times on these ways.
    fn flow(&self, s: &State, x: &Input, open: &[bool], trains: f64, heavy: f64) -> Flow {
        // How much people travel follows the times they know. Who travels takes the way that is the fastest now: a timetable and a new line are
        // known at once, dense roads by their usual time.
        let known = self.ways(&s.felt, open);
        let lines = self.network.lines.iter().zip(&s.felt);
        let at_once = |(l, felt): (&Line, &f64)| match l.mode == RAIL || l.opens.is_some() {
            true => l.hours,
            false => *felt,
        };
        let now: Vec<f64> = lines.map(at_once).collect();
        let ways = [ROAD, RAIL].map(|m| {
            let lines = self.network.lines.iter().zip(s.felt.iter().zip(&now));
            let same = lines.filter(|x| x.0.mode == m).all(|(_, t)| t.0 == t.1);
            if same {
                known[m].clone()
            } else {
                self.network.ways(m, &self.matrix.pairs, &now, open)
            }
        });
        let base = self.uses(&self.base_load, 1.0, 1.0, 1.0);
        let grown = self.grown(x.people, x.jobs, x.income, self.after(x.year));
        let mut felt = s.felt.clone();
        let mut out = None;
        let mut last = felt.clone();
        for _ in 0..self.rules.supply.rounds.get() {
            last.clone_from(&felt);
            let cost = self.costs(&known, &felt, s.prices, s.trains);
            let (trips, reach) = self.choice(&grown, &cost, s.trains);
            let load = self.persons(&ways, &trips);
            let cars: f64 = trips.iter().map(|t| t[CAR]).sum();
            let cars_before: f64 = self.matrix.cells.iter().map(|c| c.trips[CAR]).sum();
            let rest = cars / cars_before.max(1e-9);
            let use_of = self.uses(&load, trains, heavy, rest);
            let hours = self.times(&use_of, &base);
            // People know the times of the past; the road of today counts for a third.
            for ((f, h), known) in felt.iter_mut().zip(&hours).zip(&s.felt) {
                *f = if *known > 0.0 {
                    known + (h - known) / 3.0
                } else {
                    0.0
                };
            }
            // A full train costs time that no timetable shows.
            for (i, f) in felt.iter_mut().enumerate() {
                let l = &self.network.lines[i];
                if l.mode == RAIL && *f > 0.0 {
                    let r = &self.rules.supply;
                    *f *= network::crowding(l, use_of[i], r)
                        / if base[i].persons > 0.0 {
                            network::crowding(l, base[i], r)
                        } else {
                            1.0
                        };
                }
            }
            out = Some(Flow {
                ways: ways.clone(),
                trips,
                reach,
                use_of,
                hours,
                tickets: None,
                state_tickets: Vec::new(),
            });
        }
        let mut out = out.expect("at least one round");
        out.tickets = self.ticket_effect(&known, &last, s, &grown, &out.trips);
        out.state_tickets = self.state_ticket_effect(&known, &last, s, &grown, &out.trips);
        out
    }

    /// Trips, km, congestion and reach.
    fn totals(&self, f: &Flow, open: &[bool], r: &mut Report) {
        let days = f64::from(SEASON_DAYS);
        let rules = &self.rules.supply;
        for (c, t) in self.matrix.cells.iter().zip(&f.trips) {
            // With the lengths of the base year.
            for (m, (t, km)) in t.iter().zip(c.km).enumerate() {
                r.trips[m] += t * days / 1e6;
                r.km[m] += t * km * days / 1e9;
            }
        }
        for (i, l) in self.network.lines.iter().enumerate() {
            if !open[i] || l.abroad {
                continue;
            }
            let u = f.use_of[i];
            if l.mode == ROAD {
                r.vehicle_km += u.own * l.km * days / 1e9;
                let free = f.hours[i] / network::load_factor(l, u, 1.0, rules);
                r.congestion_hours += u.persons * (f.hours[i] - free) * days / 1e6;
            } else {
                r.freight_without_path += (u.own + u.heavy - l.capacity).clamp(0.0, u.heavy);
            }
            let share = network::taken(l, u, rules);
            if share > r.fullest[l.mode].1 {
                r.fullest[l.mode] = (l.id.clone(), share);
            }
        }
        // Mean over the trips that begin or end in a state.
        let mut sums: std::collections::BTreeMap<u32, [f64; 2]> = Default::default();
        for (c, reach) in self.matrix.cells.iter().zip(&f.reach) {
            let (a, b) = self.matrix.pairs[c.pair];
            let all: f64 = c.trips.iter().sum();
            for n in [a, b] {
                let e = sums.entry(self.state[n]).or_default();
                e[0] += all;
                e[1] += all * reach.max(1e-9).ln() / self.rules.demand.elasticity.get();
            }
        }
        let reach = sums.iter().filter(|x| *x.0 > 0 && x.1[0] > 0.0);
        r.reach = reach.map(|(s, e)| (*s, (e[1] / e[0]).exp())).collect();
    }

    /// Travel while lines are closed: another way, another mode, or no trip.
    fn closures(
        &self,
        f: &Flow,
        s: &State,
        closed: &[(usize, f64, f64)],
        open: &[bool],
        r: &mut Report,
        hours_by: &mut [f64],
    ) {
        let d = &self.rules.demand;
        for (set, days) in network::sets(closed, self.rules.supply.most_sets.get()) {
            let mut now = open.to_vec();
            set.iter().for_each(|l| now[*l] = false);
            // Only pairs whose way uses a closed line.
            let hit: Vec<usize> = (0..self.matrix.pairs.len())
                .filter(|p| {
                    f.ways.iter().any(|w| {
                        let lines = w.lines(*p);
                        lines.iter().any(|l| set.contains(&usize::from(*l)))
                    })
                })
                .collect();
            if hit.is_empty() {
                continue;
            }
            let part = Part {
                pairs: hit.iter().map(|p| self.matrix.pairs[*p]).collect(),
                of: hit,
            };
            let ways = [ROAD, RAIL].map(|m| self.network.ways(m, &part.pairs, &f.hours, &now));
            let mut lost_hours = 0.0;
            for (i, c) in self.matrix.cells.iter().enumerate() {
                let Ok(k) = part.of.binary_search(&c.pair) else {
                    continue;
                };
                let least = |w: &Ways, k: usize| {
                    let trains = w.lines(k).iter();
                    let trains = trains.map(|l| self.network.lines[usize::from(*l)].own);
                    s.trains * trains.fold(f64::INFINITY, f64::min)
                };
                let offer = |w: &[Ways; 2], k: usize| Offer {
                    hours: [w[ROAD].timed(k, &f.hours), w[RAIL].timed(k, &f.hours)],
                    km: [w[ROAD].km[k], w[RAIL].km[k]],
                    trains: least(&w[RAIL], k),
                };
                let (a, b) = self.matrix.pairs[c.pair];
                let (before, after) = (offer(&f.ways, c.pair), offer(&ways, k));
                let old = demand::cost(c, a == b, &before, s.prices, d);
                let new = demand::cost(c, a == b, &after, s.prices, d);
                let (trips, _) = demand::respond(&f.trips[i], &old, &new, 0.0, d);
                let fewer: f64 = f.trips[i].iter().sum::<f64>() - trips.iter().sum::<f64>();
                r.lost += fewer * days / 1e3;
                let more = (0..3).map(|m| (trips[m] - f.trips[i][m]).max(0.0));
                r.switched += more.sum::<f64>() * days / 1e3;
                // A mode that had no way before has nobody who loses time.
                for m in (0..3).filter(|m| old[*m].is_finite()) {
                    // Who still travels this way loses the extra time, who does not half of it in value (rule of one half).
                    let extra = (new[m] - old[m]).clamp(0.0, MOST_LOSS);
                    if extra <= 0.0 {
                        continue;
                    }
                    let left = (f.trips[i][m] - trips[m]).max(0.0);
                    let hours = trips[m].min(f.trips[i][m]) * extra / 60.0 * days;
                    lost_hours += hours / 1e6;
                    r.cost_meur += (hours + 0.5 * left * extra / 60.0 * days)
                        * d.value_of_time.value[c.market]
                        / 1e6;
                }
            }
            r.closure_hours += lost_hours;
            for l in &set {
                hours_by[*l] += lost_hours / set.len() as f64;
            }
        }
    }

    /// Longer time on a slow line, as a part of the usual one. Weather that the record of passenger trains does not have (more than 30 cm of snow,
    /// extreme cold) costs them what it costs goods trains; so does the whole season on a line that met it once, because the freight reports the
    /// mean speed only.
    fn longer(&self, mode: usize, w: &Slow) -> f64 {
        let rules = &self.rules.weather;
        let longer = 1.0 / w.speed.max(0.05) - 1.0;
        let tested = mode == RAIL && w.capacity >= rules.tested.get() - 1e-9;
        longer
            * match w.weather {
                Weather::Snow if tested => rules.snow.get(),
                Weather::Heat if tested => rules.heat.get(),
                _ => 1.0,
            }
    }

    /// Longer time on slow lines (line, days, part of the usual time). Nobody changes the way for it.
    fn slow(&self, f: &Flow, slow: &[(usize, f64, f64)], r: &mut Report, hours_by: &mut [f64]) {
        for (l, days, longer) in slow {
            let hours = f.use_of[*l].persons * f.hours[*l] * longer * days / 1e6;
            r.slow_hours += hours;
            r.cost_meur += hours * self.mean_value_of_time();
            hours_by[*l] += hours;
        }
    }

    /// Million person-hours of those who come during a closure of `hours` and wait until it ends, but not longer than `wait_most`.
    fn waiting(&self, persons: f64, hours: f64) -> f64 {
        let wait = hours.min(self.rules.faults.wait_most.get());
        persons / 24.0 * wait * (hours - wait / 2.0) / 1e6
    }

    /// Who comes while a broken or buckled rail closes the line waits until it opens, but not longer than `wait_most`.
    fn faults(&self, f: &Flow, faults: &[Fault], r: &mut Report, hours_by: &mut [f64]) {
        for x in faults {
            let l = usize::from(x.line);
            r.faults[usize::from(x.buckle)] += 1;
            r.money.repair_faults += self.rules.faults.cost_eur.get() / 1e6;
            let hours = self.waiting(f.use_of[l].persons, x.hours);
            r.fault_hours += hours;
            r.cost_meur += hours * self.mean_value_of_time();
            hours_by[l] += hours;
        }
    }

    fn mean_value_of_time(&self) -> f64 {
        let v = self.rules.demand.value_of_time.value;
        v.iter().sum::<f64>() / v.len() as f64
    }

    /// Condition after the season, and the money of the lines at home.
    fn maintenance(&self, s: &mut State, open: &[bool], r: &mut Report) {
        let c = &self.rules.condition;
        let lines = &self.network.lines;
        let mut km = [0.0; 3];
        for (i, l) in lines.iter().enumerate().filter(|x| open[x.0]) {
            let m = c.paid.value[l.class];
            let new = s.condition[i] + (m - 1.0) / c.life_years.value[l.class] / 4.0;
            s.condition[i] = new.clamp(1e-3, 1.0);
            if !l.abroad {
                km[l.class] += l.km;
                r.condition[l.class] += l.km * s.condition[i];
            }
        }
        for (k, km) in km.into_iter().enumerate() {
            r.condition[k] /= km.max(1e-9);
            r.money.need[k] = c.need_meur.value[k] / 4.0;
            r.money.paid[k] = c.need_meur.value[k] / 4.0 * c.paid.value[k];
            r.money.backlog[k] = (1.0 - r.condition[k]) * c.value_meur.value[k];
        }
    }

    /// Sets [`Report::productivity`]: output follows the reach of the states against that of the first season in which this is called.
    /// `weight`: share of a state (code) in the value added.
    pub fn output(&self, s: &mut State, r: &mut Report, weight: &dyn Fn(u32) -> f64) {
        if s.reach.len() != r.reach.len() {
            s.reach = r.reach.iter().map(|x| x.1).collect();
        }
        let e = self.rules.productivity.elasticity.get();
        let sum: f64 = r
            .reach
            .iter()
            .zip(&s.reach)
            .map(|((state, now), then)| weight(*state) * ((now / then).powf(e) - 1.0))
            .sum();
        r.productivity = 1.0 + sum;
    }
}

/// The pairs that a closure touches, with their index in the matrix.
struct Part {
    pairs: Vec<(usize, usize)>,
    of: Vec<usize>,
}
