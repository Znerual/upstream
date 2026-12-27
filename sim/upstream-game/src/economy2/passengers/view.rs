//! Read-only views of the passenger travel for a map layer and for the window "Economy". Nothing here changes a state or draws a random number.
//!
//! **What a view must say** (`docs/research/mobility-model.md`, section 5).
//!
//! - Travellers from abroad are missing in the matrix: links to the border hold 0 to 20 % of the persons of their counts.
//! - The load of a line without a counting station is filled by a rule ([`LineView::counted`] is false) and is probably too high.
//! - The travel of the years before the base year grows too slowly against the record.
//! - A fault on a single line is drawn, not predicted.

use super::network::{Line, RAIL, Use, taken};
use super::{Drivers, Input, Passengers, State};

/// Seasons that [`State::past`] keeps: the last one and those back to the same season of the year before.
const KEPT: usize = 5;

/// A line at home or abroad, in the last season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineView<'a> {
    pub id: &'a str,
    pub rail: bool,
    /// The link of the freight graph, if it has one.
    pub link: Option<usize>,
    /// Places of the nodes in the graph.
    pub ends: (usize, usize),
    pub km: f64,
    pub abroad: bool,
    pub open: bool,
    /// It opened after the base year: no count stands behind its load, and a view shows a range.
    pub new: bool,
    /// The load of the base year is a count; else a rule filled it.
    pub counted: bool,
    /// Persons a day in both directions, of the matrix: without travellers from abroad.
    pub persons: f64,
    /// Cars a day in both directions, or passenger trains a day and direction; the same for lorries or goods trains.
    pub light: f64,
    pub heavy: f64,
    /// Share of the capacity in use.
    pub share: f64,
    /// Hours on the line with its load now, and in the base year.
    pub hours: f64,
    pub usual_hours: f64,
    /// 1 new, 0 worn out.
    pub condition: f64,
    pub days_closed: f64,
    pub days_slow: f64,
    /// Thousand person-hours lost by closures, slow days and faults.
    pub lost_kh: f64,
}

/// Bn person-km of a season by car, railway and other public transport.
pub type Km = [f64; 3];

/// The change of the travel against the same season of the year before, by cause; the parts add up to `now - before`. Each cause is set back in
/// this order, so what two causes do together counts for the first of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    pub now: Km,
    pub before: Km,
    /// Million trips.
    pub trips_now: Km,
    pub trips_before: Km,
    pub people_and_jobs: Km,
    pub income: Km,
    pub prices: Km,
    /// The national ticket: the model's own value, which the record does not prove ([`super::tickets`]).
    pub tickets: Km,
    /// The tickets of the states, likewise ([`super::state_tickets`]).
    pub state_tickets: Km,
    /// Trains offered in the country.
    pub trains: Km,
    /// The rest: new lines, other times of the lines by their traffic, and until the base year the after-effect of the pandemic.
    pub lines: Km,
}

