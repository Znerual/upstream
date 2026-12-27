//! Read-only accessors of the simulated avalanche danger for the views (`docs/modules/avalanche.md`, section 5). Everything speaks of the last
//! season played and is empty while the model is off, in a package without its tables, and in a loaded game until the first season ends when the save
//! was made without the model. Every view of a level has to show `avalanche_disclaimer`.

use godot::prelude::*;

use upstream_sim::avalanche::problem::{Behind, Problem};

use crate::actions_api::UpstreamActions;
use crate::avalanche_game::{Facts, NOT_OFFICIAL, SeasonDanger};
use crate::avalanche_outlines;

/// Names of the levels 1 to 4 on the European scale; level 4 stands for 4 and 5.
pub const LEVELS: [&str; 4] = [
    "Low danger",
    "Moderate danger",
    "Considerable danger",
    "High danger",
];

pub fn problem_id(p: Problem) -> &'static str {
    match p {
        Problem::None => "none",
        Problem::NewSnow => "new_snow",
        Problem::WindSlab => "wind_slab",
        Problem::OldSnow => "old_snow",
        Problem::WetSnow => "wet_snow",
    }
}

/// Name of a problem and what it means in the model.
pub fn problem_text(p: Problem) -> [&'static str; 2] {
    match p {
        Problem::None => [
            "No main problem",
            "The snow holds well on most steep slopes.",
        ],
        Problem::NewSnow => [
            "New snow",
            "Much snow fell in a short time and has not yet bonded with the snow below.",
        ],
        Problem::WindSlab => [
            "Wind slab",
            "Wind moved loose snow over the ridges and laid it down as a slab on the sheltered slopes.",
        ],
        Problem::OldSnow => [
            "Old snow",
            "A weak layer inside the older snow can still break.",
        ],
        Problem::WetSnow => [
            "Wet snow",
            "Melt or rain made the snow wet, and it loses its strength.",
        ],
    }
}

pub const ASPECTS: [&str; 4] = ["North", "East", "South", "West"];

/// Lower and upper edge of an elevation band, m; the highest band has no upper edge (-1).
pub fn band_m(facts: &Facts, band: usize) -> [f64; 2] {
    let edge = |k: usize| facts.band_from_m.get(k).copied().unwrap_or(-1.0);
    [edge(band), edge(band + 1)]
}

fn describe(d: &mut VarDictionary, facts: &Facts, b: &Behind) {
    d.set("problem", problem_id(b.problem));
    let [name, text] = problem_text(b.problem);
    d.set("problem_name", name);
    d.set("problem_text", text);
    let [from, to] = band_m(facts, b.band);
    d.set("from_m", from);
    d.set("to_m", to);
    d.set("aspect", b.aspect as i64);
    d.set("aspect_name", ASPECTS[b.aspect]);
    for (key, value) in [
        ("snow_1d_mm", b.snow_1d),
        ("snow_3d_mm", b.snow_3d),
        ("drift_3d_mm", b.drift_3d),
        ("rain_mm", b.rain),
        ("air_c", b.air_c),
        ("wind_ms", b.wind),
        ("depth_m", b.depth_m),
        ("wet_percent", 100.0 * b.wet),
    ] {
        d.set(key, value);
    }
}

