//! Compares two `params.txt` files of the weather generator field by field and checks the
//! tolerance of the GPU fit (`upstream_gpu::compare`); streams the files, so it also works for
//! country-sized parameter files of several gigabytes.
//!
//! `cargo run --release -p upstream-gpu --example compare_params -- A/params.txt B/params.txt [--all]`
//!
//! Exit code 1 when a field exceeds its tolerance.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: compare_params A/params.txt B/params.txt [--all]");
        std::process::exit(2);
    }
    let open = |p: &str| std::fs::File::open(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let diffs = upstream_gpu::compare::compare_text(open(&args[0]), open(&args[1]))
        .unwrap_or_else(|e| panic!("{e}"));
    let (table, ok) = upstream_gpu::compare::report(&diffs, args.iter().any(|a| a == "--all"));
    print!("{table}");
    println!(
        "{}",
        if ok {
            "within the tolerance of the GPU fit"
        } else {
            "TOLERANCE EXCEEDED"
        }
    );
    if !ok {
        std::process::exit(1);
    }
}
