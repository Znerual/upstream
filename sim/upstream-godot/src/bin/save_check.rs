//! Checks that a loaded campaign goes on exactly as the one that was saved, and times saving and
//! loading (`docs/modules/save.md`).
//!
//! Usage:
//!   save_check compare <package> <seasons before> <seasons after> [run]
//!   save_check resume <package> <save file> <seasons after>
//!
//! `run` is `campaign:END_YEAR`, `campaign:START_YEAR-END_YEAR`, `scenario:ID` or `sandbox` (every lever moved); without it the
//! campaign to 2100 is played. With 0 seasons before the save the run is saved at its start.
//!
//! `compare` plays a campaign with orders, laws and research, saves it with an open plan, plays
//! on, then lets a new process (`resume`) load the file and play the same seasons. Per season both
//! print checksums of the daily outflow of every unit, of the country state, the score and of the
//! whole state of the campaign; all lines must agree. The line "simulated economy after the save" says how much of the economic
//! model the comparison has met (`scripts/gate.sh` reads it). The computing path is the machine's setting
//! (`UPSTREAM_COMPUTE=cpu|gpu`). With `UPSTREAM_SAVE_DUMP=<folder>` both write their last state
//! (MessagePack) there.
//!
//! Exit codes: 0 all lines agree, 2 they differ, 3 `compare` could not start because the package loader rejects the package
//! (`scripts/gate.sh --changed-results` reads it), 1 any other failure.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use upstream_game::economy2::shock::TRANSPORT;
use upstream_game::modes::{Mode, RunSetup, SandboxLevers};
use upstream_godot::{
    actions::{Action, Campaign, SeasonOutcome},
    calendar::Season,
    game::Game,
    load_progress::Progress,
    package::Package,
    power_parks::ParkKind,
    save,
};
use upstream_sim::amoc::Collapse;
use upstream_sim::snapshot::{Snapshot, debug_hash};

const REGION: &str = "austria";
const SEED: u64 = 1;
/// Exit code of a `compare` whose package the loader rejects.
const PACKAGE_REJECTED: u8 = 3;
/// The run without an argument.
const STANDARD: &str = "campaign:2100";

fn regions() -> PathBuf {
    std::env::var_os("UPSTREAM_REGIONS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions"),
        PathBuf::from,
    )
}

