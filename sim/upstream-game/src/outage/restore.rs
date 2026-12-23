//! Restoration of the grid, hour by hour.
//!
//! Every state is one node. A dark state gets voltage from a black-start plant of its own, from a
//! live border or over a tie from a live state. States that hang together form an island; the
//! interconnected system is one of them. In every hour:
//!
//! 1. plants start, borders and ties bring voltage, islands of sufficient age are joined;
//! 2. supply of a live state: black-start plants, imports (ramped) and the plants that needed
//!    voltage (restart time and ramp of their class);
//! 3. the share `c` of the load that is switched on may rise by the pick-up rate of the event, in an island
//!    without the interconnected system by no more than `island_pickup_share_per_h` of the power of
//!    its running plants. Load that returns draws more than normal for a while (cold load);
//! 4. a maximum flow over the ties inside the islands decides how much of it can be fed: load that
//!    is on comes first, then the new load in equal rounds. Without enough supply, load is shed.
//!
//! The load not served is split by the reason that held it back ([`Limit`]); the parts add up.
//! Pick-up rate and preparation are drawn once per event from the spread of the recorded blackouts
//! ([`Pace`], [`super::recorded`]).
//!
//! Reactive power, frequency and protection are not modelled; their failures enter through the
//! chance of a failed start and the pick-up rate.

use super::params::{OutageParams, PlantKind, Start};
use crate::rng::next_f64;

/// Hourly values; the last one holds after the end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile(pub Vec<f64>);

impl Profile {
    pub fn constant(x: f64) -> Self {
        Self(vec![x])
    }

    pub fn at(&self, h: usize) -> f64 {
        self.0.get(h).or(self.0.last()).copied().unwrap_or_default()
    }
}

/// Line to a neighbouring country.
#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    pub neighbour: String,
    pub mw: f64,
    /// Hour from which the neighbour has voltage: 0 when it never lost it, infinite when it does not
    /// return.
    pub live_from_h: f64,
}

impl Border {
    fn live(&self, hour: f64) -> bool {
        hour >= self.live_from_h
    }
}

/// One state in the event.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub load_mw: Profile,
    pub run_of_river_mw: Profile,
    /// Wind and PV.
    pub variable_mw: Profile,
    pub thermal_mw: Profile,
    /// Storage plants that need voltage from outside, and their energy.
    pub storage_mw: f64,
    pub storage_mwh: f64,
    pub borders: Vec<Border>,
}

/// A plant that starts without the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub id: String,
    pub state: usize,
    pub kind: PlantKind,
    pub mw: f64,
    /// Energy at the start of the event; infinite without a storage limit.
    pub energy_mwh: f64,
}

/// Broken lines and substations of a state: share of its load cut off, back in a straight line
/// after twice the mean repair time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Damage {
    pub state: usize,
    pub share: f64,
    pub repair_h: f64,
}

impl Damage {
    fn at(&self, h: usize) -> f64 {
        self.share * (1.0 - h as f64 / (2.0 * self.repair_h)).max(0.0)
    }
}

/// The grid and what happened to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Situation {
    pub nodes: Vec<Node>,
    /// `(state, state, MW)`.
    pub ties: Vec<(usize, usize, f64)>,
    pub sources: Vec<Source>,
    /// States without voltage at hour 0.
    pub dark: Vec<bool>,
    pub damage: Vec<Damage>,
}

/// Why load was not served.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Limit {
    /// Lines or substations are broken.
    Damage,
    /// The operators find out what happened and prepare.
    Preparation,
    /// No voltage has reached the state.
    NoVoltage,
    /// The state is live; its load is switched on step by step.
    PickUp,
    /// The state runs in an island of its own, whose frequency allows small steps of load only.
    Island,
    /// Generation, imports or ties cannot feed more.
    Supply,
}

pub const LIMITS: [Limit; 6] = [
    Limit::Damage,
    Limit::Preparation,
    Limit::NoVoltage,
    Limit::PickUp,
    Limit::Island,
    Limit::Supply,
];

