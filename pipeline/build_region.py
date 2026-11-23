"""Build a catchment from its configuration: download, convert, delineate, force, calibrate.

Orchestration only: every step calls an existing pipeline script (downloads and format
conversion) or the Rust command line (everything that changes simulation results).
Country-specific data sources are selected by name from the country's region.toml; a new
country adds its source functions here and a regions/<country>/ folder, the code of the
simulation stays unchanged.

Layout: shared raw data in data/raw/ (eHYD bundles, ERA5-Land node cache, geology),
catchment data in data/processed/<catchment name>/.

Usage: uv run --project pipeline python -I pipeline/build_region.py \\
         regions/<country>/catchments/<name>.toml [--steps gauges,terrain,...] [--force]
Steps (default all, in this order): gauges terrain lithology network population climate springs
waterbodies boundaries calibrate display (game package in data/export/<catchment>/)
(waterbodies and boundaries act only if the catchment TOML has [waterbodies] enabled = true or
[[boundary]] entries, see docs/modules/lakes.md and docs/modules/boundaries.md)
Existing outputs are kept unless --force is given.
"""

import argparse
import csv
import json
import pathlib
import re
import subprocess
import sys
import tomllib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
STEPS = ["gauges", "terrain", "lithology", "network", "population", "climate", "springs", "waterbodies", "boundaries", "calibrate", "display"]
CLI = ROOT / "target" / "release" / "upstream-cli"


def run(*cmd, capture=False) -> str:
    """Runs a command from the repository root and returns its standard output."""
    printable = " ".join(str(c) for c in cmd)
    print(f"$ {printable}", flush=True)
    result = subprocess.run([str(c) for c in cmd], cwd=ROOT, text=True, capture_output=True)
    if result.stdout:
        print(result.stdout, end="", flush=True)
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise SystemExit(f"step failed: {printable}")
    return result.stdout


def python(script: str, *args) -> str:
    return run("uv", "run", "-q", "--project", "pipeline", "python", "-I", f"pipeline/{script}", *args)


# --- eHYD (Austria) -----------------------------------------------------------------------

EHYD_URL = "https://ehyd.gv.at/services/AreaSelection/download?cat={cat}&reg=10"


def ehyd_bundle(cat: str) -> pathlib.Path:
    """Downloads and unpacks an eHYD bundle (owf surface water, qu springs, gw groundwater)."""
    target = ROOT / "data/raw/ehyd" / cat
    if not target.is_dir():
        archive = target.with_suffix(".zip")
        archive.parent.mkdir(parents=True, exist_ok=True)
        run("curl", "-sSL", "-m", "1800", "-o", archive, EHYD_URL.format(cat=cat))
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(target)
    return target


def ehyd_station(cat: str, hzb: int) -> dict:
    bundle = ehyd_bundle(cat)
    rows = csv.DictReader((bundle / f"messstellen_{cat}.csv").read_text(encoding="latin-1").splitlines(), delimiter=";")
    for row in rows:
        if row["hzbnr01"].strip() == str(hzb):
            return row
    raise SystemExit(f"eHYD station {hzb} not found in {cat}")


def ehyd_series_file(cat: str, folder: str, hzb: int) -> pathlib.Path:
    files = list((ehyd_bundle(cat) / folder).glob(f"*-{hzb}.csv"))
    if not files:
        raise SystemExit(f"no {folder} series for eHYD station {hzb}")
    return files[0]


def outlet_from_ehyd(hzb: int) -> tuple[float, float, int, float]:
    """(x, y, EPSG, published area km2) of an eHYD discharge gauge."""
    s = ehyd_station("owf", hzb)
    num = lambda v: float(v.replace(",", "."))
    return num(s["xrkko08"]), num(s["yhkko09"]), 31287, num(s["egarea05"])


# --- steps ---------------------------------------------------------------------------------


