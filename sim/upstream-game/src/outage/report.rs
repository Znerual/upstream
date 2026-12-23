//! What was affected and why, as data. The explanation system (`docs/modules/explain.md`) can turn a
//! report into pages: cause, course of the restoration, one page per state, sectors and water.
//! The parts of [`StateReport::unserved_by`] and of [`EventReport::sectors`] with
//! [`EventReport::grid_losses_mwh`] both add up to the unserved energy of the event.

use super::consequence::{cost_eur_kwh, mean_duration_h, water_loss};
use super::params::{OutageParams, Tables};
use super::restore::{LIMITS, Limit, Origin, Restoration, Situation, StepKind};
use super::trigger::{Collapse, WeatherOutage};

/// What set the event off.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Trigger {
    Weather(WeatherOutage),
    Collapse(Collapse),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PlantOutcome {
    /// Gave the first voltage or joined a live state, hour of the event.
    Started { hour: usize },
    /// The reservoir held too little.
    EmptyReservoir,
    /// No attempt worked before the end of the event.
    Failed,
    /// Was not needed or did not get its turn.
    Idle,
}

/// A black-start plant in the restoration.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlantReport {
    pub id: String,
    pub state: usize,
    pub outcome: PlantOutcome,
    pub failed_starts: usize,
    pub generated_mwh: f64,
    /// States whose first voltage goes back to this plant.
    pub restored: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StateReport {
    pub state: usize,
    pub unserved_mwh: f64,
    /// Why, in the order of [`LIMITS`], MWh.
    pub unserved_by: Vec<(Limit, f64)>,
    /// Hour of the first voltage, its origin and the state it came through; `None`: never dark, or
    /// never reached.
    pub voltage: Option<(usize, Origin, Option<usize>)>,
    pub restored_h: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SectorReport {
    /// Index into [`Tables::sectors`].
    pub sector: usize,
    pub unserved_mwh: f64,
    pub cost_meur: f64,
}

/// A service that fails in a state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ServiceReport {
    /// Index into [`Tables::services`] (it holds the reason).
    pub service: usize,
    pub state: usize,
    pub after_h: f64,
    /// Share of the state without electricity at that hour.
    pub share: f64,
}

/// Water supply of a state in which a relevant share lost its normal supply.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WaterReport {
    pub state: usize,
    /// First hour with the reported share of people without normal supply.
    pub after_h: usize,
    pub worst_share: f64,
    pub worst_h: usize,
    /// Hour at which everyone has normal supply again.
    pub back_h: usize,
    /// Why: share of the people whose works cannot run 72 h without the grid.
    pub without_reserve: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EventReport {
    pub trigger: Trigger,
    /// Hour of the season.
    pub hour: usize,
    /// Hours until all load was served (or the end of the computed time).
    pub hours: usize,
    pub complete: bool,
    pub unserved_mwh: f64,
    pub cost_meur: f64,
    pub plants: Vec<PlantReport>,
    /// Affected states only.
    pub states: Vec<StateReport>,
    pub sectors: Vec<SectorReport>,
    pub grid_losses_mwh: f64,
    pub services: Vec<ServiceReport>,
    pub water: Vec<WaterReport>,
    /// Filled in by the caller that knows the waste water plants; missing without quality model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sewage: Option<SewageReport>,
}

/// Waste water that reached the rivers with less treatment than usual.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SewageReport {
    /// Persons connected to plants in the affected states, weighted by the share without electricity:
    /// person-days.
    pub person_days: f64,
    /// More than on normal days, tonnes: biochemical oxygen demand, nitrogen, phosphorus.
    pub bod_t: f64,
    pub nitrogen_t: f64,
    pub phosphorus_t: f64,
    /// Unit whose river took the largest rise of the oxygen demand, and the rise as mean of the day, mg/l.
    pub worst_unit: usize,
    pub worst_bod_mg_l: f64,
}

