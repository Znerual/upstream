//! Infrastructure projects: construction, operation, maintenance, decay and retirement.
//!
//! Each order buys `units` of a project type (see `regions/common/projects.toml`). Capex is
//! paid in equal parts over the build time. A project works at capacity `units * unit_size *
//! condition`. Condition falls by `decay_per_season * (1 - maintenance_level)` per season, so
//! full maintenance (which costs `capex * upkeep_frac_year / 4` per season) holds it; past the
//! lifetime condition is capped at 0.5, decays at twice the rate whatever the maintenance, and
//! the asset retires when it reaches 0. Operating cost is `capex * opex_frac_year / 4` per season.
//! With the economic model on, all three costs follow its prices after the record
//! (`economy2::work_costs`); the table holds the prices of 2020.

use crate::data::{Config, InitialProject, ProjectDef, ProjectKind};
use crate::economy2::work_costs::{WorkPrice, WorkPrices};
use crate::state::{CountryState, ProjectInstance, ProjectPhase, SEASONS_PER_YEAR};

/// A request to build.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildOrder {
    pub project: String,
    pub units: f64,
    /// Length for `per_100km` projects (pipelines), km.
    pub length_km: f64,
    /// Neighbour id for a border monitoring station.
    pub site: String,
}

/// Capital cost of `units` of a project, million EUR.
pub fn capex_meur(def: &ProjectDef, units: f64, length_km: f64) -> f64 {
    let len = if def.per_100km {
        length_km / 100.0
    } else {
        1.0
    };
    units * def.capex_meur_per_unit * len
}

fn capex_of(def: &ProjectDef, p: &ProjectInstance) -> f64 {
    capex_meur(def, p.units, p.length_km)
}

/// Add a project present at the start (operating, given condition).
pub fn add_initial(cfg: &Config, st: &mut CountryState, ip: &InitialProject) {
    let uid = st.next_uid;
    st.next_uid += 1;
    st.projects.push(ProjectInstance {
        uid,
        def: ip.id.clone(),
        units: ip.units,
        length_km: if cfg.project(&ip.id).is_some_and(|d| d.per_100km) {
            100.0
        } else {
            0.0
        },
        site: ip.site.clone(),
        phase: ProjectPhase::Operating,
        age_seasons: 0,
        condition: ip.condition,
    });
}

/// Start construction; returns the uid.
pub fn start(cfg: &Config, st: &mut CountryState, order: &BuildOrder) -> Result<u32, String> {
    let def = cfg
        .project(&order.project)
        .ok_or_else(|| format!("unknown project {}", order.project))?;
    if order.units <= 0.0 {
        return Err("units must be positive".into());
    }
    if def.per_100km && order.length_km <= 0.0 {
        return Err("length required".into());
    }
    if def.kind == ProjectKind::Monitoring
        && !order.site.is_empty()
        && cfg.neighbour(&order.site).is_none()
    {
        return Err(format!("unknown site {}", order.site));
    }
    let uid = st.next_uid;
    st.next_uid += 1;
    st.projects.push(ProjectInstance {
        uid,
        def: def.id.clone(),
        units: order.units,
        length_km: order.length_km,
        site: order.site.clone(),
        phase: ProjectPhase::Building {
            seasons_left: def.build_seasons.max(1),
        },
        age_seasons: 0,
        condition: 1.0,
    });
    Ok(uid)
}

/// Decommission a project (no refund).
pub fn decommission(st: &mut CountryState, uid: u32) -> Result<(), String> {
    let n = st.projects.len();
    st.projects.retain(|p| p.uid != uid);
    if st.projects.len() == n {
        Err(format!("no project {uid}"))
    } else {
        Ok(())
    }
}

/// Costs and changes of one season of projects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectsStep {
    pub construction_meur: f64,
    /// Construction at the prices of 2020: what is built, not what it costs.
    pub built_meur: f64,
    pub opex_meur: f64,
    pub maintenance_meur: f64,
    pub completed: Vec<String>,
    pub retired: Vec<String>,
}

