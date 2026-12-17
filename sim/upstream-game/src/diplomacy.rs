//! Diplomacy: neighbours with relation and trust, treaties as data, compliance checks that
//! depend on monitoring, player actions, a deterministic utility-based neighbour AI, and
//! climate summits with pledges.
//!
//! Direction. `Dependency::Upstream` means the neighbour lies upstream of the country: it owes
//! border flow and water quality. `Downstream`: the country owes them. `Shared`: both owe.
//! `joint_dam` is operated by the upstream neighbour or else by the country.
//!
//! Observation. The player sees whether a neighbour keeps a treaty only through a monitoring
//! station at that neighbour's border (project site = neighbour id) or a data-sharing treaty;
//! otherwise the status is `Unknown` and the truth stays hidden. A neighbour notices the
//! player's violations with the chance `monitoring_quality` per season, or always under data
//! sharing.
//!
//! Utility. A neighbour accepts a proposal when
//! `U = w_rel relation/100 + w_trust (trust-50)/50 + w_rep (reputation-50)/50 + side/scale
//!      - cost * obligor_share * (1 + stress) + gain * beneficiary_share * (1 + stress) + noise > 0`
//! where the noise is uniform in +/- `response_noise` from the seeded generator. Obligor and
//! beneficiary shares are (1, 0) for an upstream neighbour, (0, 1) downstream, (0.5, 0.5) shared.

