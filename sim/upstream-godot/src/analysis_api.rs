//! Figures per region for the search "Find regions" (`frontend/scripts/analysis.gd`,
//! docs/modules/analysis.md): one measure, one value per unit catchment.
//!
//! The search compares the values with the limits the player sets. It shows nothing that the game
//! hides elsewhere: a measure of the rivers, the soil or the groundwater comes from the map view of
//! that quantity, with its locked state, its estimates and its gaps; the other measures are figures
//! of the player's own waterworks, registers and surveys, which the panels show as well.

use godot::prelude::*;

use crate::{
    actions::Campaign, actions_api::UpstreamActions, game::Game, views_godot, water::TreatmentLevel,
};

/// The quantity does not exist in the unit (no demand, no river data): never a match.
const NOT_APPLICABLE: i32 = 0;
/// Nobody knows the value: counted apart.
const UNKNOWN: i32 = 1;
/// A figure of the player's own books.
const KNOWN: i32 = 5;

/// Where the values of a measure come from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    /// The books of the campaign (`own_value`).
    Books,
    /// The unit values of a map view times a factor.
    View(&'static str, f64),
    /// The flow of the rivers view in percent of the unit's long-term mean flow.
    FlowShare,
}

/// One measure: how it is called, which side of the limit is the problem, and the slider.
struct Measure {
    id: &'static str,
    group: &'static str,
    name: &'static str,
    unit: &'static str,
    note: &'static str,
    /// The problem lies below the limit (water delivered) instead of above it.
    low_is_bad: bool,
    log: bool,
    range: [f64; 2],
    start: f64,
    from: From,
}

const SUPPLY: &str = "Water supply";
const RIVERS: &str = "Rivers";
const GROUND: &str = "Soil and groundwater";
const FLOODS: &str = "Floods and hazards";
const CHANCES: &str = "What could be improved";