/// Advance all projects one season. When `stalled` (fiscal limit), construction neither
/// progresses nor costs money.
pub fn step(cfg: &Config, st: &mut CountryState, stalled: bool) -> ProjectsStep {
    let m = st.maintenance_level.clamp(0.0, 1.0);
    let mut out = ProjectsStep::default();
    let prices = WorkPrices::new(cfg, st);
    for p in &mut st.projects {
        let Some(def) = cfg.project(&p.def) else {
            continue;
        };
        let capex = capex_of(def, p);
        let price = prices.map_or(WorkPrice::BASE, |x| x.of(&def.id));
        match &mut p.phase {
            ProjectPhase::Building { seasons_left } => {
                if stalled {
                    continue;
                }
                let built = capex / f64::from(def.build_seasons.max(1));
                out.built_meur += built;
                out.construction_meur += built * price.building;
                *seasons_left -= 1;
                if *seasons_left == 0 {
                    p.phase = ProjectPhase::Operating;
                    p.age_seasons = 0;
                    out.completed.push(p.def.clone());
                }
            }
            ProjectPhase::Operating => {
                p.age_seasons += 1;
                out.opex_meur +=
                    capex * def.opex_frac_year / f64::from(SEASONS_PER_YEAR) * price.operation;
                out.maintenance_meur += capex * def.upkeep_frac_year / f64::from(SEASONS_PER_YEAR)
                    * m
                    * price.maintenance;
                let old = p.age_seasons > def.lifetime_years * SEASONS_PER_YEAR;
                if old {
                    p.condition = p.condition.min(0.5) - 2.0 * def.decay_per_season;
                } else {
                    p.condition -= def.decay_per_season * (1.0 - m);
                }
                p.condition = p.condition.max(0.0);
            }
        }
    }
    let before: Vec<(u32, String)> = st.projects.iter().map(|p| (p.uid, p.def.clone())).collect();
    st.projects
        .retain(|p| !(p.phase == ProjectPhase::Operating && p.condition <= 0.0));
    for (uid, d) in before {
        if !st.projects.iter().any(|p| p.uid == uid) {
            out.retired.push(d);
        }
    }
    out
}

/// Capacity of the operating infrastructure after condition.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CapacityTotals {
    pub reservoir_m3: f64,
    pub well_m3d: f64,
    pub treatment_m3d: f64,
    pub wastewater_m3d: f64,
    pub pipeline_m3d: f64,
    pub desalination_m3d: f64,
    /// Protected persons (flood protection, after condition).
    pub protected_persons: f64,
    pub monitoring_stations: f64,
    /// Hydropower plants and pumped storage the player built, MW (after condition).
    pub hydropower_mw: f64,
    pub pumped_storage_mw: f64,
    /// Neighbour ids covered by an operating border station with condition above 0.3
    /// (empty string = interior station).
    pub monitored_sites: Vec<String>,
}

pub fn capacity_totals(cfg: &Config, st: &CountryState) -> CapacityTotals {
    let mut t = CapacityTotals::default();
    for p in &st.projects {
        if p.phase != ProjectPhase::Operating {
            continue;
        }
        let Some(def) = cfg.project(&p.def) else {
            continue;
        };
        let cap = p.units * def.unit_size * p.condition;
        match def.kind {
            ProjectKind::Reservoir => t.reservoir_m3 += cap,
            ProjectKind::Well => t.well_m3d += cap,
            ProjectKind::TreatmentPlant => t.treatment_m3d += cap,
            ProjectKind::WastewaterPlant => t.wastewater_m3d += cap,
            ProjectKind::Pipeline => t.pipeline_m3d += cap,
            ProjectKind::Desalination => t.desalination_m3d += cap,
            ProjectKind::FloodProtection => t.protected_persons += cap,
            ProjectKind::Landscape | ProjectKind::PowerPark => {}
            ProjectKind::Hydropower => t.hydropower_mw += cap,
            ProjectKind::PumpedStorage => t.pumped_storage_mw += cap,
            ProjectKind::Monitoring => {
                t.monitoring_stations += cap;
                if p.condition > 0.3 && !t.monitored_sites.contains(&p.site) {
                    t.monitored_sites.push(p.site.clone());
                }
            }
        }
    }
    t
}

