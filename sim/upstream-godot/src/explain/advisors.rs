//! Advisors: five people whose interests differ, each with rules on what the player may know.
//!
//! [`facts`] collects the numbers of the season that a station measured, a research node estimates
//! or the administration has in its records. A fact the player may not know is absent, and a rule
//! that needs it stays silent, so no advice gives away the hidden state. The people, their rules
//! and their sentences are data (`regions/common/advisors.toml`).
//!
//! Every season the most urgent rule above a threshold speaks, and beside it the most urgent rule on
//! the same topic by somebody with another stance: at most two voices, none when all is calm or the
//! player switched them off. On request ([`council`]) all five say what they think.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};
use upstream_sim::{
    observe::stations::Measurand, quality::sources::TreatmentLevel as SewageLevel,
    water_use::Sector,
};

use super::{Ctx, causes::count_text, fog::Source, percent, place, record::PlaceKind};
use crate::{actions::Campaign, game::Game, water::TreatmentLevel};

/// One sentence of one advisor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Advice {
    /// Id of the rule, empty for "nothing to say".
    pub rule: String,
    /// Id and name of the advisor.
    pub who: String,
    pub name: String,
    pub topic: String,
    pub text: String,
    pub units: Vec<usize>,
    /// Order, window or page behind it (as [`super::causes::Link::open`]; `cause:<id>` for a page).
    pub open: String,
}

/// What the campaign keeps of the advisors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Whether they speak without being asked.
    pub enabled: bool,
    /// What they said about the last season without being asked.
    pub said: Vec<Advice>,
    /// Season of the campaign in which a rule was last heard that way.
    heard: BTreeMap<String, u32>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            enabled: true,
            said: Vec::new(),
            heard: BTreeMap::new(),
        }
    }
}

/// A number the player may know.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub value: f64,
    pub text: String,
    /// Where it was found.
    pub unit: Option<usize>,
}

pub type Facts = BTreeMap<&'static str, Fact>;

// ---------------------------------------------------------------------------------------------
// The table
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub threshold: f64,
    pub cooldown_seasons: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Advisor {
    pub id: String,
    pub name: String,
    pub quiet: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub fact: String,
    pub full: f64,
}

fn one() -> f64 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub who: String,
    pub topic: String,
    pub stance: String,
    pub when: Vec<Condition>,
    pub score: Score,
    #[serde(default = "one")]
    pub weight: f64,
    #[serde(default)]
    pub at: String,
    pub text: String,
    pub open: String,
}

/// A condition of a rule, written "fact > number", "fact < number" or "unknown fact".
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub enum Condition {
    Above(String, f64),
    Below(String, f64),
    Unknown(String),
}

impl TryFrom<String> for Condition {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let bad = || format!("bad condition {text:?}: \"fact > number\" or \"unknown fact\"");
        match text.split_whitespace().collect::<Vec<_>>()[..] {
            ["unknown", fact] => Ok(Self::Unknown(fact.into())),
            [fact, op, n] => {
                let n: f64 = n.parse().map_err(|_| bad())?;
                match op {
                    ">" => Ok(Self::Above(fact.into(), n)),
                    "<" => Ok(Self::Below(fact.into(), n)),
                    _ => Err(bad()),
                }
            }
            _ => Err(bad()),
        }
    }
}

impl Condition {
    pub fn fact(&self) -> &str {
        let (Self::Above(f, _) | Self::Below(f, _) | Self::Unknown(f)) = self;
        f
    }

