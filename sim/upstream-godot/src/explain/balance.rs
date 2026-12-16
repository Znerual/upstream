//! The water balance as a flow diagram: the season or the year, for the country, the catchment above
//! a unit, or one unit.
//!
//! [`diagram`] turns the closed ledger ([`upstream_sim::water_balance`]) into boxes and streams.
//! With the hydrological model (research) every term is known:
//!
//! ```text
//! rain, snowfall, stores that empty  ->  land  ->  evaporation, stores that fill
//!                                          |  \
//!                                          |   ->  groundwater  ->  rivers, wells
//!                                          v
//!                            inflow  ->  rivers and lakes  ->  outflow, evaporation, withdrawals
//! ```
//!
//! Two streams inside the land are not in the ledger; they follow from the balance of their box:
//! the net recharge closes the groundwater, the runoff closes the land. So the balance of the
//! rivers closes exactly when the whole ledger does, and its remainder is the residual of the
//! diagram ([`Diagram::residual_m3`]). A test checks every box.
//!
//! Without the model the diagram has one box for the whole land with the terms somebody measures;
//! with rain and outflow measured, their difference is drawn as one stream "evaporation and stores
//! together", which is how a hydrologist estimates it, and is marked as not measured.
//!
//! Water use is a small part of the water of most catchments, so it has a second picture at its own
//! scale: sources, sectors, and what became of the water.

use std::collections::BTreeMap;

use upstream_sim::{
    observe::stations::Measurand,
    water_balance::{AreaBalance, UnitStores, UnitWater, upstream_of},
    water_use::Sector,
};

use super::{
    PeriodWater, Words,
    causes::Need,
    fog::{Fog, Source},
    place,
    record::{PlaceKind, sector_word},
};
use crate::{actions::Campaign, game::Game};

/// Part of all inputs below which a remainder is rounding.
pub const ROUNDING: f64 = 1.0e-6;
/// Part of the larger side below which a difference of the water-use books is spread.
const BOOK_ERROR: f64 = 0.02;

/// Which units the diagram covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The player's units.
    Country,
    /// Everything that drains through a unit.
    Above(usize),
    Unit(usize),
}

/// A box of the diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    /// Column from the left.
    pub column: u8,
}

/// Water that flows from one box to another, m3 over the period.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub from: String,
    pub to: String,
    pub m3: f64,
    pub source: Source,
    /// The same stream in the usual seasons, where there is a mean.
    pub usual_m3: Option<f64>,
}

/// Boxes and streams at one scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub nodes: Vec<Node>,
    pub streams: Vec<Stream>,
}

