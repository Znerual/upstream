//! Recorded blackouts as plausibility check of [`super::restore`]: the event's own boundary conditions
//! and the load that was served. The files in `testdata/` say what is recorded and what is assumed.

use serde::Deserialize;

use super::params::{OutageParams, PlantKind};
use super::restore::{Border, Node, Profile, Restoration, Situation, Source, restore};

type Points = Vec<(f64, f64)>;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeRow {
    #[allow(dead_code)]
    name: String,
    load: Points,
    #[serde(default)]
    storage_mw: f64,
    #[serde(default)]
    storage_mwh: f64,
    thermal_mw: f64,
    #[serde(default)]
    border_mw: f64,
    /// Hour of the first voltage over the border.
    #[serde(default)]
    border_from_h: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TieRow {
    between: (usize, usize),
    mw: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRow {
    node: usize,
    kind: PlantKind,
    mw: f64,
    energy_mwh: f64,
}

/// Recorded course of the load of some nodes, by hours after the start.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measured {
    pub what: String,
    pub nodes: Vec<usize>,
    /// Share of the expected load, or MW.
    #[serde(default)]
    pub share: Points,
    #[serde(default)]
    pub mw: Points,
    pub unserved_gwh: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub name: String,
    node: Vec<NodeRow>,
    tie: Vec<TieRow>,
    source: Vec<SourceRow>,
    pub measured: Vec<Measured>,
}

pub const ITALY_2003: &str = include_str!("testdata/italy-2003.toml");
pub const IBERIA_2025: &str = include_str!("testdata/iberia-2025.toml");

fn between(points: &Points, x: f64) -> f64 {
    let k = points.partition_point(|q| q.0 <= x);
    if k == 0 {
        return points[0].1;
    }
    match points.get(k) {
        None => points[k - 1].1,
        Some(b) => {
            let a = points[k - 1];
            a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
        }
    }
}

impl Replay {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("replay: {e}"))
    }

    pub fn situation(&self) -> Situation {
        Situation {
            nodes: self
                .node
                .iter()
                .map(|n| Node {
                    load_mw: Profile((0..48).map(|h| between(&n.load, h as f64)).collect()),
                    thermal_mw: Profile::constant(n.thermal_mw),
                    storage_mw: n.storage_mw,
                    storage_mwh: n.storage_mwh,
                    borders: vec![Border {
                        neighbour: "abroad".into(),
                        mw: n.border_mw,
                        live_from_h: n.border_from_h,
                    }],
                    ..Default::default()
                })
                .collect(),
            ties: self
                .tie
                .iter()
                .map(|t| (t.between.0, t.between.1, t.mw))
                .collect(),
            sources: self
                .source
                .iter()
                .enumerate()
                .map(|(i, s)| Source {
                    id: i.to_string(),
                    state: s.node,
                    kind: s.kind,
                    mw: s.mw,
                    energy_mwh: s.energy_mwh,
                })
                .collect(),
            dark: vec![true; self.node.len()],
            damage: Vec::new(),
        }
    }

    /// Courses for the seeds `0..runs`.
    pub fn run(&self, p: &OutageParams, runs: u64) -> Vec<Restoration> {
        let sit = self.situation();
        (0..runs)
            .map(|k| {
                let mut seed = k;
                restore(p, &sit, &mut seed)
            })
            .collect()
    }
}

impl Measured {
    /// `(hour, recorded, modelled)`, the model as mean of the runs; both as share or both in MW.
    pub fn compare(&self, runs: &[Restoration]) -> Vec<(f64, f64, f64)> {
        let mean = |x: f64, share: bool| {
            // The value of hour h stands for its middle.
            let one = |r: &Restoration, h: usize| {
                let of = |v: fn(&super::restore::Course) -> &Vec<f64>| {
                    self.nodes
                        .iter()
                        .map(|n| v(&r.states[*n]).get(h).copied())
                        .sum::<Option<f64>>()
                };
                match (of(|c| &c.served_mw), of(|c| &c.load_mw)) {
                    (Some(s), Some(l)) if share => s / l,
                    (Some(s), _) => s,
                    _ if share => 1.0,
                    _ => f64::NAN,
                }
            };
            let sum: f64 = runs
                .iter()
                .map(|r| {
                    let at = (x - 0.5).max(0.0);
                    let (h, f) = (at.floor() as usize, at.fract());
                    one(r, h) * (1.0 - f) + one(r, h + 1) * f
                })
                .sum();
            sum / runs.len() as f64
        };
        let shares = self.share.iter().map(|q| (q.0, q.1, mean(q.0, true)));
        let powers = self.mw.iter().map(|q| (q.0, q.1, mean(q.0, false)));
        shares.chain(powers).collect()
    }
}