/// Where the voltage of an island comes from.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Origin {
    /// Black-start plant, index into [`Situation::sources`].
    Plant(usize),
    /// Neighbouring country.
    Border(String),
    /// State that never lost its voltage.
    LiveState(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum StepKind {
    /// First voltage in the state; `via`: the state it came through over a tie.
    Voltage { origin: Origin, via: Option<usize> },
    /// The island of the state was joined to that of `with` (`None`: to the interconnected system
    /// over a border).
    Joined { with: Option<usize> },
    /// All load is served to the share that counts as restored.
    Restored,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub hour: usize,
    pub state: usize,
    pub kind: StepKind,
}

/// What a black-start plant did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceLog {
    /// The reservoir held too little to start a grid.
    pub empty: bool,
    pub failed_starts: usize,
    pub started_h: Option<usize>,
    pub generated_mwh: f64,
}

/// Course of one state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Course {
    pub load_mw: Vec<f64>,
    pub served_mw: Vec<f64>,
    /// Extra demand of cold load, and generation in the state (imports included).
    pub cold_mw: Vec<f64>,
    pub supply_mw: Vec<f64>,
    /// Unserved energy by [`LIMITS`], MWh.
    pub unserved_by_mwh: [f64; 6],
}

impl Course {
    /// Share of the load served; 1 after the end of the event.
    pub fn share(&self, h: usize) -> f64 {
        match (self.served_mw.get(h), self.load_mw.get(h)) {
            (Some(s), Some(l)) if *l > 0.0 => s / l,
            _ => 1.0,
        }
    }

