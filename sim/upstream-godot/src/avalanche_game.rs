//! The avalanche model in the game (`upstream_sim::avalanche`, `docs/modules/avalanche.md`): the switches, the tables of the package, the
//! weather of every day and the danger levels of the season.
//!
//! - `danger` (on): layers of snow, drift and the danger level of the warning regions, for display.
//! - `events` (on, needs `danger`): avalanches by unit and day that a cadastre would record, for display.
//! - `level` (on, needs `danger`): the danger level comes from the forests of `avalanche_level.json`, in place of the ordered law in the file.
//! - `damage` (on, needs `events`): avalanches damage works on the days of a law of their own, in place of the snowfall rule of the hazards.
//! - `release` (off, needs `danger`): avalanches close transport links in place of the snow rule.
//!
//! It runs beside the basin and nothing reads the levels back, so discharge does not depend on them. Previews step copies of the basin only and
//! never this model. With the switches off, `Game::avalanches` is `None`, and a save holds no trace of it.

use std::path::Path;

use upstream_sim::avalanche::events::{EventParams, Events, Fallen, WorksParams};
use upstream_sim::avalanche::level::{LevelParams, Levels};
use upstream_sim::avalanche::problem::{Behind, Problem};
use upstream_sim::avalanche::release::{LinkClosure, Release, ReleaseParams};
use upstream_sim::avalanche::{
    Avalanches, CellDay, DayOf, Display, Params, RegionParams, Tables, WEATHER, Weather,
};
use upstream_sim::hazards::{HazardEvent, HazardKind};

use crate::calendar::Date;
use crate::game::Game;
use crate::package::{LocalAdjust, VARIABLES};

const _: () = assert!(WEATHER == VARIABLES);

/// What every text and view of the levels has to say.
pub const NOT_OFFICIAL: &str = "Simulated by the game, not an official avalanche bulletin.";

/// What lies behind a level, in whole numbers for the save: problem, band, aspect, then [`SCALES`] of the rest of [`Behind`].
pub type Reason = [i16; 11];
/// Parts of a mm (snowfall of one and three days, drifted snow, rain), of a degree, of a m/s, of a m of depth and of the share of water.
const SCALES: [f64; 8] = [10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 100.0, 1e4];

fn pack(b: &Behind) -> Reason {
    let values = [
        b.snow_1d, b.snow_3d, b.drift_3d, b.rain, b.air_c, b.wind, b.depth_m, b.wet,
    ];
    let mut r = [0; 11];
    r[..3].copy_from_slice(&[b.problem as i16, b.band as i16, b.aspect as i16]);
    for ((r, x), scale) in r[3..].iter_mut().zip(values).zip(SCALES) {
        *r = (x * scale).round() as i16;
    }
    r
}

/// The reason as numbers with units.
pub fn unpack(r: &Reason) -> Behind {
    let v = |k: usize| f64::from(r[k + 3]) / SCALES[k];
    Behind {
        problem: Problem::ALL
            .get(r[0].max(0) as usize)
            .copied()
            .unwrap_or_default(),
        band: r[1].max(0) as usize,
        aspect: r[2].clamp(0, 3) as usize,
        snow_1d: v(0),
        snow_3d: v(1),
        drift_3d: v(2),
        rain: v(3),
        air_c: v(4),
        wind: v(5),
        depth_m: v(6),
        wet: v(7),
    }
}

/// Danger levels of a season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeasonDanger {
    /// First day of `levels`.
    pub start: Option<Date>,
    /// Level by day and region ([`Avalanches::regions`]); 0: none, outside the winter months.
    pub levels: Vec<Vec<u8>>,
    /// Behind the levels, by day and region; a day without levels is empty.
    #[serde(default)]
    pub reasons: Vec<Vec<Reason>>,
    /// Days near the limit between the levels 2 and 3, shown as "2 to 3", by day and region as `levels`. For display and not in a save, so that saves stay
    /// as they were: empty in a loaded game until the next season, and the panel then says so.
    #[serde(skip)]
    pub between: Vec<Vec<bool>>,
    /// The game was loaded from a save without layers and without the weather behind them: the slopes began this season with the snow store of
    /// their unit as one settled layer, so the levels of its first two to three weeks are too low.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub short_history: bool,
    /// Transport links that avalanches close: day after `start`, name of the link.
    #[serde(default)]
    pub closures: Vec<(u32, String)>,
    /// Avalanches that a cadastre would record, for information: day after `start`, unit. `None` without the law, and until the first summer after its
    /// start when the weather of the autumn before is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<(u32, u32)>>,
}

