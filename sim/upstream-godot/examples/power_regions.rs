//! Test of the electricity grid between regions (`docs/modules/power.md`, section 5): plays a campaign without
//! decisions, gives the hours of the one-node balance to the states and counts the hours in which the lines
//! between the states cannot carry the net positions. Nothing of it is part of the game.
//!
//! Usage: `UPSTREAM_DEV_KEEP_OFFICE=1 power_regions PACKAGE REGIONS REGION STATES.csv WEST TIE=MVA`
//! - the regions directory must enable the hourly balance; its `grid_ties.csv` gives the lines;
//! - `STATES.csv`: consumption and generation of every state and year (`pipeline/outage_tables.py years`);
//! - `WEST`: code of the state whose side of a cut counts as the west;
//! - `TIE=MVA`: capacity of one tie before the last year of the test, e.g. `4-5=983`.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use upstream_game::energy::balance_hours;
use upstream_game::modes::RunSetup;
use upstream_game::power_balance::{BalanceInput, BalanceParams, BalanceResult, balance};
use upstream_godot::{actions::Campaign, load_progress::Progress};
use upstream_sim::weather::calendar::civil_from_days;

const FIRST: i32 = 2018;
const LAST: i32 = 2023;
/// Margin of the thermal ratings before any fit.
const F_PRIOR: f64 = 0.7;
/// Hours a year with a measure inside the country (APG, historical data on redispatching), 2019 to 2022.
const RECORD: [(i32, f64); 4] = [(2019, 1241.0), (2020, 968.0), (2021, 406.0), (2022, 54.0)];
/// The same by month of the test years.
const RECORD_MONTHS: [[f64; 12]; 2] = [
    [76., 48., 125., 33., 6., 53., 44., 4., 10., 3., 2., 2.],
    [0., 0., 0., 4., 1., 0., 0., 0., 0., 0., 1., 48.],
];
/// Net feed of a state into the transmission grid that APG named for 2023: month, state, GWh. December 2023 belongs to
/// a season after the last one played.
const BALANCES: [(u32, &str, f64); 20] = [
    (3, "3", 243.),
    (3, "1", 217.),
    (3, "6", -269.),
    (8, "4", 311.),
    (8, "2", 229.),
    (8, "7", 279.),
    (8, "9", -387.),
    (8, "3", -132.),
    (9, "7", 249.),
    (9, "4", 207.),
    (9, "9", -294.),
    (9, "6", -246.),
    (10, "1", 178.),
    (10, "7", 134.),
    (10, "6", -331.),
    (10, "3", -285.),
    (11, "3", 286.),
    (11, "1", 234.),
    (11, "6", -170.),
    (11, "9", -121.),
];
/// National grid plan (OeNIP 2023): wind and PV generation, TWh a year.
const PLANS: [(&str, f64, f64); 2] = [("plan 2030", 17.0, 21.0), ("plan 2040", 29.0, 41.0)];

/// Shares of the states in the sources, each summing to 1.
#[derive(Clone, Default)]
struct Shares {
    load: Vec<f64>,
    river: Vec<f64>,
    storage: Vec<f64>,
    pumped: Vec<f64>,
    wind: Vec<f64>,
    pv: Vec<f64>,
    fossil: Vec<f64>,
    other: Vec<f64>,
}

struct Season {
    first_day: i64,
    year: i32,
    input: BalanceInput,
    shares: Shares,
}

fn normal(mut v: Vec<f64>) -> Vec<f64> {
    let sum: f64 = v.iter().sum();
    assert!(sum > 0.0, "a source without a state");
    v.iter_mut().for_each(|x| *x /= sum);
    v
}

