//! Turn resolution: the season's simulation summary and the player's decisions in, the new
//! country state, events, the approval "why" decomposition and the inputs for the next
//! simulated season out.
//!
//! Calling convention (see docs/modules/society.md). The state's `season` is the season that
//! the summary describes. Decisions are made after seeing it and govern the next season: a law
//! with delay `d` is in force for the simulation of season `season + 1 + d`; delay 0 from the
//! next season. The returned state has `season + 1`.
//!
//! Order inside [`resolve_turn`]: pending laws advance; decisions apply (laws, builds, research,
//! diplomacy, pledge) with rejections reported as events; projects advance; GDP; demand
//! response; budget closes; treaties are checked, neighbours act; approval updates with its
//! decomposition; political capital; then events and lose conditions (Day Zero, epidemic,
//! unrest), the election (a lost one leads into opposition, `opposition.rs`), score and the next
//! summit.
//!
//! With camps and coalitions (`politics`): the answers in the window Politics come before the laws of
//! the player; after them the promises are checked and the bills of the season are voted on; the
//! government reacts to the events before the clock advances, and the election is followed by seats,
//! a government and offers.

use crate::data::Config;
use crate::diplomacy::{self, ComplaintResult, ComplianceReport, DiplomacyAction};
use crate::economy::{self, BudgetReport, EconomyStep, Spending};
use crate::epidemic;
use crate::groups::{self, ApprovalChange, DriverCtx, Shock};
use crate::mandatory::{self, FloodDamage, GrantStep};
use crate::opposition::{self, Ask};
use crate::policy::{self, SimInputs};
use crate::politics::{self, PoliticsAction, Role, agenda, coalition, formation, office};
use crate::power_balance::season::LeverRun;
use crate::projects::{self, BuildOrder};
use crate::rng;
use crate::state::{CountryState, GameStatus, LoseReason, Pledge, SEASONS_PER_YEAR};
use crate::summary::SeasonSummary;
use crate::voters::coupling;
use upstream_sim::water_use::allocate::Sector;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PolicyAction {
    Enact {
        id: String,
        level: f64,
        /// For choice policies (allocation).
        choice: Option<String>,
    },
    Repeal {
        id: String,
    },
    SetEnforcement {
        id: String,
        level: f64,
    },
}

/// The player's decisions of one turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decisions {
    pub policies: Vec<PolicyAction>,
    /// Orders of the window Politics: an offer taken, means against bills of the government.
    pub politics: Vec<PoliticsAction>,
    pub builds: Vec<BuildOrder>,
    pub decommission: Vec<u32>,
    /// Maintenance effort, 0 to 1 (None keeps the current level).
    pub maintenance_level: Option<f64>,
    /// Research spending this season, million EUR.
    pub research_meur: f64,
    pub diplomacy: Vec<DiplomacyAction>,
    /// Emission cut pledged at an open summit (0 to 1); None at an open summit is free riding.
    pub pledge: Option<f64>,
    /// Target shifts of interest groups that the game derives from the state of the land
    /// (for example wetlands drained or restored by the player); added to the shocks of the
    /// season, so they appear in the "why" decomposition under their label. A shift that is
    /// sent every season acts like a policy stance as long as the state lasts.
    pub shocks: Vec<Shock>,
    /// Historic world events dated inside the simulated season (ids of `Config::world_events`,
    /// chosen by the adapter from the season's dates with `world_events::due`).
    pub world_events: Vec<String>,
    /// The season cannot be lost and elections always confirm the government (sandbox and free
    /// play, `modes.rs`).
    pub no_loss: bool,
    /// A lost election has no consequence (development: measurement runs).
    pub keep_office: bool,
}

/// A bill as a message names it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BillText {
    pub law: String,
    pub kind: agenda::BillKind,
    pub level: f64,
    pub choice: Option<String>,
}

