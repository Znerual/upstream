//! Mandatory recurring costs of the water fund: what the fund pays every season whether or not
//! the player builds anything. Health care is not here (another ministry pays it).
//!
//! Lines (million EUR per season; persons, volumes and stations at country scale):
//!
//! - **Network**: `(km * eur_per_km_year / 4 + m3 * eur_per_m3) / 1e6` with the mains length
//!   `km = connected persons * mains_m_per_person / 1000` and the billed volume `m3` (delivered
//!   household and industry water). Scaled by the price factor of historic events.
//! - **Municipal waterworks** ([`works_opex_meur`]): `capacity added since the start (m3/day) *
//!   works_eur_per_m3d_year / 4` (the works of the start year are not charged), scaled by the price factor of historic events. The works grow
//!   with the demand (`follow_demand` of the adapter); the capacity added in a season is also
//!   investment of the municipalities, see the grants.
//! - **Grants to municipalities** ([`step_grants`]): every season the fund commits
//!   `rate * eligible` with `eligible = new supply connections * supply_eur_per_person + new sewer
//!   connections * sewer_eur_per_person + renewal share / 4 * value of the networks + capacity
//!   added by the municipal waterworks * works_eur_per_m3d`, and
//!   pays each commitment in equal parts over `payout_years`. `rate` is the country's statutory
//!   rate of the year plus the effective level of the grants law. The rate sets the pace of the
//!   connection programme: the connection shares of the historic series advance by
//!   `pace = 1 + pace_per_rate * (rate - statutory)` years per year (clamped), so higher grants
//!   connect people faster and lower grants slower (the adapter applies the lead).
//! - **Outbreak response** ([`outbreak_response_meur`]): `(waterborne cases * eur_per_excess_case +
//!   cholera cases * eur_per_cholera_case) * detection`, where the waterborne cases are the
//!   diarrhoea cases of the people whose tap water failed the microbial check, and `detection` is
//!   the product of the factors of the owned laboratory and surveillance nodes.
//! - **Water administration and hydrographic service** ([`administration`]): per inhabitant,
//!   per law in force, and per station of the monitoring network by type.
//! - **Research staff** ([`research_staff_meur`]): running cost of every owned knowledge node.
//! - **Flood repair** ([`flood_damage`]): per unit, from the return period of the season's peak
//!   on the unit's flood maps (`flood_maps.rs`: inundated area, depth, people and asset damage
//!   by land use), protection removing the events below its return period; in a package without
//!   flood maps from the peak against the protection flow, through a depth-damage curve and the
//!   people in the flood zone of the event's return period. The fund repairs `fund_share`.
//! - **Drought response** ([`drought_response_meur`]): tankers for a share of the household
//!   water lost to a drought (dry sources, the low-flow rule, a source run out among its users)
//!   and emergency works per m3 of public supply lost to it. Shortages from missing capacity
//!   (intakes, links, plants) are not droughts and cost nothing here.
//!
//! Networks never shrink: pipes stay when people leave, and people who return are no new connections. The renewal share is
//! `renewal_share_year` or the need by the age of the pipes, whichever is larger ([`renewal_share`]).
//!
//! With the economic model on, the unit costs follow wages and building prices after the record
//! ([`crate::economy2::costs`]); without it they keep the prices of 2020.
//!
//! Prevention acts through the simulation: treatment and disinfection lower the failing days,
//! the public-health law the cases, reservoirs the peaks, flood protection the protection flow,
//! wells and pipelines the unserved demand. See `docs/modules/society.md`, "Mandatory costs".

use crate::data::{Config, PolicyKind};
use crate::economy2::costs::{renewal_share, water_costs};
use crate::policy;
use crate::state::{CountryState, SEASONS_PER_YEAR};
use crate::summary::{FloodFrequency, FloodSite, ReasonKind, SeasonSummary};
use upstream_sim::water_use::allocate::Sector;

const Q: f64 = SEASONS_PER_YEAR as f64;

/// Linear interpolation in a table of increasing `x`, constant outside it.
fn interp(table: &[[f64; 2]], x: f64) -> f64 {
    let Some(first) = table.first() else {
        return 0.0;
    };
    if x <= first[0] {
        return first[1];
    }
    for w in table.windows(2) {
        if x <= w[1][0] {
            let t = (x - w[0][0]) / (w[1][0] - w[0][0]);
            return w[0][1] + t * (w[1][1] - w[0][1]);
        }
    }
    table[table.len() - 1][1]
}

// ---- network -----------------------------------------------------------------------------

/// Mains length of the public supply, km: of the longest network so far (`GrantState::supply_connected`), because pipes stay when
/// people leave.
pub fn mains_km(cfg: &Config, st: &CountryState, s: &SeasonSummary) -> f64 {
    let people = s.costs.supply_connected.max(st.grants.supply_connected);
    people.max(0.0) * cfg.rules.network.mains_m_per_person / 1000.0
}

