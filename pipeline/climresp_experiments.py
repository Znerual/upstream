"""Climate response experiments of a catchment: attribution of the runoff response to its drivers.

Orchestration only (the physics is in `upstream-cli climate perturb`, `upstream-cli basin` and
`upstream_sim::pet`). Runs the calibrated basin model on the historical record changed by one driver
at a time (temperature, precipitation, humidity, radiation, wind, CO2) and tabulates the changes against the
baseline. Everything goes to the new folder `data/processed/<catchment>/climresp/<set>/`: perturbed forcing
packages, `water.csv` and `simulated.csv` per experiment, `report.md`. Existing files are never overwritten
(a finished experiment is skipped; delete its folder to rerun it).

Usage: uv run --project pipeline python -I pipeline/climresp_experiments.py regions/<country>/catchments/<name>.toml
         --set decomposition|table [--patterns FILE] [--params FILE] [--landcover]
"""

import argparse
import pathlib
import subprocess
import sys
import tomllib

import pandas as pd

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLI = ROOT / "target" / "release" / "upstream-cli"
CO2_OBSERVED = ROOT / "regions/common/co2_observed.csv"
SCENARIO = ROOT / "sim/upstream-sim/tests/data/rcmip_v5_1_0_world_1750_2100.csv"
GMT = ROOT / "regions/common/gmt_observed.csv"
SEASONS = {"DJF": [12, 1, 2], "MAM": [3, 4, 5], "JJA": [6, 7, 8], "SON": [9, 10, 11]}
# CO2 held with the warming (SSP2-4.5 of the RCMIP extract: 2050 507 ppm; global temperature of the record's
# mean 0.7 K above 1850-1900 plus K reaches 1.7 K around 2047 (about 500 ppm), 2.7 K in 2100 (603 ppm);
# 3 K by the logarithmic CO2 forcing relation, rounded).
CO2_FOR_K = {0: None, 1: 500.0, 2: 600.0, 3: 700.0}


def run(*cmd, log: pathlib.Path | None = None) -> str:
    print("$", " ".join(str(c) for c in cmd), flush=True)
    result = subprocess.run([str(c) for c in cmd], cwd=ROOT, text=True, capture_output=True, check=False)
    if log:
        log.write_text(result.stdout + result.stderr)
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise SystemExit("step failed")
    return result.stdout


def experiments(which: str) -> list[dict]:
    """Experiments: name, warming (K, or game year), perturb options, CO2 (None, ppm, 'observed')."""
    base = {"k": 0.0, "perturb": [], "co2": None}
    out = [dict(base, name="baseline"), dict(base, name="baseline_co2obs", co2="observed")]

    def at(name, k, perturb=(), co2=None, **extra):
        out.append(dict(name=name, k=k, perturb=list(perturb), co2=co2, **extra))

    if which == "decomposition":
        k = 2.0
        at("all", k)
        at("all_legacy", k, legacy_undercatch=True, legacy_closure=True)
        at("all_closure_only", k, legacy_undercatch=True)
        at("temp_crh", k, ["--components", "temperature,humidity", "--humidity", "constant"])
        at("temp_fixed_ea", k, ["--components", "temperature", "--humidity", "fixed"])
        at("temp_rh_pattern", k, ["--components", "temperature,humidity"])
        at("precip_only", k, ["--components", "precipitation", "--humidity", "constant"])
        at("precip_flat_only", k, ["--components", "precipitation", "--humidity", "constant", "--flat-precipitation", "1"])
        at("all_no_precip", k, ["--components", "temperature,humidity"])
        at("all_flat_precip", k, ["--flat-precipitation", "1"])
        at("all_no_radiation_wind", k, ["--components", "temperature,precipitation,humidity"])
        at("radiation_wind_only", k, ["--components", "radiation,wind", "--humidity", "constant"])
        at("all_solar_plus1", k, ["--solar-per-k", "0.01"])
        at("all_solar_minus1", k, ["--solar-per-k", "-0.01"])
        at("all_wind_minus1", k, ["--wind-per-k", "-0.01"])
        at("co2_only_600", 0.0, [], co2=600.0)
        at("all_co2_600", k, [], co2=600.0)
        at("temp_crh_co2_600", k, ["--components", "temperature,humidity", "--humidity", "constant"], co2=600.0)
        at("all_flat_precip_co2_600", k, ["--flat-precipitation", "1"], co2=600.0)
    elif which == "table":
        for k in (1.0, 2.0, 3.0):
            at(f"plus{k:g}K", k)
            at(f"plus{k:g}K_co2", k, [], co2=CO2_FOR_K[int(k)])
        at("game2050_co2", None, [], co2=506.9, game_year=2050)
    else:
        raise SystemExit(f"unknown set {which}")
    return out


