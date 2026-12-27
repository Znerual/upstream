//! What the parties were called at a time (`politics/names.csv` of the region, `docs/modules/politics-voters.md`, section 18). A camp of
//! the record is one row of parties without a gap in time; lists that stood beside or for a party are rows of their own kind. A camp has
//! no party before its first row: the game then speaks of a list of its direction ([`before`]).

use super::model::{CAMPS, N};
use super::rules::date;
use crate::economy2::csv::Csv;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The party of the camp at the time: the name the game shows.
    Party,
    /// An offshoot, a joint list or a name on the ballot.
    List,
}

/// A name with the time it was used.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub camp: usize,
    pub kind: Kind,
    pub from: (i32, u32),
    /// First month after it; `None`: in use at the end of the record, and later in the game.
    pub to: Option<(i32, u32)>,
    pub short: String,
    pub name: String,
    pub source: String,
}

impl Name {
    pub fn holds(&self, at: (i32, u32)) -> bool {
        self.from <= at && self.to.is_none_or(|to| at < to)
    }
}

/// Reads `names.csv`; the parties of a camp follow each other without a gap.
pub fn parse(text: &str) -> Result<Vec<Name>, String> {
    let t = Csv::parse("names.csv", text)?;
    let c = ["camp", "kind", "from", "to", "short", "name", "source"]
        .iter()
        .map(|n| t.column(n))
        .collect::<Result<Vec<_>, _>>()?;
    let all = (0..t.len())
        .map(|r| {
            let cell = |k: usize| t.text(r, c[k]);
            Ok(Name {
                camp: super::rules::camp(cell(0))?,
                kind: match cell(1) {
                    "party" => Kind::Party,
                    "list" => Kind::List,
                    other => return Err(format!("names.csv: unknown kind {other}")),
                },
                from: date(cell(2))?,
                to: match cell(3) {
                    "" => None,
                    x => Some(date(x)?),
                },
                short: cell(4).into(),
                name: cell(5).into(),
                source: cell(6).into(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    for (camp, id) in CAMPS.iter().enumerate().take(N - 1) {
        let own = || {
            all.iter()
                .filter(move |n| n.camp == camp && n.kind == Kind::Party)
        };
        let next = own().skip(1).map(|n| Some(n.from)).chain([None]);
        if own().next().is_none() || own().map(|n| n.to).ne(next) {
            return Err(format!("names.csv: the parties of {id} leave a gap"));
        }
    }
    Ok(all)
}

/// The party of a camp at a time.
pub fn at(all: &[Name], camp: usize, date: (i32, u32)) -> Option<&Name> {
    all.iter()
        .find(|n| n.camp == camp && n.kind == Kind::Party && n.holds(date))
}

/// What the game calls a camp that has votes before any party of the record existed; no name of a party.
pub fn before(camp: usize) -> &'static str {
    match CAMPS[camp] {
        "nat" => "Independent list",
        "eco" => "Green list",
        "lib" => "Liberal list",
        _ => "",
    }
}