/// Capex-weighted mean condition of operating assets (1 when there are none).
pub fn mean_condition(cfg: &Config, st: &CountryState) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for p in &st.projects {
        if p.phase != ProjectPhase::Operating {
            continue;
        }
        if let Some(def) = cfg.project(&p.def) {
            let w = capex_of(def, p).max(1e-9);
            num += w * p.condition;
            den += w;
        }
    }
    if den > 0.0 { num / den } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    fn order(p: &str, units: f64) -> BuildOrder {
        BuildOrder {
            project: p.into(),
            units,
            length_km: 50.0,
            site: String::new(),
        }
    }

    #[test]
    fn build_time_cost_and_capacity() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        start(&cfg, &mut st, &order("treatment_plant", 2.0)).unwrap();
        let def = cfg.project("treatment_plant").unwrap();
        let mut spent = 0.0;
        for i in 0..def.build_seasons {
            assert_eq!(capacity_totals(&cfg, &st).treatment_m3d, 0.0);
            let s = step(&cfg, &mut st, false);
            spent += s.construction_meur;
            assert_eq!(s.completed.len(), usize::from(i + 1 == def.build_seasons));
        }
        assert!((spent - capex_meur(def, 2.0, 0.0)).abs() < 1e-9);
        assert_eq!(
            capacity_totals(&cfg, &st).treatment_m3d,
            2.0 * def.unit_size
        );
    }

    #[test]
    fn pipeline_capex_scales_with_length() {
        let cfg = test_config();
        let d = cfg.project("pipeline").unwrap();
        assert!((capex_meur(d, 1.0, 200.0) - 2.0 * capex_meur(d, 1.0, 100.0)).abs() < 1e-12);
        let mut st = CountryState::new(&cfg, 1);
        let mut o = order("pipeline", 1.0);
        o.length_km = 0.0;
        assert!(start(&cfg, &mut st, &o).is_err());
    }

    #[test]
    fn decay_without_maintenance_and_hold_with_it() {
        let cfg = test_config();
        let mut a = CountryState::new(&cfg, 1);
        a.projects.clear();
        let mut b = a.clone();
        for s in [&mut a, &mut b] {
            let uid = start(&cfg, s, &order("well", 1.0)).unwrap();
            for _ in 0..2 {
                step(&cfg, s, false);
            }
            assert!(
                s.projects
                    .iter()
                    .any(|p| p.uid == uid && p.phase == ProjectPhase::Operating)
            );
        }
        a.maintenance_level = 0.0;
        b.maintenance_level = 1.0;
        let (mut ma, mut mb) = (0.0, 0.0);
        for _ in 0..20 {
            ma += step(&cfg, &mut a, false).maintenance_meur;
            mb += step(&cfg, &mut b, false).maintenance_meur;
        }
        assert_eq!(ma, 0.0);
        assert!(mb > 0.0);
        assert!(a.projects[0].condition < 0.8);
        assert!((b.projects[0].condition - 1.0).abs() < 1e-12);
        assert!(capacity_totals(&cfg, &a).well_m3d < capacity_totals(&cfg, &b).well_m3d);
        assert!(mean_condition(&cfg, &a) < mean_condition(&cfg, &b));
    }

    #[test]
    fn old_assets_retire_even_with_maintenance() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        st.projects.clear();
        st.maintenance_level = 1.0;
        let def = cfg.project("well").unwrap();
        start(&cfg, &mut st, &order("well", 1.0)).unwrap();
        let mut retired = false;
        for _ in 0..(def.build_seasons + def.lifetime_years * 4 + 200) {
            retired |= !step(&cfg, &mut st, false).retired.is_empty();
        }
        assert!(retired && st.projects.is_empty());
    }

    #[test]
    fn stalled_construction_costs_nothing() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        start(&cfg, &mut st, &order("reservoir", 1.0)).unwrap();
        let s = step(&cfg, &mut st, true);
        assert_eq!(s.construction_meur, 0.0);
    }

    #[test]
    fn monitoring_sites_are_reported() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let mut o = order("monitoring", 1.0);
        o.site = "germany".into();
        start(&cfg, &mut st, &o).unwrap();
        step(&cfg, &mut st, false);
        assert!(
            capacity_totals(&cfg, &st)
                .monitored_sites
                .contains(&"germany".to_string())
        );
        o.site = "atlantis".into();
        assert!(start(&cfg, &mut st, &o).is_err());
    }
}
