//! Tables of the voter model: `regions/common/voters.toml` ([`Rules`]), `regions/<region>/voters.toml` ([`Country`]) and the record in
//! the folder `politics/` of the region.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::model::{CAMPS, Government, N, Params, Shares};
use crate::economy2::csv::Csv;
use crate::economy2::rules::Sourced;

/// Mean and deviation of a prior.
pub type Prior = [f64; 2];

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Priors {
    pub nation: Sourced<Params<Prior>>,
    pub states: Sourced<Params<Prior>>,
    pub president: Sourced<President<Prior>>,
}

/// Effects on the vote for the President.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct President<T = f64> {
    /// Per unit of the logarithm of the national share of the camp behind the candidate.
    pub camp: T,
    pub incumbent: T,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewsRules {
    /// Loss of a governing party in a season with full attention to `kinds`, and its limit.
    pub loss: f64,
    pub limit: f64,
    pub kinds: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub priors: Priors,
    pub error_points: Sourced<f64>,
    pub partner_weight: Sourced<f64>,
    pub usual_inflation: Sourced<f64>,
    pub news: Sourced<NewsRules>,
    pub fan_paths: Sourced<usize>,
}

/// Estimated values of one kind of election.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fitted {
    pub effects: Params,
    pub sigma: f64,
    /// Change of the logit of the turnout from election to election, and its deviation.
    pub turnout_change: f64,
    pub turnout_deviation: f64,
}

/// First result of a new list: logarithm of the percent of the votes by kind.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListRules {
    pub deputies: f64,
    pub known: f64,
    pub other: f64,
    pub deviation: f64,
}

/// Yearly processes after the record.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldRules {
    /// Logarithm of the asylum applications: mean, share of the distance that is left after a year, deviation of a year.
    pub asylum_mean: f64,
    pub asylum_persistence: f64,
    pub asylum_deviation: f64,
    /// Deviation of the logarithm of a family abroad in half a year.
    pub tide_deviation: [f64; 6],
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresidentRules {
    pub effects: President,
    pub sigma: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub camp: String,
    pub short: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub id: String,
    pub name: String,
    /// Years between regular elections.
    pub years: u32,
    pub seats: u32,
    /// Percent of the votes below which a list gets no seat.
    pub threshold: f64,
    #[serde(default)]
    pub earlier: Vec<Earlier>,
}

/// Seats at the elections before a year.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Earlier {
    pub before: i32,
    pub seats: u32,
}

impl Area {
    pub fn seats_in(&self, year: i32) -> u32 {
        let past = self.earlier.iter().filter(|e| year < e.before);
        past.min_by_key(|e| e.before)
            .map_or(self.seats, |e| e.seats)
    }
}

/// What of the model moves the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Switches {
    /// The elections of new campaigns.
    pub elections: bool,
}

/// The layer of a country.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Country {
    pub enabled: bool,
    #[serde(default)]
    pub coupling: Switches,
    pub party: Vec<Party>,
    /// The nation first, then the states.
    pub area: Vec<Area>,
    /// Absent until the model has been estimated.
    pub nation: Option<Sourced<Fitted>>,
    pub states: Option<Sourced<Fitted>>,
    pub lists: Option<Sourced<ListRules>>,
    pub president: Option<Sourced<PresidentRules>>,
    pub world: Option<Sourced<WorldRules>>,
}

/// A recorded election; the date is year and month.
#[derive(Clone, Debug, PartialEq)]
pub struct Election {
    pub date: (i32, u32),
    pub area: usize,
    /// Shares of the voters entitled and of the valid votes, 0 to 1.
    pub turnout: Option<f64>,
    pub shares: Shares,
}

/// A candidate for the office of the President.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub year: i32,
    pub name: String,
    pub camp: usize,
    pub first: f64,
    pub second: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewList {
    pub year: i32,
    pub name: String,
    pub kind: String,
    /// Percent.
    pub share: f64,
}