/// Running cost of the public supply network in the season, million EUR (before the price
/// factor of historic events). `operation` is the cost level of the economic model
/// ([`crate::economy2::costs`]), 1 without it. The electricity in the cost per m3 keeps its price here;
/// `energy::network_energy_meur` adds the rest.
pub fn network_opex_meur(
    cfg: &Config,
    st: &CountryState,
    s: &SeasonSummary,
    operation: f64,
) -> f64 {
    let n = &cfg.rules.network;
    let energy = cfg
        .energy
        .as_ref()
        .map_or(0.0, |e| e.params.network_energy_share);
    let per_m3 = n.eur_per_m3 * (1.0 + (1.0 - energy) * (operation - 1.0));
    (mains_km(cfg, st, s) * n.eur_per_km_year / Q * operation + s.billed_m3().max(0.0) * per_m3)
        / 1.0e6
}

/// Operation of the municipal waterworks in the season, million EUR (before the price factor of
/// historic events): `capacity added since the start * works_eur_per_m3d_year / 4`. No growth, no
/// cost: the works of the start year are inside the calibrated network line. The treatment of water from
/// rivers and reservoirs comes on top: groundwater and springs need none that the network line does not hold.
pub fn works_opex_meur(cfg: &Config, s: &SeasonSummary) -> f64 {
    let n = &cfg.rules.network;
    (s.costs.works_grown_m3d.max(0.0) * n.works_eur_per_m3d_year / Q
        + s.costs.surface_treatment_usd.max(0.0) * n.surface_treatment_eur_per_usd)
        / 1.0e6
}

// ---- grants ------------------------------------------------------------------------------

/// Statutory grant rate of the country in `year` (step function of `society.toml`).
pub fn statutory_rate(cfg: &Config, year: i32) -> f64 {
    cfg.country
        .grant_rate
        .iter()
        .take_while(|p| p.year <= year)
        .last()
        .map_or(0.0, |p| p.value)
}

/// Grant rate in force: statutory rate plus the effective level of the grants law, 0 to 1.
pub fn grant_rate(cfg: &Config, st: &CountryState) -> f64 {
    (statutory_rate(cfg, st.year()) + policy::effective_by_kind(cfg, st, PolicyKind::Grants))
        .clamp(0.0, 1.0)
}

/// Years of the historic connection series the country moves forward per year.
pub fn connection_pace(cfg: &Config, st: &CountryState) -> f64 {
    let g = &cfg.rules.grants;
    let gap = grant_rate(cfg, st) - statutory_rate(cfg, st.year());
    (1.0 + g.pace_per_rate * gap).clamp(g.pace_min, g.pace_max)
}

/// Result of the grant step of a season.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GrantStep {
    /// Paid this season, million EUR.
    pub payout_meur: f64,
    /// Committed this season (paid over the coming years), million EUR.
    pub committed_meur: f64,
    /// Investment of the municipalities that the commitment refers to, million EUR.
    pub eligible_meur: f64,
    /// Part of it that is capacity added by the municipal waterworks, million EUR.
    pub works_eligible_meur: f64,
    pub rate: f64,
    pub pace: f64,
}

/// Pays the grants due this season, commits the new ones from the season's connections and
/// advances the connection programme.
pub fn step_grants(cfg: &Config, st: &mut CountryState, s: &SeasonSummary) -> GrantStep {
    let g = &cfg.rules.grants;
    let payout = if st.grants.schedule.is_empty() {
        0.0
    } else {
        st.grants.schedule.remove(0)
    };
    // Pipes stay when people leave, and nobody pays for them again when people return.
    let (sup, sew) = (
        s.costs
            .supply_connected
            .max(st.grants.supply_connected)
            .max(0.0),
        s.costs
            .sewer_connected
            .max(st.grants.sewer_connected)
            .max(0.0),
    );
    let first = st.grants.supply_connected <= 0.0 && st.grants.sewer_connected <= 0.0;
    let (new_sup, new_sew) = if first {
        (0.0, 0.0)
    } else {
        (
            (sup - st.grants.supply_connected).max(0.0),
            (sew - st.grants.sewer_connected).max(0.0),
        )
    };
    let value = [sup * g.supply_eur_per_person, sew * g.sewer_eur_per_person];
    let due = renewal_share(cfg, st.year());
    let renewal = due[0] / Q * value[0] + due[1] / Q * value[1];
    let price = water_costs(cfg, st).map_or(1.0, |c| c.construction);
    let works_eligible = s.costs.works_added_m3d.max(0.0) * g.works_eur_per_m3d / 1.0e6 * price;
    let eligible = (new_sup * g.supply_eur_per_person + new_sew * g.sewer_eur_per_person + renewal)
        / 1.0e6
        * price
        + works_eligible;
    let rate = grant_rate(cfg, st);
    let committed = rate * eligible;
    let n = (g.payout_years * Q).round().max(1.0) as usize;
    if st.grants.schedule.len() < n {
        st.grants.schedule.resize(n, 0.0);
    }
    for x in &mut st.grants.schedule[..n] {
        *x += committed / n as f64;
    }
    st.grants.supply_connected = sup;
    st.grants.sewer_connected = sew;
    st.grants.works_added_total_m3d += s.costs.works_added_m3d.max(0.0);
    let pace = connection_pace(cfg, st);
    st.grants.lead_years = (st.grants.lead_years + (pace - 1.0) / Q).clamp(-100.0, 100.0);
    GrantStep {
        payout_meur: payout,
        committed_meur: committed,
        eligible_meur: eligible,
        works_eligible_meur: works_eligible,
        rate,
        pace,
    }
}

// ---- administration and research ---------------------------------------------------------

