"""Municipalities abroad for the population grid of a country model: zones, epoch totals and population tables.

The country grid holds foreign cells (docs/modules/country.md, 1.1). At home the GHS-POP pattern is scaled to the
municipal censuses (export_population.py, population.rs); this script gives the foreign cells the same inputs, so
that `upstream-cli demand` and the settlements of the map scale them exactly as at home
(docs/research/foreign-population.md). Format conversion only; the scaling is Rust.

Zones (`boundaries` of each group in regions/<country>/population_abroad.toml), filled only on cells that no
municipality of the region's own table covers, in the order of the groups:
- `vg250`: BKG Verwaltungsgebiete 1:250,000 (VG250, layer GEM, dl-de/by-2.0), municipalities whose key (AGS) starts
  with `prefix`; zone code `code_offset + AGS`.
- `ruian`: CUZK RUIAN municipalities (OBCE_P of the state SHP export, CC BY 4.0); zone code `code_offset + KOD`.
- `owner`: one zone of all remaining cells of the owner grid (Natural Earth, country_mask.py) with the ISO code
  `country`; zone code `code_offset`. For the groups without a municipal series.
GISCO LAU, the boundaries the research note names, is not used: its download rules exclude commercial use.
The column `country` (ISO 3166 alpha-3) of zones.csv marks a zone as abroad (sites_export.rs names its towns after
places, not after it).

Population per group (`method`):
- `bavaria`: GENESIS-Online Bayern 12411-002 (31 December 1960, 1970, 1990, 2000, 2010, 2020, 2025, area of 2025;
  the 1980 Fortschreibung is left out, it overstates the cities against the 1987 census) as decimal years 1961.0,
  1971.0 and so on, and the censuses of 13 September 1950 and 25 May 1987 from Heft 451 (bavaria_heft451.py; the
  status of each value, read or filled from the Kreis sum, is kept in the source column).
- `czso`: CZSO open data 170240-17, the censuses 1950 to 2011 at the municipal structure of 2015 with their dates,
  and the census of 26 March 2021 (CZSO SLDB 2021 open data, usual residence). Joined on the municipality code.
- `index`: no municipal series. The GHS-POP total of 1975 of the zone is scaled back with a population index before
  1975 (rows every five years from 1950); from 1975 the rows equal the GHS-POP totals of the epochs, so the grid is
  unchanged there. `index = "wpp:<ISO3>"` takes the national total of UN World Population Prospects 2024 (1 July);
  `index = "bavaria:<prefix>"` the sum of the Bavarian series above over the keys with that prefix (a proxy for a
  neighbouring region without its own series). Status estimated.
Zones without any value keep their grid total (no rows).

Rewrites in POP_DIR (the output of export_population.py): zones.bin (foreign cells), zones.csv (adds the column
country), zone_epoch_totals.csv, zone_population.csv and population.json (sources). Rows of an earlier run abroad are
replaced, so the script can be rerun.

Usage: uv run --project pipeline python -I pipeline/population_abroad.py RAW_DIR POP_DIR CONFIG OWNER_GRID
         [--heft451 CSV]
RAW_DIR holds bkg-vg250/, cuzk-ruian-shp/, bayern-genesis/, czso-obce-1869-2011/, czso-sldb2021/, un-wpp-2024/ and
population/ghsl/; CONFIG is regions/<country>/population_abroad.toml; OWNER_GRID the owner grid prefix of
country_mask.py (grid/country, with country.json naming country_owner.bin); CSV is the output of bavaria_heft451.py
(needed by `bavaria` groups).
"""

import argparse
import csv
import datetime
import glob
import gzip
import json
import pathlib
import sys
import tomllib
import zipfile

import geopandas as gpd
import numpy as np
import pandas as pd
import rasterio
import shapely.geometry
from rasterio import features
from rasterio.windows import Window

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from export_population import EPOCH_PATTERN, MOLLWEIDE  # noqa: E402