pub(super) fn report(
    p: &OutageParams,
    t: &Tables,
    trigger: Trigger,
    hour: usize,
    sit: &Situation,
    r: &Restoration,
    levers: impl Fn(usize) -> (f64, f64),
) -> EventReport {
    let mut states = Vec::new();
    let (mut services, mut water) = (Vec::new(), Vec::new());
    let mut sectors: Vec<SectorReport> = (0..t.sectors.len())
        .map(|sector| SectorReport {
            sector,
            unserved_mwh: 0.0,
            cost_meur: 0.0,
        })
        .collect();
    let threshold = p.report_share.value;
    for (s, c) in r.states.iter().enumerate() {
        let unserved = c.unserved_mwh();
        if unserved <= 0.0 {
            continue;
        }
        let voltage = r.steps.iter().find_map(|x| match &x.kind {
            StepKind::Voltage { origin, via } if x.state == s => {
                Some((x.hour, origin.clone(), *via))
            }
            _ => None,
        });
        let restored_h = r
            .steps
            .iter()
            .find(|x| x.state == s && x.kind == StepKind::Restored)
            .map(|x| x.hour);
        states.push(StateReport {
            state: s,
            unserved_mwh: unserved,
            unserved_by: LIMITS.into_iter().zip(c.unserved_by_mwh).collect(),
            voltage,
            restored_h,
        });
        let duration = mean_duration_h(c);
        for (k, x) in sectors.iter_mut().enumerate() {
            let mwh = unserved * t.states[s].sector_share[k];
            x.unserved_mwh += mwh;
            // EUR/kWh = 1000 EUR/MWh.
            x.cost_meur += mwh * cost_eur_kwh(&t.sectors[k], duration) * 1e-3;
        }
        for (k, x) in t.services.iter().enumerate() {
            let share = 1.0 - c.share(x.fails_after_h.ceil() as usize);
            if share >= threshold {
                services.push(ServiceReport {
                    service: k,
                    state: s,
                    after_h: x.fails_after_h,
                    share,
                });
            }
        }
        let (power, tank) = levers(s);
        let loss = water_loss(p, t.states[s].water_72h, power, tank, c);
        if let Some(after_h) = loss.iter().position(|x| *x >= threshold) {
            let (worst_h, worst_share) = loss
                .iter()
                .copied()
                .enumerate()
                .fold((0, 0.0), |a, x| if x.1 > a.1 { x } else { a });
            water.push(WaterReport {
                state: s,
                after_h,
                worst_share,
                worst_h,
                back_h: loss.len(),
                without_reserve: (1.0 - t.states[s].water_72h) * (1.0 - power),
            });
        }
    }
    let plants = sit
        .sources
        .iter()
        .zip(&r.sources)
        .enumerate()
        .map(|(i, (source, log))| {
            PlantReport {
            id: source.id.clone(),
            state: source.state,
            outcome: match log.started_h {
                Some(hour) => PlantOutcome::Started { hour },
                None if log.empty => PlantOutcome::EmptyReservoir,
                None if log.failed_starts > 0 => PlantOutcome::Failed,
                None => PlantOutcome::Idle,
            },
            failed_starts: log.failed_starts,
            generated_mwh: log.generated_mwh,
            restored: r
                .steps
                .iter()
                .filter(|x| {
                    matches!(&x.kind, StepKind::Voltage { origin: Origin::Plant(k), .. } if *k == i)
                })
                .map(|x| x.state)
                .collect(),
        }
        })
        .collect();
    let unserved_mwh = states.iter().map(|s| s.unserved_mwh).sum::<f64>();
    let in_sectors: f64 = sectors.iter().map(|s| s.unserved_mwh).sum();
    EventReport {
        trigger,
        hour,
        hours: r.hours,
        complete: r.complete,
        unserved_mwh,
        cost_meur: sectors.iter().map(|s| s.cost_meur).sum(),
        plants,
        states,
        sectors,
        grid_losses_mwh: unserved_mwh - in_sectors,
        services,
        water,
        sewage: None,
    }
}
