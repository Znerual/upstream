//! Who runs the water administration when real parties govern, and what a party out of office can do (`docs/modules/politics-voters.md`,
//! section 20). Acts only while the voter model holds the elections (`CountryState::elections`); without it the player always administers.

use serde::{Deserialize, Serialize};

use super::{PLAYER, PoliticsTables, Role, agenda};
use crate::data::{Config, PolicyDef};
use crate::opposition::{adoption_probability, public_support};
use crate::state::{CountryState, ProjectPhase, SEASONS_PER_YEAR};
use crate::turn::Event;
use crate::voters::coupling::{self, Rules};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignRules {
    /// Points of approval of one order, the part left after a season, the most at a time.
    pub points: f64,
    pub kept: f64,
    pub most: f64,
    pub capital: f64,
    /// Seasons before an election in which it can be ordered.
    pub seasons: u32,
}

/// Members of parliament a motion needs.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionRules {
    pub year: i32,
    pub before: u32,
    pub since: u32,
}

/// What a government without the player spends on water works in a year.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GovernmentRules {
    pub room: f64,
    pub debt_limit: f64,
    pub reliability: f64,
    pub orders: f64,
    pub knowledge_lag: i32,
    pub research: f64,
}

/// A change of who runs the water administration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    /// First season under the new administration.
    pub from: u32,
    /// The player runs it.
    pub player: bool,
    /// Party that holds the water portfolio.
    pub holder: String,
    pub debt_meur: f64,
    /// Works under construction that go on.
    pub building: u32,
}

/// Works of one kind that a government without the player ordered.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Works {
    pub season: u32,
    /// Id of the project.
    pub project: String,
    pub count: u32,
    pub meur: f64,
}

/// What persists between seasons, part of `voters::coupling::State`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Office {
    pub changes: Vec<Change>,
    /// Points of approval of the running election campaign.
    pub campaign: f64,
    /// Season of the last order for it.
    pub campaigned: Option<u32>,
    pub works: Vec<Works>,
}

/// Seasons for which the works of a government are kept.
const REMEMBERED: u32 = 20;

fn rules(cfg: &Config) -> Option<&Rules> {
    Some(&cfg.voters.as_ref()?.coupling.as_ref()?.rules)
}

/// Party of the government for whose voters water law matters most: the share among the farmers and the utilities. `None` without parties.
pub fn portfolio(cfg: &Config, st: &CountryState) -> Option<String> {
    let t = cfg.politics.as_ref()?;
    let s = st.elections.as_ref()?;
    if st.politics.role.leads() {
        return Some(PLAYER.into());
    }
    let weight = |id: &str| {
        let real = if id == PLAYER { s.party_id()? } else { id };
        let groups = &t.camp(real)?.groups;
        let of = groups
            .iter()
            .filter(|g| ["farmers", "utilities"].contains(&g.group.as_str()));
        Some(of.map(|g| g.share).sum::<f64>())
    };
    let own = (st.politics.role == Role::Junior).then(|| PLAYER.to_string());
    let all = st.politics.camps.iter().cloned().chain(own);
    all.map(|id| (weight(&id).unwrap_or(-1.0), id))
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
        .map(|x| x.1)
}

/// Whether the player runs the water administration: works, fund, research, treaties, enforcement.
pub fn administers(cfg: &Config, st: &CountryState) -> bool {
    st.elections.is_none()
        || match st.politics.role {
            Role::Alone | Role::Coalition | Role::Minority => true,
            Role::Junior => portfolio(cfg, st).is_some_and(|p| p == PLAYER),
            Role::Opposition => false,
        }
}

/// A block of votes on a proposal of the player.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub camps: Vec<String>,
    pub seats: u32,
    /// Chance that it agrees.
    pub chance: f64,
    pub governs: bool,
    /// A partner of the government that loses too much and blocks it.
    pub veto: Option<String>,
}

/// The vote of parliament on a proposal from outside the government.
#[derive(Clone, Debug, PartialEq)]
pub struct Vote {
    pub own: u32,
    /// The player's party has too few members for a motion: a petition of the people without own votes.
    pub petition: bool,
    pub blocks: Vec<Block>,
    pub chance: f64,
}

/// Members a motion needs in a year.
pub fn members_needed(cfg: &Config, year: i32) -> u32 {
    rules(cfg).map_or(0, |r| {
        let m = r.motion.get();
        if year < m.year { m.before } else { m.since }
    })
}