use crate::data::{Config, Dependency, NeighbourDef, TreatyDef, TreatyKind};
use crate::rng;
use crate::state::{CountryState, SEASONS_PER_YEAR, Sanction, TreatyInstance};
use crate::summary::{BorderObs, SeasonSummary};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DiplomacyAction {
    Propose {
        neighbour: String,
        treaty: String,
        side_payment_meur: f64,
    },
    SidePayment {
        neighbour: String,
        meur: f64,
    },
    Complaint {
        neighbour: String,
    },
    Sanction {
        neighbour: String,
        seasons: u32,
    },
    /// Leave a treaty: costs trust and reputation.
    Withdraw {
        neighbour: String,
        treaty: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Party {
    Player,
    Neighbour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ComplianceStatus {
    Compliant,
    Violated,
    /// The player cannot tell (no monitoring, no shared data).
    Unknown,
}

/// One line of the compliance panel.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComplianceReport {
    pub neighbour: String,
    pub treaty: String,
    pub party: Party,
    pub status: ComplianceStatus,
    /// Relative shortfall when violated and known, else 0.
    pub severity: f64,
}

/// Result of the season's treaty check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreatyCheck {
    pub reports: Vec<ComplianceReport>,
    /// Player violations the neighbour noticed: (neighbour, treaty, severity).
    pub player_violations_noticed: Vec<(String, String, f64)>,
    /// Neighbour violations that happened but are invisible to the player (for tests and debrief).
    pub hidden_neighbour_violations: Vec<(String, String)>,
}

pub fn has_data_sharing(cfg: &Config, st: &CountryState, neighbour: &str) -> bool {
    st.treaties.iter().any(|t| {
        t.neighbour == neighbour
            && cfg
                .treaty(&t.def)
                .is_some_and(|d| d.kind == TreatyKind::DataSharing)
    })
}

/// Can the player observe the neighbour's behaviour?
pub fn observable_by_player(
    cfg: &Config,
    st: &CountryState,
    monitored_sites: &[String],
    neighbour: &str,
) -> bool {
    has_data_sharing(cfg, st, neighbour) || monitored_sites.iter().any(|s| s == neighbour)
}

/// Relative shortfall of a flow-like obligation: `observed / natural` against `threshold`.
fn shortfall_ratio(observed: f64, natural: f64, threshold: f64, tol: f64) -> Option<f64> {
    if natural <= 0.0 {
        return None;
    }
    let ratio = observed / natural;
    (ratio < threshold - tol).then(|| (threshold - ratio) / threshold.max(1e-9))
}

/// Severity of the neighbour's and of the player's violation (None = compliant) for one treaty
/// and the season's border observation.
pub fn violations(
    def: &TreatyDef,
    threshold: f64,
    dep: Dependency,
    obs: &BorderObs,
) -> (Option<f64>, Option<f64>) {
    let neigh_owes = matches!(dep, Dependency::Upstream | Dependency::Shared);
    let player_owes = matches!(dep, Dependency::Downstream | Dependency::Shared);
    match def.kind {
        TreatyKind::DataSharing | TreatyKind::HealthChecks => (None, None),
        TreatyKind::MinBorderFlow => (
            if neigh_owes {
                shortfall_ratio(
                    obs.flow_in_m3s,
                    obs.natural_in_m3s,
                    threshold,
                    def.tolerance,
                )
            } else {
                None
            },
            if player_owes {
                shortfall_ratio(
                    obs.flow_out_m3s,
                    obs.natural_out_m3s,
                    threshold,
                    def.tolerance,
                )
            } else {
                None
            },
        ),
        TreatyKind::PollutionLimit => {
            let over = |v: f64| {
                (v > threshold * (1.0 + def.tolerance))
                    .then(|| (v - threshold) / threshold.max(1e-9))
            };
            (
                if neigh_owes {
                    over(obs.pollution_in)
                } else {
                    None
                },
                if player_owes {
                    over(obs.pollution_out)
                } else {
                    None
                },
            )
        }
        TreatyKind::JointDam => {
            let short = (obs.joint_release_share < threshold - def.tolerance)
                .then(|| (threshold - obs.joint_release_share) / threshold.max(1e-9));
            if dep == Dependency::Upstream {
                (short, None)
            } else {
                (None, short)
            }
        }
    }
}

/// Check all treaties against the season's border observations; updates the true violation
/// flags, trust and relation, and draws the neighbours' detection with the state's generator.
pub fn check_treaties(
    cfg: &Config,
    st: &mut CountryState,
    summary: &SeasonSummary,
    monitored_sites: &[String],
) -> TreatyCheck {
    let mut out = TreatyCheck::default();
    let rules = &cfg.rules.diplomacy;
    let treaties = st.treaties.clone();
    let mut noticed_by: Vec<String> = Vec::new();
    for (i, t) in treaties.iter().enumerate() {
        let (Some(def), Some(nb)) = (cfg.treaty(&t.def), cfg.neighbour(&t.neighbour)) else {
            continue;
        };
        let obs = summary.borders.iter().find(|b| b.neighbour == t.neighbour);
        let observable = observable_by_player(cfg, st, monitored_sites, &t.neighbour)
            || obs.is_some_and(|o| match def.kind {
                TreatyKind::MinBorderFlow | TreatyKind::JointDam => o.flow_measured,
                TreatyKind::PollutionLimit => o.quality_measured,
                TreatyKind::DataSharing | TreatyKind::HealthChecks => false,
            });
        let (nv, pv) = match obs {
            Some(o) => violations(def, t.threshold, nb.dependency, o),
            None => (None, None),
        };
        st.treaties[i].neighbour_violating = nv.is_some();
        st.treaties[i].neighbour_known = observable;
        let nstate = st.neighbours.iter().position(|n| n.id == t.neighbour);
        // Neighbour's side.
        out.reports.push(ComplianceReport {
            neighbour: t.neighbour.clone(),
            treaty: t.def.clone(),
            party: Party::Neighbour,
            status: match (observable, nv) {
                (false, _) => ComplianceStatus::Unknown,
                (true, Some(_)) => ComplianceStatus::Violated,
                (true, None) => ComplianceStatus::Compliant,
            },
            severity: if observable { nv.unwrap_or(0.0) } else { 0.0 },
        });
        if nv.is_some() && !observable {
            out.hidden_neighbour_violations
                .push((t.neighbour.clone(), t.def.clone()));
        }
        // Player's side: the player knows its own data.
        out.reports.push(ComplianceReport {
            neighbour: t.neighbour.clone(),
            treaty: t.def.clone(),
            party: Party::Player,
            status: if pv.is_some() {
                ComplianceStatus::Violated
            } else {
                ComplianceStatus::Compliant
            },
            severity: pv.unwrap_or(0.0),
        });
        if let Some(sev) = pv {
            let noticed = has_data_sharing(cfg, st, &t.neighbour)
                || rng::next_f64(&mut st.rng) < nb.monitoring_quality;
            if noticed {
                out.player_violations_noticed
                    .push((t.neighbour.clone(), t.def.clone(), sev));
                noticed_by.push(t.neighbour.clone());
                if let Some(k) = nstate {
                    st.neighbours[k].trust =
                        (st.neighbours[k].trust + rules.violation_trust).clamp(0.0, 100.0);
                    st.neighbours[k].relation =
                        (st.neighbours[k].relation + rules.violation_relation).clamp(-100.0, 100.0);
                }
            }
        } else if nv.is_none()
            && let Some(k) = nstate
        {
            st.neighbours[k].trust = (st.neighbours[k].trust + def.trust_gain).clamp(0.0, 100.0);
            st.neighbours[k].relation =
                (st.neighbours[k].relation + 0.5 * def.trust_gain).clamp(-100.0, 100.0);
        }
    }
    for n in &mut st.neighbours {
        n.player_violation_streak = if noticed_by.contains(&n.id) {
            n.player_violation_streak + 1
        } else {
            0
        };
    }
    out
}

/// Trust decays towards its rest value (not under data sharing); relation drifts towards the
/// value implied by trust.
pub fn decay_and_drift(cfg: &Config, st: &mut CountryState) {
    let r = &cfg.rules.diplomacy;
    let shared: Vec<bool> = st
        .neighbours
        .iter()
        .map(|n| has_data_sharing(cfg, st, &n.id))
        .collect();
    for (n, sh) in st.neighbours.iter_mut().zip(shared) {
        if !sh {
            n.trust += (r.trust_rest - n.trust) * r.trust_decay;
        }
        let target = (2.0 * (n.trust - 50.0)).clamp(-100.0, 100.0);
        n.relation += (target - n.relation) * r.relation_drift;
        n.trust = n.trust.clamp(0.0, 100.0);
        n.relation = n.relation.clamp(-100.0, 100.0);
    }
}

fn shares(dep: Dependency) -> (f64, f64) {
    match dep {
        Dependency::Upstream => (1.0, 0.0),
        Dependency::Downstream => (0.0, 1.0),
        Dependency::Shared => (0.5, 0.5),
    }
}

/// Deterministic part of the neighbour's utility for a proposal.
pub fn proposal_utility(
    cfg: &Config,
    st: &CountryState,
    nb: &NeighbourDef,
    treaty: &TreatyDef,
    side_payment_meur: f64,
) -> f64 {
    proposal_motives(cfg, st, nb, treaty, side_payment_meur)
        .into_iter()
        .map(Motive::points)
        .sum()
}

/// Chance that the neighbour accepts: the share of the uniform noise that lifts the utility above
/// zero.
pub fn acceptance_chance(cfg: &Config, utility: f64) -> f64 {
    let noise = cfg.rules.diplomacy.response_noise;
    if noise <= 0.0 {
        return f64::from(u8::from(utility > 0.0));
    }
    ((utility + noise) / (2.0 * noise)).clamp(0.0, 1.0)
}

/// Why a neighbour would say yes or no: the terms of [`proposal_utility`] that differ from zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motive {
    Relation(f64),
    Trust(f64),
    Standing(f64),
    Payment(f64),
    /// What the neighbour gives up, and what it gains.
    Cost(f64),
    Gain(f64),
}