/// Net position of every state in every hour without the exchange with abroad, and that exchange, MW.
fn positions(s: &Season, r: &BalanceResult, n: usize) -> (Vec<Vec<f64>>, Vec<f64>) {
    let (x, h, i) = (&s.shares, r.hours.as_ref().expect("the hours"), &s.input);
    let hours = i.load_mw.len();
    let own = (0..hours)
        .map(|t| {
            let sun_wind = i.wind_mw[t] + i.pv_mw[t];
            // A surplus that no one takes is cut from wind and sun.
            let kept = if sun_wind > 0.0 {
                (1.0 - h.curtailed_mw[t] / sun_wind).max(0.0)
            } else {
                1.0
            };
            (0..n)
                .map(|k| {
                    x.river[k] * i.run_of_river_mw[t]
                        + kept * (x.wind[k] * i.wind_mw[t] + x.pv[k] * i.pv_mw[t])
                        + x.other[k] * i.must_run_mw[t]
                        + x.fossil[k] * h.thermal_mw[t]
                        + x.storage[k] * h.storage_mw[t]
                        + x.pumped[k] * (h.pumped_out_mw[t] - h.pumped_in_mw[t])
                        - x.load[k] * (i.load_mw[t] - h.unserved_mw[t])
                })
                .collect()
        })
        .collect();
    (
        own,
        (0..hours)
            .map(|t| h.import_mw[t] - h.export_mw[t])
            .collect(),
    )
}

/// Ties between the states and every split of the states into two groups.
struct Grid {
    border: Vec<f64>,
    /// Capacity of the ties over the split; the last node is never in the mask.
    cuts: Vec<f64>,
}

impl Grid {
    /// `free`: the exchange may use any border up to its lines, and power may leave and come back over the
    /// borders (the abroad is one more node). Else every border takes the share of its lines.
    fn new(
        ties: &[(String, String, f64)],
        codes: &[String],
        change: Option<(&str, f64)>,
        free: bool,
    ) -> Self {
        let at = |c: &str| codes.iter().position(|x| x == c);
        let mut border = vec![0.0; codes.len()];
        let mut inner = Vec::new();
        for (a, b, mva) in ties {
            let mva = change
                .filter(|(t, _)| *t == format!("{a}-{b}"))
                .map_or(*mva, |c| c.1);
            match (at(a), at(b)) {
                (Some(a), Some(b)) => inner.push((a, b, mva)),
                (Some(a), None) if free => inner.push((a, codes.len(), mva)),
                (Some(a), None) => border[a] += mva,
                _ => panic!("tie {a}-{b}"),
            }
        }
        let cuts = (0..1usize << (codes.len() - usize::from(!free)))
            .map(|m| {
                inner
                    .iter()
                    .filter(|(a, b, _)| (m >> a ^ m >> b) & 1 == 1)
                    .map(|t| t.2)
                    .sum()
            })
            .collect();
        Self {
            border: if free { border } else { normal(border) },
            cuts,
        }
    }

    /// The largest excess over `f` times the capacity of a cut, MW (negative: room left), the mask of that
    /// cut and the net position of its states.
    fn excess(&self, net: &[f64], f: f64, sums: &mut [f64]) -> (f64, usize, f64) {
        let mut best = (f64::NEG_INFINITY, 0, 0.0);
        for m in 1..self.cuts.len() {
            let low = m.trailing_zeros() as usize;
            sums[m] = sums[m & (m - 1)] + net[low];
            let e = sums[m].abs() - f * self.cuts[m];
            if e > best.0 {
                best = (e, m, sums[m]);
            }
        }
        best
    }
}

#[derive(Default)]
struct Year {
    hours: usize,
    congested: usize,
    moved_gwh: f64,
    load_gwh: f64,
    west_to_east: usize,
    /// Smallest share of the capacity of a cut that would do, over the hours: the largest use.
    use_max: f64,
    months: [usize; 12],
    splits: BTreeMap<usize, usize>,
}

type Hours = Vec<(i64, Vec<Vec<f64>>, Vec<f64>, f64)>;

