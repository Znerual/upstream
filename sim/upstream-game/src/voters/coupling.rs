//! The elections of the game by the frozen voter model (`docs/modules/politics-voters.md`, sections 16 and 17).
//!
//! **Behind a switch, off by default** (`[coupling] elections` in `voters.toml` of the region). The state [`State`] is made at the start
//! of a new campaign with politics ([`begin`]) and only then: a campaign without it, so every older save, keeps the one draw of
//! `[election]`. The record gives the start; every later election is drawn, also in the years of the record, because the true results
//! would tell the player years ahead when the office is lost. All draws come from a stream of its own.
//!
//! The model gives a forecast from the last result (`panel::predict`), lets camps vanish and enter and adds the chance
//! (`entry::draw`). The player's water policy is one more cause, small by rule ([`Rules::water`]).

use std::path::Path;

use serde::Deserialize;

use super::entry::{self, Camp, Rule};
use super::founding::{self, Choice, Own, Split, SplitRule};
use super::model::{self, CAMPS, FLOOR, Government, JUDGED, N, Shares};
use super::names::{self, Name};
use super::panel::{self, Case, Frozen, HALVES, SIX, Spread};
use super::persons::{self, Person};
use super::president::{self, President};
use super::rules::{Election, Voters};
use super::seventh::Moving;
use super::{PER, Range, STREAM, date, normal, quarter, regions};
use crate::data::Config;
use crate::economy2::csv::Csv;
use crate::economy2::{self, estimate::quantile, rules::Sourced};
use crate::politics::office;
use crate::politics::tables::CampDef;
use crate::politics::{PLAYER, Role};
use crate::rng;
use crate::state::{CountryState, SEASONS_PER_YEAR};

/// Index of the player's own list behind the camps of the record, and the number of lists.
pub const OWN: usize = N;
pub const LISTS: usize = N + 1;
/// Shares of all votes by camp, the player's own list last; sum 1.
pub type Votes = [f64; LISTS];
/// Share from which a list counts as standing: below it the record of the model has no lists.
pub const SMALL: f64 = 0.01;
/// Share of the votes below which a camp has no list any more.
const GONE: f64 = 0.002;
/// Last year of the estimate: the deviation of the chance has grown per decade in the data, and nothing says that it goes on.
const LAST_YEAR: f64 = 2023.0;
/// Largest part of the votes that changed the camp at one of the 403 elections of the choice set (Bulgaria 2009), and how often it is
/// drawn before the forecast stands.
const LARGEST_MOVE: f64 = 0.45;
const AGAIN: u32 = 20;
/// Draws for the chances that the start of a campaign shows.
const TRIES: u64 = 400;
/// First state elections in the errors of the states, as in the estimate.
const STATES_FROM: i32 = 1986;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecondRound {
    pub pull: f64,
    pub deviation: f64,
}

/// `regions/common/voters_coupling.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Logarithm of the player's share at an approval of the water policy of 100, its negative at 0.
    pub water: Sourced<f64>,
    /// Chance that the largest party leads the next government.
    pub lead: Sourced<f64>,
    pub draws: Sourced<usize>,
    /// Part of the voters of a split that comes from its origin, least and most.
    pub origin: Sourced<[f64; 2]>,
    pub second_round: Sourced<SecondRound>,
    /// Last national share from which a party has a candidate for the President.
    pub candidate: Sourced<f64>,
    pub partners_before: Sourced<f64>,
    pub campaign: Sourced<office::CampaignRules>,
    pub motion: Sourced<office::MotionRules>,
    pub government: Sourced<office::GovernmentRules>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Positions {
    party: Vec<CampDef>,
}

/// The frozen model with the tables of the coupling.
#[derive(Clone, Debug)]
pub struct Tables {
    pub model: Frozen,
    pub rule: Rule,
    pub rules: Rules,
    pub splits: Vec<Split>,
    pub split: SplitRule,
    pub persons: Vec<Person>,
    /// What the parties were called at a time.
    pub names: Vec<Name>,
    pub parties: Vec<CampDef>,
    /// Seats of the national parliament by election of the record.
    pub seats: Vec<((i32, u32), [u32; N])>,
    /// Forecast of a candidate under test in place of `model`; never read from a table, so the game has none.
    pub candidate: Option<Moving>,
}

