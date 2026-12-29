//! The time after a lost election: the player keeps the water administration (works, fund,
//! research, treaties, enforcement) but no longer passes laws. Instead the player tables motions.
//! The government votes on a motion at the end of the season and adopts it with a probability that
//! grows with the approval of the player's water policy and with the groups that want the change;
//! what it passes is a compromise between the law in force and the law asked for. The next won
//! election brings the player back into government.
//!
//! The state is one field, `CountryState::opposition_since`; the values are `[opposition]` of
//! `regions/common/rules.toml`.

use crate::data::{Config, PolicyDef, PolicyKind};
use crate::policy;
use crate::politics::office::{self, Vote};
use crate::rng;
use crate::state::{CountryState, Pending};

/// What a motion asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask<'a> {
    Change {
        level: f64,
        choice: Option<&'a str>,
    },
    /// Back to the default.
    Repeal,
}

/// A valid motion before the vote.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    /// Political capital it costs, whatever the vote.
    pub capital: f64,
    /// Chance that the government adopts it.
    pub probability: f64,
    /// The law the government would pass: for a change of level a compromise, for a choice or a
    /// repeal what was asked.
    pub level: f64,
    pub choice: Option<String>,
    pub delay_seasons: u32,
    /// Paid by the fund when the law is passed.
    pub money_meur: f64,
    /// How the parties vote; `None` without real parties.
    pub vote: Option<Vote>,
}

/// Change of the mean target approval (points, weighted by size and influence of the groups) when
/// the law of `def` moves from the one in force to `level`/`choice`: how much the country wants it.
pub fn public_support(
    cfg: &Config,
    st: &CountryState,
    def: &PolicyDef,
    level: f64,
    choice: Option<&str>,
) -> f64 {
    let Some(ps) = st.policy(&def.id) else {
        return 0.0;
    };
    let now = policy::stance_points(def, ps.level, ps.choice.as_deref());
    let next = policy::stance_points(def, level, choice);
    let (mut sum, mut weight) = (0.0, 0.0);
    for g in &st.groups {
        let w = g.share * cfg.group(&g.id).map_or(1.0, |d| d.influence);
        let of = |v: &[(String, f64)]| -> f64 {
            v.iter().filter(|(id, _)| *id == g.id).map(|s| s.1).sum()
        };
        sum += w * (of(&next) - of(&now));
        weight += w;
    }
    if weight > 0.0 { sum / weight } else { 0.0 }
}

/// Chance that the government adopts a motion at mean approval `approval` and `support`.
pub fn adoption_probability(cfg: &Config, approval: f64, support: f64) -> f64 {
    let o = &cfg.rules.opposition;
    let x = (approval + o.support_weight * support - o.centre) / o.spread;
    o.max_probability / (1.0 + (-x).exp())
}

/// Approval and support that count in the vote on a motion. With camps (`politics`) the support is
/// that of the country and of the government's camps together, and a partner's word weighs more.
fn vote_terms(
    cfg: &Config,
    st: &CountryState,
    def: &PolicyDef,
    level: f64,
    choice: Option<&str>,
) -> (f64, f64) {
    let approval = st.mean_approval(cfg);
    let public = public_support(cfg, st, def, level, choice);
    let Some(t) = cfg.politics.as_ref().filter(|_| st.politics.others_lead()) else {
        return (approval, public);
    };
    let w = t.vote.motion_government_weight;
    let own = crate::politics::agenda::government_support(cfg, st, def, level, choice);
    let bonus = if st.politics.role == crate::politics::Role::Junior {
        t.junior.motion_bonus
    } else {
        0.0
    };
    (approval + bonus, (1.0 - w) * public + w * own)
}

