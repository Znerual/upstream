//! Fit and checks of the hourly electricity balance against the Austrian record 2015 to 2019.
//!
//! ```text
//! cargo run --release -p upstream-game --example power_balance_check -- <repo> fit
//! cargo run --release -p upstream-game --example power_balance_check -- <repo> load
//! cargo run --release -p upstream-game --example power_balance_check -- <repo> years
//! cargo run --release -p upstream-game --example power_balance_check -- <repo> dump <dir>
//! ```
//!
//! `fit` prints the load shape and the price shape (fit on 2015 to 2017), `load` their errors in the
//! fit and the check period, `years` the annual sums beside the record, and `dump` writes test
//! seasons with the result of the rule for the linear programme of
//! `data/logs/energy/balance_lp.py`. Reads `data/raw/energy-opsd` (testing only, licence unclear) and the
//! daily weather of `data/export/austria`.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Instant;

use upstream_game::power_balance::params::{Holidays, LoadShape};
use upstream_game::power_balance::profile::{
    DayType, LoadDay, cooling_degrees, day_weight, foreign_price, heat_factor, heating_degrees,
    hourly_load, load_days,
};
use upstream_game::power_balance::{
    BalanceInput, BalanceParams, BalanceResult, CountryPower, PumpedStorage, Reservoirs, balance,
};
use upstream_sim::weather::calendar::{Season, civil_from_days, days_from_civil, parse_date};

/// Carbon price of the plausibility years, EUR/t (order of the EU ETS mean 2015-2019, estimate).
const CARBON_PRICE: f64 = 12.0;
const FIRST: i64 = 2015;
const LAST: i64 = 2019;

/// Hourly record in winter time, `None` where a value is missing.
struct Record {
    first_day: i64,
    load: Vec<Option<f64>>,
    price: Vec<Option<f64>>,
    pv: Vec<Option<f64>>,
    wind: Vec<Option<f64>>,
    temperature: Vec<f64>,
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn record(repo: &Path) -> Record {
    let first_day = days_from_civil(FIRST, 1, 1);
    let days = (days_from_civil(LAST + 1, 1, 1) - first_day) as usize;
    let text = read(&repo.join("data/raw/energy-opsd/time_series_60min_singleindex.csv"));
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().expect("header").split(',').collect();
    let names = [
        "AT_load_actual_entsoe_transparency",
        "AT_price_day_ahead",
        "AT_solar_generation_actual",
        "AT_wind_onshore_generation_actual",
    ];
    let cols = names.map(|n| header.iter().position(|h| *h == n).expect("column"));
    let mut v = [(); 4].map(|()| vec![None; days * 24]);
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        let utc: i64 = f[0][11..13].parse().expect("hour");
        // Winter time is UTC + 1 h.
        let h = (parse_date(f[0]).expect("date") - first_day) * 24 + utc + 1;
        if h >= 0 && (h as usize) < days * 24 {
            for (s, c) in v.iter_mut().zip(cols) {
                s[h as usize] = f[c].parse::<f64>().ok();
            }
        }
    }
    let [load, price, pv, wind] = v;
    Record {
        first_day,
        load,
        price,
        pv,
        wind,
        temperature: temperatures(repo, first_day, days),
    }
}

