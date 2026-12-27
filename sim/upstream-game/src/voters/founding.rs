//! The player's party: one of the record, a split from one of them, or a party founded outside parliament
//! (`docs/modules/politics-voters.md`, section 17). No bonus for the player anywhere.

use super::coupling::{SMALL, Tables};
use super::entry::Camp;
use super::model::chance_deviation;
use super::normal;
use super::rules::{ListRules, Voters, camp};
use crate::economy2::csv::Csv;
use crate::rng;

/// Largest share of a new party at its first election.
const LARGEST: f64 = 0.6;
/// Longest name the player may give, characters.
const LONGEST: usize = 30;

/// What the player chose at the start of the game.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Choice {
    /// The party of the head of government at the start.
    #[default]
    Government,
    /// A party of the record, by camp.
    Party(String),
    /// Deputies of the camp `origin` leave it with the player.
    Split { origin: String, name: String },
    /// Signatures only.
    Outside { name: String },
}

impl Choice {
    pub fn is_default(&self) -> bool {
        *self == Self::Government
    }

    /// The name of a new party, without the spaces around it.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Split { name, .. } | Self::Outside { name } => Some(name.trim()),
            _ => None,
        }
    }

    /// Whether the name can stand: not empty, not too long, not the name of a real party, and without the family name of a person of the
    /// record: founding a party is an invented event (section 14).
    pub fn check(&self, v: &Voters) -> Result<(), String> {
        let Some(name) = self.name() else {
            return Ok(());
        };
        if name.is_empty() {
            return Err("the new party needs a name".into());
        }
        if name.chars().count() > LONGEST {
            return Err(format!(
                "the name of the party has more than {LONGEST} letters"
            ));
        }
        let lower = name.to_lowercase();
        let past = v.coupling.iter().flat_map(|t| &t.names);
        let mut parties = v
            .country
            .party
            .iter()
            .flat_map(|p| [&p.short, &p.name])
            .chain(past.flat_map(|n| [&n.short, &n.name]));
        if parties.any(|t| t.to_lowercase() == lower) {
            return Err("a real party has this name".into());
        }
        let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
        let tables = v.coupling.iter().flat_map(|t| &t.persons);
        let mut persons = tables
            .map(|p| p.name.as_str())
            .chain(v.candidates.iter().map(|c| c.name.as_str()));
        if persons.any(|n| {
            n.split([' ', '-'])
                .next_back()
                .is_some_and(|n| words.contains(&n.to_lowercase().as_str()))
        }) {
            return Err("a real person has this name".into());
        }
        Ok(())
    }
}

/// A recorded split.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    pub list: String,
    pub area: String,
    pub origin: usize,
    /// The leaders of the party or its government team left, not only some deputies.
    pub leaders: bool,
    /// Part of the deputies of the party that left.
    pub deputies: f64,
    /// First result of the split over the last result of the party it left.
    pub ratio: f64,
}

/// First result of a split: `ln(share / last share of the origin) = constant + slope x part of the deputies`, and its deviation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitRule {
    pub constant: f64,
    pub slope: f64,
    pub deviation: f64,
    /// Parts of the deputies in the splits without the leaders, sorted: the player's split takes one of them.
    pub deputies: Vec<f64>,
}

pub fn parse(text: &str) -> Result<Vec<Split>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let t = Csv::parse("splits.csv", text)?;
    let c = [
        "area", "list", "origin", "kind", "deputies", "club", "share", "before",
    ]
    .iter()
    .map(|n| t.column(n))
    .collect::<Result<Vec<_>, _>>()?;
    (0..t.len())
        .map(|r| {
            Ok(Split {
                area: t.text(r, c[0]).into(),
                list: t.text(r, c[1]).into(),
                origin: camp(t.text(r, c[2]))?,
                leaders: t.text(r, c[3]) == "leaders",
                deputies: t.number(r, c[4])? / t.number(r, c[5])?,
                ratio: t.number(r, c[6])? / t.number(r, c[7])?,
            })
        })
        .collect()
}

/// Least squares over the recorded splits.
pub fn fit(splits: &[Split]) -> SplitRule {
    let n = splits.len() as f64;
    if n < 3.0 {
        return SplitRule::default();
    }
    let mean = |f: &dyn Fn(&Split) -> f64| splits.iter().map(f).sum::<f64>() / n;
    let (x, y) = (mean(&|s| s.deputies), mean(&|s| s.ratio.ln()));
    let xy = mean(&|s| (s.deputies - x) * (s.ratio.ln() - y));
    let slope = xy / mean(&|s| (s.deputies - x).powi(2)).max(1e-9);
    let constant = y - slope * x;
    let square = mean(&|s| (s.ratio.ln() - constant - slope * s.deputies).powi(2));
    let mut deputies: Vec<f64> = splits
        .iter()
        .filter(|s| !s.leaders)
        .map(|s| s.deputies)
        .collect();
    deputies.sort_by(f64::total_cmp);
    SplitRule {
        constant,
        slope,
        deviation: (square * n / (n - 2.0)).sqrt(),
        deputies,
    }
}

/// The player's own list, which is none of the camps of the record.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Own {
    pub name: String,
    /// Camp it split from.
    pub origin: Option<usize>,
    /// Part of the deputies of the origin that came along.
    pub deputies: f64,
    /// Share of all votes at the last election, 0 to 1; 0 before the first.
    pub share: f64,
    /// Elections it has stood at, and those in a row with at least [`SMALL`].
    pub elections: u32,
    pub stood: u32,
}

/// Result of the own list at one election, share of all votes, and the part of it that its origin alone loses.
pub struct Drawn {
    pub share: f64,
    pub from_origin: f64,
}

/// What the election gives beside the list itself.
pub struct Day {
    /// Last share of the origin.
    pub origin: f64,
    /// Logarithm of the effects on the list (water policy, office).
    pub effect: f64,
    /// Deviation of the chance, and the volatility of the country.
    pub deviation: f64,
    pub volatility: f64,
}

/// Draws the election of the own list. It takes the same random numbers whatever happens.
pub fn draw(own: &Own, t: &Tables, lists: &ListRules, day: &Day, rng: &mut u64) -> Drawn {
    let (u, z, part) = (rng::next_f64(rng), normal(rng), rng::next_f64(rng));
    let r = &t.rule;
    let first = own.elections == 0;
    if let (true, Some(_)) = (first, own.origin) {
        let s = &t.split;
        let x = s.constant + s.slope * own.deputies + s.deviation * z;
        let [low, high] = t.rules.origin.get();
        return Drawn {
            share: (day.origin * (x + day.effect).exp()).min(LARGEST),
            from_origin: low + (high - low) * part,
        };
    }
    let camp = Camp {
        last: own.share,
        family: 0.0,
        returning: !first,
        stood: own.stood,
    };
    let small = ((lists.other + lists.deviation * z).exp() / 100.0).min(LARGEST);
    let share = if own.share >= SMALL {
        // It stands like a camp of the record; the luck of a small list is not larger than that of a new one.
        if u < r.exits(&camp, day.volatility) {
            0.0
        } else {
            let d = chance_deviation(day.deviation, own.share).min(lists.deviation);
            (own.share * (day.effect + d * z).exp()).min(LARGEST)
        }
    } else if u < r.enters(&camp, day.volatility) {
        (r.size(&camp) + r.size_deviation * z).exp().min(LARGEST)
    } else {
        small
    };
    Drawn {
        share,
        from_origin: 0.0,
    }
}
