//! Trips between the nodes: a recorded base year and what changes them.
//!
//! **Base year** (`pairs.csv`): trips a mean day by pair of nodes, market (work and education, other daily trips, trips of 100 km and more) and
//! mode (car, railway, other public transport). Totals of the country and the states are recorded, single pairs mostly follow a rule.
//!
//! **Change.** Mode `m` of a pair has the generalised cost `g` in minutes. With the shares `s` of the base year and
//! `w = (g / g_base)^-elasticity` the pair gets `(sum s w)^new_trips` times its trips, shared out by `s w`. People, jobs and income change the
//! trips on top. The constants are from the literature; a test on natural experiments is in `docs/research/mobility-model.md`.

use super::super::csv::Csv;
use super::super::transport::graph::Graph;
use super::rules::DemandRules;
use super::tickets::mixed;

pub const CAR: usize = 0;
pub const TRAIN: usize = 1;
pub const TRANSIT: usize = 2;

pub const MARKETS: [&str; 3] = ["work", "other", "long"];
const WORK: usize = 0;
const LONG: usize = 2;

/// Minutes beside the ride: to the car and parking; to the station and back; to the bus with its waiting time.
const CAR_ACCESS: f64 = 10.0;
const RAIL_ACCESS: f64 = 25.0;
const TRANSIT_ACCESS: f64 = 25.0;
/// Ride of a train inside a node with its waiting time, minutes.
const RAIL_INSIDE: f64 = 40.0;
/// Speeds, km/h.
const CAR_INSIDE_KMH: f64 = 30.0;
const TRANSIT_INSIDE_KMH: f64 = 20.0;
const TRANSIT_KMH: f64 = 35.0;
/// Hours of service of a day, and the longest wait that counts, minutes.
const SERVICE_HOURS: f64 = 18.0;
const MOST_WAIT: f64 = 30.0;

/// Trips of a market between two nodes on a mean day of the base year, both directions together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub market: usize,
    /// Index in [`Matrix::pairs`].
    pub pair: usize,
    pub trips: [f64; 3],
    pub km: [f64; 3],
    /// Place of the state that both ends lie in, in [`super::state_tickets::StateTickets::areas`]; only with the state tickets.
    pub area: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    /// Nodes of the pairs, sorted.
    pub pairs: Vec<(usize, usize)>,
    pub cells: Vec<Cell>,
}

/// Nodes, market, trips by mode and their mean km.
pub type Row = ((usize, usize), usize, [f64; 3], [f64; 3]);