/// Daily mean temperature (mean of minimum and maximum) weighted with the population.
fn temperatures(repo: &Path, first_day: i64, days: usize) -> Vec<f64> {
    let dir = repo.join("data/export/austria");
    let persons = read(&dir.join("demand/demand-2011.csv"));
    let weights: Vec<f64> = persons
        .lines()
        .skip(1)
        .map(|l| {
            l.split(',')
                .nth(2)
                .and_then(|x| x.parse().ok())
                .unwrap_or(0.0)
        })
        .collect();
    let units = weights.len();
    let dates = read(&dir.join("dates.txt"));
    let start = parse_date(dates.lines().next().expect("dates")).expect("date");
    let row = units * 6 * 4;
    let mut f = fs::File::open(dir.join("forcing.f32")).expect("forcing.f32");
    f.seek(SeekFrom::Start((first_day - start) as u64 * row as u64))
        .expect("seek");
    let mut buf = vec![0u8; row];
    (0..days)
        .map(|_| {
            f.read_exact(&mut buf).expect("forcing");
            let x = |u: usize, k: usize| {
                let o = (u * 6 + k) * 4;
                f64::from(f32::from_le_bytes(
                    buf[o..o + 4].try_into().expect("4 bytes"),
                ))
            };
            let (mut s, mut w) = (0.0, 0.0);
            for (u, p) in weights.iter().enumerate() {
                let t = 0.5 * (x(u, 1) + x(u, 2));
                if t.is_finite() {
                    s += p * t;
                    w += p;
                }
            }
            s / w
        })
        .collect()
}

/// Contiguous day ranges of the seasons inside the record: (season, its year, from, to).
fn seasons(r: &Record) -> Vec<(Season, i64, usize, usize)> {
    let mut out: Vec<(Season, i64, usize, usize)> = Vec::new();
    for d in 0..r.temperature.len() {
        let (s, y) = Season::of_day(r.first_day + d as i64);
        match out.last_mut() {
            Some(l) if l.0 == s && l.1 == y => l.3 = d + 1,
            _ => out.push((s, y, d, d + 1)),
        }
    }
    out
}