impl UpstreamActions {
    /// Names and links, and the levels of the last season.
    fn avalanche_view<R>(&self, f: impl FnOnce(&Facts, Option<&SeasonDanger>) -> R) -> Option<R> {
        let sim = self.sim.as_ref()?.bind();
        let facts = &sim.game.as_ref()?.avalanche_facts;
        let last = self.campaign.as_ref().and_then(|c| c.last());
        Some(f(facts, last.and_then(|o| o.report.avalanches.as_ref())))
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game computes avalanche danger.
    #[func]
    fn avalanche_on(&self) -> bool {
        self.avalanche_view(|f, _| !f.names.is_empty())
            .unwrap_or(false)
    }

    /// Why the game shows no avalanche danger although it is switched on; empty when nothing is missing.
    #[func]
    fn avalanche_note(&self) -> GString {
        let text = self.avalanche_view(|f, _| f.missing.map_or("", |m| m.text()));
        GString::from(text.unwrap_or_default())
    }

    /// One sentence that every view of the levels shows: simulated, not an official bulletin.
    #[func]
    fn avalanche_disclaimer(&self) -> GString {
        GString::from(NOT_OFFICIAL)
    }

    /// Names of the levels 1 to 4; 4 stands for the levels 4 and 5 of the European scale.
    #[func]
    fn avalanche_level_names(&self) -> PackedStringArray {
        LEVELS.iter().map(|s| GString::from(*s)).collect()
    }

    /// The warning regions, in the order of all other lists: `id` (code of the warning services), `name`, `units` with release terrain in the region
    /// and `share` of the region's release terrain in each.
    #[func]
    fn avalanche_regions(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some(sim) = self.sim.as_ref() else {
            return out;
        };
        let sim = sim.bind();
        let Some((game, model)) = sim.game.as_ref().and_then(|g| Some((g, g.avalanches()?))) else {
            return out;
        };
        for (r, name) in model.regions().iter().zip(&game.avalanche_facts.names) {
            let mut shares = std::collections::BTreeMap::new();
            for &(cell, w) in &r.cells {
                *shares.entry(model.cells()[cell].unit).or_insert(0.0) += w;
            }
            let mut d = VarDictionary::new();
            d.set("id", r.id.as_str());
            d.set("name", name.as_str());
            let units: PackedInt64Array = shares.keys().map(|u| *u as i64).collect();
            let shares: PackedFloat64Array = shares.values().copied().collect();
            d.set("units", &units);
            d.set("share", &shares);
            out.push(&d.to_variant());
        }
        out
    }

    /// The warning region of every unit that holds most of its release terrain; -1 without any. For a map by units.
    #[func]
    fn avalanche_unit_regions(&self) -> PackedInt32Array {
        let Some(sim) = self.sim.as_ref() else {
            return PackedInt32Array::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return PackedInt32Array::new();
        };
        let units = game.package().units();
        game.avalanches()
            .map(|m| m.unit_regions(units))
            .unwrap_or_default()
            .into_iter()
            .map(|r| r.map_or(-1, |r| r as i32))
            .collect()
    }

    /// The last season: `year`, `season` (0 winter to 3 autumn), `days`, `start` (year-month-day), `highest` (level by region), `level_days` (days
    /// at the levels 1 to 4 for every region, four numbers each), `short_history` (a loaded save had no snow layers: too low levels at first). Empty without levels. Danger levels exist from November to April.
    #[func]
    fn avalanche_season(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        self.avalanche_view(|facts, danger| {
            let Some((a, start)) = danger.and_then(|a| Some((a, a.start?))) else {
                return;
            };
            d.set("year", i64::from(start.season_year()));
            d.set("season", start.season().index() as i64);
            d.set("days", a.levels.len() as i64);
            d.set("short_history", a.short_history);
            d.set("start", start.to_string().as_str());
            let counts: Vec<[u32; 4]> =
                (0..facts.names.len()).map(|r| a.days_by_level(r)).collect();
            let highest: PackedByteArray = counts
                .iter()
                .map(|c| c.iter().rposition(|n| *n > 0).map_or(0, |k| k as u8 + 1))
                .collect();
            let level_days: PackedInt32Array = counts.iter().flatten().map(|n| *n as i32).collect();
            d.set("highest", &highest);
            d.set("level_days", &level_days);
        });
        d
    }

    /// Level of every region on a day of the last season (from 0): 1 to 4, 0 without a level.
    #[func]
    fn avalanche_levels(&self, day: i64) -> PackedByteArray {
        let day = usize::try_from(day).unwrap_or(usize::MAX);
        self.avalanche_view(|_, a| a?.levels.get(day).map(|l| PackedByteArray::from(&l[..])))
            .flatten()
            .unwrap_or_default()
    }

    /// Regions near the limit between the levels 2 and 3 on a day of the last season (from 0), shown as "2 to 3": 1, else 0. Empty in a loaded game until
    /// the next season, because a save does not hold it.
    #[func]
    fn avalanche_between(&self, day: i64) -> PackedByteArray {
        let day = usize::try_from(day).unwrap_or(usize::MAX);
        self.avalanche_view(|_, a| {
            Some(a?.between.get(day)?.iter().map(|b| u8::from(*b)).collect())
        })
        .flatten()
        .unwrap_or_default()
    }

    /// Level of a region on every day of the last season.
    #[func]
    fn avalanche_region_levels(&self, region: i64) -> PackedByteArray {
        let r = usize::try_from(region).unwrap_or(usize::MAX);
        self.avalanche_view(|_, a| {
            let days = a?.levels.iter();
            Some(days.map(|l| l.get(r).copied().unwrap_or(0)).collect())
        })
        .flatten()
        .unwrap_or_default()
    }

    /// Behind the level of a region on a day: `level`, `level_name`; `problem` (`none`, `new_snow`, `wind_slab`, `old_snow`, `wet_snow`), `problem_name`,
    /// `problem_text`; where it is largest: `from_m`, `to_m` (-1: no upper edge), `aspect` (0 north, 1 east, 2 south, 3 west), `aspect_name`; the
    /// snowfall of the day and of three days, drifted snow of three days and rain, mm water (`snow_1d_mm`, `snow_3d_mm`, `drift_3d_mm`, `rain_mm`);
    /// `air_c` and `wind_ms` (on the ridges), means of the day at the slopes; `depth_m` and `wet_percent` (liquid water, share of the volume) of the snow;
    /// `note`. Empty on a day without a level.
    #[func]
    fn avalanche_why(&self, region: i64, day: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Ok(r), Ok(day)) = (usize::try_from(region), usize::try_from(day)) else {
            return d;
        };
        self.avalanche_view(|facts, a| {
            let a = a?;
            let level = *a.levels.get(day)?.get(r)?;
            let name = LEVELS.get(usize::from(level).checked_sub(1)?)?;
            d.set("level", i64::from(level));
            d.set("level_name", *name);
            describe(&mut d, facts, &a.reason(r, day)?);
            d.set("note", NOT_OFFICIAL);
            Some(())
        });
        d
    }