/// The measures in the order of the menu.
#[rustfmt::skip]
const MEASURES: [Measure; 20] = [
    Measure { id: "delivered", group: SUPPLY, name: "Water delivered", unit: "% of the demand", note: "Share of the water demand that was delivered in the last season.",
        low_is_bad: true, log: false, range: [0.0, 100.0], start: 95.0, from: From::Books },
    Measure { id: "missing", group: SUPPLY, name: "Missing water", unit: "m3/day", note: "Water that was asked for and not delivered, mean of the last season.",
        low_is_bad: false, log: true, range: [1.0, 100_000.0], start: 100.0, from: From::Books },
    Measure { id: "untreated", group: SUPPLY, name: "People with untreated tap water", unit: "people", note: "People on a public supply without a working treatment plant. A plant (Build, Plant) makes their water safe.",
        low_is_bad: false, log: true, range: [1.0, 100_000.0], start: 500.0, from: From::Books },
    Measure { id: "own_wells", group: SUPPLY, name: "People on their own wells", unit: "% of the people", note: "People who are not connected to a public supply. Nobody tests or treats their water.",
        low_is_bad: false, log: false, range: [0.0, 100.0], start: 50.0, from: From::Books },
    Measure { id: "demand", group: SUPPLY, name: "Water demand", unit: "m3/day", note: "What people, farms and industry ask for at this time of the year.",
        low_is_bad: false, log: true, range: [10.0, 1_000_000.0], start: 10_000.0, from: From::Books },
    Measure { id: "people", group: SUPPLY, name: "People", unit: "people", note: "Residents. Combine it with another measure to see only the places where many people live.",
        low_is_bad: false, log: true, range: [10.0, 1_000_000.0], start: 10_000.0, from: From::Books },
    Measure { id: "flow", group: RIVERS, name: "River flow", unit: "% of the mean flow", note: "Flow of the last season against the long-term mean of the same river.",
        low_is_bad: true, log: false, range: [0.0, 200.0], start: 40.0, from: From::FlowShare },
    Measure { id: "stress", group: RIVERS, name: "Water demand of towns and farms", unit: "% of the mean flow", note: "Water demand of towns and farms against the mean flow of the river. Above 20 % a river is under stress. The own water of industry and power stations is not in it, because nearly all of it returns.",
        low_is_bad: false, log: false, range: [0.0, 100.0], start: 20.0, from: From::Books },
    Measure { id: "ecology", group: RIVERS, name: "River health", unit: "class", note: "Ecological status from 1 (high) to 5 (bad). The European target is 2 (good).",
        low_is_bad: false, log: false, range: [2.0, 5.0], start: 4.0, from: From::View("ecology", 1.0) },
    Measure { id: "nitrate", group: RIVERS, name: "Nitrate in the river", unit: "mg/L", note: "Fertiliser washed off the fields. The limit for drinking water is 50.",
        low_is_bad: false, log: false, range: [0.0, 100.0], start: 25.0, from: From::View("nitrate", 1.0) },
    Measure { id: "bacteria", group: RIVERS, name: "Faecal bacteria in the river", unit: "per 100 mL", note: "Sewage and manure. The limit for bathing is 500.",
        low_is_bad: false, log: true, range: [1.0, 100_000.0], start: 500.0, from: From::View("bacteria", 1.0) },
    Measure { id: "sediment", group: RIVERS, name: "Mud in the river", unit: "mg/L", note: "Suspended sediment. Turbid water is hard to treat.",
        low_is_bad: false, log: true, range: [1.0, 1_000.0], start: 25.0, from: From::View("sediment", 1.0) },
    Measure { id: "watertemp", group: RIVERS, name: "River temperature", unit: "degC", note: "Mean of the last season. Trout suffer above about 20.",
        low_is_bad: false, log: false, range: [0.0, 30.0], start: 18.0, from: From::View("watertemp", 1.0) },
    Measure { id: "soil", group: GROUND, name: "Soil moisture", unit: "% of a full soil", note: "Dry soil means thirsty fields and more irrigation.",
        low_is_bad: true, log: false, range: [0.0, 100.0], start: 40.0, from: From::View("soil", 100.0) },
    Measure { id: "groundwater", group: GROUND, name: "Depth of the groundwater", unit: "m", note: "Distance from the surface to the water table. Deep groundwater is costly to pump.",
        low_is_bad: false, log: false, range: [0.0, 600.0], start: 100.0, from: From::View("groundwater", 1.0) },
    Measure { id: "built", group: GROUND, name: "Built-up land", unit: "% of the unit", note: "Houses, works and roads. Sealed land sends the rain off at once and warms the towns. The zoning laws (Law window, Towns and buildings) steer where it grows.",
        low_is_bad: false, log: false, range: [0.0, 60.0], start: 15.0, from: From::Books },
    Measure { id: "flood_zone", group: FLOODS, name: "People in the flood zone without levees", unit: "people", note: "People whom a rare flood would reach. Levees (Build, Floods and rivers) protect them.",
        low_is_bad: false, log: true, range: [1.0, 100_000.0], start: 500.0, from: From::Books },
    Measure { id: "hazards", group: FLOODS, name: "Damage by avalanches and debris", unit: "times in 10 years", note: "Avalanches, debris flows and ice jams that hit the waterworks.",
        low_is_bad: false, log: false, range: [1.0, 20.0], start: 1.0, from: From::Books },
    Measure { id: "floodplain", group: CHANCES, name: "Floodplain to win back", unit: "ha", note: "Former floodplain behind dikes. Given back to the river it lowers floods and helps fish and birds.",
        low_is_bad: false, log: true, range: [1.0, 10_000.0], start: 100.0, from: From::Books },
    Measure { id: "river_km", group: CHANCES, name: "River to restore", unit: "km", note: "Straightened or walled river that could get a natural bed again.",
        low_is_bad: false, log: false, range: [0.0, 50.0], start: 5.0, from: From::Books },
];