impl SeasonDanger {
    /// Days of a region at the levels 1 to 4.
    pub fn days_by_level(&self, region: usize) -> [u32; 4] {
        let mut out = [0; 4];
        for day in &self.levels {
            if let Some(l @ 1..=4) = day.get(region) {
                out[usize::from(*l) - 1] += 1;
            }
        }
        out
    }

    pub fn reason(&self, region: usize, day: usize) -> Option<Behind> {
        self.reasons.get(day)?.get(region).map(unpack)
    }

    /// The line of the season report when a region reached level 4.
    pub fn message(&self, names: &[String]) -> Option<String> {
        let n = (0..names.len())
            .filter(|r| self.days_by_level(*r)[3] > 0)
            .count();
        let (day, levels) = self
            .levels
            .iter()
            .enumerate()
            .find(|(_, l)| l.contains(&4))?;
        let first = names.get(levels.iter().position(|l| *l == 4)?)?;
        let date = (0..day).fold(self.start?, |d, _| d.next_day());
        let all = names.len();
        let line = format!(
            "Avalanche danger reached level 4 in {n} of {all} warning regions, first on {date} ({first})."
        );
        Some(format!("{line} {NOT_OFFICIAL}"))
    }
}

/// A transport link that lies under avalanche paths, for the views only: its name, and by unit the release terrain above it, km2.
#[derive(Clone, Debug, PartialEq)]
pub struct ExposedLink {
    pub id: String,
    pub units: Vec<(usize, f64)>,
}

/// What keeps the danger levels out of a game that has them switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The package has no folder `avalanche/` (a lowland, an older package).
    NoTables,
    /// The tables do not fit the package or the rules.
    Unreadable,
}

impl Missing {
    /// One sentence for the player.
    pub fn text(self) -> &'static str {
        match self {
            Self::NoTables => {
                "This map has no avalanche tables, so this game shows no avalanche danger."
            }
            Self::Unreadable => {
                "The avalanche tables of this map cannot be read, so this game shows no avalanche danger."
            }
        }
    }
}

/// What the views need besides the levels; read again at every load.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// Names of the warning regions, or their codes in a package without names.
    pub names: Vec<String>,
    /// Lower edges of the elevation bands, m.
    pub band_from_m: Vec<f64>,
    pub links: Vec<ExposedLink>,
    /// Lines between the regions for the map; empty in a package without them.
    pub outlines: Vec<crate::avalanche_outlines::Outline>,
    /// The slopes of the next season begin with the snow store of their unit ([`SeasonDanger::short_history`]).
    pub laid: bool,
    pub missing: Option<Missing>,
}

/// Folder of the tables in a package.
pub const FOLDER: &str = "avalanche";
/// Names of the warning regions in it: `id,name`.
pub const NAMES: &str = "region_names.csv";

/// The parts of the model that a game runs.
#[derive(Default)]
pub struct Loaded {
    pub danger: Option<Avalanches>,
    pub release: Option<Release>,
    pub events: Option<Events>,
    pub facts: Facts,
}

/// `[switches]` of `regions/<region>/avalanche.toml`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Switches {
    danger: bool,
    release: bool,
    #[serde(default)]
    damage: bool,
    #[serde(default)]
    events: bool,
    #[serde(default)]
    level: bool,
}

fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn table(p: &Path) -> Result<toml::Table, String> {
    read(p)?
        .parse()
        .map_err(|e| format!("{}: {e}", p.display()))
}

fn part<T: serde::de::DeserializeOwned>(t: &toml::Table, key: &str) -> Result<T, String> {
    t.get(key)
        .cloned()
        .ok_or(format!("avalanche.toml: no [{key}]"))?
        .try_into()
        .map_err(|e| format!("avalanche.toml: {e}"))
}

/// A law beside `avalanche.toml`.
fn json<T: serde::de::DeserializeOwned>(region: &Path, file: &str) -> Result<T, String> {
    serde_json::from_str(&read(&region.join(file))?).map_err(|e| format!("{file}: {e}"))
}

/// How the region shows the levels; plain levels without the file.
fn display(region: &Path) -> Result<Display, String> {
    let file = region.join(Display::FILE);
    if !file.exists() {
        return Ok(Display::default());
    }
    toml::from_str(&read(&file)?).map_err(|e| format!("{}: {e}", file.display()))
}