impl Motive {
    pub fn points(self) -> f64 {
        match self {
            Self::Relation(v)
            | Self::Trust(v)
            | Self::Standing(v)
            | Self::Payment(v)
            | Self::Cost(v)
            | Self::Gain(v) => v,
        }
    }
}

/// The terms of [`proposal_utility`]; their points sum to it.
pub fn proposal_motives(
    cfg: &Config,
    st: &CountryState,
    nb: &NeighbourDef,
    treaty: &TreatyDef,
    side_payment_meur: f64,
) -> Vec<Motive> {
    let r = &cfg.rules.diplomacy;
    let (relation, trust) = st
        .neighbours
        .iter()
        .find(|n| n.id == nb.id)
        .map_or((nb.relation, nb.trust), |n| (n.relation, n.trust));
    let (o, b) = shares(nb.dependency);
    let stress = 1.0 + nb.water_stress;
    let mut v = vec![
        Motive::Relation(r.w_relation * relation / 100.0),
        Motive::Trust(r.w_trust * (trust - 50.0) / 50.0),
        Motive::Standing(r.w_reputation * (st.reputation - 50.0) / 50.0),
        Motive::Payment(side_payment_meur / r.side_payment_scale),
        Motive::Cost(-treaty.obligor_cost * o * stress),
        Motive::Gain(treaty.beneficiary_gain * b * stress),
    ];
    v.retain(|m| m.points() != 0.0);
    v
}

/// Result of a proposal.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    pub accepted: bool,
    pub utility: f64,
}

/// Neighbour's response to a treaty proposal (consumes one random draw).
pub fn propose(
    cfg: &Config,
    st: &mut CountryState,
    neighbour: &str,
    treaty: &str,
    side_payment_meur: f64,
) -> Result<Proposal, String> {
    let nb = cfg
        .neighbour(neighbour)
        .ok_or_else(|| format!("unknown neighbour {neighbour}"))?;
    let def = cfg
        .treaty(treaty)
        .ok_or_else(|| format!("unknown treaty {treaty}"))?;
    if side_payment_meur < 0.0 {
        return Err("negative side payment".into());
    }
    let existing = st.treaties.iter().position(|t| {
        t.neighbour == neighbour && cfg.treaty(&t.def).is_some_and(|d| d.kind == def.kind)
    });
    if let Some(i) = existing {
        let upgrade =
            def.kind == TreatyKind::DataSharing && def.threshold > st.treaties[i].threshold;
        if !upgrade {
            return Err("a treaty of this kind exists".into());
        }
    }
    let noise = (rng::next_f64(&mut st.rng) - 0.5) * 2.0 * cfg.rules.diplomacy.response_noise;
    let u = proposal_utility(cfg, st, nb, def, side_payment_meur) + noise;
    let accepted = u > 0.0;
    if accepted {
        if let Some(i) = existing {
            st.treaties.remove(i);
        }
        st.treaties.push(TreatyInstance {
            def: def.id.clone(),
            neighbour: neighbour.to_string(),
            signed_season: st.season,
            expires_season: st.season + def.duration_seasons,
            threshold: def.threshold,
            neighbour_violating: false,
            neighbour_known: false,
        });
        if let Some(n) = st.neighbours.iter_mut().find(|n| n.id == neighbour) {
            n.relation = (n.relation + 5.0).clamp(-100.0, 100.0);
            n.trust = (n.trust + 3.0).clamp(0.0, 100.0);
        }
    } else if let Some(n) = st.neighbours.iter_mut().find(|n| n.id == neighbour) {
        n.relation = (n.relation - 1.0).clamp(-100.0, 100.0);
    }
    Ok(Proposal {
        accepted,
        utility: u,
    })
}