FIRST_EPOCH = 1975.0
INDEX_YEARS = [1950.5, 1955.5, 1960.5, 1965.5, 1970.5]
HEFT_DATES = {1950: 1950 + (datetime.date(1950, 9, 13).timetuple().tm_yday - 1) / 365.0,
              1987: 1987 + (datetime.date(1987, 5, 25).timetuple().tm_yday - 1) / 365.0}
GENESIS_YEARS = [1960, 1970, 1990, 2000, 2010, 2020, 2025]  # 31 December; 1980 left out


def decimal_year(date: str) -> float:
    d = datetime.date.fromisoformat(date)
    return d.year + (d.timetuple().tm_yday - 1) / 365.0


def interpolate(nodes: list[tuple[float, float]], t: float) -> float:
    xs, ys = zip(*sorted(nodes))
    return float(np.interp(t, xs, ys))


# --- sources -----------------------------------------------------------------------------------------------------

def genesis_series(raw: pathlib.Path) -> dict[str, dict[int, int]]:
    """GENESIS 12411-002: municipality key (AGS) -> {year: population on 31 December}."""
    out: dict[str, dict[int, int]] = {}
    with open(raw / "bayern-genesis" / "12411-002.csv", encoding="latin-1") as f:
        for r in csv.DictReader(f, delimiter=";"):
            if r["1_variable_code"] != "GEMEIN":
                continue
            try:
                out.setdefault(r["1_variable_attribute_code"], {})[int(r["time"][:4])] = int(r["value"])
            except ValueError:
                continue
    return out


def bavaria_rows(raw: pathlib.Path, heft451: pathlib.Path) -> dict[str, list[tuple[float, int, str]]]:
    """AGS -> [(decimal year, population, source)] from GENESIS (no 1980) and Heft 451 (1950, 1987)."""
    rows: dict[str, list[tuple[float, int, str]]] = {}
    for ags, years in genesis_series(raw).items():
        for y in GENESIS_YEARS:
            if y in years:
                rows.setdefault(ags, []).append((float(y + 1), years[y], "genesis-12411-002"))
    with open(heft451, encoding="utf-8") as f:
        for r in csv.DictReader(f):
            for y in (1950, 1987):
                if r[f"pop_{y}"] != "":
                    rows.setdefault(r["ags"], []).append(
                        (round(HEFT_DATES[y], 3), int(r[f"pop_{y}"]), f"heft451-{r[f'status_{y}']}"))
    return rows


def czso_rows(raw: pathlib.Path) -> dict[str, list[tuple[float, int, str]]]:
    """Municipality code -> [(decimal year, population, source)] of the censuses 1950-2011 (CZSO 170240-17) and
    2021 (SLDB 2021, usual residence)."""
    data = pd.read_csv(raw / "czso-obce-1869-2011" / "OD_SLDB_HD_at.csv", dtype=str, encoding="utf-8-sig")
    data = data[(data["stapro_kod"] == "2406") & (data["rok"].astype(int) >= 1950)]
    rows: dict[str, list[tuple[float, int, str]]] = {}
    for code, date, value in zip(data["vuzemi_kod"], data["datum"], data["hodnota"]):
        rows.setdefault(code, []).append((round(decimal_year(date), 3), int(value), "czso-170240-17"))
    census = pd.read_csv(raw / "czso-sldb2021" / "sldb2021_pohlavi.csv", dtype=str, encoding="utf-8-sig")
    census = census[(census["ukaz_kod"] == "3162") & census["pohlavi_kod"].isna() & (census["uzemi_cis"] == "43")]
    for code, date, value in zip(census["uzemi_kod"], census["sldb_datum"], census["hodnota"]):
        rows.setdefault(code, []).append((round(decimal_year(date), 3), int(value), "czso-sldb2021"))
    return rows


