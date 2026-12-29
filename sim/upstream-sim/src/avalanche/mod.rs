//! Avalanche danger from a layered snow cover on slopes, with wind drift (`docs/modules/avalanche.md`, research in
//! `docs/research/avalanche.md`).
//!
//! The model runs beside the snow store of the land column and gives nothing back to it. A **cell** is the release terrain of one unit in one
//! elevation band, with a slope of 38 degrees for each of the four aspects. Every day has two steps of twelve hours:
//!
//! 1. weather of the step on the cell from the daily weather of the unit,
//! 2. the snow of every slope ([`column`]),
//! 3. drift: above a threshold wind (Li and Pomeroy 1997, J. Appl. Meteorol. 36, 1205, eq. 3) loose snow moves from the slopes that face the
//!    wind to those behind the crest, at the rate of Pomeroy 1991 (IAHS Publ. 205, 131, transport up to 5 m).
//!
//! Then come the stability of the slopes and the danger level of the regions ([`danger`]). The weather has no wind direction: it is drawn once a
//! day for the whole country from the wind rose of every unit, as a function of the seed and the date, so that no generator has a state.
//!
//! **Interface for releases.** [`Avalanches::run`] hands over a [`Day`] at a time: every region with its level, and every cell with the new snow, the
//! deposit and the stability of its slopes ([`Avalanches::cells`] gives unit, band and release terrain in the same order). A release law reads it on
//! the day itself and writes one event for every transport link and day, with a duration if it knows one.

pub mod column;
pub mod danger;
pub mod events;
mod fast;
pub mod level;
pub mod problem;
pub mod release;
pub mod sun;
pub mod terrain;

use std::collections::BTreeMap;

use column::{Slope, Stability, Step};
use danger::{Extreme, Law, RegionMeans, RegionSnow};
use events::Past;
use level::Levels;
use problem::{Behind, ProblemParams};
use rayon::prelude::*;

/// Values per unit in the weather of a day: precipitation (mm), minimum and maximum temperature (degrees C), vapour pressure (kPa),
/// solar radiation (MJ m-2) and wind at 2 m (m s-1).
pub const WEATHER: usize = 6;
/// Steps a day.
const STEPS: usize = 2;
/// Days that a thread steps a cell through before the regions are evaluated.
const BLOCK: usize = 16;
const SECONDS: f64 = 43_200.0;
/// Wind at 2 m over wind at 10 m: Allen et al. 1998 (FAO-56), eq. 47.
const WIND_2M: f64 = 0.748;
/// Aspects with less release terrain than this do not count for the worst aspect, km2.
const MIN_ASPECT_KM2: f64 = 0.02;
/// Smallest ratio of stress and strength in the logarithms.
const MIN_RATIO: f64 = 0.05;
/// Sectors of a wind rose, north first, clockwise.
pub const SECTORS: usize = 8;

/// Parameters (`regions/common/avalanche.toml`; the law and the wind on slopes come from the region's table).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// Fall of the temperature with height, K m-1, and of the vapour pressure (relative), m-1.
    pub lapse_k_m: f64,
    pub vapour_lapse_m: f64,
    /// Precipitation is all snow at 0 and all rain at this temperature, degrees C.
    pub rain_above_c: f64,
    /// Length over which drifting snow settles, m, and the part of it that sublimates.
    pub lee_length_m: f64,
    pub drift_loss: f64,
    /// Days of the year between which there is no snow cover: it is cleared on the last.
    pub summer: [u32; 2],
    /// Months with a danger level.
    pub months: Vec<u32>,
    pub problem: ProblemParams,
}

/// What a region adds: the wind over open slopes against the wind of the weather at 10 m, the difference of the solar time, the law.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionParams {
    pub slope_wind: f64,
    pub solar_offset_h: f64,
    pub features: BTreeMap<String, [f64; 3]>,
    pub cuts: Vec<f64>,
    /// A law of its own for the highest level; `cuts` then ends below it.
    #[serde(default)]
    pub extreme: Option<Extreme>,
    /// Half-width of the band around the limit between the levels 2 and 3 in which a day is shown as "2 to 3"; 0: none. From a file of its own
    /// ([`Display`]).
    #[serde(skip)]
    pub band_2_3: f64,
}

