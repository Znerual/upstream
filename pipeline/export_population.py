"""Convert population sources to raw rasters on a terrain grid plus yearly scaling tables.

Format and coordinate conversion only; the simulation (population.rs) does the scaling.
Inputs are the files fetched by population_download.py. Output folder OUT:
- ghsl-<epoch>.bin: float32, persons per terrain cell for every GHS-POP epoch (row by row, the
  terrain grid's order). The 100 m source cell value is divided by the number of terrain cells
  it covers (area ratio; both grids are equal-area), so the sum over a block of cells equals the
  source value.
- zones.bin: uint32 municipality code of every terrain cell (0 outside Austria).
- zones.csv: code, name, terrain_cells (cells inside the grid), area_km2 (whole municipality).
- zone_epoch_totals.csv: code, epoch, ghsl_persons: GHS-POP persons of the whole municipality
  (also the part outside the terrain grid), summed over the source cells whose centre lies in it.
- zone_population.csv: code, year, population, source: resident population of the municipality
  (current borders) from the censuses 1951-2001 (year is the census date as a decimal year) and
  the annual register stock 1 January from 2002 on.
- population.json: grid, epochs and file names.

Usage: uv run --project pipeline python -I pipeline/export_population.py RAW_DIR TERRAIN_PREFIX OUT
RAW_DIR holds ghsl/ and statistik-austria/; TERRAIN_PREFIX is a grid from export_grid.py.
"""

import argparse
import datetime
import glob
import json
import pathlib
import re
import zipfile

import geopandas as gpd
import numpy as np
import pandas as pd
import rasterio
import shapely.geometry
from pyproj import Transformer
from rasterio import features
from rasterio.windows import Window

MOLLWEIDE = "ESRI:54009"
CENSUS_YEARS_MAX = 2001  # later years come from the annual register stock
EPOCH_PATTERN = re.compile(r"ghs-pop-(\d{4})-")


def terrain_cells(terrain: dict):
    """Cell-centre coordinates of the terrain grid as two (rows, cols) arrays."""
    x0, dx, _, y0, _, dy = terrain["transform"]
    cx = x0 + dx * (np.arange(terrain["cols"]) + 0.5)
    cy = y0 + dy * (np.arange(terrain["rows"]) + 0.5)
    return np.meshgrid(cx, cy)


def read_municipalities(raw: pathlib.Path, crs: str) -> gpd.GeoDataFrame:
    shp = glob.glob(str(raw / "statistik-austria" / "gemeinden-*" / "*.shp"))
    if not shp:
        archive = sorted(glob.glob(str(raw / "statistik-austria" / "gemeinden-*.zip")))[-1]
        target = pathlib.Path(archive[:-4])
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(target)
        shp = glob.glob(str(target / "*.shp"))
    frame = gpd.read_file(shp[0], encoding="utf-8").to_crs(crs)
    frame["code"] = frame["g_id"].astype(int)
    return frame[["code", "g_name", "geometry"]]


def census_dates(path: pathlib.Path) -> dict[str, float]:
    """Census code (H88-n) to decimal year from the names such as '1951 (1.6.)'."""
    dates = {}
    for _, row in pd.read_csv(path, sep=";").iterrows():
        m = re.match(r"(\d{4}) \((\d+)\.(\d+)\.\)", str(row["name"]))
        if m:
            year, day, month = (int(v) for v in m.groups())
            ordinal = datetime.date(year, month, day).timetuple().tm_yday
            dates[row["code"]] = year + (ordinal - 1) / 365.0
    return dates


