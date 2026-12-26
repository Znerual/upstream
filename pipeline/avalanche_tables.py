"""Rasters and lists for `upstream-cli avalanche build` (docs/modules/avalanche.md): format and coordinate conversion only.

Brings the 90 m surface model, the units of a region, the warning regions (EAWS micro regions, CC0) and the mapped avalanche paths of the
control service onto one grid of 100 m in the projection of the unit labels.

Output (OUT/): grid.json, dem.f32 (NaN: no height), units.u16, regions.u16, paths.u16 (65535: none), regions.csv (region,id),
paths.csv (path,id,built), unit_points.csv (unit,latitude,longitude of the centre); with --terrain region_lines.json (avalanche_region_lines.py).

Usage: uv run --project pipeline python -I pipeline/avalanche_tables.py COUNTRY --labels PREFIX --out DIR [--raw DIR]
(--labels: labels.json and labels.bin of the units; --raw: root of the folders named in regions/COUNTRY/avalanche.toml and of
copernicus-dem, default data/raw. A missing file of paths gives an empty raster: the model then has the terrain only.)
"""

import argparse
import importlib.util
import json
import pathlib
import tomllib

import geopandas as gpd
import numpy as np
import pandas as pd
import rasterio
from pyproj import Transformer
from rasterio.features import rasterize
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject

ROOT = pathlib.Path(__file__).resolve().parent.parent
# By its path: with `python -I` the folder of this script is not searched.
_spec = importlib.util.spec_from_file_location("avalanche_region_lines", ROOT / "pipeline/avalanche_region_lines.py")
region_lines = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(region_lines)
NONE = 65535
CELL_M = 100.0
MARGIN = 25  # cells around the units, so that the heights of the surroundings are known at the border


def in_force(regions: pd.DataFrame, day: str) -> pd.Series:
    """Rows whose period holds `day` (ISO dates; an empty start or end is open)."""
    def column(name: str, empty: str) -> pd.Series:
        values = regions[name] if name in regions else [None] * len(regions)
        return pd.Series([empty if pd.isna(v) else str(v)[:10] for v in values], regions.index, dtype=object)

    return (column("start_date", "0000") <= day) & (column("end_date", "9999") > day)


def burn(shapes: gpd.GeoSeries, size: tuple[int, int], transform: Affine) -> np.ndarray:
    """Raster with the position of the shape at every cell centre."""
    if len(shapes) >= NONE:
        raise ValueError("too many shapes for 16 bits")
    if not len(shapes):
        return np.full(size, NONE, "<u2")
    return rasterize(((g, i) for i, g in enumerate(shapes)), size, fill=NONE, transform=transform, dtype="uint16").astype("<u2")


def region_names(ids: pd.Series, names: dict[str, str]) -> pd.DataFrame:
    """`id,name` of the regions that have a name; the reader splits at the first comma, so a name stands without quotes."""
    found = [(i, " ".join(names[i].replace('"', "").replace(",", " ").split())) for i in ids if i in names]
    return pd.DataFrame(found, columns=["id", "name"])


