//! Managed aquifer recharge in the game (roadmap item 20, `docs/modules/managed-recharge.md`):
//! infiltration basins on the river's surplus, injection wells for treated wastewater and bank
//! filtration wells, as build actions. Their capacities enter the basin's
//! [`RechargeLayer`] every season ([`sync_recharge`]); the inspector of the groundwater view
//! shows them and the chart of the water they put into the aquifer each season.

use upstream_sim::basin::Basin;
use upstream_sim::managed_recharge::{RechargeLayer, RechargeParams, RechargeSite};

use super::{Action, Campaign};
use crate::game::Game;
use crate::water::Infrastructure;

/// The three kinds of works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RechargeKind {
    /// Infiltration basins fed by the river's flow above the threshold.
    Basin,
    /// Injection wells fed by treated wastewater.
    Injection,
    /// Wells beside the river that draw part of their water through the riverbed.
    Bank,
}

impl RechargeKind {
    /// Tool and project id.
    pub fn id(self) -> &'static str {
        match self {
            Self::Basin => "infiltration_basin",
            Self::Injection => "injection_well",
            Self::Bank => "bank_filtration",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "infiltration_basin" => Some(Self::Basin),
            "injection_well" => Some(Self::Injection),
            "bank_filtration" => Some(Self::Bank),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Basin => "Infiltration basins",
            Self::Injection => "Injection wells",
            Self::Bank => "Bank filtration",
        }
    }
}

/// Adds the capacity of one work to the sites of the units.
pub fn add_site(sites: &mut [RechargeSite], unit: usize, kind: RechargeKind, m3d: f64) {
    let Some(s) = sites.get_mut(unit) else {
        return;
    };
    match kind {
        RechargeKind::Basin => s.basin_m3d += m3d,
        RechargeKind::Injection => s.injection_m3d += m3d,
        RechargeKind::Bank => s.bank_m3d += m3d,
    }
}

/// Puts the works of `infra` into the basin's recharge layer (created with the first works) and
/// the mean flows of the reaches for the basins' thresholds.
pub fn sync_recharge(
    basin: &mut Basin,
    infra: &Infrastructure,
    mean_outflow_m3s: &[f64],
    params: &RechargeParams,
) {
    let any = infra.recharge.iter().any(|s| !s.is_empty());
    if basin.managed_recharge.is_none() {
        if !any {
            return;
        }
        basin.managed_recharge = Some(RechargeLayer::new(params.clone(), infra.recharge.len()));
    }
    if let Some(layer) = basin.managed_recharge.as_mut() {
        layer.sites.clone_from(&infra.recharge);
        layer.mean_flow_m3d = mean_outflow_m3s.iter().map(|q| q * 86_400.0).collect();
    }
}

impl Campaign {
    /// Capacity of works of `kind` in `unit` built or ordered, m3/day.
    fn recharge_committed(&self, committed: &[Action], unit: usize, kind: RechargeKind) -> f64 {
        committed
            .iter()
            .map(|a| match a {
                Action::Recharge {
                    unit: u,
                    kind: k,
                    capacity_m3d,
                } if *u == unit && *k == kind => *capacity_m3d,
                _ => 0.0,
            })
            .sum()
    }

    /// Effluent of the wastewater plants of `unit`, m3/day (0 without plants).
    fn effluent_m3d(&self, game: &Game, unit: usize) -> f64 {
        game.landscape
            .as_ref()
            .and_then(|l| l.quality.as_ref())
            .and_then(|q| q.plant_summary(unit))
            .map_or(0.0, |(people, _)| {
                people * self.scape.recharge.effluent_m3_per_person_day
            })
    }

