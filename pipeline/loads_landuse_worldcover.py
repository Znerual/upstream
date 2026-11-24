"""Land-use class areas per unit catchment from ESA WorldCover 10 m.

Format conversion only. Source: ESA WorldCover 2021 v200 (Zanaga et al. 2022, doi
10.5281/zenodo.7254221), licence CC BY 4.0 (https://esa-worldcover.org/en/data-access).
The tiles are cloud-optimised GeoTIFFs on a public S3 bucket; only the window around the
network is read (cached under RAW_DIR). The unit label grid cells are sampled by nearest
neighbour. Classes: tree cover 10, shrubland 20, grassland 30, cropland 40, built-up 50,
bare 60, snow and ice 70, water 80, wetland 90, moss 100.

Writes OUT.csv with unit, area_ha (cells counted), tree_ha, shrub_ha, grass_ha, crop_ha,
built_ha, bare_ha, snow_ha, water_ha, wetland_ha (class 100 counts as bare).

Usage: uv run --project pipeline python -I pipeline/loads_landuse_worldcover.py RAW_DIR LABELS_PREFIX OUT.csv
       [--raster PREFIX]

`--raster PREFIX` reads the WorldCover codes from a raster already on the label grid (the
`esa-worldcover-<year>` raster of the landcover step, `landcover_rasters.py worldcover`: the code of the
10 m pixel under each cell centre, the same nearest-neighbour sample) instead of a window of the tiles;
for a country grid, whose 10 m window would not fit in memory.
"""

import argparse
import csv
import json
import pathlib

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.merge import merge
from rasterio.windows import from_bounds

BASE = "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_{tile}_Map.tif"
CLASSES = {10: "tree", 20: "shrub", 30: "grass", 40: "crop", 50: "built", 60: "bare", 70: "snow", 80: "water", 90: "wetland", 100: "bare"}


def tile_name(lat: float, lon: float) -> str:
    la, lo = int(np.floor(lat / 3) * 3), int(np.floor(lon / 3) * 3)
    return f"{'N' if la >= 0 else 'S'}{abs(la):02d}{'E' if lo >= 0 else 'W'}{abs(lo):03d}"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--raster", type=pathlib.Path, help="WorldCover code raster on the label grid (PREFIX.bin/.json)")
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = header["transform"]
    rows, cols = header["rows"], header["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(rows, cols)
    cx = x0 + dx * (np.arange(cols) + 0.5)
    cy = y0 + dy * (np.arange(rows) + 0.5)
    gx, gy = np.meshgrid(cx, cy)
    inside = labels != 0xFFFFFFFF
    if args.raster is not None:
        meta = json.loads(args.raster.with_suffix(".json").read_text())
        if (meta["rows"], meta["cols"]) != (rows, cols) or meta["transform"] != header["transform"]:
            raise SystemExit(f"{args.raster}: not on the grid of the labels")
        codes = np.fromfile(args.raster.with_suffix(".bin"), dtype="<u2").reshape(rows, cols)
        write_table(labels[inside], codes[inside], abs(dx * dy) / 1e4, args.out)
        return
    lon, lat = Transformer.from_crs(header["crs"], "EPSG:4326", always_xy=True).transform(gx[inside], gy[inside])
    bounds = (lon.min() - 0.01, lat.min() - 0.01, lon.max() + 0.01, lat.max() + 0.01)

    window_file = args.raw / f"window-{bounds[0]:.3f}_{bounds[1]:.3f}_{bounds[2]:.3f}_{bounds[3]:.3f}.tif"
    if not window_file.exists():
        tiles = sorted({tile_name(a, b) for a in (bounds[1], bounds[3]) for b in (bounds[0], bounds[2])})
        parts = []
        for t in tiles:
            with rasterio.open(BASE.format(tile=t)) as src:
                win = from_bounds(*bounds, transform=src.transform).round_offsets().round_lengths()
                parts.append((src.read(1, window=win), src.window_transform(win)))
        sources = []
        from rasterio.io import MemoryFile

        files = []
        for data, tr in parts:
            mem = MemoryFile()
            with mem.open(driver="GTiff", height=data.shape[0], width=data.shape[1], count=1, dtype="uint8",
                          crs="EPSG:4326", transform=tr) as dst:
                dst.write(data, 1)
            files.append(mem)
            sources.append(mem.open())
        mosaic, tr = merge(sources)
        args.raw.mkdir(parents=True, exist_ok=True)
        with rasterio.open(window_file, "w", driver="GTiff", height=mosaic.shape[1], width=mosaic.shape[2], count=1,
                           dtype="uint8", crs="EPSG:4326", transform=tr, compress="deflate") as dst:
            dst.write(mosaic[0], 1)
    with rasterio.open(window_file) as src:
        data = src.read(1)
        r, c = rasterio.transform.rowcol(src.transform, lon, lat)
        r, c = np.clip(r, 0, data.shape[0] - 1), np.clip(c, 0, data.shape[1] - 1)
        cls = data[r, c]
    write_table(labels[inside], cls, abs(dx * dy) / 1e4, args.out)


def write_table(unit: np.ndarray, cls: np.ndarray, cell_ha: float, out: pathlib.Path) -> None:
    """Class areas per unit from the unit and WorldCover code of every labelled cell."""
    n_units = int(unit.max()) + 1
    names = ["tree", "shrub", "grass", "crop", "built", "bare", "snow", "water", "wetland"]
    table = np.zeros((n_units, len(names)))
    for code, name in CLASSES.items():
        sel = cls == code
        np.add.at(table[:, names.index(name)], unit[sel], cell_ha)
    out.parent.mkdir(parents=True, exist_ok=True)
    with open(out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["unit", "area_ha"] + [f"{n}_ha" for n in names])
        for u in range(n_units):
            w.writerow([u, f"{table[u].sum():.2f}"] + [f"{v:.2f}" for v in table[u]])
    tot = table.sum(axis=0)
    print("land use (ha):", ", ".join(f"{n} {v:.0f}" for n, v in zip(names, tot)))


if __name__ == "__main__":
    main()