/// A payment improves relation by `meur / side_payment_scale` points (capped at 10).
pub fn side_payment(
    cfg: &Config,
    st: &mut CountryState,
    neighbour: &str,
    meur: f64,
) -> Result<(), String> {
    if meur < 0.0 {
        return Err("negative payment".into());
    }
    let n = st
        .neighbours
        .iter_mut()
        .find(|n| n.id == neighbour)
        .ok_or_else(|| format!("unknown neighbour {neighbour}"))?;
    n.relation = (n.relation + (meur / cfg.rules.diplomacy.side_payment_scale).min(10.0))
        .clamp(-100.0, 100.0);
    Ok(())
}

/// Result of a complaint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComplaintResult {
    Upheld { stopped: bool },
    Unfounded,
}

/// Chance that a proven breach stops after a complaint, from the neighbour's trust.
pub fn complaint_stops(trust: f64) -> f64 {
    0.2 + 0.6 * trust / 100.0
}

/// File a complaint. It is upheld only if the neighbour truly violates a treaty and the player
/// can show it (monitoring or shared data); otherwise it is unfounded and costs relation and
/// credibility.
pub fn complaint(
    cfg: &Config,
    st: &mut CountryState,
    neighbour: &str,
    monitored_sites: &[String],
) -> Result<ComplaintResult, String> {
    if cfg.neighbour(neighbour).is_none() {
        return Err(format!("unknown neighbour {neighbour}"));
    }
    let r = &cfg.rules.diplomacy;
    let shown = observable_by_player(cfg, st, monitored_sites, neighbour);
    let proven = st
        .treaties
        .iter()
        .any(|t| t.neighbour == neighbour && t.neighbour_violating && (shown || t.neighbour_known));
    let draw = rng::next_f64(&mut st.rng);
    let idx = st
        .neighbours
        .iter()
        .position(|n| n.id == neighbour)
        .ok_or("no state")?;
    if proven {
        let trust = st.neighbours[idx].trust;
        let stopped = draw < complaint_stops(trust);
        let n = &mut st.neighbours[idx];
        n.trust = (n.trust + r.complaint_upheld_trust).clamp(0.0, 100.0);
        if stopped {
            n.cheating = false;
        }
        st.reputation = (st.reputation + 1.0).min(100.0);
        Ok(ComplaintResult::Upheld { stopped })
    } else {
        let n = &mut st.neighbours[idx];
        n.relation = (n.relation + r.complaint_false_relation).clamp(-100.0, 100.0);
        st.credibility = (st.credibility - 2.0).max(0.0);
        Ok(ComplaintResult::Unfounded)
    }
}

/// Impose a sanction on a neighbour: damages relation and trust and costs the player trade.
pub fn sanction(
    cfg: &Config,
    st: &mut CountryState,
    neighbour: &str,
    seasons: u32,
) -> Result<(), String> {
    let nb = cfg
        .neighbour(neighbour)
        .ok_or_else(|| format!("unknown neighbour {neighbour}"))?;
    let r = &cfg.rules.diplomacy;
    let n = st
        .neighbours
        .iter_mut()
        .find(|n| n.id == neighbour)
        .ok_or("no state")?;
    n.relation = (n.relation + r.sanction_relation).clamp(-100.0, 100.0);
    n.trust = (n.trust + r.sanction_trust).clamp(0.0, 100.0);
    st.sanctions.push(Sanction {
        neighbour: neighbour.to_string(),
        on_player: false,
        seasons_left: seasons.max(1),
        gdp_hit: nb.trade_share_gdp * r.sanction_gdp_factor,
    });
    Ok(())
}

/// Leave a treaty.
pub fn withdraw(
    cfg: &Config,
    st: &mut CountryState,
    neighbour: &str,
    treaty: &str,
) -> Result<(), String> {
    let i = st
        .treaties
        .iter()
        .position(|t| t.neighbour == neighbour && t.def == treaty)
        .ok_or("no such treaty")?;
    st.treaties.remove(i);
    let r = &cfg.rules.diplomacy;
    if let Some(n) = st.neighbours.iter_mut().find(|n| n.id == neighbour) {
        n.trust = (n.trust + 2.0 * r.violation_trust).clamp(0.0, 100.0);
        n.relation = (n.relation + 2.0 * r.violation_relation).clamp(-100.0, 100.0);
    }
    st.reputation = (st.reputation - 3.0).max(0.0);
    Ok(())
}

/// Result of the neighbours' own turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AiOutcome {
    /// Neighbours that sanctioned the player this season.
    pub sanctioned_by: Vec<String>,
    /// Neighbours that lodged a complaint about a noticed violation.
    pub complaints_by: Vec<String>,
}