fn fnv(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Orders of one season, a function of the campaign and its season only, so that both runs give
/// the same. Refused orders count for nothing. Returns the number of accepted orders.
fn give_orders(c: &mut Campaign, g: &mut Game) -> usize {
    let k = c.state().season as usize;
    let units = c.units();
    let own: Vec<usize> = (0..units).filter(|u| c.ownership().is_own(*u)).collect();
    let unit = own[(k * 7 + 3) % own.len()];
    let other = own[(k * 5 + 1) % own.len()];
    let mut accepted = 0;
    // One kind of order per season, in turn.
    let action = match k % 17 {
        0 => Action::Wells {
            unit,
            capacity_m3d: 800.0,
        },
        1 => Action::Reservoir {
            unit,
            capacity_m3: 1.0e6,
        },
        2 => Action::Treatment {
            unit,
            capacity_m3d: 1500.0,
            train: "surface".into(),
        },
        3 => Action::Wetland {
            unit,
            share: 0.03,
            units: 0.0,
        },
        4 => Action::StormWater {
            unit,
            measure: "retention".into(),
            share: 0.3,
            units: 0.0,
        },
        5 => Action::SoilCare { unit, units: 0.0 },
        6 => Action::BufferStrip { unit, units: 0.0 },
        7 => Action::Hydropower {
            unit,
            capacity_mw: 1.0,
            upgrade: false,
        },
        8 => Action::Floodplain {
            unit,
            hectares: 20.0,
            polder: false,
        },
        9 => Action::Pipeline {
            from: unit,
            to: other,
            capacity_m3d: 500.0,
        },
        10 => Action::Wastewater {
            unit,
            level: "secondary".into(),
            units: 0.0,
        },
        11 => Action::LandUse {
            unit,
            targets: vec![("forest".into(), 0.5)],
            units: 0.0,
        },
        12 => Action::Recharge {
            unit,
            kind: upstream_godot::actions::recharge::RechargeKind::Basin,
            capacity_m3d: 500.0,
        },
        13 => Action::HazardProtection { unit },
        14 => Action::FishPass {
            unit,
            barriers: 0.0,
        },
        15 => Action::RiverRestoration {
            unit,
            km: 0.0,
            units: 0.0,
        },
        _ => Action::FloodProtection { unit, persons: 0.0 },
    };
    accepted += usize::from(c.plan(g, action).is_ok());
    // Parks at the first site from `unit` on that takes one; none without the hourly balance.
    if k % 8 < 2 && c.parks_available() {
        let kind = [ParkKind::Solar, ParkKind::Wind][k % 8];
        let first = own.iter().position(|u| *u == unit).unwrap_or(0);
        accepted += usize::from((0..own.len()).any(|i| {
            let park = Action::PowerPark {
                unit: own[(first + i) % own.len()],
                kind,
                capacity_mw: 20.0,
            };
            c.plan(g, park).is_ok()
        }));
    }
    // Works against large outages; none without them.
    if k % 4 < 2 && c.outages().is_some() {
        let work = if k.is_multiple_of(4) {
            Action::EmergencyPower { unit, persons: 0.0 }
        } else {
            Action::ElevatedStorage {
                unit,
                capacity_m3: 250.0,
            }
        };
        accepted += usize::from(c.plan(g, work).is_ok());
    }
    if let Some((id, _, _, _)) = c
        .buildable_stations(g)
        .into_iter()
        .nth(k % 3)
        .filter(|_| k.is_multiple_of(3))
    {
        let station = Action::Station {
            type_id: id,
            unit: Some(unit),
        };
        accepted += usize::from(c.plan(g, station).is_ok());
    }
    if k.is_multiple_of(2)
        && let Some(id) = c
            .research_list(g)
            .into_iter()
            .find(|r| !r.owned && !r.in_progress && r.blocked.is_empty())
            .map(|r| r.id)
    {
        accepted += usize::from(c.plan_research(g, &id).is_ok());
    }
    if k % 4 == 1 {
        let views = c.policy_views();
        let v = &views[(k / 4) % views.len()];
        let choice = v
            .choices
            .get(k % v.choices.len().max(1))
            .map(|c| c.0.clone());
        let level = v.min + (v.max - v.min) * 0.6;
        accepted += usize::from(c.plan_policy(&v.id, level, choice.as_deref()).is_ok());
    }
    if k % 10 == 4 {
        c.plan_maintenance_level(0.9);
        accepted += 1;
    }
    if let Some(climate) = g.climate.as_mut() {
        climate.set_pledge(Some(0.2));
    }
    accepted
}

/// What the seasons met of the economic model in the years it simulates (in the years of the record it changes nothing).
#[derive(Default)]
struct Met {
    seasons: usize,
    winters: usize,
    summers: usize,
    /// Seasons with a closed transport link, and the closures of all seasons.
    closed_seasons: usize,
    closures: usize,
    lost_meur: f64,
    transport_meur: f64,
}

impl Met {
    fn add(&mut self, out: &SeasonOutcome) {
        let Some(r) = out.turn.economy2.as_ref().filter(|r| r.active) else {
            return;
        };
        self.seasons += 1;
        self.winters += usize::from(out.season == Season::Winter);
        self.summers += usize::from(out.season == Season::Summer);
        let closed = r.transport.as_ref().map_or(0, |t| t.closed.len());
        self.closed_seasons += usize::from(closed > 0);
        self.closures += closed;
        if let Some(l) = &r.losses {
            self.lost_meur += l.total_meur;
            self.transport_meur += l.causes()[TRANSPORT];
        }
    }
}

impl std::fmt::Display for Met {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} seasons, {} winters, {} summers, {} transport closures in {} seasons, {:.3} million EUR lost, \
             {:.3} of it by closed and slow links",
            self.seasons,
            self.winters,
            self.summers,
            self.closures,
            self.closed_seasons,
            self.lost_meur,
            self.transport_meur
        )
    }
}