    /// Checks an order of managed recharge and returns the sentence of its effect.
    pub(super) fn quote_recharge(
        &self,
        game: &Game,
        unit: usize,
        kind: RechargeKind,
        capacity_m3d: f64,
        committed: &[Action],
    ) -> Result<String, String> {
        let p = &self.scape.recharge;
        if capacity_m3d <= 0.0 {
            return Err("capacity must be positive".into());
        }
        let basin = game.basin();
        if basin.aquifer.is_none() {
            return Err("this region has no aquifer model to recharge".into());
        }
        let karst = basin.karst.as_ref().map_or(0.0, |k| k.fraction[unit]);
        if karst > 0.8 {
            return Err(
                "the unit is karst: water put underground runs off through the conduits".into(),
            );
        }
        let existing = self.recharge_committed(committed, unit, kind);
        let mean_m3d = self.mean_outflow_m3s[unit] * 86_400.0;
        match kind {
            RechargeKind::Basin | RechargeKind::Bank => {
                let limit = p.max_share_of_mean_flow * mean_m3d;
                if existing + capacity_m3d > limit {
                    return Err(format!(
                        "the river of this unit carries {mean_m3d:.0} m3/day on average; {} may take at most {limit:.0} m3/day ({existing:.0} are built or ordered)",
                        kind.name().to_lowercase()
                    ));
                }
            }
            RechargeKind::Injection => {
                let effluent = self.effluent_m3d(game, unit);
                if effluent <= 0.0 {
                    return Err("injection wells need a wastewater plant in the unit".into());
                }
                if existing + capacity_m3d > effluent {
                    return Err(format!(
                        "the plants of this unit release about {effluent:.0} m3/day of treated wastewater ({existing:.0} are injected or ordered)"
                    ));
                }
            }
        }
        Ok(match kind {
            RechargeKind::Basin => {
                let area_ha = capacity_m3d / p.basin_clean_rate_m_d / 1.0e4;
                format!(
                    "Basins of about {area_ha:.1} ha behind a settling pond take up to {capacity_m3d:.0} m3/day of the river's flow above {:.1} m3/s into the aquifer; they clog with the river's mud and are dried and cleaned when the infiltration has halved, so over a year of surplus they take about {:.0} m3 (Bouwer 2002)",
                    p.basin_threshold_of_mean * mean_m3d / 86_400.0,
                    0.36 * capacity_m3d * 365.0,
                )
            }
            RechargeKind::Injection => format!(
                "Injects up to {capacity_m3d:.0} m3/day of the unit's treated wastewater ({:.0} mg/L nitrate, counted as nitrogen) into the aquifer; the wells clog and are redeveloped every spring",
                p.injection_nitrate_n_mg_l
            ),
            RechargeKind::Bank => format!(
                "Wells beside the river raise the unit's pumping capacity by {capacity_m3d:.0} m3/day; about {:.0} % of what they pump is river water filtered through the riverbed, so the aquifer falls less (less as the riverbed silts up, until a flood scours it)",
                100.0 * p.bank_share
            ),
        })
    }

    /// Every season before the simulation: the works into the basin and, from the second season
    /// on, the water they put into the aquifer in the season played.
    pub(super) fn apply_recharge(&mut self, game: &mut Game, infra: &Infrastructure) {
        let params = self.scape.recharge.clone();
        sync_recharge(game.basin_mut(), infra, &self.mean_outflow_m3s, &params);
        let date = game.current_date();
        let Some(layer) = game.basin().managed_recharge.as_ref() else {
            return;
        };
        let totals: Vec<[f64; 3]> = layer
            .recharged_m3
            .iter()
            .map(|r| [r.basin, r.injection, r.bank])
            .collect();
        if self.recharge_totals.len() == totals.len()
            && let Some(d) = date
        {
            let t = f64::from(d.year) + f64::from(d.day_of_year()) / 365.25 - 0.25;
            let season: Vec<[f64; 3]> = totals
                .iter()
                .zip(&self.recharge_totals)
                .map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]])
                .collect();
            self.recharge_history.push((t, season));
        }
        self.recharge_totals = totals;
    }

    /// Water the works of `unit` put into the aquifer per season played: (decimal year of the
    /// season's start, [basins, injection, bank filtrate] in m3).
    pub fn recharge_history(&self, unit: usize) -> Vec<(f64, [f64; 3])> {
        self.recharge_history
            .iter()
            .filter_map(|(t, v)| v.get(unit).map(|x| (*t, *x)))
            .collect()
    }
}