impl From<&agenda::Bill> for BillText {
    fn from(b: &agenda::Bill) -> Self {
        Self {
            law: b.law.clone(),
            kind: b.kind,
            level: b.level,
            choice: b.choice.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Event {
    /// A historic world event happened in the season (`world_events.rs`; newspaper).
    WorldEvent {
        id: String,
    },
    /// A river ice jam, debris flow or avalanche damaged the supply works of a unit.
    Hazard {
        kind: String,
        unit: usize,
        repair_meur: f64,
    },
    /// Food import prices of the harvest year are a spike (`food.rs`), recorded or `drawn`; `dependence` is the share of the
    /// food supply's water from abroad.
    FoodPriceSpike {
        year: i32,
        price_index: f64,
        dependence: f64,
        #[serde(default)]
        drawn: Option<crate::food::card::Drawn>,
    },
    /// A drought brought new or tighter water-use restrictions: the household demand of the next
    /// season is lower by `saving` (share; `links.rs`).
    UseRestrictions {
        saving: f64,
    },
    /// Uninsured flood damage destroyed capital (million EUR) that produces `output_share` of the
    /// potential output until it is rebuilt (`links.rs`).
    CapitalLost {
        meur: f64,
        output_share: f64,
    },
    Rejected {
        action: String,
        reason: String,
    },
    PolicyInForce {
        id: String,
    },
    PolicyRepealed {
        id: String,
        credibility_lost: f64,
    },
    ProjectCompleted {
        project: String,
    },
    ProjectRetired {
        project: String,
    },
    ConstructionStalled,
    Protest {
        group: String,
        approval: f64,
    },
    Outbreak {
        deaths_per_100k: f64,
    },
    /// A neighbour has a cholera outbreak (public news; raises the import risk).
    NeighbourOutbreak {
        neighbour: String,
    },
    /// A cholera epidemic is declared. Cases per 100,000 are known only with health
    /// surveillance; the deaths are those the player can see (one season late without it).
    EpidemicStart {
        cases_per_100k: Option<f64>,
        deaths_per_100k: f64,
    },
    /// The epidemic is over after `seasons` seasons, with the deaths seen per 100,000.
    EpidemicEnd {
        seasons: u32,
        deaths_per_100k: f64,
    },
    DayZeroCountdown {
        days: f64,
    },
    /// A flood above the protection of a unit: return period of the peak, direct damage and the
    /// water fund's repair share, million EUR.
    Flood {
        unit: usize,
        return_years: f64,
        damage_meur: f64,
        fund_meur: f64,
    },
    DayZero,
    Election {
        won: bool,
        probability: f64,
        approval: f64,
        /// The player was in opposition before it.
        #[serde(default)]
        from_opposition: bool,
    },
    /// The government voted on a motion of the opposition (`opposition.rs`).
    Motion {
        id: String,
        adopted: bool,
        probability: f64,
        delay_seasons: u32,
        repeal: bool,
    },
    /// A government takes office (`politics`): camps beside the player's, its seats (the player's own
    /// when the player governs alone) of all, and whether they are a majority.
    Government {
        role: Role,
        camps: Vec<String>,
        own: u32,
        all: u32,
        majority: bool,
    },
    /// Camps offer the player a coalition, or (`junior`) a place in their government.
    CoalitionOffer {
        junior: bool,
        camps: Vec<String>,
        own: u32,
        all: u32,
    },
    /// Parliament voted on a bill of a government without the player's lead. `agreed`: the player
    /// had promised the votes; `yours`: a law of the player fell.
    GovernmentBill {
        bill: BillText,
        passed: bool,
        probability: f64,
        agreed: bool,
        yours: bool,
    },
    /// The government changed its programme after an event (`reason`).
    ProgrammeChanged {
        bill: BillText,
        reason: String,
        withdrawn: bool,
        seasons: u32,
    },
    /// Answer to a compromise the player offered.
    Compromise {
        accepted: bool,
        probability: f64,
        dropped: BillText,
        supported: BillText,
    },
    PromiseKept {
        camp: String,
        law: String,
        capital: f64,
    },
    PromiseBroken {
        camp: String,
        law: String,
        capital: f64,
    },
    /// Another party runs the water administration from now on, or the player's does again (real parties).
    Administration {
        player: bool,
        /// Party that holds the water portfolio.
        holder: String,
        camps: Vec<String>,
        debt_meur: f64,
        building: u32,
    },
    /// A disaster under a government without the player: it falls, an early election follows.
    GovernmentFalls {
        camps: Vec<String>,
        seasons: u32,
    },
    /// The partner left; an early election follows.
    CoalitionEnded {
        camp: String,
        seasons: u32,
    },
    TreatySigned {
        neighbour: String,
        treaty: String,
    },
    TreatyRefused {
        neighbour: String,
        treaty: String,
    },
    TreatyExpired {
        neighbour: String,
        treaty: String,
    },
    ViolationByNeighbourSeen {
        neighbour: String,
        treaty: String,
        severity: f64,
    },
    ViolationByPlayerNoticed {
        neighbour: String,
        treaty: String,
    },
    ComplaintResult {
        neighbour: String,
        upheld: bool,
    },
    SanctionByNeighbour {
        neighbour: String,
    },
    ComplaintByNeighbour {
        neighbour: String,
    },
    Summit {
        year: i32,
    },
    PledgeEvaluated {
        /// The pledged cut (0 to 1).
        #[serde(default)]
        cut: f64,
        achieved_ratio: f64,
        reputation_delta: f64,
    },
    FiscalStress {
        debt_years_revenue: f64,
    },
    Unrest,
    GameLost {
        reason: LoseReason,
    },
    /// The run reached its end year (`modes.rs`).
    RunCompleted {
        year: i32,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TurnResult {
    pub state: CountryState,
    pub events: Vec<Event>,
    /// Why approval changed (per group and for the country).
    pub why: ApprovalChange,
    pub budget: BudgetReport,
    pub economy: EconomyStep,
    /// Results of the economic model (`economy2`); absent when the game does not run it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy2: Option<crate::economy2::Report>,
    /// Results of the share market (`market`) and of the simulated news (`news`); absent when the game does not run them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market: Option<crate::market::Report>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news: Option<crate::news::Report>,
    /// Support and elections of the voter model (`voters`), a shadow; absent when the game does not run it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voters: Option<crate::voters::Report>,
    /// Elections of real parties (`voters::coupling`); absent, also from the save, when one draw decides them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elections: Option<crate::voters::coupling::Report>,
    /// Large outages of the season (`outage`), written by the adapter; absent, also from the save, without any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outages: Vec<crate::outage::EventReport>,
    /// Inputs for the next simulated season.
    pub sim_inputs: SimInputs,
    /// Treaty compliance panel (neighbours' side is `Unknown` without monitoring).
    pub compliance: Vec<ComplianceReport>,
    /// Neighbour violations the player cannot see (for the debrief, never for the live UI).
    pub hidden_violations: Vec<(String, String)>,
    pub deaths_per_100k: f64,
    /// Grants to municipalities of the season (payout, commitment, rate, pace).
    pub grants: GrantStep,
    /// Units with flood damage in the season.
    pub floods: Vec<FloodDamage>,
    /// Score gained this season and the running total.
    pub score_delta: f64,
    pub score_total: f64,
}

fn reject(events: &mut Vec<Event>, action: &str, reason: String) {
    events.push(Event::Rejected {
        action: action.to_string(),
        reason,
    });
}

/// Carries out the orders of the window Politics. An offer that is not taken lapses: without a
/// partner the player governs without a majority, or stays in opposition.
fn decide_politics(
    cfg: &Config,
    st: &mut CountryState,
    orders: &[PoliticsAction],
    events: &mut Vec<Event>,
) {
    if !st.politics.enabled {
        return;
    }
    for a in orders {
        let done = match a {
            PoliticsAction::Accept { camp } => {
                coalition::accept(cfg, st, camp).map(|e| events.push(e))
            }
            PoliticsAction::Counter { bill } => agenda::counter(cfg, st, *bill),
            PoliticsAction::Campaign { bill, group } => agenda::campaign(cfg, st, *bill, group),
            PoliticsAction::Compromise { drop, support } => {
                agenda::compromise(cfg, st, *drop, *support).map(|e| events.push(e))
            }
            PoliticsAction::ElectionCampaign => office::campaign(cfg, st),
        };
        if let Err(r) = done {
            reject(events, "politics", r);
        }
    }
    if !st.politics.offers.is_empty() {
        st.politics.offers.clear();
        if st.politics.role == Role::Minority
            && let Some(t) = &cfg.politics
        {
            events.push(coalition::government_event(st, t));
        }
    }
    office::note(cfg, st, events);
}

/// Resolve one season. Pure apart from the seeded generator inside the state.
pub fn resolve_turn(
    cfg: &Config,
    state: &CountryState,
    summary: &SeasonSummary,
    decisions: &Decisions,
) -> TurnResult {
    resolve_turn_with(cfg, state, summary, decisions, None)
}

/// [`resolve_turn`] with the hourly electricity balance of the season, if the caller already has it
/// (`energy::balance_hours`). It saves time and changes no result.
pub fn resolve_turn_with(
    cfg: &Config,
    state: &CountryState,
    summary: &SeasonSummary,
    decisions: &Decisions,
    balance: Option<LeverRun>,
) -> TurnResult {
    let mut st = state.clone();
    let mut events: Vec<Event> = Vec::new();

    if st.status != GameStatus::Running {
        let mean = st.mean_approval(cfg);
        let sim_inputs = policy::sim_inputs(cfg, &st);
        return TurnResult {
            why: ApprovalChange {
                groups: vec![],
                mean_before: mean,
                mean_after: mean,
                country: vec![],
            },
            budget: BudgetReport::default(),
            economy: EconomyStep {
                gdp_meur_year: st.gdp_meur_year,
                potential_meur_year: st.potential_gdp_meur_year,
                gap: 0.0,
                sanction_hit: 0.0,
                growth_annual: 0.0,
                gdp_per_head_eur: if st.population > 0.0 {
                    st.gdp_meur_year * 1.0e6 / st.population
                } else {
                    0.0
                },
                population_factor: st.economy.population_factor,
                public_capital_factor: st.economy.public_capital_factor,
            },
            economy2: None,
            market: None,
            news: None,
            voters: None,
            elections: None,
            outages: Vec::new(),
            sim_inputs,
            compliance: vec![],
            hidden_violations: vec![],
            deaths_per_100k: 0.0,
            grants: GrantStep::default(),
            floods: Vec::new(),
            score_delta: 0.0,
            score_total: st.score.last_total,
            events: match st.status {
                GameStatus::Lost(reason) => vec![Event::GameLost { reason }],
                _ => vec![],
            },
            state: st,
        };
    }

    let year = st.year();
    st.population = summary.population;
    st.served_share = summary.served_share;
    economy::step_population_link(cfg, &mut st);
    let shares = cfg.group_shares(f64::from(year));
    for g in &mut st.groups {
        if let Some((_, s)) = shares.iter().find(|(id, _)| *id == g.id) {
            g.share = *s;
        }
    }
    // 0. Historic world events of the season: one-off effects now, the others while active.
    for id in crate::world_events::fire(cfg, &mut st, &decisions.world_events) {
        events.push(Event::WorldEvent { id });
    }
    let mean_prev = st.mean_approval(cfg);
    let approval_mult = groups::enforcement_cost_multiplier(cfg, mean_prev);
    let monitored_prev = projects::capacity_totals(cfg, &st).monitored_sites;

    // 1. Pending laws advance.
    for id in policy::advance_pending(&mut st) {
        events.push(Event::PolicyInForce { id });
    }
    crate::economy2::passengers::tickets::join_saved(cfg, &mut st);
    if let Some(id) = crate::economy2::passengers::tickets::follow_record(cfg, &mut st) {
        events.push(Event::PolicyInForce { id });
    }
    for id in crate::economy2::passengers::state_tickets::follow_record(cfg, &mut st) {
        events.push(Event::PolicyInForce { id });
    }

    // 2. Decisions. In opposition an order for a law is a motion the government votes on.
    let mut sp = Spending::default();
    if let Some(m) = decisions.maintenance_level {
        st.maintenance_level = m.clamp(0.0, 1.0);
    }
    decide_politics(cfg, &mut st, &decisions.politics, &mut events);
    let administers = office::administers(cfg, &st);
    for a in &decisions.policies {
        let by_motion = match a {
            PolicyAction::Enact { id, .. } | PolicyAction::Repeal { id } => {
                politics::by_motion(cfg, &st, id)
            }
            PolicyAction::SetEnforcement { .. } => false,
        };
        let motion = match a {
            _ if !by_motion => None,
            PolicyAction::Enact { id, level, choice } => Some((
                id,
                Ask::Change {
                    level: *level,
                    choice: choice.as_deref(),
                },
            )),
            PolicyAction::Repeal { id } => Some((id, Ask::Repeal)),
            PolicyAction::SetEnforcement { .. } => None,
        };
        if let Some((id, ask)) = motion {
            match opposition::vote(cfg, &mut st, id, ask) {
                Ok((m, adopted)) => {
                    if adopted {
                        sp.admin_meur += m.money_meur;
                        politics::own_law(&mut st, id);
                    }
                    events.push(Event::Motion {
                        id: id.clone(),
                        adopted,
                        probability: m.probability,
                        delay_seasons: m.delay_seasons,
                        repeal: ask == Ask::Repeal,
                    });
                }
                Err(r) => reject(&mut events, &format!("motion {id}"), r),
            }
            continue;
        }
        match a {
            PolicyAction::Enact { id, level, choice } => {
                let broken = coalition::breaks(cfg, &st, id, *level);
                match policy::enact(cfg, &mut st, id, *level, choice.as_deref()) {
                    Ok(e) => {
                        sp.admin_meur += e.money_meur;
                        politics::own_law(&mut st, id);
                        if let Some(i) = broken {
                            coalition::broke(cfg, &mut st, i, &mut events);
                        }
                    }
                    Err(r) => reject(&mut events, &format!("enact {id}"), r),
                }
            }
            PolicyAction::Repeal { id } => match policy::repeal(cfg, &mut st, id) {
                Ok(policy::Repealed::Law {
                    credibility_lost, ..
                }) => events.push(Event::PolicyRepealed {
                    id: id.clone(),
                    credibility_lost,
                }),
                Ok(policy::Repealed::Cancelled) => {}
                Err(r) => reject(&mut events, &format!("repeal {id}"), r),
            },
            PolicyAction::SetEnforcement { id, level } => {
                if let Err(r) = policy::set_enforcement(&mut st, id, *level) {
                    reject(&mut events, &format!("enforcement {id}"), r);
                }
            }
        }
    }
    coalition::check_promises(cfg, &mut st, &mut events);
    sp.admin_meur += agenda::votes(cfg, &mut st, &mut events);
    for b in &decisions.builds {
        if let Err(r) = projects::start(cfg, &mut st, b) {
            reject(&mut events, &format!("build {}", b.project), r);
        }
    }
    for uid in &decisions.decommission {
        if let Err(r) = projects::decommission(&mut st, *uid) {
            reject(&mut events, "decommission", r);
        }
    }
    sp.research_meur = decisions.research_meur.max(0.0);
    st.research_total_meur += sp.research_meur;
    for d in &decisions.diplomacy {
        match d {
            DiplomacyAction::Propose {
                neighbour,
                treaty,
                side_payment_meur,
            } => match diplomacy::propose(cfg, &mut st, neighbour, treaty, *side_payment_meur) {
                Ok(p) if p.accepted => {
                    sp.side_payments_meur += side_payment_meur;
                    events.push(Event::TreatySigned {
                        neighbour: neighbour.clone(),
                        treaty: treaty.clone(),
                    });
                }
                Ok(_) => events.push(Event::TreatyRefused {
                    neighbour: neighbour.clone(),
                    treaty: treaty.clone(),
                }),
                Err(r) => reject(&mut events, &format!("propose {treaty} to {neighbour}"), r),
            },
            DiplomacyAction::SidePayment { neighbour, meur } => {
                match diplomacy::side_payment(cfg, &mut st, neighbour, *meur) {
                    Ok(()) => sp.side_payments_meur += meur,
                    Err(r) => reject(&mut events, "side payment", r),
                }
            }
            DiplomacyAction::Complaint { neighbour } => {
                match diplomacy::complaint(cfg, &mut st, neighbour, &monitored_prev) {
                    Ok(r) => events.push(Event::ComplaintResult {
                        neighbour: neighbour.clone(),
                        upheld: matches!(r, ComplaintResult::Upheld { .. }),
                    }),
                    Err(r) => reject(&mut events, "complaint", r),
                }
            }
            DiplomacyAction::Sanction { neighbour, seasons } => {
                if let Err(r) = diplomacy::sanction(cfg, &mut st, neighbour, *seasons) {
                    reject(&mut events, "sanction", r);
                }
            }
            DiplomacyAction::Withdraw { neighbour, treaty } => {
                if let Err(r) = diplomacy::withdraw(cfg, &mut st, neighbour, treaty) {
                    reject(&mut events, "withdraw", r);
                }
            }
        }
    }
    if st.summit_open {
        st.summit_open = false;
        match decisions.pledge {
            Some(cut) => {
                let cut = cut.clamp(0.0, 1.0);
                st.pledge = Some(Pledge {
                    cut,
                    emissions_at_pledge: summary.emissions_index,
                    target_index: summary.emissions_index * (1.0 - cut),
                    season: st.season,
                });
            }
            None => {
                st.reputation =
                    (st.reputation + cfg.rules.summit.reputation_free_rider).clamp(0.0, 100.0);
            }
        }
    } else if decisions.pledge.is_some() {
        reject(&mut events, "pledge", "no summit is open".into());
    }

    // Energy system of the season: renewables programme, mix, emissions, prices (`energy.rs`).
    let energy_mix = crate::energy::step(cfg, &mut st, summary, balance);
    for h in &summary.costs.hazards {
        events.push(Event::Hazard {
            kind: h.kind.clone(),
            unit: h.unit,
            repair_meur: h.repair_meur,
        });
    }
    // Food system of a finished harvest year: production, trade, virtual water, prices
    // (`food.rs`).
    let food_year = crate::food::step(cfg, &mut st, summary);
    if let Some(y) = &food_year
        && y.spike
    {
        events.push(Event::FoodPriceSpike {
            year: y.year,
            price_index: y.price_index,
            dependence: y.dependence,
            drawn: cfg.food.as_ref().and_then(|f| f.drawn(y.year)),
        });
    }

    // Mandatory costs decided by the season itself: grants to municipalities (commitments of
    // the season's connections, payouts of earlier ones) and the repair of flood damage.
    let building_price =
        crate::economy2::costs::water_costs(cfg, &st).map_or(1.0, |c| c.construction);
    let grants = mandatory::step_grants(cfg, &mut st, summary);
    sp.grants_meur = grants.payout_meur;
    let floods = mandatory::floods(cfg, summary, st.gdp_meur_year);
    let flood_damage: f64 = floods.iter().map(|f| f.damage_meur).sum();
    sp.flood_repair_meur = floods.iter().map(|f| f.fund_meur).sum();
    for f in &floods {
        events.push(Event::Flood {
            unit: f.unit,
            return_years: f.return_years,
            damage_meur: f.damage_meur,
            fund_meur: f.fund_meur,
        });
    }
    let (flood_points, flood_gap) = mandatory::flood_effects(cfg, flood_damage, st.gdp_meur_year);

    // 3. Projects, with a fiscal stall when debt is far above revenue.
    let pre = economy::close_budget(
        cfg,
        &st,
        summary,
        st.gdp_meur_year,
        Spending {
            grants_meur: sp.grants_meur,
            flood_repair_meur: sp.flood_repair_meur,
            ..Spending::default()
        },
        approval_mult,
    );
    let stalled =
        economy::debt_in_years_of_revenue(&pre) > cfg.rules.budget.debt_limit_years_revenue;
    let ps = projects::step(cfg, &mut st, stalled);
    if stalled
        && st
            .projects
            .iter()
            .any(|p| matches!(p.phase, crate::state::ProjectPhase::Building { .. }))
    {
        events.push(Event::ConstructionStalled);
    }
    sp.construction_meur = ps.construction_meur;
    sp.project_opex_meur = ps.opex_meur;
    sp.maintenance_meur = ps.maintenance_meur;
    economy::step_water_capital(
        cfg,
        &mut st,
        summary,
        // The capital counts what is built, not what it costs.
        ps.built_meur + grants.eligible_meur / building_price,
    );
    for c in ps.completed {
        events.push(Event::ProjectCompleted { project: c });
    }
    for c in ps.retired {
        events.push(Event::ProjectRetired { project: c });
    }

    // 4. Economy and demand response. Floods and chronic shortages leave lasting losses of
    // potential output, shortages bring use restrictions (`links.rs`).
    let lost = crate::links::step_capital(
        cfg,
        &mut st,
        flood_damage,
        economy::output_gap(cfg, summary),
    );
    if let Some(saving) = crate::links::step_restrictions(cfg, &mut st, summary) {
        events.push(Event::UseRestrictions { saving });
    }
    let (potential_base, potential_factor) = economy::potential_parts(cfg, &st);
    if lost > 0.0 {
        events.push(Event::CapitalLost {
            meur: lost,
            output_share: crate::links::output_share_of_capital(cfg, lost, potential_base),
        });
    }
    // The economic model (`economy2`), when the run has it: business cycle, losses in the supply chains, firms.
    let before = st.gdp_meur_year;
    let price = energy_mix.as_ref().map_or(1.0, |m| m.price_index);
    let cycle_before = crate::market::before(cfg, &st);
    let mut eco2 = crate::economy2::step(cfg, &mut st, summary, &floods, price);
    crate::economy2::take_out(&mut st);
    let mut econ = if crate::economy2::replaces_gaps(cfg, &st) {
        economy::step_economy_with_gap(cfg, &st, 0.0, 0.0)
    } else {
        economy::step_economy(cfg, &st, summary, flood_gap)
    };
    let reference = economy::reference_growth(cfg, &st);
    if let Some(r) = eco2.as_mut() {
        econ = crate::economy2::apply(cfg, &mut st, econ, before, reference, r);
    }
    st.gdp_meur_year = econ.gdp_meur_year;
    st.potential_gdp_meur_year = econ.potential_meur_year;
    // The share market reads the season of the economic model, off by default.
    // Losses of listed firms by the failure of a counterpart; empty without the firm network of the economic model.
    let links = crate::economy2::model(cfg).map_or_else(Vec::new, |m| m.link_losses(eco2.as_ref()));
    let market = crate::market::step(cfg, &mut st, cycle_before, eco2.as_ref(), &links);
    crate::market::feedback(cfg, &mut st);
    st.links.potential_factor = potential_factor;
    st.economy.applied_factor = st.economy.factor();
    let strict = policy::effective_by_kind(cfg, &st, crate::data::PolicyKind::BuildingCode);
    let target = policy::target_demand_multiplier(cfg, policy::tariff_ratio(cfg, &st), strict);
    let k = cfg.rules.elasticity.adjustment;
    for (m, t) in st.demand_mult.iter_mut().zip(target) {
        *m += k * (t - *m);
    }

    // 5. Budget.
    let levy_gdp = eco2
        .as_ref()
        .and_then(|r| r.fund_gdp)
        .unwrap_or(st.gdp_meur_year);
    let budget = economy::close_budget(cfg, &st, summary, levy_gdp, sp, approval_mult);
    st.debt_meur = budget.debt_after;
    let debt_years = economy::debt_in_years_of_revenue(&budget);
    if debt_years > cfg.rules.budget.debt_limit_years_revenue * 0.8 {
        events.push(Event::FiscalStress {
            debt_years_revenue: debt_years,
        });
    }

    // 6. Diplomacy.
    let monitored = projects::capacity_totals(cfg, &st).monitored_sites;
    let check = diplomacy::check_treaties(cfg, &mut st, summary, &monitored);
    for r in &check.reports {
        if r.party == diplomacy::Party::Neighbour
            && r.status == diplomacy::ComplianceStatus::Violated
        {
            events.push(Event::ViolationByNeighbourSeen {
                neighbour: r.neighbour.clone(),
                treaty: r.treaty.clone(),
                severity: r.severity,
            });
        }
    }
    for (n, t, _) in &check.player_violations_noticed {
        events.push(Event::ViolationByPlayerNoticed {
            neighbour: n.clone(),
            treaty: t.clone(),
        });
    }
    diplomacy::decay_and_drift(cfg, &mut st);
    let ai = diplomacy::neighbour_ai_turn(cfg, &mut st);
    for n in &ai.complaints_by {
        events.push(Event::ComplaintByNeighbour {
            neighbour: n.clone(),
        });
    }
    for n in &ai.sanctioned_by {
        events.push(Event::SanctionByNeighbour {
            neighbour: n.clone(),
        });
    }
    for (n, t) in diplomacy::expire(&mut st) {
        events.push(Event::TreatyExpired {
            neighbour: n,
            treaty: t,
        });
    }

    // 7. Approval.
    let ctx = DriverCtx {
        growth_dev: eco2
            .as_ref()
            .and_then(|r| r.growth_dev)
            .unwrap_or(econ.growth_annual - reference),
        debt_burden: (debt_years - 1.0).clamp(0.0, 5.0),
        mean_condition: projects::mean_condition(cfg, &st),
        energy_price: energy_mix.as_ref().map_or(1.0, |m| m.price_index),
        import_share: energy_mix.as_ref().map_or(0.0, |m| m.import_share),
        food_price: st.food.last().map_or(1.0, |y| y.consumer_index),
        farm_income: st.food.last().map_or(1.0, |y| y.farm_income_index),
    };
    let stances = policy::stances(cfg, &st);
    let mut shocks: Vec<Shock> = Vec::new();
    for s in st.sanctions.iter().filter(|s| s.on_player) {
        shocks.push(Shock {
            label: format!("sanction by {}", s.neighbour),
            group: Some("industry".into()),
            points: -600.0 * s.gdp_hit,
        });
    }
    // Day Zero countdown (capital).
    let cap = &summary.capital;
    // Only water that was not there counts: a shortage of intake, pipe or treatment capacity
    // does not run the city's reserve down.
    let deficit_per_day = cap.water_shortage_m3.max(0.0) / (365.0 / f64::from(SEASONS_PER_YEAR));
    st.day_zero_days = (deficit_per_day > 0.0
        && summary.capital_water_shortage_frac() >= cfg.rules.day_zero.warn_shortage)
        .then(|| cap.reserve_m3.max(0.0) / deficit_per_day);
    if let Some(d) = st.day_zero_days
        && d <= cfg.rules.day_zero.warn_days
    {
        events.push(Event::DayZeroCountdown { days: d });
        shocks.push(Shock {
            label: "Day Zero countdown".into(),
            group: None,
            points: -15.0,
        });
    }
    if flood_points < 0.0 {
        shocks.push(Shock {
            label: "flood damage".into(),
            group: None,
            points: flood_points,
        });
    }
    shocks.extend(decisions.shocks.iter().cloned());
    shocks.extend(crate::world_events::shocks(cfg, &st));
    shocks.extend(politics::shocks(cfg, &mut st));
    let why = groups::update_approvals(cfg, &mut st.groups, summary, &ctx, &stances, &shocks);
    let mean = why.mean_after;

    // 8. Political capital and credibility. Without the administration the player gains by what the country holds against it.
    let heard = if administers { mean } else { 100.0 - mean };
    let gain = groups::capital_gain(cfg, heard, st.credibility)
        * opposition::capital_gain_factor(cfg, &st);
    st.political_capital = (st.political_capital + gain).min(cfg.rules.capital.cap);
    st.credibility = (st.credibility + cfg.rules.capital.credibility_recovery).min(100.0);

    // 9. Events and lose conditions.
    for g in &st.groups {
        if g.approval < cfg.rules.approval.protest_threshold
            && g.share >= cfg.rules.approval.protest_min_share
        {
            events.push(Event::Protest {
                group: g.id.clone(),
                approval: g.approval,
            });
        }
    }
    let dp100k = if summary.population > 0.0 {
        summary.health.deaths / summary.population * 1.0e5
    } else {
        0.0
    };
    // The diarrhoea outbreak event sees the deaths of the season at once; cholera goes through
    // the declaration with its fog of knowledge (`epidemic::track`).
    let other_deaths = (summary.health.deaths - summary.health.cholera_deaths).max(0.0);
    let other_dp100k = if summary.population > 0.0 {
        other_deaths / summary.population * 1.0e5
    } else {
        0.0
    };
    let outbreak = other_dp100k >= cfg.rules.health.outbreak_deaths_per_100k;
    if outbreak {
        events.push(Event::Outbreak {
            deaths_per_100k: other_dp100k,
        });
    }
    let tracked = epidemic::track(cfg, &mut st, &summary.health, summary.population);
    if let Some((cases, deaths)) = tracked.started {
        events.push(Event::EpidemicStart {
            cases_per_100k: cases,
            deaths_per_100k: deaths,
        });
    }
    if let Some((seasons, deaths)) = tracked.ended {
        events.push(Event::EpidemicEnd {
            seasons,
            deaths_per_100k: deaths,
        });
    }
    for n in epidemic::neighbour_outbreaks(cfg, &mut st) {
        events.push(Event::NeighbourOutbreak { neighbour: n });
    }
    epidemic::draw_imports(cfg, &mut st);
    st.epidemic_streak = if dp100k >= cfg.rules.health.epidemic_deaths_per_100k {
        st.epidemic_streak + 1
    } else {
        0
    };
    st.unrest_streak = if mean < cfg.rules.unrest.approval_below {
        st.unrest_streak + 1
    } else {
        0
    };
    if st.unrest_streak > 0 {
        events.push(Event::Unrest);
    }
    let mut lost: Option<LoseReason> = None;
    if summary.capital_water_shortage_frac() >= cfg.rules.day_zero.shortage_threshold
        && cap.reserve_m3 <= 0.0
    {
        events.push(Event::DayZero);
        lost = Some(LoseReason::DayZero);
    }
    if st.epidemic_streak >= cfg.rules.health.epidemic_seasons {
        lost.get_or_insert(LoseReason::Epidemic);
    }
    if st.unrest_streak >= cfg.rules.unrest.seasons {
        lost.get_or_insert(LoseReason::Unrest);
    }

    let mut trouble = agenda::trouble(cfg, &st, summary, flood_damage, outbreak, debt_years);
    if !administers && office::over_the_limit(cfg, &st) {
        trouble.debt = true;
        office::answer_debt_again(&mut st);
    }
    agenda::react(cfg, &mut st, trouble, &mut events);

    // Real parties: the state elections and the President by the voter model, off by default.
    let ended = st.season;
    let mut held = if decisions.no_loss || decisions.keep_office {
        None
    } else {
        coupling::step(cfg, &mut st, ended, eco2.as_ref())
    };

    // Advance the clock, then elections and summits at the new season.
    st.season += 1;
    if st.season >= st.next_election_season {
        let e = &cfg.rules.election;
        let p = 1.0 / (1.0 + (-(mean - e.centre) / e.spread).exp());
        let draw = rng::next_f64(&mut st.rng);
        // The voter model draws from its own stream; the draw above is taken all the same.
        let model = held
            .as_mut()
            .and_then(|r| coupling::national(cfg, &mut st, ended, mean, r));
        let p = model.as_ref().map_or(p, |m| m.chance);
        let won = model
            .as_ref()
            .map_or(draw < p || decisions.no_loss, |m| m.leads);
        let junior =
            st.politics.enabled && st.politics.role == Role::Junior && !decisions.keep_office;
        events.push(Event::Election {
            won,
            probability: p,
            approval: mean,
            from_opposition: st.in_opposition(),
        });
        let before = st.political_capital;
        if won {
            st.opposition_since = None;
        } else if junior {
            // The capital was lost with the first defeat.
            st.opposition_since = Some(st.season);
        } else if !decisions.keep_office {
            opposition::leave_office(cfg, &mut st);
        }
        st.next_election_season =
            st.season + (cfg.election_interval(st.year()) as u32) * SEASONS_PER_YEAR;
        if !decisions.no_loss && !decisions.keep_office {
            let lost = before - st.political_capital;
            match &model {
                Some(m) => formation::after(cfg, &mut st, m, lost, &mut events),
                None => {
                    coalition::after_election(cfg, &mut st, mean, draw, won, lost, &mut events);
                }
            }
        }
    }
    if diplomacy::summit_due(cfg, &st) {
        if let Some(p) = st.pledge.take() {
            let span = p.emissions_at_pledge - p.target_index;
            let ratio = if span > 1e-9 {
                (p.emissions_at_pledge - summary.emissions_index) / span
            } else {
                1.0
            };
            let delta = diplomacy::pledge_reputation_delta(cfg, p.cut, ratio);
            st.reputation = (st.reputation + delta).clamp(0.0, 100.0);
            events.push(Event::PledgeEvaluated {
                cut: p.cut,
                achieved_ratio: ratio,
                reputation_delta: delta,
            });
        }
        st.summit_open = true;
        events.push(Event::Summit { year: st.year() });
    }
    if !administers && lost.take().is_some() {
        office::government_falls(&mut st, &mut events);
    }
    office::fade(cfg, &mut st);
    office::note(cfg, &mut st, &mut events);
    if let Some(r) = lost.filter(|_| !decisions.no_loss) {
        st.status = GameStatus::Lost(r);
        events.push(Event::GameLost { reason: r });
    }

    // 10. Score.
    let sc = &cfg.rules.score;
    let safe_py = summary.population * summary.health.safe_share / f64::from(SEASONS_PER_YEAR);
    st.score.safe_person_years += safe_py;
    st.score.ecosystem_seasons += summary.ecology_index;
    let debt_ratio = (st.debt_meur / st.gdp_meur_year.max(1.0)).max(0.0);
    let delta = sc.safe_water_per_million_person_years * safe_py / 1.0e6
        + sc.ecosystem_per_season * summary.ecology_index
        - sc.debt_penalty_per_gdp * debt_ratio
        + sc.standing_per_point * (st.reputation - 50.0) / 50.0;
    st.score.last_total += delta;

    // The simulated news report the season, off by default. The clock is already at the next one.
    let season = st.season.saturating_sub(1);
    let news = crate::news::step(
        cfg,
        &mut st,
        season,
        summary,
        &events,
        eco2.as_ref(),
        market.as_ref(),
    );
    crate::news::feedback(cfg, &mut st, news.as_ref());
    // The voter model reads the season and moves nothing, off by default.
    let voters = crate::voters::step(cfg, &mut st, season, eco2.as_ref());

    let sim_inputs = policy::sim_inputs(cfg, &st);
    // Sector order check keeps the arrays honest if the simulation adds sectors.
    debug_assert_eq!(Sector::ALL.len(), 5);
    TurnResult {
        why,
        budget,
        economy: econ,
        economy2: eco2,
        market,
        news,
        voters,
        elections: held,
        outages: Vec::new(),
        sim_inputs,
        compliance: check.reports,
        hidden_violations: check.hidden_neighbour_violations,
        deaths_per_100k: dp100k,
        grants,
        floods,
        score_delta: delta,
        score_total: st.score.last_total,
        events,
        state: st,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::diplomacy::{ComplianceStatus, Party};
    use crate::state::{ProjectPhase, TreatyInstance};
    use crate::summary::BorderObs;

    fn calm() -> SeasonSummary {
        SeasonSummary::calm(7.0e6)
    }

    fn run(cfg: &Config, st: &CountryState, s: &SeasonSummary, d: &Decisions) -> TurnResult {
        resolve_turn(cfg, st, s, d)
    }

    /// In the projection years the turn applies the population/labour and public water-capital
    /// links: a population jump and water investment raise the factors and GDP per head is set.
    #[test]
    fn economic_links_move_output_after_the_gdp_projection() {
        let mut cfg = test_config();
        cfg.rules.water_capital.elasticity = 0.1;
        let g = cfg.gdp.as_ref().expect("series");
        let start = g.projection_start_year();
        let mut st = CountryState::new(&cfg, 1);
        st.next_election_season = u32::MAX;
        st.season = ((start - st.start_year) as u32) * SEASONS_PER_YEAR;
        st.economy.last_population_year = start - 1;
        st.economy.last_population = 9.0e6;
        st.economy.capital_initialized = true;
        st.economy.water_capital_meur = 5_000.0;
        st.economy.capital_reference_meur = 5_000.0;
        let mut s = calm();
        s.population = 9.2e6;
        s.costs.supply_connected = 9.2e6;
        let r = run(&cfg, &st, &s, &Decisions::default());
        assert!(r.state.economy.population_factor > 1.0);
        assert!(r.state.economy.public_capital_factor > 1.0);
        assert_eq!(
            r.economy.population_factor,
            r.state.economy.population_factor
        );
        assert_eq!(
            r.economy.public_capital_factor,
            r.state.economy.public_capital_factor
        );
        assert!(r.economy.gdp_per_head_eur > 0.0);
        assert!(r.state.economy.water_capital_meur > 5_000.0);
    }

    /// Without a GDP series the potential grows from the last season's value; a change of the
    /// population factor must reach it once, and only once.
    #[test]
    fn the_population_link_moves_output_without_a_gdp_series() {
        let mut cfg = test_config();
        cfg.gdp = None;
        let run_with = |people: f64| {
            let mut st = CountryState::new(&cfg, 1);
            st.next_election_season = u32::MAX;
            st.economy.last_population_year = st.year() - 1;
            st.economy.last_population = 7.0e6;
            let mut s = calm();
            s.population = people;
            s.costs.supply_connected = 7.0e6;
            for _ in 0..3 {
                st = run(&cfg, &st, &s, &Decisions::default()).state;
            }
            st
        };
        let (base, more) = (run_with(7.0e6), run_with(7.7e6));
        let want = more.economy.population_factor / base.economy.population_factor;
        assert!(want > 1.04, "{want}");
        let got = more.potential_gdp_meur_year / base.potential_gdp_meur_year;
        assert!((got / want - 1.0).abs() < 2e-3, "{got} vs {want}");
    }

    #[test]
    fn budget_closes_and_state_follows_the_report() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let d = Decisions {
            research_meur: 5.0,
            builds: vec![BuildOrder {
                project: "wastewater_plant".into(),
                units: 1.0,
                length_km: 0.0,
                site: String::new(),
            }],
            ..Default::default()
        };
        let r = run(&cfg, &st, &calm(), &d);
        let b = &r.budget;
        assert!((b.debt_after - (b.debt_before - (b.revenue() - b.cost()))).abs() < 1e-9);
        assert_eq!(r.state.debt_meur, b.debt_after);
        assert_eq!(b.research, 5.0);
        assert!(b.construction > 0.0);
        assert_eq!(r.state.season, 1);
    }

    /// A flood above the protection: the fund pays its share as a budget line, the event is
    /// reported, approval takes a labelled shock and output dips.
    #[test]
    fn flood_damage_enters_budget_events_approval_and_output() {
        use crate::summary::{FloodFrequency, FloodSite};
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let g = FloodFrequency {
            loc: 100.0,
            scale: 40.0,
            shape: 0.0,
        };
        let mut s = calm();
        s.costs.floods = vec![FloodSite {
            unit: 2,
            peak_m3s: g.quantile(200.0),
            annual_max: g,
            protection_m3s: g.quantile(30.0),
            people: 1.5e6,
            ..FloodSite::default()
        }];
        let calm_run = run(&cfg, &st, &calm(), &Decisions::default());
        let r = run(&cfg, &st, &s, &Decisions::default());
        assert_eq!(calm_run.budget.flood_repair, 0.0);
        assert!(r.budget.flood_repair > 0.0);
        assert_eq!(r.floods.len(), 1);
        assert!((r.floods[0].fund_meur - r.budget.flood_repair).abs() < 1e-9);
        assert!(
            r.events
                .iter()
                .any(|e| matches!(e, Event::Flood { unit: 2, .. }))
        );
        assert!(
            r.why
                .country
                .iter()
                .any(|c| format!("{:?}", c.cause).contains("flood"))
        );
        assert!(r.economy.gdp_meur_year < calm_run.economy.gdp_meur_year);
        let b = &r.budget;
        assert!((b.debt_after - (b.debt_before - (b.revenue() - b.cost()))).abs() < 1e-9);
    }

    #[test]
    fn why_decomposition_is_consistent_over_a_scenario() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 4);
        st.political_capital = 100.0;
        let mut s = calm();
        s.delivered_m3[Sector::Agriculture as usize] = 4.0e7;
        s.health.relative_risk = 1.6;
        let mut d = Decisions::default();
        d.policies.push(PolicyAction::Enact {
            id: "pumping_quota".into(),
            level: 1.0,
            choice: None,
        });
        for i in 0..12 {
            let r = run(&cfg, &st, &s, &d);
            d = Decisions::default();
            let w = &r.why;
            assert!(
                (w.mean_before + w.country_sum() - w.mean_after).abs() < 1e-9,
                "season {i}"
            );
            for g in &w.groups {
                let sum: f64 = g.contributions.iter().map(|c| c.points).sum();
                assert!((g.before + sum - g.after).abs() < 1e-9);
                assert!((0.0..=100.0).contains(&g.after));
            }
            st = r.state;
        }
        // After the quota entered into force a policy cause shows up for farmers.
        let r = run(&cfg, &st, &s, &Decisions::default());
        let farm = r.why.groups.iter().find(|g| g.id == "farmers").unwrap();
        assert!(farm.contributions.iter().any(
            |c| matches!(&c.cause, groups::Cause::Policy(p) if p == "pumping_quota")
                && c.points < 0.0
        ));
    }

    #[test]
    fn game_shocks_of_the_decisions_move_only_their_group() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let plain = run(&cfg, &st, &calm(), &Decisions::default());
        let d = Decisions {
            shocks: vec![Shock {
                label: "wetlands restored".into(),
                group: Some("environmentalists".into()),
                points: 10.0,
            }],
            ..Default::default()
        };
        let r = run(&cfg, &st, &calm(), &d);
        let approval =
            |r: &TurnResult, id: &str| r.state.groups.iter().find(|g| g.id == id).unwrap().approval;
        let k = cfg.group("environmentalists").unwrap().inertia;
        let gain = approval(&r, "environmentalists") - approval(&plain, "environmentalists");
        assert!((gain - k * 10.0).abs() < 1e-9, "{gain}");
        assert!((approval(&r, "farmers") - approval(&plain, "farmers")).abs() < 1e-12);
        let env = r
            .why
            .groups
            .iter()
            .find(|g| g.id == "environmentalists")
            .unwrap();
        assert!(
            env.contributions
                .iter()
                .any(|c| matches!(&c.cause, groups::Cause::Event(e) if e == "wetlands restored"))
        );
    }

    #[test]
    fn law_enters_sim_inputs_after_its_delay() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 2);
        st.political_capital = 100.0;
        let d = Decisions {
            policies: vec![
                PolicyAction::Enact {
                    id: "env_flow".into(),
                    level: 0.3,
                    choice: None,
                },
                PolicyAction::SetEnforcement {
                    id: "env_flow".into(),
                    level: 1.0,
                },
            ],
            ..Default::default()
        };
        let mut r = run(&cfg, &st, &calm(), &d);
        let delay = cfg.policy("env_flow").unwrap().delay_seasons;
        let mut seasons_off = 0;
        while r.sim_inputs.law.env_flow == upstream_sim::water_use::allocate::EnvFlow::Off {
            seasons_off += 1;
            r = run(&cfg, &r.state, &calm(), &Decisions::default());
            assert!(seasons_off < 20);
        }
        // Decision after season 0, delay d: first turn call = decision, the law enters the
        // sim inputs returned by the call d turns later.
        assert_eq!(seasons_off, delay);
        assert!(r.events.contains(&Event::PolicyInForce {
            id: "env_flow".into()
        }));
    }