/// The model of a package. Nothing when `regions/<region>/avalanche.toml` is missing or `danger` is off; a reason in [`Facts::missing`] when the
/// package has no tables or wrong ones. The release needs tables of the transport links; without them the snow rule of the links stays.
pub fn load(
    package_dir: &Path,
    regions_dir: &Path,
    region: &str,
    game: &Game,
    seed: u64,
) -> Result<Loaded, String> {
    let file = regions_dir.join(region).join("avalanche.toml");
    if !file.exists() {
        return Ok(Loaded::default());
    }
    let own = table(&file)?;
    let on: Switches = part(&own, "switches")?;
    if (on.release || on.level || on.events) && !on.danger {
        return Err("avalanche.toml: release, level and events need danger".into());
    }
    if on.damage && !on.events {
        return Err("avalanche.toml: damage needs events".into());
    }
    if !on.danger {
        return Ok(Loaded::default());
    }
    let common = table(&regions_dir.join("common/avalanche.toml"))?;
    let params: Params = part(&common, "snow")?;
    let mut rules: RegionParams = part(&own, "region")?;
    let region = regions_dir.join(region);
    let shown = display(&region)?;
    rules.band_2_3 = shown.band_2_3;
    let release = on
        .release
        .then(|| part::<ReleaseParams>(&own, "release"))
        .transpose()?;
    let terrain: toml::Table = part(&common, "terrain")?;
    let band_from_m = part(&terrain, "band_from_m")?;
    let without = |missing| Loaded {
        facts: Facts {
            missing: Some(missing),
            ..Facts::default()
        },
        ..Loaded::default()
    };
    let folder = package_dir.join(FOLDER);
    if !folder.join(Tables::FILES[0]).exists() {
        return Ok(without(Missing::NoTables));
    }
    let months = params.months.clone();
    match with_tables(&folder, game, seed, (params, rules, release)) {
        Ok(mut loaded) => {
            loaded.facts.band_from_m = band_from_m;
            if on.level {
                let rule: LevelParams = part(&own, "level")?;
                let (law, centres) = (json(&region, &rule.law)?, json(&region, &rule.centres)?);
                let new = |m: Avalanches| {
                    let levels =
                        Levels::new(&law, &rule, &centres, m.regions(), shown.band_level_3)?;
                    Ok::<_, String>(m.with_levels(levels))
                };
                loaded.danger = loaded.danger.map(new).transpose()?;
            }
            let units = folder.join(Events::FILE);
            // A package from before the table shows no avalanches.
            if let (true, Some(model), true) = (on.events, &loaded.danger, units.exists()) {
                let rule: EventParams = part(&own, "events")?;
                let law = json(&region, &rule.law)?;
                let (cells, text) = (model.cells(), read(&units)?);
                let mut events = Events::new(&rule, &law, &months, cells, &text, seed)?;
                if on.damage && game.hazards.is_some() {
                    let works: WorksParams = part(&own, "works")?;
                    let law = json(&region, &works.law)?;
                    events = events.with_works(&rule, &works, &law)?;
                }
                loaded.events = Some(events);
            }
            Ok(loaded)
        }
        Err(e) => {
            eprintln!("avalanche tables: {e}");
            Ok(without(Missing::Unreadable))
        }
    }
}

fn with_tables(
    folder: &Path,
    game: &Game,
    seed: u64,
    (params, rules, release): (Params, RegionParams, Option<ReleaseParams>),
) -> Result<Loaded, String> {
    let [a, b, c, d] = Tables::FILES.map(|f| read(&folder.join(f)));
    let package = game.package();
    let tables = Tables::parse([&a?, &b?, &c?, &d?], package.units())?;
    let correction = package.params.land.snow_correction;
    let units = package
        .geometry
        .iter()
        .map(|g| (g.mean_elevation_m, correction))
        .collect();
    // One sun for the country, at the mean latitude of its slopes.
    let latitude = tables
        .cells
        .iter()
        .map(|c| package.latitude_deg[c.unit])
        .sum::<f64>()
        / tables.cells.len().max(1) as f64;
    let months = params.months.clone();
    let model = Avalanches::new(params, rules, tables, units, latitude, seed)?;
    let names = folder.join(NAMES);
    let names = if names.exists() {
        read(&names)?
    } else {
        String::new()
    };
    let links = folder.join(Release::FILES[1]);
    let ids: Vec<&str> = model.regions().iter().map(|r| r.id.as_str()).collect();
    let mut facts = Facts {
        outlines: crate::avalanche_outlines::load(folder, &ids),
        names: region_names(&model, &names),
        ..Facts::default()
    };
    let mut drawn = None;
    if links.exists() {
        let links = read(&links)?;
        facts.links = exposed(&model, &links)?;
        let units = folder.join(Release::FILES[0]);
        if let Some(p) = release.filter(|_| units.exists()) {
            let texts = [&read(&units)?[..], &links];
            drawn = Some(Release::new(p, &months, model.cells(), texts, seed)?);
        }
    }
    Ok(Loaded {
        danger: Some(model),
        release: drawn,
        events: None,
        facts,
    })
}

