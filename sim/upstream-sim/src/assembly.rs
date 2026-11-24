//! One connected model assembled from catchment models (`docs/modules/country.md`).
//!
//! A country is partitioned into member catchments, each with its own unit network and its
//! own calibrated or regionalised parameter set. [`assemble`] joins the members into one
//! [`Basin`]: the reaches are concatenated (member `m`'s unit `u` becomes unit
//! `offsets[m] + u`), and each [`Connection`] turns an outlet reach of one member into a
//! tributary of a reach of another member. The water then flows from member to member
//! within the same river network, on the same day, through the same linear-reservoir
//! routing as inside a member: the upstream member's outflow enters the upstream end of
//! the receiving reach, exactly where a boundary inflow of the receiving member would have
//! entered (`crate::boundary`). The connection therefore replaces that boundary inflow
//! (named in [`Connection::replaces`]), and the assembled model equals two members run in
//! lock step with a live boundary coupling (test `assembled_equals_lock_step`).
//!
//! Every unit keeps its member's parameters: land parameters (`Basin::unit_land`), flow
//! velocity (`RiverNetwork::reach_velocity_ms`), karst parameters (`Karst::unit_params`)
//! and its aquifer cell (built by the member). Aquifer links across members can be added
//! (`cross_links`, global unit indices); without them the members' aquifers are not
//! connected, as in separate models.
//!
//! Supported layers: land columns, river network with water bodies, aquifer, karst,
//! boundary inflows and the frost diagnostic. Members with other layers (snow, glaciers,
//! land cover, wetlands, quality, water use) are refused: those layers keep basin-wide
//! parameters and per-unit tables that the assembly does not merge yet.

use crate::basin::{Basin, Karst};
use crate::boundary::BoundaryInflows;
use crate::groundwater::{Aquifer, Link};
use crate::land::State;

/// An outlet reach of one member draining into a reach of another member.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    /// Member and reach (member index) whose outflow leaves the member; must be an outlet.
    pub from: (usize, usize),
    /// Member and reach that receives the water at its upstream end.
    pub to: (usize, usize),
    /// Name of the receiving member's boundary inflow that stood for this water (dropped).
    pub replaces: Option<String>,
}

/// The assembled model and where each member's units went.
#[derive(Clone, Debug)]
pub struct Assembled {
    pub basin: Basin,
    /// First unit of every member in the assembled numbering.
    pub offsets: Vec<usize>,
}

impl Assembled {
    /// Unit index in the assembled model of member `member`'s unit `unit`.
    pub fn unit(&self, member: usize, unit: usize) -> usize {
        self.offsets[member] + unit
    }
}