impl Matrix {
    pub fn parse(graph: &Graph, text: &str) -> Result<Self, String> {
        let t = Csv::parse("passengers/pairs.csv", text)?;
        let (market, from, to) = (t.column("market")?, t.column("from")?, t.column("to")?);
        let columns = ["car", "rail", "transit", "car_km", "rail_km", "transit_km"]
            .map(|c| t.numbers(c))
            .into_iter()
            .collect::<Result<Vec<_>, String>>()?;
        let rows = (0..t.len())
            .map(|r| {
                let name = t.text(r, market);
                let market = MARKETS
                    .iter()
                    .position(|m| *m == name)
                    .ok_or(format!("passengers/pairs.csv: unknown market {name:?}"))?;
                let (a, b) = (graph.node(t.text(r, from))?, graph.node(t.text(r, to))?);
                Ok((
                    (a.min(b), a.max(b)),
                    market,
                    std::array::from_fn(|m| columns[m][r]),
                    std::array::from_fn(|m| columns[3 + m][r]),
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self::new(rows))
    }

    pub fn new(rows: Vec<Row>) -> Self {
        let mut pairs: Vec<_> = rows.iter().map(|r| r.0).collect();
        pairs.sort_unstable();
        pairs.dedup();
        let cells = rows
            .into_iter()
            .map(|(p, market, trips, km)| Cell {
                market,
                pair: pairs.binary_search(&p).unwrap(),
                trips,
                km,
                area: None,
            })
            .collect();
        Self { pairs, cells }
    }
}

/// Real prices against the base year.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prices {
    pub fuel: f64,
    pub fare: f64,
    /// Shares of the daily and of the long travel that pay no fare ([`super::tickets`]); absent from the save without a ticket.
    #[serde(default, skip_serializing_if = "nobody")]
    pub free: [f64; 2],
    /// The same inside the states, with the holders of their tickets ([`super::state_tickets`]); absent from the save without them.
    #[serde(default, skip_serializing_if = "no_state")]
    pub areas: Areas,
}

/// Values by state and market; a fixed number keeps [`Prices`] a plain value.
pub type Areas = [[f64; 2]; MOST_AREAS];
pub const MOST_AREAS: usize = 16;

fn no_state(areas: &Areas) -> bool {
    areas.iter().all(nobody)
}

fn nobody(free: &[f64; 2]) -> bool {
    *free == [0.0; 2]
}

impl Default for Prices {
    fn default() -> Self {
        Self {
            fuel: 1.0,
            fare: 1.0,
            free: [0.0; 2],
            areas: [[0.0; 2]; MOST_AREAS],
        }
    }
}

/// What the network offers a pair: hours and km by road and railway, and the trains a day on the line with the fewest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub hours: [f64; 2],
    pub km: [f64; 2],
    pub trains: f64,
}

/// Place in [`Prices::free`] of a mode in a market. Only the railway has a figure for long trips.
pub fn free_market(market: usize, mode: usize) -> usize {
    usize::from(market == LONG && mode == TRAIN)
}

/// Generalised cost of a cell by mode, minutes; infinite without a way.
pub fn cost(cell: &Cell, inside: bool, o: &Offer, p: Prices, r: &DemandRules) -> [f64; 3] {
    let legs = legs(cell, inside, o, p, r);
    std::array::from_fn(|m| {
        let (time, money) = legs[m];
        let free = match m {
            CAR => 0.0,
            _ => {
                let own = cell.area.map_or(p.free, |a| p.areas[usize::from(a)]);
                own[free_market(cell.market, m)]
            }
        };
        if time.is_finite() {
            mixed(time, money, free, r.elasticity.get())
        } else {
            f64::INFINITY
        }
    })
}

/// Time with access and waiting, and money at the value of time, by mode, minutes.
pub fn legs(cell: &Cell, inside: bool, o: &Offer, p: Prices, r: &DemandRules) -> [(f64, f64); 3] {
    let k = cell.market;
    let per_eur = 60.0 / r.value_of_time.value[k];
    let car_eur = r.car_eur_km.get() * p.fuel / r.occupants.value[k];
    let fare = r.fare_eur_km.get() * p.fare;
    if inside {
        let km = cell.km;
        return [
            (
                km[CAR] / CAR_INSIDE_KMH * 60.0 + CAR_ACCESS,
                km[CAR] * car_eur * per_eur,
            ),
            (RAIL_INSIDE, km[TRAIN] * fare * per_eur),
            (
                km[TRANSIT] / TRANSIT_INSIDE_KMH * 60.0 + TRANSIT_ACCESS,
                km[TRANSIT] * fare * per_eur,
            ),
        ];
    }
    let wait = (0.5 * SERVICE_HOURS * 60.0 / o.trains.max(1e-9)).min(MOST_WAIT);
    [
        (60.0 * o.hours[0] + CAR_ACCESS, o.km[0] * car_eur * per_eur),
        (
            60.0 * o.hours[1] + RAIL_ACCESS + wait,
            o.km[1] * fare * per_eur,
        ),
        (
            o.km[0] / TRANSIT_KMH * 60.0 + TRANSIT_ACCESS,
            o.km[0] * fare * per_eur,
        ),
    ]
}

/// Trips after a change of the cost, and `sum s w` of the pair, 1 without a change. A mode that loses its way loses its trips. Where a first
/// railway comes, its share follows from the cars: `first` times the weight of its cost against the car ([`first_railway`]).
pub fn respond(
    trips: &[f64; 3],
    before: &[f64; 3],
    now: &[f64; 3],
    first: f64,
    r: &DemandRules,
) -> ([f64; 3], f64) {
    let all: f64 = trips.iter().sum();
    if all <= 0.0 {
        return (*trips, 1.0);
    }
    let part: [f64; 3] = std::array::from_fn(|m| {
        if m == TRAIN && !before[m].is_finite() && now[m].is_finite() {
            return trips[CAR] / all * first * (now[m] / before[CAR]).powf(-r.elasticity.get());
        }
        let w = if !before[m].is_finite() || before[m] == now[m] {
            1.0
        } else if now[m].is_finite() {
            (now[m] / before[m]).powf(-r.elasticity.get())
        } else {
            0.0
        };
        trips[m] / all * w
    });
    let x: f64 = part.iter().sum();
    if x <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    let total = all * x.powf(r.new_trips.get());
    (part.map(|p| total * p / x), x)
}

/// Railway trips for a car trip at equal cost, by market: from the pairs between nodes whose railway takes at most `usable` times the car time.
/// `hours` by cell: car and railway.
pub fn first_railway(
    cells: &[Cell],
    cost: &[[f64; 3]],
    hours: &[[f64; 2]],
    r: &DemandRules,
) -> [f64; 3] {
    let mut sums = [[0.0; 2]; 3];
    for ((c, g), h) in cells.iter().zip(cost).zip(hours) {
        if h[0] > 0.0 && h[1] <= r.usable.get() * h[0] {
            sums[c.market][0] += c.trips[TRAIN];
            sums[c.market][1] += c.trips[CAR] * (g[TRAIN] / g[CAR]).powf(-r.elasticity.get());
        }
    }
    sums.map(|s| if s[1] > 0.0 { s[0] / s[1] } else { 0.0 })
}

/// Railway trips of a pair whose way in the network takes more than `elsewhere` times the car time, or that has none, ride on lines that are
/// not in the network (a node stands for a whole region). They count as other public transport; what the network may carry is the share by its cost.
pub fn ride_elsewhere(
    cells: &mut [Cell],
    cost: &[[f64; 3]],
    hours: &[[f64; 2]],
    first: [f64; 3],
    r: &DemandRules,
) {
    for ((c, g), h) in cells.iter_mut().zip(cost).zip(hours) {
        if h[0] <= 0.0 || h[1] <= r.elsewhere.get() * h[0] {
            continue;
        }
        let by_cost = if g[TRAIN].is_finite() {
            c.trips[CAR] * first[c.market] * (g[TRAIN] / g[CAR]).powf(-r.elasticity.get())
        } else {
            0.0
        };
        let moved = (c.trips[TRAIN] - by_cost).max(0.0);
        let all = c.trips[TRANSIT] + moved;
        if moved > 0.0 {
            c.km[TRANSIT] = (c.trips[TRANSIT] * c.km[TRANSIT] + moved * c.km[TRAIN]) / all;
            c.trips[TRANSIT] = all;
            c.trips[TRAIN] -= moved;
        }
    }
}

/// Growth of the trips of a cell against the base year: a commuter for every job, other trips with the people, both at the two ends; and income
/// per head.
pub fn growth(
    cell: &Cell,
    ends: (usize, usize),
    people: &[f64],
    jobs: &[f64],
    income: f64,
    r: &DemandRules,
) -> f64 {
    let (a, b) = ends;
    let size = if cell.market == WORK {
        (jobs[a] * jobs[b]).sqrt()
    } else {
        (people[a] * people[b]).sqrt()
    };
    size * income
        .min(r.income_most.get())
        .powf(r.income.value[cell.market])
}