def summarise(folder: pathlib.Path, first: int, last: int) -> dict:
    q = pd.read_csv(folder / "simulated.csv", parse_dates=["date"], index_col="date")["q_sim_m3s"]
    w = pd.read_csv(folder / "water.csv", parse_dates=["date"], index_col="date")
    q, w = q[(q.index.year >= first) & (q.index.year <= last)], w[(w.index.year >= first) & (w.index.year <= last)]
    years = last - first + 1
    out = {"Q mean (m3/s)": q.mean()}
    for name, months in SEASONS.items():
        out[f"Q {name}"] = q[q.index.month.isin(months)].mean()
    seven = q.rolling(7).mean()
    out["MAM7 (m3/s)"] = seven.groupby(seven.index.year).min().mean()
    winter = seven[seven.index.month.isin([12, 1, 2, 3])]
    out["winter 7-day minimum (m3/s)"] = winter.groupby(winter.index.year).min().mean()
    summer = seven[seven.index.month.isin([7, 8, 9, 10, 11])]
    out["Jul-Nov 7-day minimum (m3/s)"] = summer.groupby(summer.index.year).min().mean()
    out["Q95 low flow (m3/s)"] = q.quantile(0.05)
    out["annual max daily Q (m3/s)"] = q.groupby(q.index.year).max().mean()
    out["snow store, annual max (mm)"] = w["snow"].groupby(w.index.year).max().mean()
    out["precipitation (mm/yr)"] = (w["rain"].sum() + w["snowfall"].sum()) / years
    out["evapotranspiration (mm/yr)"] = w["et"].sum() / years
    out["runoff (mm/yr)"] = w["runoff"].sum() / years
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("--set", default="decomposition")
    parser.add_argument("--patterns", type=pathlib.Path)
    parser.add_argument("--params", type=pathlib.Path)
    parser.add_argument("--precipitation-source", choices=["cmip6", "euro-cordex"], default="cmip6",
                        help="euro-cordex: patterns-monthly-cordex.csv (regional-model precipitation, "
                             "`upstream-cli climate patterns-regional`); the label defaults to `cordex`")
    parser.add_argument("--label", default="", help="suffix of the output folder (for example a pattern variant)")
    parser.add_argument("--landcover", action="store_true", help="run with the land-cover layer (its own CO2 factor)")
    parser.add_argument("--years", default="1951-2023")
    args = parser.parse_args()
    config = tomllib.loads(args.config.read_text())
    country = tomllib.loads((ROOT / "regions" / config["country"] / "region.toml").read_text())
    base = ROOT / "data/processed" / config["name"]
    units = base / f"units-{config['calibration']['units']}"
    if args.precipitation_source == "euro-cordex" and not args.patterns:
        args.patterns = base / "climate/patterns-monthly-cordex.csv"
        args.label = args.label or "cordex"
    patterns = args.patterns or base / "climate/patterns-monthly.csv"
    if not patterns.exists() and not args.patterns:
        patterns = base / "climate/patterns.csv"
    params = args.params or units / "mam7/params.txt"
    root = base / "climresp" / (args.set + (f"-{args.label}" if args.label else ""))
    network = root / units.name
    network.mkdir(parents=True, exist_ok=True)
    for name in ["labels.bin", "labels.json", "links.csv", "units.csv"]:
        link = network / name
        if not link.exists():
            link.symlink_to((units / name).resolve())
    cal, val = config["calibration"]["calibration_years"], config["calibration"]["validation_years"]
    settings = country["lithology_settings"]
    names = []
    for exp in experiments(args.set):
        name = exp["name"]
        names.append(name)
        folder = root / name
        if (folder / "simulated.csv").exists():
            continue
        folder.mkdir(exist_ok=True)
        forcing = units / "forcing"
        if exp["k"] or exp.get("game_year"):
            forcing = root / f"forcing-{name}"
            if not forcing.exists():
                warming = ["--delta-k", f"{exp['k']:g}"] if not exp.get("game_year") else [
                    "--game-year", str(exp["game_year"]), "--obs", GMT, "--scenario", SCENARIO]
                extra = [] if exp.get("legacy_undercatch") else ["--params", params]
                if exp.get("legacy_closure"):
                    extra += ["--closure", "model"]
                run(CLI, "climate", "perturb", "--forcing", units / "forcing", "--out", forcing,
                    "--pattern", patterns, *warming, *exp["perturb"], *extra)
        cmd = [CLI, "basin", network, forcing, base / "discharge.csv", "0", "--latitude-raster",
               base / "grid/dem_lat.bin", "--groundwater", "1", "--cal", f"{cal[0]}-{cal[1]}",
               "--val", f"{val[0]}-{val[1]}", "--params", params, "--water-series", folder / "water.csv",
               "--lithology", base / "grid/lithology", "--karst-table", ROOT / settings["karst_table"]]
        if "aquifer_table" in settings:
            cmd += ["--aquifer-table", ROOT / settings["aquifer_table"]]
        co2 = exp["co2"]
        flag = "--co2" if args.landcover else "--pet-co2"
        if args.landcover:
            cmd += ["--landcover-shares", base / f"landcover/units-{config['calibration']['units']}/shares.csv",
                    "--landcover-out", folder / "lc"]
        if co2 == "observed":
            cmd += [flag, CO2_OBSERVED]
        elif co2:
            cmd += [flag + "-ppm", f"{co2:g}"]
        run(*cmd, log=folder / "basin.log")
        sim = network / ("simulated-landcover.csv" if args.landcover else "simulated.csv")
        if args.landcover:
            sim = folder / "lc" / "simulated-landcover.csv"
        (folder / "simulated.csv").write_bytes(sim.read_bytes())
    first, last = (int(v) for v in args.years.split("-"))
    table = pd.DataFrame({n: summarise(root / n, first, last) for n in names})
    table.to_csv(root / "summary.csv")
    lines = [f"Values over {first}-{last}; changes against `baseline` (experiments with CO2 against `baseline_co2obs`).", "",
             "| quantity | " + " | ".join(names) + " |", "|---|" + "---|" * len(names)]
    for key, row in table.iterrows():
        cells = []
        for n in names:
            ref = "baseline_co2obs" if "co2" in n and n != "baseline_co2obs" else "baseline"
            rel = 100 * (row[n] / row[ref] - 1) if row[ref] else float("nan")
            cells.append(f"{row[n]:.2f}" if n in ("baseline", "baseline_co2obs") else f"{row[n]:.2f} ({rel:+.1f} %)")
        lines.append(f"| {key} | " + " | ".join(cells) + " |")
    (root / "report.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