def link_points(points: pd.DataFrame, grid: Affine, size: tuple[int, int]) -> pd.DataFrame:
    """Cells of the grid that hold a point of a link."""
    cells = pd.DataFrame({"link": points.link, "row": np.floor((grid.f - points.y) / CELL_M).astype(int),
                          "col": np.floor((points.x - grid.c) / CELL_M).astype(int)})
    inside = cells.row.between(0, size[0] - 1) & cells.col.between(0, size[1] - 1)
    return cells[inside].drop_duplicates()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("country")
    parser.add_argument("--labels", type=pathlib.Path, required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--links", type=pathlib.Path, help="points of the transport links in the open: link,x,y in the CRS of the labels")
    parser.add_argument("--terrain", type=pathlib.Path, help="terrain.json of the package: grid of the outlines of the regions")
    parser.add_argument("--raw", type=pathlib.Path, default=ROOT / "data/raw")
    args = parser.parse_args()
    config = tomllib.loads((ROOT / "regions" / args.country / "avalanche.toml").read_text())["tables"]
    args.out.mkdir(parents=True, exist_ok=True)

    head = json.loads((args.labels / "labels.json").read_text())
    labels = np.fromfile(args.labels / "labels.bin", "<u4").reshape(head["rows"], head["cols"])
    t, crs = Affine.from_gdal(*head["transform"]), head["crs"]
    inside = labels != head["nodata"]
    units = int(labels[inside].max()) + 1
    rows, cols = (int(np.ceil(n * t.a / CELL_M)) + 2 * MARGIN for n in labels.shape)
    grid = Affine(CELL_M, 0, t.c - MARGIN * CELL_M, 0, -CELL_M, t.f + MARGIN * CELL_M)
    x = grid.c + (np.arange(cols) + 0.5) * CELL_M
    y = grid.f - (np.arange(rows) + 0.5) * CELL_M
    i, j = np.floor((t.f - y) / t.a).astype(int), np.floor((x - t.c) / t.a).astype(int)
    ok = np.ix_((i >= 0) & (i < labels.shape[0]), (j >= 0) & (j < labels.shape[1]))
    unit = np.full((rows, cols), NONE, "<u2")
    picked = labels[np.ix_(i[(i >= 0) & (i < labels.shape[0])], j[(j >= 0) & (j < labels.shape[1])])]
    unit[ok] = np.where(picked == head["nodata"], NONE, picked)

    height = np.full((rows, cols), np.nan, "<f4")
    for file in sorted((args.raw / "copernicus-dem/glo90").rglob("*.tif")):
        part = np.full(height.shape, np.nan, "f4")
        with rasterio.open(file) as src:
            reproject(rasterio.band(src, 1), part, dst_transform=grid, dst_crs=crs, resampling=Resampling.bilinear, dst_nodata=np.nan)
        height = np.where(np.isfinite(part), part, height)

    files = sorted((args.raw / config["regions"]).glob("*.geojson"))
    regions = pd.concat([gpd.read_file(f).to_crs(crs) for f in files], ignore_index=True)
    regions = regions[in_force(regions, config["regions_on"])].sort_values("id").reset_index(drop=True)
    file = args.raw / config["paths"]
    paths = gpd.read_file(file).to_crs(crs) if file.exists() else gpd.GeoDataFrame({config["path_id"]: []}, geometry=[], crs=crs)

    size = (rows, cols)
    unit.tofile(args.out / "units.u16")
    height.astype("<f4").tofile(args.out / "dem.f32")
    region = burn(regions.geometry, size, grid)
    region.tofile(args.out / "regions.u16")
    if args.terrain:
        region_lines.write(args.out, region, grid, regions["id"].tolist(), json.loads(args.terrain.read_text()))
    burn(paths.geometry, size, grid).tofile(args.out / "paths.u16")
    pd.DataFrame({"region": regions.index, "id": regions["id"]}).to_csv(args.out / "regions.csv", index=False)
    names = args.raw / config.get("region_names", "")
    if names.is_file():
        region_names(regions["id"], json.loads(names.read_text())).to_csv(args.out / "region_names.csv", index=False)
    built = paths[config["works_column"]].fillna("").str.startswith(config["built"]).astype(int) if len(paths) else []
    pd.DataFrame({"path": paths.index, "id": paths[config["path_id"]], "built": built}).to_csv(args.out / "paths.csv", index=False)
    if args.links:
        link_points(pd.read_csv(args.links), grid, size).to_csv(args.out / "link_points.csv", index=False)
    r, c = np.nonzero(inside)
    count = np.maximum(np.bincount(labels[inside], minlength=units), 1)
    east = t.c + (np.bincount(labels[inside], c, units) / count + 0.5) * t.a
    north = t.f - (np.bincount(labels[inside], r, units) / count + 0.5) * t.a
    lon, lat = Transformer.from_crs(crs, 4326, always_xy=True).transform(east, north)
    points = pd.DataFrame({"unit": range(units), "latitude": np.round(lat, 5), "longitude": np.round(lon, 5)})
    points.to_csv(args.out / "unit_points.csv", index=False)
    (args.out / "grid.json").write_text(json.dumps({"rows": rows, "cols": cols, "cell_m": CELL_M}) + "\n")
    print(f"avalanche inputs: {rows} x {cols} cells, {units} units, {len(regions)} regions, {len(paths)} paths")


if __name__ == "__main__":
    main()