    /// Avalanches of the last season that an event cadastre would record, one entry each: `days` (from 0) and `units`. `on` is false without the law and in
    /// a loaded game until the first autumn whose weather is known. For information: they close and damage nothing.
    #[func]
    fn avalanche_events(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        self.avalanche_view(|_, a| {
            let events = a.and_then(|a| a.events.as_ref());
            let list = || events.into_iter().flatten();
            let days: PackedInt32Array = list().map(|e| e.0 as i32).collect();
            let units: PackedInt32Array = list().map(|e| e.1 as i32).collect();
            d.set("on", events.is_some());
            d.set("days", &days);
            d.set("units", &units);
        });
        d
    }

    /// Outlines of the warning regions, every line once: `a` and `b` (positions in `avalanche_regions` of the regions beside it; -1 outside, or for a
    /// region without danger levels), `outer` (outer edge of all regions, near the national border) and `points` (display-grid cells, x east, y south, as
    /// `border_lines`). Empty in a package from before the outlines.
    #[func]
    fn avalanche_region_lines(&self) -> VarArray {
        let mut out = VarArray::new();
        self.avalanche_view(|facts, _| {
            for l in &facts.outlines {
                let mut d = VarDictionary::new();
                let [a, b] = l.regions.map(|r| r.map_or(-1, |r| r as i64));
                d.set("a", a);
                d.set("b", b);
                d.set("outer", l.outer);
                let points: PackedVector2Array =
                    l.points.iter().map(|p| Vector2::new(p[0], p[1])).collect();
                d.set("points", &points);
                out.push(&d.to_variant());
            }
        });
        out
    }

    /// The warning regions as areas inside their outlines, on a display grid of `width` by `height` cells with `scale` texels a cell and side:
    /// `texels` (row by row, position in `avalanche_regions` plus one, 0 outside) and `middles` (a point inside every region in display-grid cells,
    /// infinite without one). Empty in a package without outlines.
    #[func]
    fn avalanche_region_areas(&self, width: i64, height: i64, scale: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let size = [width, height].map(|v| v.max(0) as usize);
        let areas = self.avalanche_view(|facts, _| {
            let regions = facts.names.len();
            avalanche_outlines::areas(&facts.outlines, regions, size, scale.clamp(1, 8) as usize)
        });
        if let Some(a) = areas.flatten() {
            d.set("texels", &PackedByteArray::from(a.texels));
            let middles: PackedVector2Array = a
                .middles
                .iter()
                .map(|m| m.map_or(Vector2::INF, |[x, y]| Vector2::new(x, y)))
                .collect();
            d.set("middles", &middles);
        }
        d
    }

    /// Transport links under avalanche paths, for information only (they close by the snow rule): `link` (name in the transport tables), `units` and the
    /// release terrain above the link in each, `km2`. Protected motorways are in the list, although snow does not close them.
    #[func]
    fn avalanche_links(&self) -> VarArray {
        let mut out = VarArray::new();
        self.avalanche_view(|facts, _| {
            for l in &facts.links {
                let mut d = VarDictionary::new();
                d.set("link", l.id.as_str());
                let units: PackedInt64Array = l.units.iter().map(|u| u.0 as i64).collect();
                let km2: PackedFloat64Array = l.units.iter().map(|u| u.1).collect();
                d.set("units", &units);
                d.set("km2", &km2);
                out.push(&d.to_variant());
            }
        });
        out
    }
}
