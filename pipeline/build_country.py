"""Build the country model of a region (docs/modules/country.md): terrain, domain and units, forcing, boundary
inflows, regionalised parameters, validation against the gauges.

Orchestration only, as build_region.py for catchments: downloads and format conversion in Python, everything
that changes simulation results in the Rust command line (`upstream-cli country ...`, `upstream-cli forcing`).

Usage: uv run --project pipeline python -I pipeline/build_country.py regions/<country>/country.toml
       [--steps terrain,network,...] [--force] [--out PACKAGE_DIR]
Steps (default all, in this order): terrain (Copernicus GLO-90 mosaic, grid, country mask, lithology), network (cut
points, domain, units), links (aquifer links of the units without those across groundwater divides, `[groundwater]
divide_m`; also run by network), glaciers (outlines of the start inventory rasterised, band tables per unit), gauges (eHYD discharge of the validation gauges), climate (SPARTACUS national files per year,
ERA5-Land lattice nodes, forcing package), boundaries (boundary table of the cuts), waterbodies (a landscape layer, see
below; before the country runs, which place its lakes and reservoirs as the game does), regionalise (donor of every unit;
parameter zones take their units), glacier_balance (precipitation factor of every glacier from a later inventory, with
`[glaciers] balance_inventory`; rerun it after the glacier donor or the forcing changes), zones (calibration of the parameter zones in the country model; rerun regionalise and
validate after it), seeds (the seed of every donor and zone by calibration-period skill on the country gauges it serves;
rerun regionalise after it), validate (the country model against the gauges, KGE per gauge in validation/validation.csv), population
(population rasters on the grid, the municipalities abroad with their census series, and the demand tables per unit of the
package years), energy (share of every unit in the national wind and PV capacity, its federal state and the capacity
per year and the hourly wind of the states in energy/, copied into the package; only with `[sources] energy` in region.toml
or `--energy SOURCE`; build_region.energy_tables, install_energy), wetlands (present extent and restoration potential and the peat soils per unit, as for a catchment),
climate_patterns (the pattern scaling of the climate layer fitted over the country's box; `[climate] patterns_from` copies
a catchment's instead), weather (the weather generator trained on the country forcing, `--threads N` for the parallel
fit), economy (the tables of the economic model in economy/ of the package, when economy2.toml of the region enables it or with
`--economy SOURCE`; build_region.install_economy), transport (the transport links in transport/ of the package, when the
package has economy/ and the rules want them, or with `--transport SOURCE`; build_region.install_transport), avalanche (the tables of the avalanche model in avalanche/ of the package, when
avalanche.toml of the region switches the danger levels on, or with `--avalanche SOURCE`; after transport, whose link points it reads; build_region.install_avalanche), display (the game package in data/export/<name>/ or --out: 1 km display
terrain, national borders, units with their parameter zones, forcing, boundary inflows, landscape components).
The landscape layers of the catchment packages run the catchment steps of build_region.py on the country units (methods
after `layers`): landcover (ESA WorldCover, CORINE surveys and HILDA+ on the grid, class shares per unit and year), moisture
(UTrack moisture-recycling links of the units), sediment (soil-erosion factors, lithology supply factors and boundary
sediment ratings of the units, docs/modules/sediment.md), waterbodies (HydroLAKES, GDW and GLOBathy candidates snapped to the units),
loads (inputs of the water-quality sources: plants of the domain, land use, nutrient surplus, roads, river-temperature
gauges) and irrigation (INVEKOS field parcels in tiles, rasterised, and the FAO-56 demand run of the units), hydropower
(plants of the plant databases snapped to the units), ecology (the barrier survey per unit), supply (the existing
long-distance supply lines and the transfer tunnels of regions/<country>/supply.toml on the units). They read the
unit network files only, so they rerun unchanged on another network.
Outputs in data/processed/<name>/.
"""

import argparse
import contextlib
import csv
import json
import pathlib
import sys
import tomllib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build_region as br
import country_peaks

ROOT = br.ROOT
CLI = br.CLI
GKD_RAW = ROOT / "data/raw/gkd-bayern"
STEPS = ["terrain", "network", "links", "glaciers", "gauges", "climate", "homogenise", "boundaries", "waterbodies", "supply", "regionalise",
         "glacier_balance", "zones",
         "seeds", "sets", "validate", "population", "energy",
         "landcover", "moisture", "hydropower", "loads", "irrigation",
         "wetlands", "sediment", "ecology", "climate_patterns", "weather", "flood", "economy", "transport", "avalanche",
         "display"]


def merged(base: dict, over: dict) -> dict:
    """`over` laid over `base`: tables merge key by key, every other value (arrays of tables included) is replaced."""
    out = dict(base)
    for key, value in over.items():
        out[key] = merged(base[key], value) if isinstance(value, dict) and isinstance(base.get(key), dict) else value
    return out


def load_config(path: pathlib.Path) -> dict:
    """A country table, with `base = "<file>"` (next to it) as the table it varies: a second network of the same
    country (another unit size) names only what differs."""
    config = tomllib.loads(path.read_text())
    base = config.pop("base", None)
    return merged(load_config(path.parent / base), config) if base else config


# Inputs of a country folder that do not depend on the unit network (docs/modules/country.md, "Unit size"): a second
# network of the same grid (`[grid] shared_from`) reads them from the first one's folder through links instead of
# building them again. Patterns relative to the folder; files are linked one by one into real folders, so no step
# of the second network writes into the first one's folder (folders named `units-*` and the files of `SHARED_SKIP`,
# which steps rewrite or which depend on the units, are left out).
SHARED = ["dem.tif", "grid/*", "glaciers/inventory-*/glacier-grid.*", "population/*", "landcover/*.bin",
          "landcover/*.json", "wetlands/*.bin", "wetlands/*.json", "sediment/soilgrids/*", "irrigation/crops.*",
          "loads/surplus.csv", "gauges/*"]
SHARED_SKIP = {"landcover/landcover.json", "wetlands/glwd2-lakes.bin", "wetlands/glwd2-lakes.json"}
# Small tables of the box that steps skip when present: copied, not linked (the climate patterns fitted over the box).
SHARED_COPY = ["climate/patterns.csv", "climate/patterns-monthly.csv", "climate/patterns-monthly-cordex.csv",
               "climate/patterns-cordex-regional.csv", "climate/patterns-source.txt"]
# Exports that hold the cells of the domain (the per-year gridded data, the reanalysis nodes): shared as a whole when
# every file of the folder resolves and, for those indexed by the units' labels, when both networks cover the same
# cells; else the second network exports its own.
SHARED_WHOLE = {"spartacus-raw": False, "era5land-raw": True, "hyras-raw": True}


def difference(plus: pathlib.Path, minus: pathlib.Path, out: pathlib.Path) -> pathlib.Path:
    """Writes the daily discharge `plus` minus `minus` (date,q_m3s CSV) on the days both have."""
    def read(path):
        with open(path, newline="") as handle:
            return {r["date"]: r["q_m3s"] for r in csv.DictReader(handle) if r["q_m3s"]}
    a, b = read(plus), read(minus)
    out.parent.mkdir(parents=True, exist_ok=True)
    with open(out, "w") as handle:
        handle.write("date,q_m3s\n")
        handle.writelines(f"{d},{float(q) - float(b[d]):.3f}\n" for d, q in a.items() if d in b)
    return out


def elevation_stale(forcing_json: pathlib.Path) -> bool:
    """True for a forcing package whose temperatures were not moved from the covered part of a border unit to the elevation
    of the whole unit (no `covered_elevation_m`; docs/validation, entry 2026-12-26-11)."""
    if not forcing_json.exists():
        return False
    stale = json.loads(forcing_json.read_text()).get("covered_elevation_m") is None
    if stale:
        print(f"{forcing_json} has temperatures of the covered part of border units: rebuilding")
    return stale