/// Results of the last National Council election in the municipalities of one size.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub area: usize,
    pub size: String,
    pub votes: f64,
    pub shares: Shares,
}

/// Growth, unemployment, inflation and asylum applications of a year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driver {
    pub growth: f64,
    pub unemployment: Option<f64>,
    pub inflation: Option<f64>,
    pub asylum: Option<f64>,
}

/// The texts of the tables of a region.
#[derive(Clone, Debug, Default)]
pub struct Texts {
    pub elections: String,
    pub nation_state: String,
    pub settlement: String,
    pub governments: String,
    pub drivers: String,
    pub tide: String,
    pub president: String,
    pub new_lists: String,
}

impl Texts {
    /// The files of the folder; a missing one is empty.
    pub fn read(folder: &std::path::Path) -> Result<Self, String> {
        let text = |name: &str| {
            let p = folder.join(name);
            if p.exists() {
                std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
            } else {
                Ok(String::new())
            }
        };
        Ok(Self {
            elections: text("elections.csv")?,
            nation_state: text("nation_state.csv")?,
            settlement: text("settlement.csv")?,
            governments: text("governments.csv")?,
            drivers: text("drivers.csv")?,
            tide: text("tide.csv")?,
            president: text("president.csv")?,
            new_lists: text("new_lists.csv")?,
        })
    }
}

/// The voter model with its record.
#[derive(Clone, Debug)]
pub struct Voters {
    pub rules: Rules,
    pub country: Country,
    pub areas: Vec<Area>,
    /// By date.
    pub elections: Vec<Election>,
    /// The last National Council election by state (index of the area): valid votes and shares.
    pub by_state: Vec<(usize, f64, Shares)>,
    pub groups: Vec<Group>,
    pub governments: Vec<((i32, u32), usize, Government)>,
    pub drivers: BTreeMap<i32, Driver>,
    /// Shares of the families abroad by half-year.
    pub tide: Vec<((i32, u32), Shares)>,
    pub candidates: Vec<Candidate>,
    pub lists: Vec<NewList>,
    /// The frozen model and the tables of the coupling; absent when a region has none.
    pub coupling: Option<Box<super::coupling::Tables>>,
}

pub fn camp(name: &str) -> Result<usize, String> {
    CAMPS
        .iter()
        .position(|c| *c == name)
        .ok_or(format!("elections.csv: unknown camp {name}"))
}

pub(super) fn date(text: &str) -> Result<(i32, u32), String> {
    let mut p = text.split('-');
    let mut next = || p.next().and_then(|x| x.parse::<i32>().ok());
    match (next(), next()) {
        (Some(y), Some(m)) if (1..=12).contains(&m) => Ok((y, m as u32)),
        _ => Err(format!("elections.csv: bad date {text}")),
    }
}

fn shares(t: &Csv, row: usize) -> Result<Shares, String> {
    let mut p = [0.0; N];
    for (i, c) in CAMPS.iter().enumerate() {
        p[i] = t.number(row, t.column(c)?)?;
    }
    let all: f64 = p.iter().sum();
    if !(95.0..105.0).contains(&all) {
        return Err(format!("elections.csv: shares of row {row} do not add up"));
    }
    Ok(p.map(|v| v / all))
}