/// Ordinary least squares by the normal equations.
fn least_squares(rows: &[Vec<f64>], y: &[f64]) -> Vec<f64> {
    let n = rows[0].len();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (r, y) in rows.iter().zip(y) {
        for i in 0..n {
            for j in 0..n {
                a[i][j] += r[i] * r[j];
            }
            a[i][n] += r[i] * y;
        }
    }
    for i in 0..n {
        let p = (i..n)
            .max_by(|&x, &z| a[x][i].abs().total_cmp(&a[z][i].abs()))
            .expect("row");
        a.swap(i, p);
        let pivot = a[i].clone();
        for (k, row) in a.iter_mut().enumerate() {
            if k != i {
                let f = row[i] / pivot[i];
                for j in i..=n {
                    row[j] -= f * pivot[j];
                }
            }
        }
    }
    (0..n).map(|i| a[i][n] / a[i][i]).collect()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Load shape from the days `[from, to)` of the record.
fn fit_shape(r: &Record, holidays: &Holidays, from: usize, to: usize) -> LoadShape {
    let days = load_days(r.first_day, &r.temperature, holidays);
    // Profile by clock hour of days with all hours.
    let mut sums = vec![vec![vec![(0.0, 0usize); 24]; 3]; 4];
    let mut level = vec![None; to];
    for d in from..to {
        let shift = usize::from(days[d].summer_time);
        if d == 0 && shift > 0 {
            continue;
        }
        let v: Option<Vec<f64>> = (0..24).map(|k| r.load[d * 24 + k - shift]).collect();
        let Some(v) = v else { continue };
        let m = mean(&v);
        level[d] = Some(m);
        let s = &mut sums[days[d].season.index()][days[d].day_type as usize];
        for (k, x) in v.iter().enumerate() {
            s[k].0 += x / m;
            s[k].1 += 1;
        }
    }
    let hours = sums
        .iter()
        .map(|s| {
            s.iter()
                .map(|t| t.iter().map(|x| x.0 / x.1 as f64).collect())
                .collect()
        })
        .collect();
    // Daily level against the mean of its season: day type and degree days, one intercept a season.
    let (mut rows, mut ys, mut starts) = (Vec::new(), Vec::new(), Vec::new());
    for (_, _, a, b) in seasons(r).into_iter().filter(|s| s.2 >= from && s.3 <= to) {
        let x: Vec<(usize, f64)> = (a..b).filter_map(|d| level[d].map(|l| (d, l))).collect();
        let m = mean(&x.iter().map(|q| q.1).collect::<Vec<_>>());
        let f: Vec<Vec<f64>> = x
            .iter()
            .map(|(d, _)| {
                let q = &days[*d];
                vec![
                    f64::from(u8::from(q.day_type == DayType::Saturday)),
                    f64::from(u8::from(q.day_type == DayType::Sunday)),
                    heating_degrees(q.mean_temperature_c),
                    cooling_degrees(q.mean_temperature_c),
                ]
            })
            .collect();
        let fm: Vec<f64> = (0..4)
            .map(|k| mean(&f.iter().map(|q| q[k]).collect::<Vec<_>>()))
            .collect();
        for (q, (_, l)) in f.iter().zip(&x) {
            rows.push(q.iter().zip(&fm).map(|(a, b)| a - b).collect());
            ys.push(l / m - 1.0);
        }
        starts.push(fm);
    }
    let b = least_squares(&rows, &ys);
    let c = mean(
        &starts
            .iter()
            .map(|fm| 1.0 - fm.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>())
            .collect::<Vec<_>>(),
    );
    LoadShape {
        saturday: 1.0 + b[0] / c,
        sunday: 1.0 + b[1] / c,
        heating_per_k: b[2] / c,
        cooling_per_k: b[3] / c,
        hours,
    }
}

fn fit(r: &Record, country: &CountryPower) {
    let to = (days_from_civil(2018, 1, 1) - r.first_day) as usize;
    let s = fit_shape(r, &country.holidays.value, 0, to);
    println!(
        "saturday = {:.4}\nsunday = {:.4}\nheating_per_k = {:.5}\ncooling_per_k = {:.5}\nhours = [",
        s.saturday, s.sunday, s.heating_per_k, s.cooling_per_k
    );
    for season in &s.hours {
        println!("  [");
        for d in season {
            let t: Vec<String> = d.iter().map(|x| format!("{x:.3}")).collect();
            println!("    [{}],", t.join(", "));
        }
        println!("  ],");
    }
    println!("]");
    let (x, y) = price_rows(r, 0, to);
    let b = least_squares(&x, &y);
    println!(
        "price shape: load {:.3}, wind {:.3}, pv {:.3}",
        b[0], b[1], b[2]
    );
}

/// Relative load, wind and PV against the relative price, each around its season's mean.
fn price_rows(r: &Record, from: usize, to: usize) -> (Vec<Vec<f64>>, Vec<f64>) {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for (_, _, a, b) in seasons(r) {
        let v: Vec<[f64; 4]> = (a.max(from) * 24..b.min(to).max(a.max(from)) * 24)
            .filter_map(|h| Some([r.load[h]?, r.wind[h]?, r.pv[h]?, r.price[h]?]))
            .collect();
        if v.is_empty() {
            continue;
        }
        let m: Vec<f64> = (0..4)
            .map(|k| mean(&v.iter().map(|q| q[k]).collect::<Vec<_>>()))
            .collect();
        for q in &v {
            x.push((0..3).map(|k| q[k] / m[k] - 1.0).collect());
            y.push(q[3] / m[3] - 1.0);
        }
    }
    (x, y)
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let (ma, mb) = (mean(a), mean(b));
    let s = |x: &[f64], m: f64, y: &[f64], n: f64| -> f64 {
        x.iter().zip(y).map(|(p, q)| (p - m) * (q - n)).sum()
    };
    s(a, ma, b, mb) / (s(a, ma, a, ma) * s(b, mb, b, mb)).sqrt()
}

fn load_errors(r: &Record, shape: &LoadShape, country: &CountryPower) {
    let days = load_days(r.first_day, &r.temperature, &country.holidays.value);
    println!(
        "period       hours   MAPE %  RMSE %  bias %      r  daily MAPE %  peak hour model/record MW"
    );
    let split = (days_from_civil(2018, 1, 1) - r.first_day) as usize;
    for (name, from, to) in [("2015-2017", 0, split), ("2018-2019", split, days.len())] {
        let (mut m, mut o) = (Vec::new(), Vec::new());
        let (mut md, mut od) = (Vec::new(), Vec::new());
        for (season, year, a, b) in seasons(r) {
            let (a, b) = (a.max(from), b.min(to));
            if a >= b {
                continue;
            }
            let v = &r.load[a * 24..b * 24];
            let known: f64 = v.iter().flatten().sum();
            let n = v.iter().flatten().count() as f64;
            let l = hourly_load(shape, known / n * v.len() as f64, &days[a..b]);
            let errors: Vec<f64> = l
                .iter()
                .zip(v)
                .filter_map(|(x, y)| y.map(|y| ((x - y) / y).abs()))
                .collect();
            println!("  {season:?} {year}: MAPE {:.2} %", 100.0 * mean(&errors));
            for (x, y) in l.iter().zip(v) {
                if let Some(y) = y {
                    m.push(*x);
                    o.push(*y);
                }
            }
            for (x, y) in l.chunks(24).zip(v.chunks(24)) {
                if y.iter().all(Option::is_some) {
                    md.push(mean(x));
                    od.push(mean(&y.iter().flatten().copied().collect::<Vec<_>>()));
                }
            }
        }
        let mape = |a: &[f64], b: &[f64]| {
            100.0
                * mean(
                    &a.iter()
                        .zip(b)
                        .map(|(x, y)| ((x - y) / y).abs())
                        .collect::<Vec<_>>(),
                )
        };
        let mse = mean(
            &m.iter()
                .zip(&o)
                .map(|(x, y)| (x - y).powi(2))
                .collect::<Vec<_>>(),
        );
        let top = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
        println!(
            "{name}  {:7}  {:7.2} {:7.2} {:7.2}  {:.3}  {:12.2}  {:.0} / {:.0}",
            m.len(),
            mape(&m, &o),
            100.0 * mse.sqrt() / mean(&o),
            100.0 * (mean(&m) / mean(&o) - 1.0),
            correlation(&m, &o),
            mape(&md, &od),
            top(&m),
            top(&o)
        );
    }
}

fn price_errors(r: &Record, p: &BalanceParams) {
    let s = p.foreign_price_shape.value;
    let split = (days_from_civil(2018, 1, 1) - r.first_day) as usize;
    for (name, from, to) in [
        ("2015-2017", 0, split),
        ("2018", split, r.temperature.len()),
    ] {
        let (x, y) = price_rows(r, from, to);
        let f: Vec<f64> = x
            .iter()
            .map(|q| s.load * q[0] + s.wind * q[1] + s.pv * q[2])
            .collect();
        println!(
            "neighbours' price {name}: r {:.3} on {} hours",
            correlation(&f, &y),
            y.len()
        );
    }
}

fn table(repo: &Path, file: &str) -> Vec<HashMap<String, String>> {
    let text = read(&repo.join("regions/austria").join(file));
    let mut l = text.lines().filter(|l| !l.trim().is_empty());
    let head: Vec<String> = l
        .next()
        .expect("header")
        .split(',')
        .map(String::from)
        .collect();
    l.map(|l| {
        head.iter()
            .cloned()
            .zip(l.split(',').map(String::from))
            .collect()
    })
    .collect()
}

fn number(row: &HashMap<String, String>, key: &str) -> f64 {
    row[key].parse().unwrap_or_else(|_| panic!("{key}"))
}

struct Country<'a> {
    record: &'a Record,
    params: &'a BalanceParams,
    power: &'a CountryPower,
    /// Record of the energy balance by year.
    energy: BTreeMap<i64, HashMap<String, String>>,
    /// Simulated hydropower by (year, season).
    hydro: BTreeMap<(i64, usize), HashMap<String, String>>,
}