/// How parliament votes on `level`/`choice` of a law that the player proposes; `None` without real parties.
pub fn vote(
    cfg: &Config,
    st: &CountryState,
    def: &PolicyDef,
    level: f64,
    choice: Option<&str>,
) -> Option<Vote> {
    let t: &PoliticsTables = cfg.politics.as_ref()?;
    st.elections.as_ref()?;
    let ps = st.policy(&def.id)?;
    let public = public_support(cfg, st, def, level, choice);
    let w = t.vote.motion_government_weight;
    let of = |id: &str| {
        t.camp(id).map_or(0.0, |c| {
            let now = (ps.level, ps.choice.as_deref());
            agenda::camp_support(cfg, st, c, def, now, (level, choice))
        })
    };
    let p = &st.politics;
    let chance = |own: f64, bonus: f64| {
        let centre = cfg.rules.opposition.centre;
        adoption_probability(cfg, centre + bonus, (1.0 - w) * public + w * own)
    };
    let mut blocks = Vec::new();
    if !p.camps.is_empty() {
        let seats: u32 = p.camps.iter().map(|c| p.seats_of(c)).sum();
        let own: f64 = p
            .camps
            .iter()
            .map(|c| f64::from(p.seats_of(c)) * of(c))
            .sum();
        let least = p
            .camps
            .iter()
            .map(|c| (of(c), c))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let veto = least
            .filter(|x| p.camps.len() > 1 && x.0 < -t.agenda.tolerance)
            .map(|x| x.1.clone());
        let bonus = if p.role == Role::Junior {
            t.junior.motion_bonus
        } else {
            0.0
        };
        blocks.push(Block {
            camps: p.camps.clone(),
            seats,
            chance: if veto.is_some() {
                0.0
            } else {
                chance(own / f64::from(seats.max(1)), bonus)
            },
            governs: true,
            veto,
        });
    }
    for (id, seats) in &p.seats {
        if id != PLAYER && !p.camps.contains(id) && *seats > 0 {
            blocks.push(Block {
                camps: vec![id.clone()],
                seats: *seats,
                chance: chance(of(id), 0.0),
                governs: false,
                veto: None,
            });
        }
    }
    let seats = p.seats_of(PLAYER);
    let petition = seats < members_needed(cfg, st.year());
    let own = if petition { 0 } else { seats };
    let (_, majority) = super::chamber(t, st);
    // Every way the blocks can vote: at most seven parties.
    let passed = (0..1u32 << blocks.len())
        .map(|set| {
            let yes = |i: usize| set >> i & 1 == 1;
            let mut votes = own;
            let mut p = 1.0;
            for (i, b) in blocks.iter().enumerate() {
                if yes(i) {
                    votes += b.seats;
                    p *= b.chance;
                } else {
                    p *= 1.0 - b.chance;
                }
            }
            if votes >= majority { p } else { 0.0 }
        })
        .sum();
    Some(Vote {
        own,
        petition,
        blocks,
        chance: passed,
    })
}

/// Whether an election campaign can be ordered now, and what it costs.
pub fn check_campaign(cfg: &Config, st: &CountryState) -> Result<f64, String> {
    let (Some(r), Some(s)) = (rules(cfg), st.elections.as_ref()) else {
        return Err("elections are simple in this run".into());
    };
    let c = r.campaign.get();
    if st.next_election_season > st.season + c.seasons {
        return Err("the election is too far away for a campaign".into());
    }
    if s.office.campaigned == Some(st.season) {
        return Err("your campaign of this season is ordered already".into());
    }
    if s.office.campaign + 1e-9 >= c.most {
        return Err("more campaigning has no effect".into());
    }
    Ok(c.capital)
}

/// Political capital of an order.
pub fn campaign_capital(cfg: &Config) -> f64 {
    rules(cfg).map_or(0.0, |r| r.campaign.get().capital)
}

/// Points of approval that the campaign has after another order.
pub fn campaign_after(cfg: &Config, st: &CountryState) -> f64 {
    let (Some(r), Some(s)) = (rules(cfg), st.elections.as_ref()) else {
        return 0.0;
    };
    let c = r.campaign.get();
    (s.office.campaign + c.points).min(c.most)
}

/// The order: takes the capital and adds the points.
pub fn campaign(cfg: &Config, st: &mut CountryState) -> Result<(), String> {
    let capital = check_campaign(cfg, st)?;
    if st.political_capital < capital {
        return Err(format!(
            "not enough political capital ({capital:.1} needed, {:.1} available)",
            st.political_capital
        ));
    }
    let after = campaign_after(cfg, st);
    st.political_capital -= capital;
    let season = st.season;
    if let Some(s) = st.elections.as_mut() {
        s.office.campaign = after;
        s.office.campaigned = Some(season);
    }
    Ok(())
}

/// The season is over: part of the campaign is forgotten.
pub fn fade(cfg: &Config, st: &mut CountryState) {
    let kept = rules(cfg).map_or(0.0, |r| r.campaign.get().kept);
    let now = st.season;
    if let Some(s) = st.elections.as_mut() {
        s.office.campaign *= kept;
        if s.office.campaign < 0.1 {
            s.office.campaign = 0.0;
        }
        s.office.works.retain(|w| w.season + REMEMBERED >= now);
    }
}