    fn holds(&self, facts: &Facts) -> bool {
        let value = facts.get(self.fact()).map(|f| f.value);
        match self {
            Self::Above(_, n) => value.is_some_and(|v| v > *n),
            Self::Below(_, n) => value.is_some_and(|v| v < *n),
            Self::Unknown(_) => value.is_none(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub settings: Settings,
    pub advisor: Vec<Advisor>,
    pub rule: Vec<Rule>,
}

impl Table {
    /// The table of the repository.
    pub fn shared() -> &'static Self {
        static TABLE: OnceLock<Table> = OnceLock::new();
        TABLE.get_or_init(|| {
            Self::from_toml(include_str!("../../../../regions/common/advisors.toml"))
                .expect("regions/common/advisors.toml is valid")
        })
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        let t: Self = toml::from_str(text).map_err(|e| format!("advisors.toml: {e}"))?;
        for r in &t.rule {
            if !t.advisor.iter().any(|a| a.id == r.who) {
                return Err(format!("advisors.toml: rule {} of nobody: {}", r.id, r.who));
            }
            if r.score.full <= 0.0 {
                return Err(format!(
                    "advisors.toml: rule {}: score at {}",
                    r.id, r.score.full
                ));
            }
        }
        Ok(t)
    }

    /// Rules that hold, the most urgent first (equal ones in the order of the table).
    fn holding(&self, facts: &Facts) -> Vec<(&Rule, f64)> {
        let mut v: Vec<(&Rule, f64)> = self
            .rule
            .iter()
            .filter(|r| r.when.iter().all(|c| c.holds(facts)))
            .filter_map(|r| {
                let f = facts.get(r.score.fact.as_str())?;
                let urgency = (f.value / r.score.full).clamp(0.0, 1.0) * r.weight;
                (urgency > 0.0).then_some((r, urgency))
            })
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    fn speak(&self, rule: &Rule, facts: &Facts) -> Advice {
        let at = if rule.at.is_empty() {
            &rule.score.fact
        } else {
            &rule.at
        };
        let unit = facts.get(at.as_str()).and_then(|f| f.unit);
        let here = unit.map(place).unwrap_or_default();
        let values = facts
            .iter()
            .map(|(k, f)| (*k, f.text.as_str()))
            .chain([("place", here.as_str())]);
        // "cause:flow" is the page of the place.
        let open = match (rule.open.as_str(), unit) {
            (o @ ("cause:flow" | "cause:flood" | "cause:shortage"), Some(u)) => format!("{o}:{u}"),
            (o, _) => o.to_string(),
        };
        Advice {
            rule: rule.id.clone(),
            who: rule.who.clone(),
            name: self.name(&rule.who),
            topic: rule.topic.clone(),
            text: super::fill(&rule.text, values),
            units: unit.into_iter().collect(),
            open,
        }
    }

    fn name(&self, who: &str) -> String {
        self.advisor
            .iter()
            .find(|a| a.id == who)
            .map_or(String::new(), |a| a.name.clone())
    }

    /// The voices of a season without being asked: the most urgent rule that was not heard lately,
    /// and the one that contradicts it.
    pub fn unasked(
        &self,
        facts: &Facts,
        heard: &BTreeMap<String, u32>,
        season: u32,
    ) -> Vec<Advice> {
        let holding = self.holding(facts);
        let fresh = |r: &Rule| {
            heard
                .get(&r.id)
                .is_none_or(|s| season.saturating_sub(*s) >= self.settings.cooldown_seasons)
        };
        let Some((lead, _)) = holding
            .iter()
            .find(|(r, u)| *u >= self.settings.threshold && fresh(r))
        else {
            return Vec::new();
        };
        let against = holding
            .iter()
            .find(|(r, _)| r.topic == lead.topic && r.who != lead.who && r.stance != lead.stance);
        [Some(*lead), against.map(|a| a.0)]
            .into_iter()
            .flatten()
            .map(|r| self.speak(r, facts))
            .collect()
    }

    /// What every advisor thinks now, in the order of the table.
    pub fn all(&self, facts: &Facts) -> Vec<Advice> {
        let holding = self.holding(facts);
        self.advisor
            .iter()
            .map(|a| {
                holding.iter().find(|(r, _)| r.who == a.id).map_or_else(
                    || Advice {
                        rule: String::new(),
                        who: a.id.clone(),
                        name: a.name.clone(),
                        topic: String::new(),
                        text: a.quiet.clone(),
                        units: Vec::new(),
                        open: String::new(),
                    },
                    |(r, _)| self.speak(r, facts),
                )
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------
// What the player may know
// ---------------------------------------------------------------------------------------------

/// Names of all facts [`facts`] may give (the test of the table checks against them).
pub const NAMES: [&str; 40] = [
    "short_share",
    "household_short",
    "farm_short",
    "river_ratio",
    "river_deficit",
    "rain_ratio",
    "rain_deficit",
    "ground_loss_mm",
    "taken_mm",
    "wells_share",
    "farm_share",
    "gauges",
    "rain_gauges",
    "labs",
    "model",
    "unmeasured_share",
    "unsafe_share",
    "untreated_people",
    "raw_sewage_people",
    "raw_sewage_share",
    "flood_damage_meur",
    "debt_meur",
    "reserve_meur",
    "balance_meur",
    "loss_meur",
    "approval",
    "disapproval",
    "warming_k",
    "law_tariff",
    "law_env_flow",
    "law_pumping_quota",
    "law_public_health",
    "law_irrigation_programme",
    "law_carbon_price",
    "law_fertiliser_limit",
    "law_water_tax",
    "law_municipal_grants",
    "fell_drought",
    "fell_outbreak",
    "fell_rivers",
];

/// Laws whose loss the environmental advocate mentions.
const RIVER_LAWS: [&str; 5] = [
    "env_flow",
    "residual_flow",
    "peaking_limit",
    "fertiliser_limit",
    "drainage_ban",
];

fn meur(v: f64) -> String {
    if v.abs() >= 10.0 {
        format!("{v:.0} million EUR")
    } else {
        format!("{v:.1} million EUR")
    }
}

/// The facts of the last season.
pub fn facts(ctx: &Ctx) -> Facts {
    let mut f = Facts::new();
    let c = ctx.campaign;
    let own = |u: usize| c.ownership().is_own(u);
    let mut put = |name: &'static str, value: f64, text: String, unit: Option<usize>| {
        debug_assert!(NAMES.contains(&name), "{name}");
        if value.is_finite() {
            f.insert(name, Fact { value, text, unit });
        }
    };

    // --- records of the supply ---
    let claims = || ctx.water.uses.claims.iter().filter(|k| own(k.unit));
    let short = |sectors: &[Sector]| -> Option<(f64, usize)> {
        let (mut asked, mut missing) = (0.0, 0.0);
        let mut by: BTreeMap<usize, f64> = BTreeMap::new();
        for k in claims().filter(|k| sectors.contains(&k.sector)) {
            asked += k.requested_m3;
            missing += k.short_m3();
            *by.entry(k.unit).or_default() += k.short_m3();
        }
        let worst = by.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        (asked > 0.0).then_some((missing / asked, worst.0))
    };
    for (name, sectors) in [
        ("short_share", &Sector::ALL[..]),
        ("household_short", &[Sector::Household][..]),
        ("farm_short", &[Sector::Agriculture, Sector::Livestock][..]),
    ] {
        if let Some((share, unit)) = short(sectors) {
            put(name, share, percent(share), Some(unit));
        }
    }
    let (mut taken, mut wells, mut farms) = (0.0, 0.0, 0.0);
    for d in ctx.water.uses.draws.iter().filter(|d| own(d.unit)) {
        taken += d.m3;
        if matches!(d.from.kind, PlaceKind::Wells | PlaceKind::Spring) {
            wells += d.m3;
        }
        if matches!(d.sector, Sector::Agriculture | Sector::Livestock) {
            farms += d.m3;
        }
    }
    let mask = c.ownership().own_mask();
    let reaches = &ctx.game.package().reaches;
    let now = ctx.water.ledger.area(reaches, &mask);
    if taken > 0.0 {
        put("wells_share", wells / taken, percent(wells / taken), None);
        put("farm_share", farms / taken, percent(farms / taken), None);
        let mm = now.mm(taken);
        put("taken_mm", mm, format!("{mm:.1} mm"), None);
    }

    // --- stations and research ---
    let k = &ctx.game.knowledge;
    let count = |m: Measurand| {
        k.network
            .stations
            .iter()
            .filter(|s| !s.failed)
            .filter_map(|s| k.network.types.types.get(&s.type_id))
            .filter(|t| t.channels.iter().any(|x| x.measurand == m))
            .count() as f64
    };
    for (name, m) in [
        ("gauges", Measurand::Discharge),
        ("rain_gauges", Measurand::Precipitation),
        ("labs", Measurand::FaecalColiform),
    ] {
        let n = count(m);
        put(name, n, format!("{n:.0}"), None);
    }
    let model = f64::from(u8::from(ctx.fog.model()));
    put("model", model, format!("{model:.0}"), None);
    let towns: Vec<usize> = (0..c.units())
        .filter(|u| own(*u) && claims().any(|k| k.unit == *u))
        .collect();
    let blind = towns
        .iter()
        .filter(|u| ctx.fog.flow(**u).1 != Source::Measured)
        .count() as f64
        / towns.len().max(1) as f64;
    put("unmeasured_share", blind, percent(blind), None);

    // --- what the stations say against the usual season ---
    if let Some(usual) = &ctx.usual {
        let mut worst: Option<(f64, usize)> = None;
        for u in (0..c.units()).filter(|u| own(*u)) {
            let (Some(q), Source::Measured) = ctx.fog.flow(u) else {
                continue;
            };
            let n = usual.flows[u].outflow / (usual.days.max(1) as f64 * 86_400.0);
            if n > 0.0 && worst.is_none_or(|w| q / n < w.0) {
                worst = Some((q / n, u));
            }
        }
        if let Some((r, u)) = worst {
            put("river_ratio", r, percent(r), Some(u));
            put(
                "river_deficit",
                1.0 - r,
                percent((1.0 - r).max(0.0)),
                Some(u),
            );
        }
        let n = usual.area(reaches, &mask);
        if ctx.fog.area(Measurand::Precipitation, &mask).known() && n.flows.precipitation() > 0.0 {
            let r = now.flows.precipitation() / n.flows.precipitation();
            put("rain_ratio", r, percent(r), None);
            put("rain_deficit", 1.0 - r, percent((1.0 - r).max(0.0)), None);
        }
    }
    if ctx.fog.model() {
        let loss = -now.mm(now.change.groundwater);
        put(
            "ground_loss_mm",
            loss,
            format!("{:.0} mm", loss.max(0.0)),
            None,
        );
    }

    // --- health ---
    let unsafe_share = 1.0 - ctx.outcome.safe_share;
    put("unsafe_share", unsafe_share, percent(unsafe_share), None);
    let people = |u: usize| {
        ctx.game
            .basin()
            .quality
            .as_ref()
            .and_then(|q| q.supply.as_ref())
            .and_then(|s| s.people.get(u))
            .map_or(0.0, |p| p.public)
    };
    let untreated: Vec<(usize, f64)> = (0..c.units())
        .filter(|u| own(*u) && ctx.outcome.treatment.get(*u) == Some(&TreatmentLevel::None))
        .map(|u| (u, people(u)))
        .filter(|x| x.1 > 0.0)
        .collect();
    let largest = |v: &[(usize, f64)]| v.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
    let n: f64 = untreated.iter().map(|x| x.1).sum();
    put("untreated_people", n, count_text(n), largest(&untreated));
    if let Some(q) = ctx.game.landscape.as_ref().and_then(|l| l.quality.as_ref()) {
        let plants: Vec<(usize, f64, SewageLevel)> = (0..c.units())
            .filter(|u| own(*u))
            .filter_map(|u| q.plant_summary(u).map(|(p, l)| (u, p, l)))
            .collect();
        let raw: Vec<(usize, f64)> = plants
            .iter()
            .filter(|x| x.2 == SewageLevel::None)
            .map(|x| (x.0, x.1))
            .collect();
        let n: f64 = raw.iter().map(|x| x.1).sum();
        let all: f64 = plants.iter().map(|x| x.1).sum();
        if all > 0.0 {
            put("raw_sewage_people", n, count_text(n), largest(&raw));
            put("raw_sewage_share", n / all, percent(n / all), largest(&raw));
        }
    }

    // --- floods, money, people, laws, climate ---
    let floods: Vec<(usize, f64)> = ctx
        .outcome
        .turn
        .events
        .iter()
        .filter_map(|e| match e {
            upstream_game::turn::Event::Flood {
                unit, damage_meur, ..
            } => Some((*unit, *damage_meur)),
            _ => None,
        })
        .collect();
    let damage: f64 = floods.iter().map(|x| x.1).sum();
    put("flood_damage_meur", damage, meur(damage), largest(&floods));
    let s = c.state();
    put(
        "debt_meur",
        s.debt_meur.max(0.0),
        meur(s.debt_meur.max(0.0)),
        None,
    );
    let reserve = (-s.debt_meur).max(0.0);
    put("reserve_meur", reserve, meur(reserve), None);
    let b = &ctx.outcome.turn.budget;
    let balance = b.debt_before - b.debt_after;
    put("balance_meur", balance, meur(balance), None);
    put(
        "loss_meur",
        (-balance).max(0.0),
        meur((-balance).max(0.0)),
        None,
    );
    let approval = s.mean_approval(c.config());
    put("approval", approval, format!("{approval:.0}"), None);
    put(
        "disapproval",
        100.0 - approval,
        format!("{:.0}", 100.0 - approval),
        None,
    );
    let p = c.explain.normals.period.unwrap_or_default();
    if let Some(k) = ctx.game.climate.as_ref().and_then(|g| {
        g.warming()
            .warming_vs_reference(ctx.water.year, (p.first_year, p.last_year))
    }) {
        put("warming_k", k, format!("{k:.1} °C"), None);
    }
    for (name, id) in [
        ("law_tariff", "tariff"),
        ("law_env_flow", "env_flow"),
        ("law_pumping_quota", "pumping_quota"),
        ("law_public_health", "public_health"),
        ("law_irrigation_programme", "irrigation_programme"),
        ("law_carbon_price", "carbon_price"),
        ("law_fertiliser_limit", "fertiliser_limit"),
        ("law_water_tax", "water_tax"),
        ("law_municipal_grants", "municipal_grants"),
    ] {
        // A law on its way counts with its new level: nobody asks for what was decided.
        if let Some(l) = s.policies.iter().find(|x| x.id == id) {
            let level = l.pending.as_ref().map_or(l.level, |n| n.level);
            put(name, level, percent(level), None);
        }
    }
    // Laws that another government gave up: the value fades with the years.
    for (name, fell) in [
        ("fell_drought", c.fell_against("drought")),
        ("fell_outbreak", c.fell_against("outbreak")),
        ("fell_rivers", c.fell(&RIVER_LAWS)),
    ] {
        if let Some(x) = fell {
            let text = ctx.text("law_by", &[("law", &x.law), ("camps", &x.camps)]);
            put(name, x.fresh, text, None);
        }
    }
    f
}

/// What all five think of the last season, on request; empty before the first.
pub fn council(campaign: &Campaign, game: &Game) -> Vec<Advice> {
    Ctx::new(campaign, game).map_or(Vec::new(), |ctx| Table::shared().all(&facts(&ctx)))
}

impl Campaign {
    /// Lets the advisors comment on the season just played (`SeasonOutcome` must be set).
    pub(crate) fn ask_advisors(&mut self, game: &Game) {
        let season = self.state().season;
        let state = &self.explain.advisors;
        let said = match Ctx::new(self, game) {
            Some(ctx) if state.enabled => {
                Table::shared().unasked(&facts(&ctx), &state.heard, season)
            }
            _ => Vec::new(),
        };
        let state = &mut self.explain.advisors;
        for a in &said {
            state.heard.insert(a.rule.clone(), season);
        }
        state.said = said;
    }
}