/// How a region shows the danger level (`avalanche_display.toml`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    /// [`RegionParams::band_2_3`].
    pub band_2_3: f64,
    /// The same for the law from forests: half-width of the chance of level 3 or more around its limit.
    #[serde(default)]
    pub band_level_3: f64,
}

impl Display {
    pub const FILE: &'static str = "avalanche_display.toml";
}

/// Release terrain of a unit in an elevation band.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub unit: usize,
    pub band: usize,
    /// Height of the slopes, m.
    pub height_m: f64,
    /// Wind on the crests against the wind of the weather at 10 m.
    pub crest_wind: f64,
    /// Release terrain facing north, east, south and west, km2.
    pub release_km2: [f64; 4],
}

/// A warning region: its name in the tables, and its cells with their weights (sum 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub id: String,
    pub cells: Vec<(usize, f64)>,
    /// Release terrain, km2.
    pub km2: f64,
}

/// Tables of a package (folder `avalanche/`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
    pub cells: Vec<Cell>,
    pub regions: Vec<Region>,
    /// Share of the snow transport by the direction the wind comes from, per unit.
    pub rose: Vec<[f64; SECTORS]>,
}

fn rows<'a>(
    text: &'a str,
    name: &'a str,
    header: &str,
) -> Result<impl Iterator<Item = Result<Vec<f64>, String>> + 'a, String> {
    let mut lines = text.lines();
    if lines.next() != Some(header) {
        return Err(format!("{name}: the header must be {header}"));
    }
    let columns = header.split(',').count();
    Ok(lines.enumerate().map(move |(k, line)| {
        let v: Vec<f64> = line
            .split(',')
            .map(|x| {
                x.parse::<f64>()
                    .map_err(|_| format!("{name}, row {}: {line}", k + 1))
            })
            .collect::<Result<_, _>>()?;
        if v.len() != columns || v.iter().any(|x| !x.is_finite()) {
            return Err(format!("{name}, row {}: {line}", k + 1));
        }
        Ok(v)
    }))
}

impl Tables {
    pub const FILES: [&'static str; 4] = [
        "cells.csv",
        "regions.csv",
        "region_cells.csv",
        "wind_rose.csv",
    ];
    pub const CELLS: &'static str =
        "unit,band,height_m,crest_wind,north_km2,east_km2,south_km2,west_km2";
    pub const REGIONS: &'static str = "region,id";
    pub const REGION_CELLS: &'static str = "region,unit,band,km2";
    pub const ROSE: &'static str = "unit,n,ne,e,se,s,sw,w,nw";

