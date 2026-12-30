//! The country state that persists from season to season. Plain data, cloneable, no engine types.

use crate::data::{Config, PerSector, PolicyDef, PolicyKind};

pub const SEASONS_PER_YEAR: u32 = 4;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroupState {
    pub id: String,
    /// Approval, 0 to 100.
    pub approval: f64,
    /// Current population share (normalised over the groups).
    pub share: f64,
}

/// A law change waiting to enter into force.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pending {
    pub level: f64,
    pub choice: Option<String>,
    pub seasons_left: u32,
}

/// State of one policy. `level` and `choice` are the law in force; the default level (or default
/// choice) means the policy is not in force.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PolicyState {
    pub id: String,
    pub level: f64,
    pub choice: Option<String>,
    pub pending: Option<Pending>,
    /// Enforcement effort, 0 to 1 (budget share).
    pub enforcement: f64,
}

impl PolicyState {
    pub fn new(def: &PolicyDef) -> PolicyState {
        PolicyState {
            id: def.id.clone(),
            level: def.default,
            choice: def.default_choice.clone(),
            pending: None,
            enforcement: 0.5,
        }
    }

    /// True when the law in force differs from the default.
    pub fn in_force(&self, def: &PolicyDef) -> bool {
        if def.kind == PolicyKind::Allocation {
            self.choice != def.default_choice
        } else {
            (self.level - def.default).abs() > 1e-12
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ProjectPhase {
    /// Seasons of construction left.
    Building {
        seasons_left: u32,
    },
    Operating,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProjectInstance {
    pub uid: u32,
    pub def: String,
    pub units: f64,
    pub length_km: f64,
    /// Neighbour id for border monitoring stations, empty otherwise.
    pub site: String,
    pub phase: ProjectPhase,
    pub age_seasons: u32,
    /// Technical condition, 0 to 1; capacity scales with it.
    pub condition: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NeighbourState {
    pub id: String,
    /// -100 to 100.
    pub relation: f64,
    /// 0 to 100.
    pub trust: f64,
    /// Consecutive seasons in which a detected player violation was recorded.
    pub player_violation_streak: u32,
    /// The neighbour secretly breaks its treaty obligations (true state, hidden from the player).
    pub cheating: bool,
    /// Seasons left of a cholera outbreak in the neighbour (0 = none); public news.
    pub outbreak_seasons: u32,
}

/// Cholera epidemic as the player knows it (`epidemic.rs`): what is declared, and the figures
/// the next season's tracking and the simulation need.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EpidemicState {
    /// An epidemic is declared (the player knows of it).
    pub declared: bool,
    /// Seasons since the declaration and the deaths seen since, per 100,000.
    pub seasons: u32,
    pub deaths_seen_per_100k: f64,
    /// Cholera deaths of the last season per 100,000: reported one season late when there is no
    /// surveillance.
    pub prev_deaths_per_100k: f64,
    /// Infected persons entering the country in the next season (drawn at the end of this
    /// turn), an input of the simulation.
    pub imports_next: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TreatyInstance {
    pub def: String,
    pub neighbour: String,
    pub signed_season: u32,
    pub expires_season: u32,
    pub threshold: f64,
    /// The neighbour broke the treaty in the last season (true state, not necessarily known).
    pub neighbour_violating: bool,
    /// The player could tell whether the neighbour kept the treaty in the last season
    /// (`diplomacy::check_treaties`).
    #[serde(default)]
    pub neighbour_known: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sanction {
    pub neighbour: String,
    /// True: the neighbour sanctions the player; false: the player sanctions the neighbour.
    pub on_player: bool,
    pub seasons_left: u32,
    /// Share of GDP lost per season (a cost to the player in either direction).
    pub gdp_hit: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pledge {
    pub cut: f64,
    pub emissions_at_pledge: f64,
    pub target_index: f64,
    pub season: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoseReason {
    DayZero,
    Epidemic,
    /// Runs that ended before 2026-12-16: a lost election now leads into opposition.
    Election,
    Unrest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GameStatus {
    Running,
    Lost(LoseReason),
    /// The run reached its end year (`modes.rs`).
    Completed,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScoreState {
    pub safe_person_years: f64,
    pub ecosystem_seasons: f64,
    pub last_total: f64,
}

/// Grants to municipal supply and sewer schemes (`mandatory::step_grants`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GrantState {
    /// Lead of the connection programme over the calendar, years: the connection shares of the
    /// historic series are those of `calendar year + lead` (negative: behind history).
    pub lead_years: f64,
    /// Payouts of the commitments made so far, million EUR, one per coming season (index 0 is
    /// paid in the next turn).
    pub schedule: Vec<f64>,
    /// Persons connected to the supply and to sewers at the last turn (0 before the first).
    pub supply_connected: f64,
    pub sewer_connected: f64,
    /// Capacity added by the municipal waterworks since the start, m3/day at country scale: the
    /// investment that the grants refer to and the capacity whose operation the fund pays.
    pub works_added_total_m3d: f64,
}

impl GrantState {
    /// Commitments still to be paid, million EUR.
    pub fn outstanding_meur(&self) -> f64 {
        self.schedule.iter().sum()
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CountryState {
    /// Seasons since the campaign start; the next season to simulate.
    pub season: u32,
    pub start_year: i32,
    pub rng: u64,
    pub population: f64,
    pub served_share: f64,
    pub gdp_meur_year: f64,
    pub potential_gdp_meur_year: f64,
    /// Net debt, million EUR (negative = reserves).
    pub debt_meur: f64,
    pub groups: Vec<GroupState>,
    pub political_capital: f64,
    /// Credibility 0 to 100 (repeals lower it).
    pub credibility: f64,
    /// Standing in climate diplomacy, 0 to 100.
    pub reputation: f64,
    pub policies: Vec<PolicyState>,
    pub projects: Vec<ProjectInstance>,
    pub next_uid: u32,
    pub maintenance_level: f64,
    /// Current demand multiplier by sector (lagged response to price and codes).
    pub demand_mult: PerSector,
    pub neighbours: Vec<NeighbourState>,
    pub treaties: Vec<TreatyInstance>,
    pub sanctions: Vec<Sanction>,
    pub pledge: Option<Pledge>,
    pub summit_open: bool,
    pub next_election_season: u32,
    /// Season of the lost election while the player is in opposition (`opposition.rs`).
    #[serde(default)]
    pub opposition_since: Option<u32>,
    /// Seats, government, programme and promises (`politics`; off in saves made before 2026-12-16).
    #[serde(default)]
    pub politics: crate::politics::Politics,
    pub day_zero_days: Option<f64>,
    pub epidemic_streak: u32,
    pub epidemic: EpidemicState,
    pub unrest_streak: u32,
    pub research_total_meur: f64,
    pub score: ScoreState,
    pub status: GameStatus,
    /// Historic world events that have happened (`world_events.rs`).
    pub world_events: Vec<crate::world_events::Fired>,
    /// Grants to municipalities: programme lead and commitments.
    pub grants: GrantState,
    /// Energy system: the renewables programme and the last four seasons' mix (`energy.rs`).
    pub energy: crate::energy::EnergyState,
    /// Food system: the harvest years played and the price carry (`food.rs`).
    pub food: crate::food::FoodState,
    /// Links to the simulation: savings of use restrictions, capital lost to floods, scars of
    /// chronic shortages (`links.rs`).
    #[serde(default)]
    pub links: crate::links::LinksState,
    /// Economic links: population/labour and public water-capital factors on potential output
    /// (`economy.rs`).
    #[serde(default)]
    pub economy: crate::economy::EconomyState,
    /// The economic model with products, states and firms (`economy2`); absent, also from the save, when the game does not run it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy2: Option<Box<crate::economy2::State>>,
    /// The share market (`market`) and the simulated news (`news`); absent, also from the save, when the game does not run them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market: Option<Box<crate::market::State>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news: Option<Box<crate::news::State>>,
    /// The voter model (`voters`), a shadow; absent, also from the save, when the game does not run it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voters: Option<Box<crate::voters::State>>,
    /// The elections of the game by the voter model (`voters::coupling`); absent, also from the save, when one draw decides them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elections: Option<Box<crate::voters::coupling::State>>,
}

impl CountryState {
    /// Year (calendar) of the next season to simulate.
    pub fn year(&self) -> i32 {
        self.start_year + (self.season / SEASONS_PER_YEAR) as i32
    }

    /// Season of the year, 0 to 3, of the next season to simulate (the adapter fixes which
    /// calendar season index 0 stands for, matching the simulation's calendar).
    pub fn season_of_year(&self) -> u32 {
        self.season % SEASONS_PER_YEAR
    }

    /// Whether the player lost the last election: laws only by motions to the government.
    pub fn in_opposition(&self) -> bool {
        self.opposition_since.is_some()
    }

    pub fn policy(&self, id: &str) -> Option<&PolicyState> {
        self.policies.iter().find(|p| p.id == id)
    }

    pub fn group(&self, id: &str) -> Option<&GroupState> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Mean approval weighted by share times influence.
    pub fn mean_approval(&self, cfg: &Config) -> f64 {
        crate::groups::mean_approval(cfg, &self.groups)
    }

    /// Initial state of a campaign.
    pub fn new(cfg: &Config, seed: u64) -> CountryState {
        let c = &cfg.country;
        let shares = cfg.group_shares(f64::from(c.country.start_year));
        let groups = cfg
            .groups
            .iter()
            .map(|g| GroupState {
                id: g.id.clone(),
                approval: g.baseline,
                share: shares
                    .iter()
                    .find(|(id, _)| *id == g.id)
                    .map_or(0.0, |(_, s)| *s),
            })
            .collect();
        // A historic series gives the level of the season before the first (so that the first
        // season grows like the others); else the country's value.
        let start_gdp = cfg.gdp.as_ref().map_or(c.country.gdp_meur_year, |g| {
            g.at(f64::from(c.country.start_year) - 0.125)
        });
        let mut s = CountryState {
            season: 0,
            start_year: c.country.start_year,
            rng: seed,
            population: c.country.population,
            served_share: 1.0,
            gdp_meur_year: start_gdp,
            potential_gdp_meur_year: start_gdp,
            debt_meur: c.country.debt_meur,
            groups,
            political_capital: cfg.rules.capital.start,
            credibility: cfg.rules.capital.credibility_start,
            reputation: cfg.rules.summit.reputation_start,
            policies: cfg.policies.iter().map(PolicyState::new).collect(),
            projects: Vec::new(),
            next_uid: 1,
            maintenance_level: 0.5,
            demand_mult: [1.0; 5],
            neighbours: c
                .neighbour
                .iter()
                .map(|n| NeighbourState {
                    id: n.id.clone(),
                    relation: n.relation,
                    trust: n.trust,
                    player_violation_streak: 0,
                    cheating: false,
                    outbreak_seasons: 0,
                })
                .collect(),
            treaties: Vec::new(),
            sanctions: Vec::new(),
            pledge: None,
            summit_open: false,
            next_election_season: 0,
            opposition_since: None,
            politics: crate::politics::Politics::default(),
            day_zero_days: None,
            epidemic_streak: 0,
            epidemic: EpidemicState::default(),
            unrest_streak: 0,
            research_total_meur: 0.0,
            score: ScoreState::default(),
            status: GameStatus::Running,
            world_events: Vec::new(),
            grants: GrantState::default(),
            energy: crate::energy::EnergyState::new(),
            food: crate::food::FoodState::start(cfg, seed),
            links: crate::links::LinksState::default(),
            economy: crate::economy::EconomyState::default(),
            economy2: None,
            market: None,
            news: None,
            voters: None,
            elections: None,
        };
        s.next_election_season =
            (cfg.election_interval(c.country.start_year) as u32) * SEASONS_PER_YEAR;
        for ip in &c.initial_project {
            crate::projects::add_initial(cfg, &mut s, ip);
        }
        s
    }
}
