//! The election of the Federal President in the game: two rounds, candidates by party. The model of the first round was **not judged**
//! (`docs/modules/politics-voters.md`, section 8); the second round rests on four elections. The office moves nothing of the game.

use super::coupling::Rules;
use super::lists;
use super::model::{N, Shares, chance_deviation};
use super::rules::{Candidate, PresidentRules, Voters};
use super::{PER, normal};

/// Years between the elections, and the most terms in a row (Austrian constitution, article 60).
const YEARS: i32 = 6;
const TERMS: u32 = 2;
/// Quarter of the year of an election.
const SPRING: i32 = 1;

/// Who holds the office.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sitting {
    /// Name of the record; `None` when the game departed from it.
    pub name: Option<String>,
    pub camp: usize,
    pub terms: u32,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct President {
    pub next: i32,
    pub sitting: Option<Sitting>,
}

/// A candidate with the shares of the two rounds; `second` is `None` for those who were not in it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub camp: usize,
    pub sitting: bool,
    pub first: f64,
    pub second: Option<f64>,
}

/// An election of the President.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Held {
    pub at: i32,
    /// The winner first.
    pub entries: Vec<Entry>,
    /// Name of the winner where the result continues the record.
    pub name: Option<String>,
}

fn winner<'a>(all: &[&'a Candidate]) -> Option<&'a Candidate> {
    all.iter().copied().max_by(|a, b| {
        (a.second, a.first)
            .partial_cmp(&(b.second, b.first))
            .unwrap()
    })
}

fn of_year(v: &Voters, year: i32) -> Vec<&Candidate> {
    v.candidates.iter().filter(|c| c.year == year).collect()
}

/// The office at a quarter of the record.
pub fn start(v: &Voters, at: i32) -> President {
    let mut years: Vec<i32> = v.candidates.iter().map(|c| c.year).collect();
    years.dedup();
    let mut sitting: Option<Sitting> = None;
    let mut next = years.first().map_or(i32::MAX, |y| y * PER + SPRING);
    for y in years.into_iter().filter(|y| y * PER + SPRING < at) {
        let Some(w) = winner(&of_year(v, y)) else {
            continue;
        };
        let again = sitting
            .as_ref()
            .filter(|s| s.name.as_ref() == Some(&w.name))
            .map_or(0, |s| s.terms);
        sitting = Some(Sitting {
            name: Some(w.name.clone()),
            camp: w.camp,
            terms: again + 1,
        });
        next = (y + YEARS) * PER + SPRING;
    }
    President {
        next: next.max(at),
        sitting,
    }
}

/// Holds the election: `nation` are the last national shares.
pub fn hold(
    v: &Voters,
    p: &PresidentRules,
    r: &Rules,
    s: &mut President,
    nation: &Shares,
    at: i32,
    rng: &mut u64,
) -> Held {
    let year = at.div_euclid(PER);
    let record = of_year(v, year);
    let sitting = s.sitting.as_ref().filter(|x| x.terms < TERMS);
    let mut camps: Vec<usize> = if record.is_empty() {
        let from = r.candidate.get();
        (0..N)
            .filter(|i| *i == N - 1 || nation[*i] >= from)
            .collect()
    } else {
        // Several candidates of one camp stand as one, except the independents, who are many small ones in the record.
        let mut c: Vec<usize> = record.iter().map(|c| c.camp).collect();
        c.sort_unstable();
        c.dedup();
        c
    };
    if let Some(x) = sitting.filter(|x| !camps.contains(&x.camp)) {
        camps.push(x.camp);
    }
    let stands: Vec<(usize, bool)> = camps
        .iter()
        .map(|c| (*c, sitting.is_some_and(|x| x.camp == *c)))
        .collect();
    let mut first = lists::first_round(&p.effects, &stands, nation);
    for x in &mut first {
        *x *= (chance_deviation(p.sigma, *x) * normal(rng)).exp();
    }
    let all: f64 = first.iter().sum();
    let mut entries: Vec<Entry> = stands
        .iter()
        .zip(&first)
        .map(|((camp, sitting), x)| Entry {
            camp: *camp,
            sitting: *sitting,
            first: x / all,
            second: None,
        })
        .collect();
    entries.sort_by(|a, b| b.first.total_cmp(&a.first));
    let z = normal(rng);
    if entries.len() > 1 && entries[0].first <= 0.5 {
        let r = r.second_round.get();
        let x = r.pull * (entries[0].first / entries[1].first).ln() + r.deviation * z;
        let share = 1.0 / (1.0 + (-x).exp());
        entries[0].second = Some(share);
        entries[1].second = Some(1.0 - share);
        if share < 0.5 {
            entries.swap(0, 1);
        }
    }
    let won = entries[0].clone();
    // Only a term that the record has carries a name: neither a term that the game invents nor one after the end of the record is given to
    // a real person (section 14).
    let name = winner(&record)
        .filter(|w| w.camp == won.camp)
        .map(|w| w.name.clone())
        .filter(|w| !won.sitting || sitting.is_some_and(|x| x.name.as_ref() == Some(w)));
    s.sitting = Some(Sitting {
        name: name.clone(),
        camp: won.camp,
        terms: if won.sitting {
            sitting.map_or(1, |x| x.terms + 1)
        } else {
            1
        },
    });
    s.next = at + YEARS * PER;
    Held { at, entries, name }
}