/// Reads the tables; `None` when the common or the region table is empty.
pub fn parse(common: &str, region: &str, texts: &Texts) -> Result<Option<Voters>, String> {
    if common.trim().is_empty() || region.trim().is_empty() {
        return Ok(None);
    }
    let e = |e: toml::de::Error| format!("voters.toml: {e}");
    let rules: Rules = toml::from_str(common).map_err(e)?;
    let country: Country = toml::from_str(region).map_err(e)?;
    let areas = country.area.clone();
    let area = |id: &str| {
        areas
            .iter()
            .position(|a| a.id == id)
            .ok_or(format!("elections.csv: unknown area {id}"))
    };
    for p in &country.party {
        camp(&p.camp)?;
    }

    let t = Csv::parse("elections.csv", &texts.elections)?;
    let (d, a, turnout) = (t.column("date")?, t.column("area")?, t.column("turnout")?);
    let mut elections = (0..t.len())
        .map(|r| {
            Ok(Election {
                date: date(t.text(r, d))?,
                area: area(t.text(r, a))?,
                turnout: t.maybe(r, turnout)?.map(|v| v / 100.0),
                shares: shares(&t, r)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    elections.sort_by_key(|e| (e.date, e.area));

    let t = Csv::parse("nation_state.csv", &texts.nation_state)?;
    let (d, a, votes) = (t.column("date")?, t.column("area")?, t.column("valid")?);
    let last = (0..t.len()).map(|r| t.text(r, d).to_string()).max();
    let by_state = (0..t.len())
        .filter(|r| Some(t.text(*r, d)) == last.as_deref())
        .map(|r| Ok((area(t.text(r, a))?, t.number(r, votes)?, shares(&t, r)?)))
        .collect::<Result<Vec<_>, String>>()?;

    let t = Csv::parse("settlement.csv", &texts.settlement)?;
    let (a, size, votes) = (t.column("area")?, t.column("size")?, t.column("valid")?);
    let groups = (0..t.len())
        .map(|r| {
            Ok(Group {
                area: area(t.text(r, a))?,
                size: t.text(r, size).into(),
                votes: t.number(r, votes)?,
                shares: shares(&t, r)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let t = Csv::parse("governments.csv", &texts.governments)?;
    let (d, a) = (t.column("from")?, t.column("area")?);
    let (head, partners) = (t.column("head")?, t.column("partners")?);
    let governments = (0..t.len())
        .map(|r| {
            let own = Government {
                head: camp(t.text(r, head))?,
                partners: t
                    .text(r, partners)
                    .split_whitespace()
                    .map(camp)
                    .collect::<Result<_, _>>()?,
            };
            Ok((date(t.text(r, d))?, area(t.text(r, a))?, own))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let t = Csv::parse("drivers.csv", &texts.drivers)?;
    let c = ["year", "growth", "unemployment", "inflation", "asylum"]
        .iter()
        .map(|n| t.column(n))
        .collect::<Result<Vec<_>, _>>()?;
    let drivers = (0..t.len())
        .map(|r| {
            let row = Driver {
                growth: t.number(r, c[1])?,
                unemployment: t.maybe(r, c[2])?,
                inflation: t.maybe(r, c[3])?,
                asylum: t.maybe(r, c[4])?,
            };
            Ok((t.number(r, c[0])? as i32, row))
        })
        .collect::<Result<BTreeMap<_, _>, String>>()?;

    let t = Csv::parse("tide.csv", &texts.tide)?;
    let d = t.column("date")?;
    let tide = (0..t.len())
        .map(|r| {
            let mut p = [0.0; N];
            for (i, c) in CAMPS[..N - 1].iter().enumerate() {
                p[i] = t.number(r, t.column(c)?)? / 100.0;
            }
            Ok((date(t.text(r, d))?, p))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let t = Csv::parse("president.csv", &texts.president)?;
    let c = ["year", "candidate", "camp", "first", "second"]
        .iter()
        .map(|n| t.column(n))
        .collect::<Result<Vec<_>, _>>()?;
    let candidates = (0..t.len())
        .map(|r| {
            Ok(Candidate {
                year: t.number(r, c[0])? as i32,
                name: t.text(r, c[1]).into(),
                camp: camp(t.text(r, c[2]))?,
                first: t.number(r, c[3])?,
                second: t.number(r, c[4])?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let t = Csv::parse("new_lists.csv", &texts.new_lists)?;
    let c = ["date", "list", "kind", "share"]
        .iter()
        .map(|n| t.column(n))
        .collect::<Result<Vec<_>, _>>()?;
    let lists = (0..t.len())
        .map(|r| {
            Ok(NewList {
                year: date(t.text(r, c[0]))?.0,
                name: t.text(r, c[1]).into(),
                kind: t.text(r, c[2]).into(),
                share: t.number(r, c[3])?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let v = Voters {
        rules,
        country,
        areas,
        elections,
        by_state,
        groups,
        governments,
        drivers,
        tide,
        candidates,
        lists,
        coupling: None,
    };
    if (0..v.areas.len()).any(|a| !v.governments.iter().any(|g| g.1 == a)) {
        return Err("governments.csv: an area without a government".into());
    }
    Ok(Some(v))
}

impl Voters {
    /// Government of an area before `date`.
    pub fn government(&self, area: usize, date: (i32, u32)) -> Government {
        let mine = || self.governments.iter().filter(|g| g.1 == area);
        let last = mine().filter(|g| g.0 < date).max_by_key(|g| g.0);
        last.or(mine().min_by_key(|g| g.0))
            .map_or_else(Government::default, |g| g.2.clone())
    }

    /// Shares of the families abroad at the start of the half-year of `date`, the last known ones after the record.
    pub fn tide_at(&self, date: (i32, u32)) -> Shares {
        let k = self.tide.partition_point(|t| t.0 <= date).max(1) - 1;
        self.tide.get(k).map_or([0.0; N], |t| t.1)
    }

    /// Mean of the twelve months before `date` of a yearly series; the last known year stands for later ones.
    fn yearly(&self, date: (i32, u32), f: impl Fn(&Driver) -> Option<f64>) -> Option<f64> {
        let at = |y: i32| self.drivers.range(..=y).next_back().and_then(|d| f(d.1));
        let w = f64::from(date.1) / 12.0;
        Some(w * at(date.0)? + (1.0 - w) * at(date.0 - 1)?)
    }

    /// Growth, change of unemployment and inflation above the usual one in the twelve months before `date`; unknown is 0.
    pub fn economy_at(&self, date: (i32, u32)) -> [f64; 3] {
        let growth = self.yearly(date, |d| Some(d.growth)).unwrap_or(0.0);
        let u = |back| self.yearly((date.0 - back, date.1), |d| d.unemployment);
        let change = u(0).zip(u(1)).map_or(0.0, |(a, b)| a - b);
        let inflation = self
            .yearly(date, |d| d.inflation)
            .map_or(0.0, |i| i - self.rules.usual_inflation.get());
        [growth, change, inflation]
    }

    /// Logarithm of the asylum applications of the twelve months before `date`.
    pub fn asylum_at(&self, date: (i32, u32)) -> Option<f64> {
        self.yearly(date, |d| d.asylum).map(f64::ln)
    }

    /// Change of that logarithm; 0 when a date lies before the series.
    pub fn asylum_change(&self, from: (i32, u32), to: (i32, u32)) -> f64 {
        self.asylum_at(from)
            .zip(self.asylum_at(to))
            .map_or(0.0, |(a, b)| b - a)
    }

    /// Short and long name of the party of a camp at a time (`names.csv`); empty for the small lists.
    pub fn party_at(&self, camp: usize, at: (i32, u32)) -> (&str, &str) {
        let now = self.party(camp).map(|p| (&*p.short, &*p.name));
        let Some(t) = self.coupling.as_ref().filter(|_| camp < N - 1) else {
            return now.unwrap_or_default();
        };
        super::names::at(&t.names, camp, at).map_or_else(
            || {
                let word = super::names::before(camp);
                (word, word)
            },
            |n| (&n.short, &n.name),
        )
    }

    /// The party of a camp today; `None` for the small lists.
    pub fn party(&self, camp: usize) -> Option<&Party> {
        self.country.party.iter().find(|p| p.camp == CAMPS[camp])
    }
}