def wpp_index(raw: pathlib.Path, iso3: str) -> list[tuple[float, float]]:
    """National population of UN WPP 2024 (estimates, 1 July) as (decimal year, thousands)."""
    out = []
    with gzip.open(raw / "un-wpp-2024" / "WPP2024_TotalPopulationBySex.csv.gz", "rt", encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r["ISO3_code"] == iso3 and r["Variant"] == "Medium" and int(r["Time"]) <= 1980:
                out.append((float(r["MidPeriod"]), float(r["PopTotal"])))
    if not out:
        raise SystemExit(f"WPP 2024: no series for {iso3}")
    return out


def bavaria_index(rows: dict[str, list[tuple[float, int, str]]], prefix: str) -> list[tuple[float, float]]:
    """Sum of the Bavarian rows at every date over the keys with `prefix` that have a value at all dates (the
    unincorporated areas without residents have none in Heft 451)."""
    keys = [k for k in rows if k.startswith(prefix)]
    dates = sorted({t for k in keys for t, _, _ in rows[k]})
    complete = [k for k in keys if len({d for d, _, _ in rows[k]}) == len(dates)]
    out = [(t, float(sum(v for k in complete for d, v, _ in rows[k] if d == t))) for t in dates] if complete else []
    if not out:
        raise SystemExit(f"no Bavarian series for the index prefix {prefix}")
    return out


# --- grid ----------------------------------------------------------------------------------------------------------

def epoch_totals(raw: pathlib.Path, frame: pd.DataFrame, crs: str, pop: pathlib.Path,
                 zones: np.ndarray) -> dict[int, np.ndarray]:
    """GHS-POP persons of every zone per epoch. A municipality: the whole municipality (also outside the grid), summed
    over the 100 m source cells whose centre lies in it, as export_population.py does at home. A zone of the owner
    grid (no geometry, wholly on the grid): the sum of its cells of the grid files ghsl-<epoch>.bin."""
    tiles: dict[int, list[str]] = {}
    for p in sorted(glob.glob(str(raw / "population" / "ghsl" / "ghs-pop-*.zip"))):
        tiles.setdefault(int(EPOCH_PATTERN.search(p).group(1)), []).append(p)
    poly = frame[frame["geometry"].notna()]
    geoms = gpd.GeoSeries(poly["geometry"].values, crs=crs).to_crs(MOLLWEIDE)
    minx, miny, maxx, maxy = geoms.total_bounds
    plans: dict[str, tuple] = {}
    out = {}
    flat = zones.ravel()
    for epoch, archives in sorted(tiles.items()):
        totals = np.zeros(len(frame))
        sums = np.zeros(len(poly))
        for archive in archives:
            with zipfile.ZipFile(archive) as zf:
                tif = next(n for n in zf.namelist() if n.lower().endswith(".tif"))
            tile = EPOCH_PATTERN.sub("", pathlib.Path(archive).stem)
            with rasterio.open(f"zip://{archive}!/{tif}") as src:
                if tile not in plans:
                    t = src.transform
                    r0, r1 = sorted(((maxy - t.f) / t.e, (miny - t.f) / t.e))
                    c0, c1 = sorted(((minx - t.c) / t.a, (maxx - t.c) / t.a))
                    win = Window(int(c0) - 1, int(r0) - 1, int(c1 - c0) + 3, int(r1 - r0) + 3)
                    labels = features.rasterize(
                        ((g, i + 1) for i, g in enumerate(geoms)),
                        out_shape=(int(win.height), int(win.width)), transform=src.window_transform(win),
                        fill=0, dtype="int32")
                    plans[tile] = (win, labels)
                win, labels = plans[tile]
                values = src.read(1, window=win, boundless=True, fill_value=0).astype("float64")
            values[values < 0] = 0
            sums += np.bincount(labels.ravel(), weights=values.ravel(), minlength=len(poly) + 1)[1:]
        totals[frame["geometry"].notna().to_numpy()] = sums
        grid = np.fromfile(pop / f"ghsl-{epoch}.bin", dtype="<f4")
        for i in np.flatnonzero(frame["geometry"].isna().to_numpy()):
            totals[i] = float(grid[flat == frame["code"].iat[i]].sum(dtype="float64"))
        out[epoch] = totals
        print(f"{epoch}: {totals.sum():.0f} GHS-POP persons in the zones abroad", flush=True)
    return out


def municipalities(raw: pathlib.Path, kind: str, prefix: str, crs: str, box) -> gpd.GeoDataFrame:
    """Municipality polygons (key, name, geometry) of a boundary source in the grid's CRS, those touching `box`."""
    if kind == "vg250":
        frame = gpd.read_file(f"zip://{raw}/bkg-vg250/vg250_01-01.utm32s.shape.ebenen.zip"
                              "!vg250_ebenen_0101/VG250_GEM.shp")
        frame = frame[frame["AGS"].str.startswith(prefix)].dissolve(by="AGS", aggfunc="first").reset_index()
        frame = frame.rename(columns={"AGS": "key", "GEN": "name"})
    elif kind == "ruian":
        frame = gpd.read_file(f"zip://{raw}/cuzk-ruian-shp/stat-epsg-5514-1.zip!1/OBCE_P.shp")
        frame = frame.assign(key=frame["KOD"].astype(str)).rename(columns={"NAZEV": "name"})
        frame = frame[frame["key"].str.startswith(prefix)]
    else:
        raise SystemExit(f"unknown boundaries {kind}")
    frame = frame[["key", "name", "geometry"]].to_crs(crs)
    return frame[frame.intersects(box)]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("pop", type=pathlib.Path)
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("owners", type=pathlib.Path)
    parser.add_argument("--heft451", type=pathlib.Path)
    args = parser.parse_args()
    config = tomllib.loads(args.config.read_text())
    groups = config["group"]
    header = json.loads((args.pop / "population.json").read_text())
    rows_n, cols_n = header["rows"], header["cols"]

    # The region's own tables, without the rows of an earlier run abroad.
    zones_csv = pd.read_csv(args.pop / "zones.csv", dtype={"name": str}, keep_default_na=False)
    if "country" not in zones_csv:
        zones_csv["country"] = ""
    old_abroad = set(zones_csv.loc[zones_csv["country"] != "", "code"].astype(int))
    zones_csv = zones_csv[zones_csv["country"] == ""]
    zones = np.fromfile(args.pop / "zones.bin", dtype="<u4").reshape(rows_n, cols_n)
    if old_abroad:
        zones[np.isin(zones, list(old_abroad))] = 0

    # Zones of the groups, in order, on the cells no zone covers yet.
    transform = rasterio.Affine.from_gdal(*header["transform"])
    x0, dx, _, y0, _, dy = header["transform"]
    box = shapely.geometry.box(x0, y0 + dy * rows_n, x0 + dx * cols_n, y0)
    owner_meta = json.loads(args.owners.with_suffix(".json").read_text())
    owner = np.fromfile(args.owners.parent / owner_meta["owner_grid"], dtype="u1").reshape(rows_n, cols_n)
    own_codes = set(zones_csv["code"].astype(int))
    parts = []
    for gi, g in enumerate(groups):
        kind = g["boundaries"]
        if kind == "owner":
            cells = (zones == 0) & (owner == owner_meta["owners"].index(g["country"]))
            code = int(g["code_offset"])
            zones[cells] = code
            parts.append(pd.DataFrame({"group": [gi], "code": [code], "key": [""], "name": [g["name"]],
                                       "country": [g["country"]], "geometry": [None]}))
            continue
        frame = municipalities(args.raw, kind, g.get("prefix", ""), header["crs"], box)
        frame = frame.assign(group=gi, code=[int(g["code_offset"]) + int(k) for k in frame["key"]],
                             country=g["country"])
        if set(frame["code"]) & own_codes:
            raise SystemExit(f"group {g['name']}: zone codes collide with the region's own codes")
        raster = features.rasterize(((geom, int(c)) for geom, c in zip(frame.geometry, frame["code"])),
                                    out_shape=(rows_n, cols_n), transform=transform, fill=0, dtype="uint32")
        free = zones == 0
        zones[free] = raster[free]
        parts.append(frame)
    near = pd.concat(parts, ignore_index=True)
    zones.astype("<u4").tofile(args.pop / "zones.bin")
    inside = pd.Series(zones.ravel()).value_counts()
    near["terrain_cells"] = near["code"].map(inside).fillna(0).astype(int)
    near = near[near["terrain_cells"] > 0].reset_index(drop=True)
    cell_km2 = abs(dx * dy) / 1e6
    near["area_km2"] = [g.area / 1e6 if g is not None else n * cell_km2
                        for g, n in zip(near["geometry"], near["terrain_cells"])]
    print(f"{len(near)} zones abroad on the grid: " +
          ", ".join(f"{groups[g]['name']} {n}" for g, n in near["group"].value_counts().sort_index().items()))

    totals = epoch_totals(args.raw, near, header["crs"], args.pop, zones)
    epochs = sorted(totals)

    # Population rows per group.
    bavaria = czso = None
    population = []
    for gi, g in enumerate(groups):
        members = near[near["group"] == gi]
        if members.empty:
            continue
        method = g["method"]
        if method in ("bavaria",) or g.get("index", "").startswith("bavaria:"):
            if args.heft451 is None:
                raise SystemExit(f"group {g['name']}: --heft451 is needed")
            bavaria = bavaria or bavaria_rows(args.raw, args.heft451)
        if method == "bavaria":
            for key, code in zip(members["key"], members["code"]):
                for t, v, src in bavaria.get(key, []):
                    population.append((code, t, v, src))
        elif method == "czso":
            czso = czso or czso_rows(args.raw)
            for key, code in zip(members["key"], members["code"]):
                for t, v, src in czso.get(key, []):
                    population.append((code, t, v, src))
        elif method == "index":
            kind, _, arg = g["index"].partition(":")
            nodes = wpp_index(args.raw, arg) if kind == "wpp" else bavaria_index(bavaria, arg)
            at_first = interpolate(nodes, FIRST_EPOCH)
            label = f"index-{kind}-{arg}"
            for i in members.index:
                base = totals[epochs[0]][i]
                for t in INDEX_YEARS:
                    population.append((near.at[i, "code"], t, round(base * interpolate(nodes, t) / at_first),
                                       label))
                for e in epochs:
                    population.append((near.at[i, "code"], float(e), round(totals[e][i]), "ghs-pop"))
        else:
            raise SystemExit(f"group {g['name']}: unknown method {method}")
    table = pd.DataFrame(population, columns=["code", "year", "population", "source"])
    covered = set(table["code"])
    print(f"population rows abroad: {len(table)} for {len(covered)} of {len(near)} zones", flush=True)

    # Merge into the tables of the region.
    zones_out = pd.concat([
        zones_csv,
        near.assign(name=near["name"].str.replace(",", ";"))[["code", "name", "terrain_cells", "area_km2", "country"]],
    ])
    zones_out.to_csv(args.pop / "zones.csv", index=False, float_format="%.3f")
    drop = old_abroad | set(near["code"])
    et = pd.read_csv(args.pop / "zone_epoch_totals.csv")
    et = et[~et["code"].isin(drop)]
    new_et = pd.DataFrame([(int(near.at[i, "code"]), e, round(float(totals[e][i]), 3))
                           for e in epochs for i in near.index], columns=["code", "epoch", "ghsl_persons"])
    pd.concat([et, new_et]).to_csv(args.pop / "zone_epoch_totals.csv", index=False)
    zp = pd.read_csv(args.pop / "zone_population.csv")
    zp = zp[~zp["code"].isin(drop)]
    pd.concat([zp, table.sort_values(["code", "year"])]).to_csv(args.pop / "zone_population.csv", index=False)
    header.setdefault("sources", {})["abroad"] = config.get("sources", "")
    (args.pop / "population.json").write_text(json.dumps(header, indent=2))
    print(f"wrote {args.pop}")


if __name__ == "__main__":
    main()