/// Names of the regions from `id,name` lines, else their codes.
fn region_names(model: &Avalanches, text: &str) -> Vec<String> {
    let names: std::collections::BTreeMap<&str, &str> =
        text.lines().filter_map(|l| l.split_once(',')).collect();
    model
        .regions()
        .iter()
        .map(|r| {
            names
                .get(r.id.as_str())
                .unwrap_or(&r.id.as_str())
                .to_string()
        })
        .collect()
}

/// The links of `link_release.csv` ([`Release::LINKS`]) with the release terrain above them.
fn exposed(model: &Avalanches, text: &str) -> Result<Vec<ExposedLink>, String> {
    let mut out: Vec<ExposedLink> = Vec::new();
    for line in text.lines().skip(1) {
        let wrong = || format!("{}: {line}", Release::FILES[1]);
        let [id, unit, share] = line.split(',').collect::<Vec<_>>()[..] else {
            return Err(wrong());
        };
        let unit: usize = unit.parse().map_err(|_| wrong())?;
        let share: f64 = share.parse().map_err(|_| wrong())?;
        let terrain: f64 = model
            .cells()
            .iter()
            .filter(|c| c.unit == unit)
            .map(|c| c.release_km2.iter().sum::<f64>())
            .sum();
        if out.last().is_none_or(|l| l.id != id) {
            out.push(ExposedLink {
                id: id.to_string(),
                units: Vec::new(),
            });
        }
        let last = out.last_mut().expect("pushed");
        last.units.push((unit, share * terrain));
    }
    Ok(out)
}

/// The day of the model for a date.
pub fn day_of(date: Date) -> DayOf {
    DayOf {
        year: date.year,
        month: date.month,
        day_of_year: date.day_of_year(),
    }
}

impl Game {
    /// The avalanche model, `None` while it is off.
    pub fn avalanches(&self) -> Option<&Avalanches> {
        self.avalanches.as_ref()
    }

    /// Whether avalanches close transport links in place of the snow rule.
    pub fn has_avalanche_release(&self) -> bool {
        self.avalanche_release.is_some()
    }

    /// Whether the avalanches that damage works have a law of the snow model in place of the daily rule of the hazards.
    pub fn has_avalanche_damage(&self) -> bool {
        let events = self.avalanche_events.as_ref();
        events.is_some_and(Events::has_works)
    }

    /// Keeps the weather of a day of the season for [`Game::run_avalanches`]; `adjust` holds the effects of the land use on it, as in
    /// [`crate::package::Package::forcing_adjusted`].
    pub(crate) fn book_avalanche_weather(&mut self, day: usize, adjust: Option<&[LocalAdjust]>) {
        if self.avalanches.is_none() {
            return;
        }
        let mut values = self.weather_values(day).to_vec();
        for (v, a) in values
            .as_chunks_mut::<VARIABLES>()
            .0
            .iter_mut()
            .zip(adjust.unwrap_or_default())
        {
            v[0] = (f64::from(v[0]) * a.p_scale).max(0.0) as f32;
            v[1] = (f64::from(v[1]) + a.dt_min) as f32;
            v[2] = (f64::from(v[2]) + a.dt_max) as f32;
        }
        self.avalanche_weather.push((day, values));
    }