impl Picture {
    /// Water into and out of a box.
    pub fn through(&self, id: &str) -> (f64, f64) {
        let sum = |f: &dyn Fn(&&Stream) -> bool| -> f64 {
            self.streams.iter().filter(|s| f(s)).map(|s| s.m3).sum()
        };
        (sum(&|s| s.to == id), sum(&|s| s.from == id))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagram {
    pub title: String,
    pub text: String,
    pub area_km2: f64,
    pub days: usize,
    pub seasons: usize,
    /// Every term is known (hydrological model).
    pub complete: bool,
    pub water: Picture,
    pub uses: Picture,
    /// Inputs minus outputs minus change of the stores of the whole ledger, m3.
    pub residual_m3: f64,
    /// Whether the residual is no more than rounding.
    pub closed: bool,
    /// What nobody measures here, empty with the model.
    pub missing: String,
    pub needs: Vec<Need>,
    pub units: Vec<usize>,
}

/// The diagram, `None` before the first season.
pub fn diagram(campaign: &Campaign, game: &Game, scope: Scope, year: bool) -> Option<Diagram> {
    let units = campaign.units();
    let mask = match scope {
        Scope::Country => campaign.ownership().own_mask(),
        Scope::Above(u) if u < units => upstream_of(&game.package().reaches, u),
        Scope::Unit(u) if u < units => (0..units).map(|i| i == u).collect(),
        _ => return None,
    };
    let period = campaign.explain.period(year)?;
    if period.ledger.units() != units {
        return None;
    }
    let words = Words::table();
    let fog = Fog::new(game);
    let b = Build {
        mask: &mask,
        period: &period,
        fog: &fog,
        words,
        game,
        year,
    };
    Some(b.run(scope))
}

struct Build<'a> {
    mask: &'a [bool],
    period: &'a PeriodWater,
    fog: &'a Fog<'a>,
    words: &'static Words,
    game: &'a Game,
    year: bool,
}

/// A stream before it has a label: ends, amount and source.
type Raw = (&'static str, &'static str, f64, Source);

impl Build<'_> {
    fn run(&self, scope: Scope) -> Diagram {
        let reaches = &self.game.package().reaches;
        let mask = self.mask;
        let now = self.period.ledger.area(reaches, mask);
        let usual = self.period.usual.as_ref().map(|u| u.area(reaches, mask));
        let complete = self.fog.model();
        let (raw, missing, needs) = if complete {
            (self.full(&now), Vec::new(), Vec::new())
        } else {
            self.measured(&now)
        };
        let usual_raw = match &usual {
            Some(u) if complete => self.full(u),
            _ => Vec::new(),
        };
        let mut water = Picture::default();
        for (from, to, m3, source) in raw {
            water.push(self.words, from, to, m3, source);
        }
        for s in &mut water.streams {
            // A stream that usually runs the other way counts as none of this one.
            s.usual_m3 = usual.as_ref().filter(|_| complete).map(|_| {
                usual_raw
                    .iter()
                    .filter(|(f, t, m3, _)| *f == s.from && *t == s.to && *m3 > 0.0)
                    .map(|x| x.2)
                    .sum()
            });
        }
        // Water use alone is no picture of the water: without rain and outflow nothing is drawn.
        let blind = !complete
            && !water
                .nodes
                .iter()
                .any(|n| n.id == "rain" || n.id == "outflow");
        if blind {
            water = Picture::default();
        }
        let residual = now.residual();
        let t = |k: &str, v: &[(&str, &str)]| self.words.text(k, v);
        let title = match scope {
            Scope::Country => t("balance.country", &[]),
            Scope::Above(u) => t("balance.above", &[("place", &place(u))]),
            Scope::Unit(u) => t("balance.unit", &[("place", &place(u))]),
        };
        let text = t(
            match (self.year, self.period.seasons) {
                (false, _) => "balance.season",
                (true, 4) => "balance.year",
                (true, _) => "balance.part_year",
            },
            &[
                ("n", &self.period.seasons.to_string()),
                ("area", &format!("{:.0}", now.area_km2)),
            ],
        );
        Diagram {
            title,
            text,
            area_km2: now.area_km2,
            days: now.days,
            seasons: self.period.seasons,
            complete,
            water,
            uses: self.uses(&now),
            residual_m3: residual,
            closed: residual.abs() <= ROUNDING * now.inputs().abs().max(1.0),
            missing: if missing.is_empty() {
                String::new()
            } else if blind {
                t("balance.nothing", &[])
            } else {
                t("balance.missing", &[("terms", &missing.join(", "))])
            },
            needs,
            units: (0..mask.len()).filter(|u| mask[*u]).collect(),
        }
    }