impl Passengers {
    /// All lines after a season; empty before the first one.
    pub fn lines_view(&self, s: &State) -> Vec<LineView<'_>> {
        if s.traffic.len() != self.network.lines.len() {
            return Vec::new();
        }
        let lines = self.network.lines.iter().enumerate();
        lines
            .map(|(i, l)| {
                let open = s.felt[i] > 0.0;
                let [light, heavy] = if open { s.traffic[i] } else { [0.0; 2] };
                let u = Use {
                    own: light,
                    heavy,
                    persons: s.load[i],
                };
                let [days_closed, days_slow, lost] = s.trouble[i];
                LineView {
                    id: &l.id,
                    rail: l.mode == RAIL,
                    link: l.link,
                    ends: (l.a, l.b),
                    km: l.km,
                    abroad: l.abroad,
                    open,
                    new: self.is_new(l),
                    counted: l.counted,
                    persons: s.load[i],
                    light,
                    heavy,
                    share: taken(l, u, &self.rules.supply),
                    hours: if open { s.hours[i] } else { l.hours },
                    usual_hours: l.hours,
                    condition: s.condition[i],
                    days_closed,
                    days_slow,
                    lost_kh: lost * 1e3,
                }
            })
            .collect()
    }

    fn is_new(&self, l: &Line) -> bool {
        let base = self.rules.demand.base_year.get();
        l.opens.is_some_and(|(year, _)| year > base)
    }

    /// The lines at home that open with a season.
    pub fn opened_in(&self, year: i32, season: u32) -> Vec<&Line> {
        let lines = self.network.lines.iter();
        lines
            .filter(|l| !l.abroad && l.opens == Some((year, season)))
            .collect()
    }

    /// The line `id` with the season of its opening.
    pub fn line(&self, id: &str) -> Option<&Line> {
        self.network.lines.iter().find(|l| l.id == id)
    }

    /// Why the travel of the last season differs from that of a year before; `None` in the first year. `year` and `season` of the last season.
    /// It runs the choice of the travellers five or six times, so a view asks for it only when it is open.
    pub fn change(&self, s: &State, year: i32, season: u32) -> Option<Change> {
        let now = s.past.last().filter(|_| s.past.len() == KEPT)?;
        let before = &s.past[0];
        let ways = self.ways(&s.felt, &self.open(year, season));
        let mut d = now.clone();
        let mut last = self.km(&d, s, &ways);
        // What the travel loses when a cause goes back to its value of a year ago.
        let mut part = |set: &dyn Fn(&mut Drivers)| {
            set(&mut d);
            let km = self.km(&d, s, &ways);
            let less = std::array::from_fn(|m| last[m] - km[m]);
            last = km;
            less
        };
        let mut c = Change {
            now: now.km,
            before: before.km,
            trips_now: now.trips,
            trips_before: before.trips,
            people_and_jobs: part(&|d| {
                d.people.clone_from(&before.people);
                d.jobs.clone_from(&before.jobs);
            }),
            income: part(&|d| d.income = before.income),
            prices: part(&|d| {
                d.prices = super::Prices {
                    free: d.prices.free,
                    areas: d.prices.areas,
                    ..before.prices
                }
            }),
            tickets: if self.tickets.is_some() {
                part(&|d| {
                    // Inside a state with a ticket of its own the holders of both are one group: its change is that of the state tickets.
                    d.prices.free = before.prices.free;
                })
            } else {
                [0.0; 3]
            },
            state_tickets: if self.state_tickets.is_some() {
                part(&|d| d.prices.areas = before.prices.areas)
            } else {
                [0.0; 3]
            },
            trains: part(&|d| d.trains = before.trains),
            lines: [0.0; 3],
        };
        c.lines = std::array::from_fn(|m| {
            c.now[m]
                - c.before[m]
                - c.people_and_jobs[m]
                - c.income[m]
                - c.prices[m]
                - c.trains[m]
                - c.tickets[m]
                - c.state_tickets[m]
        });
        Some(c)
    }

    /// Person-km of a season with these drivers at the times that people know, bn.
    fn km(&self, d: &Drivers, s: &State, ways: &[super::Ways; 2]) -> Km {
        let of = |list: &[(u32, f64)], code: u32| {
            let own = list.iter().find(|x| x.0 == code);
            own.map_or(1.0, |x| x.1)
        };
        let grown = self.grown(
            &|c| of(&d.people, c),
            &|c| of(&d.jobs, c),
            d.income,
            d.after,
        );
        let cost = self.costs(ways, &s.felt, d.prices, d.trains);
        let (trips, _) = self.choice(&grown, &cost, d.trains);
        let mut km = [0.0; 3];
        for (c, t) in self.matrix.cells.iter().zip(&trips) {
            for m in 0..3 {
                km[m] += t[m] * c.km[m] * f64::from(super::SEASON_DAYS) / 1e9;
            }
        }
        km
    }

    /// Notes what moved the travel of a season; its results follow in [`State::past`] at the end of the season.
    pub(super) fn remember(&self, s: &mut State, x: &Input, r: &super::Report) {
        let mut codes = self.state.clone();
        codes.sort_unstable();
        codes.dedup();
        s.past.push(Drivers {
            people: codes.iter().map(|c| (*c, (x.people)(*c))).collect(),
            jobs: codes.iter().map(|c| (*c, (x.jobs)(*c))).collect(),
            income: x.income,
            prices: s.prices,
            trains: s.trains,
            after: self.after(x.year),
            trips: r.trips,
            km: r.km,
        });
        let old = s.past.len().saturating_sub(KEPT);
        s.past.drain(..old);
    }
}
