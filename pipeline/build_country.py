"""Build the country model of a region (docs/modules/country.md): terrain, domain and units, forcing, boundary
inflows, regionalised parameters, validation against the gauges.

Orchestration only, as build_region.py for catchments: downloads and format conversion in Python, everything
that changes simulation results in the Rust command line (`upstream-cli country ...`, `upstream-cli forcing`).

Usage: uv run --project pipeline python -I pipeline/build_country.py regions/<country>/country.toml
       [--steps terrain,network,...] [--force]
Steps (default all, in this order): terrain (Copernicus GLO-90 mosaic, grid, country mask, lithology), network (cut
points, domain, units), glaciers (outlines of the start inventory rasterised, band tables per unit), gauges (eHYD discharge of the validation gauges), climate (SPARTACUS national files per year,
ERA5-Land lattice nodes, forcing package), boundaries (boundary table of the cuts), regionalise (donor of every unit; parameter zones take their units), zones (calibration of the parameter zones in the
country model; rerun regionalise and validate after it), validate (the country model against the gauges, KGE per gauge in validation/validation.csv), population (population rasters
on the grid and the demand tables per unit of the package years), wetlands (present extent and restoration potential
per unit, as for a catchment), climate_patterns (the pattern scaling of the climate layer from `[climate] patterns_from`:
a stand-in until national patterns are fitted), weather (the weather generator trained on the country forcing), display (the game
package in data/export/<name>/: 1 km display terrain, units with their parameter zones, forcing, boundary inflows).
Outputs in data/processed/<name>/.
"""

import argparse
import csv
import json
import pathlib
import sys
import tomllib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build_region as br  # noqa: E402  (shared helpers: run, python, eHYD access)

ROOT = br.ROOT
CLI = br.CLI
GKD_RAW = ROOT / "data/raw/gkd-bayern"
STEPS = ["terrain", "network", "glaciers", "gauges", "climate", "boundaries", "regionalise", "zones", "validate", "population",
         "wetlands", "climate_patterns", "weather", "display"]