impl Tables {
    /// Reads the tables; `None` for a region without positions of its parties.
    pub fn read(common: &Path, folder: &Path) -> Result<Option<Self>, String> {
        if !folder.join("positions.toml").exists() {
            return Ok(None);
        }
        let text = |p: std::path::PathBuf| {
            std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
        };
        fn toml_of<T: serde::de::DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
            toml::from_str(text).map_err(|e| format!("{name}: {e}"))
        }
        let common = |name: &str| text(common.join(name));
        let positions: Positions =
            toml_of("positions.toml", &text(folder.join("positions.toml"))?)?;
        let csv = Csv::parse("seats.csv", &text(folder.join("seats.csv"))?)?;
        let seats = (0..csv.len())
            .map(|r| {
                let mut n = [0; N];
                for (n, c) in n.iter_mut().zip(CAMPS) {
                    *n = csv.number(r, csv.column(c)?)? as u32;
                }
                Ok((super::rules::date(csv.text(r, 0))?, n))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let splits = founding::parse(&text(folder.join("splits.csv"))?)?;
        Ok(Some(Self {
            model: toml_of("voters_panel.toml", &common("voters_panel.toml")?)?,
            rule: toml_of("voters_entry.toml", &common("voters_entry.toml")?)?,
            rules: toml_of("voters_coupling.toml", &common("voters_coupling.toml")?)?,
            split: founding::fit(&splits),
            splits,
            persons: persons::parse(&text(folder.join("persons.csv"))?)?,
            names: names::parse(&text(folder.join("names.csv"))?)?,
            parties: positions.party,
            seats,
            candidate: None,
        }))
    }
}

/// What an area remembers of its elections.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Track {
    /// Quarters (year x 4 + season) of the last and of the next regular election.
    pub last: i32,
    pub next: i32,
    /// Last result among the camps of the record; sum 1.
    pub base: Shares,
    /// Weighted sum of the results and sum of the weights, for the own mean.
    sum: Shares,
    weight: f64,
    /// Elections in a row with votes, and whether the camp ever had any.
    stood: [u32; N],
    ever: [bool; N],
    /// Sums of squares and numbers of the past changes and errors (units of `p (1 - p)`).
    changes: (f64, f64),
    errors: (f64, f64),
    /// Families abroad and shares in the nation at the last election.
    tide: Shares,
    nation: Shares,
    elections: u32,
    pub government: Government,
}

/// What persists between seasons (`CountryState::elections`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    rng: u64,
    /// By area, the nation first. The government of the nation is that of `CountryState::politics`.
    pub tracks: Vec<Track>,
    /// The player's party: index of the camp, or [`OWN`].
    pub party: usize,
    pub own: Option<Own>,
    /// Seats of the national parliament at the last election.
    pub chamber: u32,
    pub president: Option<President>,
    tide: Shares,
    /// Output and unemployment of the last five seasons, oldest first, and the last inflation.
    output: Vec<f64>,
    unemployment: Vec<f64>,
    inflation: f64,
    /// Elections since the start.
    pub held: Vec<Held>,
    pub presidents: Vec<president::Held>,
    /// Who ran the water administration, and the player's campaign.
    #[serde(default)]
    pub office: office::Office,
}

impl State {
    /// Id of the player's party in the tables; `None` for a new one.
    pub fn party_id(&self) -> Option<&'static str> {
        CAMPS.get(self.party).copied()
    }

    /// Shares of all votes at the last national election.
    pub fn nation(&self) -> Votes {
        votes(&self.tracks[0].base, self.own_share())
    }

    fn own_share(&self) -> f64 {
        self.own.as_ref().map_or(0.0, |o| o.share)
    }

    /// The last national election of the campaign.
    pub fn last_national(&self) -> Option<&Held> {
        self.held.iter().rfind(|h| h.area == 0)
    }
}

/// Causes of a national result, in the order of [`Held::causes`]: wear of office, economy, families abroad, return to the usual level,
/// water policy and campaign, chance with what the model does not know.
pub const CAUSES: usize = 6;
const WATER: usize = 4;
const CHANCE: usize = 5;

/// An election of the campaign.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Held {
    pub area: usize,
    /// Quarter.
    pub at: i32,
    /// Shares of all votes before and now, the player's own list last.
    pub before: Votes,
    pub result: Votes,
    /// Expected result without chance.
    pub expected: Votes,
    pub seats: Vec<u32>,
    /// Points of the player's party that its water policy and its campaign brought or cost.
    pub water: f64,
    /// The player's party did not run the water administration: `water` is the campaign alone.
    #[serde(default)]
    pub out_of_office: bool,
    /// The list that leads the government after it (nation: the task of forming one).
    pub head: usize,
    /// Parts of the change from `before` to `result` by [`CAUSES`], shares of all votes: they add up to it for every list. Empty for a
    /// state and in saves from before 2026-12-28.
    #[serde(default)]
    pub causes: Vec<Votes>,
}

/// Elections of a season (`TurnResult::elections`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub held: Vec<Held>,
    pub president: Option<president::Held>,
}

/// The national result of the turn, for `politics::formation`.
pub struct National {
    /// The player's party forms the government, and the chance of it before the election.
    pub leads: bool,
    pub chance: f64,
    pub head: usize,
}

/// Shares of all votes from those among the camps and the own list.
fn votes(camps: &Shares, own: f64) -> Votes {
    std::array::from_fn(|i| if i < N { camps[i] * (1.0 - own) } else { own })
}

/// Id of a list in `Politics::seats`.
pub fn id(s: &State, list: usize) -> String {
    if list == s.party {
        PLAYER.into()
    } else {
        CAMPS[list].into()
    }
}

pub(crate) fn index(s: &State, id: &str) -> usize {
    if id == PLAYER {
        s.party
    } else {
        CAMPS.iter().position(|c| *c == id).unwrap_or(N - 1)
    }
}

/// The government in office as the model sees it.
pub fn government(st: &CountryState, s: &State) -> Government {
    let mut all: Vec<usize> = st.politics.camps.iter().map(|c| index(s, c)).collect();
    match st.politics.role {
        Role::Alone | Role::Coalition | Role::Minority => all.insert(0, s.party),
        Role::Junior => all.push(s.party),
        Role::Opposition => {}
    }
    let mut all = all.into_iter();
    Government {
        head: all.next().unwrap_or(s.party),
        partners: all.collect(),
    }
}

