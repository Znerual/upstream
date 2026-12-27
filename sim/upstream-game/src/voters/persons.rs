//! Real persons in neutral roles (`docs/modules/politics-voters.md`, section 14): who led a party or held an office, from
//! `politics/persons.csv` and `politics/president.csv` of the region. The game names a person only where the record does; every event
//! that the simulation invents speaks of roles ([`invented`] takes no person).

use super::rules::{Voters, camp, date};
use super::{PER, quarter};
use crate::economy2::csv::Csv;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Office {
    Leader(usize),
    Chancellor,
    President,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub office: Office,
    pub name: String,
    pub from: (i32, u32),
    /// First month after it; `None`: in office at the end of the record.
    pub to: Option<(i32, u32)>,
    /// `None`: not known.
    pub born: Option<i32>,
    pub died: Option<i32>,
    pub source: String,
}

/// A year alone counts from January.
fn month(text: &str) -> Result<(i32, u32), String> {
    text.parse().map_or_else(|_| date(text), |y| Ok((y, 1)))
}

/// Reads `persons.csv`; an empty text has none.
pub fn parse(text: &str) -> Result<Vec<Person>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let t = Csv::parse("persons.csv", text)?;
    let c = [
        "role", "camp", "name", "from", "to", "born", "died", "source",
    ]
    .iter()
    .map(|n| t.column(n))
    .collect::<Result<Vec<_>, _>>()?;
    (0..t.len())
        .map(|r| {
            let cell = |k: usize| t.text(r, c[k]);
            Ok(Person {
                office: match cell(0) {
                    "leader" => Office::Leader(camp(cell(1))?),
                    "chancellor" => Office::Chancellor,
                    "president" => Office::President,
                    other => return Err(format!("persons.csv: unknown role {other}")),
                },
                name: cell(2).into(),
                from: month(cell(3))?,
                to: match cell(4) {
                    "" => None,
                    x => Some(month(x)?),
                },
                born: cell(5).parse().ok(),
                died: cell(6).parse().ok(),
                source: cell(7).into(),
            })
        })
        .collect()
}

/// Who held `office` in a month of the record. After its end the last one stays until the next regular election of the nation; from
/// then on the game speaks of roles.
pub fn holder<'a>(v: &'a Voters, office: Office, at: (i32, u32)) -> Option<&'a Person> {
    let last = v.elections.iter().rfind(|e| e.area == 0)?;
    if quarter(at) >= quarter(last.date) + v.areas[0].years as i32 * PER {
        return None;
    }
    let all = &v.coupling.as_ref()?.persons;
    let p = all
        .iter()
        .filter(|p| p.office == office && p.from <= at)
        .max_by_key(|p| p.from)?;
    // A year alone ends with its December.
    let over = p.to.is_some_and(|to| at.0 > to.0 || (to.1 > 1 && at > to));
    (!over).then_some(p)
}

/// The sentences of events that the simulation invents, by key. Their placeholders are parties, places and numbers, never persons
/// (rule 3 of section 14; `coupling_tests.rs` holds every template to [`ALLOWED`]).
pub const INVENTED: &[(&str, &str)] = &[
    (
        "split",
        "{count} deputies leave the {party} and found a new party, {list}.",
    ),
    (
        "founded",
        "A new party, {list}, is founded outside parliament.",
    ),
];
pub const ALLOWED: &[&str] = &["count", "party", "list", "area", "percent", "seats"];

/// The value of a placeholder of an invented event. There is no variant for a person.
#[derive(Clone, Copy, Debug)]
pub enum Part<'a> {
    Count(u32),
    /// Short name of a party, or the name that the player gave to the new one.
    Party(&'a str),
}

/// The sentence of an invented event.
pub fn invented(key: &str, parts: &[(&str, Part)]) -> String {
    let mut s = INVENTED
        .iter()
        .find(|t| t.0 == key)
        .map_or_else(String::new, |t| t.1.to_string());
    for (name, part) in parts {
        let value = match part {
            Part::Count(n) => n.to_string(),
            Part::Party(p) => (*p).to_string(),
        };
        s = s.replace(&format!("{{{name}}}"), &value);
    }
    s
}