    /// Before the first day of a season: brings a new model, or one that the save did not hold, to the evening before.
    ///
    /// 1. The winter so far is played from the last bare day (31 August) on, while its weather is known. The slopes are then those of a game that
    ///    always had the model, but for effects of the land use on the weather.
    /// 2. A save keeps no generated weather of earlier days. Then every slope starts with the snow store of its unit ([`Avalanches::lay_snow`]).
    pub(crate) fn catch_up_avalanches(&mut self, first: usize) {
        let Some(mut model) = self.avalanches.take() else {
            return;
        };
        let mut release = self.avalanche_release.take();
        let mut events = self.avalanche_events.take();
        let dates = &self.package().dates;
        let date = |d: usize| day_of(dates[d]);
        if let Some(before) = first.checked_sub(1)
            && model.last() != Some(date(before))
        {
            let earlier: Vec<usize> = (self.first_day_of_snow(&model, first)..first).collect();
            let weather: Vec<&[f32]> = earlier.iter().map(|d| self.weather_values(*d)).collect();
            if weather.iter().all(|v| v[0].is_finite()) {
                let days: Vec<DayOf> = earlier.iter().map(|d| date(*d)).collect();
                let weather: Vec<Weather> = weather.into_iter().map(plain).collect();
                let bare = days
                    .first()
                    .is_some_and(|d| d.day_of_year == model.first_day());
                if let (true, Some(events)) = (bare, &mut events) {
                    events.begin();
                }
                model.run(&days, &weather, |k, day| {
                    closed(release.as_mut(), days[k], &day.cells);
                    fallen(events.as_mut(), days[k], &day.cells);
                });
            } else {
                let swe: Vec<f64> = self.basin().columns.iter().map(|c| c.snow).collect();
                model.lay_snow(&swe, date(before));
                self.avalanche_facts.laid = true;
            }
        }
        self.avalanches = Some(model);
        self.avalanche_release = release;
        self.avalanche_events = events;
    }

    /// Steps the avalanche model through the days of the season and returns their danger levels; `None` while it is off. The season runs in one
    /// piece, because nothing in the basin waits for it and the threads then meet less often. With the switch `damage` it also puts its avalanches into
    /// `hazards`, the triggers of the season. In the months without the law, and until its memory is whole, those of the daily rule stay.
    pub(crate) fn run_avalanches(
        &mut self,
        hazards: &mut Vec<(Date, HazardEvent)>,
    ) -> Option<SeasonDanger> {
        let season = std::mem::take(&mut self.avalanche_weather);
        let mut model = self.avalanches.take()?;
        let mut release = self.avalanche_release.take();
        let mut events = self.avalanche_events.take();
        // Days whose damages come from the law, and these damages.
        let (mut own, mut works) = (Vec::new(), Vec::new());
        let mut out = SeasonDanger {
            short_history: std::mem::take(&mut self.avalanche_facts.laid),
            ..SeasonDanger::default()
        };
        if let Some(&(first, _)) = season.first() {
            let dates = &self.package().dates;
            let days: Vec<DayOf> = season.iter().map(|(d, _)| day_of(dates[*d])).collect();
            let weather: Vec<Weather> = season.iter().map(|(_, v)| plain(v)).collect();
            out.start = Some(dates[first]);
            model.run(&days, &weather, |k, day| {
                let links = closed(release.as_mut(), days[k], &day.cells);
                out.closures
                    .extend(links.into_iter().map(|l| (k as u32, l)));
                if let Some(day) = fallen(events.as_mut(), days[k], &day.cells) {
                    let list = out.events.get_or_insert_default();
                    list.extend(day.units.into_iter().map(|u| (k as u32, u as u32)));
                    let date = dates[first + k];
                    let law = events.as_ref().filter(|e| e.has_works());
                    if law.is_some_and(|e| e.months().contains(&date.month)) {
                        own.push(date);
                    }
                    works.extend(day.works.into_iter().map(|w| (date, w)));
                }
                out.levels
                    .push(day.regions.iter().map(|r| r.level.unwrap_or(0)).collect());
                out.between
                    .push(day.regions.iter().map(|r| r.between).collect());
                let winter = day.regions.iter().any(|r| r.level.is_some());
                let reasons = day.regions.iter().filter(|_| winter);
                out.reasons.push(reasons.map(|r| pack(&r.behind)).collect());
            });
        }
        self.avalanches = Some(model);
        self.avalanche_release = release;
        self.avalanche_events = events;
        if !own.is_empty() {
            hazards.retain(|(date, e)| e.kind != HazardKind::Avalanche || !own.contains(date));
            hazards.extend(works.into_iter().map(|(date, (unit, magnitude))| {
                let kind = HazardKind::Avalanche;
                (
                    date,
                    HazardEvent {
                        unit,
                        kind,
                        magnitude,
                    },
                )
            }));
            hazards.sort_by_key(|(date, _)| *date);
        }
        Some(out)
    }

