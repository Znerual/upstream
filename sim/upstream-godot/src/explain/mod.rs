//! Explanations for the player (`docs/modules/explain.md`): the chain of causes behind a shortage, a
//! sick district, a flood or a falling approval ([`causes`]), the water balance of the country, a
//! catchment or a unit as a flow diagram ([`balance`]), and the advisors ([`advisors`]).
//!
//! Everything shown comes from the ledger of the season ([`record`]), compared with what is usual
//! ([`normals`]), and passes the fog of knowledge ([`fog`]): what no station measures and no model
//! of the player estimates is named as unknown, with what would measure it.
//!
//! The texts stand in `regions/common/explain.toml` ([`Words`]) and the advisors in
//! `regions/common/advisors.toml`, apart from the code, so that they can be translated.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};
use upstream_sim::{
    snapshot::Snapshot,
    water_balance::{UnitLedger, upstream_of},
};

pub mod advisors;
pub mod balance;
pub mod causes;
pub mod fog;
pub mod normals;
pub mod record;

#[cfg(test)]
mod tests;

use crate::{
    actions::{Campaign, SeasonOutcome},
    game::Game,
};
use normals::Normals;
use record::{SeasonWater, UseRecord};

/// Seasons kept: the balance of the year.
const KEEP: usize = 4;

/// What the campaign keeps for the explanations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Explain {
    /// The last seasons, oldest first.
    seasons: Vec<SeasonWater>,
    pub normals: Normals,
    pub advisors: advisors::State,
}

/// [`Explain`] in a save. Every field has a default: saves from before it existed load.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedExplain {
    seasons: Vec<SeasonWater>,
    normals: Normals,
    advisors: advisors::State,
}

impl Snapshot for Explain {
    type Ref<'a> = SavedExplain;
    type Owned = SavedExplain;

    fn capture(&self) -> SavedExplain {
        // Without `..`: decide for every new field whether the game changes it.
        let Self {
            seasons,
            normals,
            advisors,
        } = self;
        SavedExplain {
            seasons: seasons.clone(),
            normals: normals.clone(),
            advisors: advisors.clone(),
        }
    }

    fn restore(&mut self, saved: SavedExplain) -> Result<(), String> {
        self.seasons = saved.seasons;
        self.advisors = saved.advisors;
        // A save from before the normals were kept: those found beside the flood record stay.
        if saved.normals != Normals::default() {
            self.normals = saved.normals;
        }
        Ok(())
    }

    fn fixed(&self, _path: &str, _out: &mut Vec<(String, u64)>) {}
}

impl Explain {
    pub fn new(normals: Normals) -> Self {
        Self {
            normals,
            ..Self::default()
        }
    }

    /// Keeps the season just played. The claims with their shortages are kept for the last one only.
    pub fn remember(&mut self, season: SeasonWater) {
        if let Some(last) = self.seasons.last_mut() {
            last.uses.claims = Vec::new();
            last.peaks = Vec::new();
        }
        self.seasons.push(season);
        let extra = self.seasons.len().saturating_sub(KEEP);
        self.seasons.drain(..extra);
    }

    /// The last season, `None` before the first (and after loading a save from before the ledger,
    /// until the next season).
    pub fn last(&self) -> Option<&SeasonWater> {
        self.seasons.last()
    }

    /// The season before the last one.
    pub fn previous(&self) -> Option<&SeasonWater> {
        self.seasons.len().checked_sub(2).map(|i| &self.seasons[i])
    }

    /// Ledger, uses and the usual ledger of the last season, or of the last year (the last four
    /// seasons, fewer in the first year) with the number of seasons in it.
    pub fn period(&self, year: bool) -> Option<PeriodWater> {
        let n = if year { KEEP } else { 1 };
        let list = &self.seasons[self.seasons.len().saturating_sub(n)..];
        let mut out = PeriodWater {
            seasons: list.len(),
            ..PeriodWater::default()
        };
        let mut usual = UnitLedger::default();
        let mut known = !list.is_empty();
        for s in list {
            out.ledger.then(&s.ledger);
            out.uses.then(&s.uses);
            match self.normals.season(s.season, s.ledger.days) {
                Some(n) if n.units() == s.ledger.units() => usual.then(&n),
                _ => known = false,
            }
        }
        out.usual = known.then_some(usual);
        (!list.is_empty()).then_some(out)
    }
}

/// The water of a period of the game.
#[derive(Clone, Debug, Default)]
pub struct PeriodWater {
    pub seasons: usize,
    pub ledger: UnitLedger,
    pub uses: UseRecord,
    /// The same seasons in an average year of the reference period.
    pub usual: Option<UnitLedger>,
}

/// The texts of the explanations by key (`regions/common/explain.toml`).
pub struct Words(BTreeMap<String, String>);

