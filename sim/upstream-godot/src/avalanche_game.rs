//! The avalanche model in the game (`upstream_sim::avalanche`, `docs/modules/avalanche.md`): the switch, the tables of the package, the weather
//! of every day and the danger levels of the season.
//!
//! It runs beside the basin and nothing reads it back, so discharge does not depend on it. Previews step copies of the basin only and never
//! this model. With the switch off, `Game::avalanches` is `None`, and a save holds no trace of it.

use std::path::Path;

use upstream_sim::avalanche::release::{LinkClosure, Release, ReleaseParams};
use upstream_sim::avalanche::{
    Avalanches, CellDay, DayOf, Params, RegionParams, Tables, WEATHER, Weather,
};

use crate::calendar::Date;
use crate::game::Game;
use crate::package::{LocalAdjust, VARIABLES};

const _: () = assert!(WEATHER == VARIABLES);

/// Danger levels of a season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeasonDanger {
    /// First day of `levels`.
    pub start: Option<Date>,
    /// Level by day and region ([`Avalanches::regions`]); 0: none, outside the winter months.
    pub levels: Vec<Vec<u8>>,
    /// Transport links that avalanches close: day after `start`, name of the link.
    #[serde(default)]
    pub closures: Vec<(u32, String)>,
}

/// Folder of the tables in a package.
pub const FOLDER: &str = "avalanche";

/// The model of a package and, where the package has tables of the transport links, the release onto them. `None` when `regions/<region>/avalanche.toml` is missing or off or the package has no tables.
pub fn load(
    package_dir: &Path,
    regions_dir: &Path,
    region: &str,
    game: &Game,
    seed: u64,
) -> Result<Option<(Avalanches, Option<Release>)>, String> {
    let file = regions_dir.join(region).join("avalanche.toml");
    let folder = package_dir.join(FOLDER);
    if !file.exists() || !folder.join(Tables::FILES[0]).exists() {
        return Ok(None);
    }
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let table = |p: &Path| -> Result<toml::Table, String> {
        read(p)?
            .parse()
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let own = table(&file)?;
    match own.get("enabled").and_then(toml::Value::as_bool) {
        Some(true) => {}
        Some(false) => return Ok(None),
        None => return Err(format!("{}: enabled must be true or false", file.display())),
    }
    let part = |t: &toml::Table, key: &str| {
        t.get(key)
            .cloned()
            .ok_or(format!("avalanche.toml: no [{key}]"))
    };
    let fail = |e: toml::de::Error| format!("avalanche.toml: {e}");
    let common = table(&regions_dir.join("common/avalanche.toml"))?;
    let params: Params = part(&common, "snow")?.try_into().map_err(fail)?;
    let region: RegionParams = part(&own, "region")?.try_into().map_err(fail)?;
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
    let model = Avalanches::new(params, region, tables, units, latitude, seed)?;
    let files = Release::FILES.map(|f| folder.join(f));
    if !own.contains_key("release") || !files.iter().all(|f| f.exists()) {
        return Ok(Some((model, None)));
    }
    let params: ReleaseParams = part(&own, "release")?.try_into().map_err(fail)?;
    let [a, b] = files.map(|f| read(&f));
    let release = Release::new(params, &months, model.cells(), [&a?, &b?], seed)?;
    Ok(Some((model, Some(release))))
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

    /// Steps the avalanche model through the days of the season and returns their danger levels; `None` while it is off. The season runs in one
    /// piece, because nothing in the basin waits for it and the threads then meet less often.
    pub(crate) fn run_avalanches(&mut self) -> Option<SeasonDanger> {
        let season = std::mem::take(&mut self.avalanche_weather);
        let mut model = self.avalanches.take()?;
        let mut release = self.avalanche_release.take();
        let mut out = SeasonDanger::default();
        if let Some(&(first, _)) = season.first() {
            let dates = &self.package().dates;
            let date = |d: usize| day_of(dates[d]);
            // A new game, or a save from before the model was on: the winter so far first, from the last bare day on.
            if model.last() != first.checked_sub(1).map(date) {
                let earlier: Vec<usize> = (self.first_day_of_snow(&model, first)..first).collect();
                let days: Vec<DayOf> = earlier.iter().map(|d| date(*d)).collect();
                let weather: Vec<Weather> = earlier
                    .iter()
                    .map(|d| plain(self.weather_values(*d)))
                    .collect();
                model.run(&days, &weather, |k, day| {
                    closed(release.as_mut(), days[k], &day.cells);
                });
            }
            let days: Vec<DayOf> = season.iter().map(|(d, _)| date(*d)).collect();
            let weather: Vec<Weather> = season.iter().map(|(_, v)| plain(v)).collect();
            out.start = Some(dates[first]);
            model.run(&days, &weather, |k, day| {
                let links = closed(release.as_mut(), days[k], &day.cells);
                out.closures
                    .extend(links.into_iter().map(|l| (k as u32, l)));
                out.levels
                    .push(day.regions.iter().map(|r| r.level.unwrap_or(0)).collect());
            });
        }
        self.avalanches = Some(model);
        self.avalanche_release = release;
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

fn plain(values: &[f32]) -> Weather<'_> {
    Weather { values, wind: None }
}