/// Values and kinds of one measure, one entry per unit.
type Values = Vec<(f64, i32)>;

/// A figure of the books for every unit; empty when the package has no such figure.
fn books(id: &str, c: &Campaign, game: &Game) -> Values {
    let units = c.units();
    let rows = c.demand_now(game);
    let all = |f: &dyn Fn(usize) -> f64| (0..units).map(|u| (f(u), KNOWN)).collect::<Values>();
    match id {
        "delivered" | "missing" => {
            let Some(last) = c.last() else {
                return vec![(f64::NAN, UNKNOWN); units];
            };
            let days = last.supply.days.max(1) as f64;
            let mut v = vec![(f64::NAN, NOT_APPLICABLE); units];
            for s in last.supply.units.iter().filter(|s| s.requested_m3 > 0.0) {
                v[s.unit] = if id == "delivered" {
                    (100.0 * s.reliability(), KNOWN)
                } else {
                    ((s.requested_m3 - s.delivered_m3).max(0.0) / days, KNOWN)
                };
            }
            v
        }
        "untreated" => {
            let levels = c.treatment_levels(&rows);
            all(&|u| {
                if levels[u] >= TreatmentLevel::Basic {
                    0.0
                } else {
                    rows[u].connected_population.min(rows[u].population)
                }
            })
        }
        "own_wells" => rows
            .iter()
            .map(|r| {
                if r.population < 1.0 {
                    (f64::NAN, NOT_APPLICABLE)
                } else {
                    let own = (r.population - r.connected_population).max(0.0);
                    (100.0 * own / r.population, KNOWN)
                }
            })
            .collect(),
        "demand" => all(&|u| rows[u].total()),
        "people" => all(&|u| rows[u].population),
        "stress" => (0..units)
            .map(|u| {
                let flow = c.mean_outflow_m3s(u) * 86_400.0;
                if flow > 0.0 {
                    (100.0 * rows[u].total() / flow, KNOWN)
                } else {
                    (f64::NAN, NOT_APPLICABLE)
                }
            })
            .collect(),
        "flood_zone" => {
            if (0..units).all(|u| c.flood_statistics(u).is_none()) {
                return Vec::new();
            }
            let cover = c.flood_protection_cover(&rows);
            all(&|u| c.flood_zone_people(&rows, u) * (1.0 - cover[u]).clamp(0.0, 1.0))
        }
        "hazards" => {
            let Some(h) = c.hazards.as_ref() else {
                return Vec::new();
            };
            let since = game
                .current_date()
                .map_or(i32::MIN, |d| d.year.saturating_sub(10));
            let mut n = vec![0.0; units];
            for x in h.hits.iter().filter(|x| x.year > since) {
                n[x.unit] += 1.0;
            }
            all(&|u| n[u])
        }
        "built" => {
            let (Some(lc), Some(b)) = (
                game.basin().landcover.as_ref(),
                game.landscape
                    .as_ref()
                    .and_then(|l| l.class_names.iter().position(|n| n == "built")),
            ) else {
                return Vec::new();
            };
            all(&|u| 100.0 * lc.shares(u).get(b).copied().unwrap_or(0.0))
        }
        "floodplain" => {
            let works = c.works(None);
            let v: Vec<Option<f64>> = (0..units)
                .map(|u| c.floodplain_potential_ha(game, u))
                .collect();
            if v.iter().all(Option::is_none) {
                return Vec::new();
            }
            all(&|u| (v[u].unwrap_or(0.0) - works[u].floodplain_ha).max(0.0))
        }
        "river_km" => {
            let v: Vec<f64> = (0..units)
                .map(|u| {
                    let (done, possible) = c.restoration_km(u);
                    (possible - done).max(0.0)
                })
                .collect();
            if v.iter().all(|x| *x <= 0.0) {
                return Vec::new();
            }
            all(&|u| v[u])
        }
        _ => Vec::new(),
    }
}