/// Parts of the administration line, million EUR per season.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Administration {
    /// Water-rights authorities, planning and supervision of the country.
    pub base: f64,
    /// Staff of the laws in force.
    pub laws: f64,
    /// Hydrographic service: the monitoring network.
    pub stations: f64,
}

impl Administration {
    pub fn total(&self) -> f64 {
        self.base + self.laws + self.stations
    }
}

/// Number of laws in force (level different from the default) that the water administration carries out: not the tickets.
pub fn laws_in_force(cfg: &Config, st: &CountryState) -> usize {
    st.policies
        .iter()
        .filter(|ps| {
            cfg.policy(&ps.id)
                .is_some_and(|d| !d.kind.is_ticket() && ps.in_force(d))
        })
        .count()
}

/// Annual running cost of one station of `type_id`, EUR.
pub fn station_eur_year(cfg: &Config, type_id: &str) -> f64 {
    let a = &cfg.rules.administration;
    a.station_eur_year
        .get(type_id)
        .copied()
        .unwrap_or(a.default_station_eur_year)
}

/// Water administration and hydrographic service in the season.
pub fn administration(cfg: &Config, st: &CountryState, s: &SeasonSummary) -> Administration {
    let a = &cfg.rules.administration;
    let pop_scale = s.population / cfg.rules.budget.reference_population;
    let stations: f64 = s
        .costs
        .stations
        .iter()
        .map(|(id, n)| n.max(0.0) * station_eur_year(cfg, id))
        .sum();
    Administration {
        base: a.eur_per_person_year * s.population.max(0.0) / Q / 1.0e6,
        laws: laws_in_force(cfg, st) as f64 * a.per_law_meur_year * pop_scale / Q,
        stations: stations / Q / 1.0e6,
    }
}

/// Running cost of an owned knowledge node, million EUR per year.
pub fn research_node_meur_year(cfg: &Config, id: &str, tier: u32) -> f64 {
    let r = &cfg.rules.research_staff;
    r.node_meur_year
        .get(id)
        .copied()
        .or_else(|| r.tier_meur_year.get(tier as usize).copied())
        .unwrap_or(0.0)
}

/// Staff and operation of the owned knowledge nodes in the season, million EUR.
pub fn research_staff_meur(cfg: &Config, s: &SeasonSummary) -> f64 {
    s.costs
        .research_nodes
        .iter()
        .map(|(id, tier)| research_node_meur_year(cfg, id, *tier))
        .sum::<f64>()
        / Q
}

// ---- outbreaks ---------------------------------------------------------------------------

/// Factor of earlier detection: product of the factors of the owned detection nodes.
pub fn detection_factor(cfg: &Config, s: &SeasonSummary) -> f64 {
    cfg.rules
        .outbreak_response
        .detection
        .iter()
        .filter(|d| s.costs.research_nodes.iter().any(|(id, _)| *id == d.node))
        .map(|d| d.factor)
        .product()
}

/// Outbreak response paid by the water fund in the season, million EUR.
pub fn outbreak_response_meur(cfg: &Config, s: &SeasonSummary) -> f64 {
    let o = &cfg.rules.outbreak_response;
    let cases = s.costs.waterborne_cases.max(0.0) * o.eur_per_excess_case
        + s.health.cholera_cases.max(0.0) * o.eur_per_cholera_case;
    cases * detection_factor(cfg, s) / 1.0e6
}

// ---- floods ------------------------------------------------------------------------------

/// Damage of a flood at one unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloodDamage {
    pub unit: usize,
    pub peak_m3s: f64,
    /// Return period of the peak, years.
    pub return_years: f64,
    /// Water depth over the protection, m.
    pub depth_m: f64,
    /// People in the flood zone of the event (country scale).
    pub people: f64,
    /// Total direct damage and the water fund's repair share, million EUR.
    pub damage_meur: f64,
    pub fund_meur: f64,
}

/// People per catchment person that a flood of a catchment package stands for: a flood hits a
/// region, not the whole country, so of the scale `k = country / catchment people` only the
/// regional share counts (`1` for a whole-country package).
pub fn flood_scale(cfg: &Config, k: f64) -> f64 {
    1.0 + (k - 1.0).max(0.0) * cfg.rules.flood.regional_share
}

/// Share of the people living in the flood zone of a return period (log-linear in years).
pub fn exposure_share(cfg: &Config, years: f64) -> f64 {
    let t: Vec<[f64; 2]> = cfg
        .rules
        .flood
        .exposure
        .iter()
        .map(|p| [p[0].max(1.0).ln(), p[1]])
        .collect();
    interp(&t, years.max(1.0).ln()).max(0.0)
}

/// Damage factor (0..1) at a water depth in m.
pub fn depth_damage(cfg: &Config, depth_m: f64) -> f64 {
    if depth_m <= 0.0 {
        return 0.0;
    }
    let mut t = vec![[0.0, 0.0]];
    t.extend(cfg.rules.flood.depth_damage.iter().copied());
    interp(&t, depth_m).clamp(0.0, 1.0)
}

/// Protection flow of a unit: the flow of the base return period, raised towards the flow of
/// the design return period by the condition-weighted share of the unit's people that
/// flood-protection projects cover (0..1).
pub fn protection_m3s(
    annual_max: &FloodFrequency,
    base_years: f64,
    design_years: f64,
    covered: f64,
) -> f64 {
    let base = annual_max.quantile(base_years);
    let design = annual_max.quantile(design_years.max(base_years));
    base + covered.clamp(0.0, 1.0) * (design - base)
}