impl Country<'_> {
    fn energy(&self, year: i64, key: &str) -> f64 {
        number(&self.energy[&year], key)
    }

    /// Generation the balance of the record does not name (coke-oven and blast-furnace gas), GWh.
    fn other(&self, year: i64) -> f64 {
        let g = |k| self.energy(year, k);
        g("demand_gwh")
            - [
                "hydro_gwh",
                "wind_solar_gwh",
                "biomass_gwh",
                "hard_coal_gwh",
                "lignite_gwh",
                "oil_gwh",
                "gas_gwh",
                "net_imports_gwh",
            ]
            .iter()
            .map(|k| g(k))
            .sum::<f64>()
    }

    /// Simulated hydropower (GWh) of days `[a, b)` of one season: run of river and small plants,
    /// natural inflow of the stores.
    fn simulated_hydro(&self, season: Season, year: i64, a: usize, b: usize) -> [f64; 2] {
        let (from, to) = season.days(year);
        let part = (b - a) as f64 / (to - from) as f64;
        let row = &self.hydro[&(year, season.index())];
        let g = |k: &str| number(row, k) * part;
        [
            g("run_of_river_gwh") + g("small_hydro_gwh"),
            g("storage_gwh") + g("pumped_storage_gwh"),
        ]
    }

    /// Parts of the calendar year: (season, its year, from, to).
    fn parts(&self, year: i64) -> Vec<(Season, i64, usize, usize)> {
        let a = (days_from_civil(year, 1, 1) - self.record.first_day) as usize;
        let b = (days_from_civil(year + 1, 1, 1) - self.record.first_day) as usize;
        seasons(self.record)
            .into_iter()
            .map(|(s, y, f, t)| (s, y, f.max(a), t.min(b)))
            .filter(|p| p.2 < p.3)
            .collect()
    }

    fn input(
        &self,
        year: i64,
        part: (Season, i64, usize, usize),
        hydro_scale: f64,
    ) -> BalanceInput {
        let (season, season_year, a, b) = part;
        let r = self.record;
        let n = (b - a) * 24;
        let days = load_days(
            r.first_day + a as i64,
            &r.temperature[a..b],
            &self.power.holidays.value,
        );
        // Share of the year's consumption: the recorded load of these days.
        let known = |x: usize, y: usize| -> f64 { r.load[x * 24..y * 24].iter().flatten().sum() };
        let whole: f64 = self.parts(year).iter().map(|p| known(p.2, p.3)).sum();
        let demand =
            self.energy(year, "demand_gwh") * 1000.0 * (1.0 - self.power.pumping_loss_share.value);
        let load_mw = hourly_load(
            &self.params.load_shape.value,
            demand * known(a, b) / whole,
            &days,
        );
        // Recorded wind and PV, raised to the energy balance (the hourly record misses plants).
        let series = |v: &[Option<f64>]| -> Vec<f64> {
            v[a * 24..b * 24].iter().map(|x| x.unwrap_or(0.0)).collect()
        };
        let hours = |v: &[Option<f64>]| -> f64 {
            self.parts(year)
                .iter()
                .map(|p| v[p.2 * 24..p.3 * 24].iter().flatten().sum::<f64>())
                .sum()
        };
        let up = self.energy(year, "wind_solar_gwh") * 1000.0 / (hours(&r.wind) + hours(&r.pv));
        let wind_mw: Vec<f64> = series(&r.wind).iter().map(|x| x * up).collect();
        let pv_mw: Vec<f64> = series(&r.pv).iter().map(|x| x * up).collect();
        let [river, stored] = self
            .simulated_hydro(season, season_year, a, b)
            .map(|x| x * hydro_scale * 1000.0);
        let year_hours = if days_from_civil(year + 1, 1, 1) - days_from_civil(year, 1, 1) == 366 {
            8784.0
        } else {
            8760.0
        };
        let must = (self.energy(year, "biomass_gwh") + self.other(year)) * 1000.0 / year_hours;
        let c = self.power;
        let heat = heat_factor(
            &r.temperature[a..b],
            self.params.heat_led_base_share.value,
            c.normal_heating_degree_days.value,
        );
        BalanceInput {
            foreign_price_eur_mwh: foreign_price(
                &self.params.foreign_price_shape.value,
                self.params.foreign_price_eur_mwh.value,
                &load_mw,
                &wind_mw,
                &pv_mw,
            ),
            load_mw,
            run_of_river_mw: vec![river / n as f64; n],
            wind_mw,
            pv_mw,
            must_run_mw: vec![must; n],
            storage_inflow_mwh: vec![stored / (b - a) as f64; b - a],
            storage: Reservoirs {
                power_mw: c.storage_power_mw.value,
                energy_mwh: c.storage_energy_mwh.value,
                start_mwh: 0.5 * c.storage_energy_mwh.value,
                end_mwh: None,
            },
            pumped: PumpedStorage {
                turbine_mw: c.pumped_turbine_mw.value,
                pump_mw: c.pumped_pump_mw.value,
                energy_mwh: c.pumped_energy_mwh.value,
                start_mwh: 0.5 * c.pumped_energy_mwh.value,
                end_mwh: None,
                pump_efficiency: self.params.pump_efficiency.value,
                turbine_efficiency: self.params.turbine_efficiency.value,
            },
            thermal: self
                .params
                .plants(&c.fleet(year as f64), None, CARBON_PRICE, &heat)
                .expect("fuels"),
            import_capacity_mw: c.import_capacity_mw.value,
            export_capacity_mw: c.export_capacity_mw.value,
            keep_hours: true,
        }
    }

    fn hydro_scale(&self, year: i64) -> f64 {
        let simulated: f64 = self
            .parts(year)
            .iter()
            .map(|p| self.simulated_hydro(p.0, p.1, p.2, p.3).iter().sum::<f64>())
            .sum();
        self.energy(year, "hydro_gwh") / simulated
    }

    fn years(&self) {
        // Mean day-ahead price: 2015-2017 of the hourly record, 2018 and 2019 after E-Control
        // (Taetigkeitsbericht 2019).
        let recorded = |year: i64| match year {
            2018 => 46.4,
            2019 => 40.1,
            _ => {
                let s = (days_from_civil(year, 1, 1) - self.record.first_day) as usize * 24;
                let v = &self.record.price[s..s + 8760];
                v.iter().flatten().sum::<f64>() / v.iter().flatten().count() as f64
            }
        };
        for (title, scaled, by_year) in [
            ("hydropower scaled to the record of the year", true, false),
            (
                "hydropower as simulated (hydropower_national.csv)",
                false,
                false,
            ),
            (
                "as the first, neighbours at the recorded mean price of the year",
                true,
                true,
            ),
        ] {
            println!("\n{title}\nTWh; thermal = coal + oil + gas; record in brackets");
            println!(
                "year  thermal         net imports     pumped out  curtailed  unserved  peak import MW  price EUR/MWh (recorded)"
            );
            let (mut t0, mut t1, mut i0, mut i1) = (vec![], vec![], vec![], vec![]);
            for year in FIRST..=LAST {
                let k = if scaled { self.hydro_scale(year) } else { 1.0 };
                let v: Vec<BalanceResult> = self
                    .parts(year)
                    .into_iter()
                    .map(|p| {
                        let mut input = self.input(year, p, k);
                        if by_year {
                            let f = recorded(year) / self.params.foreign_price_eur_mwh.value;
                            input.foreign_price_eur_mwh.iter_mut().for_each(|x| *x *= f);
                        }
                        balance(self.params, &input)
                    })
                    .collect();
                let sum = |f: &dyn Fn(&BalanceResult) -> f64| v.iter().map(f).sum::<f64>() / 1e6;
                let thermal = ["hard_coal_gwh", "lignite_gwh", "oil_gwh", "gas_gwh"]
                    .iter()
                    .map(|k| self.energy(year, k))
                    .sum::<f64>()
                    / 1000.0;
                let net = self.energy(year, "net_imports_gwh") / 1000.0;
                let price = sum(&|r| r.mean_price_eur_mwh * r.load_mwh) / sum(&|r| r.load_mwh);
                t0.push(thermal);
                t1.push(sum(&|r| r.thermal_total_mwh()));
                i0.push(net);
                i1.push(sum(&|r| r.net_import_mwh()));
                println!(
                    "{year}  {:5.1} ({thermal:5.1})   {:5.1} ({net:5.1})   {:10.2}  {:9.3}  {:8.4}  {:14.0}  {price:6.1} ({:.1})",
                    t1[t1.len() - 1],
                    i1[i1.len() - 1],
                    sum(&|r| r.pumped_out_mwh),
                    sum(&|r| r.curtailed_mwh),
                    sum(&|r| r.unserved_mwh),
                    v.iter().map(|r| r.peak_import_mw).fold(0.0, f64::max),
                    recorded(year),
                );
            }
            println!(
                "mean  {:5.1} ({:5.1})   {:5.1} ({:5.1})   r over the years: thermal {:.2}, net imports {:.2}",
                mean(&t1),
                mean(&t0),
                mean(&i1),
                mean(&i0),
                correlation(&t1, &t0),
                correlation(&i1, &i0)
            );
        }
    }

    /// Test seasons: four of the record and six made harder.
    fn cases(&self) -> Vec<(String, BalanceInput)> {
        let part = |year: i64, s: Season| {
            seasons(self.record)
                .into_iter()
                .find(|p| p.0 == s && p.1 == year)
                .expect("season")
        };
        let take = |year: i64, s: Season| self.input(year, part(year, s), self.hydro_scale(year));
        let mut v = vec![
            ("winter-2017".to_string(), take(2017, Season::Winter)),
            ("spring-2019".to_string(), take(2019, Season::Spring)),
            ("summer-2018".to_string(), take(2018, Season::Summer)),
            ("autumn-2016".to_string(), take(2016, Season::Autumn)),
        ];
        let green = |mut x: BalanceInput| {
            x.wind_mw.iter_mut().for_each(|w| *w *= 4.0);
            x.pv_mw.iter_mut().for_each(|w| *w *= 12.0);
            x
        };
        v.push((
            "summer-2018-green".into(),
            green(take(2018, Season::Summer)),
        ));
        v.push((
            "winter-2017-green".into(),
            green(take(2017, Season::Winter)),
        ));
        let mut x = green(take(2018, Season::Summer));
        x.storage.energy_mwh = 60_000.0;
        x.storage.start_mwh = 30_000.0;
        x.export_capacity_mw = 2000.0;
        v.push(("summer-2018-green-small".into(), x));
        let mut x = take(2017, Season::Winter);
        x.import_capacity_mw = 2800.0;
        x.thermal.iter_mut().for_each(|t| t.capacity_mw *= 0.5);
        v.push(("winter-2017-scarce".into(), x));
        let mut x = take(2017, Season::Winter);
        x.import_capacity_mw = 2000.0;
        x.thermal.iter_mut().for_each(|t| t.capacity_mw *= 0.3);
        v.push(("winter-2017-shortage".into(), x));
        let mut x = take(2017, Season::Winter);
        x.storage.energy_mwh = 100_000.0;
        x.storage.start_mwh = 50_000.0;
        x.pumped.energy_mwh = 30_000.0;
        x.pumped.start_mwh = 15_000.0;
        v.push(("winter-2017-small-stores".into(), x));
        v
    }

    fn dump(&self, dir: &Path) {
        fs::create_dir_all(dir).expect("directory");
        for (name, input) in self.cases() {
            // Best of several runs: other jobs share the machine.
            let mut best = f64::INFINITY;
            let mut r = BalanceResult::default();
            for _ in 0..15 {
                let t = Instant::now();
                r = balance(self.params, &input);
                best = best.min(t.elapsed().as_secs_f64() * 1000.0);
            }
            println!(
                "{name}: {best:.1} ms, cost {:.0} EUR, unserved {:.0} MWh, curtailed {:.0}, spilled {:.0}",
                r.cost_eur, r.unserved_mwh, r.curtailed_mwh, r.spilled_mwh
            );
            let mut t = format!(
                "# cost={},storage={}|{}|{}|{},pumped={}|{}|{}|{}|{}|{}|{},import={},export={},rise={},fee={},lost={},plants=",
                r.cost_eur,
                input.storage.power_mw,
                input.storage.energy_mwh,
                input.storage.start_mwh,
                r.storage_end_mwh,
                input.pumped.turbine_mw,
                input.pumped.pump_mw,
                input.pumped.energy_mwh,
                input.pumped.start_mwh,
                r.pumped_end_mwh,
                input.pumped.pump_efficiency,
                input.pumped.turbine_efficiency,
                input.import_capacity_mw,
                input.export_capacity_mw,
                self.params.exchange_price_rise.value,
                self.params.exchange_cost_eur_mwh.value,
                self.params.lost_load_eur_mwh.value,
            );
            for p in &input.thermal {
                let _ = write!(t, "{}|{}|", p.marginal_cost_eur_mwh, p.cost_spread_eur_mwh);
            }
            t.push_str("\nneed,inflow,foreign");
            for p in &input.thermal {
                let _ = write!(t, ",flex_{0},heat_{0}", p.fuel);
            }
            t.push('\n');
            for h in 0..input.load_mw.len() {
                let need = input.load_mw[h]
                    - input.must_run_mw[h]
                    - input.run_of_river_mw[h]
                    - input.wind_mw[h]
                    - input.pv_mw[h];
                let _ = write!(
                    t,
                    "{need},{},{}",
                    input.storage_inflow_mwh[h / 24] / 24.0,
                    input.foreign_price_eur_mwh[h]
                );
                for p in &input.thermal {
                    let heat = p.heat_led_mw[h / 24].min(p.capacity_mw);
                    let _ = write!(t, ",{},{heat}", p.capacity_mw - heat);
                }
                t.push('\n');
            }
            fs::write(dir.join(format!("{name}.csv")), t).expect("write");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "power_balance_check <repo> fit|load|years|dump <dir>";
    let repo = PathBuf::from(args.first().expect(usage));
    let power = CountryPower::parse(&read(&repo.join("regions/austria/power_balance.toml")))
        .expect("country table");
    let r = record(&repo);
    let mode = args.get(1).expect(usage).as_str();
    if mode == "fit" {
        fit(&r, &power);
        return;
    }
    let params = BalanceParams::parse(&read(&repo.join("regions/common/power_balance.toml")))
        .expect("common table");
    let country = Country {
        record: &r,
        params: &params,
        power: &power,
        energy: table(&repo, "energy_history.csv")
            .into_iter()
            .map(|x| (number(&x, "year") as i64, x))
            .collect(),
        hydro: table(&repo, "hydropower_national.csv")
            .into_iter()
            .map(|x| {
                (
                    (number(&x, "year") as i64, number(&x, "season") as usize),
                    x,
                )
            })
            .collect(),
    };
    match mode {
        "load" => {
            load_errors(&r, &params.load_shape.value, &power);
            println!("\nfit without the uneven record before March 2016:");
            let day = |y, m| (days_from_civil(y, m, 1) - r.first_day) as usize;
            let late = fit_shape(&r, &power.holidays.value, day(2016, 3), day(2018, 1));
            println!(
                "  heating {:.5}, Sunday {:.4}",
                late.heating_per_k, late.sunday
            );
            load_errors(&r, &late, &power);
            price_errors(&r, &params);
            let n = r.temperature.len() as f64 / 365.25;
            println!(
                "heating degree days per year of the record: {:.0}",
                r.temperature
                    .iter()
                    .map(|&t| heating_degrees(t))
                    .sum::<f64>()
                    / n
            );
            let day = |t| LoadDay {
                season: Season::Winter,
                day_type: DayType::Workday,
                summer_time: false,
                mean_temperature_c: t,
            };
            println!(
                "a working day at -10 C against 15 C: {:.3}",
                day_weight(&params.load_shape.value, &day(-10.0))
                    / day_weight(&params.load_shape.value, &day(15.1))
            );
            println!("first day {:?}", civil_from_days(r.first_day));
        }
        "years" => country.years(),
        "dump" => country.dump(Path::new(args.get(2).expect(usage))),
        _ => panic!("{usage}"),
    }
}
