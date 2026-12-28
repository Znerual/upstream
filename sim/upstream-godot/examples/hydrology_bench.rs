//! Times the seasons of a saved campaign, with checksums of the results: the measurement behind the speed figures of
//! `docs/testing.md`. A saved campaign loads in seconds and needs no flood record, so two versions of the library can be
//! compared on the same seasons.
//!
//! Usage:
//!   hydrology_bench save <package> <end year> <seasons> <file> [start year]
//!   hydrology_bench play <package> <file> <seasons> [rounds]
//!
//! `save` plays a passive campaign and saves it. `play` loads the file in every round, plays passively and prints per
//! round the wall time, the processor time of the main thread and of the whole process, and a checksum over the daily
//! outflow of every unit (game and natural reference) and the state of the campaign at the end. Then the least of the rounds.
use std::path::Path;
use std::time::Instant;

use sha2::{Digest, Sha256};
use upstream_game::modes::RunSetup;
use upstream_godot::{actions::Campaign, game::Game, load_progress::Progress, save};

const REGION: &str = "austria";
const SEED: u64 = 1;

/// Processor time of the main thread, s (Linux; 0 elsewhere).
fn thread_s() -> f64 {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok())
        .unwrap_or(0.0)
        / 1e9
}

/// Processor time of all threads of the process, ended ones included, s (Linux, in steps of 0.01 s; 0 elsewhere).
fn process_s() -> f64 {
    std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|t| {
            let rest = t.rsplit_once(')')?.1.to_string();
            let f: Vec<f64> = rest
                .split_whitespace()
                .skip(11)
                .take(2)
                .filter_map(|v| v.parse().ok())
                .collect();
            Some(f.iter().sum::<f64>())
        })
        .unwrap_or(0.0)
        / 100.0
}

fn state(c: &Campaign, g: &Game) -> Vec<u8> {
    save::pack(c, g, &save::Origin::default(), "bench", "Bench", "{}")
        .expect("a campaign between seasons saves")
        .state()
        .to_vec()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: hydrology_bench save|play <package> ... (see the head of the file)";
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or(usage);
    let count = |i: usize| arg(i).and_then(|v| v.parse::<usize>().map_err(|_| usage));
    let regions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../regions");
    let package = Path::new(arg(1)?);
    match arg(0)? {
        "save" => {
            let file = Path::new(arg(4)?);
            let setup = RunSetup {
                start_year: args.get(5).and_then(|v| v.parse().ok()),
                end_year: arg(2)?.parse().map_err(|_| usage)?,
                ..RunSetup::default()
            };
            let progress = Progress::none();
            let (mut c, mut g) =
                Campaign::load_run(package, &regions, REGION, SEED, &setup, &progress)?;
            for _ in 0..count(3)? {
                c.advance(&mut g)?;
            }
            let origin = save::Origin::new(package, &regions, REGION, SEED);
            let bytes = save::pack(&c, &g, &origin, "bench", "Bench", "{}")?.write(file)?;
            println!("saved, {bytes} bytes");
        }
        "play" => {
            let (file, seasons) = (Path::new(arg(2)?), count(3)?);
            let rounds = count(4).unwrap_or(1);
            let mut least = [f64::INFINITY; 3];
            for round in 0..rounds {
                let (_, mut c, mut g, _) = save::load(file, package, &regions, &Progress::none())?;
                let mut sum = Sha256::new();
                let mut took = [0.0; 3];
                for _ in 0..seasons {
                    let (wall, thread, process) = (Instant::now(), thread_s(), process_s());
                    let out = c.advance(&mut g)?;
                    let part = [
                        wall.elapsed().as_secs_f64(),
                        thread_s() - thread,
                        process_s() - process,
                    ];
                    for (t, p) in took.iter_mut().zip(part) {
                        *t += p;
                    }
                    let r = &out.report;
                    let days = r.daily_unit_outflow_m3s.iter();
                    for q in days.chain(&r.daily_natural_outflow_m3s).flatten() {
                        sum.update(q.to_bits().to_le_bytes());
                    }
                }
                sum.update(state(&c, &g));
                let hash: String = sum
                    .finalize()
                    .iter()
                    .take(8)
                    .map(|b| format!("{b:02x}"))
                    .collect();
                println!(
                    "round {round}: wall {:.3} s, main thread {:.3} s, process {:.2} s, checksum {hash}",
                    took[0], took[1], took[2]
                );
                for (l, t) in least.iter_mut().zip(took) {
                    *l = l.min(t);
                }
            }
            println!(
                "least of {rounds}: wall {:.3} s, main thread {:.3} s, process {:.2} s for {seasons} seasons",
                least[0], least[1], least[2]
            );
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}