    /// Reads the texts of [`Tables::FILES`] for a package of `units` units.
    pub fn parse(texts: [&str; 4], units: usize) -> Result<Self, String> {
        let [cell_file, region_file, link_file, rose_file] = Self::FILES;
        let mut cells: Vec<Cell> = Vec::new();
        for v in rows(texts[0], cell_file, Self::CELLS)? {
            let v = v?;
            let cell = Cell {
                unit: v[0] as usize,
                band: v[1] as usize,
                height_m: v[2],
                crest_wind: v[3],
                release_km2: [v[4], v[5], v[6], v[7]],
            };
            let area: f64 = cell.release_km2.iter().sum();
            if cell.unit >= units || cell.release_km2.iter().any(|a| *a < 0.0) || area <= 0.0 {
                return Err(format!(
                    "{cell_file}: unit {} band {}",
                    cell.unit, cell.band
                ));
            }
            if cells
                .last()
                .is_some_and(|l| (l.unit, l.band) >= (cell.unit, cell.band))
            {
                return Err(format!("{cell_file}: rows must be sorted by unit and band"));
            }
            cells.push(cell);
        }
        let mut lines = texts[1].lines();
        if lines.next() != Some(Self::REGIONS) {
            return Err(format!(
                "{region_file}: the header must be {}",
                Self::REGIONS
            ));
        }
        let mut regions: Vec<Region> = Vec::new();
        for line in lines {
            match line.split_once(',') {
                Some((k, id)) if k.parse() == Ok(regions.len()) => regions.push(Region {
                    id: id.to_string(),
                    cells: Vec::new(),
                    km2: 0.0,
                }),
                _ => return Err(format!("{region_file}: {line}")),
            }
        }
        for v in rows(texts[2], link_file, Self::REGION_CELLS)? {
            let v = v?;
            let cell =
                cells.binary_search_by_key(&(v[1] as usize, v[2] as usize), |c| (c.unit, c.band));
            let region = regions.get_mut(v[0] as usize);
            let (Ok(cell), Some(region)) = (cell, region) else {
                return Err(format!(
                    "{link_file}: region {} unit {} band {}",
                    v[0], v[1], v[2]
                ));
            };
            region.cells.push((cell, v[3]));
        }
        for r in &mut regions {
            let sum: f64 = r.cells.iter().map(|c| c.1).sum();
            if r.cells.iter().any(|c| c.1 < 0.0) || sum <= 0.0 {
                return Err(format!(
                    "{link_file}: region {} has no release terrain",
                    r.id
                ));
            }
            r.cells.iter_mut().for_each(|c| c.1 /= sum);
            r.km2 = sum;
        }
        let mut rose = Vec::new();
        for v in rows(texts[3], rose_file, Self::ROSE)? {
            let v = v?;
            let mut shares: [f64; SECTORS] = std::array::from_fn(|k| v[k + 1]);
            let sum: f64 = shares.iter().sum();
            if v[0] as usize != rose.len() || shares.iter().any(|s| *s < 0.0) || sum <= 0.0 {
                return Err(format!("{rose_file}: unit {}", v[0]));
            }
            shares.iter_mut().for_each(|s| *s /= sum);
            rose.push(shares);
        }
        if rose.len() != units {
            return Err(format!(
                "{rose_file}: {} units, the package has {units}",
                rose.len()
            ));
        }
        Ok(Self {
            cells,
            regions,
            rose,
        })
    }
}

/// A calendar day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DayOf {
    pub year: i32,
    pub month: u32,
    /// From 1.
    pub day_of_year: u32,
}

/// Weather of a day.
#[derive(Clone, Copy, Debug)]
pub struct Weather<'a> {
    /// [`WEATHER`] values for every unit.
    pub values: &'a [f32],
    /// Speed at 10 m (m s-1) and direction (degrees, where the wind comes from) of the two steps, per unit; `None`: the daily wind and
    /// a drawn direction.
    pub wind: Option<&'a [[(f64, f64); STEPS]]>,
}

/// A slope at the end of a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlopeDay {
    pub stability: Stability,
    /// Snow that the wind laid down, mm.
    pub drift: f64,
}

/// A cell at the end of a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellDay {
    /// Snowfall and rain of the day, mm.
    pub new_snow: f64,
    pub rain: f64,
    /// Mean temperature of the air, degrees C, and wind on the crests, m s-1.
    pub air_c: f64,
    pub crest_wind: f64,
    /// Slopes facing north, east, south and west.
    pub slopes: [SlopeDay; 4],
    /// Water that left the four slopes and snow that sublimated in the drift, mm, sums over the slopes.
    pub outflow: f64,
    pub sublimated: f64,
    /// What the regions take from the cell.
    pub means: RegionMeans,
}

/// A region on a day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RegionDay {
    /// Danger level from 1; `None` outside the months of the table.
    pub level: Option<u8>,
    /// Near the limit between the levels 2 and 3 ([`Law::between`], [`Levels::level`]); for display.
    pub between: bool,
    /// Score of the ordered law ([`danger`]).
    pub score: f64,
    pub means: RegionMeans,
    /// Snowfall of three days, mm.
    pub snow_3d: f64,
    pub behind: Behind,
}

/// What a day gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub regions: Vec<RegionDay>,
    /// In the order of [`Avalanches::cells`]; empty in summer.
    pub cells: Vec<CellDay>,
}

/// The model of a country.
#[derive(Clone, Debug)]
pub struct Avalanches {
    params: Params,
    slope_wind: f64,
    law: Law,
    tables: Tables,
    /// Mean elevation, m, and snowfall correction of every unit.
    units: Vec<(f64, f64)>,
    sun: Vec<sun::Sun>,
    seed: u64,
    snow: Vec<[Slope; 4]>,
    memory: Vec<RegionSnow>,
    last: Option<DayOf>,
    /// The law of the level from forests; without it, or while `past` is not whole, `law` gives the level.
    levels: Option<Levels>,
    /// What that law remembers of the regions; empty until a bare day was seen.
    past: Vec<Past>,
}