    pub fn unserved_mwh(&self) -> f64 {
        self.load_mw
            .iter()
            .zip(&self.served_mw)
            .map(|(l, s)| l - s)
            .sum()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Restoration {
    pub pace: Pace,
    pub hours: usize,
    /// All load was back within the horizon.
    pub complete: bool,
    pub states: Vec<Course>,
    pub steps: Vec<Step>,
    pub sources: Vec<SourceLog>,
}

impl Restoration {
    /// Share of the load of all states served in an hour.
    pub fn share(&self, h: usize) -> f64 {
        if h >= self.hours {
            return 1.0;
        }
        let sum = |f: fn(&Course) -> &Vec<f64>| self.states.iter().map(|s| f(s)[h]).sum::<f64>();
        let load = sum(|s| &s.load_mw);
        if load > 0.0 {
            sum(|s| &s.served_mw) / load
        } else {
            1.0
        }
    }

    /// First hour from which the share of all load stays at or above `x`, counted to its end.
    pub fn hours_to(&self, x: f64) -> usize {
        (0..self.hours)
            .rev()
            .find(|h| self.share(*h) < x)
            .map_or(0, |h| h + 1)
    }
}

/// Maximum flow between the states of the islands (augmenting shortest paths). Node `n` is the
/// source, `n + 1` the sink.
struct Flow {
    n: usize,
    residual: Vec<f64>,
    before: Vec<usize>,
    queue: Vec<usize>,
}

const TINY_MW: f64 = 1e-7;

impl Flow {
    fn new(n: usize) -> Self {
        Self {
            n,
            residual: vec![0.0; (n + 2) * (n + 2)],
            before: Vec::new(),
            queue: Vec::new(),
        }
    }

    fn add(&mut self, from: usize, to: usize, mw: f64) {
        self.residual[from * (self.n + 2) + to] += mw;
    }

    fn supply(&mut self, state: usize, mw: f64) {
        self.add(self.n, state, mw);
    }

    fn demand(&mut self, state: usize, mw: f64) {
        self.add(state, self.n + 1, mw);
    }

    /// Flow that entered at a state, and flow that was delivered there.
    fn supplied(&self, state: usize) -> f64 {
        self.residual[state * (self.n + 2) + self.n]
    }

    fn delivered(&self, state: usize) -> f64 {
        self.residual[(self.n + 1) * (self.n + 2) + state]
    }

    fn run(&mut self) {
        let m = self.n + 2;
        let (source, sink) = (self.n, self.n + 1);
        loop {
            self.before.clear();
            self.before.resize(m, usize::MAX);
            self.before[source] = source;
            self.queue.clear();
            self.queue.push(source);
            let mut next = 0;
            while next < self.queue.len() && self.before[sink] == usize::MAX {
                let a = self.queue[next];
                next += 1;
                for b in 0..m {
                    if self.before[b] == usize::MAX && self.residual[a * m + b] > TINY_MW {
                        self.before[b] = a;
                        self.queue.push(b);
                    }
                }
            }
            if self.before[sink] == usize::MAX {
                return;
            }
            let mut mw = f64::INFINITY;
            let mut b = sink;
            while b != source {
                let a = self.before[b];
                mw = mw.min(self.residual[a * m + b]);
                b = a;
            }
            b = sink;
            while b != source {
                let a = self.before[b];
                self.residual[a * m + b] -= mw;
                self.residual[b * m + a] += mw;
                b = a;
            }
        }
    }
}

/// Voltage of a state.
#[derive(Clone, Copy)]
struct Live {
    since: usize,
    /// 0: the interconnected system; `1 + i`: started by source `i`.
    island: usize,
}

/// Share of the power that a plant class gives `hours` after the return of voltage.
fn ramp(s: Start, hours: f64) -> f64 {
    let t = hours - s.restart_h;
    if t < 0.0 {
        0.0
    } else if s.ramp_h > 0.0 {
        ((t + 1.0) / (s.ramp_h + 1.0)).min(1.0)
    } else {
        1.0
    }
}

/// How fast the operators bring back the load in this event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace {
    /// Hours before plants and borders are switched.
    pub preparation_h: f64,
    pub pickup_share_per_h: f64,
    pub import_ramp_share_per_h: f64,
}

/// Share of the lost load whose return ends the recorded delay ([`super::recorded`]).
const FIRST_LOAD: f64 = 0.05;

impl Pace {
    /// Pace at the given deviations (in standard deviations) of the pick-up rate and the delay.
    pub fn at(p: &OutageParams, sit: &Situation, rate: f64, delay: f64) -> Self {
        let dark = || (0..sit.nodes.len()).filter(|s| sit.dark[*s]);
        let lost_mw: f64 = dark().map(|s| sit.nodes[s].load_mw.at(0)).sum();
        let live = dark().count() < sit.nodes.len()
            || sit
                .nodes
                .iter()
                .flat_map(|n| &n.borders)
                .any(|b| b.mw > 0.0 && b.live_from_h <= 0.0);
        let pickup = p.pickup_share_per_h.value.at(lost_mw, live, rate).min(1.0);
        // The recorded delay holds the switching of the first line and the first load as well.
        let first = p.first_load_h.value.at(lost_mw, live, delay);
        Self {
            preparation_h: (first - p.border_delay_h.value - FIRST_LOAD / pickup).max(0.0),
            pickup_share_per_h: pickup,
            import_ramp_share_per_h: p.import_ramp_factor.value * pickup,
        }
    }