    #[test]
    fn unaffordable_and_invalid_decisions_are_rejected_not_applied() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 2);
        st.political_capital = 0.0;
        let d = Decisions {
            policies: vec![PolicyAction::Enact {
                id: "env_flow".into(),
                level: 0.3,
                choice: None,
            }],
            builds: vec![BuildOrder {
                project: "nope".into(),
                units: 1.0,
                length_km: 0.0,
                site: String::new(),
            }],
            diplomacy: vec![DiplomacyAction::Complaint {
                neighbour: "mars".into(),
            }],
            pledge: Some(0.2),
            ..Default::default()
        };
        let r = run(&cfg, &st, &calm(), &d);
        let rej = r
            .events
            .iter()
            .filter(|e| matches!(e, Event::Rejected { .. }))
            .count();
        assert_eq!(rej, 4);
        assert!(r.state.policy("env_flow").unwrap().pending.is_none());
    }

    #[test]
    fn day_zero_is_lost_when_the_capital_runs_dry() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let mut s = calm();
        s.capital = crate::summary::CapitalSupply {
            requested_m3: 1.0e7,
            delivered_m3: 1.0e6,
            reserve_m3: 0.0,
            water_shortage_m3: 9.0e6,
        };
        let r = run(&cfg, &st, &s, &Decisions::default());
        assert_eq!(r.state.status, GameStatus::Lost(LoseReason::DayZero));
        assert!(r.events.contains(&Event::DayZero));
        // Frozen afterwards.
        let r2 = run(&cfg, &r.state, &calm(), &Decisions::default());
        assert_eq!(r2.state, r.state);
    }

    #[test]
    fn day_zero_countdown_warns_before_the_end() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let mut s = calm();
        // Deficit 2e6 m3 per 91.25 days = 21,918 m3/day; reserve for 100 days.
        s.capital = crate::summary::CapitalSupply {
            requested_m3: 1.0e7,
            delivered_m3: 8.0e6,
            reserve_m3: 2.1918e6,
            water_shortage_m3: 2.0e6,
        };
        let r = run(&cfg, &st, &s, &Decisions::default());
        let days = r
            .events
            .iter()
            .find_map(|e| match e {
                Event::DayZeroCountdown { days } => Some(*days),
                _ => None,
            })
            .unwrap();
        assert!((days - 100.0).abs() < 0.1);
        assert_eq!(r.state.status, GameStatus::Running);
        assert!(r.why.country.iter().any(
            |c| matches!(&c.cause, groups::Cause::Event(l) if l == "Day Zero countdown")
                && c.points < 0.0
        ));
        // No deficit, no countdown.
        assert!(
            run(&cfg, &st, &calm(), &Decisions::default())
                .state
                .day_zero_days
                .is_none()
        );
    }

    #[test]
    fn epidemic_needs_consecutive_severe_seasons() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let mut s = calm();
        s.health.deaths = s.population * 30.0 / 1.0e5;
        let r = run(&cfg, &st, &s, &Decisions::default());
        assert_eq!(r.state.status, GameStatus::Running);
        assert!(r.events.iter().any(|e| matches!(e, Event::Outbreak { .. })));
        // A calm season in between resets the streak.
        st = run(&cfg, &r.state, &calm(), &Decisions::default()).state;
        assert_eq!(st.epidemic_streak, 0);
        let r1 = run(&cfg, &st, &s, &Decisions::default());
        let r2 = run(&cfg, &r1.state, &s, &Decisions::default());
        assert_eq!(r2.state.status, GameStatus::Lost(LoseReason::Epidemic));
    }

    /// Cholera: the epidemic is declared with an event, the loss condition follows the true
    /// deaths (and is reached only by real failure: imported cases alone never lose), and the
    /// public-health law and the neighbour's outbreak reach the simulation inputs.
    #[test]
    fn cholera_events_lose_condition_and_levers() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 4);
        // Imports alone: tiny numbers, no event, no loss, over a whole campaign's length.
        let mut s = calm();
        s.health.surveillance = true;
        let mut cur = st.clone();
        for _ in 0..296 {
            s.health.cholera_cases = s.population * 0.1 / 1.0e5;
            cur = run(&cfg, &cur, &s, &Decisions::default()).state;
            cur.next_election_season = u32::MAX;
        }
        assert_eq!(cur.status, GameStatus::Running);
        assert!(!cur.epidemic.declared);
        // A severe epidemic: 200 cases and 25 deaths per 100,000 for two seasons.
        let mut sick = calm();
        sick.health.surveillance = true;
        sick.health.cholera_cases = sick.population * 200.0 / 1.0e5;
        sick.health.cholera_deaths = sick.population * 25.0 / 1.0e5;
        sick.health.deaths = sick.health.cholera_deaths;
        let r1 = run(&cfg, &st, &sick, &Decisions::default());
        assert!(r1.events.iter().any(|e| matches!(
            e,
            Event::EpidemicStart { cases_per_100k: Some(c), .. } if (*c - 200.0).abs() < 1e-6
        )));
        // The generic outbreak event does not repeat the cholera deaths.
        assert!(
            !r1.events
                .iter()
                .any(|e| matches!(e, Event::Outbreak { .. }))
        );
        let r2 = run(&cfg, &r1.state, &sick, &Decisions::default());
        assert_eq!(r2.state.status, GameStatus::Lost(LoseReason::Epidemic));
        // It ends when the cases fall.
        let mut over = calm();
        over.health.surveillance = true;
        let r3 = run(&cfg, &r1.state, &over, &Decisions::default());
        assert!(
            r3.events
                .iter()
                .any(|e| matches!(e, Event::EpidemicEnd { seasons: 1, .. }))
        );
        assert!(!r3.state.epidemic.declared);
        // Without surveillance the first season passes unnoticed.
        sick.health.surveillance = false;
        let q1 = run(&cfg, &st, &sick, &Decisions::default());
        assert!(
            !q1.events
                .iter()
                .any(|e| matches!(e, Event::EpidemicStart { .. }))
        );
        let q2 = run(&cfg, &q1.state, &calm(), &Decisions::default());
        assert!(q2.events.iter().any(|e| matches!(
            e,
            Event::EpidemicStart { cases_per_100k: None, deaths_per_100k, .. } if (*deaths_per_100k - 25.0).abs() < 1e-6
        )));
    }

    #[test]
    fn public_health_law_and_imports_reach_the_simulation() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 2);
        st.political_capital = 100.0;
        assert_eq!(policy::sim_inputs(&cfg, &st).public_health_multiplier, 1.0);
        let d = Decisions {
            policies: vec![
                PolicyAction::Enact {
                    id: "public_health".into(),
                    level: 1.0,
                    choice: None,
                },
                PolicyAction::SetEnforcement {
                    id: "public_health".into(),
                    level: 1.0,
                },
            ],
            ..Default::default()
        };
        let mut r = run(&cfg, &st, &calm(), &d);
        for _ in 0..cfg.policy("public_health").unwrap().delay_seasons {
            r = run(&cfg, &r.state, &calm(), &Decisions::default());
        }
        let m = r.sim_inputs.public_health_multiplier;
        assert!(m < 0.5 && m > 0.0, "{m}");
        // Imports are an input of the next season.
        let mut st = CountryState::new(&cfg, 9);
        st.neighbours[0].outbreak_seasons = 3;
        let mut total = 0.0;
        for _ in 0..40 {
            st.neighbours[0].outbreak_seasons = 3;
            let r = run(&cfg, &st, &calm(), &Decisions::default());
            total += r.sim_inputs.cholera_imports;
        }
        assert!(total > 20.0, "{total}");
    }

    #[test]
    fn unrest_after_long_collapse_of_approval() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.next_election_season = u32::MAX;
        for g in &mut st.groups {
            g.approval = 1.0;
        }
        let mut s = calm();
        s.delivered_m3 = [0.0; 5];
        s.rural_delivered_m3 = 0.0;
        s.ecology_index = 0.0;
        s.health.relative_risk = 3.0;
        s.capital.reserve_m3 = 1.0e12;
        for _ in 0..cfg.rules.unrest.seasons {
            assert_eq!(st.status, GameStatus::Running);
            st = run(&cfg, &st, &s, &Decisions::default()).state;
        }
        assert_eq!(st.status, GameStatus::Lost(LoseReason::Unrest));
    }

    #[test]
    fn election_is_held_on_schedule_and_follows_approval() {
        let cfg = test_config();
        let interval = cfg.election_interval(1950) as u32 * SEASONS_PER_YEAR;
        let play = |approval: f64, seed: u64| {
            let mut st = CountryState::new(&cfg, seed);
            let mut elections = Vec::new();
            for _ in 0..interval {
                for g in &mut st.groups {
                    g.approval = approval;
                }
                let r = run(&cfg, &st, &calm(), &Decisions::default());
                for e in &r.events {
                    if let Event::Election {
                        won, probability, ..
                    } = e
                    {
                        elections.push((r.state.season, *won, *probability));
                    }
                }
                st = r.state;
                if st.status != GameStatus::Running {
                    break;
                }
            }
            (elections, st)
        };
        let (hi, st_hi) = play(85.0, 3);
        assert_eq!(hi.len(), 1);
        assert_eq!(hi[0].0, interval);
        assert!(hi[0].2 > 0.9);
        let _ = st_hi;
        let (lo, _) = play(10.0, 3);
        assert!(lo[0].2 < 0.1);
        // Over many seeds the win share tracks the probability for a middling approval.
        let wins = (0..200u64).filter(|s| play(45.0, *s).0[0].1).count();
        // (the 1950s of the historic GDP series grow faster than the reference, a little above 45)
        assert!((60..=150).contains(&wins), "wins {wins}");
        // Same seed, same result.
        assert_eq!(play(45.0, 9).0, play(45.0, 9).0);
    }

    /// A state one season before an election that is lost with the seed.
    fn before_a_defeat(cfg: &Config) -> CountryState {
        (0..50u64)
            .map(|seed| {
                let mut st = CountryState::new(cfg, seed);
                st.next_election_season = 1;
                for g in &mut st.groups {
                    g.approval = 30.0;
                }
                st
            })
            .find(|st| {
                let r = run(cfg, st, &calm(), &Decisions::default());
                r.state.in_opposition()
            })
            .expect("one of 50 elections is lost")
    }

    #[test]
    fn a_lost_election_leads_into_opposition_and_a_won_one_back() {
        let cfg = test_config();
        let st = before_a_defeat(&cfg);
        let mut cur = run(&cfg, &st, &calm(), &Decisions::default()).state;
        assert_eq!(cur.status, GameStatus::Running);
        assert_eq!(cur.opposition_since, Some(1));
        let term = cur.next_election_season;
        assert!(term > 1);
        // The same season without the election leaves more capital.
        let mut quiet = st.clone();
        quiet.next_election_season = u32::MAX;
        let quiet = run(&cfg, &quiet, &calm(), &Decisions::default()).state;
        assert!(cur.political_capital < quiet.political_capital);
        while cur.season < term {
            for g in &mut cur.groups {
                g.approval = 99.0;
            }
            assert!(cur.in_opposition());
            let r = run(&cfg, &cur, &calm(), &Decisions::default());
            cur = r.state;
            if cur.season == term {
                assert!(r.events.iter().any(|e| matches!(
                    e,
                    Event::Election {
                        won: true,
                        from_opposition: true,
                        ..
                    }
                )));
            }
        }
        assert!(!cur.in_opposition());
        // Automated measurement runs keep the office.
        let d = Decisions {
            keep_office: true,
            ..Decisions::default()
        };
        assert!(!run(&cfg, &st, &calm(), &d).state.in_opposition());
    }

    #[test]
    fn in_opposition_a_law_is_a_motion_and_the_administration_goes_on() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.next_election_season = u32::MAX;
        st.opposition_since = Some(0);
        st.political_capital = 100.0;
        let d = Decisions {
            policies: vec![
                PolicyAction::Enact {
                    id: "fertiliser_limit".into(),
                    level: 1.0,
                    choice: None,
                },
                PolicyAction::SetEnforcement {
                    id: "tariff".into(),
                    level: 0.3,
                },
            ],
            builds: vec![BuildOrder {
                project: "well".into(),
                units: 1.0,
                length_km: 0.0,
                site: String::new(),
            }],
            ..Decisions::default()
        };
        let (mut adopted, mut rejected) = (0, 0);
        for seed in 0..60 {
            st.rng = seed;
            let r = run(&cfg, &st, &calm(), &d);
            assert!(!r.events.iter().any(|e| matches!(e, Event::Rejected { .. })));
            assert_eq!(r.state.projects.len(), st.projects.len() + 1);
            assert_eq!(r.state.policy("tariff").unwrap().enforcement, 0.3);
            let passed = r
                .state
                .policy("fertiliser_limit")
                .unwrap()
                .pending
                .is_some();
            assert!(
                r.events
                    .iter()
                    .any(|e| matches!(e, Event::Motion { adopted, .. } if *adopted == passed))
            );
            if passed {
                adopted += 1;
            } else {
                rejected += 1;
            }
        }
        assert!(adopted > 0 && rejected > 0, "{adopted} of 60 adopted");
    }

    #[test]
    fn treaty_compliance_requires_monitoring_end_to_end() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.treaties.push(TreatyInstance {
            def: "min_flow".into(),
            neighbour: "switzerland".into(),
            signed_season: 0,
            expires_season: 1000,
            threshold: 0.8,
            neighbour_violating: false,
            neighbour_known: false,
        });
        let mut s = calm();
        s.borders = vec![BorderObs {
            neighbour: "switzerland".into(),
            flow_in_m3s: 30.0,
            natural_in_m3s: 100.0,
            flow_out_m3s: 100.0,
            natural_out_m3s: 100.0,
            pollution_in: 0.1,
            pollution_out: 0.1,
            joint_release_share: 0.5,
            flow_measured: false,
            quality_measured: false,
        }];
        let blind = run(&cfg, &st, &s, &Decisions::default());
        assert!(
            blind
                .compliance
                .iter()
                .any(|c| c.party == Party::Neighbour && c.status == ComplianceStatus::Unknown)
        );
        assert_eq!(blind.hidden_violations.len(), 1);
        assert!(
            !blind
                .events
                .iter()
                .any(|e| matches!(e, Event::ViolationByNeighbourSeen { .. }))
        );
        // Build a border station; once operating the violation shows.
        let d = Decisions {
            builds: vec![BuildOrder {
                project: "monitoring".into(),
                units: 1.0,
                length_km: 0.0,
                site: "switzerland".into(),
            }],
            ..Default::default()
        };
        let mut r = run(&cfg, &blind.state, &s, &d);
        for _ in 0..3 {
            if r.state
                .projects
                .iter()
                .all(|p| p.phase == ProjectPhase::Operating)
            {
                break;
            }
            r = run(&cfg, &r.state, &s, &Decisions::default());
        }
        let seen = run(&cfg, &r.state, &s, &Decisions::default());
        assert!(
            seen.events
                .iter()
                .any(|e| matches!(e, Event::ViolationByNeighbourSeen { .. }))
        );
        assert!(seen.hidden_violations.is_empty());
    }

    #[test]
    fn same_inputs_give_identical_results() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 77);
        let d = Decisions {
            diplomacy: vec![DiplomacyAction::Propose {
                neighbour: "hungary".into(),
                treaty: "min_flow".into(),
                side_payment_meur: 1.0,
            }],
            ..Default::default()
        };
        let a = run(&cfg, &st, &calm(), &d);
        let b = run(&cfg, &st, &calm(), &d);
        assert_eq!(a.state, b.state);
        assert_eq!(a.events, b.events);
        assert_eq!(a.why, b.why);
    }

    #[test]
    fn summit_pledge_and_evaluation() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.season = (1995 - 1950) * 4 - 1;
        st.next_election_season = u32::MAX;
        let r = run(&cfg, &st, &calm(), &Decisions::default());
        assert!(r.events.contains(&Event::Summit { year: 1995 }));
        assert!(r.state.summit_open);
        // Free riding costs reputation, pledging does not.
        let rep0 = r.state.reputation;
        let free = run(&cfg, &r.state, &calm(), &Decisions::default());
        assert!(free.state.reputation < rep0);
        let mut pledged = run(
            &cfg,
            &r.state,
            &calm(),
            &Decisions {
                pledge: Some(0.3),
                ..Default::default()
            },
        );
        assert!(pledged.state.pledge.is_some());
        // At the next summit, a fulfilled pledge raises reputation, an ignored one lowers it.
        let mut good = calm();
        good.emissions_index = 0.6;
        let mut bad = calm();
        bad.emissions_index = 1.0;
        pledged.state.season = (2000 - 1950) * 4 - 1;
        pledged.state.next_election_season = u32::MAX;
        let a = run(&cfg, &pledged.state, &good, &Decisions::default());
        let b = run(&cfg, &pledged.state, &bad, &Decisions::default());
        let delta = |r: &TurnResult| {
            r.events
                .iter()
                .find_map(|e| match e {
                    Event::PledgeEvaluated {
                        reputation_delta, ..
                    } => Some(*reputation_delta),
                    _ => None,
                })
                .unwrap()
        };
        assert!(delta(&a) > 0.0 && delta(&b) < 0.0);
        // A pledge with no summit open is rejected.
        let c = run(
            &cfg,
            &free.state,
            &calm(),
            &Decisions {
                pledge: Some(0.1),
                ..Default::default()
            },
        );
        assert!(
            c.events
                .iter()
                .any(|e| matches!(e, Event::Rejected { action, .. } if action == "pledge"))
        );
    }

    #[test]
    fn higher_tariff_lowers_demand_and_raises_revenue_over_time() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.political_capital = 100.0;
        let d = Decisions {
            policies: vec![PolicyAction::Enact {
                id: "tariff".into(),
                level: 2.0,
                choice: None,
            }],
            ..Default::default()
        };
        let mut r = run(&cfg, &st, &calm(), &d);
        let first_rev = r.budget.tariff_revenue;
        for _ in 0..12 {
            r = run(&cfg, &r.state, &calm(), &Decisions::default());
        }
        assert!(r.sim_inputs.tariff_ratio == 2.0);
        let hh = r.sim_inputs.demand_multiplier[Sector::Household as usize];
        assert!(hh < 0.85 && hh > 0.7, "{hh}");
        assert!(r.budget.tariff_revenue > 1.8 * first_rev);
    }

    /// A drought season cuts the household demand of the next season by the use restrictions
    /// (`links.rs`); the other sectors keep their multiplier.
    #[test]
    fn a_drought_brings_use_restrictions_for_the_next_season() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let mut s = calm();
        let h = Sector::Household as usize;
        let lost = 0.2 * s.requested_m3[h];
        s.delivered_m3[h] -= lost;
        s.reasons.push(crate::summary::ReasonVolume {
            sector: Sector::Household,
            kind: crate::summary::ReasonKind::SourceDry,
            shortage_m3: lost,
        });
        let calm_run = run(&cfg, &st, &calm(), &Decisions::default());
        let r = run(&cfg, &st, &s, &Decisions::default());
        let cut = cfg.rules.water_restrictions.as_ref().expect("rules").cut;
        let m = r.sim_inputs.demand_multiplier;
        let m0 = calm_run.sim_inputs.demand_multiplier;
        assert!(
            (m[h] / m0[h] - (1.0 - cut)).abs() < 1e-9,
            "{} {}",
            m[h],
            m0[h]
        );
        assert_eq!(m[Sector::Industry as usize], m0[Sector::Industry as usize]);
        assert!(r.events.iter().any(
            |e| matches!(e, Event::UseRestrictions { saving } if (saving - cut).abs() < 1e-9)
        ));
        assert!(
            !calm_run
                .events
                .iter()
                .any(|e| matches!(e, Event::UseRestrictions { .. }))
        );
    }

    #[test]
    fn long_run_keeps_invariants() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 123);
        let mut seed = 5u64;
        for i in 0..160 {
            let mut s = calm();
            let x = rng::next_f64(&mut seed);
            s.delivered_m3[Sector::Household as usize] = 1.0e8 * (1.0 - 0.3 * x);
            s.delivered_m3[Sector::Agriculture as usize] = 1.0e8 * (1.0 - 0.6 * x);
            s.health.deaths = s.population * x * 3.0 / 1.0e5;
            let mut d = Decisions::default();
            if i % 7 == 0 {
                d.policies.push(PolicyAction::Enact {
                    id: "tariff".into(),
                    level: 0.8 + 1.5 * x,
                    choice: None,
                });
            }
            if i % 11 == 0 {
                d.builds.push(BuildOrder {
                    project: "treatment_plant".into(),
                    units: 1.0,
                    length_km: 0.0,
                    site: String::new(),
                });
            }
            let r = run(&cfg, &st, &s, &d);
            st = r.state;
            for g in &st.groups {
                assert!((0.0..=100.0).contains(&g.approval));
            }
            assert!(st.debt_meur.is_finite() && st.gdp_meur_year > 0.0);
            assert!((0.0..=cfg.rules.capital.cap).contains(&st.political_capital));
            if st.status != GameStatus::Running {
                break;
            }
        }
        assert!(st.score.last_total.is_finite());
    }

    #[test]
    fn score_rises_in_calm_seasons() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let r = run(&cfg, &st, &calm(), &Decisions::default());
        assert!(r.score_delta > 0.0 && r.score_total == r.score_delta);
        let mut bad = calm();
        bad.health.safe_share = 0.0;
        bad.ecology_index = 0.0;
        assert!(run(&cfg, &st, &bad, &Decisions::default()).score_delta < r.score_delta);
    }
}