crate::snapshot! { Avalanches {
    saved { snow: Vec<[Slope; 4]>, memory: Vec<RegionSnow>, last: Option<DayOf>, #[serde(default)] past: Vec<Past> }
    fixed { params, slope_wind, law, tables, units, sun, seed, levels }
} }

/// Uniform number in 0 to 1 of a seed and a day (SplitMix64, Steele et al. 2014).
fn uniform(seed: u64, day: DayOf) -> f64 {
    let mut z = seed
        .wrapping_add((day.year as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(u64::from(day.day_of_year).wrapping_mul(0xD1B5_4A32_D192_ED03));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Threshold wind at 10 m for dry snow, m s-1 (Li and Pomeroy 1997, eq. 3).
pub fn threshold_wind(air_c: f64) -> f64 {
    9.43 + 0.18 * air_c + 0.0033 * air_c * air_c
}

/// Snow transport in the lowest 5 m, kg m-1 s-1 (Pomeroy 1991, p. 132).
pub fn transport_rate(wind: f64) -> f64 {
    wind.powf(4.04) / 458_800.0
}

/// Weather of a unit on a day, with the sun of the day.
struct UnitDay<'a> {
    values: &'a [f32],
    elevation_m: f64,
    snow_correction: f64,
    sun: &'a sun::Sun,
    /// Wind of the weather at 10 m and its direction.
    wind: [(f64, f64); STEPS],
}

impl Avalanches {
    /// A bare country. `units` holds the mean elevation (m) and the snowfall correction of every unit, `latitude_deg` the latitude for the sun.
    pub fn new(
        params: Params,
        region: RegionParams,
        tables: Tables,
        units: Vec<(f64, f64)>,
        latitude_deg: f64,
        seed: u64,
    ) -> Result<Self, String> {
        if tables.rose.len() != units.len() {
            return Err("one wind rose per unit".into());
        }
        Ok(Self {
            law: Law::new(&region.features, &region.cuts, region.extreme.as_ref())?
                .with_band(region.band_2_3)?,
            slope_wind: region.slope_wind,
            sun: sun::table(latitude_deg, region.solar_offset_h),
            snow: vec![[Slope::default(); 4]; tables.cells.len()],
            memory: vec![RegionSnow::default(); tables.regions.len()],
            last: None,
            levels: None,
            past: Vec::new(),
            params,
            tables,
            units,
            seed,
        })
    }

    /// With the law of the level from forests.
    pub fn with_levels(mut self, levels: Levels) -> Self {
        self.levels = Some(levels);
        self
    }

    /// Whether the forests give the level of the days to come: they have their law and the snowfall of the winter so far.
    pub fn levels_ready(&self) -> bool {
        self.levels.is_some() && self.past.len() == self.tables.regions.len()
    }

    pub fn cells(&self) -> &[Cell] {
        &self.tables.cells
    }

    pub fn regions(&self) -> &[Region] {
        &self.tables.regions
    }

    /// For every unit the region with most of its release terrain.
    pub fn unit_regions(&self, units: usize) -> Vec<Option<usize>> {
        let mut best: Vec<(f64, Option<usize>)> = vec![(0.0, None); units];
        for (r, region) in self.tables.regions.iter().enumerate() {
            let mut own: BTreeMap<usize, f64> = BTreeMap::new();
            for &(c, w) in &region.cells {
                *own.entry(self.tables.cells[c].unit).or_default() += w * region.km2;
            }
            for (u, km2) in own {
                if km2 > best[u].0 {
                    best[u] = (km2, Some(r));
                }
            }
        }
        best.into_iter().map(|b| b.1).collect()
    }

    /// Snow of the slopes of every cell.
    pub fn snow(&self) -> &[[Slope; 4]] {
        &self.snow
    }

    /// Starts in the middle of a winter whose weather is not known any more: every slope gets the snow of its unit, mm water, as a plain pack
    /// ([`Slope::lay_settled`]). What the snow remembers of this winter (weak layers, the snowfall of the last days) is missing until new snow brings it.
    pub fn lay_snow(&mut self, swe_mm: &[f64], day: DayOf) {
        let bare = self.is_summer(day.day_of_year);
        for (snow, cell) in self.snow.iter_mut().zip(&self.tables.cells) {
            let swe = if bare { 0.0 } else { swe_mm[cell.unit] };
            snow.iter_mut().for_each(|s| s.lay_settled(swe));
        }
        self.memory.fill(RegionSnow::default());
        self.past.clear();
        self.last = Some(day);
    }

    /// The last day that was stepped.
    pub fn last(&self) -> Option<DayOf> {
        self.last
    }

    /// Whether a day needs no snow cover.
    pub fn is_summer(&self, day_of_year: u32) -> bool {
        (self.params.summer[0]..self.params.summer[1]).contains(&day_of_year)
    }

    /// First day of the year of the snow cover.
    pub fn first_day(&self) -> u32 {
        self.params.summer[1]
    }

    /// Steps the snow of all slopes by a day.
    pub fn step(&mut self, day: DayOf, weather: Weather) -> Day {
        let mut out = Day::default();
        self.run(&[day], &[weather], |_, d| out = d);
        out
    }

    /// Steps the snow of all slopes through consecutive days and hands over every day with its position. Several days in one call give the
    /// same bits as single steps and cost less, because the threads meet once per block of days only.
    pub fn run(&mut self, days: &[DayOf], weather: &[Weather], mut each: impl FnMut(usize, Day)) {
        assert_eq!(days.len(), weather.len(), "weather of every day");
        for (block, (days, weather)) in days.chunks(BLOCK).zip(weather.chunks(BLOCK)).enumerate() {
            let mut snow = std::mem::take(&mut self.snow);
            let (model, tables) = (&*self, &self.tables);
            let draws: Vec<f64> = days.iter().map(|d| uniform(self.seed, *d)).collect();
            // Every cell for itself, collected in order: the same bits with any number of threads.
            let cells: Vec<[CellDay; BLOCK]> = snow
                .par_iter_mut()
                .zip(&tables.cells)
                .with_min_len(32)
                .map(|(snow, cell)| {
                    let mut out = [CellDay::default(); BLOCK];
                    for (k, day) in days.iter().enumerate() {
                        out[k] = model.cell_day(cell, snow, *day, &weather[k], draws[k]);
                    }
                    out
                })
                .collect();
            self.snow = snow;
            for (k, day) in days.iter().enumerate() {
                let summer = self.is_summer(day.day_of_year);
                let of_day = if summer {
                    Vec::new()
                } else {
                    cells.iter().map(|c| c[k]).collect()
                };
                let out = self.regions_day(*day, of_day);
                each(block * BLOCK + k, out);
            }
        }
        self.last = days.last().copied().or(self.last);
    }

    fn cell_day(
        &self,
        cell: &Cell,
        snow: &mut [Slope; 4],
        day: DayOf,
        weather: &Weather,
        draw: f64,
    ) -> CellDay {
        let summer = self.is_summer(day.day_of_year);
        if summer || day.day_of_year == self.first_day() {
            snow.iter_mut().for_each(Slope::clear);
        }
        if summer {
            return CellDay::default();
        }
        let u = cell.unit;
        let values = &weather.values[u * WEATHER..(u + 1) * WEATHER];
        let unit = UnitDay {
            values,
            elevation_m: self.units[u].0,
            snow_correction: self.units[u].1,
            sun: &self.sun[day.day_of_year as usize],
            wind: match weather.wind {
                Some(w) => w[u],
                None => {
                    [(
                        f64::from(values[5]) / WIND_2M,
                        direction(&self.tables.rose[u], draw),
                    ); STEPS]
                }
            },
        };
        step_cell(&self.params, self.slope_wind, cell, snow, &unit)
    }

    /// Danger of the regions on a day from its cells (none in summer).
    fn regions_day(&mut self, day: DayOf, cells: Vec<CellDay>) -> Day {
        if self.is_summer(day.day_of_year) || day.day_of_year == self.first_day() {
            self.memory.fill(RegionSnow::default());
            if self.levels.is_some() {
                self.past.clear();
                let regions = self.tables.regions.len();
                self.past.resize(regions, Past::default());
            }
        }
        if cells.is_empty() {
            let regions = vec![RegionDay::default(); self.tables.regions.len()];
            return Day { regions, cells };
        }
        let mix = |region: &Region| {
            let parts = region.cells.iter();
            RegionMeans::mix(parts.map(|&(c, weight)| (weight, &cells[c].means)))
        };
        let means: Vec<RegionMeans> = self.tables.regions.iter().map(mix).collect();
        let ready = self.levels_ready();
        let forests = self.levels.as_ref().filter(|_| ready);
        let forests = forests.map(|l| (l, l.chances(day.day_of_year, &means, &mut self.past)));
        let winter = self.params.months.contains(&day.month);
        let regions = self
            .tables
            .regions
            .iter()
            .zip(&mut self.memory)
            .zip(means)
            .enumerate()
            .map(|(r, ((region, memory), means))| {
                let snow_3d = means.new_snow + memory.earlier_snow();
                let before = *memory;
                let features = memory.features(day.day_of_year, &means);
                let score = self.law.score(&features);
                let of_day = winter.then(|| match &forests {
                    Some((law, chances)) => law.level(chances[r]),
                    None => {
                        let level = self.law.level(score, &features);
                        (level, self.law.between(score, level))
                    }
                });
                let level = of_day.map(|l| l.0);
                RegionDay {
                    level,
                    between: of_day.is_some_and(|l| l.1),
                    behind: level.map_or(Behind::default(), |level| {
                        let days = (&self.tables.cells[..], &cells[..]);
                        problem::behind(&self.params.problem, &region.cells, days, &before, level)
                    }),
                    score,
                    means,
                    snow_3d,
                }
            })
            .collect();
        Day { regions, cells }
    }
}

/// Direction the wind comes from, degrees: the sector of the rose at the quantile `draw`.
fn direction(rose: &[f64; SECTORS], draw: f64) -> f64 {
    let mut sum = 0.0;
    let sector = rose.iter().position(|s| {
        sum += s;
        draw < sum
    });
    sector.unwrap_or(SECTORS - 1) as f64 * 360.0 / SECTORS as f64
}

fn step_cell(
    p: &Params,
    slope_wind: f64,
    cell: &Cell,
    snow: &mut [Slope; 4],
    w: &UnitDay,
) -> CellDay {
    let v = |k: usize| f64::from(w.values[k]);
    let (precipitation, low, high, vapour, solar) = (v(0), v(1), v(2), v(3), v(4));
    let rise = cell.height_m - w.elevation_m;
    let mean = 0.5 * (low + high) - p.lapse_k_m * rise;
    // Half the daily range, less for the free air of a slope (estimate 0.8); the two halves of the day lie 0.55 of it around the mean.
    let swing = 0.55 * 0.8 * 0.5 * (high - low);
    let clear = (solar / (0.75 * w.sun.flat_mj).max(0.5)).min(1.0);
    let cloud = 1.0 - clear;
    let mut out = CellDay {
        air_c: mean,
        crest_wind: w.wind.iter().map(|w| w.0).sum::<f64>() / STEPS as f64 * cell.crest_wind,
        ..CellDay::default()
    };
    for step in 0..STEPS {
        let air_c = mean + if step == 0 { -swing } else { swing };
        let p_step = precipitation / STEPS as f64;
        let frozen = ((p.rain_above_c - air_c) / p.rain_above_c).clamp(0.0, 1.0);
        let (fall, rain) = (p_step * frozen * w.snow_correction, p_step * (1.0 - frozen));
        out.new_snow += fall;
        out.rain += rain;
        let saturation = 0.6108 * (17.27 * air_c / (air_c + 237.3)).exp();
        let vapour_kpa = (vapour * (-p.vapour_lapse_m * rise).exp()).min(saturation);
        // Long-wave radiation of the sky after Brutsaert 1975 with clouds; 12 % of the view of a slope of 38 degrees is terrain (cos2 19).
        let k = air_c + 273.15;
        let black = 5.67e-8 * k.powi(4);
        let sky = (1.24 * (vapour_kpa * 10.0 / k).powf(1.0 / 7.0) * (1.0 + 0.264 * cloud * cloud))
            .min(1.0);
        let longwave = black * (0.88 * sky + 0.12);
        let (speed, from) = w.wind[step];
        let flat = solar * 1e6 * w.sun.share[step] / SECONDS;
        for (a, slope) in snow.iter_mut().enumerate() {
            out.outflow += slope.step(&Step {
                snow: fall,
                rain,
                air_c,
                vapour_kpa,
                solar: flat * (0.4 + 0.6 * clear * w.sun.ratio[a][step]),
                longwave,
                wind: speed * slope_wind,
                seconds: SECONDS,
            });
        }
        drift(p, snow, speed * cell.crest_wind, from, air_c, &mut out);
    }
    for (day, slope) in out.slopes.iter_mut().zip(snow.iter()) {
        day.stability = slope.stability();
    }
    out.means = cell_means(cell, &out);
    out
}

/// Moves loose snow over the crest. The four slopes count as equally wide.
fn drift(
    p: &Params,
    snow: &mut [Slope; 4],
    wind: f64,
    from_deg: f64,
    air_c: f64,
    out: &mut CellDay,
) {
    let excess = wind - threshold_wind(air_c);
    if excess <= 0.0 || air_c >= 0.5 {
        return;
    }
    let load = transport_rate(wind) * SECONDS / p.lee_length_m;
    // 1: the slope faces the wind; -1: it lies behind the crest.
    let facing: [f64; 4] = std::array::from_fn(|a| (90.0 * a as f64 - from_deg).to_radians().cos());
    let mut taken = 0.0;
    for (slope, f) in snow.iter_mut().zip(facing) {
        if f > 1e-9 {
            taken += slope.erode(load * f);
        }
    }
    let lee: f64 = facing.iter().map(|f| (-f).max(0.0)).sum();
    if taken <= 0.2 {
        // Too little for a layer.
        out.sublimated += taken;
        return;
    }
    out.sublimated += taken * p.drift_loss;
    let density = 180.0 + 8.0 * excess.min(15.0);
    for (a, f) in facing.iter().enumerate() {
        if *f < -1e-9 {
            let mm = taken * (1.0 - p.drift_loss) * -f / lee;
            snow[a].deposit(mm, density, air_c);
            out.slopes[a].drift += mm;
        }
    }
}

/// Means over the aspects of a cell, weighted with their release terrain, and the worst aspects.
fn cell_means(cell: &Cell, day: &CellDay) -> RegionMeans {
    let floor = fast::ln(MIN_RATIO);
    let ln = |x: f64| if x > MIN_RATIO { fast::ln(x) } else { floor };
    let area: f64 = cell.release_km2.iter().sum();
    let mut m = RegionMeans {
        new_snow: day.new_snow,
        rain: day.rain,
        natural_worst: floor,
        skier_worst: floor,
        air_c: day.air_c,
        crack_worst: fast::ln(column::LONGEST_CRACK_M),
        ..RegionMeans::default()
    };
    let near_failure = |ratio: f64| (2.0 * ratio - 1.0).clamp(0.0, 1.0);
    for (slope, km2) in day.slopes.iter().zip(cell.release_km2) {
        let s = &slope.stability;
        let share = km2 / area;
        let (natural, skier) = (ln(s.natural), ln(s.skier));
        m.natural_mean += share * natural;
        m.skier_mean += share * skier;
        m.persistent += share * ln(s.persistent);
        m.wet += share * s.wetness;
        m.depth += share * s.depth_m;
        let crack = fast::ln(s.crack_m);
        m.crack += share * crack;
        m.weak_load += share * s.weak_load;
        m.natural_share += share * near_failure(s.natural);
        m.skier_share += share * near_failure(s.skier);
        if km2 > MIN_ASPECT_KM2 {
            m.natural_worst = m.natural_worst.max(natural);
            m.skier_worst = m.skier_worst.max(skier);
            m.drift = m.drift.max(slope.drift);
            m.wet_worst = m.wet_worst.max(s.wetness);
            m.crack_worst = m.crack_worst.min(crack);
        }
    }
    m.natural_exp = fast::exp(m.natural_worst.min(1.5));
    m
}

#[cfg(test)]
mod tests;