/// Damage of the season's peak at one unit in a year of real GDP `gdp_meur_year` (million EUR a
/// year at 2020 prices).
///
/// With flood maps ([`FloodSite::mapped`], the unprotected footprint at the peak's return period
/// `T`): the share `1 - cover` of the unit is protected to `base_years`, the share `cover` to
/// `design_years`; a part floods when `T` exceeds its protection, with the whole footprint of
/// `T` (the maps are undefended; an overtopped levee protects nothing). Damage = asset damage of
/// the footprint * flooded share * `scale` * [`crate::flood_maps::wealth_factor`], people = the
/// unit's people * people share of the footprint * flooded share.
///
/// Without maps (the power law): below the protection flow there is no damage; above it the
/// depth over the protection is `depth_scale_m * ((peak / protection)^depth_exponent - 1)`
/// (normal depth in a wide channel, Manning: depth ~ Q^0.6), the damage factor comes from the
/// depth-damage curve, and the people flooded are those of the flood zone of the peak's return
/// period.
pub fn flood_damage(cfg: &Config, site: &FloodSite, gdp_meur_year: f64) -> FloodDamage {
    let f = &cfg.rules.flood;
    let years = site.annual_max.return_period(site.peak_m3s);
    let mut out = FloodDamage {
        unit: site.unit,
        peak_m3s: site.peak_m3s,
        return_years: years,
        ..FloodDamage::default()
    };
    if let Some(m) = &site.mapped {
        let cover = site.cover.clamp(0.0, 1.0);
        let flooded = if years > site.base_years {
            1.0 - cover
        } else {
            0.0
        } + if years > site.design_years.max(site.base_years) {
            cover
        } else {
            0.0
        };
        if flooded <= 0.0 {
            return out;
        }
        let damage = m.assets_meur.max(0.0)
            * flooded
            * site.scale.max(0.0)
            * crate::flood_maps::wealth_factor(cfg, gdp_meur_year);
        out.depth_m = m.depth_m;
        out.people = site.people.max(0.0) * m.people_share.clamp(0.0, 1.0) * flooded;
        out.damage_meur = damage;
        out.fund_meur = damage * f.fund_share;
        return out;
    }
    if site.protection_m3s <= 0.0 || site.peak_m3s <= site.protection_m3s {
        return out;
    }
    let depth =
        f.depth_scale_m * ((site.peak_m3s / site.protection_m3s).powf(f.depth_exponent) - 1.0);
    let people = site.people.max(0.0) * exposure_share(cfg, years);
    let damage = people * f.value_eur_per_person * depth_damage(cfg, depth) / 1.0e6;
    out.depth_m = depth;
    out.people = people;
    out.damage_meur = damage;
    out.fund_meur = damage * f.fund_share;
    out
}

/// Damages of all units with a flood in the season (units without damage left out), in a year
/// of real GDP `gdp_meur_year`.
pub fn floods(cfg: &Config, s: &SeasonSummary, gdp_meur_year: f64) -> Vec<FloodDamage> {
    s.costs
        .floods
        .iter()
        .map(|site| flood_damage(cfg, site, gdp_meur_year))
        .filter(|d| d.damage_meur > 0.0)
        .collect()
}

/// Approval shock (target points, all groups, negative) and output loss (share of the
/// season's output) of the season's flood damage.
pub fn flood_effects(cfg: &Config, damage_meur: f64, gdp_meur_year: f64) -> (f64, f64) {
    let f = &cfg.rules.flood;
    let share = damage_meur.max(0.0) / gdp_meur_year.max(1.0);
    let points = (f.approval_points_per_gdp_percent * 100.0 * share).min(f.approval_cap);
    (-points, (f.output_loss_per_damage * share).min(0.5))
}

// ---- droughts ----------------------------------------------------------------------------

/// Whether a shortage reason is hydrological (a drought): the source is dry or at its reserve,
/// the low-flow rule keeps the water in the river, or the source's water ran out among its
/// users. Capacity limits (intakes, links, plants, permits) are missing infrastructure, not a
/// drought, and cost the fund nothing here.
pub fn is_drought(kind: ReasonKind) -> bool {
    matches!(
        kind,
        ReasonKind::SourceDry
            | ReasonKind::EnvironmentalFlow
            | ReasonKind::SourceShared
            | ReasonKind::OutrankedAtSource
    )
}