/// Net positions with the exchange over the borders, by calendar year.
fn test(
    runs: &Hours,
    grid: impl Fn(i32) -> usize,
    grids: &[Grid],
    f: f64,
    west: usize,
) -> BTreeMap<i32, Year> {
    let mut out: BTreeMap<i32, Year> = BTreeMap::new();
    let mut sums = vec![0.0; grids[0].cuts.len()];
    for (first_day, own, abroad, load_mwh) in runs {
        for (t, net) in own.iter().enumerate() {
            let (y, month, _) = civil_from_days(first_day + (t / 24) as i64);
            let y = y as i32;
            let g = &grids[grid(y)];
            let net: Vec<f64> = net
                .iter()
                .zip(&g.border)
                .map(|(n, b)| n + b * abroad[t])
                .collect();
            assert!(
                (net.iter().sum::<f64>() + abroad[t] * (1.0 - g.border.iter().sum::<f64>())).abs()
                    < 1.0,
                "an hour does not close"
            );
            let year = out.entry(y).or_default();
            year.hours += 1;
            year.load_gwh += load_mwh / own.len() as f64 / 1000.0;
            let (e, mask, position) = g.excess(&net, f, &mut sums);
            let used = (1..sums.len())
                .map(|m| sums[m].abs() / g.cuts[m])
                .fold(0.0, f64::max);
            year.use_max = year.use_max.max(used);
            if e > 0.0 {
                year.congested += 1;
                year.moved_gwh += e / 1000.0;
                year.months[month as usize - 1] += 1;
                year.west_to_east += usize::from((mask >> west & 1 == 1) == (position > 0.0));
                *year.splits.entry(mask).or_default() += 1;
            }
        }
    }
    out
}

fn print(name: &str, codes: &[String], years: &BTreeMap<i32, Year>) {
    println!(
        "\n{name}\nyear,hours,congested,share_%,moved_gwh,moved_%_of_load,west_to_east,largest_use,months,splits"
    );
    for (y, r) in years {
        let mut splits: Vec<_> = r.splits.iter().collect();
        splits.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        let group = |m: usize| -> String {
            codes
                .iter()
                .enumerate()
                .filter(|(k, _)| m >> k & 1 == 1)
                .map(|(_, c)| c.as_str())
                .collect()
        };
        let splits: Vec<String> = splits
            .iter()
            .take(3)
            .map(|(m, n)| format!("{}:{n}", group(**m)))
            .collect();
        println!(
            "{y},{},{},{:.2},{:.2},{:.4},{},{:.2},{:?},{}",
            r.hours,
            r.congested,
            100.0 * r.congested as f64 / r.hours as f64,
            r.moved_gwh,
            100.0 * r.moved_gwh / r.load_gwh,
            r.west_to_east,
            r.use_max,
            r.months,
            splits.join(" ")
        );
    }
}

fn table(path: &Path) -> Vec<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let header: Vec<&str> = lines.next().expect("a header").split(',').collect();
    lines
        .map(|l| {
            header
                .iter()
                .map(|h| h.to_string())
                .zip(l.split(',').map(String::from))
                .collect()
        })
        .collect()
}

