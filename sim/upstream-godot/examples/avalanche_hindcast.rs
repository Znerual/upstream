//! The avalanche model over the weather record of a package: its cost, and the agreement with a record of danger levels.
//!
//! Usage: `avalanche_hindcast <package> <tables> [--region DIR] [--wind FILE] [--features FILE] [--records FILE] [--dump FILE] [--from YEAR]`
//!
//! - `tables`: a folder with the files of `avalanche/`; `--region`: the folder with `avalanche.toml` (default `regions/austria`).
//! - `--wind`: wind at 10 m of the two steps instead of the daily wind of the package, float32, days x units x 2 x (speed, direction).
//! - `--features`: cell features of the Python prototype for the last days, float32, days x cells x 10, compared column by column.
//! - `--records`: `day,region,level,set`, the danger levels to compare with, by set.
//! - `--from`: starts on 1 September of this year instead of the start of the record (for timing).
//! - `--dump`: writes the features of the law, float32, days x regions x 17 (zero in summer), and beside it `<FILE>.levels`, bytes, days x regions.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use upstream_godot::avalanche_game::day_of;
use upstream_godot::package::{Package, VARIABLES};
use upstream_sim::avalanche::danger::{FEATURES, RegionSnow};
use upstream_sim::avalanche::{
    Avalanches, CellDay, Day, DayOf, Params, RegionParams, Tables, Weather,
};

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn f32s(p: &str) -> Vec<f32> {
    let bytes = std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// The ten numbers of a cell that the prototype wrote.
fn prototype_features(c: &CellDay, km2: &[f64; 4]) -> [f64; 10] {
    let ln = |x: f64| x.max(0.05).ln();
    let area: f64 = km2.iter().sum();
    let mean = |f: &dyn Fn(usize) -> f64| (0..4).map(|a| km2[a] / area * f(a)).sum::<f64>();
    let worst = |f: &dyn Fn(usize) -> f64, low: f64| {
        (0..4).filter(|a| km2[*a] > 0.02).map(f).fold(low, f64::max)
    };
    let s = |a: usize| c.slopes[a].stability;
    [
        c.new_snow,
        worst(&|a| c.slopes[a].drift, 0.0),
        mean(&|a| ln(s(a).natural)),
        worst(&|a| ln(s(a).natural), -3.0),
        mean(&|a| ln(s(a).skier)),
        worst(&|a| ln(s(a).skier), -3.0),
        mean(&|a| s(a).wetness),
        mean(&|a| ln(s(a).persistent)),
        mean(&|a| s(a).depth_m),
        c.rain,
    ]
}

/// Sums for a correlation and a root mean square difference.
#[derive(Clone, Copy, Default)]
struct Pair([f64; 6]);

impl Pair {
    fn add(&mut self, x: f64, y: f64) {
        for (s, v) in self.0.iter_mut().zip([1.0, x, y, x * x, y * y, x * y]) {
            *s += v;
        }
    }

    fn text(&self) -> String {
        let [n, x, y, xx, yy, xy] = self.0;
        let (vx, vy) = (xx / n - (x / n).powi(2), yy / n - (y / n).powi(2));
        let r = (xy / n - x * y / n / n) / (vx * vy).sqrt();
        let rms = ((xx - 2.0 * xy + yy) / n).max(0.0).sqrt();
        format!("mean {:9.4} {:9.4}  r {r:.4}  rms {rms:.4}", x / n, y / n)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: BTreeMap<&str, &str> = args[2..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| (p[0].as_str(), p[1].as_str()))
        .collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let region = options
        .get("--region")
        .map_or_else(|| root.join("austria"), PathBuf::from);
    let package = Package::load(Path::new(&args[0])).unwrap();
    let units = package.units();
    let texts = Tables::FILES.map(|f| read(&Path::new(&args[1]).join(f)));
    let tables = Tables::parse(texts.each_ref().map(String::as_str), units).unwrap();
    let toml = |p: PathBuf, key: &str| read(&p).parse::<toml::Table>().unwrap()[key].clone();
    let params: Params = toml(root.join("common/avalanche.toml"), "snow")
        .try_into()
        .unwrap();
    let own: RegionParams = toml(region.join("avalanche.toml"), "region")
        .try_into()
        .unwrap();
    let correction = package.params.land.snow_correction;
    let places = package
        .geometry
        .iter()
        .map(|g| (g.mean_elevation_m, correction))
        .collect();
    let latitude = tables
        .cells
        .iter()
        .map(|c| package.latitude_deg[c.unit])
        .sum::<f64>()
        / tables.cells.len() as f64;
    let mut model = Avalanches::new(params, own, tables, places, latitude, 1).unwrap();
    println!(
        "{} cells, {} regions, latitude {latitude:.2}",
        model.cells().len(),
        model.regions().len()
    );

    let wind = options.get("--wind").map(|p| f32s(p));
    let features = options.get("--features").map(|p| f32s(p));
    let days = package.dates.len();
    let compared = features
        .as_ref()
        .map_or(0, |f| f.len() / model.cells().len() / 10);
    let mut pairs = [Pair::default(); 10];
    let mut levels: Vec<Vec<u8>> = Vec::with_capacity(days);
    let mut dump: Vec<u8> = Vec::new();
    let mut memory = vec![RegionSnow::default(); model.regions().len()];
    let (mut winter_time, mut winter_days) = (0.0, 0);
    let from: i32 = options.get("--from").map_or(0, |y| y.parse().unwrap());
    let first = package
        .dates
        .iter()
        .position(|d| (d.year, d.month) >= (from, 9))
        .unwrap();
    let first = if from == 0 { 0 } else { first };
    levels.resize(first, vec![0; model.regions().len()]);
    let n = units * VARIABLES;
    let mut d0 = first;
    // Month by month, as the game runs a season in one piece.
    while d0 < days {
        let month = package.dates[d0].month;
        let d1 = (d0..days)
            .find(|d| package.dates[*d].month != month)
            .unwrap_or(days);
        let dates: Vec<DayOf> = package.dates[d0..d1].iter().map(|d| day_of(*d)).collect();
        let given: Vec<Vec<[(f64, f64); 2]>> = wind.as_ref().map_or(Vec::new(), |w| {
            w[d0 * units * 4..d1 * units * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|v| {
                    [
                        (f64::from(v[0]), f64::from(v[1])),
                        (f64::from(v[2]), f64::from(v[3])),
                    ]
                })
                .collect::<Vec<_>>()
                .chunks(units)
                .map(<[_]>::to_vec)
                .collect()
        });
        let weather: Vec<Weather> = (d0..d1)
            .map(|d| Weather {
                values: &package.forcing[d * n..(d + 1) * n],
                wind: given.get(d - d0).map(Vec::as_slice),
            })
            .collect();
        let mut out: Vec<Day> = Vec::with_capacity(dates.len());
        let t = Instant::now();
        model.run(&dates, &weather, |_, day| out.push(day));
        if matches!(month, 12 | 1 | 2) {
            winter_time += t.elapsed().as_secs_f64();
            winter_days += dates.len() as u32;
        }
        for (k, out) in out.iter().enumerate() {
            let d = d0 + k;
            if let (Some(f), true) = (&features, d + compared >= days && !out.cells.is_empty()) {
                let row = (d + compared - days) * model.cells().len() * 10;
                for (k, (c, cell)) in out.cells.iter().zip(model.cells()).enumerate() {
                    for (i, x) in prototype_features(c, &cell.release_km2)
                        .into_iter()
                        .enumerate()
                    {
                        pairs[i].add(f64::from(f[row + k * 10 + i]), x);
                    }
                }
            }
            if options.contains_key("--dump") {
                for (r, m) in out.regions.iter().zip(&mut memory) {
                    if dates[k].day_of_year == model.first_day() {
                        *m = RegionSnow::default();
                    }
                    let x = if out.cells.is_empty() {
                        [0.0; FEATURES.len()]
                    } else {
                        m.features(dates[k].day_of_year, &r.means)
                    };
                    x.iter()
                        .for_each(|v| dump.extend((*v as f32).to_le_bytes()));
                }
            }
            levels.push(out.regions.iter().map(|r| r.level.unwrap_or(0)).collect());
        }
        d0 = d1;
    }
    println!(
        "winter season of 90 days: {:.3} s ({winter_days} days)",
        90.0 * winter_time / f64::from(winter_days)
    );
    if features.is_some() {
        println!("cell features, prototype and Rust, last {compared} days");
        for (name, p) in [
            "new snow",
            "drift",
            "natural mean",
            "natural worst",
            "skier mean",
            "skier worst",
            "wet",
            "persistent",
            "depth",
            "rain",
        ]
        .iter()
        .zip(&pairs)
        {
            println!("{name:>14} {}", p.text());
        }
    }
    if let Some(p) = options.get("--records") {
        let mut sets: BTreeMap<String, [f64; 6]> = BTreeMap::new();
        for line in read(Path::new(p)).lines().skip(1) {
            let v: Vec<&str> = line.split(',').collect();
            let (d, r, y): (usize, usize, u8) = (
                v[0].parse().unwrap(),
                v[1].parse().unwrap(),
                v[2].parse().unwrap(),
            );
            let x = levels[d][r];
            let s = sets.entry(v[3].to_string()).or_default();
            let count = [
                true,
                x == y,
                x.abs_diff(y) <= 1,
                y == 4,
                x == 4 && y == 4,
                x == 4 && y != 4,
            ];
            for (s, c) in s.iter_mut().zip(count) {
                *s += f64::from(u8::from(c));
            }
        }
        println!(
            "{:>12} {:>7} {:>6} {:>10} {:>12} {:>12}",
            "record", "days", "same", "within one", "level 4 hits", "false alarms"
        );
        for (name, [n, same, near, four, hit, wrong]) in sets {
            println!(
                "{name:>12} {n:>7} {:>6.3} {:>10.3} {:>12.3} {:>12.3}",
                same / n,
                near / n,
                hit / four,
                wrong / (hit + wrong)
            );
        }
    }
    if let Some(p) = options.get("--dump") {
        std::fs::write(p, dump).unwrap();
        std::fs::write(format!("{p}.levels"), levels.concat()).unwrap();
    }
}