def population_table(raw: pathlib.Path, codes: set[int]) -> pd.DataFrame:
    stat = raw / "statistik-austria"
    rows = []
    dates = census_dates(stat / "OGD_f0743_VZ_HIS_GEM_3_C-H88-0.csv")
    census = pd.read_csv(stat / "OGD_f0743_VZ_HIS_GEM_3.csv", sep=";")
    census["code"] = census["C-GRGEMAKT-0"].str.split("-").str[1].astype(int)
    census = census[census["code"].isin(codes)]
    for _, row in census.iterrows():
        year = dates.get(row["C-H88-0"])
        if year is not None and 1950 <= year < CENSUS_YEARS_MAX + 1:
            rows.append((row["code"], round(year, 3), int(row["F-ISIS-1"]), "census"))
    for path in sorted(glob.glob(str(stat / "bevstand-*.csv"))):
        data = pd.read_csv(path, sep=";", usecols=["C-A10-0", "C-GRGEMAKT-0", "F-ISIS-1"])
        data["code"] = data["C-GRGEMAKT-0"].str.split("-").str[1].astype(int)
        data = data[data["code"].isin(codes)]
        year = int(data["C-A10-0"].iloc[0].split("-")[1])
        for code, total in data.groupby("code")["F-ISIS-1"].sum().items():
            rows.append((code, float(year), int(total), "register"))
    return pd.DataFrame(rows, columns=["code", "year", "population", "source"]).sort_values(["code", "year"])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)

    terrain = json.loads(args.terrain.with_suffix(".json").read_text())
    gx, gy = terrain_cells(terrain)
    rows, cols = terrain["rows"], terrain["cols"]
    cell_area = abs(terrain["transform"][1] * terrain["transform"][5])

    # Municipalities touching the grid, rasterised on the terrain grid.
    municipalities = read_municipalities(args.raw, terrain["crs"])
    x0, dx, _, y0, _, dy = terrain["transform"]
    box = (x0, y0 + dy * rows, x0 + dx * cols, y0)
    near = municipalities[municipalities.intersects(shapely.geometry.box(*box))].reset_index(drop=True)
    transform = rasterio.Affine.from_gdal(*terrain["transform"])
    zones = features.rasterize(
        ((geom, int(code)) for geom, code in zip(near.geometry, near["code"])),
        out_shape=(rows, cols), transform=transform, fill=0, dtype="uint32",
    )
    zones.astype("<u4").tofile(args.out / "zones.bin")
    inside = pd.Series(zones.ravel()).value_counts()
    near["terrain_cells"] = near["code"].map(inside).fillna(0).astype(int)
    near["area_km2"] = near.geometry.area / 1e6
    near[["code", "g_name", "terrain_cells", "area_km2"]].rename(columns={"g_name": "name"}).assign(
        name=lambda d: d["name"].str.replace(",", ";")).to_csv(
        args.out / "zones.csv", index=False, float_format="%.3f")
    print(f"{len(near)} municipalities touch the grid")

    # GHS-POP epochs on the terrain grid, and whole-municipality totals on the source grid.
    # One or more 1000 km tiles per epoch (a country can span two); the tiles do not overlap, so the values
    # read from each (zero outside it) are added.
    tiles: dict[int, list[str]] = {}
    for p in sorted(glob.glob(str(args.raw / "ghsl" / "ghs-pop-*.zip"))):
        tiles.setdefault(int(EPOCH_PATTERN.search(p).group(1)), []).append(p)
    to_src = Transformer.from_crs(terrain["crs"], MOLLWEIDE, always_xy=True)
    sx, sy = to_src.transform(gx, gy)
    zone_rows, written = [], []
    plans = {}
    geoms = near.to_crs(MOLLWEIDE)
    for epoch, archives in tiles.items():
        grid = np.zeros(np.shape(sx), dtype="float64")
        totals = np.zeros(len(near), dtype="float64")
        for archive in archives:
            with zipfile.ZipFile(archive) as zf:
                tif = next(n for n in zf.namelist() if n.lower().endswith(".tif"))
            tile = EPOCH_PATTERN.sub("", pathlib.Path(archive).stem)
            with rasterio.open(f"zip://{archive}!/{tif}") as src:
                if tile not in plans:
                    inv = ~src.transform
                    col_f, row_f = inv * (sx, sy)
                    ci, ri = np.floor(col_f).astype(np.int64), np.floor(row_f).astype(np.int64)
                    src_area = abs(src.transform.a * src.transform.e)
                    share = cell_area / src_area
                    pad = 2
                    win = Window(ci.min() - pad, ri.min() - pad, ci.max() - ci.min() + 1 + 2 * pad,
                                 ri.max() - ri.min() + 1 + 2 * pad)
                    # Whole municipalities: widen the window to their bounding box in the source grid.
                    minx, miny, maxx, maxy = geoms.total_bounds
                    t = src.transform
                    r0, r1 = sorted(((maxy - t.f) / t.e, (miny - t.f) / t.e))
                    c0, c1 = sorted(((minx - t.c) / t.a, (maxx - t.c) / t.a))
                    zwin = Window(int(c0) - 1, int(r0) - 1, int(c1 - c0) + 3, int(r1 - r0) + 3)
                    zlabels = features.rasterize(
                        ((geom, i + 1) for i, geom in enumerate(geoms.geometry)),
                        out_shape=(int(zwin.height), int(zwin.width)),
                        transform=src.window_transform(zwin), fill=0, dtype="int32")
                    plans[tile] = (ci, ri, share, win, zwin, zlabels)
                ci, ri, share, win, zwin, zlabels = plans[tile]
                values = src.read(1, window=win, boundless=True, fill_value=0).astype("float64")
                zvalues = src.read(1, window=zwin, boundless=True, fill_value=0).astype("float64")
            values[values < 0] = 0
            zvalues[zvalues < 0] = 0
            grid += values[ri - win.row_off, ci - win.col_off] * share
            totals += np.bincount(zlabels.ravel(), weights=zvalues.ravel(), minlength=len(near) + 1)[1:]
        grid.astype("<f4").tofile(args.out / f"ghsl-{epoch}.bin")
        written.append(epoch)
        for code, total in zip(near["code"], totals):
            zone_rows.append((int(code), epoch, round(float(total), 3)))
        print(f"{epoch}: {grid.sum():.0f} persons on the terrain grid, {totals.sum():.0f} in the touching municipalities"
              f" ({len(archives)} tiles)")
    pd.DataFrame(zone_rows, columns=["code", "epoch", "ghsl_persons"]).to_csv(args.out / "zone_epoch_totals.csv", index=False)

    table = population_table(args.raw, set(int(c) for c in near["code"]))
    table.to_csv(args.out / "zone_population.csv", index=False)
    missing = set(int(c) for c in near["code"]) - set(table["code"])
    if missing:
        print(f"warning: no census or register data for municipalities {sorted(missing)}")

    header = {
        "rows": rows, "cols": cols, "dtype": "<f4", "transform": terrain["transform"], "crs": terrain["crs"],
        "epochs": written, "zones": "zones.bin", "zone_dtype": "<u4",
        "sources": {"gridded": "GHS-POP R2023A (JRC, CC BY 4.0)", "totals": "Statistik Austria open data (CC BY 4.0)"},
    }
    (args.out / "population.json").write_text(json.dumps(header, indent=2))
    print(f"wrote {args.out}")


if __name__ == "__main__":
    main()