/// Joins `members` into one basin (see the module documentation). All members must be at
/// the start of their run (fresh boundary counters) on the same day of year.
pub fn assemble(
    members: Vec<Basin>,
    connections: &[Connection],
    cross_links: &[Link],
) -> Result<Assembled, String> {
    let Some(first) = members.first() else {
        return Err("no member to assemble".into());
    };
    for (m, b) in members.iter().enumerate() {
        if b.snow.is_some()
            || b.glaciers.is_some()
            || b.landcover.is_some()
            || b.wetlands.is_some()
            || b.quality.is_some()
            || b.water.is_some()
        {
            return Err(format!(
                "member {m}: snow, glacier, land-cover, wetland, quality and water-use layers are not assembled"
            ));
        }
        if b.day_of_year != first.day_of_year {
            return Err(format!("member {m} starts on another day of year"));
        }
        if b.params.land.frost.is_some() != first.params.land.frost.is_some() {
            return Err(format!("member {m}: frozen-ground switch differs"));
        }
        if b.boundary.as_ref().is_some_and(|x| x.day() != 0) {
            return Err(format!("member {m} has already run"));
        }
    }
    let mut offsets = Vec::with_capacity(members.len());
    let mut n = 0;
    for b in &members {
        offsets.push(n);
        n += b.columns.len();
    }
    let global = |(m, u): (usize, usize)| -> Result<usize, String> {
        let size = members
            .get(m)
            .ok_or(format!("connection names member {m}, which does not exist"))?
            .columns
            .len();
        if u >= size {
            return Err(format!("member {m} has no reach {u}"));
        }
        Ok(offsets[m] + u)
    };

    // River network: member reaches with shifted indices, then the connections.
    let mut reaches = Vec::with_capacity(n);
    for (b, &o) in members.iter().zip(&offsets) {
        reaches.extend(b.river.reaches.iter().map(|r| {
            let mut r = r.clone();
            r.downstream = r.downstream.map(|d| d + o);
            r
        }));
    }
    for c in connections {
        let (from, to) = (global(c.from)?, global(c.to)?);
        if c.from.0 == c.to.0 {
            return Err(format!("connection {c:?} stays inside one member"));
        }
        if reaches[from].downstream.is_some() {
            return Err(format!(
                "reach {} of member {} is not an outlet",
                c.from.1, c.from.0
            ));
        }
        reaches[from].downstream = Some(to);
    }
    // A cycle across members would make RiverNetwork::new panic: check first.
    {
        let mut inflows = vec![0usize; n];
        for r in &reaches {
            if let Some(d) = r.downstream {
                inflows[d] += 1;
            }
        }
        let mut queue: Vec<usize> = (0..n).filter(|&i| inflows[i] == 0).collect();
        let mut seen = 0;
        while let Some(i) = queue.pop() {
            seen += 1;
            if let Some(d) = reaches[i].downstream {
                inflows[d] -= 1;
                if inflows[d] == 0 {
                    queue.push(d);
                }
            }
        }
        if seen != n {
            return Err("the connections form a cycle".into());
        }
    }

    let mut basin = Basin::new(reaches, first.params.clone(), State::default());
    basin.day_of_year = first.day_of_year;
    basin.open_water_kc = first.open_water_kc;
    let mut columns = Vec::with_capacity(n);
    let mut unit_land = Vec::with_capacity(n);
    let mut velocity = Vec::with_capacity(n);
    let mut land_fraction = Vec::with_capacity(n);
    for b in &members {
        columns.extend(b.columns.iter().cloned());
        for i in 0..b.columns.len() {
            let mut p = b
                .unit_land
                .as_ref()
                .map_or(&b.params.land, |u| &u[i])
                .clone();
            p.frost = first.params.land.frost.clone();
            unit_land.push(p);
            velocity.push(
                b.river
                    .reach_velocity_ms
                    .as_ref()
                    .map_or(b.params.velocity_ms, |v| v[i]),
            );
            land_fraction.push(b.land_fraction(i));
        }
        basin.river.storage.extend_from_slice(&b.river.storage);
        basin
            .river
            .waterbodies
            .extend(b.river.waterbodies.iter().cloned());
    }
    // `Basin::new` filled one entry per reach; keep the members' ones.
    basin.river.storage.drain(..n);
    basin.river.waterbodies.drain(..n);
    basin.columns = columns;
    basin.unit_land = Some(unit_land);
    basin.river.reach_velocity_ms = Some(velocity);
    basin.set_land_fractions(land_fraction);

    // Aquifer: the members' cells and links, plus links across members.
    let with_aquifer = members.iter().filter(|b| b.aquifer.is_some()).count();
    if with_aquifer > 0 {
        if with_aquifer != members.len() {
            return Err("either every member or none has an aquifer".into());
        }
        let (mut cells, mut links, mut head) = (Vec::new(), Vec::new(), Vec::new());
        for (b, &o) in members.iter().zip(&offsets) {
            let a = b.aquifer.as_ref().expect("checked above");
            cells.extend(a.cells.iter().cloned());
            head.extend_from_slice(&a.head);
            links.extend(a.links.iter().map(|l| Link {
                a: l.a + o,
                b: l.b + o,
                ..l.clone()
            }));
        }
        for l in cross_links {
            if l.a >= n || l.b >= n {
                return Err(format!("cross link {l:?} names a unit that does not exist"));
            }
        }
        links.extend(cross_links.iter().cloned());
        basin = basin.with_aquifer(Aquifer::new(cells, links, head));
    } else if !cross_links.is_empty() {
        return Err("aquifer links across members need aquifers".into());
    }

    // Karst: members without karst get a zero share.
    if let Some(template) = members.iter().find_map(|b| b.karst.as_ref()) {
        if basin.aquifer.is_none() {
            return Err("karst needs aquifers".into());
        }
        let mut karst = Karst::new(template.params.clone(), Vec::with_capacity(n));
        karst.states.clear();
        let mut params = Vec::with_capacity(n);
        for b in &members {
            let units = b.columns.len();
            match &b.karst {
                Some(k) => {
                    karst.fraction.extend_from_slice(&k.fraction);
                    karst.states.extend(k.states.iter().cloned());
                    for i in 0..units {
                        params.push(k.unit_params.as_ref().map_or(&k.params, |v| &v[i]).clone());
                    }
                }
                None => {
                    karst.fraction.extend(std::iter::repeat_n(0.0, units));
                    karst
                        .states
                        .extend(std::iter::repeat_n(Default::default(), units));
                    params.extend(std::iter::repeat_n(template.params.clone(), units));
                }
            }
        }
        karst.unit_params = Some(params);
        basin = basin.with_karst(karst);
    }

    // Boundary inflows: the members' ones on shifted reaches, minus those a connection
    // replaces.
    let mut inflows = Vec::new();
    for (m, (b, &o)) in members.iter().zip(&offsets).enumerate() {
        let Some(bi) = &b.boundary else { continue };
        for inflow in &bi.inflows {
            let replaced = connections
                .iter()
                .any(|c| c.to.0 == m && c.replaces.as_deref() == Some(inflow.name.as_str()));
            if !replaced {
                let mut inflow = inflow.clone();
                inflow.reach += o;
                inflows.push(inflow);
            }
        }
    }
    for c in connections {
        if let Some(name) = &c.replaces {
            let found = members[c.to.0]
                .boundary
                .as_ref()
                .is_some_and(|b| b.inflows.iter().any(|i| &i.name == name));
            if !found {
                return Err(format!(
                    "member {} has no boundary inflow {name:?} to replace",
                    c.to.0
                ));
            }
        }
    }
    if !inflows.is_empty() {
        basin = basin.with_boundary(BoundaryInflows::new(inflows));
    }
    if let Some(d) = &first.frost_diagnostic {
        basin = basin.with_frost_diagnostic(d.params.clone());
    }
    Ok(Assembled { basin, offsets })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basin::{AquiferParams, BasinParams, UnitGeometry, build_aquifer};
    use crate::boundary::{BoundaryInflow, BoundaryKind, Source};
    use crate::karst::KarstParams;
    use crate::land::{Forcing, Params};
    use crate::river::Reach;

    fn reach(downstream: Option<usize>, area_km2: f64, length_km: f64) -> Reach {
        Reach {
            downstream,
            area_km2,
            length_km,
        }
    }

    fn weather(day: usize, units: usize, shift: f64) -> Vec<Forcing> {
        (0..units)
            .map(|u| {
                let x = (day as f64 * 0.37 + u as f64 * 1.3 + shift).sin();
                Forcing {
                    precipitation: (12.0 * x).max(0.0)
                        + if day.is_multiple_of(9) { 25.0 } else { 0.0 },
                    temperature: 8.0 + 12.0 * (day as f64 / 58.0).sin() + x,
                    pet: 1.5 + x.abs(),
                }
            })
            .collect()
    }

    fn params(scale: f64) -> BasinParams {
        let mut land = Params::default();
        land.field_capacity *= scale;
        land.k1 *= scale;
        land.beta *= scale.sqrt();
        BasinParams {
            land,
            velocity_ms: 0.6 * scale,
        }
    }

    /// A member with an aquifer and karst, its own parameters, and optionally a live
    /// boundary inflow on `boundary_reach`.
    fn member(reaches: Vec<Reach>, scale: f64, boundary_reach: Option<usize>) -> Basin {
        let n = reaches.len();
        let p = params(scale);
        let geometry: Vec<UnitGeometry> = (0..n)
            .map(|i| UnitGeometry {
                mean_elevation_m: 900.0 - 60.0 * i as f64,
                outlet_elevation_m: 600.0 - 50.0 * i as f64,
            })
            .collect();
        let links = (1..n)
            .map(|i| Link {
                a: i - 1,
                b: i,
                width_m: 3000.0,
                distance_m: 4000.0,
            })
            .collect();
        let aquifer = build_aquifer(
            &reaches,
            &geometry,
            links,
            &AquiferParams {
                conductivity_ms: 1e-5 * scale,
                specific_yield: 0.1,
                thickness_m: 30.0,
                drain_time_days: 60.0 * scale,
            },
        );
        let karst = Karst::new(
            KarstParams {
                conduit_k_days: 2.0 * scale,
                ..KarstParams::default()
            },
            (0..n).map(|i| 0.2 * (i % 3) as f64).collect(),
        );
        let mut b = Basin::new(
            reaches,
            p.clone(),
            State {
                soil: 0.5 * p.land.field_capacity,
                ..State::default()
            },
        )
        .with_aquifer(aquifer)
        .with_karst(karst);
        if let Some(r) = boundary_reach {
            b = b.with_boundary(BoundaryInflows::new(vec![
                BoundaryInflow::new("up", BoundaryKind::Neighbour, r, Source::Live)
                    .from_neighbour("upstream"),
            ]));
        }
        b
    }

    fn upper() -> Vec<Reach> {
        vec![
            reach(Some(2), 30.0, 6.0),
            reach(Some(2), 20.0, 5.0),
            reach(None, 15.0, 3.0),
        ]
    }

    fn lower() -> Vec<Reach> {
        vec![
            reach(Some(1), 25.0, 7.0),
            reach(Some(3), 18.0, 9.0),
            reach(Some(3), 22.0, 4.0),
            reach(None, 10.0, 2.0),
        ]
    }

    /// The assembled model gives exactly the outflow of the two members run in lock step,
    /// the upper member's outlet feeding the lower member's live boundary inflow each day.
    #[test]
    fn assembled_equals_lock_step() {
        let days = 500;
        let mut up = member(upper(), 1.0, None);
        let mut low = member(lower(), 1.6, Some(0));
        let mut assembled = assemble(
            vec![member(upper(), 1.0, None), member(lower(), 1.6, Some(0))],
            &[Connection {
                from: (0, 2),
                to: (1, 0),
                replaces: Some("up".into()),
            }],
            &[],
        )
        .unwrap();
        assert!(assembled.basin.boundary.is_none());
        let outlet = assembled.unit(1, 3);
        for day in 0..days {
            let (fu, fl) = (weather(day, 3, 0.0), weather(day, 4, 2.0));
            let q_up = up.step(&fu).outflow[2];
            low.boundary.as_mut().unwrap().set_live(0, q_up);
            let q_low = low.step(&fl).outflow[3];
            let all: Vec<Forcing> = fu.iter().chain(&fl).copied().collect();
            let q = assembled.basin.step(&all).outflow[outlet];
            assert!(
                (q - q_low).abs() < 1e-9 * q_low.max(1.0),
                "day {day}: assembled {q} against lock step {q_low}"
            );
        }
    }

    /// Water balance of the assembled model closes (storage change = precipitation -
    /// evapotranspiration - outflow), and stores stay non-negative.
    #[test]
    fn assembled_balance_closes() {
        let mut a = assemble(
            vec![member(upper(), 1.0, None), member(lower(), 1.6, Some(0))],
            &[Connection {
                from: (0, 2),
                to: (1, 0),
                replaces: Some("up".into()),
            }],
            &[Link {
                a: 1,
                b: 4,
                width_m: 2000.0,
                distance_m: 5000.0,
            }],
        )
        .unwrap();
        let area = a.basin.total_area_km2();
        let outlet = a.unit(1, 3);
        let start = a.basin.storage_mm();
        let (mut p, mut et, mut q) = (0.0, 0.0, 0.0);
        for day in 0..400 {
            let f: Vec<Forcing> = weather(day, 3, 0.0)
                .into_iter()
                .chain(weather(day, 4, 2.0))
                .collect();
            let d = a.basin.step(&f);
            p += d.precipitation;
            et += d.evapotranspiration;
            q += d.outflow[outlet] * 86_400.0 / (area * 1000.0);
            assert!(
                a.basin
                    .columns
                    .iter()
                    .all(|c| c.soil >= 0.0 && c.snow >= 0.0)
            );
        }
        let change = a.basin.storage_mm() - start;
        assert!(
            (change - (p - et - q)).abs() < 1e-6 * p,
            "storage change {change}, inputs minus outputs {}",
            p - et - q
        );
    }

    /// One member alone, assembled, gives the member's own result (the per-unit parameter
    /// paths reproduce the basin-wide ones).
    #[test]
    fn single_member_is_unchanged() {
        let mut alone = member(lower(), 1.3, None);
        let mut a = assemble(vec![member(lower(), 1.3, None)], &[], &[]).unwrap();
        for day in 0..300 {
            let f = weather(day, 4, 1.0);
            let x = alone.step(&f).outflow;
            let y = a.basin.step(&f).outflow;
            assert_eq!(x, y, "day {day}");
        }
    }

    #[test]
    fn bad_connections_are_refused() {
        let members = || vec![member(upper(), 1.0, None), member(lower(), 1.6, Some(0))];
        // Not an outlet.
        assert!(
            assemble(
                members(),
                &[Connection {
                    from: (0, 0),
                    to: (1, 0),
                    replaces: None
                }],
                &[]
            )
            .is_err()
        );
        // Unknown boundary name.
        assert!(
            assemble(
                members(),
                &[Connection {
                    from: (0, 2),
                    to: (1, 0),
                    replaces: Some("nope".into())
                }],
                &[]
            )
            .is_err()
        );
        // A cycle.
        assert!(
            assemble(
                members(),
                &[
                    Connection {
                        from: (0, 2),
                        to: (1, 0),
                        replaces: None
                    },
                    Connection {
                        from: (1, 3),
                        to: (0, 0),
                        replaces: None
                    }
                ],
                &[]
            )
            .is_err()
        );
    }
}
