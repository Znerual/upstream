//! Data tables of the society module and their loading from TOML.
//!
//! Defaults for all countries are in `regions/common/` (`groups.toml`, `policies.toml`,
//! `projects.toml`, `treaties.toml`, `rules.toml`); country values are in
//! `regions/<region>/society.toml`. Every table row or section has a `status` (verified,
//! derived or estimated) and a `source`; [`Config::validate`] rejects entries without them.
//! Money is in million EUR at constant prices, population in persons, time in seasons.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use upstream_sim::water_use::allocate::Sector;

/// Verification status of a data entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Verified,
    Derived,
    Estimated,
}

/// Quantity per water-use sector, indexed by `Sector as usize` (default priority order).
pub type PerSector = [f64; 5];

/// Parse a sector name of the data files.
pub fn parse_sector(name: &str) -> Option<Sector> {
    Some(match name {
        "household" => Sector::Household,
        "livestock" => Sector::Livestock,
        "industry" => Sector::Industry,
        "energy" => Sector::Energy,
        "agriculture" => Sector::Agriculture,
        _ => return None,
    })
}

/// What an interest group reacts to; each driver has a unit value, see `groups.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Driver {
    ShortageHousehold,
    ShortageRural,
    ShortageFarm,
    ShortageIndustry,
    Health,
    Ecology,
    Prosperity,
    Debt,
    Condition,
    /// Electricity price index above 1 (`energy.rs`).
    EnergyPrice,
    /// Share of hydropower-affected river days in poor state (residual flow, peaking).
    RiverStress,
    /// Share of the hydropower generation the residual-flow and peaking laws cost.
    HydroLoss,
    /// Net electricity imports over consumption.
    ImportShare,
    /// Consumer food price index above 1 (`food.rs`).
    FoodPrice,
    /// Farm income index minus 1 (`food.rs`).
    FarmIncome,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverWeight {
    pub driver: Driver,
    /// Target approval points per unit value of the driver.
    pub weight: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupDef {
    pub id: String,
    pub name: String,
    /// Target approval with no driver and no policy stance, 0 to 100.
    pub baseline: f64,
    /// Share of the gap to the target closed per season, 0 to 1.
    pub inertia: f64,
    /// Weight of the group in elections and in the mean approval, on top of its size.
    pub influence: f64,
    pub drivers: Vec<DriverWeight>,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stance {
    pub group: String,
    /// Target approval points at the maximum level (or when the choice is chosen).
    pub weight: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyKind {
    Tariff,
    Allocation,
    EnvFlow,
    PumpingQuota,
    FertiliserLimit,
    BuildingCode,
    RoadSaltLimit,
    Tax,
    /// Carbon price on fossil fuels: the level is the price in EUR per t CO2; it switches the
    /// thermal fuels, moves thermal generation to imports and cuts the emissions of the rest of
    /// the economy (`energy.rs`).
    CarbonPrice,
    /// Residual flow at hydropower diversions: level 0 (none) to 1 (strict), blending the rule
    /// of `[residual_flow]` of `regions/common/hydropower.toml` (`policy::SimInputs::hydro`).
    ResidualFlow,
    /// Hydropeaking limit below storage plants: level 0 (none) to 1 (the good-status ratio).
    PeakingLimit,
    /// Wind and solar expansion programme: level 0 to 1 of `renewables_gwh_per_year`.
    Renewables,
    /// Public-health law (boil-water notices, hygiene promotion, emergency chlorination
    /// orders): strictness `q` multiplies the exposure to waterborne pathogens by
    /// `1 - effect_scale q` (see `policy::SimInputs::public_health_multiplier`).
    PublicHealth,
    /// Grants to municipal supply and sewer schemes: the level is the change of the grant rate
    /// (share of the eligible investment the fund pays) against the statutory rate of the
    /// country; a higher rate speeds up connection to the public supply and sewers
    /// (`mandatory.rs`).
    Grants,
    /// Soil-protection rules for field traffic (axle loads, tyre pressure, no traffic on wet
    /// soil): strictness `q` multiplies the compaction of the fields by `1 - effect_scale q` (see
    /// `policy::SimInputs::compaction_multiplier`).
    SoilProtection,
    /// Ban on new and renewed field drainage: strictness `q` multiplies the target drained share of
    /// the farmland by `1 - effect_scale q` (see `policy::SimInputs::drainage_multiplier`); the
    /// drains in place fail over their service life.
    DrainageBan,
    /// Crop choice programme: level 0 to 1 of the share of the maize area sown with oil and
    /// protein crops (`food.rs`, `[levers]` of `food.toml`; the field model follows).
    CropChoice,
    /// Irrigation programme: level 0 to 1 of the expansion of the irrigated area (`food.rs`;
    /// the field model and the irrigation demand follow).
    IrrigationProgramme,
    /// Limits on irrigation by the groundwater level, in every unit (`upstream_sim::water_use::level_rule`):
    /// the level is the share of the farms that have to keep them.
    WellLevelRule,
    /// Domestic sourcing of food: level 0 to 1 of the cut of the trade flows (`food.rs`).
    FoodSourcing,
    /// Strategic food reserve: level 0 to 1 of the buffer of consumer price spikes (`food.rs`).
    FoodReserve,
    /// Building ban in flood zones: the level is the return period of the zone, years (0 = no
    /// ban); new building of the growth stays out of that zone (`zoning.rs`, the game's
    /// `actions/zoning.rs`).
    FloodZoneBan,
    /// Groundwater protection zones around the public intakes: strictness `q` caps the
    /// nitrogen surplus of the farmland that recharges them (`zoning.rs`).
    GroundwaterProtection,
    /// Settlement boundaries: strictness `q` steers the share `q` of the new building land to
    /// the units with settlement, outside flood and protection zones (`land_take.rs`).
    SettlementBoundaries,
    /// Cap on the land take with retention areas kept free: strictness `q` caps the land take
    /// at `effect_scale (1 - q)` ha a day and cheapens floodplain works (`land_take.rs`).
    LandTakeCap,
    /// Flat-rate ticket for all public transport of the country: the level is its price, EUR a year in prices of 2020, and the default means
    /// no ticket (`economy2/passengers/tickets.rs`). Offered only with `tickets.enabled` of `passengers.toml`.
    NationalTicket,
    /// The same for the public transport of one state (`PolicyDef::state`; `economy2/passengers/state_tickets.rs`). The laws are in the region's
    /// `state_tickets.toml` and offered only with `state_tickets.enabled` of `passengers.toml`.
    StateTicket,
}

impl PolicyKind {
    /// A flat-rate ticket for public transport: the federation or a state runs and pays it, not the water administration.
    pub fn is_ticket(self) -> bool {
        matches!(self, Self::NationalTicket | Self::StateTicket)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceDef {
    pub id: String,
    pub name: String,
    /// `proportional`, `priority` or `seniority`.
    pub model: String,
    /// Sector names in decreasing priority (for `priority`).
    pub priority: Vec<String>,
    pub supporters: Vec<Stance>,
    pub opponents: Vec<Stance>,
    /// One sentence for the player: what the choice means in a shortage.
    #[serde(default)]
    pub explain: String,
}

/// Number format of a policy level for the player (`[policy.display]`, see
/// [`crate::policy_text`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelFormat {
    /// The level in percent: `100 level` %.
    Percent,
    /// The cut at full compliance in percent: `100 effect_scale level` %.
    EffectPercent,
    /// The level times the country's reference tariff (`tariff_ref_eur_m3`), EUR per m3.
    TariffEur,
    /// The level as a price, EUR per t CO2.
    EurPerTonne,
    /// The level as a price, EUR a year.
    EurPerYear,
    /// The level as a share of GDP in percent; `{money}` is the levy in million EUR per year
    /// at the current GDP.
    GdpShare,
    /// The level as a return period in years, a bare number (the text names the unit: "the
    /// {value}-year flood").
    ReturnYears,
    /// A cap in hectares a day that falls with the level: `effect_scale (1 - level)` ha.
    HaPerDayCap,
}

/// A named step of a policy level: the name applies from `from` up to the next step.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelStep {
    pub from: f64,
    pub name: String,
}

/// Player-facing texts of a policy (`[policy.display]`). The developer `unit` of the policy
/// stays the reference for the simulation; these texts only describe it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyDisplay {
    /// One or two sentences: what the law does and whom it touches.
    pub explain: String,
    /// Number format of the level (numeric policies only).
    #[serde(default)]
    pub format: Option<LevelFormat>,
    /// Decimals of the formatted number.
    #[serde(default)]
    pub decimals: u32,
    /// Text of a level; `{value}` is the formatted number with its unit, `{money}` the money
    /// of a `gdp_share` level.
    #[serde(default)]
    pub text: String,
    /// Text at the default level (the law not in force); placeholders as in `text`.
    #[serde(default)]
    pub off: Option<String>,
    /// Names of level ranges in increasing `from`; the name is put before the text.
    #[serde(default)]
    pub steps: Vec<LevelStep>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyDef {
    pub id: String,
    pub name: String,
    pub kind: PolicyKind,
    /// Code of the state that the law belongs to; none for a law of the country.
    #[serde(default)]
    pub state: Option<u32>,
    /// Developer description of the level (model units); the player sees `display`.
    pub unit: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub default: f64,
    #[serde(default)]
    pub default_choice: Option<String>,
    #[serde(default)]
    pub choices: Vec<ChoiceDef>,
    pub capital_cost: f64,
    pub money_cost_meur: f64,
    pub enforcement_cost_meur: f64,
    pub delay_seasons: u32,
    pub compliance_floor: f64,
    pub effect_scale: f64,
    #[serde(default)]
    pub supporters: Vec<Stance>,
    #[serde(default)]
    pub opponents: Vec<Stance>,
    /// Whether the law in force moves the approval of these groups. Without it they only take sides when the law is made: for a law whose
    /// cost no budget of the game pays.
    #[serde(default = "yes")]
    pub approval: bool,
    pub display: PolicyDisplay,
    pub status: Status,
    pub source: String,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectKind {
    Reservoir,
    Well,
    TreatmentPlant,
    WastewaterPlant,
    Pipeline,
    Monitoring,
    Desalination,
    /// Levees, dykes and walls of one unit: raise the return period the settlements of the
    /// unit are protected against (`mandatory::flood_damage`); capacity is protected persons.
    FloodProtection,
    /// Works on the land and in the towns whose effect the game applies to the basin
    /// (floodplains, polders, storm water, soil care); no capacity total.
    Landscape,
    /// A new or upgraded hydropower plant on a unit; capacity in MW (`docs/modules/hydropower.md`).
    Hydropower,
    /// Pumped storage (an energy store, no change of the river); capacity in MW.
    PumpedStorage,
    /// A wind or solar park on a unit; capacity in MW (hourly electricity balance only). Its
    /// generation follows the weather of the unit, so the adapter adds it up, not a total here.
    PowerPark,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDef {
    pub id: String,
    pub name: String,
    pub kind: ProjectKind,
    pub capacity_unit: String,
    pub unit_size: f64,
    pub capex_central_eur: f64,
    pub capex_low: f64,
    pub capex_high: f64,
    pub capex_meur_per_unit: f64,
    pub per_100km: bool,
    pub build_seasons: u32,
    pub opex_frac_year: f64,
    pub upkeep_frac_year: f64,
    pub lifetime_years: u32,
    pub decay_per_season: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreatyKind {
    MinBorderFlow,
    DataSharing,
    JointDam,
    PollutionLimit,
    /// Health checks at the border: the threshold is the share of imported cholera cases the
    /// checks catch (`epidemic::screening`).
    HealthChecks,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreatyDef {
    pub id: String,
    pub name: String,
    /// What the treaty binds and gives, for the player.
    pub explain: String,
    pub kind: TreatyKind,
    pub threshold: f64,
    pub tolerance: f64,
    pub duration_seasons: u32,
    pub obligor_cost: f64,
    pub beneficiary_gain: f64,
    pub trust_gain: f64,
    pub status: Status,
    pub source: String,
}

// ---- rules.toml ----

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElasticityRules {
    pub household: f64,
    pub industry: f64,
    pub agriculture: f64,
    pub energy: f64,
    pub livestock: f64,
    pub min: f64,
    pub max: f64,
    pub adjustment: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalRules {
    pub base_gain: f64,
    pub neutral_approval: f64,
    pub span: f64,
    pub max_factor: f64,
    pub cap: f64,
    pub start: f64,
    pub credibility_start: f64,
    pub credibility_recovery: f64,
    pub repeal_capital_factor: f64,
    pub repeal_credibility_penalty: f64,
    pub surcharge_scale: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalRules {
    pub low_threshold: f64,
    pub delay_slope: f64,
    pub enforcement_slope: f64,
    pub protest_threshold: f64,
    pub protest_min_share: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectionRules {
    pub centre: f64,
    pub spread: f64,
    pub status: Status,
    pub source: String,
}

/// After a lost election (`opposition.rs`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OppositionRules {
    /// Share of the political capital that is left after the defeat.
    pub capital_kept: f64,
    /// Factor on the gain of political capital per season.
    pub capital_gain_factor: f64,
    /// Cost of a motion as a share of the cost of passing the law in government.
    pub motion_capital_factor: f64,
    /// Adoption chance = max_probability * logistic((approval + support_weight * support - centre) / spread).
    pub max_probability: f64,
    pub support_weight: f64,
    pub centre: f64,
    pub spread: f64,
    /// Share of the change asked for that an adopted motion brings.
    pub compromise_share: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyRules {
    pub trend_growth_annual: f64,
    pub gap_smoothing: f64,
    pub sensitivity_household: f64,
    pub sensitivity_livestock: f64,
    pub sensitivity_industry: f64,
    pub sensitivity_energy: f64,
    pub sensitivity_agriculture: f64,
    /// Population growth the GDP trend embeds; the population link compares the game's people
    /// against it after the observed and forecast GDP years.
    pub reference_population_growth_annual: f64,
    /// Output elasticity of population (labour proxy) on potential GDP.
    pub population_elasticity: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetRules {
    pub interest_rate_annual: f64,
    pub debt_limit_years_revenue: f64,
    pub reference_population: f64,
    pub status: Status,
    pub source: String,
}

/// Public water infrastructure as a factor of production (`economy.rs`, `[water_capital]`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterCapitalRules {
    /// Replacement value of the water supply stock per connected person at the start, EUR.
    pub initial_eur_per_person: f64,
    /// Depreciation of the public water capital stock per year, share.
    pub depreciation_annual: f64,
    /// Output elasticity of public water capital on potential GDP.
    pub elasticity: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthRules {
    pub outbreak_deaths_per_100k: f64,
    pub epidemic_deaths_per_100k: f64,
    pub epidemic_seasons: u32,
    pub status: Status,
    pub source: String,
}

/// Cholera scenario of the game (docs/modules/quality.md, "Severe epidemics"): introduction,
/// declaration of an epidemic and what the player knows. The transmission model itself is in
/// `regions/common/quality.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CholeraRules {
    /// Expected infected persons arriving per season from the rest of the world at the
    /// campaign start, and its growth per year (travel).
    pub import_per_season: f64,
    pub import_growth_per_year: f64,
    /// Chance per season and unit of `NeighbourDef::health_risk` that a neighbour has an
    /// outbreak, its length in seasons and the expected infected persons it sends per season.
    pub neighbour_outbreak_prob: f64,
    pub neighbour_outbreak_seasons: u32,
    pub neighbour_import_persons: f64,
    /// An epidemic is declared at this many cases per 100,000 and season (with health
    /// surveillance) and ends below `end_cases_per_100k`.
    pub epidemic_cases_per_100k: f64,
    pub end_cases_per_100k: f64,
    /// Without surveillance only deaths are seen, one season late: declared at this many deaths
    /// per 100,000 and season, over below a tenth of it.
    pub notice_deaths_per_100k: f64,
    /// Healthcare level (0..1) without and with the oral-rehydration node.
    pub care_base: f64,
    pub care_rehydration: f64,
    /// Knowledge unlock strings that give surveillance and rehydration care.
    pub surveillance_feature: String,
    pub rehydration_feature: String,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayZeroRules {
    pub warn_days: f64,
    /// Share of the capital's demand that must go unserved for lack of water before the
    /// countdown runs: a city short of a few percent is not running out.
    pub warn_shortage: f64,
    pub shortage_threshold: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnrestRules {
    pub approval_below: f64,
    pub seasons: u32,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiplomacyRules {
    pub trust_rest: f64,
    pub trust_decay: f64,
    pub relation_drift: f64,
    pub response_noise: f64,
    pub w_relation: f64,
    pub w_trust: f64,
    pub side_payment_scale: f64,
    pub w_reputation: f64,
    pub complaint_upheld_trust: f64,
    pub complaint_false_relation: f64,
    pub sanction_relation: f64,
    pub sanction_trust: f64,
    pub sanction_gdp_factor: f64,
    pub violation_trust: f64,
    pub violation_relation: f64,
    pub status: Status,
    pub source: String,
}

/// What the treaties about the rivers of the border measure and do (`[border]` of `rules.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorderRules {
    /// Concentrations at the border that count as pollution index 1, mg N/L and mg P/L.
    pub nitrate_limit_mg_n_l: f64,
    pub phosphorus_limit_mg_l: f64,
    /// Factor on the nitrogen surplus of a neighbour's fields while it keeps a pollution limit.
    pub agreed_surplus_factor: f64,
    /// Factor on the width of the flow outlook when the neighbours upstream share part of their
    /// data, and when they share all of it.
    pub outlook_partial: f64,
    pub outlook_full: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummitRules {
    pub first_year: i32,
    pub interval_years: i32,
    pub reputation_gain: f64,
    pub reputation_free_rider: f64,
    pub reputation_start: f64,
    /// Cut of the emissions within one interval that counts as fully ambitious (0 to 1).
    pub full_cut: f64,
    /// Standing lost when a fully ambitious pledge is missed entirely.
    pub shortfall_loss: f64,
    pub status: Status,
    pub source: String,
}

/// Running cost of the public supply network (`mandatory::network_opex`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkRules {
    /// Mains length per person connected to the public supply, m.
    pub mains_m_per_person: f64,
    /// Operation and maintenance of the mains, EUR per km and year.
    pub eur_per_km_year: f64,
    /// Operation per m3 delivered through the network (energy, chemicals, metering), EUR.
    pub eur_per_m3: f64,
    /// Operation of the municipal waterworks (staff, maintenance of wells, spring catchments and
    /// intakes), EUR per m3/day of the capacity added since the start and year.
    pub works_eur_per_m3d_year: f64,
    /// Price of the treatment of river and reservoir water, EUR per USD of the treatment trains (0: not charged).
    #[serde(default)]
    pub surface_treatment_eur_per_usd: f64,
    pub status: Status,
    pub source: String,
}

/// Grants to municipal supply and sewer schemes (`mandatory::step_grants`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantRules {
    /// Investment per newly connected person, EUR: public water supply and public sewer
    /// (with its share of treatment plants).
    pub supply_eur_per_person: f64,
    pub sewer_eur_per_person: f64,
    /// Renewal of the existing networks per year, share of their value (eligible investment).
    pub renewal_share_year: f64,
    /// Investment per m3/day of capacity that the municipal waterworks add (wells, spring
    /// catchments, river intakes and their treatment), EUR: eligible like the connections.
    pub works_eur_per_m3d: f64,
    /// A commitment is paid out in equal parts over this many years.
    pub payout_years: f64,
    /// Pace of the connection programme: `1 + pace_per_rate * (rate - statutory rate)`,
    /// clamped to `pace_min..pace_max` (years of the historic connection series per year).
    pub pace_per_rate: f64,
    pub pace_min: f64,
    pub pace_max: f64,
    pub status: Status,
    pub source: String,
}

/// Water administration and the hydrographic service (`mandatory::administration`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdministrationRules {
    /// Water-rights authorities, planning and supervision, EUR per inhabitant and year.
    pub eur_per_person_year: f64,
    /// Staff of every law in force (permits, registers, appeals), million EUR per year at the
    /// reference population (`budget.reference_population`).
    pub per_law_meur_year: f64,
    /// Staffing, maintenance and data processing of one station of a type, EUR per year.
    pub station_eur_year: BTreeMap<String, f64>,
    /// For station types not in the table.
    pub default_station_eur_year: f64,
    pub status: Status,
    pub source: String,
}

/// Staff and operation of the owned research capabilities (`mandatory::research_staff`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchStaffRules {
    /// Million EUR per year of a node by tier (index = tier), for nodes not listed.
    pub tier_meur_year: Vec<f64>,
    /// Million EUR per year of named nodes.
    pub node_meur_year: BTreeMap<String, f64>,
    pub status: Status,
    pub source: String,
}

/// An owned knowledge node that detects outbreaks earlier.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectionFactor {
    pub node: String,
    /// Factor on the response cost (below 1: earlier, smaller response).
    pub factor: f64,
}

/// Outbreak response paid by the water fund (`mandatory::outbreak_response`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutbreakRules {
    /// EUR per diarrhoea case above the baseline risk (sampling, boil-water notices,
    /// emergency chlorination, flushing).
    pub eur_per_excess_case: f64,
    /// EUR per cholera case (tanker supply, well closures, disinfection, tracing the source).
    pub eur_per_cholera_case: f64,
    pub detection: Vec<DetectionFactor>,
    pub status: Status,
    pub source: String,
}

/// Flood damage and repair (`mandatory::flood_damage`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloodRules {
    /// Water depth over the protection at a peak of `e` times the protection discharge:
    /// `depth_scale_m * (e^depth_exponent - 1)` (Manning, wide channel: depth ~ Q^0.6).
    pub depth_scale_m: f64,
    pub depth_exponent: f64,
    /// Damage factor (0..1) by water depth (m), increasing depths.
    pub depth_damage: Vec<[f64; 2]>,
    /// Share of the people in the flood zone of a return period: (years, share), increasing
    /// years; log-linear in the years between points, constant beyond the last.
    pub exposure: Vec<[f64; 2]>,
    /// Damage at factor 1 per person in the flooded zone (buildings, contents, businesses,
    /// infrastructure), EUR.
    pub value_eur_per_person: f64,
    /// Share of the damage the water fund repairs (the rest: disaster fund, insurance, owners).
    pub fund_share: f64,
    /// Share of the country a flood in a catchment package stands for (`flood_scale`).
    pub regional_share: f64,
    /// Return period of a finished flood-protection project, years.
    pub design_return_years: f64,
    /// Return period below which the flood maps flood nothing (bankfull), years; between it and
    /// the first map the footprint grows linearly in the log of the years (`flood_maps.rs`).
    pub map_onset_years: f64,
    /// Whether the flood maps value the damage of the units they cover (`true`) or only give the
    /// flood-zone people and areas of the levee quote, the analysis and the views, the damage
    /// staying with the power law (`false`; `docs/modules/flood-maps.md`, decision rule).
    pub map_damage: bool,
    /// Largest return period a message names; rarer floods are "beyond the record" (the record
    /// of the flood statistics supports estimates up to a few times its length).
    pub max_shown_return_years: f64,
    /// Approval target points per percent of annual GDP of damage (all groups), and the cap.
    pub approval_points_per_gdp_percent: f64,
    pub approval_cap: f64,
    /// Output lost in the season per unit of damage relative to annual GDP.
    pub output_loss_per_damage: f64,
    pub status: Status,
    pub source: String,
}

/// Emergency supply and repairs in droughts (`mandatory::drought_response`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DroughtRules {
    /// Share of the unserved household water brought by tankers (drinking and cooking).
    pub tanker_share: f64,
    pub tanker_eur_m3: f64,
    /// Emergency wells, deepened wells and intake repairs per m3 of public supply lost to dry
    /// or failing sources, EUR.
    pub works_eur_m3: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreRules {
    pub safe_water_per_million_person_years: f64,
    pub ecosystem_per_season: f64,
    pub debt_penalty_per_gdp: f64,
    pub standing_per_point: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub elasticity: ElasticityRules,
    pub capital: CapitalRules,
    pub approval: ApprovalRules,
    pub election: ElectionRules,
    pub opposition: OppositionRules,
    pub economy: EconomyRules,
    pub water_capital: WaterCapitalRules,
    pub budget: BudgetRules,
    pub health: HealthRules,
    pub cholera: CholeraRules,
    pub day_zero: DayZeroRules,
    pub unrest: UnrestRules,
    pub diplomacy: DiplomacyRules,
    pub border: BorderRules,
    pub summit: SummitRules,
    pub score: ScoreRules,
    pub network: NetworkRules,
    pub grants: GrantRules,
    pub administration: AdministrationRules,
    pub research_staff: ResearchStaffRules,
    pub outbreak_response: OutbreakRules,
    pub flood: FloodRules,
    pub drought_response: DroughtRules,
    /// Links to the simulation (`links.rs`); a missing section switches its link off.
    #[serde(default)]
    pub water_weather: Option<crate::links::WaterWeatherRules>,
    #[serde(default)]
    pub water_restrictions: Option<crate::links::WaterRestrictionRules>,
    #[serde(default)]
    pub capital_loss: Option<crate::links::CapitalLossRules>,
}

// ---- society.toml ----

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryBase {
    pub name: String,
    pub start_year: i32,
    pub population: f64,
    pub gdp_meur_year: f64,
    pub debt_meur: f64,
    /// Land area of the country, km2 (scales the station network of a catchment package).
    pub area_km2: f64,
    /// Return period the settlements are protected against without the player's projects,
    /// years.
    pub flood_protection_years: f64,
    pub tariff_ref_eur_m3: f64,
    pub corruption: f64,
    /// Year from which a national disaster fund outside the water fund (Austria: the
    /// Katastrophenfonds) pays the repair of flood and natural-hazard damage that the water fund
    /// books (`economy::BudgetReport::disaster_fund`); `None`: the water fund pays it alone.
    #[serde(default)]
    pub disaster_fund_year: Option<i32>,
    pub capital_city: String,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectionInterval {
    pub from_year: i32,
    pub interval_years: i32,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct YearValue {
    pub year: i32,
    pub value: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupSize {
    pub id: String,
    pub points: Vec<YearValue>,
    pub status: Status,
    pub source: String,
}

fn all_of_it() -> f64 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectorShare {
    pub sector: String,
    pub gdp_share: f64,
    /// Part of the output of the sector that depends on the water it asks for, share: of farming only the irrigated part,
    /// because its water is irrigation. 1 where the table gives none.
    #[serde(default = "all_of_it")]
    pub water_share: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dependency {
    Upstream,
    Downstream,
    Shared,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeighbourDef {
    pub id: String,
    pub name: String,
    pub dependency: Dependency,
    pub rivers: Vec<String>,
    /// Initial relation, -100 to 100.
    pub relation: f64,
    /// Initial trust, 0 to 100.
    pub trust: f64,
    pub trade_share_gdp: f64,
    /// Chance per season that the neighbour notices a violation without shared data, 0 to 1.
    pub monitoring_quality: f64,
    pub aggression: f64,
    pub water_stress: f64,
    /// Largest cut of the border flow when the neighbour is hostile and bound by no treaty.
    pub diversion_max: f64,
    /// Health risk of the neighbour, 0 to 1 (chance and size of cholera outbreaks across the
    /// border; 0 if absent).
    #[serde(default)]
    pub health_risk: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InitialProject {
    pub id: String,
    pub units: f64,
    pub condition: f64,
    pub site: String,
    pub status: Status,
    pub source: String,
}

/// Point of the statutory grant rate of the country (share of the eligible investment).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantRatePoint {
    pub year: i32,
    pub value: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryData {
    pub country: CountryBase,
    /// Statutory grant rate by year, a step function (the value of the last point at or
    /// before the year; 0 before the first).
    #[serde(default)]
    pub grant_rate: Vec<GrantRatePoint>,
    pub election: Vec<ElectionInterval>,
    pub group: Vec<GroupSize>,
    pub sector: Vec<SectorShare>,
    pub neighbour: Vec<NeighbourDef>,
    #[serde(default)]
    pub initial_project: Vec<InitialProject>,
    /// Years in which the largest camps govern together (`politics`).
    #[serde(default)]
    pub grand_coalition: Option<crate::politics::tables::GrandCoalition>,
    /// Asset values of the flood maps (`flood_maps.rs`); `None`: a package's flood maps count
    /// no damage.
    #[serde(default)]
    pub flood_assets: Option<crate::flood_maps::FloodAssets>,
}

#[derive(Deserialize)]
struct GroupsFile {
    group: Vec<GroupDef>,
}
#[derive(Deserialize)]
struct PoliciesFile {
    policy: Vec<PolicyDef>,
}
#[derive(Deserialize)]
struct ProjectsFile {
    project: Vec<ProjectDef>,
}
#[derive(Deserialize)]
struct TreatiesFile {
    treaty: Vec<TreatyDef>,
}

/// All data of one game: common tables plus one country.
#[derive(Clone, Debug)]
pub struct Config {
    pub groups: Vec<GroupDef>,
    pub policies: Vec<PolicyDef>,
    pub projects: Vec<ProjectDef>,
    pub treaties: Vec<TreatyDef>,
    pub rules: Rules,
    pub country: CountryData,
    /// Historic world events (`world_events.toml` of common and region; empty without them).
    pub world_events: crate::world_events::WorldEvents,
    /// Historic real GDP (`gdp.csv` of the region; `None` = trend growth of `rules.toml`).
    pub gdp: Option<crate::gdp::GdpSeries>,
    /// Energy system (`energy.toml` of common and `energy_history.csv` of the region; `None`
    /// without the record: no mix, the emissions follow the country's path).
    pub energy: Option<crate::energy::EnergyConfig>,
    /// Food system (`food.toml` of common and region, `food_history.csv` of the region; `None`
    /// without the record).
    pub food: Option<crate::food::FoodConfig>,
    /// Camps, governments and coalitions (`politics.toml`; `None` without the file: simple elections).
    pub politics: Option<crate::politics::PoliticsTables>,
    /// Parameters of the zoning laws (`zoning.toml`; `None` without the file: the laws act on
    /// nothing).
    pub zoning: Option<crate::zoning::ZoningConfig>,
    /// Population path after the last demand table (`population_projection.toml` and `.csv` of the
    /// region; `None` without them or with the scenario `none`: the people hold).
    pub population: Option<crate::population_path::PopulationPath>,
    /// Economic model with products, states and firms (`economy2.toml` of common and region; its tables come with the package).
    pub economy2: Option<crate::economy2::Economy2>,
    /// Share market (`market.toml` of common and region, `market_record.csv` of the region); runs only with the economic model.
    pub market: Option<crate::market::Market>,
    /// Voter model (`voters.toml` of common and region, folder `politics/` of the region); a shadow, off by default.
    pub voters: Option<crate::voters::rules::Voters>,
    /// Simulated news (`news.toml` of common and region); `None` unless the region enables them.
    pub news: Option<crate::news::rules::Rules>,
    /// Laws on tickets whose model is switched off, or not known yet: without the travel of persons the package decides ([`Config::offer_tickets`]).
    held_back: Vec<PolicyDef>,
}

impl Config {
    /// Parse the six TOML documents and validate the result.
    pub fn from_strs(
        groups: &str,
        policies: &str,
        projects: &str,
        treaties: &str,
        rules: &str,
        country: &str,
    ) -> Result<Config, String> {
        let e = |what: &str, err: toml::de::Error| format!("{what}: {err}");
        let mut cfg = Config {
            groups: toml::from_str::<GroupsFile>(groups)
                .map_err(|x| e("groups.toml", x))?
                .group,
            policies: toml::from_str::<PoliciesFile>(policies)
                .map_err(|x| e("policies.toml", x))?
                .policy,
            projects: toml::from_str::<ProjectsFile>(projects)
                .map_err(|x| e("projects.toml", x))?
                .project,
            treaties: toml::from_str::<TreatiesFile>(treaties)
                .map_err(|x| e("treaties.toml", x))?
                .treaty,
            rules: toml::from_str(rules).map_err(|x| e("rules.toml", x))?,
            country: toml::from_str(country).map_err(|x| e("society.toml", x))?,
            world_events: crate::world_events::WorldEvents::default(),
            gdp: None,
            energy: None,
            food: None,
            politics: None,
            zoning: None,
            population: None,
            economy2: None,
            market: None,
            voters: None,
            news: None,
            held_back: Vec::new(),
        };
        cfg.validate()?;
        let of_a_ticket = |p: &PolicyDef| p.kind == PolicyKind::NationalTicket;
        (cfg.held_back, cfg.policies) = cfg.policies.into_iter().partition(of_a_ticket);
        Ok(cfg)
    }

    /// Adds the historic world events (texts of the common and the region
    /// `world_events.toml`; empty text = no table) and validates them.
    pub fn with_world_events(mut self, common: &str, region: &str) -> Result<Config, String> {
        self.world_events = crate::world_events::WorldEvents::from_strs(common, region)?;
        let errs = self.world_events.validate(&self);
        if errs.is_empty() {
            Ok(self)
        } else {
            Err(errs.join("; "))
        }
    }

    /// Adds the historic real GDP series (text of `gdp.csv`; empty text = none).
    pub fn with_gdp_series(mut self, csv: &str) -> Result<Config, String> {
        self.gdp = if csv.trim().is_empty() {
            None
        } else {
            Some(crate::gdp::GdpSeries::from_csv(csv)?)
        };
        Ok(self)
    }

    /// Energy tables (`energy.toml`, the country's record); empty text leaves the energy
    /// system off.
    pub fn with_energy(mut self, toml_text: &str, history_csv: &str) -> Result<Config, String> {
        self.energy = if toml_text.trim().is_empty() || history_csv.trim().is_empty() {
            None
        } else {
            Some(crate::energy::EnergyConfig::parse(toml_text, history_csv)?)
        };
        Ok(self)
    }

    /// Tables of the hourly electricity balance (`power_balance.toml` of common and region, the
    /// region's `energy_prices.csv`), off unless the region enables it; needs the energy tables.
    pub fn with_hourly_power(
        mut self,
        common: &str,
        region: &str,
        prices: &str,
    ) -> Result<Config, String> {
        if let Some(e) = self.energy.as_mut() {
            e.hourly = crate::power_balance::season::HourlyConfig::parse(common, region, prices)?;
        }
        Ok(self)
    }

    /// Food tables (`food.toml` of common and region, the region's `food_history.csv`); empty
    /// common text or record leaves the food system off.
    pub fn with_food(
        mut self,
        common: &str,
        region: &str,
        history_csv: &str,
    ) -> Result<Config, String> {
        self.food = if common.trim().is_empty() || history_csv.trim().is_empty() {
            None
        } else {
            Some(crate::food::FoodConfig::parse(common, region, history_csv)?)
        };
        Ok(self)
    }

    /// Adds the parameters of the zoning laws (text of the common `zoning.toml`; empty = none).
    pub fn with_zoning(mut self, common: &str) -> Result<Config, String> {
        self.zoning = crate::zoning::ZoningConfig::parse(common)?;
        Ok(self)
    }

    /// Adds the camps, governments and coalitions (text of `politics.toml`; empty text = none).
    pub fn with_politics(mut self, text: &str) -> Result<Config, String> {
        if text.trim().is_empty() {
            return Ok(self);
        }
        let t = crate::politics::PoliticsTables::parse(text)?;
        let errs = t.validate(&self);
        if !errs.is_empty() {
            return Err(errs.join("; "));
        }
        self.politics = Some(t);
        Ok(self)
    }

    /// Load `groups.toml`, `policies.toml`, `projects.toml`, `treaties.toml`, `rules.toml`
    /// from `common` and `society.toml` from `region`, plus the optional `world_events.toml` of
    /// both and the optional `gdp.csv` of the region.
    pub fn load(common: &Path, region: &Path) -> Result<Config, String> {
        let rd = |p: std::path::PathBuf| {
            std::fs::read_to_string(&p).map_err(|x| format!("{}: {x}", p.display()))
        };
        let optional = |p: std::path::PathBuf| {
            if p.exists() { rd(p) } else { Ok(String::new()) }
        };
        Config::from_strs(
            &rd(common.join("groups.toml"))?,
            &rd(common.join("policies.toml"))?,
            &rd(common.join("projects.toml"))?,
            &rd(common.join("treaties.toml"))?,
            &rd(common.join("rules.toml"))?,
            &rd(region.join("society.toml"))?,
        )?
        .with_world_events(
            &optional(common.join("world_events.toml"))?,
            &optional(region.join("world_events.toml"))?,
        )?
        .with_gdp_series(&optional(region.join("gdp.csv"))?)?
        .with_energy(
            &optional(common.join("energy.toml"))?,
            &optional(region.join("energy_history.csv"))?,
        )?
        .with_hourly_power(
            &optional(common.join("power_balance.toml"))?,
            &optional(region.join("power_balance.toml"))?,
            &optional(region.join("energy_prices.csv"))?,
        )?
        .with_food(
            &optional(common.join("food.toml"))?,
            &optional(region.join("food.toml"))?,
            &optional(region.join("food_history.csv"))?,
        )?
        .with_politics(&optional(common.join("politics.toml"))?)?
        .with_zoning(&optional(common.join("zoning.toml"))?)?
        .with_population_path(
            &optional(region.join("population_projection.toml"))?,
            &optional(region.join("population_projection.csv"))?,
        )?
        .with_economy2(
            &optional(common.join("economy2.toml"))?,
            &optional(region.join("economy2.toml"))?,
        )?
        .with_transport(&optional(common.join("transport.toml"))?)?
        .with_works(&optional(region.join("transport_works.toml"))?)?
        .with_passengers(&optional(common.join("passengers.toml"))?)?
        .with_state_tickets(&optional(region.join("state_tickets.toml"))?)?
        .with_market(
            &optional(common.join("market.toml"))?,
            &optional(region.join("market.toml"))?,
            &optional(region.join("market_record.csv"))?,
        )?
        .with_news(
            &optional(common.join("news.toml"))?,
            &optional(region.join("news.toml"))?,
        )?
        .with_voters(
            &optional(common.join("voters.toml"))?,
            &optional(region.join("voters.toml"))?,
            &region.join("politics"),
        )?
        .with_coupling(common, &region.join("politics"))
    }

    /// Adds the frozen voter model and the tables by which it holds the elections of the game (folder of the common tables and of
    /// the record); a region without positions of its parties has none.
    pub fn with_coupling(mut self, common: &Path, folder: &Path) -> Result<Config, String> {
        let Some(v) = self.voters.as_mut() else {
            return Ok(self);
        };
        v.coupling = crate::voters::coupling::Tables::read(common, folder)?.map(Box::new);
        let on = v.country.coupling.elections;
        if on && (v.coupling.is_none() || self.politics.is_none()) {
            return Err("voters.toml: coupling.elections needs politics/positions.toml".into());
        }
        if let (Some(c), Some(t)) = (&v.coupling, self.politics.as_mut()) {
            t.parties.clone_from(&c.parties);
        }
        if let Some(t) = &self.politics {
            let errs = t.validate(&self);
            if !errs.is_empty() {
                return Err(errs.join("; "));
            }
        }
        Ok(self)
    }

    /// Adds the voter model (texts of the common and the region's `voters.toml`; empty = none) with the record in `folder`.
    pub fn with_voters(
        mut self,
        common: &str,
        region: &str,
        folder: &Path,
    ) -> Result<Config, String> {
        let texts = crate::voters::rules::Texts::read(folder)?;
        self.voters = crate::voters::rules::parse(common, region, &texts)?;
        Ok(self)
    }

    /// Adds the rules and the record of the share market (empty = none). It runs only after `Market::attach`.
    pub fn with_market(
        mut self,
        common: &str,
        region: &str,
        record: &str,
    ) -> Result<Config, String> {
        self.market = crate::market::Market::parse(common, region, record)?;
        Ok(self)
    }

    /// Adds the simulated news (texts of the common and the region's `news.toml`; empty = none).
    pub fn with_news(mut self, common: &str, region: &str) -> Result<Config, String> {
        self.news = crate::news::rules::parse(common, region)?;
        Ok(self)
    }

    /// Adds the rules of the economic model (texts of the common and the region's `economy2.toml`; empty = none). It
    /// runs only with the tables of a package (`Economy2::attach`).
    pub fn with_economy2(mut self, common: &str, region: &str) -> Result<Config, String> {
        self.economy2 = crate::economy2::Economy2::parse(common, region)?;
        Ok(self)
    }

    /// Adds the rules of the transport links to the economic model (text of the common `transport.toml`; empty = none).
    pub fn with_transport(mut self, common: &str) -> Result<Config, String> {
        self.economy2 = match self.economy2 {
            Some(e) => Some(e.with_transport(common)?),
            None => None,
        };
        Ok(self)
    }

    /// Adds the renewal works on the main roads, after the rules of the transport links (text of the region's `transport_works.toml`; empty =
    /// none). They are only shown.
    pub fn with_works(mut self, region: &str) -> Result<Config, String> {
        self.economy2 = match self.economy2 {
            Some(e) => Some(e.with_works(region)?),
            None => None,
        };
        Ok(self)
    }

    /// Adds the rules of the passenger travel, after those of the transport links (text of the common `passengers.toml`; empty = none).
    pub fn with_passengers(mut self, common: &str) -> Result<Config, String> {
        self.economy2 = match self.economy2 {
            Some(e) => Some(e.with_passengers(common)?),
            None => None,
        };
        let rules = self.economy2.as_ref().and_then(|e| e.passengers.as_ref());
        if rules.is_some_and(|r| r.tickets.enabled) {
            let national = |p: &PolicyDef| p.kind == PolicyKind::NationalTicket;
            let held = std::mem::take(&mut self.held_back);
            let (offered, rest): (Vec<_>, Vec<_>) = held.into_iter().partition(national);
            self.policies.extend(offered);
            self.held_back = rest;
        }
        Ok(self)
    }

    /// Adds the laws on the tickets of the states, after the rules of the passenger travel (text of the region's `state_tickets.toml`; empty =
    /// none). Without `state_tickets.enabled` they are checked and left out.
    pub fn with_state_tickets(mut self, region: &str) -> Result<Config, String> {
        if region.is_empty() {
            return Ok(self);
        }
        let laws = toml::from_str::<PoliciesFile>(region)
            .map_err(|e| format!("state_tickets.toml: {e}"))?
            .policy;
        let own = |p: &PolicyDef| p.kind == PolicyKind::StateTicket && p.state.is_some();
        if !laws.iter().all(own) {
            return Err(
                "state_tickets.toml: every law needs the kind state_ticket and a state".into(),
            );
        }
        let rules = self.economy2.as_ref().and_then(|e| e.passengers.as_ref());
        let on = rules.is_some_and(|r| r.state_tickets.enabled);
        self.held_back.retain(|p| p.kind != PolicyKind::StateTicket);
        let before = self.policies.len();
        self.policies.extend(laws);
        self.validate()?;
        if !on {
            self.held_back.extend(self.policies.split_off(before));
        }
        Ok(self)
    }

    /// Offers the laws on tickets that the loaded package has a record for. Call it after [`crate::economy2::Economy2::attach`].
    pub fn offer_tickets(&mut self) {
        let Some(model) = crate::economy2::model(self).cloned() else {
            return;
        };
        let Some(t) = model.tickets() else {
            return;
        };
        let (offered, rest) = std::mem::take(&mut self.held_back)
            .into_iter()
            .partition(|p| t.record(p).is_some());
        self.held_back = rest;
        let mut offered: Vec<PolicyDef> = offered;
        self.policies.append(&mut offered);
    }

    /// Adds the population path after the record (texts of the region's
    /// `population_projection.toml` and `.csv`; empty settings = none).
    pub fn with_population_path(mut self, settings: &str, table: &str) -> Result<Config, String> {
        self.population = crate::population_path::PopulationPath::parse(settings, table)?;
        Ok(self)
    }

    pub fn group(&self, id: &str) -> Option<&GroupDef> {
        self.groups.iter().find(|g| g.id == id)
    }
    pub fn policy(&self, id: &str) -> Option<&PolicyDef> {
        self.policies.iter().find(|p| p.id == id)
    }
    pub fn project(&self, id: &str) -> Option<&ProjectDef> {
        self.projects.iter().find(|p| p.id == id)
    }
    pub fn treaty(&self, id: &str) -> Option<&TreatyDef> {
        self.treaties.iter().find(|p| p.id == id)
    }
    pub fn neighbour(&self, id: &str) -> Option<&NeighbourDef> {
        self.country.neighbour.iter().find(|n| n.id == id)
    }

    /// Election interval in years that applies in `year`.
    pub fn election_interval(&self, year: i32) -> i32 {
        self.country
            .election
            .iter()
            .filter(|e| e.from_year <= year)
            .max_by_key(|e| e.from_year)
            .or_else(|| self.country.election.first())
            .map_or(5, |e| e.interval_years)
    }

    /// Check provenance, references and value ranges.
    pub fn validate(&self) -> Result<(), String> {
        let mut errs: Vec<String> = Vec::new();
        fn need(errs: &mut Vec<String>, what: &str, id: &str, source: &str) {
            if source.trim().is_empty() {
                errs.push(format!("{what} {id}: empty source"));
            }
        }
        for g in &self.groups {
            need(&mut errs, "group", &g.id, &g.source);
        }
        for p in &self.policies {
            need(&mut errs, "policy", &p.id, &p.source);
        }
        for p in &self.projects {
            need(&mut errs, "project", &p.id, &p.source);
        }
        for t in &self.treaties {
            need(&mut errs, "treaty", &t.id, &t.source);
        }
        let r = &self.rules;
        for (n, s) in [
            ("elasticity", &r.elasticity.source),
            ("capital", &r.capital.source),
            ("approval", &r.approval.source),
            ("election", &r.election.source),
            ("opposition", &r.opposition.source),
            ("economy", &r.economy.source),
            ("budget", &r.budget.source),
            ("health", &r.health.source),
            ("cholera", &r.cholera.source),
            ("day_zero", &r.day_zero.source),
            ("unrest", &r.unrest.source),
            ("diplomacy", &r.diplomacy.source),
            ("border", &r.border.source),
            ("summit", &r.summit.source),
            ("score", &r.score.source),
            ("network", &r.network.source),
            ("grants", &r.grants.source),
            ("administration", &r.administration.source),
            ("research_staff", &r.research_staff.source),
            ("outbreak_response", &r.outbreak_response.source),
            ("flood", &r.flood.source),
            ("drought_response", &r.drought_response.source),
        ] {
            need(&mut errs, "rules", n, s);
        }
        for (n, s) in [
            ("water_weather", r.water_weather.as_ref().map(|x| &x.source)),
            (
                "water_restrictions",
                r.water_restrictions.as_ref().map(|x| &x.source),
            ),
            ("capital_loss", r.capital_loss.as_ref().map(|x| &x.source)),
        ] {
            if let Some(s) = s {
                need(&mut errs, "rules", n, s);
            }
        }
        let c = &self.country;
        need(&mut errs, "country", &c.country.name, &c.country.source);
        for e in &c.election {
            need(&mut errs, "election", &e.from_year.to_string(), &e.source);
        }
        for g in &c.grant_rate {
            need(&mut errs, "grant rate", &g.year.to_string(), &g.source);
            if !(0.0..=1.0).contains(&g.value) {
                errs.push(format!("grant rate {}: outside 0..1", g.year));
            }
        }
        if c.grant_rate.windows(2).any(|w| w[1].year <= w[0].year) {
            errs.push("grant rate points not in increasing years".into());
        }
        let f = &r.flood;
        for (what, t) in [("depth_damage", &f.depth_damage), ("exposure", &f.exposure)] {
            if t.is_empty()
                || t.windows(2)
                    .any(|w| w[1][0] <= w[0][0] || w[1][1] < w[0][1])
            {
                errs.push(format!("flood.{what}: needs increasing points"));
            }
        }
        if f.exposure.first().is_some_and(|p| p[0] < 1.0) {
            errs.push("flood.exposure: return periods start at 1 year".into());
        }
        if f.map_onset_years < 1.0 {
            errs.push("flood.map_onset_years: at least 1 year".into());
        }
        if let Some(a) = &c.flood_assets {
            need(&mut errs, "country", "flood_assets", &a.source);
            if a.class.is_empty()
                || a.reference_gdp_meur <= 0.0
                || a.class.iter().any(|k| k.max_damage_eur_m2 < 0.0)
            {
                errs.push("flood_assets: needs classes, values >= 0 and a reference GDP".into());
            }
        }
        if r.grants.payout_years < 0.25 || r.grants.pace_min > r.grants.pace_max {
            errs.push("grants: bad payout or pace range".into());
        }
        for g in &c.group {
            need(&mut errs, "group size", &g.id, &g.source);
            if self.group(&g.id).is_none() {
                errs.push(format!("group size for unknown group {}", g.id));
            }
            if g.points.is_empty() {
                errs.push(format!("group size {} has no points", g.id));
            }
        }
        for g in &self.groups {
            if !c.group.iter().any(|s| s.id == g.id) {
                errs.push(format!("group {} has no size in the country data", g.id));
            }
            if !(0.0..=100.0).contains(&g.baseline) || !(0.0..=1.0).contains(&g.inertia) {
                errs.push(format!("group {}: baseline or inertia out of range", g.id));
            }
        }
        for s in &c.sector {
            need(&mut errs, "sector", &s.sector, &s.source);
            if parse_sector(&s.sector).is_none() {
                errs.push(format!("unknown sector {}", s.sector));
            }
            if !(0.0..=1.0).contains(&s.water_share) {
                errs.push(format!("sector {}: water_share out of range", s.sector));
            }
        }
        for n in &c.neighbour {
            need(&mut errs, "neighbour", &n.id, &n.source);
        }
        if let Some(g) = &c.grand_coalition {
            need(&mut errs, "grand coalition", "", &g.source);
        }
        for i in &c.initial_project {
            need(&mut errs, "initial project", &i.id, &i.source);
            if self.project(&i.id).is_none() {
                errs.push(format!("initial project {} unknown", i.id));
            }
        }
        for p in &self.policies {
            let mut stances: Vec<&Stance> = p.supporters.iter().chain(&p.opponents).collect();
            for ch in &p.choices {
                stances.extend(ch.supporters.iter().chain(&ch.opponents));
                for s in &ch.priority {
                    if parse_sector(s).is_none() {
                        errs.push(format!("policy {}: unknown sector {s}", p.id));
                    }
                }
            }
            for s in stances {
                if self.group(&s.group).is_none() {
                    errs.push(format!("policy {}: unknown group {}", p.id, s.group));
                }
                if s.weight < 0.0 {
                    errs.push(format!("policy {}: negative stance weight", p.id));
                }
            }
            let d = &p.display;
            if d.explain.trim().is_empty() {
                errs.push(format!("policy {}: display.explain is empty", p.id));
            }
            if p.kind == PolicyKind::Allocation {
                match &p.default_choice {
                    Some(d) if p.choices.iter().any(|c| &c.id == d) => {}
                    _ => errs.push(format!("policy {}: bad default_choice", p.id)),
                }
                if p.choices.iter().any(|c| c.explain.trim().is_empty()) {
                    errs.push(format!("policy {}: a choice has no explain text", p.id));
                }
            } else {
                if p.max <= p.min || p.default < p.min || p.default > p.max {
                    errs.push(format!("policy {}: bad numeric range", p.id));
                }
                if d.format.is_none() || !d.text.contains("{value}") {
                    errs.push(format!(
                        "policy {}: display needs a format and a text with {{value}}",
                        p.id
                    ));
                }
                if d.steps.windows(2).any(|w| w[1].from <= w[0].from) {
                    errs.push(format!("policy {}: display steps not increasing", p.id));
                }
            }
        }
        for p in &self.projects {
            if p.capex_central_eur < p.capex_low || p.capex_central_eur > p.capex_high {
                errs.push(format!("project {}: central cost outside its range", p.id));
            }
            let implied = p.unit_size * p.capex_central_eur / 1.0e6;
            if (implied - p.capex_meur_per_unit).abs() > 1e-6 * implied.max(1.0) {
                errs.push(format!(
                    "project {}: capex_meur_per_unit {} != unit_size * central / 1e6 = {implied}",
                    p.id, p.capex_meur_per_unit
                ));
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("; "))
        }
    }

    /// Share of each group at `year` (linear interpolation of the size points, normalised).
    pub fn group_shares(&self, year: f64) -> Vec<(String, f64)> {
        let raw: Vec<(String, f64)> = self
            .groups
            .iter()
            .map(|g| {
                let pts = self
                    .country
                    .group
                    .iter()
                    .find(|s| s.id == g.id)
                    .map(|s| {
                        s.points
                            .iter()
                            .map(|p| (f64::from(p.year), p.value))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                (
                    g.id.clone(),
                    upstream_sim::population::interpolate(&pts, year).unwrap_or(0.0),
                )
            })
            .collect();
        let total: f64 = raw.iter().map(|(_, v)| v).sum();
        raw.into_iter()
            .map(|(id, v)| (id, if total > 0.0 { v / total } else { 0.0 }))
            .collect()
    }

    /// GDP shares by sector (zero for sectors not listed).
    pub fn sector_gdp_share(&self) -> PerSector {
        let mut out = [0.0; 5];
        for s in &self.country.sector {
            if let Some(sec) = parse_sector(&s.sector) {
                out[sec as usize] = s.gdp_share;
            }
        }
        out
    }

    /// Part of the output of each sector that depends on the water it asks for (`water_share`; 1 for sectors not listed).
    pub fn sector_water_share(&self) -> PerSector {
        let mut out = [1.0; 5];
        for s in &self.country.sector {
            if let Some(sec) = parse_sector(&s.sector) {
                out[sec as usize] = s.water_share;
            }
        }
        out
    }

    /// Output sensitivity by sector from the economy rules.
    pub fn sector_sensitivity(&self) -> PerSector {
        let e = &self.rules.economy;
        let mut out = [0.0; 5];
        out[Sector::Household as usize] = e.sensitivity_household;
        out[Sector::Livestock as usize] = e.sensitivity_livestock;
        out[Sector::Industry as usize] = e.sensitivity_industry;
        out[Sector::Energy as usize] = e.sensitivity_energy;
        out[Sector::Agriculture as usize] = e.sensitivity_agriculture;
        out
    }

    /// Price elasticity by sector, clamped to the rules' range.
    pub fn elasticity(&self) -> PerSector {
        let e = &self.rules.elasticity;
        let mut out = [0.0; 5];
        out[Sector::Household as usize] = e.household;
        out[Sector::Livestock as usize] = e.livestock;
        out[Sector::Industry as usize] = e.industry;
        out[Sector::Energy as usize] = e.energy;
        out[Sector::Agriculture as usize] = e.agriculture;
        out.map(|v| v.clamp(e.min, e.max))
    }
}

/// The tables of the repository, read once for all tests of the process; every caller gets its own copy.
#[cfg(test)]
pub(crate) fn test_config() -> Config {
    static CONFIG: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
            Config::load(&root.join("common"), &root.join("austria")).expect("config loads")
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_tables_load_and_validate() {
        let c = test_config();
        assert_eq!(c.groups.len(), 6);
        assert_eq!(c.country.neighbour.len(), 8);
        assert!(c.policies.len() >= 8);
        assert_eq!(c.projects.len(), 29);
    }

    #[test]
    fn election_interval_changes_in_2008() {
        let c = test_config();
        assert_eq!(c.election_interval(1950), 4);
        assert_eq!(c.election_interval(2007), 4);
        assert_eq!(c.election_interval(2008), 5);
    }

    #[test]
    fn group_shares_normalised() {
        let c = test_config();
        for y in [1950.0, 1985.0, 2020.0, 2100.0] {
            let s: f64 = c.group_shares(y).iter().map(|(_, v)| v).sum();
            assert!((s - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn missing_source_is_rejected() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
        let rd = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let groups = rd("common/groups.toml").replacen(
            "status = \"estimated\"\nsource = \"Game design, see households.\"",
            "status = \"estimated\"\nsource = \"\"",
            1,
        );
        let r = Config::from_strs(
            &groups,
            &rd("common/policies.toml"),
            &rd("common/projects.toml"),
            &rd("common/treaties.toml"),
            &rd("common/rules.toml"),
            &rd("austria/society.toml"),
        );
        assert!(r.unwrap_err().contains("empty source"));
    }

    #[test]
    fn elasticities_are_negative_and_in_range() {
        let c = test_config();
        for e in c.elasticity() {
            assert!((-0.75..=-0.05).contains(&e));
        }
    }
}