/// The world on the day of an election.
struct Now<'a> {
    at: (i32, u32),
    economy: [f64; 3],
    tide: Shares,
    government: &'a Government,
}

impl Track {
    fn mean(&self) -> Shares {
        self.sum.map(|x| x / self.weight.max(1e-9))
    }

    /// What the national model knows before an election.
    fn case(&self, now: &Now) -> Case {
        let g = now.government;
        let years = f64::from(quarter(now.at) - self.last) / f64::from(PER);
        let one = |i: usize, on: bool| f64::from(u8::from(on && i < N));
        let [growth, unemployment, inflation] = now.economy;
        Case {
            group: String::new(),
            country: String::new(),
            year: year(now.at),
            last: self.base,
            result: self.base,
            head: std::array::from_fn(|i| one(i, g.head == i)),
            partner: std::array::from_fn(|i| one(i, g.partners.contains(&i))),
            economy: [growth, unemployment, inflation.max(0.0)],
            tide: [self.tide, now.tide],
            issues: [0.0; 3],
            mean: [self.mean(); HALVES.len()],
            term: (years / 4.0).clamp(0.0, 1.0),
            past: self.changes,
            stood: self.stood,
            since: 0.0,
        }
    }

    /// The same for the model of the states; `nation` are the present shares in the nation.
    fn state_case(
        &self,
        area: usize,
        at: (i32, u32),
        nation: &Shares,
        federal: &Government,
    ) -> regions::Case {
        let years = f64::from(quarter(at) - self.last) / f64::from(PER);
        regions::Case {
            area,
            date: at,
            last: self.base,
            result: self.base,
            mean: self.mean(),
            nation: std::array::from_fn(|i| nation[i] - self.nation[i]),
            governor: self.government.head,
            federal: std::iter::once(federal.head)
                .chain(federal.partners.iter().copied())
                .collect(),
            term: (years / 4.0).clamp(0.0, 1.0),
        }
    }

    /// Takes a result in. `errors` are those of the forecast of a recorded election; the errors of a drawn one say nothing about the
    /// model, and counting them would let the chance feed on itself.
    fn absorb(&mut self, result: &Shares, errors: Option<(&Spread, f64, (f64, f64))>, half: f64) {
        if self.elections > 0 {
            for i in (0..SIX).filter(|i| self.base[*i] > 0.0) {
                self.changes.0 += panel::unit(result[i] - self.base[i], self.base[i]);
                self.changes.1 += 1.0;
            }
        }
        if let Some((spread, growth, e)) = errors {
            entry::gather(spread, growth, &mut self.errors, e);
        }
        let keep = 0.5f64.powf(1.0 / half);
        for (i, share) in result.iter().enumerate() {
            self.sum[i] = keep * self.sum[i] + share;
            let votes = *share > 0.0;
            self.stood[i] = if votes { self.stood[i] + 1 } else { 0 };
            self.ever[i] |= votes;
        }
        self.weight = keep * self.weight + 1.0;
        self.base = *result;
        self.elections += 1;
    }
}

fn year(at: (i32, u32)) -> f64 {
    f64::from(at.0) + (f64::from(at.1) - 1.0) / 12.0
}

/// Squared errors of the first `n` camps that stood and stand, units of `p (1 - p)`, and their number.
fn errors(n: usize, p: &Shares, last: &Shares, result: &Shares) -> (f64, f64) {
    let mine = (0..n).filter(|i| last[*i] > 0.0 && result[*i] > 0.0);
    mine.fold((0.0, 0.0), |(s, k), i| {
        (s + panel::unit(p[i] - result[i], p[i]), k + 1.0)
    })
}

/// Logarithm of the factor on the deviation of 1990.
fn growth(r: &Rule, at: (i32, u32)) -> f64 {
    r.growth(year(at).min(LAST_YEAR), 0.0)
}

/// Shares among the camps from a draw, without the lists that are gone.
fn cleared(drawn: &[f64]) -> Shares {
    let mut p: Shares = std::array::from_fn(|i| {
        if i < SIX && drawn[i] < GONE {
            0.0
        } else {
            drawn[i]
        }
    });
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|x| *x /= all);
    p
}

/// Why a national result differs from the last one ([`CAUSES`]). `water` is the part of the player's list `party` by [`Drawn::water`],
/// `last` the share of the own list before, `office` its wear of office.
#[allow(clippy::too_many_arguments)]
fn causes(
    m: &Frozen,
    c: &Case,
    push: Push,
    party: usize,
    water: f64,
    last: f64,
    office: f64,
    result: &Votes,
) -> [Votes; CAUSES] {
    let [pull, office_wear, economy, tide, ..] =
        panel::effects(&m.form, &m.effects, m.volatility, c);
    let mut policy = [0.0; N];
    if party < N {
        policy[party] += push.own;
    }
    if let Some((i, x)) = push.other.filter(|o| o.0 < N) {
        policy[i] += x;
    }
    let mut x = [[0.0; N]; model::CAUSES];
    for (row, effect) in x.iter_mut().zip([office_wear, economy, tide, pull, policy]) {
        *row = effect;
    }
    let parts = model::parts(&c.last, &x);
    let mut out: [Votes; CAUSES] = std::array::from_fn(|k| {
        if k == CHANCE {
            [0.0; LISTS]
        } else {
            votes(&parts[k], 0.0).map(|v| v * (1.0 - last))
        }
    });
    out[0][OWN] = last * (office.exp() - 1.0);
    out[WATER][party] = water;
    let before = votes(&c.last, last);
    for i in 0..LISTS {
        let known: f64 = out.iter().map(|row| row[i]).sum();
        out[CHANCE][i] = result[i] - before[i] - known;
    }
    out
}

