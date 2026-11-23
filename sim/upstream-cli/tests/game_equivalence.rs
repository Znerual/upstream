//! The in-game weather perturbation and the offline one (`upstream-cli climate perturb`) are the
//! same chain: the same inputs give the same perturbed forcing, bit for bit.
//!
//! A synthetic package of three units and two years is exported with `export_climate` (which writes
//! the patterns, the heavy-day shares and the land parameters), the CLI perturbs the same forcing
//! from the same pattern file and parameters (`--pattern`, `--params`, closure on the record), and
//! the game's `ClimateGame` perturbs the same days with the files it loaded from the package. Two
//! warming inputs are compared: a constant 2 K (`--delta-k`) and the global temperature of game year
//! 2050 against the weather year (`--game-year`, FaIR run of the package's scenario).

use std::{fs, path::Path, process::Command};

use upstream_godot::{
    calendar::Date,
    climate_export::{Options, export},
    climate_game::ClimateGame,
    time::{perturb_values, warm_values},
};

const UNITS: usize = 3;
const VARS: usize = 6;

/// Deterministic pseudo-random numbers in [0, 1).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Two years of daily weather (1998 and 1999) per unit, as `f32` in package order: wet and dry days,
/// snow-rain transitions in winter, a seasonal cycle.
fn weather() -> (Vec<Date>, Vec<f32>) {
    let mut dates = Vec::new();
    let mut d = Date::new(1998, 1, 1);
    while d <= Date::new(1999, 12, 31) {
        dates.push(d);
        d = d.next_day();
    }
    let mut rng = Lcg(7);
    let mut values = Vec::new();
    for date in &dates {
        let doy = f64::from(date.day_of_year());
        let season = (doy / 365.25 * std::f64::consts::TAU - 1.9).sin();
        for u in 0..UNITS {
            let wet = rng.next() < 0.45;
            let p = if wet {
                -6.0 * (1.0 - rng.next()).ln()
            } else {
                0.0
            };
            let t = 5.0 + 11.0 * season + u as f64 + 3.0 * (rng.next() - 0.5);
            let t_min = t - 3.0 - rng.next();
            let t_max = t + 3.0 + rng.next();
            let ea = 0.6 + 0.25 * season + 0.05 * rng.next();
            let rs = 11.0 + 9.0 * season + 2.0 * rng.next();
            let wind = 1.2 + 1.5 * rng.next();
            values.extend([p, t_min, t_max, ea, rs, wind].map(|v| v as f32));
        }
    }
    (dates, values)
}

/// Pattern table of the monthly ensemble: every quantity, with a seasonal shape so that months differ.
fn patterns_text() -> String {
    let mut s = String::from(
        "unit,month,quantity,mean,sd,min,max,models\n*,0,heavy_day_mm,12,0,12,12,15\n",
    );
    for (name, base, shape) in [
        ("t_min", 1.3, 0.2),
        ("t_max", 1.5, 0.3),
        ("relative_humidity", -0.004, 0.003),
        ("vapour_pressure", 0.065, 0.0),
        ("precipitation", 0.012, 0.02),
        ("precipitation_light", 0.005, 0.03),
        ("precipitation_heavy", 0.05, 0.02),
        ("solar_radiation", 0.004, 0.003),
        ("wind", -0.006, 0.004),
    ] {
        for m in 1..=12 {
            let v = base + shape * (f64::from(m) / 12.0 * std::f64::consts::TAU).cos();
            s.push_str(&format!("*,{m},{name},{v},0,{v},{v},15\n"));
        }
    }
    s
}

const PARAMS: &str = "snow_correction = 1.4518\ndegree_day_factor = 2.0249\nt_rain = 2.309\nt_snow = -2.7953\n\
t_melt = 0.5684\nfield_capacity = 302.8683\nlp_ratio = 0.8215\nbeta = 19.7115\nk0 = 0.0188\nk1 = 29.1527\n\
k2 = 55.7954\nupper_threshold = 13.937\npercolation = 1.5481\nrain_correction = 1.122\nvelocity_ms = 1.0699\n";

fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn read_f32(path: &Path) -> Vec<f32> {
    let bytes = fs::read(path).unwrap();
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// Runs `upstream-cli climate perturb` with `extra` options on the forcing of `dir` and returns the
/// perturbed values.
fn offline(dir: &Path, patterns: &Path, params: &Path, name: &str, extra: &[&str]) -> Vec<f32> {
    let out = dir.join(name);
    let status = Command::new(env!("CARGO_BIN_EXE_upstream-cli"))
        .args(["climate", "perturb", "--forcing"])
        .arg(dir.join("offline-forcing"))
        .arg("--out")
        .arg(&out)
        .arg("--pattern")
        .arg(patterns)
        .arg("--params")
        .arg(params)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    read_f32(&out.join("forcing.bin"))
}

#[test]
fn game_and_offline_chain_give_the_same_perturbed_forcing() {
    let dir = std::env::temp_dir().join(format!("upstream-equivalence-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let (dates, values) = weather();
    let days = dates.len();

    // The package as export_package writes it (the parts export_climate reads), and the catchment.
    let package = dir.join("package");
    let catchment = dir.join("catchment");
    fs::create_dir_all(&package).unwrap();
    fs::create_dir_all(catchment.join("climate")).unwrap();
    fs::write(package.join("forcing.f32"), bytes(&values)).unwrap();
    fs::write(
        package.join("dates.txt"),
        dates.iter().map(|d| format!("{d}\n")).collect::<String>(),
    )
    .unwrap();
    fs::write(package.join("params.txt"), PARAMS).unwrap();
    let patterns = catchment.join("climate/patterns-monthly.csv");
    fs::write(&patterns, patterns_text()).unwrap();
    // The region may take its precipitation from the regional models (`precipitation_source`); the
    // test gives that copy the same table, so either choice perturbs identically.
    fs::write(
        catchment.join("climate/patterns-monthly-cordex.csv"),
        patterns_text(),
    )
    .unwrap();
    // The daily-model file must not be chosen over the ensemble.
    fs::write(
        catchment.join("climate/patterns.csv"),
        "unit,month,quantity,mean,sd,min,max,models\n",
    )
    .unwrap();
    // Emissions tables of the pipeline step `emissions` (synthetic: the copy is what is tested).
    let emissions = dir.join("emissions");
    fs::create_dir_all(&emissions).unwrap();
    let world: String = std::iter::once("year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2\n".to_string())
        .chain((1750..=2100).map(|y| {
            let t = f64::from(y - 1750) / 350.0;
            format!(
                "{y},{:.3},{:.2},{:.4},0.0\n",
                1.0 + 40.0 * t,
                20.0 + 350.0 * t,
                0.1 + 8.0 * t
            )
        }))
        .collect();
    for id in ["ssp126", "ssp245", "ssp370"] {
        fs::write(emissions.join(format!("world_{id}.csv")), &world).unwrap();
    }
    fs::write(
        emissions.join("country_AUT.csv"),
        "year,mt_co2e,world_mt_co2e\n1950,36,10000\n1990,80,38000\n2023,70,53000\n",
    )
    .unwrap();
    // Every country the AI groups name (in the common table and the region's neighbours) emits 1 %.
    let mut codes: Vec<String> = Vec::new();
    for file in ["common/climate_game.toml", "austria/region.toml"] {
        let table: toml::Table = fs::read_to_string(regions.join(file))
            .unwrap()
            .parse()
            .unwrap();
        let lists = table
            .get("ai")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|g| g.get("members"))
            .chain(table.get("emissions").and_then(|e| e.get("neighbours")));
        for list in lists.filter_map(toml::Value::as_array) {
            codes.extend(list.iter().filter_map(|c| c.as_str().map(str::to_string)));
        }
    }
    codes.sort_unstable();
    codes.dedup();
    let countries: String = std::iter::once("area,year,mt_co2e,world_mt_co2e\n".to_string())
        .chain(
            codes
                .iter()
                .flat_map(|c| (2021..=2023).map(move |y| format!("{c},{y},530,53000\n"))),
        )
        .collect();
    fs::write(emissions.join("countries.csv"), countries).unwrap();
    let line = export(&Options {
        catchment: catchment.display().to_string(),
        regions: regions.display().to_string(),
        region: "austria".into(),
        emissions: emissions.display().to_string(),
        out: package.display().to_string(),
    })
    .unwrap();
    assert!(line.contains("patterns-monthly"), "{line}");
    assert!(line.contains("heavy-day shares"), "{line}");

    // The offline forcing package of the CLI: the same record.
    let forcing = dir.join("offline-forcing");
    fs::create_dir_all(&forcing).unwrap();
    fs::write(forcing.join("forcing.bin"), bytes(&values)).unwrap();
    fs::copy(package.join("dates.txt"), forcing.join("dates.txt")).unwrap();
    fs::write(
        forcing.join("forcing.json"),
        format!("{{\"units\": {UNITS}}}"),
    )
    .unwrap();
    // The CLI reads the pattern file the package carries, and the same parameters.
    let packaged_patterns = package.join("climate/patterns.csv");
    assert_eq!(
        fs::read_to_string(&packaged_patterns).unwrap(),
        patterns_text(),
        "the package carries the ensemble pattern file"
    );
    let params = package.join("params.txt");

    let mut game = ClimateGame::load(&package, UNITS, 1950, Date::new(2023, 12, 31))
        .unwrap()
        .unwrap();
    assert!(
        game.corrected_chain(),
        "heavy shares and land parameters loaded"
    );

    let per_day = UNITS * VARS;
    // Case 1: a constant warming of 2 K for every day.
    let expected = offline(
        &dir,
        &packaged_patterns,
        &params,
        "plus2",
        &["--delta-k", "2"],
    );
    let mut record_days = values.clone();
    for (d, date) in dates.iter().enumerate() {
        warm_values(
            &mut record_days[d * per_day..(d + 1) * per_day],
            date.month as u8,
            game.perturbation(),
            2.0,
        );
    }
    assert_eq!(record_days, expected, "record days (previews)");
    // Generated days take the other entry point: consecutive days from a first epoch day.
    let mut block = values.clone();
    let first = upstream_godot::time::epoch_day(dates[0]);
    perturb_values(&mut block, first, game.perturbation(), 2.0);
    assert_eq!(block, expected, "generated days");
    assert_ne!(expected, values, "the perturbation does something");

    // Case 2: game year 2050, dT = T_game(2050) - T_hist(weather year) from FaIR and the record.
    game.ensure_year(2050).unwrap();
    let expected = offline(
        &dir,
        &packaged_patterns,
        &params,
        "game2050",
        &[
            "--game-year",
            "2050",
            "--obs",
            package.join("climate/gmt_observed.csv").to_str().unwrap(),
            "--scenario",
            package
                .join("climate/scenario_ssp245.csv")
                .to_str()
                .unwrap(),
            "--config",
            package.join("climate/config.toml").to_str().unwrap(),
        ],
    );
    let mut from_game = values.clone();
    for (d, date) in dates.iter().enumerate() {
        let dt = game.warming_of_record_day(date.year, 2050).unwrap();
        warm_values(
            &mut from_game[d * per_day..(d + 1) * per_day],
            date.month as u8,
            game.perturbation(),
            dt,
        );
    }
    assert_eq!(from_game.len(), days * per_day);
    assert_eq!(from_game, expected, "game year 2050");
    fs::remove_dir_all(&dir).ok();
}