/// The neighbours act: complain about noticed violations and escalate to sanctions with
/// probability `aggression * (1 + streak) / 4 * (1 - trust / 100)`; start or stop secretly
/// breaking treaties depending on relation and active sanctions. Neighbours are processed in
/// index order with one draw each, so the outcome depends only on the seed.
pub fn neighbour_ai_turn(cfg: &Config, st: &mut CountryState) -> AiOutcome {
    let r = &cfg.rules.diplomacy;
    let mut out = AiOutcome::default();
    for i in 0..st.neighbours.len() {
        let draw = rng::next_f64(&mut st.rng);
        let id = st.neighbours[i].id.clone();
        let Some(nb) = cfg.neighbour(&id) else {
            continue;
        };
        let n = st.neighbours[i].clone();
        if n.player_violation_streak > 0 {
            out.complaints_by.push(id.clone());
            let already = st
                .sanctions
                .iter()
                .any(|s| s.neighbour == id && s.on_player);
            let p = (nb.aggression * (1.0 + f64::from(n.player_violation_streak)) / 4.0
                * (1.0 - n.trust / 100.0))
                .clamp(0.0, 1.0);
            if !already && draw < p {
                st.sanctions.push(Sanction {
                    neighbour: id.clone(),
                    on_player: true,
                    seasons_left: 4,
                    gdp_hit: nb.trade_share_gdp * r.sanction_gdp_factor,
                });
                let m = &mut st.neighbours[i];
                m.relation = (m.relation + r.sanction_relation).clamp(-100.0, 100.0);
                out.sanctioned_by.push(id.clone());
            }
        }
        let has_treaty = st.treaties.iter().any(|t| t.neighbour == id);
        let sanctioned_by_player = st
            .sanctions
            .iter()
            .any(|s| s.neighbour == id && !s.on_player);
        let m = &mut st.neighbours[i];
        if !m.cheating && has_treaty && m.relation < -40.0 && draw < 0.5 + nb.aggression {
            m.cheating = true;
        } else if m.cheating && (m.relation > -20.0 || (sanctioned_by_player && draw < 0.5)) {
            m.cheating = false;
        }
    }
    out
}

/// Factor on the flow a neighbour passes to the country, for the next season's simulation: a
/// cheating neighbour cuts its flow by `diversion_max`; a hostile upstream or shared neighbour
/// without a flow treaty cuts it in proportion to the hostility `(-20 - relation) / 80`.
pub fn border_flow_factors(cfg: &Config, st: &CountryState) -> Vec<(String, f64)> {
    st.neighbours
        .iter()
        .filter_map(|n| {
            let nb = cfg.neighbour(&n.id)?;
            let f = if nb.dependency == Dependency::Downstream {
                1.0
            } else if n.cheating {
                1.0 - nb.diversion_max
            } else if !st.treaties.iter().any(|t| {
                t.neighbour == n.id
                    && cfg
                        .treaty(&t.def)
                        .is_some_and(|d| d.kind == TreatyKind::MinBorderFlow)
            }) {
                let hostility = ((-20.0 - n.relation) / 80.0).clamp(0.0, 1.0);
                1.0 - nb.diversion_max * hostility
            } else {
                1.0
            };
            Some((n.id.clone(), f))
        })
        .collect()
}

/// Factor on the pollution of the fields of every neighbour that keeps a pollution limit (its sewage
/// plants clean one level better too, `SupplyQuality::set_foreign_surplus` of the adapter),
/// for the next season's simulation; a neighbour that breaks its treaties farms as before.
pub fn border_surplus_factors(cfg: &Config, st: &CountryState) -> Vec<(String, f64)> {
    st.neighbours
        .iter()
        .filter(|n| {
            let owes = cfg
                .neighbour(&n.id)
                .is_some_and(|d| d.dependency != Dependency::Downstream);
            owes && !n.cheating
                && st.treaties.iter().any(|t| {
                    t.neighbour == n.id
                        && cfg
                            .treaty(&t.def)
                            .is_some_and(|d| d.kind == TreatyKind::PollutionLimit)
                })
        })
        .map(|n| (n.id.clone(), cfg.rules.border.agreed_surplus_factor))
        .collect()
}

/// Level of the data a neighbour shares (0 none, 1 part, 2 all).
pub fn data_level(cfg: &Config, st: &CountryState, neighbour: &str) -> u8 {
    st.treaties
        .iter()
        .filter(|t| t.neighbour == neighbour)
        .filter(|t| {
            cfg.treaty(&t.def)
                .is_some_and(|d| d.kind == TreatyKind::DataSharing)
        })
        .map(|t| if t.threshold > 1.5 { 2 } else { 1 })
        .max()
        .unwrap_or(0)
}