/// Checks a motion and says what it costs, its chance and what would be passed.
pub fn motion(cfg: &Config, st: &CountryState, id: &str, ask: Ask) -> Result<Motion, String> {
    let def = cfg
        .policy(id)
        .ok_or_else(|| format!("unknown policy {id}"))?;
    let ps = st.policy(id).ok_or("no state for policy")?;
    let o = &cfg.rules.opposition;
    let (level, choice, cost) = match ask {
        Ask::Change { level, choice } => {
            policy::check_change(def, ps, level, choice)?;
            if let Some(why) = crate::economy2::passengers::tickets::refused(cfg, st, def) {
                return Err(why.into());
            }
            let cost = policy::enact_capital_cost(cfg, st, def, level, choice);
            if def.kind == PolicyKind::Allocation {
                (0.0, choice.map(str::to_string), cost)
            } else {
                (
                    ps.level + o.compromise_share * (level - ps.level),
                    None,
                    cost,
                )
            }
        }
        Ask::Repeal => {
            if !ps.in_force(def) {
                return Err("policy is not in force".into());
            }
            let cost = def.capital_cost * cfg.rules.capital.repeal_capital_factor;
            (def.default, def.default_choice.clone(), cost)
        }
    };
    // Real parties vote as blocks; a party with too few members needs a petition of the people, which costs as much as a law.
    let vote = office::vote(cfg, st, def, level, choice.as_deref());
    let capital = if vote.as_ref().is_some_and(|v| v.petition) {
        cost
    } else {
        cost * o.motion_capital_factor
    };
    if st.political_capital < capital {
        return Err(format!(
            "not enough political capital for a motion ({capital:.1} needed, {:.1} available)",
            st.political_capital
        ));
    }
    let probability = match &vote {
        Some(v) => v.chance,
        None => {
            let (approval, support) = vote_terms(cfg, st, def, level, choice.as_deref());
            adoption_probability(cfg, approval, support)
        }
    };
    let delay = match ask {
        Ask::Change { .. } => policy::law_delay(cfg, st, def),
        Ask::Repeal => 0,
    };
    Ok(Motion {
        capital,
        probability,
        level,
        choice,
        delay_seasons: delay,
        money_meur: match ask {
            Ask::Change { .. } => def.money_cost_meur,
            Ask::Repeal => 0.0,
        },
        vote,
    })
}

/// Tables a motion: takes the capital and draws the vote. An adopted law enters into force after
/// its delay. Returns the motion and whether it was adopted.
pub fn vote(
    cfg: &Config,
    st: &mut CountryState,
    id: &str,
    ask: Ask,
) -> Result<(Motion, bool), String> {
    let m = motion(cfg, st, id, ask)?;
    st.political_capital -= m.capital;
    let adopted = rng::next_f64(&mut st.rng) < m.probability;
    if adopted && let Some(ps) = st.policies.iter_mut().find(|p| p.id == id) {
        if m.delay_seasons == 0 {
            ps.level = m.level;
            if m.choice.is_some() {
                ps.choice.clone_from(&m.choice);
            }
            ps.pending = None;
        } else {
            ps.pending = Some(Pending {
                level: m.level,
                choice: m.choice.clone(),
                seasons_left: m.delay_seasons,
            });
        }
    }
    Ok((m, adopted))
}

/// The player loses office: political capital drops; a second defeat in a row changes nothing.
pub fn leave_office(cfg: &Config, st: &mut CountryState) {
    if st.opposition_since.is_none() {
        st.opposition_since = Some(st.season);
        st.political_capital *= cfg.rules.opposition.capital_kept;
    }
}