/// The result of one draw of the national election.
struct Drawn {
    votes: Votes,
    expected: Votes,
    /// Among the camps of the record.
    camps: Shares,
    own: f64,
    water: f64,
    causes: [Votes; CAUSES],
}

/// The model with the tables that hold the elections of the game.
struct Engine<'a> {
    v: &'a Voters,
    t: &'a Tables,
}

impl Engine<'_> {
    fn half(&self) -> f64 {
        HALVES[self.t.model.form.half]
    }

    fn spread_of_states(&self) -> Spread {
        Spread {
            deviation: self.t.rule.states_deviation,
            ..self.t.rule.spread
        }
    }

    /// The track of an area from the record before the quarter `at`; `None` before its first election.
    fn track(&self, area: usize, at: i32) -> Option<Track> {
        let (v, t) = (self.v, self.t);
        let mut k = Track::default();
        let nation_before = |date| {
            let e = v.elections.iter().rfind(|e| e.area == 0 && e.date < date);
            e.map(|e| e.shares)
        };
        let past = |e: &&Election| e.area == area && quarter(e.date) < at;
        for e in v.elections.iter().filter(past) {
            let own = v.government(area, e.date);
            let mut found = None;
            if area == 0 && k.elections > 1 {
                let now = Now {
                    at: e.date,
                    economy: v.economy_at(e.date),
                    tide: v.tide_at(e.date),
                    government: &own,
                };
                let m = &t.model;
                let p = panel::predict(&m.form, &m.effects, m.volatility, &k.case(&now));
                let g = growth(&t.rule, e.date);
                found = Some((t.rule.spread, g, errors(SIX, &p, &k.base, &e.shares)));
            } else if area > 0 && k.elections > 0 && e.date.0 >= STATES_FROM {
                k.government = own;
                let nation = nation_before(e.date).unwrap_or(k.nation);
                let c = k.state_case(area, e.date, &nation, &v.government(0, e.date));
                let p = regions::predict(&t.model.states, &c);
                let g = growth(&t.rule, e.date);
                let e = errors(JUDGED, &p, &k.base, &e.shares);
                found = Some((self.spread_of_states(), g, e));
            }
            let found = found.as_ref().map(|(s, g, e)| (s, *g, *e));
            k.absorb(&e.shares, found, self.half());
            k.last = quarter(e.date);
            k.tide = v.tide_at(e.date);
            k.nation = nation_before(e.date).unwrap_or(e.shares);
        }
        k.next = (k.last + v.areas[area].years as i32 * PER).max(at);
        k.government = v.government(area, date(at - 1));
        (k.elections > 0).then_some(k)
    }

    /// Growth, change of unemployment and inflation above the usual one of the last twelve months: of the game once it has them.
    fn economy(&self, s: &State, at: i32) -> [f64; 3] {
        let record = self.v.economy_at(date(at));
        let change = |v: &[f64]| (v.len() == 5).then(|| (v[0], v[4]));
        let Some((a, b)) = change(&s.output) else {
            return record;
        };
        [
            100.0 * (b / a.max(1e-9) - 1.0),
            change(&s.unemployment).map_or(0.0, |(a, b)| b - a),
            s.inflation,
        ]
    }

    /// Shares among the camps by the frozen chance. The heavy tail of the scale has no end; a draw that moves more votes than any
    /// election of the record is drawn again.
    fn draw(&self, p: &Shares, x: &entry::Chances, deviation: f64, rng: &mut u64) -> Shares {
        let r = &self.t.rule;
        for _ in 0..AGAIN {
            let all = entry::draw(p, x, r, deviation, rng);
            let out = cleared(&all);
            let moved: f64 = (0..N).map(|i| (out[i] - p[i]).abs()).sum::<f64>() / 2.0;
            if moved <= LARGEST_MOVE {
                return out;
            }
        }
        *p
    }

    /// One draw of a national election at the quarter `at`.
    fn national(&self, s: &State, g: &Government, at: i32, push: Push, rng: &mut u64) -> Drawn {
        let water = push.own;
        let (t, k) = (self.t, &s.tracks[0]);
        let m = &t.model;
        let now = Now {
            at: date(at),
            economy: self.economy(s, at),
            tide: s.tide,
            government: g,
        };
        let c = k.case(&now);
        let mut p = match &t.candidate {
            Some(f) => f.predict(&m.form, &c),
            None => panel::predict(&m.form, &m.effects, m.volatility, &c),
        };
        if s.party < N {
            p[s.party] *= water.exp();
        }
        if let Some((i, x)) = push.other.filter(|o| o.0 < N) {
            p[i] *= x.exp();
        }
        if s.party < N || push.other.is_some() {
            let all: f64 = p.iter().sum();
            p.iter_mut().for_each(|x| *x /= all);
        }
        let x = entry::chances(&t.rule, m.volatility, &c);
        let d = entry::deviation(&t.rule.spread, growth(&t.rule, now.at), k.errors);
        let mut camps = self.draw(&p, &x, d, rng);
        let own = s.own.as_ref();
        let last = s.own_share();
        // A list in the government pays like the camps of the record.
        let office = c.term
            * if g.head == OWN {
                m.effects[1]
            } else if g.partners.contains(&OWN) {
                m.effects[2]
            } else {
                0.0
            };
        let mut share = 0.0;
        if let (Some(o), Some(lists)) = (own, &self.v.country.lists) {
            let day = founding::Day {
                origin: o.origin.map_or(0.0, |i| k.base[i] * (1.0 - last)),
                effect: water + office,
                deviation: d,
                volatility: entry::volatility(k.changes, m.volatility),
            };
            let r = founding::draw(o, t, &lists.value, &day, rng);
            share = r.share;
            if let Some(i) = o.origin.filter(|_| r.from_origin > 0.0) {
                // The origin loses its part, all lists the rest in proportion.
                let rest = 1.0 - share * (1.0 - r.from_origin);
                camps.iter_mut().for_each(|x| *x *= rest);
                camps[i] = (camps[i] - share * r.from_origin).max(0.1 * camps[i]);
                let all: f64 = camps.iter().sum();
                camps.iter_mut().for_each(|x| *x /= all);
            }
        }
        // The part of the water policy, on the result as it came.
        let mine = if s.party < N {
            camps[s.party] * (1.0 - share)
        } else {
            share
        };
        let without = mine * (-water).exp();
        let water = mine - without / (1.0 - mine + without);
        let result = votes(&camps, share);
        Drawn {
            causes: causes(m, &c, push, s.party, water, last, office, &result),
            votes: result,
            expected: votes(&p, last * (push.own + office).exp()),
            camps,
            own: share,
            water: 100.0 * water,
        }
    }

    /// Seats of all lists; the small lists stand apart and win none.
    fn seats(&self, area: usize, total: u32, votes: &Votes) -> Vec<u32> {
        let mut v = *votes;
        v[N - 1] = 0.0;
        let all: f64 = v.iter().sum();
        let threshold = self.v.areas[area].threshold / 100.0 / all.max(1e-9);
        model::seats(&v, total, threshold)
    }

    fn chamber(&self, at: i32) -> u32 {
        self.v.areas[0].seats_in(date(at).0)
    }

    /// The list that forms the government: mostly the largest.
    fn head(&self, votes: &Votes, seats: &[u32], u: f64) -> usize {
        let order = by_size(votes, seats);
        let all: u32 = seats.iter().sum();
        let second = seats[order[1]] > 0 && 2 * seats[order[0]] <= all;
        if second && u >= self.t.rules.lead.get() {
            order[1]
        } else {
            order[0]
        }
    }

    /// Moves the families abroad by a season: the record, later a random walk.
    fn world(&self, s: &mut State, at: i32, rng: &mut u64) {
        let z: [f64; SIX] = std::array::from_fn(|_| normal(rng));
        if self.v.tide.last().is_some_and(|t| at <= quarter(t.0)) {
            s.tide = self.v.tide_at(date(at));
        } else if let Some(w) = &self.v.country.world {
            for (i, d) in w.value.tide_deviation.iter().enumerate() {
                // The deviation is that of half a year.
                s.tide[i] = (s.tide[i] * (d / 2f64.sqrt() * z[i]).exp()).clamp(FLOOR, 0.6);
            }
        }
    }

    /// A state election.
    fn state(
        &self,
        s: &mut State,
        area: usize,
        federal: &Government,
        at: i32,
        rng: &mut u64,
    ) -> Held {
        let (t, own) = (self.t, s.own_share());
        let nation = s.tracks[0].base.map(|x| x * (1.0 - own));
        let tide = s.tide;
        let k = &mut s.tracks[area];
        let c = k.state_case(area, date(at), &nation, federal);
        let p = regions::predict(&t.model.states, &c);
        let camps: Vec<Camp> = (0..N)
            .map(|i| Camp {
                last: k.base[i],
                family: nation[i],
                returning: k.ever[i],
                stood: k.stood[i],
            })
            .collect();
        let x = t.rule.chances(&camps, 0.0);
        let spread = self.spread_of_states();
        let d = entry::deviation(&spread, growth(&t.rule, date(at)), k.errors);
        let result = self.draw(&p, &x, d, rng);
        let before = votes(&k.base, 0.0);
        k.absorb(&result, None, self.half());
        k.last = at;
        k.next = at + self.v.areas[area].years as i32 * PER;
        (k.tide, k.nation) = (tide, nation);
        let result = votes(&result, 0.0);
        let seats = self.seats(area, self.v.areas[area].seats, &result);
        let head = by_size(&result, &seats)[0];
        k.government = Government {
            head,
            partners: Vec::new(),
        };
        Held {
            area,
            at,
            before,
            result,
            expected: votes(&p, 0.0),
            seats,
            water: 0.0,
            out_of_office: false,
            head,
            causes: Vec::new(),
        }
    }
}