/// Remove expired treaties and finished sanctions; returns the expired treaties.
pub fn expire(st: &mut CountryState) -> Vec<(String, String)> {
    let season = st.season;
    let mut gone = Vec::new();
    st.treaties.retain(|t| {
        let keep = t.expires_season > season;
        if !keep {
            gone.push((t.neighbour.clone(), t.def.clone()));
        }
        keep
    });
    for s in &mut st.sanctions {
        s.seasons_left = s.seasons_left.saturating_sub(1);
    }
    st.sanctions.retain(|s| s.seasons_left > 0);
    gone
}

/// Is a summit held at the start of the next season (first season of a summit year)?
pub fn summit_due(cfg: &Config, st: &CountryState) -> bool {
    let s = &cfg.rules.summit;
    st.season.is_multiple_of(SEASONS_PER_YEAR)
        && st.year() >= s.first_year
        && (st.year() - s.first_year) % s.interval_years.max(1) == 0
}

/// Reputation change when a pledge of `cut` falls due, with `achieved_ratio` = achieved cut /
/// pledged cut. With the ambition `A(c) = min(c / full_cut, 1)` and the ratio `r` held in 0 to 1:
///
/// `free_rider (1 - A(cut)) + gain A(r cut) - shortfall_loss A(cut) (1 - r)`
///
/// - A pledge of nothing is worth what staying away is worth; a kept pledge gains with its cut up to
///   `full_cut`, so a token pledge earns little or nothing.
/// - What was delivered always counts: an ambitious pledge that was half kept is not worse than
///   staying away.
/// - For a given delivery the best pledge is the delivery itself; more is not rewarded.
pub fn pledge_reputation_delta(cfg: &Config, cut: f64, achieved_ratio: f64) -> f64 {
    let s = &cfg.rules.summit;
    let ambition = |c: f64| (c / s.full_cut.max(1e-9)).clamp(0.0, 1.0);
    let r = achieved_ratio.clamp(0.0, 1.0);
    s.reputation_free_rider * (1.0 - ambition(cut)) + s.reputation_gain * ambition(r * cut)
        - s.shortfall_loss * ambition(cut) * (1.0 - r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    fn obs(nb: &str, fin: f64, fout: f64) -> BorderObs {
        BorderObs {
            neighbour: nb.into(),
            flow_in_m3s: fin,
            natural_in_m3s: 100.0,
            flow_out_m3s: fout,
            natural_out_m3s: 100.0,
            pollution_in: 0.5,
            pollution_out: 0.5,
            joint_release_share: 0.5,
            flow_measured: false,
            quality_measured: false,
        }
    }

    fn sign(cfg: &Config, st: &mut CountryState, nb: &str, t: &str) {
        let def = cfg.treaty(t).unwrap();
        st.treaties.push(TreatyInstance {
            def: t.into(),
            neighbour: nb.into(),
            signed_season: 0,
            expires_season: 100,
            threshold: def.threshold,
            neighbour_violating: false,
            neighbour_known: false,
        });
    }

    #[test]
    fn violation_detected_only_with_monitoring() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        sign(&cfg, &mut st, "switzerland", "min_flow"); // upstream: owes flow
        let mut s = SeasonSummary::calm(7e6);
        s.borders = vec![obs("switzerland", 50.0, 100.0)];
        let blind = check_treaties(&cfg, &mut st, &s, &[]);
        let rep = blind
            .reports
            .iter()
            .find(|r| r.party == Party::Neighbour)
            .unwrap();
        assert_eq!(rep.status, ComplianceStatus::Unknown);
        assert_eq!(blind.hidden_neighbour_violations.len(), 1);
        assert!(st.treaties[0].neighbour_violating); // true state
        let seen = check_treaties(&cfg, &mut st, &s, &["switzerland".to_string()]);
        let rep = seen
            .reports
            .iter()
            .find(|r| r.party == Party::Neighbour)
            .unwrap();
        assert_eq!(rep.status, ComplianceStatus::Violated);
        // Half of the natural flow against the share the treaty asks for.
        let owed = cfg.treaty("min_flow").unwrap().threshold;
        assert!((rep.severity - (owed - 0.5) / owed).abs() < 1e-9);
        assert!(seen.hidden_neighbour_violations.is_empty());
        // Data sharing also makes it visible.
        sign(&cfg, &mut st, "switzerland", "data_partial");
        let shared = check_treaties(&cfg, &mut st, &s, &[]);
        assert!(
            shared
                .reports
                .iter()
                .any(|r| r.party == Party::Neighbour && r.status == ComplianceStatus::Violated)
        );
    }

    #[test]
    fn compliant_neighbour_is_reported_compliant_and_gains_trust() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        sign(&cfg, &mut st, "switzerland", "min_flow");
        let mut s = SeasonSummary::calm(7e6);
        // A river that passes just what the treaty asks for.
        let owed = cfg.treaty("min_flow").unwrap().threshold;
        s.borders = vec![obs("switzerland", 100.0 * owed, 100.0)];
        let t0 = st
            .neighbours
            .iter()
            .find(|n| n.id == "switzerland")
            .unwrap()
            .trust;
        let c = check_treaties(&cfg, &mut st, &s, &["switzerland".to_string()]);
        assert!(
            c.reports
                .iter()
                .all(|r| r.status == ComplianceStatus::Compliant)
        );
        assert!(
            st.neighbours
                .iter()
                .find(|n| n.id == "switzerland")
                .unwrap()
                .trust
                > t0
        );
    }

    #[test]
    fn player_violation_is_noticed_under_data_sharing_and_costs_trust() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        sign(&cfg, &mut st, "hungary", "min_flow"); // downstream: the player owes
        sign(&cfg, &mut st, "hungary", "data_partial");
        let mut s = SeasonSummary::calm(7e6);
        s.borders = vec![obs("hungary", 100.0, 40.0)];
        let t0 = st
            .neighbours
            .iter()
            .find(|n| n.id == "hungary")
            .unwrap()
            .trust;
        let c = check_treaties(&cfg, &mut st, &s, &[]);
        assert_eq!(c.player_violations_noticed.len(), 1);
        let n = st.neighbours.iter().find(|n| n.id == "hungary").unwrap();
        assert!(n.trust < t0 + 1.0 - 5.0 && n.player_violation_streak == 1);
    }

    #[test]
    fn proposals_depend_on_relation_side_payment_and_are_deterministic() {
        let cfg = test_config();
        let run = |seed: u64, pay: f64, relation: f64| {
            let mut st = CountryState::new(&cfg, seed);
            st.neighbours
                .iter_mut()
                .find(|n| n.id == "italy")
                .unwrap()
                .relation = relation;
            let p = propose(&cfg, &mut st, "italy", "min_flow", pay).unwrap();
            (p, st)
        };
        assert_eq!(run(5, 0.0, 30.0).0, run(5, 0.0, 30.0).0);
        // Italy is upstream, so a flow treaty costs it; at bad relations it refuses, with a
        // large side payment it agrees.
        let (bad, _) = run(5, 0.0, -50.0);
        assert!(!bad.accepted);
        let (paid, st) = run(5, 200.0, -50.0);
        assert!(paid.accepted && st.treaties.len() == 1);
        assert!(paid.utility > bad.utility);
        // A downstream neighbour gains from the same treaty and accepts at neutral relations.
        let mut st = CountryState::new(&cfg, 5);
        assert!(
            propose(&cfg, &mut st, "slovakia", "min_flow", 0.0)
                .unwrap()
                .accepted
        );
        // Duplicates and bad ids are errors.
        assert!(propose(&cfg, &mut st, "slovakia", "min_flow", 0.0).is_err());
        assert!(propose(&cfg, &mut st, "mars", "min_flow", 0.0).is_err());
        // Data sharing can be upgraded.
        propose(&cfg, &mut st, "slovakia", "data_partial", 0.0).unwrap();
        if propose(&cfg, &mut st, "slovakia", "data_full", 50.0)
            .unwrap()
            .accepted
        {
            assert_eq!(
                st.treaties
                    .iter()
                    .filter(|t| t.neighbour == "slovakia" && t.def.starts_with("data"))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn complaint_needs_proof() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        sign(&cfg, &mut st, "switzerland", "min_flow");
        st.treaties[0].neighbour_violating = true;
        let rel = st
            .neighbours
            .iter()
            .find(|n| n.id == "switzerland")
            .unwrap()
            .relation;
        assert_eq!(
            complaint(&cfg, &mut st, "switzerland", &[]).unwrap(),
            ComplaintResult::Unfounded
        );
        assert!(
            st.neighbours
                .iter()
                .find(|n| n.id == "switzerland")
                .unwrap()
                .relation
                < rel
        );
        let r = complaint(&cfg, &mut st, "switzerland", &["switzerland".to_string()]).unwrap();
        assert!(matches!(r, ComplaintResult::Upheld { .. }));
    }

    #[test]
    fn sanction_and_side_payment_move_relation() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let r0 = st
            .neighbours
            .iter()
            .find(|n| n.id == "germany")
            .unwrap()
            .relation;
        side_payment(&cfg, &mut st, "germany", 10.0).unwrap();
        let r1 = st
            .neighbours
            .iter()
            .find(|n| n.id == "germany")
            .unwrap()
            .relation;
        assert!(r1 > r0);
        sanction(&cfg, &mut st, "germany", 4).unwrap();
        assert!(
            st.neighbours
                .iter()
                .find(|n| n.id == "germany")
                .unwrap()
                .relation
                < r1 - 20.0
        );
        assert_eq!(st.sanctions.len(), 1);
        assert!(st.sanctions[0].gdp_hit > 0.0 && !st.sanctions[0].on_player);
    }

    #[test]
    fn trust_decays_without_data_sharing() {
        let cfg = test_config();
        let mut a = CountryState::new(&cfg, 1);
        let mut b = a.clone();
        sign(&cfg, &mut b, "switzerland", "data_partial");
        for _ in 0..40 {
            decay_and_drift(&cfg, &mut a);
            decay_and_drift(&cfg, &mut b);
        }
        let ta = a
            .neighbours
            .iter()
            .find(|n| n.id == "switzerland")
            .unwrap()
            .trust;
        let tb = b
            .neighbours
            .iter()
            .find(|n| n.id == "switzerland")
            .unwrap()
            .trust;
        assert!((ta - cfg.rules.diplomacy.trust_rest).abs() < 6.0);
        assert!(tb > ta);
    }

    #[test]
    fn ai_escalates_deterministically_and_cheating_cuts_flow() {
        let cfg = test_config();
        let run = |seed: u64| {
            let mut st = CountryState::new(&cfg, seed);
            for n in &mut st.neighbours {
                n.player_violation_streak = 4;
                n.trust = 5.0;
            }
            let mut sanctioned = 0;
            for _ in 0..3 {
                sanctioned += neighbour_ai_turn(&cfg, &mut st).sanctioned_by.len();
                st.sanctions.clear();
            }
            (
                sanctioned,
                st.neighbours.iter().map(|n| n.relation).collect::<Vec<_>>(),
            )
        };
        assert_eq!(run(9), run(9));
        assert!(run(9).0 > 0);
        // Hostile upstream neighbour with a treaty cheats; the factor drops below one.
        let mut st = CountryState::new(&cfg, 2);
        sign(&cfg, &mut st, "switzerland", "min_flow");
        st.neighbours
            .iter_mut()
            .find(|n| n.id == "switzerland")
            .unwrap()
            .relation = -80.0;
        for _ in 0..5 {
            neighbour_ai_turn(&cfg, &mut st);
        }
        assert!(
            st.neighbours
                .iter()
                .find(|n| n.id == "switzerland")
                .unwrap()
                .cheating
        );
        let f = border_flow_factors(&cfg, &st);
        assert!(f.iter().find(|(n, _)| n == "switzerland").unwrap().1 < 1.0);
        // Downstream neighbours never reduce what the country receives.
        assert_eq!(f.iter().find(|(n, _)| n == "hungary").unwrap().1, 1.0);
    }

    #[test]
    fn treaties_and_sanctions_expire() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        sign(&cfg, &mut st, "italy", "min_flow");
        st.treaties[0].expires_season = 3;
        st.sanctions.push(Sanction {
            neighbour: "italy".into(),
            on_player: true,
            seasons_left: 2,
            gdp_hit: 0.01,
        });
        st.season = 3;
        assert_eq!(expire(&mut st).len(), 1);
        assert_eq!(st.sanctions[0].seasons_left, 1);
        expire(&mut st);
        assert!(st.sanctions.is_empty());
    }

    #[test]
    fn summits_follow_the_calendar_and_pledges_move_reputation() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.season = (1995 - 1950) * 4;
        assert!(summit_due(&cfg, &st));
        st.season += 1;
        assert!(!summit_due(&cfg, &st));
        st.season = (2000 - 1950) * 4;
        assert!(summit_due(&cfg, &st));
        st.season = (1996 - 1950) * 4;
        assert!(!summit_due(&cfg, &st));
    }

    #[test]
    fn an_ambitious_kept_pledge_is_worth_more_than_a_token_one() {
        let cfg = test_config();
        let s = &cfg.rules.summit;
        let d = |cut: f64, r: f64| pledge_reputation_delta(&cfg, cut, r);
        // Continuous with staying away, full gain at the full cut.
        assert!((d(0.0, 1.0) - s.reputation_free_rider).abs() < 1e-12);
        assert!((d(s.full_cut, 1.0) - s.reputation_gain).abs() < 1e-12);
        // More ambition, kept, is worth strictly more up to the full cut, and never less beyond it.
        for i in 0..100 {
            let (a, b) = (f64::from(i) / 100.0, f64::from(i + 1) / 100.0);
            let up = d(b, 1.0) - d(a, 1.0);
            assert!(if b <= s.full_cut { up > 0.0 } else { up >= 0.0 }, "{a}");
            // More fulfilment of the same pledge never costs standing.
            for cut in [0.02, 0.1, 0.3, 0.6] {
                assert!(d(cut, b) >= d(cut, a), "{cut} {a}");
            }
        }
        // A token pledge earns less than a tenth of the gain of a full one.
        assert!(d(0.02, 1.0) < 0.1 * s.reputation_gain);
        // An ambitious pledge kept by half is not worse than staying away, a broken one is.
        assert!(d(0.3, 0.5) >= s.reputation_free_rider && d(0.3, 0.0) < s.reputation_free_rider);
        // For a given delivery the best pledge is the delivery.
        for done in [0.0, 0.05, 0.12, 0.3] {
            let value = |cut: f64| d(cut, if cut > 0.0 { done / cut } else { 1.0 });
            let best = value(done);
            for i in 1..=60 {
                assert!(value(f64::from(i) / 100.0) <= best + 1e-12, "{done} {i}");
            }
        }
        // Rising emissions count as nothing delivered, over-delivery as delivered.
        assert_eq!(d(0.2, -3.0), d(0.2, 0.0));
        assert_eq!(d(0.2, 4.0), d(0.2, 1.0));
    }
}