    /// Every term of the balance with the hydrological model.
    fn full(&self, b: &AreaBalance) -> Vec<Raw> {
        let (f, c): (&UnitWater, &UnitStores) = (&b.flows, &b.change);
        let model = Source::Model;
        let or = |s: Source| if s == Source::Measured { s } else { model };
        let rain = or(self.fog.area(Measurand::Precipitation, self.mask));
        let river = or(self.fog.area(Measurand::Discharge, self.mask));
        let mut out: Vec<Raw> = vec![
            ("rain", "land", f.rain, rain),
            ("snowfall", "land", f.snowfall, rain),
            ("land", "evaporation", f.evapotranspiration, model),
            ("rivers", "evaporation", f.evaporation, model),
            ("upstream", "rivers", b.river_in, river),
            ("abroad", "rivers", f.boundary, river),
            ("tunnels_in", "rivers", b.tunnel_in, Source::Books),
            ("rivers", "tunnels_out", b.tunnel_out, Source::Books),
            ("ground_in", "ground", b.groundwater_in, model),
            ("ground", "ground_out", b.groundwater_out, model),
            (
                "returned",
                "rivers",
                f.returned - f.returned_ground,
                Source::Books,
            ),
            ("returned", "ground", f.returned_ground, Source::Books),
            ("rivers", "use", f.from_river, Source::Books),
            (
                "ground",
                "use",
                f.from_wells + f.from_springs,
                Source::Books,
            ),
            ("added", "rivers", f.added.max(0.0), Source::Books),
            ("rivers", "taken_out", (-f.added).max(0.0), Source::Books),
            ("rivers", "outflow", b.river_out, river),
        ];
        let mut store = |node: &'static str, from: &'static str, to: &'static str, change: f64| {
            if change >= 0.0 {
                out.push((node, to, change, model));
            } else {
                out.push((from, node, -change, model));
            }
        };
        store("land", "from_snow", "to_snow", c.snow + c.ice);
        store("land", "from_soil", "to_soil", c.soil);
        store("ground", "from_ground", "to_ground", c.groundwater);
        store("rivers", "from_lakes", "to_lakes", c.rivers + c.lakes);
        // The springs' water leaves the groundwater as baseflow before the intakes take it.
        let baseflow = f.baseflow - f.from_springs;
        let recharge = c.groundwater + baseflow + f.from_wells + f.from_springs + b.groundwater_out
            - b.groundwater_in
            - f.returned_ground;
        let runoff =
            f.precipitation() - f.evapotranspiration - recharge - (c.snow + c.ice + c.soil);
        out.push(("ground", "rivers", baseflow, model));
        out.push(("land", "ground", recharge, model));
        out.push(("land", "rivers", runoff, model));
        // A net flow the other way: rivers that feed the ground, ground that feeds the soil.
        for (from, to, m3, _) in &mut out {
            if *m3 < 0.0 {
                std::mem::swap(from, to);
                *m3 = -*m3;
            }
        }
        out
    }

    /// The terms somebody measures, around one box; the words for the others; what would help.
    fn measured(&self, b: &AreaBalance) -> (Vec<Raw>, Vec<String>, Vec<Need>) {
        let f = &b.flows;
        let mask = self.mask;
        let rain = self.fog.area(Measurand::Precipitation, mask);
        let reaches = &self.game.package().reaches;
        let seconds = b.days.max(1) as f64 * 86_400.0;
        // The rivers that cross the border of the area, each with its own station or estimate.
        let border = |crosses: &dyn Fn(usize) -> bool, truth: f64| -> (Option<f64>, Source) {
            let mut sum = 0.0;
            let mut source = Source::Measured;
            for u in (0..mask.len()).filter(|u| crosses(*u)) {
                match self.fog.flow(u) {
                    (Some(q), s) => {
                        sum += q * seconds;
                        if s != Source::Measured {
                            source = s;
                        }
                    }
                    _ => return (None, Source::Unknown),
                }
            }
            // The readings of the seasons before the last one are not kept: their sum is the
            // gauge's record.
            (Some(if self.year { truth } else { sum }), source)
        };
        let inside = |d: Option<usize>| d.is_some_and(|d| mask[d]);
        let (outflow, out_source) =
            border(&|u| mask[u] && !inside(reaches[u].downstream), b.river_out);
        let (inflow, in_source) =
            border(&|u| !mask[u] && inside(reaches[u].downstream), b.river_in);
        let mut out: Vec<Raw> = Vec::new();
        let mut missing = Vec::new();
        let mut needs = Vec::new();
        let mut need = |term: &str, key: &str, open: &str| {
            missing.push(self.words.text(term, &[]));
            let n = Need {
                text: self.words.text(key, &[]),
                open: open.into(),
            };
            if !needs.contains(&n) {
                needs.push(n);
            }
        };
        if rain.known() {
            out.push(("rain", "land", f.rain, rain));
            out.push(("snowfall", "land", f.snowfall, rain));
        } else {
            need("term.rain", "need.rain", "tool:station");
        }
        match inflow {
            Some(m3) => out.push(("upstream", "land", m3, in_source)),
            None => need("term.upstream", "need.gauge", "tool:station"),
        }
        if f.boundary > 0.0 {
            need("term.abroad", "need.model", "window:research");
        }
        match outflow {
            Some(m3) => out.push(("land", "outflow", m3, out_source)),
            None => need("term.outflow", "need.gauge", "tool:station"),
        }
        out.push(("returned", "land", f.returned, Source::Books));
        out.push(("land", "use", f.withdrawn(), Source::Books));
        out.push(("tunnels_in", "land", b.tunnel_in, Source::Books));
        out.push(("land", "tunnels_out", b.tunnel_out, Source::Books));
        if rain.known() && inflow.is_some() && outflow.is_some() {
            let side = |land_is_to: bool| -> f64 {
                out.iter()
                    .filter(|(from, to, ..)| (if land_is_to { *to } else { *from }) == "land")
                    .map(|x| x.2)
                    .sum()
            };
            let left = side(true) - side(false);
            out.push(if left >= 0.0 {
                ("land", "unmeasured", left, Source::Unknown)
            } else {
                ("unmeasured_in", "land", -left, Source::Unknown)
            });
        }
        need("balance.inside", "need.model", "window:research");
        (out, missing, needs)
    }

    /// Water use at its own scale: source, sector, what became of it.
    fn uses(&self, b: &AreaBalance) -> Picture {
        let mask = self.mask;
        let mut p = Picture::default();
        let books = Source::Books;
        // Draws by source and sector, scaled to what the sources gave in the ledger.
        let mut by: BTreeMap<(&'static str, usize), f64> = BTreeMap::new();
        let mut sent = 0.0;
        for d in &self.period.uses.draws {
            let at = d.from.kind != PlaceKind::Outside && mask[d.from.unit];
            let to = mask[d.unit];
            let source = match (at, to) {
                (true, _) => match d.from.kind {
                    PlaceKind::Wells => "wells",
                    PlaceKind::Spring => "springs",
                    _ => "rivers",
                },
                (false, true) => "brought",
                (false, false) => continue,
            };
            if !to {
                sent += d.m3;
            }
            *by.entry((source, d.sector as usize)).or_default() += d.m3;
        }
        for (source, total) in [
            ("rivers", b.flows.from_river),
            ("springs", b.flows.from_springs),
            ("wells", b.flows.from_wells),
        ] {
            let allocated: f64 = by.iter().filter(|(k, _)| k.0 == source).map(|x| x.1).sum();
            if allocated > 0.0 {
                for (_, v) in by.iter_mut().filter(|(k, _)| k.0 == source) {
                    *v *= total / allocated;
                }
            }
        }
        let taken: f64 = by.values().sum();
        if taken <= 0.0 {
            return p;
        }
        for ((source, sector), m3) in &by {
            p.push(self.words, source, SECTORS[*sector], *m3, books);
        }
        for sector in SECTORS {
            let (into, _) = p.through(sector);
            p.push(self.words, sector, "after_use", into, books);
        }
        let inside = |v: &[f64]| -> f64 {
            v.iter()
                .enumerate()
                .filter(|(u, _)| mask[*u])
                .map(|x| x.1)
                .sum()
        };
        let mut used = inside(&self.period.uses.used_up_m3);
        let mut lost = inside(&self.period.uses.lost_m3);
        let returned = b.flows.returned;
        // Return flows arrive a day after the withdrawal and may belong to users or rivers outside
        // the area: a small difference is spread over what was used up and lost, a large one named.
        let mut gap = taken - returned - sent - used - lost;
        if gap.abs() <= BOOK_ERROR * taken && used + lost > gap.abs() {
            let k = 1.0 + gap / (used + lost);
            (used, lost, gap) = (used * k, lost * k, 0.0);
        }
        let ground = b.flows.returned_ground;
        p.push(
            self.words,
            "after_use",
            "back_rivers",
            returned - ground,
            books,
        );
        p.push(self.words, "after_use", "back_ground", ground, books);
        p.push(self.words, "after_use", "used_up", used, books);
        p.push(self.words, "after_use", "lost", lost, books);
        p.push(self.words, "after_use", "sent", sent, books);
        p.push(self.words, "after_use", "elsewhere", gap, books);
        p.push(self.words, "from_elsewhere", "after_use", -gap, books);
        p
    }
}

