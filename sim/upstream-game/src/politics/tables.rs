//! Tables of the camps, governments and coalitions (`regions/common/politics.toml`).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::data::{Config, PolicyKind, Status};

/// Seats and votes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParliamentRules {
    pub seats: u32,
    /// Votes a government needs.
    pub majority: u32,
    /// Vote share of the player's camp at the approval that just wins an election.
    pub win_share: f64,
    pub share_per_point: f64,
    pub share_min: f64,
    pub share_max: f64,
    pub discontent_weight: f64,
    pub discontent_min: f64,
    /// Vote share below which a camp wins no seat.
    pub entry_share: f64,
    pub status: Status,
    pub source: String,
}

/// Part of a group that a camp stands for.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampGroup {
    pub group: String,
    pub share: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampDef {
    pub id: String,
    pub name: String,
    /// Whom it stands for, in words.
    pub about: String,
    pub groups: Vec<CampGroup>,
    pub status: Status,
    pub source: String,
}

/// How a programme is put together.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgendaRules {
    pub items_min: usize,
    pub items_max: usize,
    pub first_vote: u32,
    pub spacing: u32,
    pub min_support: f64,
    pub public_weight: f64,
    pub tolerance: f64,
    pub repeal_from: f64,
    pub repeal_public_loss: f64,
    pub weaken_share: f64,
    pub jitter: f64,
    pub rest_passed: u32,
    pub rest_failed: u32,
    pub status: Status,
    pub source: String,
}

/// Votes on bills, the player's means against them, compromises.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoteRules {
    pub max_chance: f64,
    pub base: f64,
    pub public_weight: f64,
    pub spread: f64,
    pub counter_pressure: f64,
    pub counter_capital: f64,
    pub campaign_base: f64,
    pub campaign_share: f64,
    pub campaign_capital: f64,
    pub compromise_max: f64,
    pub compromise_base: f64,
    pub compromise_spread: f64,
    pub compromise_capital: f64,
    pub motion_government_weight: f64,
    pub status: Status,
    pub source: String,
}

/// A law a government may introduce.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntroduceLaw {
    pub law: String,
    pub from_year: i32,
    /// Shares of the range between "not in force" and the strictest setting.
    pub level: f64,
    pub strict: f64,
    /// The water fund pays it: only with a reserve.
    #[serde(default)]
    pub needs_reserve: bool,
    /// Only as an answer to an event.
    #[serde(default)]
    pub only_after: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntroduceRules {
    pub min_reserve_gdp: f64,
    pub law: Vec<IntroduceLaw>,
    pub status: Status,
    pub source: String,
}

/// Laws a government turns to after an event.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventLaws {
    pub id: String,
    pub stricter: Vec<String>,
    #[serde(default)]
    pub looser: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactRules {
    pub vote_after: u32,
    pub tolerance: f64,
    pub drought_shortage: f64,
    pub flood_damage_gdp: f64,
    pub debt_years: f64,
    pub event: Vec<EventLaws>,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalitionRules {
    pub second_demand_from: f64,
    pub second_veto_from: f64,
    pub deadline: u32,
    pub promised_law_factor: f64,
    pub minority_factor: f64,
    pub kept_capital: f64,
    pub broken_capital: f64,
    pub broken_points: f64,
    pub broken_seasons: u32,
    pub leave_chance: f64,
    pub early_election: u32,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JuniorRules {
    pub min_seats: u32,
    /// Laws the junior partner passes itself.
    pub field: Vec<String>,
    pub law_factor: f64,
    pub capital_gain_factor: f64,
    pub capital_returned: f64,
    pub motion_bonus: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoliticsTables {
    pub parliament: ParliamentRules,
    pub camp: Vec<CampDef>,
    pub agenda: AgendaRules,
    pub vote: VoteRules,
    pub introduce: IntroduceRules,
    pub react: ReactRules,
    pub coalition: CoalitionRules,
    pub junior: JuniorRules,
    pub text: BTreeMap<String, String>,
    /// Real parties with their positions (`politics/positions.toml` of the region), for elections by the voter model.
    #[serde(skip)]
    pub parties: Vec<CampDef>,
}

impl PoliticsTables {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("politics.toml: {e}"))
    }

    pub fn camp(&self, id: &str) -> Option<&CampDef> {
        let mut all = self.camp.iter().chain(&self.parties);
        all.find(|c| c.id == id)
    }

    /// The camps or parties of a campaign.
    pub fn sitting(&self, st: &crate::state::CountryState) -> &[CampDef] {
        if st.elections.is_some() {
            &self.parties
        } else {
            &self.camp
        }
    }

    /// Faults of the tables against the groups and laws of `cfg`.
    pub fn validate(&self, cfg: &Config) -> Vec<String> {
        let mut errs = Vec::new();
        for (what, source) in [
            ("parliament", &self.parliament.source),
            ("agenda", &self.agenda.source),
            ("vote", &self.vote.source),
            ("introduce", &self.introduce.source),
            ("react", &self.react.source),
            ("coalition", &self.coalition.source),
            ("junior", &self.junior.source),
        ]
        .into_iter()
        .chain(self.camp.iter().map(|c| (c.id.as_str(), &c.source)))
        {
            if source.trim().is_empty() {
                errs.push(format!("politics {what}: empty source"));
            }
        }
        if self.camp.is_empty() || self.camp.iter().any(|c| c.id == super::PLAYER) {
            errs.push("politics: needs camps, none with the id of the player's".into());
        }
        let every = || self.camp.iter().chain(&self.parties);
        for g in every().flat_map(|c| &c.groups) {
            if cfg.group(&g.group).is_none() {
                errs.push(format!("politics: unknown group {}", g.group));
            }
        }
        for set in [&self.camp, &self.parties] {
            for g in cfg.groups.iter().filter(|_| !set.is_empty()) {
                let all = set.iter().flat_map(|c| &c.groups);
                let sum: f64 = all.filter(|x| x.group == g.id).map(|x| x.share).sum();
                if (sum - 1.0).abs() > 1e-9 {
                    errs.push(format!("politics: the camps take {sum} of group {}", g.id));
                }
            }
        }
        let events = self
            .react
            .event
            .iter()
            .flat_map(|e| e.stricter.iter().chain(&e.looser));
        let laws = self.introduce.law.iter().map(|l| &l.law);
        for id in laws.chain(&self.junior.field).chain(events) {
            if cfg.policy(id).is_none() {
                errs.push(format!("politics: unknown law {id}"));
            }
        }
        for l in &self.introduce.law {
            let level = cfg
                .policy(&l.law)
                .is_some_and(|d| d.kind != PolicyKind::Allocation);
            if level && !(0.0 < l.level && l.level <= l.strict && l.strict <= 1.0) {
                errs.push(format!("politics: levels of {} out of order", l.law));
            }
        }
        for key in super::text::KEYS {
            if !self.text.contains_key(*key) {
                errs.push(format!("politics: no text {key}"));
            }
        }
        errs
    }
}

/// Time in which the two largest camps govern together (`[grand_coalition]` of `society.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrandCoalition {
    /// Elections of this year and later are free.
    pub until_year: i32,
    pub status: Status,
    pub source: String,
}