/// Factor on the gain of political capital per season.
pub fn capital_gain_factor(cfg: &Config, st: &CountryState) -> f64 {
    if st.in_opposition() {
        cfg.rules.opposition.capital_gain_factor
    } else {
        crate::politics::capital_gain_factor(cfg, st)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    fn opposition(approval: f64) -> (Config, CountryState) {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.political_capital = 100.0;
        for g in &mut st.groups {
            g.approval = approval;
        }
        leave_office(&cfg, &mut st);
        (cfg, st)
    }

    const ASK: Ask = Ask::Change {
        level: 1.0,
        choice: None,
    };

    #[test]
    fn losing_office_costs_capital_once() {
        let (cfg, mut st) = opposition(50.0);
        let left = 100.0 * cfg.rules.opposition.capital_kept;
        assert_eq!(st.political_capital, left);
        assert!(capital_gain_factor(&cfg, &st) < 1.0);
        st.season = 8;
        leave_office(&cfg, &mut st);
        assert_eq!(st.political_capital, left);
        assert_eq!(st.opposition_since, Some(0));
    }

    #[test]
    fn a_motion_passes_more_often_with_approval_and_support() {
        let cfg = test_config();
        let p = |a: f64, s: f64| adoption_probability(&cfg, a, s);
        assert!(p(60.0, 0.0) > p(40.0, 0.0));
        assert!(p(50.0, 4.0) > p(50.0, -4.0));
        for a in [0.0, 50.0, 100.0] {
            assert!((0.0..=cfg.rules.opposition.max_probability).contains(&p(a, 0.0)));
        }
    }

    #[test]
    fn support_follows_the_groups() {
        let (cfg, st) = opposition(50.0);
        // The same change is wanted less when every group that backs it is away.
        let def = cfg.policy("fertiliser_limit").unwrap();
        let all = public_support(&cfg, &st, def, 1.0, None);
        let mut without = st.clone();
        for g in &mut without.groups {
            if def.supporters.iter().any(|s| s.group == g.id) {
                g.share = 0.0;
            }
        }
        assert!(public_support(&cfg, &without, def, 1.0, None) < all);
        assert_eq!(public_support(&cfg, &st, def, def.default, None), 0.0);
    }

    #[test]
    fn an_adopted_motion_is_a_compromise_and_a_lost_one_changes_nothing() {
        let (cfg, st) = opposition(60.0);
        let (mut adopted, mut rejected) = (0, 0);
        for seed in 0..60 {
            let mut s = st.clone();
            s.rng = seed;
            let (m, yes) = vote(&cfg, &mut s, "fertiliser_limit", ASK).unwrap();
            assert!((s.political_capital - (st.political_capital - m.capital)).abs() < 1e-9);
            let ps = s.policy("fertiliser_limit").unwrap();
            assert_eq!(ps.level, 0.0, "the delay applies");
            if yes {
                adopted += 1;
                let p = ps.pending.as_ref().unwrap();
                assert!((p.level - cfg.rules.opposition.compromise_share).abs() < 1e-12);
            } else {
                rejected += 1;
                assert!(ps.pending.is_none());
            }
        }
        assert!(adopted > 5 && rejected > 5, "{adopted} of 60 adopted");
    }

    #[test]
    fn a_motion_is_cheaper_than_a_law_and_checked_like_one() {
        let (cfg, mut st) = opposition(50.0);
        let def = cfg.policy("fertiliser_limit").unwrap();
        let m = motion(&cfg, &st, &def.id, ASK).unwrap();
        assert!(m.capital < policy::enact_capital_cost(&cfg, &st, def, 1.0, None));
        let bad = Ask::Change {
            level: 7.0,
            choice: None,
        };
        assert!(motion(&cfg, &st, &def.id, bad).is_err());
        assert!(motion(&cfg, &st, &def.id, Ask::Repeal).is_err());
        st.political_capital = 0.0;
        assert!(
            motion(&cfg, &st, &def.id, ASK)
                .unwrap_err()
                .contains("political capital")
        );
    }

    #[test]
    fn a_repeal_by_the_government_costs_no_credibility() {
        let (cfg, mut st) = opposition(90.0);
        let i = st.policies.iter().position(|p| p.id == "env_flow").unwrap();
        let credibility = st.credibility;
        for seed in 0..60 {
            st.political_capital = 100.0;
            st.policies[i].level = 0.4;
            st.rng = seed;
            if vote(&cfg, &mut st, "env_flow", Ask::Repeal).unwrap().1 {
                assert_eq!(st.policies[i].level, 0.0);
                assert_eq!(st.credibility, credibility);
                return;
            }
        }
        panic!("no motion passed in 60 votes");
    }
}