/// Lists by seats, then by votes; the small lists last.
pub fn by_size(votes: &Votes, seats: &[u32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..LISTS).filter(|i| *i != N - 1).collect();
    order.sort_by(|a, b| {
        seats[*b]
            .cmp(&seats[*a])
            .then(votes[*b].total_cmp(&votes[*a]))
    });
    order.push(N - 1);
    order
}

fn engine(cfg: &Config) -> Option<Engine<'_>> {
    let v = cfg.voters.as_ref()?;
    Some(Engine {
        v,
        t: v.coupling.as_ref()?,
    })
}

/// Whether new campaigns hold their elections by the model.
pub fn offered(cfg: &Config) -> bool {
    let on = cfg.voters.as_ref();
    on.is_some_and(|v| v.country.coupling.elections && v.coupling.is_some())
}

/// Quarter of a season of the campaign.
pub fn at(st: &CountryState, season: u32) -> i32 {
    st.start_year * PER + season as i32
}

/// Short name of a list for the player at a quarter; the small lists have none.
pub fn name<'a>(v: &'a Voters, s: &'a State, list: usize, at: i32) -> &'a str {
    if list == OWN {
        return s.own.as_ref().map_or("", |o| o.name.as_str());
    }
    v.party_at(list, date(at)).0
}