    fn weather_values(&self, day: usize) -> &[f32] {
        let package = self.package();
        let n = package.units() * VARIABLES;
        &package.forcing[day * n..(day + 1) * n]
    }

    /// Index of the last day up to `day` on which the slopes start bare; 0 at the start of the record.
    fn first_day_of_snow(&self, model: &Avalanches, day: usize) -> usize {
        let dates = &self.package().dates;
        (0..=day)
            .rev()
            .take(367)
            .find(|d| dates[*d].day_of_year() == model.first_day())
            .unwrap_or(0)
    }
}

/// Names of the links that avalanches close on a day.
fn closed(release: Option<&mut Release>, day: DayOf, cells: &[CellDay]) -> Vec<String> {
    let Some(release) = release else {
        return Vec::new();
    };
    let means: Vec<_> = cells.iter().map(|c| c.means).collect();
    let closures = release.step(day, &means, |_, _| {});
    let name = |c: &LinkClosure| release.links()[c.link].id.clone();
    closures.iter().map(name).collect()
}

/// The avalanches of a day; `None` without the law or while its memory is not whole.
fn fallen(events: Option<&mut Events>, day: DayOf, cells: &[CellDay]) -> Option<Fallen> {
    let events = events?;
    let means: Vec<_> = cells.iter().map(|c| c.means).collect();
    let fallen = events.step(day, &means);
    events.ready().then_some(fallen)
}

fn plain(values: &[f32]) -> Weather<'_> {
    Weather { values, wind: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_keeps_its_numbers() {
        let b = Behind {
            problem: Problem::WindSlab,
            band: 3,
            aspect: 1,
            snow_1d: 12.3,
            snow_3d: 45.6,
            drift_3d: 7.8,
            rain: 0.4,
            air_c: -11.2,
            wind: 14.5,
            depth_m: 1.87,
            wet: 0.0123,
        };
        assert_eq!(unpack(&pack(&b)), b);
        // A season of a save from before the reasons.
        let old = rmp_serde::to_vec_named(&std::collections::BTreeMap::from([(
            "levels",
            vec![vec![2, 4]],
        )]));
        let old: SeasonDanger = rmp_serde::from_slice(&old.unwrap()).unwrap();
        assert_eq!(
            (old.days_by_level(1), old.reason(1, 0)),
            ([0, 0, 0, 1], None)
        );
    }

    #[test]
    fn the_switches_of_the_shipped_tables() {
        let text = include_str!("../../../regions/austria/avalanche.toml");
        let own: toml::Table = text.parse().unwrap();
        let on: Switches = part(&own, "switches").unwrap();
        assert!(on.danger && on.level && on.events && on.damage && !on.release);
        // The laws of the game are those that were tested.
        let austria = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions/austria");
        let research = austria.join("../../docs/research");
        for (law, frozen) in [
            ("avalanche_events.json", "avalanche-2026b/release.json"),
            ("avalanche_works.json", "avalanche-2026c/damage.json"),
            ("avalanche_level.json", "avalanche-2026c/level.json"),
        ] {
            let (law, frozen) = (austria.join(law), research.join(frozen));
            assert_eq!(read(&law).unwrap(), read(&frozen).unwrap());
        }
        let works = part::<WorksParams>(&own, "works").unwrap();
        assert_eq!(
            (works.law.as_str(), works.limit, works.quiet_days),
            ("avalanche_works.json", 0.004459, 2)
        );
        let level = part::<LevelParams>(&own, "level").unwrap();
        assert_eq!(
            (level.law.as_str(), level.service.as_str()),
            ("avalanche_level.json", "at")
        );
        assert_eq!(
            part::<EventParams>(&own, "events").unwrap().law,
            "avalanche_events.json"
        );
        let rules = part::<RegionParams>(&own, "region").unwrap();
        part::<ReleaseParams>(&own, "release").unwrap();
        // The width of the test of section 27 of the research, for the limit of this law.
        let shown = display(&austria).unwrap();
        assert_eq!((shown.band_2_3, rules.cuts[1]), (0.495516, -0.2469));
        assert_eq!(display(Path::new("nowhere")).unwrap(), Display::default());
    }
}
