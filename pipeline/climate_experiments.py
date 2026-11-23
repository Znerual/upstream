"""Climate experiments of a catchment: the historical record under +1, +2, +3 K and a scenario year.

Orchestration only. For each experiment `upstream-cli climate perturb` writes a perturbed forcing package
(`data/processed/<catchment>/climate/experiments/forcing-<name>/`), `upstream-cli basin` simulates it with
the calibrated parameters of the catchment (water balance terms in `water.csv`), and
`climate_experiment_report.py` tabulates the changes. Nothing existing is overwritten: the
experiment folder is new and holds symlinks to the unit network of the calibrated resolution.

Usage: uv run --project pipeline python -I pipeline/climate_experiments.py regions/<country>/catchments/<name>.toml
         [--game-year 2050 --scenario FILE] [--patterns FILE] [--params FILE]
"""

import argparse
import pathlib
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLI = ROOT / "target" / "release" / "upstream-cli"


def run(*cmd, log: pathlib.Path | None = None) -> None:
    print("$", " ".join(str(c) for c in cmd), flush=True)
    result = subprocess.run([str(c) for c in cmd], cwd=ROOT, text=True, capture_output=True)
    if log:
        log.write_text(result.stdout + result.stderr)
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise SystemExit("step failed")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("--delta-k", nargs="*", type=float, default=[1.0, 2.0, 3.0])
    parser.add_argument("--game-year", type=int, default=2050)
    parser.add_argument("--scenario", type=pathlib.Path, help="emission scenario table (CSV, see world_emissions.rs)")
    parser.add_argument("--patterns", type=pathlib.Path)
    parser.add_argument("--params", type=pathlib.Path)
    args = parser.parse_args()
    config = tomllib.loads(args.config.read_text())
    country = tomllib.loads((ROOT / "regions" / config["country"] / "region.toml").read_text())
    base = ROOT / "data/processed" / config["name"]
    units = base / f"units-{config['calibration']['units']}"
    patterns = args.patterns or base / "climate/patterns.csv"
    params = args.params or units / "mam7/params.txt"
    if not params.exists():
        params = units / "params-basin-karst.txt"
    experiments = base / "climate/experiments"
    network = experiments / units.name
    network.mkdir(parents=True, exist_ok=True)
    for name in ["labels.bin", "labels.json", "links.csv", "units.csv"]:
        link = network / name
        if not link.exists():
            link.symlink_to((units / name).resolve())
    cal, val = config["calibration"]["calibration_years"], config["calibration"]["validation_years"]
    settings = country["lithology_settings"]
    jobs = [("baseline", None)] + [(f"plus{k:g}K", ["--delta-k", f"{k:g}"]) for k in args.delta_k]
    if args.scenario:
        jobs.append((f"game{args.game_year}", ["--game-year", str(args.game_year), "--obs",
                                              "regions/common/gmt_observed.csv", "--scenario", args.scenario]))
    for name, perturb in jobs:
        folder = experiments / name
        folder.mkdir(exist_ok=True)
        forcing = units / "forcing"
        if perturb:
            forcing = experiments / f"forcing-{name}"
            if not forcing.exists():
                run(CLI, "climate", "perturb", "--forcing", units / "forcing", "--out", forcing,
                    "--pattern", patterns, *perturb)
        cmd = [CLI, "basin", network, forcing, base / "discharge.csv", "0", "--latitude-raster",
               base / "grid/dem_lat.bin", "--groundwater", "1", "--cal", f"{cal[0]}-{cal[1]}",
               "--val", f"{val[0]}-{val[1]}", "--params", params, "--water-series", folder / "water.csv",
               "--lithology", base / "grid/lithology", "--karst-table", ROOT / settings["karst_table"]]
        if "aquifer_table" in settings:
            cmd += ["--aquifer-table", ROOT / settings["aquifer_table"]]
        run(*cmd, log=folder / "basin.log")
        (folder / "simulated.csv").write_bytes((network / "simulated.csv").read_bytes())
    names = [n for n, _ in jobs]
    run("uv", "run", "-q", "--project", "pipeline", "python", "-I", "pipeline/climate_experiment_report.py",
        experiments, *names)


if __name__ == "__main__":
    main()