/// Notes a new administration from the present season on; an open offer to join the government is waited for.
pub fn note(cfg: &Config, st: &mut CountryState, events: &mut Vec<Event>) {
    if st.elections.is_none() || st.politics.offers.iter().any(|o| o.junior) {
        return;
    }
    let player = administers(cfg, st);
    let holder = portfolio(cfg, st).unwrap_or_default();
    let change = Change {
        from: st.season,
        player,
        holder,
        debt_meur: st.debt_meur,
        building: st
            .projects
            .iter()
            .filter(|p| matches!(p.phase, ProjectPhase::Building { .. }))
            .count() as u32,
    };
    let s = st.elections.as_mut().expect("checked");
    let last = s.office.changes.last();
    let told = last.is_some();
    if last.is_some_and(|c| c.player == player && c.holder == change.holder) {
        return;
    }
    let moved = last.is_some_and(|c| c.player != player);
    s.office.changes.push(change.clone());
    if told && moved {
        events.push(Event::Administration {
            player,
            holder: change.holder,
            camps: st.politics.camps.clone(),
            debt_meur: change.debt_meur,
            building: change.building,
        });
    }
}

/// Whether the player ran the administration in a season of the past.
pub fn administered(st: &CountryState, season: u32) -> bool {
    st.elections.as_ref().is_none_or(|s| {
        let last = s.office.changes.iter().rfind(|c| c.from <= season);
        last.is_none_or(|c| c.player)
    })
}

/// How much weight a government gives the rivers beside the duties: from what the minimum flow of rivers would bring its voters.
pub fn river_weight(cfg: &Config, st: &CountryState) -> f64 {
    let (Some(t), Some(def)) = (&cfg.politics, cfg.policy("env_flow")) else {
        return 1.0;
    };
    let (mut sum, mut all) = (0.0, 0.0);
    for id in &st.politics.camps {
        let Some(c) = t.camp(id) else { continue };
        let w = f64::from(st.politics.seats_of(id));
        sum += w * agenda::camp_support(cfg, st, c, def, (def.default, None), (def.max, None));
        all += w;
    }
    (1.0 + 0.1 * sum / f64::max(all, 1.0)).clamp(0.5, 2.0)
}

/// The rules of a government without the player.
pub fn government_rules(cfg: &Config) -> Option<GovernmentRules> {
    rules(cfg).map(|r| r.government.get())
}

/// The fund owes more than the limit up to which a government without the player borrows.
pub fn over_the_limit(cfg: &Config, st: &CountryState) -> bool {
    st.elections.is_some()
        && rules(cfg)
            .is_some_and(|r| st.debt_meur > r.government.get().debt_limit * st.gdp_meur_year)
}

/// A government answers a debt once in a term (`agenda::react`). Beyond its own limit it does so every year, until no answer is left that its
/// voters bear: first cuts, then the levy, then the tariff.
pub fn answer_debt_again(st: &mut CountryState) {
    let open = st.politics.bills.iter().any(|b| b.reason == "debt");
    if st.season.is_multiple_of(SEASONS_PER_YEAR) && !open {
        st.politics.reacted.retain(|e| e != "debt");
    }
}

/// A disaster under another government: it falls, and the country votes within a year.
pub fn government_falls(st: &mut CountryState, events: &mut Vec<Event>) {
    (st.unrest_streak, st.epidemic_streak) = (0, 0);
    let early = st.season + SEASONS_PER_YEAR;
    if st.next_election_season <= early {
        // The country votes soon anyway.
        return;
    }
    st.next_election_season = early;
    events.push(Event::GovernmentFalls {
        camps: st.politics.camps.clone(),
        seasons: SEASONS_PER_YEAR,
    });
}

/// Effects of an election on the vote, logarithms: the water policy for the party that ran it, the campaign for the player's.
pub fn pushes(cfg: &Config, st: &CountryState, approval: f64) -> coupling::Push {
    let (Some(s), Some(t)) = (
        st.elections.as_ref(),
        cfg.voters.as_ref().and_then(|v| v.coupling.as_ref()),
    ) else {
        return coupling::Push::default();
    };
    let campaign = coupling::water(t, 50.0 + s.office.campaign);
    let water = coupling::water(t, approval);
    let holder = portfolio(cfg, st);
    if administers(cfg, st) {
        return coupling::Push {
            own: water + campaign,
            other: None,
        };
    }
    coupling::Push {
        own: campaign,
        other: holder.map(|h| (coupling::index(s, &h), water)),
    }
}