/// Emergency supply and repairs of the season's drought shortages, million EUR: tankers for
/// `tanker_share` of the household water lost to a drought, and emergency works per m3 of
/// household and industry water lost to it.
pub fn drought_response_meur(cfg: &Config, s: &SeasonSummary) -> f64 {
    let d = &cfg.rules.drought_response;
    let lost = |sectors: &[Sector]| -> f64 {
        s.reasons
            .iter()
            .filter(|r| sectors.contains(&r.sector) && is_drought(r.kind))
            .map(|r| r.shortage_m3.max(0.0))
            .sum()
    };
    let household = lost(&[Sector::Household]);
    let public = lost(&[Sector::Household, Sector::Industry]);
    (d.tanker_share * household * d.tanker_eur_m3 + public * d.works_eur_m3) / 1.0e6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;
    use crate::summary::{ReasonVolume, SeasonSummary};

    fn summary() -> SeasonSummary {
        let mut s = SeasonSummary::calm(7.0e6);
        s.costs.supply_connected = 3.0e6;
        s.costs.sewer_connected = 1.5e6;
        s
    }

    #[test]
    fn network_cost_grows_with_connections_and_volume() {
        let cfg = test_config();
        let st = CountryState::new(&cfg, 1);
        let s = summary();
        let base = network_opex_meur(&cfg, &st, &s, 1.0);
        assert!(base > 0.0);
        let mut more = s.clone();
        more.costs.supply_connected *= 2.0;
        assert!(network_opex_meur(&cfg, &st, &more, 1.0) > base);
        let mut wetter = s.clone();
        wetter.delivered_m3[Sector::Household as usize] *= 2.0;
        let d = network_opex_meur(&cfg, &st, &wetter, 1.0) - base;
        let n = &cfg.rules.network;
        assert!((d - 1.0e8 * n.eur_per_m3 / 1.0e6).abs() < 1e-9);
    }

    /// Without the economic model too: 3 million people, 2 million, and back.
    #[test]
    fn pipes_stay_and_returning_people_are_no_new_connections() {
        let cfg = test_config();
        assert!(water_costs(&cfg, &CountryState::new(&cfg, 1)).is_none());
        let mut st = CountryState::new(&cfg, 1);
        st.season = 200;
        let full = summary();
        let mut fewer = full.clone();
        fewer.costs.supply_connected *= 2.0 / 3.0;
        fewer.costs.sewer_connected *= 2.0 / 3.0;
        step_grants(&cfg, &mut st, &full);
        let steady = step_grants(&cfg, &mut st, &full).eligible_meur;
        let km = mains_km(&cfg, &st, &full);
        assert_eq!(step_grants(&cfg, &mut st, &fewer).eligible_meur, steady);
        assert_eq!(mains_km(&cfg, &st, &fewer), km);
        assert_eq!(
            network_opex_meur(&cfg, &st, &fewer, 1.0),
            network_opex_meur(&cfg, &st, &full, 1.0)
        );
        assert_eq!(step_grants(&cfg, &mut st, &full).eligible_meur, steady);
        // More people than ever before are new connections.
        let mut more = full.clone();
        more.costs.supply_connected *= 1.1;
        assert!(step_grants(&cfg, &mut st, &more).eligible_meur > 2.0 * steady);
    }

    #[test]
    fn grants_follow_new_connections_and_are_paid_over_the_payout_years() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.season = 40; // 1960, after the fund law of the country
        let rate = grant_rate(&cfg, &st);
        assert!(rate > 0.0, "statutory rate in 1960");
        let mut s = summary();
        let first = step_grants(&cfg, &mut st, &s);
        assert_eq!(first.payout_meur, 0.0);
        // 10,000 more people on sewers: their investment is eligible.
        s.costs.sewer_connected += 1.0e4;
        let before = st.grants.outstanding_meur();
        let g = step_grants(&cfg, &mut st, &s);
        let gr = &cfg.rules.grants;
        let renewal = gr.renewal_share_year / 4.0
            * (s.costs.supply_connected * gr.supply_eur_per_person
                + s.costs.sewer_connected * gr.sewer_eur_per_person)
            / 1.0e6;
        let expect = 1.0e4 * gr.sewer_eur_per_person / 1.0e6 + renewal;
        assert!((g.eligible_meur - expect).abs() < 1e-9);
        assert!((g.committed_meur - rate * expect).abs() < 1e-9);
        // The commitment is spread: the outstanding sum grows by it less what was paid.
        let after = st.grants.outstanding_meur();
        assert!((after - (before + g.committed_meur - g.payout_meur)).abs() < 1e-9);
        let n = (gr.payout_years * 4.0).round() as usize;
        assert_eq!(st.grants.schedule.len(), n);
        // Payouts of all commitments add up to the commitments.
        let mut paid = first.payout_meur + g.payout_meur;
        let committed = first.committed_meur + g.committed_meur;
        for _ in 0..n + 1 {
            let mut idle = s.clone();
            idle.costs = Default::default();
            // No network, so no renewal.
            (st.grants.supply_connected, st.grants.sewer_connected) = (0.0, 0.0);
            paid += step_grants(&cfg, &mut st, &idle).payout_meur;
        }
        assert!((paid - committed).abs() < 1e-9, "{paid} vs {committed}");
    }

    /// Capacity added by the municipal works is eligible investment: the commitment grows by
    /// rate x unit cost x added capacity, and nothing added costs nothing.
    #[test]
    fn works_growth_raises_the_grants_commitment() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.season = 40;
        let rate = grant_rate(&cfg, &st);
        assert!(rate > 0.0);
        let mut s = summary();
        s.costs.works_grown_m3d = 4.0e6;
        let still = step_grants(&cfg, &mut st, &s);
        assert_eq!(still.works_eligible_meur, 0.0);
        let mut st2 = st.clone();
        let rest = step_grants(&cfg, &mut st2, &s);
        assert_eq!(rest.works_eligible_meur, 0.0);
        s.costs.works_added_m3d = 2.0e5;
        let grown = step_grants(&cfg, &mut st, &s);
        let unit = cfg.rules.grants.works_eur_per_m3d;
        assert!(unit > 0.0);
        let extra = 2.0e5 * unit / 1.0e6;
        assert!((grown.works_eligible_meur - extra).abs() < 1e-9);
        assert!((grown.eligible_meur - rest.eligible_meur - extra).abs() < 1e-9);
        assert!((grown.committed_meur - rest.committed_meur - rate * extra).abs() < 1e-9);
        assert!((st.grants.works_added_total_m3d - 2.0e5).abs() < 1e-9);
        // The extra commitment is paid out over the payout years, like the connections.
        let n = (cfg.rules.grants.payout_years * 4.0).round();
        assert!(
            (st.grants.outstanding_meur() - st2.grants.outstanding_meur() - rate * extra).abs()
                < 1e-9
        );
        assert!((st.grants.schedule[0] - st2.grants.schedule[0] - rate * extra / n).abs() < 1e-9);
    }

    /// The operating cost follows the capacity added since the start; without growth it is zero.
    #[test]
    fn works_operation_scales_with_the_grown_capacity() {
        let cfg = test_config();
        let mut s = summary();
        assert_eq!(works_opex_meur(&cfg, &s), 0.0);
        s.costs.works_grown_m3d = 1.0e6;
        let one = works_opex_meur(&cfg, &s);
        let n = &cfg.rules.network;
        assert!(n.works_eur_per_m3d_year > 0.0);
        assert!((one - 1.0e6 * n.works_eur_per_m3d_year / 4.0 / 1.0e6).abs() < 1e-9);
        s.costs.works_grown_m3d = 3.0e6;
        assert!((works_opex_meur(&cfg, &s) - 3.0 * one).abs() < 1e-9);
        // River water pays its treatment without any growth.
        s.costs.works_grown_m3d = 0.0;
        s.costs.surface_treatment_usd = 2.0e6;
        assert!((works_opex_meur(&cfg, &s) - 2.0 * n.surface_treatment_eur_per_usd).abs() < 1e-9);
        assert!(n.surface_treatment_eur_per_usd > 0.0);
        s.costs.surface_treatment_usd = 0.0;
        // Growth alone (the capacity added) does not enter the operating cost line.
        s.costs.works_grown_m3d = 0.0;
        s.costs.works_added_m3d = 1.0e6;
        assert_eq!(works_opex_meur(&cfg, &s), 0.0);
    }

    #[test]
    fn higher_grants_speed_up_connection_and_cost_more() {
        let cfg = test_config();
        let mut base = CountryState::new(&cfg, 1);
        base.season = 40;
        assert!((connection_pace(&cfg, &base) - 1.0).abs() < 1e-12);
        let mut more = base.clone();
        more.policies
            .iter_mut()
            .find(|p| p.id == "municipal_grants")
            .unwrap()
            .level = 0.1;
        assert!(grant_rate(&cfg, &more) > grant_rate(&cfg, &base));
        assert!(connection_pace(&cfg, &more) > 1.0);
        let s = summary();
        let (mut a, mut b) = (base.clone(), more.clone());
        step_grants(&cfg, &mut a, &s);
        step_grants(&cfg, &mut b, &s);
        assert!(b.grants.lead_years > a.grants.lead_years);
        assert!(b.grants.outstanding_meur() > a.grants.outstanding_meur());
    }

    #[test]
    fn administration_grows_with_stations_and_laws() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let mut s = summary();
        let a0 = administration(&cfg, &st, &s);
        assert!(a0.base > 0.0 && a0.stations == 0.0);
        s.costs.stations = vec![("stream_gauge".into(), 100.0)];
        let a1 = administration(&cfg, &st, &s);
        let per = station_eur_year(&cfg, "stream_gauge");
        assert!((a1.stations - 100.0 * per / 4.0 / 1.0e6).abs() < 1e-12);
        st.policies
            .iter_mut()
            .find(|p| p.id == "pumping_quota")
            .unwrap()
            .level = 0.5;
        assert_eq!(
            laws_in_force(&cfg, &st),
            laws_in_force(&cfg, &CountryState::new(&cfg, 1)) + 1
        );
        assert!(administration(&cfg, &st, &s).laws > a1.laws);
    }

    #[test]
    fn research_staff_is_paid_per_owned_node() {
        let cfg = test_config();
        let mut s = summary();
        assert_eq!(research_staff_meur(&cfg, &s), 0.0);
        s.costs.research_nodes = vec![("nmhs".into(), 2), ("surface_water_mapping".into(), 3)];
        let expect = (research_node_meur_year(&cfg, "nmhs", 2)
            + research_node_meur_year(&cfg, "surface_water_mapping", 3))
            / 4.0;
        assert!(expect > 0.0);
        assert!((research_staff_meur(&cfg, &s) - expect).abs() < 1e-12);
        // Model operation and services cost more than satellite data.
        assert!(
            research_node_meur_year(&cfg, "nmhs", 2)
                > research_node_meur_year(&cfg, "surface_water_mapping", 3)
        );
    }

    #[test]
    fn outbreak_response_scales_with_cases_and_detection_lowers_it() {
        let cfg = test_config();
        let mut s = summary();
        assert_eq!(outbreak_response_meur(&cfg, &s), 0.0);
        s.costs.waterborne_cases = 1.0e4;
        let c1 = outbreak_response_meur(&cfg, &s);
        s.costs.waterborne_cases = 2.0e4;
        let c2 = outbreak_response_meur(&cfg, &s);
        assert!(c1 > 0.0 && (c2 - 2.0 * c1).abs() < 1e-9);
        s.health.cholera_cases = 100.0;
        let c3 = outbreak_response_meur(&cfg, &s);
        assert!(c3 > c2);
        s.costs.research_nodes = vec![
            ("water_quality_lab".into(), 2),
            ("health_surveillance".into(), 2),
        ];
        let c4 = outbreak_response_meur(&cfg, &s);
        assert!(c4 < c3 && c4 > 0.0);
    }

    #[test]
    fn gumbel_fit_and_return_periods_are_consistent() {
        let g =
            FloodFrequency::fit_moments(&[100.0, 120.0, 90.0, 150.0, 110.0, 200.0, 95.0]).unwrap();
        for t in [2.0, 10.0, 30.0, 100.0, 300.0] {
            let q = g.quantile(t);
            assert!((g.return_period(q) - t).abs() / t < 1e-9, "{t}");
        }
        // Median of the annual maximum: return period 2 at loc - scale * ln(ln 2).
        assert!((g.quantile(2.0) - (g.loc - g.scale * (2f64.ln()).ln())).abs() < 1e-9);
        assert!(FloodFrequency::fit_moments(&[1.0]).is_none());
    }

    #[test]
    fn exposure_and_depth_damage_follow_their_tables() {
        let cfg = test_config();
        let f = &cfg.rules.flood;
        for p in &f.exposure {
            assert!((exposure_share(&cfg, p[0]) - p[1]).abs() < 1e-12);
        }
        assert!(exposure_share(&cfg, 50.0) > exposure_share(&cfg, 30.0));
        assert_eq!(depth_damage(&cfg, 0.0), 0.0);
        for p in &f.depth_damage {
            assert!((depth_damage(&cfg, p[0]) - p[1]).abs() < 1e-12);
        }
        assert!(
            depth_damage(&cfg, 0.25) > 0.0 && depth_damage(&cfg, 0.25) < depth_damage(&cfg, 0.5)
        );
    }

    fn site(peak: f64, protection_years: f64) -> FloodSite {
        let g = FloodFrequency {
            loc: 100.0,
            scale: 40.0,
            shape: 0.0,
        };
        FloodSite {
            unit: 0,
            peak_m3s: peak,
            annual_max: g,
            protection_m3s: g.quantile(protection_years),
            people: 1.0e6,
            ..FloodSite::default()
        }
    }

    /// GDP of a test season, million EUR a year.
    const GDP: f64 = 300_000.0;

    /// A site on flood maps: 100,000 people of the unit, protection 30 years, levees to 100
    /// years over `cover`.
    fn mapped_site(cfg: &Config, years: f64, cover: f64) -> FloodSite {
        let maps = crate::flood_maps::FloodMaps::parse(
            "unit,return_years,area_km2,depth_m,people_share,damage_m2_residential,damage_m2_agriculture\n\
             0,10,1,0.5,0.01,10000,1e6\n0,100,4,1.0,0.05,80000,4e6\n0,500,6,1.5,0.08,150000,6e6\n",
            1,
        )
        .unwrap();
        let g = site(0.0, 30.0).annual_max;
        FloodSite {
            unit: 0,
            peak_m3s: g.quantile(years),
            annual_max: g,
            protection_m3s: g.quantile(30.0),
            people: 1.0e5,
            base_years: 30.0,
            design_years: 100.0,
            cover,
            scale: 1.0,
            mapped: Some(maps.event(cfg, 0, years)),
        }
    }

    #[test]
    fn mapped_damage_follows_the_footprint_and_the_asset_values() {
        let cfg = test_config();
        assert_eq!(
            flood_damage(&cfg, &mapped_site(&cfg, 20.0, 0.0), GDP).damage_meur,
            0.0,
            "below the protection"
        );
        let d = flood_damage(&cfg, &mapped_site(&cfg, 100.0, 0.0), GDP);
        let values = |c: &str| crate::flood_maps::max_damage_eur_m2(&cfg, c).unwrap();
        let reference = (80_000.0 * values("residential") + 4.0e6 * values("agriculture")) / 1e6;
        let wealth = crate::flood_maps::wealth_factor(&cfg, GDP);
        assert!((d.damage_meur - reference * wealth).abs() < 1e-9 * reference);
        assert!((d.people - 5_000.0).abs() < 1e-6);
        assert!((d.fund_meur - d.damage_meur * cfg.rules.flood.fund_share).abs() < 1e-12);
        assert_eq!(d.depth_m, 1.0);
        // Twice the GDP, twice the assets.
        let rich = flood_damage(&cfg, &mapped_site(&cfg, 100.0, 0.0), 2.0 * GDP);
        assert!((rich.damage_meur - 2.0 * d.damage_meur).abs() < 1e-9 * d.damage_meur);
        // A larger flood floods more.
        let big = flood_damage(&cfg, &mapped_site(&cfg, 300.0, 0.0), GDP);
        assert!(big.damage_meur > d.damage_meur && big.people > d.people);
    }

    /// Levees to the design return period keep their share of the unit dry below it and protect
    /// nothing above it; a lower peak (a polder, a reservoir, a reconnected floodplain upstream)
    /// floods a smaller footprint.
    #[test]
    fn levees_and_lower_peaks_reduce_the_mapped_damage() {
        let cfg = test_config();
        let open = flood_damage(&cfg, &mapped_site(&cfg, 80.0, 0.0), GDP).damage_meur;
        let half = flood_damage(&cfg, &mapped_site(&cfg, 80.0, 0.5), GDP).damage_meur;
        let full = flood_damage(&cfg, &mapped_site(&cfg, 80.0, 1.0), GDP).damage_meur;
        assert!(open > 0.0 && (half - 0.5 * open).abs() < 1e-9 * open && full == 0.0);
        let over = flood_damage(&cfg, &mapped_site(&cfg, 150.0, 1.0), GDP).damage_meur;
        let over_open = flood_damage(&cfg, &mapped_site(&cfg, 150.0, 0.0), GDP).damage_meur;
        assert!(over > 0.0 && (over - over_open).abs() < 1e-9 * over);
        let lower = flood_damage(&cfg, &mapped_site(&cfg, 50.0, 0.0), GDP).damage_meur;
        assert!(lower < open && lower > 0.0);
    }

    #[test]
    fn no_damage_below_the_protection_and_rising_above_it() {
        let cfg = test_config();
        let g = site(0.0, 30.0).annual_max;
        assert_eq!(
            flood_damage(&cfg, &site(g.quantile(20.0), 30.0), GDP).damage_meur,
            0.0
        );
        let mut last = 0.0;
        for t in [40.0, 100.0, 300.0, 1000.0] {
            let d = flood_damage(&cfg, &site(g.quantile(t), 30.0), GDP);
            assert!(d.damage_meur > last, "{t}: {d:?}");
            assert!((d.fund_meur - d.damage_meur * cfg.rules.flood.fund_share).abs() < 1e-9);
            assert!((d.return_years - t).abs() / t < 1e-6);
            last = d.damage_meur;
        }
    }

    /// Prevention: the same peak against protection to the design return period, or a lower
    /// peak (a reservoir upstream), gives less damage.
    #[test]
    fn protection_and_lower_peaks_reduce_flood_damage() {
        let cfg = test_config();
        let g = site(0.0, 30.0).annual_max;
        let peak = g.quantile(150.0);
        let open = flood_damage(&cfg, &site(peak, 30.0), GDP);
        let protected = flood_damage(&cfg, &site(peak, cfg.rules.flood.design_return_years), GDP);
        let attenuated = flood_damage(&cfg, &site(0.8 * peak, 30.0), GDP);
        assert!(open.damage_meur > 0.0);
        assert!(protected.damage_meur < open.damage_meur);
        assert!(attenuated.damage_meur < open.damage_meur);
        // Half-covered protection lies between.
        let half = FloodSite {
            protection_m3s: protection_m3s(&g, 30.0, cfg.rules.flood.design_return_years, 0.5),
            ..site(peak, 30.0)
        };
        let h = flood_damage(&cfg, &half, GDP).damage_meur;
        assert!(h < open.damage_meur && h > protected.damage_meur);
    }

    #[test]
    fn flood_scale_is_one_for_a_country_package() {
        let cfg = test_config();
        assert_eq!(flood_scale(&cfg, 1.0), 1.0);
        assert!(flood_scale(&cfg, 300.0) < 300.0 && flood_scale(&cfg, 300.0) > 1.0);
        let (pts, loss) = flood_effects(&cfg, 450.0, 45_000.0);
        assert!(pts < 0.0 && loss > 0.0);
        let (cap, _) = flood_effects(&cfg, 1.0e9, 45_000.0);
        assert!((cap + cfg.rules.flood.approval_cap).abs() < 1e-12);
    }

    #[test]
    fn drought_response_counts_water_lost_to_dry_sources_only() {
        let cfg = test_config();
        let mut s = summary();
        assert_eq!(drought_response_meur(&cfg, &s), 0.0);
        let lost = |kind, sector| ReasonVolume {
            sector,
            kind,
            shortage_m3: 1.0e7,
        };
        // A full intake is missing infrastructure, not a drought.
        s.reasons
            .push(lost(ReasonKind::SourceCapacity, Sector::Household));
        assert_eq!(drought_response_meur(&cfg, &s), 0.0);
        s.reasons
            .push(lost(ReasonKind::SourceDry, Sector::Industry));
        let works = drought_response_meur(&cfg, &s);
        let d = &cfg.rules.drought_response;
        assert!((works - 1.0e7 * d.works_eur_m3 / 1.0e6).abs() < 1e-9);
        s.reasons
            .push(lost(ReasonKind::SourceDry, Sector::Household));
        let both = drought_response_meur(&cfg, &s);
        let tanker = d.tanker_share * 1.0e7 * d.tanker_eur_m3 / 1.0e6;
        assert!((both - works - tanker - 1.0e7 * d.works_eur_m3 / 1.0e6).abs() < 1e-9);
        // Farm shortages are agricultural losses of the economy, not fund costs.
        let mut farm = summary();
        farm.reasons
            .push(lost(ReasonKind::SourceDry, Sector::Agriculture));
        assert_eq!(drought_response_meur(&cfg, &farm), 0.0);
    }
}