/// Box of every sector, in the order of [`Sector::ALL`].
const SECTORS: [&str; 5] = ["sector0", "sector1", "sector2", "sector3", "sector4"];

/// Column of a box in its picture.
fn column(id: &str) -> u8 {
    match id {
        "land" => 1,
        "ground" => 2,
        "rivers" => 3,
        "evaporation" | "outflow" | "use" | "to_snow" | "to_soil" | "to_ground" | "to_lakes"
        | "ground_out" | "tunnels_out" | "taken_out" | "unmeasured" => 4,
        "after_use" => 2,
        "back_rivers" | "back_ground" | "used_up" | "lost" | "sent" | "elsewhere" => 3,
        s if s.starts_with("sector") => 1,
        _ => 0,
    }
}

impl Picture {
    /// Adds a stream and its boxes; none for an empty one.
    fn push(&mut self, words: &Words, from: &str, to: &str, m3: f64, source: Source) {
        // Less than a litre is no stream.
        if m3 <= 1.0e-3 {
            return;
        }
        // In the picture of the uses the rivers are a source on the left.
        let uses = to.starts_with("sector") || from.starts_with("sector") || from == "after_use";
        for id in [from, to] {
            if self.nodes.iter().any(|n| n.id == id) {
                continue;
            }
            let label = match id
                .strip_prefix("sector")
                .and_then(|i| i.parse::<usize>().ok())
            {
                Some(i) => {
                    let w: String = sector_word(Sector::ALL[i % Sector::ALL.len()]);
                    w[..1].to_uppercase() + &w[1..]
                }
                None => words.text(&format!("node.{id}"), &[]),
            };
            self.nodes.push(Node {
                id: id.to_string(),
                label,
                column: if uses && id == "rivers" {
                    0
                } else {
                    column(id)
                },
            });
        }
        self.streams.push(Stream {
            from: from.to_string(),
            to: to.to_string(),
            m3,
            source,
            usual_m3: None,
        });
    }
}