impl Words {
    /// The table of the repository.
    pub fn table() -> &'static Self {
        static TABLE: OnceLock<Words> = OnceLock::new();
        TABLE.get_or_init(|| {
            Self::from_toml(include_str!("../../../../regions/common/explain.toml"))
                .expect("regions/common/explain.toml is valid")
        })
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct File {
            text: BTreeMap<String, String>,
        }
        toml::from_str::<File>(text)
            .map(|f| Self(f.text))
            .map_err(|e| format!("explain.toml: {e}"))
    }

    /// The text of `key` with every `{name}` replaced. A key that is missing comes back in
    /// brackets (a test looks for it).
    pub fn text(&self, key: &str, values: &[(&str, &str)]) -> String {
        fill(
            self.0.get(key).map_or(&format!("[{key}]"), |t| t),
            values.iter().map(|(k, v)| (*k, *v)),
        )
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }
}

/// `template` with every `{name}` replaced by its value.
pub(crate) fn fill<'a>(
    template: &str,
    values: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut out = template.to_string();
    for (k, v) in values {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// A unit in a text: the front end puts the name of its town there (`explain_words.gd`).
pub fn place(unit: usize) -> String {
    format!("<u{unit}>")
}

/// What an explanation is made from: the last season of a campaign and the player's knowledge.
pub struct Ctx<'a> {
    pub campaign: &'a Campaign,
    pub game: &'a Game,
    pub outcome: &'a SeasonOutcome,
    pub water: &'a SeasonWater,
    /// The usual water of the season.
    pub usual: Option<UnitLedger>,
    pub fog: fog::Fog<'a>,
    pub words: &'static Words,
}

impl<'a> Ctx<'a> {
    /// `None` before the first season.
    pub fn new(campaign: &'a Campaign, game: &'a Game) -> Option<Self> {
        let outcome = campaign.last()?;
        let water = campaign.explain.last()?;
        if water.ledger.units() != campaign.units() {
            return None;
        }
        Some(Self {
            campaign,
            game,
            outcome,
            water,
            usual: campaign
                .explain
                .normals
                .season(water.season, water.ledger.days)
                .filter(|n| n.units() == campaign.units()),
            fog: fog::Fog::new(game),
            words: Words::table(),
        })
    }

    /// Units that drain through `unit`, itself included.
    pub fn above(&self, unit: usize) -> Vec<bool> {
        upstream_of(&self.game.package().reaches, unit)
    }

    pub fn text(&self, key: &str, values: &[(&str, &str)]) -> String {
        self.words.text(key, values)
    }
}

// ---------------------------------------------------------------------------------------------
// Numbers for the player
// ---------------------------------------------------------------------------------------------

/// `v` with two significant digits: no explanation is more exact than its stations.
pub(crate) fn two_digits(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return 0.0;
    }
    let p = 10f64.powf(v.abs().log10().floor() - 1.0);
    (v / p).round() * p
}

/// A flow: "12 m3/s", "3.4 m3/s", "45 L/s".
pub(crate) fn flow_text(m3s: f64) -> String {
    let v = two_digits(m3s);
    if v.abs() >= 10.0 {
        format!("{v:.0} m3/s")
    } else if v.abs() >= 1.0 {
        format!("{v:.1} m3/s")
    } else if v.abs() >= 0.1 {
        format!("{v:.2} m3/s")
    } else {
        format!("{:.0} L/s", v * 1000.0)
    }
}

/// A volume: "3.4 million m3", "45000 m3".
pub(crate) fn volume_text(m3: f64) -> String {
    let v = two_digits(m3);
    if v.abs() >= 9.95e8 {
        format!("{:.1} billion m3", v / 1e9)
    } else if v.abs() >= 1e7 {
        format!("{:.0} million m3", v / 1e6)
    } else if v.abs() >= 1e6 {
        format!("{:.1} million m3", v / 1e6)
    } else {
        format!("{v:.0} m3")
    }
}

pub(crate) fn mm_text(mm: f64) -> String {
    format!("{:.0} mm", two_digits(mm) + 0.0)
}

/// A signed text of `f(|v|)`: "+12 mm", "-12 mm".
pub(crate) fn signed(v: f64, f: impl Fn(f64) -> String) -> String {
    format!("{}{}", if v < 0.0 { "-" } else { "+" }, f(v.abs()))
}

/// A share as "12 %".
pub(crate) fn percent(share: f64) -> String {
    format!("{:.0} %", 100.0 * share + 0.0)
}

/// "12 % less than usual", "as usual", "twice as much as usual"; `usual` > 0.
pub(crate) fn against_usual(words: &Words, now: f64, usual: f64) -> String {
    if usual <= 0.0 {
        return words.text("usual.none", &[]);
    }
    let r = now / usual;
    if (r - 1.0).abs() < 0.05 {
        words.text("usual.same", &[])
    } else if r >= 2.0 {
        words.text("usual.times", &[("n", &format!("{r:.1}"))])
    } else if r > 1.0 {
        words.text("usual.more", &[("p", &percent(r - 1.0))])
    } else {
        words.text("usual.less", &[("p", &percent(1.0 - r))])
    }
}