/// Effects of water on a national vote, logarithms: on the player's party, and on the party that runs the water administration in its place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub own: f64,
    pub other: Option<(usize, f64)>,
}

/// Effect of the water policy on the player's party, logarithm: linear in the mean approval of the interest groups.
pub fn water(t: &Tables, approval: f64) -> f64 {
    t.rules.water.get() * (approval - 50.0) / 50.0
}

/// The state at the start of a campaign at the quarter `now`, the seats of the last election before it, and the recorded government.
fn fresh(
    cfg: &Config,
    e: &Engine,
    now: i32,
    seed: u64,
    choice: &Choice,
) -> Result<(State, Vec<u32>, Government), String> {
    let (v, t) = (e.v, e.t);
    choice.check(v)?;
    let mut rng = seed ^ STREAM.rotate_left(29);
    rng::next_u64(&mut rng);
    let mut tracks = (0..v.areas.len())
        .map(|a| e.track(a, now))
        .collect::<Option<Vec<_>>>()
        .ok_or("the campaign starts before the first election of the record")?;
    // The term of parliament at that time (four years until 2007).
    let term = cfg.election_interval(tracks[0].last.div_euclid(PER));
    tracks[0].next = (tracks[0].last + term * PER).max(now);
    let recorded = tracks[0].government.clone();
    let mut s = State {
        chamber: e.chamber(tracks[0].last),
        tide: v.tide_at(date(now)),
        president: Some(president::start(v, now)),
        party: recorded.head,
        tracks,
        ..State::default()
    };
    let recorded_seats = t.seats.iter().find(|x| quarter(x.0) == s.tracks[0].last);
    let mut seats: Vec<u32> = match recorded_seats {
        Some((_, n)) => n.iter().copied().chain([0]).collect(),
        None => e.seats(0, s.chamber, &s.nation()),
    };
    let find = |id: &str| {
        let i = CAMPS[..SIX].iter().position(|c| *c == id);
        i.filter(|i| seats[*i] > 0)
            .ok_or_else(|| format!("{id} has no seats in parliament"))
    };
    match choice {
        Choice::Government => {}
        Choice::Party(id) => s.party = find(id)?,
        Choice::Split { origin, .. } => {
            let from = find(origin)?;
            // One of the recorded splits of deputies gives the size of the group.
            let parts = &t.split.deputies;
            let part = parts
                .get((rng::next_f64(&mut rng) * parts.len() as f64) as usize)
                .ok_or("splits.csv: no split")?;
            let club = seats[from];
            let count = ((part * f64::from(club)).round() as u32).clamp(1, club);
            seats[from] -= count;
            seats[OWN] = count;
            s.party = OWN;
            s.own = Some(Own {
                origin: Some(from),
                deputies: f64::from(count) / f64::from(club),
                ..Own::default()
            });
        }
        Choice::Outside { .. } => {
            s.party = OWN;
            s.own = Some(Own::default());
        }
    }
    if let (Some(o), Some(name)) = (s.own.as_mut(), choice.name()) {
        o.name = name.to_string();
    }
    s.rng = rng;
    Ok((s, seats, recorded))
}

/// Puts the elections of a new campaign on the model: the state from the record, the seats of the last election before the start, the
/// government in office and the player's party in it. Call it after `politics::start`.
pub fn begin(
    cfg: &Config,
    st: &mut CountryState,
    seed: u64,
    choice: &Choice,
) -> Result<(), String> {
    let e = engine(cfg).ok_or("no tables of the parties")?;
    let (s, seats, recorded) = fresh(cfg, &e, at(st, st.season), seed, choice)?;
    let next = s.tracks[0].next;
    st.next_election_season = (next - at(st, 0)).max(st.season as i32 + 1) as u32;
    let list = seat_list(&s, &seats);
    st.elections = Some(Box::new(s));
    crate::politics::formation::in_office(cfg, st, list, &recorded);
    office::note(cfg, st, &mut Vec::new());
    Ok(())
}