/// Plays `seasons` seasons and returns a line of checksums for each, and what they met.
fn play(c: &mut Campaign, g: &mut Game, seasons: usize, orders_given: bool) -> (Vec<String>, Met) {
    let mut lines = Vec::new();
    let mut met = Met::default();
    for i in 0..seasons {
        // The open plan of a save is played as it is.
        if i > 0 || !orders_given {
            give_orders(c, g);
        }
        match c.advance(g) {
            Ok(out) => {
                met.add(out);
                let flow = fnv(out
                    .report
                    .daily_unit_outflow_m3s
                    .iter()
                    .flatten()
                    .flat_map(|q| q.to_bits().to_le_bytes()));
                let (year, season) = (out.year, out.season);
                let outlet = out.report.discharge_mm;
                lines.push(format!(
                    "{year} {}: outflow {flow:016x} ({outlet:.6} mm), country {:016x}, score {:016x}, \
                     state {:016x}, facts {:016x}",
                    season.code(),
                    debug_hash(c.state()),
                    c.state().score.last_total.to_bits(),
                    fnv(state(c, g)),
                    debug_hash(&g.facts),
                ));
            }
            Err(e) => {
                lines.push(format!("the campaign stops: {e}"));
                break;
            }
        }
    }
    (lines, met)
}

fn pack(c: &Campaign, g: &Game, origin: &save::Origin) -> save::Packed {
    save::pack(c, g, origin, "check", "Check", "{}").expect("a campaign between seasons saves")
}

fn state(c: &Campaign, g: &Game) -> Vec<u8> {
    pack(c, g, &save::Origin::default()).state().to_vec()
}

/// Checksums of everything that counts as static data.
fn fixed(c: &Campaign, g: &Game) -> Vec<String> {
    let mut out = Vec::new();
    c.fixed("campaign", &mut out);
    g.fixed("game", &mut out);
    out.into_iter()
        .map(|(path, hash)| format!("static {path} {hash:016x}"))
        .collect()
}

fn dump(c: &Campaign, g: &Game, name: &str) {
    if let Some(dir) = std::env::var_os("UPSTREAM_SAVE_DUMP") {
        let path = Path::new(&dir).join(name);
        std::fs::write(&path, state(c, g)).expect("the dump folder is writable");
    }
}

fn resume(package: &Path, file: &Path, after: usize) -> Result<(), String> {
    let t = Instant::now();
    let (header, mut c, mut g, _) = save::load(file, package, &regions(), &Progress::none())?;
    eprintln!(
        "loaded {} {} on the {} in {:.2} s",
        header.season,
        header.year,
        g.compute.label(),
        t.elapsed().as_secs_f64()
    );
    for line in play(&mut c, &mut g, after, true).0 {
        println!("{line}");
    }
    for line in fixed(&c, &g) {
        println!("{line}");
    }
    dump(&c, &g, "resumed.msgpack");
    Ok(())
}

/// The run an argument names.
fn run_setup(text: &str) -> Result<RunSetup, String> {
    let (mode, value) = text.split_once(':').unwrap_or((text, ""));
    let base = RunSetup::default();
    Ok(match mode {
        "campaign" => {
            let bad = |_| "campaign:END_YEAR or campaign:START_YEAR-END_YEAR";
            let (start, end) = value
                .split_once('-')
                .map_or((None, value), |(a, b)| (Some(a), b));
            RunSetup {
                start_year: start.map(str::parse).transpose().map_err(bad)?,
                end_year: end.parse().map_err(bad)?,
                ..base
            }
        }
        "scenario" => RunSetup {
            mode: Mode::Scenario,
            scenario: value.into(),
            ..base
        },
        "sandbox" => RunSetup {
            mode: Mode::Sandbox,
            levers: SandboxLevers {
                warming_k: 1.5,
                demand_factor: 1.5,
                free_money: true,
                free_capital: true,
                all_knowledge: true,
                emissions_path: value.into(),
                amoc: Some(Collapse {
                    onset_year: 0,
                    strength: 0.0,
                }),
            },
            ..base
        },
        _ => return Err(format!("unknown run {text:?}")),
    })
}