class Country:
    def __init__(self, config_path: pathlib.Path, force: bool):
        self.config = tomllib.loads(config_path.read_text())
        self.region = tomllib.loads((ROOT / "regions" / self.config["country"] / "region.toml").read_text())
        self.name = self.config["name"]
        self.dir = ROOT / "data/processed" / self.name
        self.dir.mkdir(parents=True, exist_ok=True)
        self.force = force

    def missing(self, *paths) -> bool:
        return self.force or not all((self.dir / p).exists() for p in paths)

    def bbox(self) -> str:
        return ",".join(str(v) for v in self.config["bbox"])

    def units(self) -> pathlib.Path:
        return self.dir / f"units-{self.config['grid']['unit_blocks']}"

    # --- terrain ---------------------------------------------------------------------------

    def terrain(self):
        g = self.config["grid"]
        if g["source"] != "copernicus-glo90":
            raise SystemExit("only the Copernicus GLO-90 terrain is implemented for country models")
        if self.missing("dem.tif"):
            br.python("dem_copernicus.py", self.dir / "dem.tif", ROOT / "data/raw/copernicus-dem/glo90",
                      "--bbox", self.bbox(), "--res", g["resolution_m"])
        if self.missing("grid/dem.bin"):
            br.python("export_grid.py", self.dir / "dem.tif", self.dir / "grid/dem", "--latitude")
        if self.missing("grid/country.bin"):
            br.python("country_mask.py", ROOT / "data/raw/naturalearth", self.dir / "grid/dem",
                      self.dir / "grid/country", "--iso3", self.config["iso3"])
        if self.region["sources"]["lithology"] != "geosphere-500k":
            raise SystemExit("only the GeoSphere 1:500,000 geology is implemented")
        if self.missing("grid/lithology.bin"):
            br.python("rasterize_lithology.py", ROOT / "data/raw/geosphere/geology500/commondata/gd500_austria.gdb",
                      self.dir / "grid/dem", self.dir / "grid/lithology")

    # --- domain and units ------------------------------------------------------------------

    def cut_points(self) -> list[dict]:
        """Grid cell, snapping rule and target area of every cut point."""
        from pyproj import Transformer
        grid = json.loads((self.dir / "grid/dem.json").read_text())
        x0, dx, _, y0, _, dy = grid["transform"]
        points = []
        for c in self.config.get("cut", []):
            if "hzb" in c:
                x, y, epsg, area = br.outlet_from_ehyd(c["hzb"])
            elif "gkd" in c:
                meta = self.gkd_station(c["gkd"])
                x, y, epsg, area = meta["x"], meta["y"], meta["epsg"], None
            else:
                x, y, epsg, area = c["lon"], c["lat"], 4326, None
            gx, gy = Transformer.from_crs(epsg, grid["crs"], always_xy=True).transform(x, y)
            row, col = int((gy - y0) / dy), int((gx - x0) / dx)
            if c["snap"] == "area":
                target = c.get("area_km2", area)
            else:
                target = c["min_km2"]
            if target is None:
                raise SystemExit(f"cut {c['name']}: no area to snap to")
            points.append({"name": c["name"], "row": row, "col": col, "snap": c["snap"], "target_km2": target,
                           "radius": c.get("radius", 5)})
        return points

    def network(self):
        out = self.units()
        if not self.missing(f"{out.name}/units.csv"):
            return
        cuts = self.dir / "cuts-request.csv"
        with open(cuts, "w", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=["name", "row", "col", "snap", "target_km2", "radius"])
            writer.writeheader()
            writer.writerows(self.cut_points())
        br.run(CLI, "country", "network", self.dir / "grid/dem", "--country", self.dir / "grid/country",
               "--cuts", cuts, "--factor", self.config["grid"]["unit_blocks"], "--out", out)
        self.owners()

    def owners(self):
        """owners.csv of the units folder: `unit,owner,neighbour` with the country holding most of the unit's cells
        (`owner`, ISO 3166 alpha-3 of the country mask) and, for foreign units, the neighbour id of the society
        module (`[owners]` of the region table), empty for the player's own units. The game package copies it:
        foreign units are simulated, not governed (docs/modules/country.md, 1.5)."""
        mapping = self.config.get("owners", {})
        rows = list(csv.DictReader((self.units() / "country.csv").read_text().splitlines()))
        unknown = sorted({r["owner"] for r in rows if r["owner"] not in mapping and r["owner"] != self.config["iso3"]})
        if unknown:
            raise SystemExit(f"[owners] in the region table lacks a neighbour id for {unknown}")
        with open(self.units() / "owners.csv", "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["unit", "owner", "neighbour"])
            for r in rows:
                own = r["owner"] == self.config["iso3"]
                writer.writerow([r["unit"], r["owner"], "" if own else mapping[r["owner"]]])

    def glacier_bands(self) -> pathlib.Path | None:
        g = self.config.get("glaciers")
        if not g:
            return None
        return self.dir / f"glaciers/inventory-{g['start_inventory']}/{self.units().name}/glacier-bands.csv"

    def glaciers(self):
        """Glacier band tables of the start inventory (docs/modules/snow-glacier.md, "Start geometry")."""
        g = self.config.get("glaciers")
        if not g:
            return
        settings = self.region["glaciers"]
        inv = next(i for i in settings["inventories"] if i["year"] == g["start_inventory"])
        if self.region["sources"].get("glacier_inventories") != "austrian-gi":
            raise SystemExit("only the Austrian glacier inventories are implemented as start geometry")
        raw = ROOT / "data/raw/austrian-glacier-inventory"
        br.python("glacier_inventory_download.py", raw)
        files = sorted((raw / inv["name"]).rglob("*.shp"))
        grid = self.dir / f"glaciers/inventory-{inv['year']}/glacier-grid"
        if self.missing(f"glaciers/inventory-{inv['year']}/glacier-grid.bin"):
            br.python("rasterize_glaciers.py", files[0], self.dir / "grid/dem", grid, "--id-column", "nr",
                      "--area-column", "", "--source", f"Austrian Glacier Inventory {inv['year']}, CC BY 3.0",
                      *[a for f in files[1:] for a in ("--more", f)])
        bands = self.glacier_bands()
        if self.force or not bands.exists():
            br.run(CLI, "glaciers", self.units(), "--dem", self.dir / "grid/dem", "--glacier-grid", grid,
                   "--band-m", settings.get("band_m", 50), "--out", bands.parent)
        (bands.parent / "glaciers.json").write_text(json.dumps({
            "source": inv["name"], "year": inv["year"],
            "hydrological_year_start": settings.get("hydrological_year_start", "10-01")}, indent=1))

    def grid_cell(self, x: float, y: float, epsg: int) -> tuple[int, int]:
        from pyproj import Transformer
        grid = json.loads((self.dir / "grid/dem.json").read_text())
        gx, gy = Transformer.from_crs(epsg, grid["crs"], always_xy=True).transform(x, y)
        x0, dx, _, y0, _, dy = grid["transform"]
        return int((gy - y0) / dy), int((gx - x0) / dx)

    def gauge_series(self, gauge: int | str) -> pathlib.Path:
        """Daily discharge of a gauge as date,q_m3s CSV (shared by the cuts and the validation): an eHYD number, or
        "gkd:<id>" for a gauge of the Bavarian GKD (pipeline/gkd_download.py)."""
        if isinstance(gauge, str) and gauge.startswith("gkd:"):
            station = gauge.split(":", 1)[1]
            self.gkd_station(station)
            return GKD_RAW / f"{station}.csv"
        target = self.dir / f"gauges/{gauge}.csv"
        if not target.exists():
            br.python("ehyd_series.py", br.ehyd_series_file("owf", "Q-Tagesmittel", int(gauge)), target,
                      "--value-name", "q_m3s")
        return target

    def gkd_station(self, station: int | str) -> dict:
        """Header of a GKD gauge record (name, river, x, y, epsg), downloaded on first use."""
        meta = GKD_RAW / f"{station}.json"
        if not meta.exists():
            br.python("gkd_download.py", GKD_RAW, "--stations", station)
        return json.loads(meta.read_text())

    def gauges(self):
        """Validation gauges: every eHYD discharge gauge with a daily series and at least `min_area_km2`."""
        if self.region["sources"]["gauges"] != "ehyd":
            raise SystemExit("only eHYD gauges are implemented")
        min_area = self.config.get("validation", {}).get("min_area_km2", 100)
        bundle = br.ehyd_bundle("owf")
        have = {p.stem.rsplit("-", 1)[1] for p in (bundle / "Q-Tagesmittel").glob("*.csv")}
        rows = csv.DictReader((bundle / "messstellen_owf.csv").read_text(encoding="latin-1").splitlines(), delimiter=";")
        num = lambda v: float(v.replace(",", ".")) if v.strip() else float("nan")
        selected = []
        for r in rows:
            hzb = r["hzbnr01"].strip()
            area = num(r["egarea05"])
            if hzb not in have or not area >= min_area:
                continue
            row, col = self.grid_cell(num(r["xrkko08"]), num(r["yhkko09"]), 31287)
            series = self.gauge_series(int(hzb))
            # The Rust CSV reader takes no quoting: no commas in names.
            clean = lambda v: v.strip().replace(",", " ")
            selected.append({"hzb": hzb, "name": clean(r["mstnam02"]), "river": clean(r["gew03"]), "row": row,
                             "col": col, "area_km2": area, "series": br.repo_path(series)})
        # Gauges of other services (the foreign rivers of the domain), listed with their area in the region table.
        for g in self.config.get("validation", {}).get("gauge", []):
            meta = self.gkd_station(g["gkd"])
            row, col = self.grid_cell(meta["x"], meta["y"], meta["epsg"])
            selected.append({"hzb": f"gkd:{g['gkd']}", "name": meta["name"].replace(",", " "),
                             "river": meta["river"].replace(",", " "), "row": row, "col": col,
                             "area_km2": g["area_km2"], "series": br.repo_path(self.gauge_series(f"gkd:{g['gkd']}"))})
        with open(self.dir / "gauges.csv", "w", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=list(selected[0]))
            writer.writeheader()
            writer.writerows(selected)
        print(f"{len(selected)} gauges of at least {min_area} km2")

    def climate(self):
        c = self.config["climate"]
        if self.region["sources"]["gridded_climate"] != "spartacus":
            raise SystemExit("only SPARTACUS is implemented as gridded climate")
        y0, y1 = c["gridded_years"]
        raw = ROOT / "data/raw/spartacus" / f"{self.region['name']}-full"
        br.python("spartacus_download.py", raw, "--full", "--years", f"{y0}-{y1}")
        # spartacus.json is written last, with the cell index of this terrain grid (the year files do not depend on it).
        if self.missing("spartacus-raw/spartacus.json"):
            br.python("export_spartacus.py", raw, self.dir / "grid/dem", self.dir / "spartacus-raw", "--national")
        lattice = ",".join(str(v) for v in c["reanalysis_lattice"])
        labels = self.units() / "labels"
        cache = ROOT / c.get("reanalysis_cache", "data/raw/era5land/nodes")
        br.python("era5land_points.py", labels, cache, "--dates", c["reanalysis_dates"], "--lattice", lattice,
                  "--workers", 12)
        if self.missing("era5land-raw/era5land.json"):
            br.python("export_era5land.py", cache, labels, self.dir / "era5land-raw", "--lattice", lattice)
        o0, o1 = c["overlap_years"]
        coverage = c.get("min_gridded_coverage", 0.5)
        forcing = self.units() / "forcing"
        if self.missing(f"{self.units().name}/forcing/forcing.json"):
            br.run(CLI, "forcing", self.units(), "--gridded", self.dir / "spartacus-raw", "--reanalysis",
                   self.dir / "era5land-raw", "--out", forcing, "--overlap", f"{o0}-{o1}", "--min-coverage", coverage,
                   "--reanalysis-below", coverage)

    def boundaries(self):
        """Boundary table of the cuts: the unit receiving each cut's water and its gauge series (the primary gauge pair,
        then the `[[cut.fallback]]` pairs in order, one request row each)."""
        reach = {r["name"]: r["reach"] for r in csv.DictReader((self.units() / "cuts.csv").read_text().splitlines())}
        rows = []
        for c in self.config.get("cut", []):
            if c.get("series") == "none":
                continue
            files = lambda spec, key: ";".join(br.repo_path(self.gauge_series(g)) for g in spec.get(key, []))
            for level in [c] + c.get("fallback", []):
                rows.append({"name": c["name"], "reach": reach[c["name"]], "neighbour": c.get("neighbour", ""),
                             "plus": files(level, "plus"), "minus": files(level, "minus"),
                             "scale": str(level.get("scale", "")) if level is not c else ""})
        request = self.dir / "boundaries-request.csv"
        with open(request, "w", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=["name", "reach", "neighbour", "plus", "minus", "scale"])
            writer.writeheader()
            writer.writerows(rows)
        # The series (gauge differences, fallbacks) are combined in Rust into the standard boundary table.
        br.run(CLI, "country", "boundaries", "--cuts", request, "--dates", self.units() / "forcing/dates.txt",
               "--out", self.dir / "boundaries")

    def donors(self) -> pathlib.Path:
        """donors.csv for the Rust steps: gauge cell, published area and parameter file of every donor, and the
        parameter zones (`kind = zone`: owners, the point their units drain to, elevation bounds)."""
        rows = []
        for d in self.config["donor"]:
            x, y, epsg, area = br.outlet_from_ehyd(d["hzb"])
            row, col = self.grid_cell(x, y, epsg)
            rows.append({"name": d["name"], "row": row, "col": col, "area_km2": area, "minus": d.get("minus", ""),
                         "params": d["params"], "pet": d.get("pet", "pm"), "kind": "donor"})
        for z in self.config.get("zone", []):
            point = {"row": "", "col": "", "area_km2": ""}
            up = z.get("upstream_of")
            if up:
                if "hzb" in up:
                    x, y, epsg, area = br.outlet_from_ehyd(up["hzb"])
                else:
                    meta = self.gkd_station(up["gkd"])
                    x, y, epsg, area = meta["x"], meta["y"], meta["epsg"], None
                row, col = self.grid_cell(x, y, epsg)
                point = {"row": row, "col": col, "area_km2": up.get("area_km2", area)}
            rows.append({"name": z["name"], **point, "minus": "", "params": z["params"], "pet": z.get("pet", "pm"),
                         "kind": "zone", "owners": ";".join(z.get("owners", [])),
                         "min_elevation_m": z.get("min_elevation_m", ""), "max_elevation_m": z.get("max_elevation_m", "")})
        path = self.dir / "donors.csv"
        with open(path, "w", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=["name", "row", "col", "area_km2", "minus", "params", "pet",
                                                        "kind", "owners", "min_elevation_m", "max_elevation_m"])
            writer.writeheader()
            writer.writerows(rows)
        return path

    def common_args(self) -> list:
        settings = self.region["lithology_settings"]
        return ["--forcing", self.units() / "forcing", "--latitude-raster", self.dir / "grid/dem_lat.bin",
                "--lithology", self.dir / "grid/lithology", "--karst-table", settings["karst_table"],
                "--donors", self.donors()]

    def regionalise(self):
        length = self.config.get("regionalisation", {}).get("length_km", 100)
        basin = ["--basin-params", self.config["glaciers"]["donor"]] if self.config.get("glaciers") else []
        br.run(CLI, "country", "regionalise", self.units(), *self.common_args(), "--length-km", length, *basin,
               "--out", self.units() / "unit_donors.csv")

    def zones(self):
        """Calibration of the parameter zones (`[[zone]]` with `[zone.calibration]`) inside the country model
        (`upstream-cli country calibrate`), one run per seed in `zone-calibration/<zone>/seed-<n>/`, against the units'
        donors of the current regionalisation; the seed with the best calibration objective becomes the zone's
        `params` (with `params-source.txt`). `--zone` and `--seed` select single runs (for running seeds in parallel);
        `--select` only picks the best of the finished seeds."""
        settings = self.region["lithology_settings"]
        v = self.config.get("validation", {})
        donors = {d["name"]: d for d in self.config["donor"]}
        for z in self.config.get("zone", []):
            k = z.get("calibration")
            if not k or (self.only_zone and z["name"] != self.only_zone):
                continue
            base = ROOT / pathlib.Path(z["params"]).parent
            seeds = [self.only_seed] if self.only_seed else k.get("seeds", [1])
            for seed in seeds if not self.select_only else []:
                out = base / f"seed-{seed}"
                if not self.force and (out / "params.txt").exists():
                    continue
                bounds = ",".join(f"{n}={lo}:{hi}" for n, (lo, hi) in k.get("bounds", {}).items())
                br.run(CLI, "country", "calibrate", self.units(), *self.common_args(), "--zone", z["name"],
                       "--aquifer-table", settings["aquifer_table"], "--unit-donors", self.units() / "unit_donors.csv",
                       "--boundaries", self.dir / "boundaries/boundaries.csv", "--gauges", self.dir / "gauges.csv",
                       "--area-tolerance", v.get("area_tolerance", 0.2), *self.glacier_args(),
                       "--cal-gauges", ",".join(k["gauges"]), "--params", ROOT / donors[k["start"]]["params"],
                       "--calibrate", k.get("evaluations", 3000), "--seed", seed,
                       "--objective", k.get("objective", "kge-logkge-mam7"),
                       *(["--bounds", bounds] if bounds else []), "--out", out)
            if self.only_seed:
                continue
            done = {}
            for seed in k.get("seeds", [1]):
                log = base / f"seed-{seed}/log.txt"
                if log.exists():
                    import re
                    m = re.search(r"objective \S+: ([-\d.]+) after", log.read_text())
                    if m:
                        done[seed] = float(m.group(1))
            if not done:
                continue
            best = max(done, key=done.get)
            br.shutil.copyfile(base / f"seed-{best}/params.txt", ROOT / z["params"])
            (base / "params-source.txt").write_text(
                f"params.txt = seed-{best}/params.txt (best objective {done[best]:.4f} of "
                f"{', '.join(f'seed-{s} {o:.4f}' for s, o in sorted(done.items()))})\n")
            print(f"zone {z['name']}: seed {best} ({done[best]:.4f})")

    def validate(self):
        v = self.config.get("validation", {})
        settings = self.region["lithology_settings"]
        br.run(CLI, "country", "run", self.units(), *self.common_args(),
               "--aquifer-table", settings["aquifer_table"], "--unit-donors", self.units() / "unit_donors.csv",
               "--boundaries", self.dir / "boundaries/boundaries.csv", "--gauges", self.dir / "gauges.csv",
               "--periods", v.get("periods", "1963-1992,1993-2023"),
               "--area-tolerance", v.get("area_tolerance", 0.2), *self.glacier_args(),
               "--out", self.dir / v.get("folder", "validation"))

    def glacier_args(self) -> list:
        bands = self.glacier_bands()
        if bands is None:
            return []
        return ["--glaciers", bands, "--glacier-donor", self.config["glaciers"]["donor"]]
    def population(self):
        """Population per cell (GHS-POP scaled to the municipal censuses, population.rs) and the demand tables of
        the package years (`upstream-cli demand`), as for a catchment (build_region.py, step population)."""
        if self.region["sources"].get("population") != "ghsl-statistik-austria":
            raise SystemExit("only GHS-POP with Statistik Austria municipal totals is implemented")
        raw = ROOT / "data/raw/population"
        br.python("population_download.py", raw)
        if self.missing("population/population.json"):
            br.python("export_population.py", raw, self.dir / "grid/dem", self.dir / "population")
        out = self.dir / f"population/{self.units().name}"
        water_use = ROOT / "regions" / self.config["country"] / "water_use.toml"
        for year in self.config.get("population", {}).get("demand_years", [1951, 1971, 1991, 2011, 2023]):
            if self.force or not (out / f"demand-{year}.csv").exists():
                br.run(CLI, "demand", self.units(), "--population", self.dir / "population", "--water-use", water_use,
                       "--year", year, "--out", out)

    def as_catchment(self):
        """The attributes the catchment steps of build_region.py read, for reusing them on the country grid."""
        import types
        adapter = types.SimpleNamespace(dir=self.dir, force=self.force, country=self.region, name=self.name,
                                        config={"grid": {"unit_blocks": [self.config["grid"]["unit_blocks"]]},
                                                "wetlands": self.config.get("wetlands", {})},
                                        missing=self.missing)
        adapter.wetland_present_raster = lambda out: br.Catchment.wetland_present_raster(adapter, out)
        return adapter

    def wetlands(self):
        br.Catchment.wetlands(self.as_catchment())

    def climate_patterns(self):
        """Pattern scaling of the climate layer (docs/modules/climate-layer.md) copied from the catchment named by
        `[climate] patterns_from`: a stand-in for the country until patterns are fitted over the country's box."""
        donor = self.config["climate"].get("patterns_from")
        if not donor:
            print("climate_patterns: no patterns_from, the package gets no climate files")
            return
        source = ROOT / "data/processed" / donor / "climate"
        out = self.dir / "climate"
        out.mkdir(parents=True, exist_ok=True)
        for name in ("patterns.csv", "patterns-monthly.csv", "patterns-monthly-cordex.csv"):
            if (source / name).exists() and (self.force or not (out / name).exists()):
                br.shutil.copyfile(source / name, out / name)
        (out / "patterns-source.txt").write_text(f"copied from {br.repo_path(source)} (stand-in for the country)\n")

    def weather(self):
        """Weather generator trained on the country forcing (docs/modules/weather-generator.md)."""
        if self.missing("weather/params.txt"):
            br.run(CLI, "weather", "fit", self.units() / "forcing", "--out", self.dir / "weather")

    def display_sites(self, out: pathlib.Path, params: pathlib.Path):
        """Settlements and industry of the map, as build_region.py's display_sites with the region's display table."""
        population = self.dir / "population/population.json"
        if not population.exists():
            return
        candidates = self.dir / "sites/industry-candidates.csv"
        history_args, history_export = br.site_history(self.config["country"], self.dir)
        if self.force or not br.candidates_current(candidates, history_args):
            args = [population, candidates, *history_args]
            corine = [ROOT / "data/raw/corine-at" / f"x{y}" for y in self.region.get("landcover", {}).get("change_years", [])]
            corine = [str(c) for c in corine if c.is_dir()]
            if corine:
                args += ["--corine", ",".join(corine)]
            plants = ROOT / "data/raw/hydrowaste/v10/HydroWASTE_v10.csv"
            q = self.region.get("quality", {})
            if self.region["sources"].get("wastewater_plants") == "hydrowaste" and plants.exists():
                args += ["--hydrowaste", plants, "--country", q["hydrowaste_iso3"]]
            br.python("industry_download.py", *args)
        br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_sites", "--",
               "--catchment", self.dir, "--out", out, "--params", params, "--industry", candidates, *history_export)

    def display(self):
        d = self.config.get("display", {})
        out = ROOT / "data/export" / self.name
        out.mkdir(parents=True, exist_ok=True)
        (out / br.MANIFEST).unlink(missing_ok=True)
        units = self.units()
        catchment = self.dir / "display/catchment"
        br.python("labels_to_catchment.py", self.dir / "dem.tif", units / "labels", units / "units.csv", catchment,
                  "--band-width", d.get("band_width_m", 300))
        started = br.time.time()
        br.python("terrain_export.py", self.dir / "dem.tif", catchment, out, "--block", d.get("block", 5),
                  "--margin-cells", d.get("margin_cells", 4), "--river-km2", d.get("river_km2", 150))
        terrain_outputs = br.files_written_since(out, started)
        # Observed discharge at the package outlet (the main exit), if the region names a gauge for it.
        target = self.dir / "discharge.csv"
        hzb = d.get("outlet_hzb")
        if hzb:
            target.write_text(self.gauge_series(hzb).read_text())
        elif not target.exists():
            target.write_text("date,q_m3s\n")
        settings = self.region["lithology_settings"]
        blocks = self.config["grid"]["unit_blocks"]
        br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_package", "--",
               "--catchment", self.dir, "--karst-table", settings["karst_table"], "--aquifer-table",
               settings["aquifer_table"], "--units", blocks, "--out", out)
        water_use = ROOT / "regions" / self.config["country"] / "water_use.toml"
        if (self.dir / f"population/{units.name}").is_dir():
            br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_demand", "--",
                   "--catchment", self.dir, "--water-use", water_use, "--units", blocks, "--out", out)
        if (self.dir / "climate/patterns.csv").exists():
            br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_climate", "--",
                   "--catchment", self.dir, "--regions", ROOT / "regions", "--region", self.config["country"],
                   "--emissions", ROOT / "data/processed/emissions", "--out", out)
        landscape = []
        wetlands = self.dir / f"wetlands/{units.name}"
        if (wetlands / "present.csv").exists():
            landscape += ["--wetlands", wetlands / "present.csv", "--wetland-params", ROOT / "regions/common/wetlands.toml",
                          "--wetland-potential", wetlands / "potential.csv"]
        bands = self.glacier_bands()
        if bands is not None and bands.exists():
            landscape += ["--glacier-bands", bands]
        br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_landscape", "--",
               "--catchment", self.dir, "--units", blocks, "--out", out, *landscape)
        self.display_sites(out, ROOT / d.get("sites_params", "regions/common/sites.toml"))
        inputs = [ROOT / "regions" / self.config["country"] / "country.toml", self.dir / "dem.tif",
                  units / "labels.bin", units / "units.csv"]
        br.record_display(out, ROOT / "regions" / self.config["country"] / "country.toml", inputs, terrain_outputs)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("--steps", default=",".join(STEPS))
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--zone", help="step zones: calibrate only this zone")
    parser.add_argument("--seed", type=int, help="step zones: run only this seed (no selection)")
    parser.add_argument("--select", action="store_true", help="step zones: only select the best finished seed")
    args = parser.parse_args()
    country = Country(args.config, args.force)
    country.only_zone, country.only_seed, country.select_only = args.zone, args.seed, args.select
    steps = args.steps.split(",")
    unknown = [s for s in steps if s not in STEPS]
    if unknown:
        raise SystemExit(f"unknown steps: {unknown}")
    for step in STEPS:
        if step in steps:
            print(f"== {step}", flush=True)
            getattr(country, step)()


if __name__ == "__main__":
    main()