/// A party that the player can lead or leave at the start of a campaign.
pub struct Standing {
    pub camp: usize,
    /// Share of all votes and seats at the last election.
    pub share: f64,
    pub seats: u32,
    pub governs: bool,
    /// Who leads it in the record.
    pub leader: Option<String>,
    /// Chance that a split from it wins seats at its first election.
    pub split: f64,
}

/// What the player can choose at the quarter `now`, by seats, and the chance of a party from outside to win seats at its first election.
pub fn standings(cfg: &Config, now: i32) -> Result<(Vec<Standing>, f64), String> {
    let e = engine(cfg).ok_or("no tables of the parties")?;
    let (s, seats, g) = fresh(cfg, &e, now, 0, &Choice::Government)?;
    let shares = s.nation();
    let chance = |choice: Choice| -> Result<f64, String> {
        let mut hits = 0;
        for k in 0..TRIES {
            let (mut s, _, _) = fresh(cfg, &e, now, k, &choice)?;
            let due = s.tracks[0].next;
            let mut rng = s.rng;
            (now..due).for_each(|q| e.world(&mut s, q, &mut rng));
            let r = e.national(&s, &g, due, Push::default(), &mut rng);
            hits += u64::from(e.seats(0, e.chamber(due), &r.votes)[OWN] > 0);
        }
        Ok(hits as f64 / TRIES as f64)
    };
    // The name is not used.
    let name = || "x".to_string();
    let mut out = Vec::new();
    for camp in by_size(&shares, &seats)
        .into_iter()
        .filter(|i| *i < SIX && seats[*i] > 0)
    {
        let leader = persons::holder(e.v, persons::Office::Leader(camp), date(now));
        out.push(Standing {
            camp,
            share: shares[camp],
            seats: seats[camp],
            governs: g.head == camp || g.partners.contains(&camp),
            leader: leader.map(|p| p.name.clone()),
            split: chance(Choice::Split {
                origin: CAMPS[camp].into(),
                name: name(),
            })?,
        });
    }
    Ok((out, chance(Choice::Outside { name: name() })?))
}

/// Seats by id for `Politics::seats`; the lists without a seat are left out, but not the player's.
pub fn seat_list(s: &State, seats: &[u32]) -> Vec<(String, u32)> {
    (0..LISTS)
        .filter(|i| seats[*i] > 0 || *i == s.party)
        .map(|i| (id(s, i), seats[i]))
        .collect()
}

/// One season before the national election: the world, the state elections and the President. `season` is the one that ends;
/// `None` for a campaign without the coupling.
pub fn step(
    cfg: &Config,
    st: &mut CountryState,
    season: u32,
    economy: Option<&economy2::Report>,
) -> Option<Report> {
    let e = engine(cfg)?;
    let mut s = st.elections.take()?;
    let now = at(st, season);
    let mut rng = s.rng;
    e.world(&mut s, now, &mut rng);
    let keep = |list: &mut Vec<f64>, x: f64| {
        list.push(x);
        if list.len() > SEASONS_PER_YEAR as usize + 1 {
            list.remove(0);
        }
    };
    keep(&mut s.output, st.gdp_meur_year);
    if let Some(r) = economy {
        keep(&mut s.unemployment, r.unemployment);
        s.inflation = r.prices.as_ref().map_or(0.0, |p| p.inflation);
    }
    let federal = government(st, &s);
    let mut report = Report::default();
    for area in 1..e.v.areas.len() {
        if now >= s.tracks[area].next {
            report
                .held
                .push(e.state(&mut s, area, &federal, now, &mut rng));
        }
    }
    let nation: Shares = std::array::from_fn(|i| s.nation()[i]);
    if let (Some(p), Some(rules)) = (s.president.as_mut(), &e.v.country.president)
        && now >= p.next
    {
        let held = president::hold(e.v, &rules.value, &e.t.rules, p, &nation, now, &mut rng);
        report.president = Some(held);
    }
    s.held.extend(report.held.iter().cloned());
    s.presidents.extend(report.president.iter().cloned());
    s.rng = rng;
    st.elections = Some(s);
    Some(report)
}

/// The national election at the end of `season` with the mean approval of the player's water policy. The seats and the government
/// follow in `politics::formation`.
pub fn national(
    cfg: &Config,
    st: &mut CountryState,
    season: u32,
    approval: f64,
    report: &mut Report,
) -> Option<National> {
    let e = engine(cfg)?;
    let s = st.elections.take()?;
    let now = at(st, season);
    let g = government(st, &s);
    st.elections = Some(s);
    let push = office::pushes(cfg, st, approval);
    let mut s = st.elections.take()?;
    let chance = e.chance(&s, &g, now, push);
    let mut rng = s.rng;
    let r = e.national(&s, &g, now, push, &mut rng);
    let u = rng::next_f64(&mut rng);
    s.rng = rng;
    s.chamber = e.chamber(now);
    let seats = e.seats(0, s.chamber, &r.votes);
    let head = e.head(&r.votes, &seats, u);
    let before = s.nation();
    let (tide, half) = (s.tide, e.half());
    let k = &mut s.tracks[0];
    k.absorb(&r.camps, None, half);
    k.last = now;
    k.next = now + e.v.areas[0].years as i32 * PER;
    k.tide = tide;
    if let Some(o) = s.own.as_mut() {
        o.share = r.own;
        o.elections += 1;
        o.stood = if r.own >= SMALL { o.stood + 1 } else { 0 };
    }
    let held = Held {
        area: 0,
        at: now,
        before,
        result: r.votes,
        expected: r.expected,
        seats,
        water: r.water,
        out_of_office: push.other.is_some(),
        head,
        causes: r.causes.to_vec(),
    };
    report.held.push(held.clone());
    s.held.push(held);
    let leads = head == s.party;
    st.elections = Some(s);
    Some(National {
        leads,
        chance,
        head,
    })
}