class Country:
    def __init__(self, config_path: pathlib.Path, force: bool):
        self.config = load_config(config_path)
        self.config_path = config_path
        self.region = tomllib.loads((ROOT / "regions" / self.config["country"] / "region.toml").read_text())
        self.name = self.config["name"]
        self.dir = ROOT / "data/processed" / self.name
        self.dir.mkdir(parents=True, exist_ok=True)
        self.force = force
        # Package directory of the display step (default data/export/<name>, option --out).
        self.out = None
        # Zone calibration on several cores (docs/modules/calibration.md): thread budget of the step and DDS batch.
        self.threads = 1
        self.batch = None

    def missing(self, *paths) -> bool:
        return self.force or not all((self.dir / p).exists() for p in paths)

    def bbox(self) -> str:
        return ",".join(str(v) for v in self.config["bbox"])

    def units(self) -> pathlib.Path:
        return self.dir / f"units-{self.config['grid']['unit_blocks']}"

    # --- inputs shared with another network of the same grid -----------------------------------

    def share(self):
        """Links the unit-independent inputs of `[grid] shared_from` (another country folder on the same grid) into
        this folder (`SHARED`, `SHARED_COPY`, `SHARED_WHOLE`); a link that exists is kept, a broken source is skipped
        (the step then builds it). Runs before every step, so the domain-indexed exports are shared as soon as the
        network exists."""
        name = self.config["grid"].get("shared_from")
        if not name:
            return
        source = ROOT / "data/processed" / name
        if source.resolve() == self.dir.resolve():
            raise SystemExit("[grid] shared_from names this country's own folder")

        def link(src: pathlib.Path, dst: pathlib.Path):
            if dst.exists() or dst.is_symlink() or not src.exists():
                return
            dst.parent.mkdir(parents=True, exist_ok=True)
            # Two builds of the folder (validate and the layers in parallel) may link the same file at once.
            with contextlib.suppress(FileExistsError):
                dst.symlink_to(src.resolve())

        def walk(src: pathlib.Path, rel: pathlib.Path):
            if rel.as_posix() in SHARED_SKIP or any(p.startswith("units-") for p in rel.parts):
                return
            if src.is_dir():
                for child in sorted(src.iterdir()):
                    walk(child, rel / child.name)
            else:
                link(src, self.dir / rel)

        for pattern in SHARED:
            for src in sorted(source.glob(pattern)):
                walk(src, src.relative_to(source))
        for rel in SHARED_COPY:
            src, dst = source / rel, self.dir / rel
            if src.exists() and not dst.exists():
                dst.parent.mkdir(parents=True, exist_ok=True)
                br.shutil.copyfile(src, dst)
        for folder, by_labels in SHARED_WHOLE.items():
            src, dst = source / folder, self.dir / folder
            if dst.exists() or not src.is_dir():
                continue
            files = [p for p in src.rglob("*")]
            if not files or not all(p.exists() for p in files):
                print(f"share: {src} is incomplete (broken links), {folder} is exported for this network")
                continue
            if by_labels and not self.same_domain(source):
                continue
            for p in files:
                if not p.is_dir():
                    link(p, dst / p.relative_to(src))

    def same_domain(self, other: pathlib.Path) -> bool:
        """True when the units of this network and those of the country folder `other` cover the same grid cells (the
        domain does not depend on the unit size; the exports indexed by the labels then hold the same cells)."""
        import numpy as np
        mine = self.units() / "labels.bin"
        theirs = sorted(other.glob("units-*/labels.bin"))
        if not mine.exists() or not theirs:
            return False
        a = np.fromfile(mine, dtype="<u4") != 2**32 - 1
        b = np.fromfile(theirs[0], dtype="<u4") != 2**32 - 1
        return a.shape == b.shape and bool((a == b).all())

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
        self.links()

    def links(self):
        """Aquifer links of the units without those across groundwater divides (`[groundwater] divide_m` of the country
        table; docs/modules/groundwater.md, 1.1). Part of the network step, and a step of its own for a network that
        exists; the numbers of the units do not change."""
        divide = self.config.get("groundwater", {}).get("divide_m", "inf")
        br.run(CLI, "country", "links", self.units(), "--dem", self.dir / "grid/dem", "--divide-m", divide)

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
        """Band table of the country runs and the package: with the fitted precipitation factors once the step
        `glacier_balance` has run, else the table of the start inventory."""
        g = self.config.get("glaciers")
        fitted = self.fitted_glacier_bands()
        return fitted if fitted is not None and fitted.exists() else self.start_glacier_bands() if g else None

    def fitted_glacier_bands(self) -> pathlib.Path | None:
        g = self.config.get("glaciers", {})
        if not g.get("balance_inventory") or "bands" in g:
            return None
        start = self.start_glacier_bands().parent
        return start.parent.with_name(f"{start.parent.name}-balance-{g['balance_inventory']}") / start.name / "glacier-bands.csv"

    def start_glacier_bands(self) -> pathlib.Path:
        g = self.config["glaciers"]
        if "bands" in g:  # a band table built elsewhere (path from the repository root)
            return ROOT / g["bands"]
        # On the surface of the inventory date with `start_surface = true` (docs/modules/snow-glacier.md).
        suffix = "-surface" if g.get("start_surface") else ""
        return self.dir / f"glaciers/inventory-{g['start_inventory']}{suffix}/{self.units().name}/glacier-bands.csv"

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
        if g.get("balance_inventory"):
            self.inventory_grid(g["balance_inventory"], raw)
        if self.missing(f"glaciers/inventory-{inv['year']}/glacier-grid.bin"):
            br.python("rasterize_glaciers.py", files[0], self.dir / "grid/dem", grid, "--id-column", "nr",
                      "--area-column", "", "--source", f"Austrian Glacier Inventory {inv['year']}, CC BY 3.0",
                      *[a for f in files[1:] for a in ("--more", f)])
        # The surface of the inventory date: the bands are raised by the ice lost until the region's
        # `surface_inventory` (rasterised for that), the inventory nearest the terrain model's survey.
        later = settings.get("surface_inventory") if g.get("start_surface") else None
        surface = []
        if later and later > inv["year"]:
            inv_later = next(i for i in settings["inventories"] if i["year"] == later)
            files_later = sorted((raw / inv_later["name"]).rglob("*.shp"))
            grid_later = self.dir / f"glaciers/inventory-{later}/glacier-grid"
            if self.missing(f"glaciers/inventory-{later}/glacier-grid.bin"):
                br.python("rasterize_glaciers.py", files_later[0], self.dir / "grid/dem", grid_later, "--id-column",
                          "nr", "--area-column", "", "--source", f"Austrian Glacier Inventory {later}, CC BY 3.0",
                          *[a for f in files_later[1:] for a in ("--more", f)])
            surface = ["--surface-later", grid_later]
        bands = self.start_glacier_bands()
        # Ice thickness of the region in the band table (docs/modules/snow-glacier.md, "Geometry that keeps its tongues").
        thickness = ["--volume-scaling", ",".join(map(str, g["volume_scaling"])), "--thickness-profile",
                     ROOT / g["thickness_profile"]] if g.get("volume_scaling") else []
        if self.force or not bands.exists():
            br.run(CLI, "glaciers", self.units(), "--dem", self.dir / "grid/dem", "--glacier-grid", grid,
                   "--band-m", settings.get("band_m", 50), "--latitude", self.dir / "grid/dem_lat.bin", *surface,
                   *thickness, "--out", bands.parent)
        (bands.parent / "glaciers.json").write_text(json.dumps({
            "source": inv["name"], "year": inv["year"], **({"surface_inventory": later} if surface else {}),
            # The geometry stays as surveyed until the survey ("Geometry before the survey").
            **({"geometry_held_until": inv["year"]} if g.get("hold_until_survey") else {}),
            **({"volume_scaling": g["volume_scaling"], "thickness_profile": g["thickness_profile"]} if thickness else {}),
            "hydrological_year_start": settings.get("hydrological_year_start", "10-01")}, indent=1))

    def inventory_grid(self, year: int, raw: pathlib.Path) -> pathlib.Path:
        """Raster of the outlines of the inventory of `year` on the country grid."""
        grid = self.dir / f"glaciers/inventory-{year}/glacier-grid"
        if self.missing(f"glaciers/inventory-{year}/glacier-grid.bin"):
            inv = next(i for i in self.region["glaciers"]["inventories"] if i["year"] == year)
            files = sorted((raw / inv["name"]).rglob("*.shp"))
            br.python("rasterize_glaciers.py", files[0], self.dir / "grid/dem", grid, "--id-column", "nr",
                      "--area-column", "", "--source", f"Austrian Glacier Inventory {year}, CC BY 3.0",
                      *[a for f in files[1:] for a in ("--more", f)])
        return grid

    def glacier_balance(self):
        """Precipitation factor of every glacier from the area of a later inventory (`upstream-cli country glaciers
        --fit-date`, docs/modules/snow-glacier.md, "Precipitation factor per glacier"): one factor per outline of at
        least `balance_min_area_km2`, one per mountain group for the smaller ones; `accumulation_profile` spreads the
        precipitation over the bands."""
        g = self.config.get("glaciers", {})
        fitted = self.fitted_glacier_bands()
        if fitted is None or (fitted.exists() and not self.force):
            return
        start = self.start_glacier_bands()
        area: dict[str, float] = {}
        with open(start, newline="") as handle:
            for r in csv.DictReader(handle):
                area[r["glacier"]] = area.get(r["glacier"], 0.0) + float(r["area_km2"])
        divisor = g["balance_group_divisor"]
        fitted.parent.mkdir(parents=True, exist_ok=True)
        groups = fitted.parent / "groups.csv"
        with open(groups, "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["outline", "group"])
            for outline, km2 in area.items():
                large = km2 >= g.get("balance_min_area_km2", 1.0)
                writer.writerow([outline, outline if large else f"group-{int(outline) // divisor}-small"])
        settings = self.region["lithology_settings"]
        year = g["balance_inventory"]
        raw = ROOT / "data/raw/austrian-glacier-inventory"
        day = self.region["glaciers"].get("hydrological_year_start", "10-01")
        profile = g.get("accumulation_profile")
        br.run(CLI, "country", "glaciers", self.units(), *self.common_args(),
               "--aquifer-table", settings["aquifer_table"], "--unit-donors", self.units() / "unit_donors.csv",
               "--boundaries", self.dir / "boundaries/boundaries.csv", "--gauges", self.dir / "gauges.csv",
               "--glaciers", start, "--glacier-donor", g["donor"], "--fit-date", f"{year}-{day}",
               "--survey-grid", self.inventory_grid(g["start_inventory"], raw),
               "--later-grid", self.inventory_grid(year, raw), "--groups", groups, "--fit-out", fitted.parent,
               *(["--accumulation-profile", ROOT / profile] if profile else []))
        meta = json.loads((start.parent / "glaciers.json").read_text())
        (fitted.parent / "glaciers.json").write_text(json.dumps({
            **meta, "balance_inventory": year, **({"accumulation_profile": profile} if profile else {})}, indent=1))

    def grid_cell(self, x: float, y: float, epsg: int) -> tuple[int, int]:
        from pyproj import Transformer
        grid = json.loads((self.dir / "grid/dem.json").read_text())
        gx, gy = Transformer.from_crs(epsg, grid["crs"], always_xy=True).transform(x, y)
        x0, dx, _, y0, _, dy = grid["transform"]
        return int((gy - y0) / dy), int((gx - x0) / dx)

    def gauge_series(self, gauge: int | str, raw: pathlib.Path = GKD_RAW) -> pathlib.Path:
        """Daily discharge of a gauge as date,q_m3s CSV (shared by the cuts and the validation): an eHYD number, or
        "gkd:<id>" for a gauge of the Bavarian GKD (pipeline/gkd_download.py) in the folder `raw`."""
        if isinstance(gauge, str) and gauge.startswith("gkd:"):
            station = gauge.split(":", 1)[1]
            self.gkd_station(station, raw)
            return raw / f"{station}.csv"
        target = self.dir / f"gauges/{gauge}.csv"
        if not target.exists():
            br.python("ehyd_series.py", br.ehyd_series_file("owf", "Q-Tagesmittel", int(gauge)), target,
                      "--value-name", "q_m3s")
        return target

    def gkd_station(self, station: int | str, raw: pathlib.Path = GKD_RAW) -> dict:
        """Header of a GKD gauge record (name, river, x, y, epsg), downloaded into `raw` on first use."""
        meta = raw / f"{station}.json"
        if not meta.exists():
            br.python("gkd_download.py", raw, "--stations", station)
        return json.loads(meta.read_text())

    def gauges(self):
        """Validation gauges: every eHYD discharge gauge with a daily series and at least `min_area_km2`."""
        if self.region["sources"]["gauges"] != "ehyd":
            raise SystemExit("only eHYD gauges are implemented")
        settings = self.config.get("validation", {})
        min_area = settings.get("min_area_km2", 100)
        # Gauges left out (with the reason in the table) and areas on the grid that replace the published ones.
        skipped = {str(g["hzb"]) for g in settings.get("skip", [])}
        placed = {str(g["hzb"]): g for g in settings.get("area", [])}
        bundle = br.ehyd_bundle("owf")
        have = {p.stem.rsplit("-", 1)[1] for p in (bundle / "Q-Tagesmittel").glob("*.csv")}
        rows = csv.DictReader((bundle / "messstellen_owf.csv").read_text(encoding="latin-1").splitlines(), delimiter=";")
        def num(v):
            return float(v.replace(",", ".")) if v.strip() else float("nan")
        selected = []
        for r in rows:
            hzb = r["hzbnr01"].strip()
            area = num(r["egarea05"])
            if hzb not in have or hzb in skipped or not area >= min_area:
                continue
            row, col = self.grid_cell(num(r["xrkko08"]), num(r["yhkko09"]), 31287)
            if hzb in placed:
                area = placed[hzb]["area_km2"]
                row, col = placed[hzb].get("cell", (row, col))
            series = self.gauge_series(int(hzb))
            # The Rust CSV reader takes no quoting: no commas in names.
            def clean(v):
                return v.strip().replace(",", " ")
            selected.append({"hzb": hzb, "name": clean(r["mstnam02"]), "river": clean(r["gew03"]), "row": row,
                             "col": col, "area_km2": area, "series": br.repo_path(series)})
        # Gauges of other services (the foreign rivers of the domain), listed with their area in the region table
        # (`raw`: the folder of the record when it is not the shared GKD folder).
        for g in settings.get("gauge", []):
            raw = ROOT / g["raw"] if "raw" in g else GKD_RAW
            meta = self.gkd_station(g["gkd"], raw)
            row, col = self.grid_cell(meta["x"], meta["y"], meta["epsg"])
            name, series = meta["name"], self.gauge_series(f"gkd:{g['gkd']}", raw)
            if "minus" in g:
                # A tributary that joins between the last unit outlet and the gauge.
                name += f" ohne {self.gkd_station(g['minus'])['river']}"
                series = difference(series, self.gauge_series(f"gkd:{g['minus']}"),
                                    self.dir / f"gauges-derived/{g['gkd']}-minus-{g['minus']}.csv")
            selected.append({"hzb": f"gkd:{g['gkd']}", "name": name.replace(",", " "),
                             "river": meta["river"].replace(",", " "), "row": row, "col": col,
                             "area_km2": g["area_km2"], "series": br.repo_path(series)})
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
        second = self.second_gridded()
        forcing = self.grid_forcing()
        rain_day = br.rain_day_start(self.config, self.region)
        if (self.missing(f"{self.units().name}/{forcing.name}/forcing.json")
                or br.rain_day_stale(forcing / "forcing.json", rain_day)
                or elevation_stale(forcing / "forcing.json")):
            br.run(CLI, "forcing", self.units(), "--gridded", self.dir / "spartacus-raw", "--reanalysis",
                   self.dir / "era5land-raw", "--out", forcing, "--overlap", f"{o0}-{o1}", "--min-coverage", coverage,
                   "--rain-day-start", rain_day, "--elevation-raster", self.dir / "grid/dem",
                   "--reanalysis-below", coverage, *(["--gridded-2", second] if second else []),
                   *(["--gridded-2-match-km", c["second_gridded_match_km"]]
                     if second and "second_gridded_match_km" in c else []),
                   *(["--gridded-2-humidity-radiation", int(c["second_gridded_humidity_radiation"])]
                     if second and "second_gridded_humidity_radiation" in c else []))
        self.homogenise()

    def peaks(self) -> dict | None:
        """The flood form (`[peaks]`, pipeline/country_peaks.py), None when it is switched off."""
        return country_peaks.settings(self.config)

    def grid_forcing(self) -> pathlib.Path:
        """The forcing from the grids and the reanalysis, before the rain gauges of the flood form."""
        return country_peaks.arrange_forcing(self.units(), self.peaks() is not None)

    def homogenise(self):
        """Relative homogenisation of the forcing precipitation of some valleys against a station (`[[homogenise]]`:
        `reference` = GeoSphere station id, the units `upstream_of_hzb` = a gauge's catchment or `units` = a list,
        `last_break_year`; docs/modules/snow-glacier.md, "Homogenised precipitation"), as `[climate]
        homogenise_reference` does for a catchment: the gridded network changed where a valley station closed (Vent in
        1977 for the Oetztal). Every entry adjusts its units only, from the unadjusted precipitation
        (`forcing-raw.bin`), so reruns do not compound and the entries add up. The rain gauges of the flood form
        (`[peaks] rain`) correct the result."""
        self.homogenise_valleys(self.config.get("homogenise", []))
        if self.peaks():
            self.grid_forcing()
            country_peaks.rain(self, self.peaks())

    def homogenise_valleys(self, entries: list):
        reference_dir = ROOT / "data/raw/geosphere-daily"
        g0 = self.config["climate"]["gridded_years"][0]
        for h in entries:
            station = int(h["reference"])
            br.python("geosphere_daily_download.py", reference_dir, "--station", station)
            units = h.get("units") or self.units_upstream_of(h["upstream_of_hzb"])
            br.run(CLI, "homogenise", self.grid_forcing(), "--reference", reference_dir / f"{station}.csv",
                   "--from-year", g0, "--last-break-year", h.get("last_break_year", 1990),
                   "--units", ",".join(str(u) for u in units))

    def units_upstream_of(self, hzb) -> list:
        """Units of the network in the catchment of a gauge of `gauges.csv`: the gauge's unit and all units draining
        to it."""
        with open(self.dir / "gauges.csv", newline="") as handle:
            gauge = next((g for g in csv.DictReader(handle) if g["hzb"] == str(hzb)), None)
        if gauge is None:
            raise SystemExit(f"homogenise: gauge {hzb} is not in gauges.csv (step gauges)")
        header = json.loads((self.units() / "labels.json").read_text())
        # labels.bin: one little-endian u32 per cell, row by row.
        with open(self.units() / "labels.bin", "rb") as handle:
            handle.seek((int(gauge["row"]) * header["cols"] + int(gauge["col"])) * 4)
            outlet = int.from_bytes(handle.read(4), "little")
        with open(self.units() / "units.csv", newline="") as handle:
            down = {int(r["unit"]): int(r["downstream"]) for r in csv.DictReader(handle)}
        found = []
        for u in down:
            x, steps = u, 0
            while x != outlet and x in down and steps < len(down):
                x, steps = down[x], steps + 1
            if x == outlet:
                found.append(u)
        return sorted(found)

    def second_gridded(self) -> pathlib.Path | None:
        """Gridded observations of a neighbour for the units abroad (`[climate] second_gridded`): DWD HYRAS-DE for
        Germany (CC BY 4.0; precipitation, temperature, humidity, radiation), downloaded as cut-outs of the box
        (hyras_download.py into data/raw/dwd-hyras/ with SOURCE.txt) and exported on the units (export_hyras.py). A unit
        outside the national data takes it when it covers at least `min_gridded_coverage` of the unit; the other foreign
        units keep the scaled reanalysis (docs/modules/country.md, 1.4)."""
        c = self.config["climate"]
        name = c.get("second_gridded")
        if not name:
            return None
        if name != "dwd-hyras":
            raise SystemExit(f"unknown second_gridded {name!r} (implemented: dwd-hyras)")
        raw = ROOT / "data/raw/dwd-hyras"
        years = c["reanalysis_dates"].split("/")
        br.python("hyras_download.py", raw, "--bbox", self.bbox(), "--years", f"{years[0][:4]}-{years[1][:4]}")
        out = self.dir / "hyras-raw"
        if self.missing("hyras-raw/hyras.json"):
            br.python("export_hyras.py", raw, self.dir / "grid/dem", self.units() / "labels", out)
        return out

    def boundaries(self):
        """Boundary table of the cuts: the unit receiving each cut's water and its gauge series (the primary gauge pair,
        then the `[[cut.fallback]]` pairs in order, one request row each)."""
        reach = {r["name"]: r["reach"] for r in csv.DictReader((self.units() / "cuts.csv").read_text().splitlines())}
        rows = []
        for c in self.config.get("cut", []):
            if c.get("series") == "none":
                continue
            def files(spec, key):
                return ";".join(br.repo_path(self.gauge_series(g)) for g in spec.get(key, []))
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

    def donors(self, every_seed: bool = False) -> pathlib.Path:
        """donors.csv for the Rust steps: gauge cell, published area and parameter file of every donor, the
        parameter zones (`kind = zone`: owners, the point their units drain to, elevation bounds) and the further seeds
        `<name>@<seed>` of both (`kind = set`) that the table of chosen sets names (`every_seed`: all of them, into
        parameter-sets/donors.csv, for the step `sets`)."""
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
                         "velocity_reference_km2": z["velocity_reference_km2"],
                         "kind": "zone", "owners": ";".join(z.get("owners", [])),
                         "min_elevation_m": z.get("min_elevation_m", ""), "max_elevation_m": z.get("max_elevation_m", "")})
        named = set()
        # The versions of the flood form come from every calibrated set (country_peaks.versions).
        table = None if self.peaks() else self.regional_table("sets")
        if table is not None:
            with open(table, newline="") as handle:
                named = {r["donor"] for r in csv.DictReader(handle)}
        rows += self.seed_sets(rows, named, every_seed)
        if self.peaks() and not every_seed:
            chosen = self.regional_table("sets")
            only = {r["donor"] for r in csv.DictReader(chosen.open(newline=""))} if chosen else None
            rows += country_peaks.versions(self, self.peaks(), self.every_set(rows), only=only)
        path = self.dir / ("parameter-sets/donors.csv" if every_seed else "donors.csv")
        path.parent.mkdir(exist_ok=True)
        with open(path, "w", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=["name", "row", "col", "area_km2", "minus", "params", "pet",
                                                        "velocity_reference_km2", "kind", "owners", "min_elevation_m",
                                                        "max_elevation_m"])
            writer.writeheader()
            writer.writerows(rows)
        return path

    def seed_sets(self, rows: list, named: set, every: bool) -> list:
        """Rows of the further seeds of `rows`: those in `named`, or all that differ from the seed in use (`every`)."""
        found = []
        for r in rows:
            base = ROOT / r["params"]
            for folder in sorted(base.parent.glob("seed-*")):
                name, params = f"{r['name']}@{folder.name.removeprefix('seed-')}", folder / "params.txt"
                if not params.exists() or not base.exists():
                    continue
                if name in named or (every and params.read_bytes() != base.read_bytes()):
                    found.append({"name": name, "row": "", "col": "", "area_km2": "", "minus": "", "params": params,
                                  "pet": r["pet"], "velocity_reference_km2": r.get("velocity_reference_km2", ""),
                                  "kind": "set"})
        return found

    def every_set(self, rows: list) -> list:
        return [*rows, *self.seed_sets(rows, set(), True)]

    def common_args(self) -> list:
        settings = self.region["lithology_settings"]
        return ["--forcing", self.units() / "forcing", "--latitude-raster", self.dir / "grid/dem_lat.bin",
                "--lithology", self.dir / "grid/lithology", "--karst-table", settings["karst_table"],
                "--donors", self.donors(), *self.percolation_args(),
                "--river-leakage", ROOT / "regions/common/groundwater.toml", *self.hourly_args(), *self.routing_args()]

    def routing_args(self) -> list:
        """`channel_routing_km2` and `local_store` of the country table (docs/modules/river.md, "Channel routing"): the
        Muskingum-Cunge threshold and the local store of the routed reaches; the model's defaults without them."""
        args = []
        if "channel_routing_km2" in self.config:
            args += ["--channel-routing-km2", self.config["channel_routing_km2"]]
        if self.config.get("local_store"):
            args += ["--local-store", 1]
        if self.peaks():
            args += ["--local-store-exponent", self.peaks()["local_store_exponent"]]
        return args

    def hourly_args(self) -> list:
        """`--hourly` with the region's cascade table when the country table sets `hourly` (the hourly step on every
        unit, docs/modules/subdaily.md): zone calibrations, seed choice and validation then run the game's model."""
        table = self.config.get("hourly")
        return ["--hourly", ROOT / table] if table else []

    def percolation_args(self) -> list:
        """`--percolation-table` of the region (`[lithology_settings] percolation_table`): lithology classes with a
        percolation capacity of their own replace the donors' value on their share of a unit (country runs and the
        country package only; a catchment calibration fits its own percolation)."""
        table = self.region["lithology_settings"].get("percolation_table")
        return ["--percolation-table", ROOT / table] if table else []

    def regional_table(self, key: str) -> pathlib.Path | None:
        """A committed table of the regional adjustment (`[regionalisation] sets` and `precipitation_factors`, with
        `{name}` for the network; written by the step `sets`), or None without the key or the file."""
        path = (self.peaks() or self.config.get("regionalisation", {})).get(key)
        path = path and ROOT / path.replace("{name}", self.name)
        return path if path and path.exists() else None

    def bands_args(self) -> list:
        """`--height-bands` of the flood form, for the country runs and the package."""
        return ["--height-bands", country_peaks.bands_table(self, self.peaks())] if self.peaks() else []

    def calibrated(self, step: str) -> bool:
        """True when the flood form is on: its versions change calibrated sets, so the calibration itself (steps zones and
        seeds) runs with it switched off."""
        if not self.peaks():
            return False
        absent = [r["params"] for r in self.config.get("zone", []) if not (ROOT / r["params"]).exists()]
        if absent:
            raise SystemExit(f"{absent} not calibrated: run the steps to regionalise, zones and seeds with [peaks] enabled = false first")
        print(f"[peaks] is on: step {step} skipped (calibrate with enabled = false)")
        return True

    def precipitation_args(self) -> list:
        table = self.regional_table("precipitation_factors")
        return ["--precipitation-factors", table] if table else []

    def regionalise(self, by_similarity: bool = False):
        """Parameter set of every unit: by similarity and the zones, then the sets chosen by the gauges
        (`[regionalisation] sets`) unless `by_similarity`."""
        chosen = None if by_similarity else self.regional_table("sets")
        length = self.config.get("regionalisation", {}).get("length_km", 100)
        basin = ["--basin-params", self.config["glaciers"]["donor"]] if self.config.get("glaciers") else []
        settings = self.region["lithology_settings"]
        br.run(CLI, "country", "regionalise", self.units(), *self.common_args(), "--length-km", length, *basin,
               "--aquifer-table", settings["aquifer_table"], *(["--assigned", chosen] if chosen else []),
               "--out", self.units() / "unit_donors.csv")

    def zones(self):
        """Calibration of the parameter zones (`[[zone]]` with `[zone.calibration]`) inside the country model
        (`upstream-cli country calibrate`), one run per seed in `zone-calibration/<zone>/seed-<n>/`, against the units'
        donors of the current regionalisation; the seed with the best calibration objective becomes the zone's
        `params` (with `params-source.txt`). `--zone` and `--seed` select single runs; `--threads N` runs the seeds of
        all zones at once within N threads (`build_region.thread_plan`: the threads are dealt out over the runs, every
        run gets the same DDS batch, `--batch`; one run holds about 1.7 GB); `--select` only picks the best of the
        finished seeds."""
        if self.calibrated("zones"):
            return
        settings = self.region["lithology_settings"]
        v = self.config.get("validation", {})
        donors = {d["name"]: d for d in self.config["donor"]}
        zones = [z for z in self.config.get("zone", [])
                 if z.get("calibration") and not (self.only_zone and z["name"] != self.only_zone)]
        runs = []
        for z in zones if not self.select_only else []:
            k = z["calibration"]
            base = ROOT / pathlib.Path(z["params"]).parent
            for seed in [self.only_seed] if self.only_seed else k.get("seeds", [1]):
                out = base / f"seed-{seed}"
                if not self.force and (out / "params.txt").exists():
                    continue
                bounds = ",".join(f"{n}={lo}:{hi}" for n, (lo, hi) in k.get("bounds", {}).items())
                runs.append([CLI, "country", "calibrate", self.units(), *self.common_args(), "--zone", z["name"],
                             "--aquifer-table", settings["aquifer_table"], "--unit-donors",
                             self.units() / "unit_donors.csv", "--boundaries", self.dir / "boundaries/boundaries.csv",
                             "--gauges", self.dir / "gauges.csv", "--area-tolerance", v.get("area_tolerance", 0.2),
                             *self.glacier_args(), "--cal-gauges", ",".join(k["gauges"]),
                             "--params", ROOT / donors[k["start"]]["params"],
                             "--calibrate", k.get("evaluations", 3000), "--seed", seed,
                             "--objective", k.get("objective", "kge-logkge-mam7"),
                             *(["--bounds", bounds] if bounds else []),
                             *(["--scale-observed", 1] if k.get("scale_observed") else []),
                             *self.waterbody_args(), "--out", out])
        plan = br.thread_plan(self.threads, len(runs), self.batch)
        for cmd, threads in zip(runs, plan.threads):
            if threads > 1 or plan.batch > 1:
                cmd += ["--threads", threads, "--batch", plan.batch]
        br.run_parallel(runs, plan.concurrent)
        for z in zones:
            k = z["calibration"]
            base = ROOT / pathlib.Path(z["params"]).parent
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

    def seeds(self):
        """Seed choice of every donor and zone by its skill in the calibration period (docs/modules/country.md,
        "Seed choice"): every seed folder `seed-<n>/` next to a set's `params` is run in the country model, with the
        other sets as they are, and scores `0.5 * (calibration objective + median KGE of the country gauges the set
        serves)` over the calibration period (`[validation] calibration_period`, default 1963-1992; gauges with ten
        years or more; a set without such gauges keeps its objective). The best seed becomes the set's `params`
        (with `params-source.txt`). No validation-period data enters the choice. Runs go `--threads` at a time
        (one thread and about 1.7 GB each) in `seed-selection/`, whose series are deleted after scoring."""
        if self.calibrated("seeds"):
            return
        import re
        import statistics
        v = self.config.get("validation", {})
        period = v.get("calibration_period", "1963-1992").replace("-", "_")
        settings = self.region["lithology_settings"]
        table = self.donors()
        with open(table, newline="") as handle:
            rows = list(csv.DictReader(handle))
        work = self.dir / "seed-selection"
        work.mkdir(exist_ok=True)

        def seed_objectives(folder: pathlib.Path) -> dict:
            found = {}
            for log in sorted(folder.glob("seed-*/log.txt")):
                m = re.findall(r"objective \S+: ([-\d.]+)", log.read_text())
                if m and (log.parent / "params.txt").exists():
                    found[int(log.parent.name.split("-")[1])] = float(m[-1])
            return found

        def command(donors: pathlib.Path, out: pathlib.Path) -> list:
            args = [a if a != table else donors for a in self.common_args()]
            return [CLI, "country", "run", self.units(), *args, "--aquifer-table", settings["aquifer_table"],
                    "--unit-donors", self.units() / "unit_donors.csv",
                    "--boundaries", self.dir / "boundaries/boundaries.csv", "--gauges", self.dir / "gauges.csv",
                    "--periods", period.replace("_", "-"), "--area-tolerance", v.get("area_tolerance", 0.2),
                    *self.glacier_args(), *self.waterbody_args(), "--out", out]

        runs, candidates = [], {}
        for r in rows:
            folder = ROOT / pathlib.Path(r["params"]).parent
            objectives = seed_objectives(folder)
            candidates[r["name"]] = (folder, objectives)
            for seed in objectives:
                out = work / f"{r['name']}-seed-{seed}"
                if not self.force and (out / "validation.csv").exists():
                    continue
                alt = work / f"{r['name']}-seed-{seed}.donors.csv"
                with open(alt, "w", newline="") as handle:
                    writer = csv.DictWriter(handle, fieldnames=list(rows[0].keys()))
                    writer.writeheader()
                    for x in rows:
                        writer.writerow({**x, "params": folder / f"seed-{seed}/params.txt"} if x is r else x)
                runs.append(command(alt, out))
        br.run_parallel(runs, max(1, self.threads))
        for f in work.glob("*/gauges_sim.f32"):
            f.unlink()

        def served(run: pathlib.Path, name: str) -> list:
            return [float(x[f"kge_{period}"]) for x in csv.DictReader(open(run / "validation.csv"))
                    if x["donor"] == name and x[f"kge_{period}"] != "NaN" and int(x[f"days_{period}"]) >= 3650]

        for r in rows:
            folder, objectives = candidates[r["name"]]
            if not objectives:
                continue
            scores = {}
            for seed, objective in objectives.items():
                kge = served(work / f"{r['name']}-seed-{seed}", r["name"])
                skill = statistics.median(kge) if kge else None
                scores[seed] = (0.5 * (objective + skill) if kge else objective, objective, skill, len(kge))
            best = max(scores, key=lambda s: scores[s][0])
            br.shutil.copyfile(folder / f"seed-{best}/params.txt", ROOT / r["params"])
            text = ", ".join(f"seed-{s} {o:.4f} / {'-' if k is None else f'{k:.3f}'} ({n} gauges) -> {sc:.4f}"
                             for s, (sc, o, k, n) in sorted(scores.items()))
            (folder / "params-source.txt").write_text(
                f"params.txt = seed-{best}/params.txt (best of 0.5 * (calibration objective + median "
                f"{period.replace('_', '-')} KGE of the served country gauges): {text})\n")
            print(f"{r['name']}: seed {best} ({text})")

    def sets(self):
        """Regional adjustment to the gauges (docs/modules/country.md, 1.3): the parameter set of every unit
        (pipeline/parameter_sets.py) and the factor on its precipitation (pipeline/precipitation_factors.py), both from the
        calibration period alone. Every set and every further seed of it runs once on the whole country
        (`parameter-sets/runs/<set>/`; `--threads` at a time; a network with `[regionalisation] runs_from` takes the
        runs of that country); the factors take `[regionalisation] rounds` runs. Writes the committed tables
        `[regionalisation] sets` and `precipitation_factors`; the steps regionalise, validate and display read them.
        With the flood form (`[peaks]`) the choice is that of `country_peaks.choose_sets`, into the tables of `[peaks]`."""
        peaks = self.peaks()
        reg = {**self.config.get("regionalisation", {}), **({k: peaks[k] for k in ("sets", "precipitation_factors")} if peaks else {})}
        if "sets" not in reg or "precipitation_factors" not in reg:
            print("no [regionalisation] sets and precipitation_factors: skipped")
            return
        targets = {k: ROOT / reg[k].replace("{name}", self.name) for k in ("sets", "precipitation_factors")}
        if not self.force and all(t.exists() for t in targets.values()):
            print("the regional tables exist (--force fits them again)")
            return
        for t in targets.values():
            t.parent.mkdir(parents=True, exist_ok=True)
            t.unlink(missing_ok=True)
        v = self.config.get("validation", {})
        period = v.get("calibration_period", "1963-1992").replace("-", "_")
        settings = self.region["lithology_settings"]
        work = self.dir / "parameter-sets"
        pool = self.donors(every_seed=True)
        exclude = ",".join(str(x["gauge"]) for x in reg.get("exclude", []))

        def command(donors: pathlib.Path, unit_donors: pathlib.Path, out: pathlib.Path, *extra) -> list:
            args = [donors if a == self.dir / "donors.csv" else a for a in self.common_args()]
            return [CLI, "country", "run", self.units(), *args, "--aquifer-table", settings["aquifer_table"],
                    "--unit-donors", unit_donors, "--boundaries", self.dir / "boundaries/boundaries.csv",
                    "--gauges", self.dir / "gauges.csv", "--periods", v.get("periods", "1963-1992,1993-2023"),
                    "--area-tolerance", v.get("area_tolerance", 0.2), *self.glacier_args(), *self.waterbody_args(),
                    *self.bands_args(), *extra, "--out", out]

        self.regionalise(by_similarity=True)
        similar = work / "similar.csv"
        br.shutil.copyfile(self.units() / "unit_donors.csv", similar)
        with open(similar, newline="") as handle:
            units = [r["unit"] for r in csv.DictReader(handle)]
        places = []
        if peaks:
            with open(pool, newline="") as handle:
                country_peaks.choose_sets(self, peaks, command, list(csv.DictReader(handle)), similar, exclude, targets["sets"])
        elif reg.get("runs_from", self.name) != self.name:
            runs_dir = ROOT / "data/processed" / reg["runs_from"] / "parameter-sets/runs"
            br.run(*command(self.donors(), similar, work / "similar"))
            places = ["--places", work / "similar/validation.csv"]
        else:
            runs_dir, runs = work / "runs", []
            with open(pool, newline="") as handle:
                names = [r["name"] for r in csv.DictReader(handle) if (ROOT / r["params"]).exists()]
            for name in names:
                out = runs_dir / name
                if not self.force and (out / "validation.csv").exists():
                    continue
                out.mkdir(parents=True, exist_ok=True)
                with open(out / "unit_donors.csv", "w", newline="") as handle:
                    csv.writer(handle).writerows([["unit", "donor"], *([u, name] for u in units)])
                runs.append(command(pool, out / "unit_donors.csv", out))
            br.run_parallel(runs, max(1, self.threads))
            for f in runs_dir.glob("*/*.f32"):
                f.unlink()
        if not peaks:
            br.python("parameter_sets.py", self.units(), "--runs", runs_dir, "--similar", similar, *places, "--period", period,
                      "--exclude", exclude, "--out", targets["sets"])
        self.regionalise()
        factors = None
        for k in range(int(reg.get("rounds", 1)) + 1):
            out = work / f"round-{k}"
            br.run(*command(self.donors(), self.units() / "unit_donors.csv", out,
                            *(["--precipitation-factors", factors] if factors else [])))
            if k == int(reg.get("rounds", 1)):
                break
            fitted = work / f"factors-{k + 1}.csv"
            br.python("precipitation_factors.py", self.units(), "--validation", out / "validation.csv",
                      "--gauges", self.dir / "gauges.csv", *(["--previous", factors] if factors else []),
                      "--donors", self.donors(), "--unit-donors", self.units() / "unit_donors.csv", "--period", period,
                      "--exclude", exclude, "--out", fitted)
            factors = fitted
        br.shutil.copyfile(factors, targets["precipitation_factors"])

    def validate(self):
        v = self.config.get("validation", {})
        settings = self.region["lithology_settings"]
        br.run(CLI, "country", "run", self.units(), *self.common_args(),
               "--aquifer-table", settings["aquifer_table"], "--unit-donors", self.units() / "unit_donors.csv",
               "--boundaries", self.dir / "boundaries/boundaries.csv", "--gauges", self.dir / "gauges.csv",
               "--periods", v.get("periods", "1963-1992,1993-2023"),
               "--area-tolerance", v.get("area_tolerance", 0.2), *self.glacier_args(), *self.waterbody_args(),
               *self.precipitation_args(), *self.bands_args(), "--out", self.dir / v.get("folder", "validation"))

    def waterbody_args(self) -> list:
        """The lakes and reservoirs of the `waterbodies` step for the country runs (validate, seeds), placed from their
        construction year as in the game; none before that step has run or with `[waterbodies] enabled = false`."""
        table = self.dir / "waterbodies/waterbodies.csv"
        if not self.config.get("waterbodies", {}).get("enabled", True) or not table.exists():
            return []
        tunnels = self.dir / "supply/diversions.csv"
        return ["--waterbodies", table, *(["--diversions", tunnels] if tunnels.exists() else [])]

    def glacier_args(self) -> list:
        bands = self.glacier_bands()
        if bands is None:
            return []
        return ["--glaciers", bands, "--glacier-donor", self.config["glaciers"]["donor"]]

    def energy(self):
        """Wind and PV per unit, the national capacity and the hourly wind of the states (build_region.energy_tables,
        opt-in); put into an existing package, whose flood record is shipped again."""
        country = self.config["country"]
        br.energy_tables(self.dir, self.units(), self.region, self.force, national=True, region_name=country)
        out = self.out or ROOT / "data/export" / self.name
        if self.with_energy() and (out / br.MANIFEST).exists() and br.install_energy(out, self.dir):
            br.ship_flood_record(out, country)

    def with_energy(self) -> bool:
        """Whether the country opted in to the energy tables (`[sources] energy` in region.toml or `--energy`)."""
        return "energy" in self.region["sources"]

    def population(self):
        """Population per cell (GHS-POP scaled to the municipal censuses, population.rs) and the demand tables of
        the package years (`upstream-cli demand`), as for a catchment (build_region.py, step population)."""
        if self.region["sources"].get("population") != "ghsl-statistik-austria":
            raise SystemExit("only GHS-POP with Statistik Austria municipal totals is implemented")
        raw = ROOT / "data/raw/population"
        br.python("population_download.py", raw)
        if self.missing("population/population.json"):
            br.python("export_population.py", raw, self.dir / "grid/dem", self.dir / "population")
        rerun = self.population_abroad()
        out = self.dir / f"population/{self.units().name}"
        water_use = ROOT / "regions" / self.config["country"] / "water_use.toml"
        for year in self.config.get("population", {}).get("demand_years", [1951, 1971, 1991, 2011, 2023]):
            if self.force or rerun or not (out / f"demand-{year}.csv").exists():
                br.run(CLI, "demand", self.units(), "--population", self.dir / "population", "--water-use", water_use,
                       "--year", year, "--out", out)

    def population_abroad(self) -> bool:
        """Municipalities abroad on the population grid (pipeline/population_abroad.py, docs/research/foreign-population.md):
        with `regions/<country>/population_abroad.toml`, the LAU 2021 municipalities on the foreign cells and their census
        series, so the demand tables and the towns abroad are scaled to municipal totals as at home. Bavarian groups need
        the 1950 and 1987 censuses of Heft 451 (bavaria_heft451.py, OCR of the scan, cached in population/abroad/).
        Runs when the zone table has no `country` column yet (a fresh export_population) or with --force; returns True
        when it ran (the demand tables are then rewritten)."""
        config = ROOT / "regions" / self.config["country"] / "population_abroad.toml"
        zones = self.dir / "population/zones.csv"
        if not config.exists():
            return False
        with open(zones, encoding="utf-8") as f:
            done = "country" in f.readline().strip().split(",")
        if done and not self.force:
            return False
        raw = ROOT / "data/raw"
        groups = tomllib.loads(config.read_text())["group"]
        extra = []
        if any(g["method"] == "bavaria" or g.get("index", "").startswith("bavaria:") for g in groups):
            heft = self.dir / "population/abroad/heft451.csv"
            if self.force or not heft.exists():
                br.python("bavaria_heft451.py", raw, heft)
            extra = ["--heft451", heft]
        br.python("population_abroad.py", raw, self.dir / "population", config, self.dir / "grid/country", *extra)
        return True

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
        `[climate] patterns_from` (a stand-in), else fitted over the country's box (`climate_patterns_fit`)."""
        donor = self.config["climate"].get("patterns_from")
        if not donor:
            self.climate_patterns_fit()
            return
        source = ROOT / "data/processed" / donor / "climate"
        out = self.dir / "climate"
        out.mkdir(parents=True, exist_ok=True)
        for name in ("patterns.csv", "patterns-monthly.csv", "patterns-monthly-cordex.csv"):
            if (source / name).exists() and (self.force or not (out / name).exists()):
                br.shutil.copyfile(source / name, out / name)
        (out / "patterns-source.txt").write_text(f"copied from {br.repo_path(source)} (stand-in for the country)\n")

    def weather(self):
        """Weather generator trained on the country forcing (docs/modules/weather-generator.md). With `[weather]
        downscale_from = "<country folder>"` (a coarser network of the same domain) the generator of that folder is
        linked and `upstream-cli weather downscale` fits the change factors to this network's units
        (`weather/downscale.csv`, docs/modules/weather-generator.md, "Finer networks"): the fit of a generator grows
        with the square of the units in memory."""
        coarse = self.config.get("weather", {}).get("downscale_from")
        if coarse:
            source = ROOT / "data/processed" / coarse
            generator = source / "weather/generator.bin"
            if not generator.exists():
                raise SystemExit(f"weather: {generator} is missing (run the weather step of {coarse} first)")
            target = self.dir / "weather/generator.bin"
            target.parent.mkdir(parents=True, exist_ok=True)
            if not target.exists():
                target.symlink_to(generator.resolve())
            parent_units = sorted(source.glob("units-*/labels.bin"))
            if len(parent_units) != 1:
                raise SystemExit(f"weather: {source} must hold exactly one units folder")
            if self.missing("weather/downscale.csv"):
                br.run(CLI, "weather", "downscale", self.units() / "forcing", "--labels", self.units() / "labels.bin",
                       "--parent-forcing", parent_units[0].parent / "forcing", "--parent-labels", parent_units[0],
                       "--out", self.dir / "weather/downscale.csv")
            return
        if self.missing("weather/generator.bin") and self.missing("weather/params.txt"):
            rank = self.config.get("weather", {}).get("residual_rank", 0)
            # The parallel fit on `--threads` cores (default 1).
            br.run(CLI, "weather", "fit", self.units() / "forcing", "--out", self.dir / "weather",
                   "--residual-rank", str(rank), "--threads", str(max(1, self.threads)))

    def display_sites(self, out: pathlib.Path, params: pathlib.Path):
        """Settlements and industry of the map, as build_region.py's display_sites with the region's display table.
        With `[display] sites_abroad`, the place names (GeoNames) and the non-residential built-up surface (GHSL) that
        name the towns and place the industrial estates abroad (pipeline/sites_abroad.py, docs/modules/sites.md)."""
        population = self.dir / "population/population.json"
        if not population.exists():
            return
        if self.config.get("display", {}).get("sites_abroad") and (
                self.force or self.missing("population/places.csv", "population/nres.json")):
            br.python("sites_abroad.py", ROOT / "data/raw", population)
        candidates = self.dir / "sites/industry-candidates.csv"
        history_args, history_export = br.site_history(self.config["country"], self.dir)
        eprtr = br.eprtr_for_sites(self.region)
        if self.force or not br.candidates_current(candidates, history_args, eprtr):
            args = [population, candidates, *history_args]
            corine = [ROOT / "data/raw/corine-at" / f"x{y}" for y in self.region.get("landcover", {}).get("change_years", [])]
            corine = [str(c) for c in corine if c.is_dir()]
            if corine:
                args += ["--corine", ",".join(corine)]
            plants = ROOT / "data/raw/hydrowaste/v10/HydroWASTE_v10.csv"
            q = self.region.get("quality", {})
            if self.region["sources"].get("wastewater_plants") == "hydrowaste" and plants.exists():
                args += ["--hydrowaste", plants, "--country", q["hydrowaste_iso3"]]
            if eprtr is not None:
                args += ["--eprtr", eprtr]
            br.python("industry_download.py", *args)
        br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_sites", "--",
               "--catchment", self.dir, "--out", out, "--params", params, "--industry", candidates, *history_export,
               *(["--eprtr", eprtr] if eprtr is not None else []))

    def outlet_discharge(self):
        """Observed discharge at the package outlet (the main exit) as discharge.csv, if the region names a gauge for it
        (`[display] outlet_hzb`), else an empty series; read by the irrigation run and the package."""
        target = self.dir / "discharge.csv"
        hzb = self.config.get("display", {}).get("outlet_hzb")
        if hzb:
            target.write_text(self.gauge_series(hzb).read_text())
        elif not target.exists():
            target.write_text("date,q_m3s\n")

    def display(self):
        d = self.config.get("display", {})
        out = self.out or ROOT / "data/export" / self.name
        out.mkdir(parents=True, exist_ok=True)
        (out / br.MANIFEST).unlink(missing_ok=True)
        units = self.units()
        catchment = self.dir / "display/catchment"
        br.python("labels_to_catchment.py", self.dir / "dem.tif", units / "labels", units / "units.csv", catchment,
                  "--band-width", d.get("band_width_m", 300))
        started = br.time.time()
        br.python("terrain_export.py", self.dir / "dem.tif", catchment, out, "--block", d.get("block", 5),
                  "--margin-cells", d.get("margin_cells", 4), "--river-km2", d.get("river_km2", 150))
        border_inputs = br.display_borders(out, self.region)
        terrain_outputs = br.files_written_since(out, started)
        self.outlet_discharge()
        settings = self.region["lithology_settings"]
        blocks = self.config["grid"]["unit_blocks"]
        br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_package", "--",
               "--catchment", self.dir, "--karst-table", settings["karst_table"], "--aquifer-table",
               settings["aquifer_table"], *self.percolation_args(), *self.precipitation_args(), *self.bands_args(),
               "--units", blocks, "--out", out)
        water_use = ROOT / "regions" / self.config["country"] / "water_use.toml"
        self.works_water()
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
            # Peat soils of the wetland layer (GLWD v2 peatland classes, docs/modules/land-levers.md).
            peat = self.dir / f"peat/{units.name}/peat.csv"
            if peat.exists():
                landscape += ["--wetland-peat", peat]
        bands = self.glacier_bands()
        if bands is not None and bands.exists():
            landscape += ["--glacier-bands", bands]
        landscape += self.landscape_tables()
        br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_landscape", "--",
               "--catchment", self.dir, "--units", blocks, "--out", out, *landscape)
        self.display_sites(out, ROOT / d.get("sites_params", "regions/common/sites.toml"))
        inputs = [ROOT / "regions" / self.config["country"] / "country.toml",
                  ROOT / "regions" / self.config["country"] / "region.toml", self.dir / "dem.tif",
                  units / "labels.bin", units / "units.csv", *border_inputs]
        br.record_display(out, ROOT / "regions" / self.config["country"] / "country.toml", inputs, terrain_outputs)
        table = self.dir / "flood" / units.name / "exposure.csv"
        if table.exists():
            br.install_flood_maps(out, table, self.config["country"])
        if self.with_energy():
            br.install_energy(out, self.dir)
        if self.with_economy():
            br.install_economy(out, self.config["country"])
        if self.with_transport():
            br.install_transport(out, self.config["country"])
        if self.with_avalanche():
            self.install_avalanche(out)
        # Limit and warning level of the groundwater in the irrigated units, from a campaign on the finished package.
        settings = ROOT / "regions" / self.config["country"] / "irrigation.toml"
        if ((out / "demand").exists() and (out / "landscape/irrigation").exists()
                and "restriction" in tomllib.loads(settings.read_text(encoding="utf-8"))):
            br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_well_limits", "--",
                   "--out", out, "--regions", ROOT / "regions", "--region", self.config["country"])
        # The flood record ships with the package, written last (as build_region.py display): its key covers every
        # package file (sim/upstream-godot/src/flood_cache.rs); the game only reads it.
        if (out / "demand").exists():
            br.run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_flood_cache", "--",
                   "--out", out, "--regions", ROOT / "regions", "--region", self.config["country"])

    def economy(self):
        """Tables of the economic model (build_region.install_economy), put into an existing package."""
        out = self.out or ROOT / "data/export" / self.name
        if self.with_economy() and (out / br.MANIFEST).exists():
            br.install_economy(out, self.config["country"], self.force)

    def transport(self):
        """Tables of the transport links (build_region.install_transport), put into an existing package."""
        out = self.out or ROOT / "data/export" / self.name
        if self.with_transport() and (out / br.MANIFEST).exists():
            br.install_transport(out, self.config["country"])

    def avalanche(self):
        """Tables of the avalanche model (build_region.install_avalanche), put into an existing package."""
        out = self.out or ROOT / "data/export" / self.name
        if self.with_avalanche() and (out / br.MANIFEST).exists():
            self.install_avalanche(out)

    def install_avalanche(self, out: pathlib.Path):
        br.install_avalanche(out, self.config["country"], self.units(), self.dir / "era5land-raw", self.dir / "avalanche")

    def with_avalanche(self) -> bool:
        """Whether the package gets the tables of the avalanche model: when the danger levels are switched on (`avalanche.toml` of the region) and
        the raw data are there, or when asked for (`[sources] avalanche` in region.toml, `--avalanche`)."""
        if "avalanche" in self.region["sources"]:
            return True
        if not br.avalanche_enabled(ROOT / "regions" / self.config["country"]):
            return False
        if (ROOT / "data/raw/eaws-regions").exists() and (self.dir / "era5land-raw").exists():
            return True
        print("avalanche: no data/raw/eaws-regions or no hourly reanalysis, the package gets no danger levels (docs/modules/avalanche.md)")
        return False

    def with_transport(self) -> bool:
        """Whether the package gets the transport links: with the economic model, when its rules want them (`couplings.transport`), the
        region has a transport.toml and the raw data are there, or when asked for (`[sources] transport` in region.toml, `--transport`)."""
        if "transport" in self.region["sources"]:
            return True
        if not br.transport_enabled(ROOT / "regions" / self.config["country"]) or not self.with_economy():
            return False
        if all((ROOT / "data/raw" / f"transport-{k}").exists() for k in ("gip", "eurostat", "comext")):
            return True
        print("transport: no data/raw/transport-*, the package gets no transport links (pipeline/transport_download.py)")
        return False

    def with_economy(self) -> bool:
        """Whether the package gets the tables of the economic model: when its rules enable it (economy2.toml) and its raw
        data or converted inputs are there, or when asked for (`[sources] economy` in region.toml, `--economy`)."""
        if "economy" in self.region["sources"]:
            return True
        country = self.config["country"]
        if not br.economy_enabled(ROOT / "regions" / country):
            return False
        ready = (ROOT / "data/processed" / country / "economy/inputs/firms.csv", ROOT / "data/raw/economy-eurostat")
        if any(p.exists() for p in ready):
            return True
        print("economy: no data/raw/economy-eurostat, the package gets no economic model (pipeline/economy_download.py)")
        return False

    # --- landscape layers of the catchment packages (docs/modules/country.md, section 5) -----------------------

    def layers(self):
        """The attributes of a catchment (build_region.Catchment) that its landcover, moisture, waterbodies, loads,
        irrigation and climate_patterns steps read, for running those steps on the country's units: one unit set, the
        country's box. Everything else they need comes from the region (region.toml) and the network files."""
        import types
        blocks = self.config["grid"]["unit_blocks"]
        adapter = types.SimpleNamespace(
            dir=self.dir, force=self.force, country=self.region, name=self.name, missing=self.missing,
            config={"bbox": self.config["bbox"], "country": self.config["country"],
                    "grid": {"unit_blocks": [blocks]}, "calibration": {"units": blocks},
                    "waterbodies": {"enabled": self.config.get("waterbodies", {}).get("enabled", True)}})
        # No donor raster window: the country grid is the largest grid of the region.
        adapter.window = lambda folder, name: None
        adapter.bbox = self.bbox
        return adapter

    def flood(self):
        """Flood maps per unit (build_region.py flood): the table of the country's units; put into an existing package,
        whose flood record is shipped again."""
        table = br.flood_exposure(self.dir, self.units(), self.config["country"], self.force)
        out = self.out or ROOT / "data/export" / self.name
        if table is not None and (out / br.MANIFEST).exists():
            br.install_flood_maps(out, table, self.config["country"])
            br.ship_flood_record(out, self.config["country"])

    def landcover(self):
        """Land-cover rasters on the country grid and the class shares per unit and year (build_region.py landcover).
        CORINE of Austria ends at the border: units abroad keep their present WorldCover mix through the survey years
        and change with HILDA+ before them (`landcover::history::compose` adds only the change of a dataset)."""
        br.Catchment.landcover(self.layers())

    def moisture(self):
        """UTrack moisture-recycling links of the 1 degree cells that hold the units (build_region.py moisture)."""
        br.Catchment.moisture(self.layers())

    def waterbodies(self):
        """Lakes and reservoirs of the country's box snapped to the units (build_region.py waterbodies)."""
        br.Catchment.waterbodies(self.layers())

    def sediment(self):
        """Soil erosion factors of the units, the lithology supply factors and the boundary-inflow ratings
        (build_region.py sediment; docs/modules/sediment.md)."""
        br.Catchment.sediment(self.layers())

    def hydropower(self):
        """Hydropower plants of the country's plant databases snapped to the units (build_region.py hydropower)."""
        br.Catchment.hydropower(self.layers())

    def ecology(self):
        """Barrier survey per unit of the country's units (build_region.py ecology)."""
        br.Catchment.ecology(self.layers())

    def loads(self):
        """Inputs of the water-quality sources as for a catchment (build_region.py loads), with two country specifics:
        the land use is counted on the WorldCover raster of the landcover step (a 10 m window of the whole country does
        not fit in memory; the raster holds the same nearest-neighbour sample), and the wastewater plants of every
        country in `[layers] plant_countries` are kept, so the foreign headwaters of the domain have their plants too."""
        src, q = self.region["sources"], self.region.get("quality", {})
        labels = self.units() / "labels"
        out = self.dir / "loads"
        if src.get("landuse") == "esa-worldcover" and self.missing("loads/landuse-units.csv"):
            year = self.region["landcover"]["present_year"]
            raster = self.dir / f"landcover/esa-worldcover-{year}"
            if not raster.with_suffix(".bin").exists():
                raise SystemExit(f"loads: run the landcover step first ({raster}.bin is missing)")
            br.python("loads_landuse_worldcover.py", ROOT / "data/raw/worldcover", labels, out / "landuse-units.csv",
                      "--raster", raster)
        countries = self.config.get("layers", {}).get("plant_countries", [q.get("hydrowaste_iso3", "")])
        plants = ROOT / "data/raw/hydrowaste/v10/HydroWASTE_v10.csv"
        if src.get("wastewater_plants") == "hydrowaste" and plants.exists() and self.missing("loads/plants.csv"):
            # Outfalls snapped to their receiving river on the network (the 200 m routing of the flat valleys can put
            # them into a side catchment, which small units no longer absorb).
            br.python("loads_plants_hydrowaste.py", plants, labels, out / "plants.csv", "--country", ",".join(countries),
                      "--upstream", self.units() / "upstream_km2.bin", "--gauges", self.dir / "gauges.csv")
        br.Catchment.loads(self.layers())

    def parcel_tiles(self, year: str) -> list[pathlib.Path]:
        """INVEKOS field parcels of the country in tiles of `[layers] parcel_tile_deg` degrees (only tiles that hold
        country cells), downloaded in parallel; the service pages through a box, and one box for the whole country would
        hold millions of features in memory, and the service slows down with the depth of the page (about 0.2 s for the
        first page, 10 s at 20,000 parcels): small tiles keep every page shallow. A parcel on a tile edge is in both
        tiles (same class, drawn twice)."""
        import concurrent.futures

        import numpy as np
        from pyproj import Transformer
        size = self.config.get("layers", {}).get("parcel_tile_deg", 0.5)
        grid = json.loads((self.dir / "grid/country.json").read_text())
        mask = np.fromfile(self.dir / "grid/country.bin", dtype=np.uint8).reshape(grid["rows"], grid["cols"])
        rows, cols = np.nonzero(mask[::10, ::10])
        x0, dx, _, y0, _, dy = grid["transform"]
        lon, lat = Transformer.from_crs(grid["crs"], 4326, always_xy=True).transform(
            x0 + (cols * 10 + 0.5) * dx, y0 + (rows * 10 + 0.5) * dy)
        tiles = sorted({(int(np.floor(a / size)), int(np.floor(b / size))) for a, b in zip(lat, lon)})
        folder = ROOT / "data/raw/invekos" / f"{self.name}-{year}-{size:g}deg"
        jobs = []
        for i, j in tiles:
            target = folder / f"{i * size:.2f}_{j * size:.2f}.geojson"
            box = f"{i * size},{j * size},{(i + 1) * size},{(j + 1) * size}"
            jobs.append((target, box))
        todo = [(t, b) for t, b in jobs if not t.exists()]
        print(f"irrigation: {len(jobs)} parcel tiles of {size} degrees, {len(todo)} to download", flush=True)
        with concurrent.futures.ThreadPoolExecutor(self.config.get("layers", {}).get("parcel_workers", 4)) as pool:
            list(pool.map(lambda tb: br.python("invekos_download.py", tb[0], "--bbox", tb[1], "--year", year), todo))
        return [t for t, _ in jobs]

    def parcel_parquet(self, url: str) -> pathlib.Path:
        """The field parcels of the whole country from one GeoParquet file (`[layers] parcels_parquet`, the fiboa
        copy of the INVEKOS layer), converted to a GeoPackage with the crop-use column (`invekos_fiboa.py`)."""
        raw = ROOT / "data/raw/invekos/fiboa"
        source = raw / pathlib.Path(url).name
        if not source.exists():
            raw.mkdir(parents=True, exist_ok=True)
            br.run("curl", "-sSL", "-m", "7200", "-o", source, url)
        target = source.with_suffix(".gpkg")
        if not target.exists():
            br.run("uv", "run", "-q", "--project", "pipeline", "--with", "pyarrow", "python", "-I",
                   "pipeline/invekos_fiboa.py", source, target)
        return target

    def irrigation(self):
        """Crop classes of the field parcels on the country grid and the FAO-56 irrigation demand of the units
        (build_region.py irrigation): parcels from `parcel_tiles`, rasterised together, then `upstream-cli irrigation
        units` for the run years of the region; its totals are compared with the national statistics in
        docs/validation.md."""
        source = self.region["sources"].get("crops")
        if source is None:
            print("no crop source in region.toml: irrigation step skipped")
            return
        if source != "invekos":
            raise SystemExit("only INVEKOS field parcels are implemented as crop source")
        s = self.region["irrigation_settings"]
        out = self.dir / "irrigation"
        if self.missing("irrigation/crops.bin"):
            layers = self.config.get("layers", {})
            if "parcels_parquet" in layers:
                files = [self.parcel_parquet(layers["parcels_parquet"])]
            else:
                files = self.parcel_tiles(s["parcel_year"])
            br.python("rasterize_crops.py", files[0], self.dir / "grid/dem", out / "crops",
                      *[a for f in files[1:] for a in ("--more", f)])
        units = self.units()
        y0, y1 = s["run_years"]
        districts = []
        if "districts" in s:
            # Always written: it takes seconds and follows two tables of the region.
            br.python("irrigation_districts.py", ROOT / s["districts"], ROOT / s["region_table"], out / "crops",
                      self.dir / "population/zones.bin", units / "labels.bin", out / "unit_scale.csv",
                      *(["--bodies", ROOT / s["bodies"], "--body-map", ROOT / s["body_map"]] if "bodies" in s else []),
                      *(["--zones", ROOT / s["zones"]] if "zones" in s else []))
            districts = ["--irrigable", out / "unit_scale.csv"]
        if self.missing("irrigation/irrigation-units.csv"):
            self.outlet_discharge()
            br.run(CLI, "irrigation", "units", units, units / "forcing", self.dir / "discharge.csv", "0",
                   "--latitude-raster", self.dir / "grid/dem_lat.bin", "--crops", ROOT / s["crop_table"],
                   "--table", ROOT / s["region_table"], "--crop-raster", out / "crops", "--from", y0, "--to", y1,
                   "--out", out, *districts)

    def works_water(self):
        """Own water of industry and power stations by unit (`works/works.csv`, from `regions/<country>/works_water.toml`);
        export_demand puts it into the package (docs/modules/water-use.md, Works)."""
        region = ROOT / "regions" / self.config["country"]
        people = self.dir / "population" / self.units().name
        demand, zones = (sorted(people.glob(f"{k}-*.csv")) for k in ("demand", "unit-zones"))
        if (region / "works_water.toml").exists() and demand and zones:
            br.python("works_water.py", region / "works_water.toml", region / "industry_history.csv", self.units(), demand[-1],
                      zones[-1], self.dir / "works/works.csv")

    def supply(self):
        """Existing supply lines of the region (`regions/<country>/supply.toml`, for example the Vienna spring water
        mains) placed on the units (`supply/transfers.csv`); export_demand puts them into the package and the game
        links them from their year (docs/modules/country.md, section 6)."""
        table = ROOT / "regions" / self.config["country"] / "supply.toml"
        if not table.exists():
            print("supply: the region has no supply.toml, no supply lines")
            return
        bodies = self.dir / "waterbodies/waterbodies.csv"
        # Residents per unit and municipality of the latest year (step population).
        residents = sorted((self.dir / "population" / self.units().name).glob("unit-zones-*.csv"))
        br.python("supply_transfers.py", table, self.units(), self.dir / "supply/transfers.csv",
                  "--lithology", self.dir / "grid/lithology",
                  "--karst-table", ROOT / self.region["lithology_settings"]["karst_table"],
                  *(["--waterbodies", bodies] if bodies.exists() else []),
                  *(["--unit-zones", residents[-1]] if residents else []))
        small = table.with_name("small_supplies.csv")
        if small.exists() and residents:
            br.python("small_supplies.py", small, residents[-1], self.dir / "supply/small_supplies.csv")

    def climate_patterns_fit(self):
        """Pattern scaling fitted over the country's box, as for a catchment (build_region.py climate_patterns): the
        CMIP6 daily models of the widened box, the monthly 15-model ensemble and, with `precipitation_source =
        "euro-cordex"`, the total precipitation of the regional models. The regional cut-outs go to a folder of their
        own (`[climate] cordex_raw`, default data/raw/euro-cordex-<name>), since a cut-out holds only the cells of its
        box. Patterns copied from a
        catchment by an earlier `patterns_from` are replaced."""
        out = self.dir / "climate"
        source = out / "patterns-source.txt"
        if source.exists() and source.read_text().startswith("copied"):
            for name in ("patterns.csv", "patterns-monthly.csv", "patterns-monthly-cordex.csv", "patterns-source.txt"):
                (out / name).unlink(missing_ok=True)
        adapter = self.layers()
        adapter.cordex_raw = ROOT / self.config["climate"].get("cordex_raw", f"data/raw/euro-cordex-{self.name}")
        adapter.regional_patterns_from_donor = lambda donor, o: br.Catchment.regional_patterns_from_donor(adapter, donor, o)
        adapter.climate_patterns_regional = lambda cfg, o: br.Catchment.climate_patterns_regional(adapter, cfg, o)
        br.Catchment.climate_patterns(adapter)

    def landscape_tables(self) -> list:
        """Region tables of the landscape components for export_landscape, as build_region.py display_landscape passes
        them (land-cover classes and CO2, quality coefficients, irrigation crops and methods); a component whose
        processed inputs are missing is skipped by the exporter."""
        args = []
        landcover = self.region.get("landcover", {})
        if "table" in landcover:
            args += ["--landcover-table", ROOT / landcover["table"]]
        co2 = ROOT / "regions/common/co2_observed.csv"
        if co2.exists():
            args += ["--co2", co2]
        quality = self.region.get("quality", {})
        if "table" in quality:
            args += ["--quality-common", ROOT / "regions/common/quality.toml", "--quality-region", ROOT / quality["table"]]
        irrigation = self.region.get("irrigation_settings", {})
        if "crop_table" in irrigation:
            args += ["--irrigation-crops", ROOT / irrigation["crop_table"],
                     "--irrigation-region", ROOT / irrigation["region_table"]]
        if (self.dir / f"sediment/{self.units().name}/units.csv").exists():
            args += ["--sediment-params", ROOT / self.region.get("sediment", {}).get("table", "regions/common/sediment.toml")]
        return args


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("--steps", default=",".join(STEPS))
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--zone", help="step zones: calibrate only this zone")
    parser.add_argument("--seed", type=int, help="step zones: run only this seed (no selection)")
    parser.add_argument("--select", action="store_true", help="step zones: only select the best finished seed")
    parser.add_argument("--out", type=pathlib.Path,
                        help="package directory of the display step (default data/export/<name>)")
    parser.add_argument("--threads", type=int, default=1,
                        help="steps zones, seeds and weather: threads of the step, shared by the runs (default 1: "
                             "sequential)")
    parser.add_argument("--batch", type=int,
                        help="step zones: DDS candidates in flight per run (default: the threads per run)")
    parser.add_argument("--validation-folder",
                        help="step validate: output folder in data/processed/<name>/ (default [validation] folder, "
                             "else validation)")
    parser.add_argument("--energy", metavar="SOURCE",
                        help="opt in to the energy tables of the hourly electricity balance (osm-boku-eurostat) without "
                             "[sources] energy in region.toml: steps energy and display")
    parser.add_argument("--economy", metavar="SOURCE",
                        help="opt in to the tables of the economic model (eurostat-figaro) without [sources] economy in "
                             "region.toml: steps economy and display")
    parser.add_argument("--transport", metavar="SOURCE",
                        help="opt in to the tables of the transport links (gip-eurostat) without [sources] transport in "
                             "region.toml: steps transport and display")
    parser.add_argument("--avalanche", metavar="SOURCE",
                        help="build the tables of the avalanche model (eaws-wlv) even when regions/<region>/avalanche.toml "
                             "has the danger levels off: steps avalanche and display")
    args = parser.parse_args()
    country = Country(args.config, args.force)
    if args.energy:
        country.region["sources"]["energy"] = args.energy
    if args.economy:
        country.region["sources"]["economy"] = args.economy
    if args.transport:
        country.region["sources"]["transport"] = args.transport
    if args.avalanche:
        country.region["sources"]["avalanche"] = args.avalanche
    country.only_zone, country.only_seed, country.select_only = args.zone, args.seed, args.select
    country.threads, country.batch = args.threads, args.batch
    if args.validation_folder:
        country.config.setdefault("validation", {})["folder"] = args.validation_folder
    if args.out:
        country.out = pathlib.Path(br.os.path.abspath(args.out))
    steps = args.steps.split(",")
    unknown = [s for s in steps if s not in STEPS]
    if unknown:
        raise SystemExit(f"unknown steps: {unknown}")
    for step in STEPS:
        if step in steps:
            print(f"== {step}", flush=True)
            country.share()
            getattr(country, step)()


if __name__ == "__main__":
    main()