/// Turns the unit values of a map view into the values of a measure.
fn of_view(values: &[f64], kinds: &[i32], factor: f64) -> Values {
    values
        .iter()
        .zip(kinds)
        .map(|(v, k)| match *k {
            NOT_APPLICABLE => (f64::NAN, NOT_APPLICABLE),
            k if k == UNKNOWN || v.is_nan() => (f64::NAN, UNKNOWN),
            k => (v * factor, k),
        })
        .collect()
}

fn measure(id: &str) -> Option<&'static Measure> {
    MEASURES.iter().find(|m| m.id == id)
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The measures of the search: `{id, group, name, unit, note, low_is_bad, log, low, high,
    /// start, needs}`; `needs` is not empty while the player has no figures (the research or the
    /// station that brings them). Measures the package has no data for are left out.
    #[func]
    fn region_measures(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        MEASURES
            .iter()
            .filter_map(|m| {
                let needs = match m.from {
                    From::Books if books(m.id, c, game).is_empty() => return None,
                    From::Books => String::new(),
                    From::View(view, _) => views_godot::view_gap(&sim, view)?,
                    From::FlowShare => views_godot::view_gap(&sim, "rivers")?,
                };
                let mut d = VarDictionary::new();
                d.set("id", m.id);
                d.set("group", m.group);
                d.set("name", m.name);
                d.set("unit", m.unit);
                d.set("note", m.note);
                d.set("low_is_bad", m.low_is_bad);
                d.set("log", m.log);
                d.set("low", m.range[0]);
                d.set("high", m.range[1]);
                d.set("start", m.start);
                d.set("needs", needs.as_str());
                Some(d.to_variant())
            })
            .collect()
    }

    /// The values of a measure: `values` and `kinds` per unit (0 does not apply, 1 not known, 2
    /// estimated, 3 measured, 4 model estimate, 5 own books or map data).
    #[func]
    fn region_values(&self, id: GString) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let (Some(game), Some(m)) = (sim.game.as_ref(), measure(&id.to_string())) else {
            return d;
        };
        let values = match m.from {
            From::Books => books(m.id, c, game),
            From::View(view, factor) => views_godot::unit_values(&sim, view)
                .map(|(v, k)| of_view(&v, &k, factor))
                .unwrap_or_default(),
            From::FlowShare => views_godot::unit_values(&sim, "rivers")
                .map(|(v, k)| {
                    let share: Vec<f64> = v
                        .iter()
                        .enumerate()
                        .map(|(u, q)| 100.0 * q / c.mean_outflow_m3s(u).max(1e-9))
                        .collect();
                    of_view(&share, &k, 1.0)
                })
                .unwrap_or_default(),
        };
        let v: PackedFloat32Array = values.iter().map(|x| x.0 as f32).collect();
        let k: PackedInt32Array = values.iter().map(|x| x.1).collect();
        d.set("values", &v);
        d.set("kinds", &k);
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_start_inside_their_range() {
        for m in &MEASURES {
            assert!(m.range[0] < m.range[1], "{}", m.id);
            assert!(m.start >= m.range[0] && m.start <= m.range[1], "{}", m.id);
            assert!(
                !m.log || m.range[0] > 0.0,
                "{}: a log scale above zero",
                m.id
            );
            assert_eq!(MEASURES.iter().filter(|x| x.id == m.id).count(), 1);
        }
    }

    #[test]
    fn gaps_of_a_view_stay_gaps() {
        let v = of_view(&[0.5, f64::NAN, 0.2, 0.3], &[3, 2, 1, 0], 100.0);
        assert_eq!(v[0], (50.0, 3));
        assert!(v[1].0.is_nan() && v[1].1 == UNKNOWN);
        assert!(v[2].0.is_nan() && v[2].1 == UNKNOWN);
        assert!(v[3].0.is_nan() && v[3].1 == NOT_APPLICABLE);
    }
}