impl Engine<'_> {
    /// Seed of draws that must not touch those of the campaign.
    fn aside(s: &State, k: usize) -> u64 {
        let mut r = s.rng ^ STREAM.rotate_left(41) ^ ((k as u64) << 11);
        rng::next_u64(&mut r);
        r
    }

    /// Chance that the player's party leads the next government.
    fn chance(&self, s: &State, g: &Government, at: i32, push: Push) -> f64 {
        let n = self.t.rules.draws.get();
        let chamber = self.chamber(at);
        let won = (0..n).filter(|k| {
            let mut rng = Self::aside(s, *k);
            let r = self.national(s, g, at, push, &mut rng);
            let seats = self.seats(0, chamber, &r.votes);
            self.head(&r.votes, &seats, rng::next_f64(&mut rng)) == s.party
        });
        won.count() as f64 / n as f64
    }
}

/// What the player can expect of the next national election: the fan of every list with votes or a chance of some (`camp` is the
/// index of the list), and the chance to lead the government. It draws nothing from the campaign.
pub struct Outlook {
    pub at: i32,
    pub lists: Vec<Range>,
    pub lead: f64,
}

pub fn outlook(cfg: &Config, st: &CountryState) -> Option<Outlook> {
    let e = engine(cfg)?;
    let s = st.elections.as_ref()?;
    let g = government(st, s);
    let push = office::pushes(cfg, st, st.mean_approval(cfg));
    let now = at(st, st.season);
    let due = at(st, st.next_election_season.max(st.season + 1)) - 1;
    let n = e.t.rules.draws.get();
    let mut all = vec![Vec::new(); LISTS];
    let mut won = 0;
    for k in 0..n {
        let mut rng = Engine::aside(s, k + n);
        let mut path = (**s).clone();
        (now..=due).for_each(|q| e.world(&mut path, q, &mut rng));
        let r = e.national(&path, &g, due, push, &mut rng);
        let seats = e.seats(0, e.chamber(due), &r.votes);
        won += usize::from(e.head(&r.votes, &seats, rng::next_f64(&mut rng)) == s.party);
        all.iter_mut().zip(r.votes).for_each(|(a, x)| a.push(x));
    }
    Some(Outlook {
        at: due,
        lists: ranges(&mut all),
        lead: won as f64 / n as f64,
    })
}

/// The range of every list over the draws.
fn ranges(all: &mut [Vec<f64>]) -> Vec<Range> {
    let one = |(camp, d): (usize, &mut Vec<f64>)| {
        d.sort_by(f64::total_cmp);
        let [p10, p25, p50, p75, p90] = [0.1, 0.25, 0.5, 0.75, 0.9].map(|q| quantile(d, q));
        Range {
            camp,
            p10,
            p25,
            p50,
            p75,
            p90,
        }
    };
    all.iter_mut().enumerate().map(one).collect()
}

/// The last and the next regular election of a state. Before its first election in the campaign the last one is that of the record,
/// which has no seats here.
pub struct StateOutlook {
    pub area: usize,
    pub last: i32,
    pub next: i32,
    pub result: Votes,
    pub seats: Option<Vec<u32>>,
    /// The list that leads its government.
    pub head: usize,
    pub lists: Vec<Range>,
}

/// The fan of the next election of every state, as if the nation did not vote before it. It draws nothing from the campaign.
pub fn state_outlooks(cfg: &Config, st: &CountryState) -> Vec<StateOutlook> {
    let (Some(e), Some(s)) = (engine(cfg), st.elections.as_ref()) else {
        return Vec::new();
    };
    let federal = government(st, s);
    let now = at(st, st.season);
    let bare = State {
        held: Vec::new(),
        presidents: Vec::new(),
        ..(**s).clone()
    };
    (1..e.v.areas.len())
        .map(|area| {
            let t = &s.tracks[area];
            let due = t.next.max(now);
            let mut all = vec![Vec::new(); LISTS];
            for k in 0..e.t.rules.draws.get() {
                let mut rng = Engine::aside(s, k + area * 10_000);
                let mut path = bare.clone();
                (now..=due).for_each(|q| e.world(&mut path, q, &mut rng));
                let h = e.state(&mut path, area, &federal, due, &mut rng);
                all.iter_mut().zip(h.result).for_each(|(a, x)| a.push(x));
            }
            let held = s.held.iter().rfind(|h| h.area == area);
            StateOutlook {
                area,
                last: t.last,
                next: due,
                result: votes(&t.base, 0.0),
                seats: held.map(|h| h.seats.clone()),
                head: t.government.head,
                lists: ranges(&mut all),
            }
        })
        .collect()
}