fn compare(package: &Path, before: usize, after: usize, run: Option<&str>) -> Result<bool, String> {
    let t = Instant::now();
    // Always as a run of the game: `Campaign::load` carries the tables built into the binary and no
    // package name, which a loaded save has, so the static data would differ.
    let (mut c, mut g) = Campaign::load_run(
        package,
        &regions(),
        REGION,
        SEED,
        &run_setup(run.unwrap_or(STANDARD))?,
        &Progress::none(),
    )?;
    println!(
        "{}: {} units, {:.2} s, {}",
        c.run().name(),
        c.units(),
        t.elapsed().as_secs_f64(),
        g.compute.label()
    );
    let static_before = fixed(&c, &g);
    let origin = save::Origin::new(package, &regions(), REGION, SEED);
    let t = Instant::now();
    play(&mut c, &mut g, before, false);
    let accepted = give_orders(&mut c, &mut g);
    println!(
        "{before} seasons played in {:.1} s; {} works, {} research nodes, {} laws; \
         {accepted} orders in the open plan",
        t.elapsed().as_secs_f64(),
        c.projects().len(),
        g.knowledge.owned().len(),
        c.state().policies.len(),
    );
    let file = std::env::temp_dir().join(format!("save-check-{}.upsave", std::process::id()));
    let t = Instant::now();
    let packed = pack(&c, &g, &origin);
    let taken = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let bytes = packed.write(&file)?;
    println!(
        "saved before {} {}: {:.2} MB ({:.1} MB before compression), state taken in {taken:.3} s, \
         compressed and written in {:.3} s",
        packed.header.season,
        packed.header.year,
        bytes as f64 / 1e6,
        packed.state().len() as f64 / 1e6,
        t.elapsed().as_secs_f64()
    );
    let (mut expected, met) = play(&mut c, &mut g, after, true);
    expected.extend(fixed(&c, &g));
    dump(&c, &g, "uninterrupted.msgpack");
    let changed: Vec<_> = static_before
        .iter()
        .filter(|l| !expected.contains(l))
        .collect();
    let mut equal = changed.is_empty();
    for l in changed {
        println!("CHANGED WHILE PLAYING: {l}");
    }
    let output = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("resume")
        .arg(package)
        .arg(&file)
        .arg(after.to_string())
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&file);
    if !output.status.success() {
        return Err("the new process failed".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let resumed: Vec<&str> = text.lines().collect();
    if resumed.len() != expected.len() {
        println!("{} lines against {}", expected.len(), resumed.len());
        equal = false;
    }
    for (a, b) in expected.iter().zip(&resumed) {
        if a != b {
            println!("uninterrupted: {a}\nloaded:        {b}");
            equal = false;
        }
    }
    let mw: f64 = c.parks().iter().map(|p| p.mw).sum();
    println!("wind and solar parks at the end: {mw:.0} MW");
    if let Some(last) = expected.get(after.saturating_sub(1)) {
        println!("last season: {last}");
    }
    println!("simulated economy after the save: {met}");
    println!(
        "{after} seasons after the save: {}",
        if equal { "identical" } else { "DIFFERENT" }
    );
    Ok(equal)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|s| s.parse::<usize>().ok());
    let result = match args.first().map(String::as_str) {
        Some("compare") if args.len() >= 4 => compare(
            Path::new(&args[1]),
            number(2).unwrap_or(0),
            number(3).unwrap_or(1),
            args.get(4).map(String::as_str),
        ),
        Some("resume") if args.len() >= 4 => resume(
            Path::new(&args[1]),
            Path::new(&args[2]),
            number(3).unwrap_or(1),
        )
        .map(|()| true),
        _ => Err("usage: save_check compare <package> <before> <after> [run]".into()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(e) => {
            eprintln!("{e}");
            // Asked only after a failure: whether the package alone is rejected, or something later.
            let compares = args.len() >= 4 && args[0] == "compare";
            if compares && Package::load(Path::new(&args[1])).is_err() {
                ExitCode::from(PACKAGE_REJECTED)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