fn play(
    args: &[String],
    codes: &[String],
    states: &[BTreeMap<String, String>],
) -> (Vec<Season>, BalanceParams) {
    let unit_state: BTreeMap<usize, String> =
        table(&Path::new(&args[0]).join("energy/units-energy.csv"))
            .iter()
            .map(|r| (r["unit"].parse().expect("a unit"), r["state"].clone()))
            .collect();
    let setup = RunSetup {
        start_year: Some(FIRST),
        end_year: LAST + 1,
        ..RunSetup::default()
    };
    let (mut c, mut g) = Campaign::load_run(
        Path::new(&args[0]),
        Path::new(&args[1]),
        &args[2],
        1,
        &setup,
        &Progress::none(),
    )
    .expect("the package loads");
    let params = c
        .config()
        .energy
        .as_ref()
        .and_then(|e| e.hourly.as_ref())
        .expect("the hourly balance is on")
        .params
        .clone();
    let mut seasons = Vec::new();
    loop {
        let o = c.advance(&mut g).expect("the season plays");
        if o.year > LAST {
            return (seasons, params);
        }
        let (label, energy) = (o.year, o.summary.energy.clone());
        let run = balance_hours(c.config(), c.state(), &energy)
            .expect("a balance")
            .expect("the hourly balance");
        let year = label.max(FIRST);
        let share = |key: &str| {
            normal(
                codes
                    .iter()
                    .map(|k| {
                        let row = states
                            .iter()
                            .find(|r| r["state"] == *k && r["year"] == year.to_string())
                            .expect("a state and year");
                        row[key].parse::<f64>().expect("a number")
                    })
                    .collect(),
            )
        };
        let hydro = c.hydro.as_ref().expect("hydropower");
        let last = hydro.last.as_ref().expect("a season of hydropower");
        let (mut river, mut storage, mut pumped) = (
            vec![0.0; codes.len()],
            vec![0.0; codes.len()],
            vec![0.0; codes.len()],
        );
        for (p, s) in hydro.plants().iter().zip(&last.plants) {
            // A plant of a border river in a unit without a state is left to the shares of the others.
            let Some(k) = unit_state
                .get(&p.plant.unit)
                .and_then(|s| codes.iter().position(|c| c == s))
            else {
                continue;
            };
            let e = s.energy_mwh * p.plant.national_share;
            if p.plant.kind.stores() {
                storage[k] += e
            } else {
                river[k] += e
            }
            pumped[k] += p.plant.pump_mw * p.plant.national_share;
        }
        // Small plants and the rest of the country by the hydropower of the states.
        let rest = 1000.0 * (last.small_gwh + last.rest_gwh);
        for (r, s) in river.iter_mut().zip(share("hydro")) {
            *r += rest * s
        }
        let shares = Shares {
            load: share("use"),
            river: normal(river),
            storage: normal(storage),
            pumped: normal(pumped),
            wind: share("wind"),
            pv: share("pv"),
            fossil: share("fossil"),
            other: share("other"),
        };
        seasons.push(Season {
            first_day: energy.hours.as_ref().expect("hours").first_day,
            year,
            input: run.input,
            shares,
        });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        6,
        "usage: power_regions PACKAGE REGIONS REGION STATES.csv WEST TIE=MVA"
    );
    let ties: Vec<(String, String, f64)> =
        table(&Path::new(&args[1]).join(&args[2]).join("grid_ties.csv"))
            .iter()
            .map(|r| {
                (
                    r["from"].clone(),
                    r["to"].clone(),
                    r["s_nom_mva"].parse().expect("a rating"),
                )
            })
            .collect();
    let states = table(Path::new(&args[3]));
    let mut codes: Vec<String> = states.iter().map(|r| r["state"].clone()).collect();
    codes.dedup();
    codes.sort();
    codes.dedup();
    let west = codes
        .iter()
        .position(|c| *c == args[4])
        .expect("the state of the west");
    let (tie, mva) = args[5].split_once('=').expect("TIE=MVA");
    let before = Some((tie, mva.parse().expect("a rating")));
    let pair = |free| {
        [
            Grid::new(&ties, &codes, before, free),
            Grid::new(&ties, &codes, None, free),
        ]
    };
    let (seasons, params) = play(&args, &codes, &states);
    let run = |scale: &dyn Fn(i32, &BalanceInput) -> BalanceInput| -> Hours {
        seasons
            .iter()
            .map(|s| {
                let s = Season {
                    first_day: s.first_day,
                    year: s.year,
                    input: scale(s.year, &s.input),
                    shares: s.shares.clone(),
                };
                let r = balance(&params, &s.input);
                let (own, abroad) = positions(&s, &r, codes.len());
                (s.first_day, own, abroad, r.load_mwh)
            })
            .collect()
    };
    for (k, code) in codes.iter().enumerate() {
        let s = &seasons[seasons.len() - 2].shares;
        println!(
            "state {code}: load {:.3} river {:.3} storage {:.3} pumped {:.3} wind {:.3} pv {:.3} fossil {:.3} other {:.3} border {:.3}",
            s.load[k],
            s.river[k],
            s.storage[k],
            s.pumped[k],
            s.wind[k],
            s.pv[k],
            s.fossil[k],
            s.other[k],
            pair(false)[0].border[k]
        );
    }
    let base = run(&|_, i| i.clone());
    for free in [false, true] {
        println!(
            "\n=== exchange with abroad: {}",
            if free {
                "over any border"
            } else {
                "shared by the lines of the borders"
            }
        );
        let grids = pair(free);
        let clock = Instant::now();
        let prior = test(&base, |_| 0, &grids, F_PRIOR, west);
        println!(
            "cut test: {:.1} ms a season",
            1000.0 * clock.elapsed().as_secs_f64() / seasons.len() as f64
        );
        print(
            &format!("record years, f = {F_PRIOR}, grid before the last tie"),
            &codes,
            &prior,
        );

        for (name, wind, pv) in PLANS {
            // The whole fleet of the plan in the weather of every year.
            let factor = |year: i32, v: &dyn Fn(&BalanceInput) -> f64, twh: f64| {
                let of = seasons.iter().filter(|s| s.year == year);
                let hours: usize = of.clone().map(|s| s.input.load_mw.len()).sum();
                twh * 1e6 * hours as f64 / 8766.0 / of.map(|s| v(&s.input)).sum::<f64>()
            };
            let plan = run(&|year, i| {
                let (w, p) = (
                    factor(year, &|i| i.wind_mw.iter().sum(), wind),
                    factor(year, &|i| i.pv_mw.iter().sum(), pv),
                );
                let mut i = i.clone();
                i.wind_mw.iter_mut().for_each(|x| *x *= w);
                i.pv_mw.iter_mut().for_each(|x| *x *= p);
                i
            });
            print(
                &format!("{name}: wind {wind} and PV {pv} TWh, f = {F_PRIOR}, all ties"),
                &codes,
                &test(&plan, |_| 1, &grids, F_PRIOR, west),
            );
        }

        let hours = |f: f64| -> f64 {
            let r = test(&base, |_| 0, &grids, f, west);
            (r[&2019].congested + r[&2020].congested) as f64
        };
        let target = RECORD[0].1 + RECORD[1].1;
        let (mut lo, mut hi) = (0.0, 2.0);
        for _ in 0..30 {
            let mid = 0.5 * (lo + hi);
            if hours(mid) > target {
                lo = mid
            } else {
                hi = mid
            }
        }
        let fitted = test(&base, |_| 0, &grids, hi, west);
        print(
            &format!("record years, fitted f = {hi:.4}"),
            &codes,
            &fitted,
        );
        for (y, record) in RECORD {
            let n = fitted[&y].congested as f64;
            println!(
                "{y}: {n} hours, record {record}, error {:.0} %",
                100.0 * (n / record - 1.0)
            );
        }
        let model: Vec<f64> = [2021, 2022]
            .iter()
            .flat_map(|y| fitted[y].months)
            .map(|n| n as f64)
            .collect();
        let record: Vec<f64> = RECORD_MONTHS.concat();
        println!(
            "months of 2021 and 2022: r = {:.2}",
            correlation(&model, &record)
        );
    }

    let (mut good, mut error) = (0, 0.0);
    for (month, state, record) in BALANCES {
        let k = codes.iter().position(|c| c == state).expect("a state");
        let mut gwh = 0.0;
        for (first, own, ..) in &base {
            for (t, net) in own.iter().enumerate() {
                let (y, m, _) = civil_from_days(first + (t / 24) as i64);
                if y == 2023 && m == i64::from(month) {
                    gwh += net[k] / 1000.0
                }
            }
        }
        good += usize::from(gwh * record > 0.0);
        error += (gwh - record).abs() / BALANCES.len() as f64;
        println!("balance 2023-{month:02} state {state}: {gwh:.0} GWh, record {record:.0}");
    }
    println!(
        "right sign {good} of {}, mean absolute error {error:.0} GWh",
        BALANCES.len()
    );
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let c = |x: &[f64], mx: f64, y: &[f64], my: f64| {
        x.iter()
            .zip(y)
            .map(|(p, q)| (p - mx) * (q - my))
            .sum::<f64>()
    };
    c(a, ma, b, mb) / (c(a, ma, a, ma) * c(b, mb, b, mb)).sqrt()
}