class Catchment:
    def __init__(self, config_path: pathlib.Path, force: bool):
        self.config = tomllib.loads(config_path.read_text())
        self.country = tomllib.loads((ROOT / "regions" / self.config["country"] / "region.toml").read_text())
        self.name = self.config["name"]
        self.dir = ROOT / "data/processed" / self.name
        self.force = force
        self.dir.mkdir(parents=True, exist_ok=True)
        self.state_file = self.dir / "build.json"
        self.state = json.loads(self.state_file.read_text()) if self.state_file.exists() else {}

    def save(self):
        self.state_file.write_text(json.dumps(self.state, indent=2))

    def missing(self, *paths) -> bool:
        return self.force or not all((self.dir / p).exists() for p in paths)

    def bbox(self) -> str:
        return ",".join(str(v) for v in self.config["bbox"])

    def gauges(self):
        if self.country["sources"]["gauges"] != "ehyd":
            raise SystemExit("only eHYD gauges are implemented")
        hzb = self.config["outlet"]["hzb"]
        x, y, epsg, area = outlet_from_ehyd(hzb)
        self.state["outlet"] = {"x": x, "y": y, "epsg": epsg, "area_km2": area, "hzb": hzb}
        if self.missing("discharge.csv"):
            python("ehyd_series.py", ehyd_series_file("owf", "Q-Tagesmittel", hzb), self.dir / "discharge.csv",
                   "--value-name", "q_m3s")
        self.save()

    def terrain(self):
        if self.country["sources"]["terrain"] != "bev-als":
            raise SystemExit("only the BEV terrain model is implemented")
        res = self.config["grid"]["resolution_m"]
        if self.missing("dem.tif"):
            python("dem_bev.py", self.dir / "dem.tif", "--bbox", self.bbox(), "--res", res)
        o = self.state["outlet"]
        out = python("export_grid.py", self.dir / "dem.tif", self.dir / "grid/dem", "--latitude",
                     "--point", f"{o['x']},{o['y']},{o['epsg']}")
        row, col = re.search(r"row (\d+) col (\d+)", out).groups()
        self.state["outlet"].update(row=int(row), col=int(col))
        self.save()

    def lithology(self):
        if self.country["sources"]["lithology"] != "geosphere-500k":
            raise SystemExit("only the GeoSphere 1:500,000 geology is implemented")
        gdb = ROOT / "data/raw/geosphere/geology500/commondata/gd500_austria.gdb"
        if not gdb.exists():
            raise SystemExit(f"missing {gdb}: download the map package (see rasterize_lithology.py)")
        if self.missing("grid/lithology.bin"):
            python("rasterize_lithology.py", gdb, self.dir / "grid/dem", self.dir / "grid/lithology")

    def network(self):
        o = self.state["outlet"]
        points = self.boundary_points()
        for f in self.config["grid"]["unit_blocks"]:
            if self.missing(f"units-{f}/units.csv"):
                extra = []
                if points:  # cut the catchment at the border points (boundary inflows)
                    spec = ";".join(f"{p['name']}:{p['row']},{p['col']},{p['area_km2']}" for p in points)
                    extra = ["--boundary", spec, "--boundary-out", self.dir / f"boundaries/units-{f}"]
                run(CLI, "network", self.dir / "grid/dem", "--row", o["row"], "--col", o["col"],
                    "--area-km2", o["area_km2"], "--factor", f, "--out", self.dir / f"units-{f}", *extra)

    # --- boundary inflows and water bodies (docs/modules/boundaries.md, lakes.md) -----------

    def grid_cell(self, x: float, y: float, epsg: int) -> tuple[int, int]:
        """Row and column of a point (given in `epsg`) on the terrain grid."""
        from pyproj import Transformer
        grid = json.loads((self.dir / "grid/dem.json").read_text())
        gx, gy = Transformer.from_crs(epsg, grid["crs"], always_xy=True).transform(x, y)
        x0, dx, _, y0, _, dy = grid["transform"]
        return int((gy - y0) / dy), int((gx - x0) / dx)

    def boundary_points(self) -> list[dict]:
        """Border points of the [[boundary]] entries: grid cell and upstream area."""
        points = []
        for b in self.config.get("boundary", []):
            if "point_hzb" in b:
                x, y, epsg, area = outlet_from_ehyd(b["point_hzb"])
            else:
                x, y, epsg, area = b["x"], b["y"], b["crs"], b["area_km2"]
            row, col = self.grid_cell(x, y, epsg)
            points.append({"name": b["name"], "row": row, "col": col, "area_km2": area})
        return points

    def waterbodies(self):
        """Candidates from the region's water body sources, snapped to the unit network."""
        wb = self.config.get("waterbodies", {})
        if not wb.get("enabled"):
            return
        out = self.dir / "waterbodies"
        defaults = [ROOT / "regions/common/waterbodies.toml"]
        region_defaults = ROOT / "regions" / self.config["country"] / "waterbodies.toml"
        if region_defaults.exists():
            defaults.append(region_defaults)
        defaults = ",".join(str(d) for d in defaults)
        sources = ",".join(self.country.get("waterbodies", {}).get("sources", ["hydrolakes", "gdw", "globathy"]))
        overrides = ROOT / "regions" / self.config["country"] / "reservoirs.csv"
        args = ["--grid", self.dir / "grid/dem", "--bbox", self.bbox(), "--raw", ROOT / "data/raw",
                "--defaults", defaults, "--sources", sources]
        if overrides.exists():
            args += ["--overrides", overrides]
        python("waterbodies_candidates.py", out / "candidates.csv", *args)
        units = self.dir / f"units-{self.config['calibration']['units']}"
        run(CLI, "waterbodies", self.dir / "grid/dem", "--units", units, "--candidates", out / "candidates.csv",
            "--defaults", defaults, "--out", out / "waterbodies.csv")
        if "level_gauge_hzb" in wb and self.country["sources"]["gauges"] == "ehyd":
            hzb = wb["level_gauge_hzb"]
            python("ehyd_series.py", ehyd_series_file("owf", "W-Tagesmittel", hzb), out / "level_cm.csv",
                   "--value-name", "level_cm")

    def boundaries(self):
        """Boundary table for the calibration units: reach, kind and the inflow series."""
        entries = self.config.get("boundary", [])
        if not entries:
            return
        k = self.config["calibration"]["units"]
        geometry = {r["name"]: r for r in csv.DictReader((self.dir / f"boundaries/units-{k}/geometry.csv").read_text().splitlines())}
        rows = []
        for b in entries:
            kind = b["kind"]
            if kind == "observed":
                if "point_hzb" not in b:
                    raise SystemExit(f"boundary {b['name']}: observed inflow needs point_hzb (gauge series)")
                target = self.dir / f"boundaries/{b['name']}.csv"
                python("ehyd_series.py", ehyd_series_file("owf", "Q-Tagesmittel", b["point_hzb"]), target,
                       "--value-name", "q_m3s")
                series = target.name
            elif kind == "neighbour":
                series = str(ROOT / "data/processed" / b["catchment"] / f"units-{b.get('units', 200)}/simulated.csv")
            elif kind == "scenario":
                series = str(b["constant_m3s"])
            else:
                raise SystemExit(f"boundary {b['name']}: unknown kind {kind}")
            rows.append([b["name"], kind, geometry[b["name"]]["reach"], b.get("neighbour", ""), series])
        with open(self.dir / "boundaries/boundaries.csv", "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["name", "kind", "reach", "neighbour", "series"])
            writer.writerows(rows)

    def population(self):
        """Population rasters per epoch, municipality raster and yearly totals (see population.rs)."""
        if self.country["sources"].get("population") != "ghsl-statistik-austria":
            raise SystemExit("only GHS-POP with Statistik Austria municipal totals is implemented")
        raw = ROOT / "data/raw/population"
        python("population_download.py", raw)
        if self.missing("population/population.json"):
            python("export_population.py", raw, self.dir / "grid/dem", self.dir / "population")

    def climate(self):
        c = self.config["climate"]
        if self.country["sources"]["gridded_climate"] != "spartacus":
            raise SystemExit("only SPARTACUS is implemented as gridded climate")
        y0, y1 = c["gridded_years"]
        raw = ROOT / "data/raw/spartacus" / self.name
        python("spartacus_download.py", raw, "--bbox", self.bbox(), "--years", f"{y0}-{y1}")
        if self.missing("spartacus-raw/spartacus.json"):
            python("export_spartacus.py", raw, self.dir / "grid/dem", self.dir / "spartacus-raw")
        finest = min(self.config["grid"]["unit_blocks"])
        labels = self.dir / f"units-{finest}/labels"
        cache = ROOT / "data/raw/era5land/nodes"
        python("era5land_points.py", labels, cache, "--dates", c["reanalysis_dates"])
        if self.missing("era5land-raw/era5land.json"):
            python("export_era5land.py", cache, labels, self.dir / "era5land-raw")
        o0, o1 = c["overlap_years"]
        for f in self.config["grid"]["unit_blocks"]:
            if self.missing(f"units-{f}/forcing/forcing.json"):
                run(CLI, "forcing", self.dir / f"units-{f}", "--gridded", self.dir / "spartacus-raw",
                    "--reanalysis", self.dir / "era5land-raw", "--out", self.dir / f"units-{f}/forcing",
                    "--overlap", f"{o0}-{o1}")

    def springs(self):
        rows = []
        for spring in self.config.get("springs", []):
            hzb = spring["hzb"]
            out = python("ehyd_series.py", ehyd_series_file("qu", "Quellschüttung-Tagesmittel", hzb),
                         self.dir / f"springs/{hzb}.csv", "--station-list",
                         ehyd_bundle("qu") / "messstellen_qu.csv", "--terrain", self.dir / "grid/dem")
            name = out.split(" HZB")[0].strip().splitlines()[-1]
            row, col = (int(v) for v in re.search(r"row (-?\d+) col (-?\d+)", out).groups())
            rows.append({"name": name, "row": row, "col": col, "csv": f"data/processed/{self.name}/springs/{hzb}.csv"})
        if rows:
            with open(self.dir / "springs/springs.csv", "w", newline="") as handle:
                writer = csv.DictWriter(handle, fieldnames=["name", "row", "col", "csv"])
                writer.writeheader()
                writer.writerows(rows)

    def calibrate(self):
        k = self.config["calibration"]
        units = self.dir / f"units-{k['units']}"
        (c0, c1), (v0, v1) = k["calibration_years"], k["validation_years"]
        args = [CLI, "basin", units, units / "forcing", self.dir / "discharge.csv", "0",
                "--latitude-raster", self.dir / "grid/dem_lat.bin", "--groundwater", "1",
                "--cal", f"{c0}-{c1}", "--val", f"{v0}-{v1}", "--calibrate", k["evaluations"],
                "--objective", k.get("objective", "kge")]
        if (self.dir / "grid/lithology.bin").exists():
            settings = self.country["lithology_settings"]
            args += ["--lithology", self.dir / "grid/lithology", "--karst-table", settings["karst_table"]]
            if "aquifer_table" in settings:
                args += ["--aquifer-table", settings["aquifer_table"]]
        if (self.dir / "springs/springs.csv").exists():
            args += ["--springs", self.dir / "springs/springs.csv"]
        if (self.dir / "waterbodies/waterbodies.csv").exists():
            args += ["--waterbodies", self.dir / "waterbodies/waterbodies.csv",
                     "--waterbody-series", self.dir / "waterbodies/series.csv"]
        if (self.dir / "boundaries/boundaries.csv").exists():
            args += ["--boundaries", self.dir / "boundaries/boundaries.csv"]
        run(*args)


    def display(self):
        """Game package: display terrain from the unit labels plus the simulation inputs."""
        units = self.config["calibration"]["units"]
        finest = min(self.config["grid"]["unit_blocks"])
        catchment = self.dir / "display" / "catchment"
        python("labels_to_catchment.py", self.dir / "dem.tif", self.dir / f"units-{finest}/labels",
               self.dir / f"units-{units}/units.csv", catchment)
        out = ROOT / "data/export" / self.name
        python("terrain_export.py", self.dir / "dem.tif", catchment, out)
        run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_package", "--",
            "--catchment", self.dir, "--karst-table", self.country["lithology_settings"]["karst_table"],
            "--units", units, "--out", out)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("--steps", default=",".join(STEPS))
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()
    steps = args.steps.split(",")
    unknown = set(steps) - set(STEPS)
    if unknown:
        raise SystemExit(f"unknown steps: {sorted(unknown)}")
    run("cargo", "build", "-q", "--release", "-p", "upstream-cli")
    catchment = Catchment(args.config, args.force)
    for step in STEPS:
        if step in steps:
            print(f"== {catchment.name}: {step}", flush=True)
            getattr(catchment, step)()


if __name__ == "__main__":
    main()