    /// Draws the pace of an event. An outage without a dark state draws nothing.
    pub fn draw(p: &OutageParams, sit: &Situation, seed: &mut u64) -> Self {
        if !sit.dark.contains(&true) {
            return Self::at(p, sit, 0.0, 0.0);
        }
        // Two independent normal numbers (Box and Muller).
        let radius = (-2.0 * (1.0 - next_f64(seed)).ln()).sqrt();
        let angle = std::f64::consts::TAU * next_f64(seed);
        Self::at(p, sit, radius * angle.cos(), radius * angle.sin())
    }
}

/// Runs the restoration from hour 0 of the event.
pub fn restore(p: &OutageParams, sit: &Situation, seed: &mut u64) -> Restoration {
    let pace = Pace::draw(p, sit, seed);
    restore_at(p, sit, pace, seed)
}

/// Runs the restoration with a given pace; the seed decides the starts of the plants.
pub fn restore_at(p: &OutageParams, sit: &Situation, pace: Pace, seed: &mut u64) -> Restoration {
    let n = sit.nodes.len();
    let follow = &p.follower.value;
    let cold = &p.cold_load.value;
    let preparation = pace.preparation_h;
    let horizon = p.horizon_h.value as usize;
    let mut live: Vec<Option<Live>> = sit
        .dark
        .iter()
        .map(|d| {
            (!d).then_some(Live {
                since: 0,
                island: 0,
            })
        })
        .collect();
    let mut origin: Vec<Option<Origin>> = (0..n)
        .map(|s| (!sit.dark[s]).then_some(Origin::LiveState(s)))
        .collect();
    // First hour of the imports by state.
    let mut import_since: Vec<Option<usize>> = vec![None; n];
    let mut out = Restoration {
        pace,
        states: vec![Course::default(); n],
        sources: vec![SourceLog::default(); sit.sources.len()],
        ..Default::default()
    };
    let mut energy: Vec<f64> = sit.sources.iter().map(|s| s.energy_mwh).collect();
    let mut storage: Vec<f64> = sit.nodes.iter().map(|s| s.storage_mwh).collect();
    let mut attempt: Vec<f64> = sit
        .sources
        .iter()
        .map(|s| preparation + p.start_h.value[&s.kind])
        .collect();
    let damage_at = |s: usize, h: usize| -> f64 {
        let all: f64 = sit
            .damage
            .iter()
            .filter(|d| d.state == s)
            .map(|d| d.at(h))
            .sum();
        all.min(1.0)
    };
    let mut on: Vec<f64> = (0..n)
        .map(|s| {
            if sit.dark[s] {
                0.0
            } else {
                1.0 - damage_at(s, 0)
            }
        })
        .collect();
    let mut extra = vec![0.0; n];
    let mut restored = vec![false; n];
    let event = |h: usize, state: usize, kind: StepKind, steps: &mut Vec<Step>| {
        steps.push(Step {
            hour: h,
            state,
            kind,
        });
    };

    for h in 0..horizon {
        let now = h as f64;
        let before = live.clone();
        // Black-start plants. With voltage from outside a plant needs no black start.
        for (i, s) in sit.sources.iter().enumerate() {
            let log = &mut out.sources[i];
            if log.started_h.is_some() || now < attempt[i] {
                continue;
            }
            let has_voltage = before[s.state].is_some();
            if !has_voltage {
                if energy[i] < p.min_start_hours.value * s.mw {
                    log.empty = true;
                    continue;
                }
                if next_f64(seed) >= p.start_success.value[&s.kind] {
                    log.failed_starts += 1;
                    attempt[i] = now + p.retry_h.value.max(1.0);
                    continue;
                }
            }
            log.started_h = Some(h);
            if live[s.state].is_none() {
                live[s.state] = Some(Live {
                    since: h,
                    island: 1 + i,
                });
                origin[s.state] = Some(Origin::Plant(i));
                let kind = StepKind::Voltage {
                    origin: Origin::Plant(i),
                    via: None,
                };
                event(h, s.state, kind, &mut out.steps);
            }
        }
        // Borders.
        for (s, node) in sit.nodes.iter().enumerate() {
            if import_since[s].is_some() || now < preparation + p.border_delay_h.value {
                continue;
            }
            let Some(b) = node.borders.iter().find(|b| b.live(now) && b.mw > 0.0) else {
                continue;
            };
            match live[s] {
                None => {
                    live[s] = Some(Live {
                        since: h,
                        island: 0,
                    });
                    origin[s] = Some(Origin::Border(b.neighbour.clone()));
                    let kind = StepKind::Voltage {
                        origin: Origin::Border(b.neighbour.clone()),
                        via: None,
                    };
                    event(h, s, kind, &mut out.steps);
                    import_since[s] = Some(h);
                }
                Some(l) if l.island == 0 => import_since[s] = Some(h),
                Some(l) if now >= l.since as f64 + p.sync_h.value => {
                    merge(&mut live, l.island, 0);
                    event(h, s, StepKind::Joined { with: None }, &mut out.steps);
                    import_since[s] = Some(h);
                }
                Some(_) => {}
            }
        }
        // Ties: voltage for the next state, then islands that have run long enough.
        for &(a, b, mw) in &sit.ties {
            if mw <= 0.0 {
                continue;
            }
            for (from, to) in [(a, b), (b, a)] {
                let (Some(f), None) = (before[from], live[to]) else {
                    continue;
                };
                // A state that never went dark waits for the preparation as well.
                let ready = if sit.dark[from] {
                    f.since as f64 + p.tie_h.value
                } else {
                    preparation
                };
                if now >= ready {
                    let island = live[from].map_or(f.island, |l| l.island);
                    live[to] = Some(Live { since: h, island });
                    origin[to] = origin[from].clone();
                    let kind = StepKind::Voltage {
                        origin: origin[from].clone().unwrap_or(Origin::LiveState(from)),
                        via: Some(from),
                    };
                    event(h, to, kind, &mut out.steps);
                }
            }
            if let (Some(x), Some(y)) = (live[a], live[b]) {
                let age = |l: Live| l.island == 0 || now >= l.since as f64 + p.sync_h.value;
                if x.island != y.island && age(x) && age(y) {
                    // The interconnected system keeps its name.
                    merge(&mut live, x.island.max(y.island), x.island.min(y.island));
                    event(h, a, StepKind::Joined { with: Some(b) }, &mut out.steps);
                }
            }
        }

        // Supply of the live states, storage apart.
        let mut flow = Flow::new(n);
        let mut firm = vec![0.0; n];
        let mut stored = vec![0.0; n];
        let mut from_source = vec![0.0; sit.sources.len()];
        let mut from_storage = vec![0.0; n];
        for (s, node) in sit.nodes.iter().enumerate() {
            let Some(l) = live[s] else { continue };
            if !sit.dark[s] {
                // Still part of the interconnected system: feeds itself and what its ties carry.
                let ties: f64 = sit
                    .ties
                    .iter()
                    .filter(|t| t.0 == s || t.1 == s)
                    .map(|t| t.2)
                    .sum();
                firm[s] = node.load_mw.at(h) + ties;
                continue;
            }
            let t = now - l.since as f64;
            firm[s] = node.run_of_river_mw.at(h) * ramp(follow.run_of_river, t)
                + node.variable_mw.at(h) * ramp(follow.variable, t)
                + node.thermal_mw.at(h) * ramp(follow.thermal, t);
            if let Some(since) = import_since[s] {
                let share = pace.import_ramp_share_per_h * (now - since as f64 + 1.0);
                let mw: f64 = node
                    .borders
                    .iter()
                    .filter(|b| b.live(now))
                    .map(|b| b.mw)
                    .sum();
                firm[s] += mw * share.min(1.0);
            }
            from_storage[s] = (node.storage_mw * ramp(follow.storage, t)).min(storage[s]);
            stored[s] = from_storage[s];
        }
        for (i, s) in sit.sources.iter().enumerate() {
            if out.sources[i].started_h.is_some() {
                from_source[i] = s.mw.min(energy[i]);
                if s.kind.has_storage() {
                    stored[s.state] += from_source[i];
                } else {
                    firm[s.state] += from_source[i];
                }
            }
        }
        for &(a, b, mw) in &sit.ties {
            if let (Some(x), Some(y)) = (live[a], live[b])
                && x.island == y.island
            {
                flow.add(a, b, mw);
                flow.add(b, a, mw);
            }
        }

        // Load that is on, first without the storages; then the new load in rounds.
        let cold_share = cold.extra * (now / cold.full_after_h).min(1.0);
        let mut base = vec![0.0; n];
        let mut wish = vec![0.0; n];
        let mut target = vec![0.0; n];
        for (s, node) in sit.nodes.iter().enumerate() {
            let load = node.load_mw.at(h);
            let limit = 1.0 - damage_at(s, h);
            on[s] = on[s].min(limit);
            base[s] = on[s] * load + extra[s];
            target[s] = if live[s].is_some() {
                (on[s] + pace.pickup_share_per_h).min(limit)
            } else {
                0.0
            };
            // Load behind repaired lines returns with the repair, not with the switching plan.
            if !sit.dark[s] {
                target[s] = limit;
            }
        }
        // An island without the interconnected system takes new load in steps that its running
        // plants can hold.
        let mut held = vec![0.0; n];
        for s in 0..n {
            let Some(island) = live[s].map(|l| l.island).filter(|i| *i != 0) else {
                continue;
            };
            let (mut running, mut asked) = (0.0, 0.0);
            for k in (0..n).filter(|k| live[*k].is_some_and(|l| l.island == island)) {
                running += firm[k] + stored[k];
                asked += (target[k] - on[k]).max(0.0) * sit.nodes[k].load_mw.at(h);
            }
            let room = p.island_pickup_share_per_h.value * running;
            if asked > room {
                held[s] = (target[s] - on[s]).max(0.0) * (1.0 - room / asked);
            }
        }
        for (s, node) in sit.nodes.iter().enumerate() {
            target[s] -= held[s];
            wish[s] = (target[s] - on[s]).max(0.0) * node.load_mw.at(h) * (1.0 + cold_share);
            flow.supply(s, firm[s]);
            flow.demand(s, base[s]);
        }
        flow.run();
        for (s, mw) in stored.iter().enumerate() {
            flow.supply(s, *mw);
        }
        flow.run();
        const ROUNDS: usize = 4;
        for _ in 0..ROUNDS {
            for (s, mw) in wish.iter().enumerate() {
                flow.demand(s, mw / ROUNDS as f64);
            }
            flow.run();
        }

        // What was served, and why not the rest.
        for (s, node) in sit.nodes.iter().enumerate() {
            let load = node.load_mw.at(h);
            let got = flow.delivered(s);
            // Fully fed within the rounding of the flow.
            let short = base[s] + wish[s] - got;
            if short <= 1e-5 * (1.0 + load) {
                on[s] = on[s].max(target[s]);
            } else if got >= base[s] {
                on[s] += (got - base[s]) / (load * (1.0 + cold_share)).max(TINY_MW);
            } else if base[s] > 0.0 {
                on[s] *= got / base[s];
            }
            let served = on[s] * load;
            let c = &mut out.states[s];
            c.load_mw.push(load);
            c.served_mw.push(served);
            c.cold_mw.push((got - served).max(0.0));
            c.supply_mw.push(flow.supplied(s));
            extra[s] = (got - served).max(0.0) * (-1.0 / cold.decay_h).exp();

            let mut rest = (load - served).max(0.0);
            let mut take = |k: usize, mw: f64, rest: &mut f64| {
                let x = mw.clamp(0.0, *rest);
                c.unserved_by_mwh[k] += x;
                *rest -= x;
            };
            take(0, damage_at(s, h) * load, &mut rest);
            if live[s].is_none() {
                let k = if now < preparation { 1 } else { 2 };
                take(k, f64::INFINITY, &mut rest);
            } else {
                take(5, target[s] * load - served, &mut rest);
                take(4, held[s] * load, &mut rest);
                take(3, f64::INFINITY, &mut rest);
            }
            if !restored[s] && on[s] >= p.restored_share.value {
                restored[s] = true;
                if sit.dark[s] || sit.damage.iter().any(|d| d.state == s) {
                    event(h, s, StepKind::Restored, &mut out.steps);
                }
            }

            // Storage gives what the other sources of the state could not.
            let mut need = (flow.supplied(s) - firm[s]).max(0.0);
            let total = stored[s];
            if total > 0.0 {
                need = need.min(total);
                storage[s] = (storage[s] - from_storage[s] * need / total).max(0.0);
            }
            for (i, src) in sit.sources.iter().enumerate() {
                if src.state != s || from_source[i] <= 0.0 {
                    continue;
                }
                let mwh = if src.kind.has_storage() {
                    from_source[i] * need / total.max(TINY_MW)
                } else {
                    from_source[i] * (flow.supplied(s) / firm[s].max(TINY_MW)).min(1.0)
                };
                energy[i] = (energy[i] - mwh).max(0.0);
                out.sources[i].generated_mwh += mwh;
            }
        }
        out.hours = h + 1;
        if on.iter().all(|c| *c >= 1.0 - 1e-6) {
            out.complete = true;
            break;
        }
    }
    out
}

fn merge(live: &mut [Option<Live>], from: usize, to: usize) {
    for l in live.iter_mut().flatten() {
        if l.island == from {
            l.island = to;
        }
    }
}
