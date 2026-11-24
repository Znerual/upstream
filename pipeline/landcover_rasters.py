"""Land-cover datasets as rasters of dataset codes on a terrain grid.

Format conversion only: every cell of the terrain grid (the `grid/dem` header of a catchment)
gets the code of the dataset at its centre (nearest neighbour); no class mapping, no
statistics. The simulation (`upstream-cli landcover`) maps the codes to model classes with
the tables in regions/common/landcover_map_<source>.csv and counts them per unit.

Output: OUT.bin (uint16, row by row, 65535 = no data) and OUT.json (grid header plus
the source).

Sources (each licence verified on the provider page):
  esa-worldcover   ESA WorldCover 10 m 2021 v200 (Zanaga et al. 2022, doi:10.5281/zenodo.7254221),
                   CC BY 4.0, global, read from the public COG tiles on AWS (windowed).
  corine-at        CORINE Land Cover 1990-2018 for Austria as published by Umweltbundesamt GmbH on
                   data.gv.at (shapefiles of the EEA/Copernicus CLC, CC BY 4.0, credits
                   Umweltbundesamt and EEA); for other countries use the pan-European Copernicus
                   Land Monitoring Service product (free, attribution; EU Login needed).
  hilda-plus       HILDA+ GLOB-1.0-f 1899-2019, 1 km (Winkler et al. 2021, Nature Communications
                   12, 2501; PANGAEA doi:10.1594/PANGAEA.921846), CC BY 4.0. Fetch the states file
                   first with landcover_hilda_fetch.py.

Usage:
  uv run --project pipeline python -I pipeline/landcover_rasters.py worldcover TERRAIN OUT [--year 2021]
  uv run --project pipeline python -I pipeline/landcover_rasters.py corine-at TERRAIN OUT SHAPEFILE
  uv run --project pipeline python -I pipeline/landcover_rasters.py hilda TERRAIN OUT_PREFIX NC YEAR...
(TERRAIN is the grid prefix such as data/processed/<catchment>/grid/dem.)
"""

import argparse
import json
import math
import pathlib

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.features import rasterize
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject
from rasterio.windows import Window, from_bounds

NODATA = 65535
WORLDCOVER_URL = (
    "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/"
    "ESA_WorldCover_10m_2021_v200_{tile}_Map.tif"
)


def read_header(terrain: pathlib.Path) -> tuple[dict, Affine]:
    header = json.loads(terrain.with_suffix(".json").read_text())
    return header, Affine.from_gdal(*header["transform"])


def grid_bounds_lonlat(header: dict, transform: Affine) -> tuple[float, float, float, float]:
    """West, south, east, north of the grid in degrees."""
    xs = [transform.c, transform.c + transform.a * header["cols"]]
    ys = [transform.f, transform.f + transform.e * header["rows"]]
    to_geo = Transformer.from_crs(header["crs"], 4326, always_xy=True)
    corners = [to_geo.transform(x, y) for x in xs for y in ys]
    # Edge midpoints too: a projected rectangle is curved in degrees.
    corners += [to_geo.transform(0.5 * (xs[0] + xs[1]), y) for y in ys]
    corners += [to_geo.transform(x, 0.5 * (ys[0] + ys[1])) for x in xs]
    lons, lats = zip(*corners)
    return min(lons), min(lats), max(lons), max(lats)


def write(out: pathlib.Path, grid: np.ndarray, header: dict, source: str, **extra) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("<u2").tofile(out.with_suffix(".bin"))
    meta = dict(header, dtype="<u2", nodata=NODATA, source=source, **extra)
    out.with_suffix(".json").write_text(json.dumps(meta, indent=2))
    codes, counts = np.unique(grid, return_counts=True)
    top = sorted(zip(counts, codes), reverse=True)[:6]
    print(f"{out.with_suffix('.bin')}: " + ", ".join(f"{c}: {n / grid.size * 100:.1f} %" for n, c in top))


# Windows of more pixels than this (a country grid: the 10 m map over several degrees) are not read
# whole; the tile is sampled at the grid cell centres in strips instead (same nearest-neighbour rule).
LARGE_WINDOW = 400_000_000
STRIP_ROWS = 100


def sample_tile(src, grid: np.ndarray, header: dict, transform: Affine) -> None:
    """Writes the code of the tile pixel under each grid cell centre into `grid` (cells outside the
    tile untouched), reading the tile in strips of grid rows."""
    to_geo = Transformer.from_crs(header["crs"], src.crs, always_xy=True)
    cols = np.arange(header["cols"])
    inverse = ~src.transform
    for r0 in range(0, header["rows"], STRIP_ROWS):
        r1 = min(r0 + STRIP_ROWS, header["rows"])
        rr, cc = np.meshgrid(np.arange(r0, r1), cols, indexing="ij")
        x = transform.c + transform.a * (cc + 0.5)
        y = transform.f + transform.e * (rr + 0.5)
        lon, lat = to_geo.transform(x.ravel(), y.ravel())
        px, py = inverse * (np.asarray(lon), np.asarray(lat))
        px, py = np.floor(px).astype(np.int64), np.floor(py).astype(np.int64)
        inside = (px >= 0) & (px < src.width) & (py >= 0) & (py < src.height)
        if not inside.any():
            continue
        row0, row1 = py[inside].min(), py[inside].max() + 1
        col0, col1 = px[inside].min(), px[inside].max() + 1
        data = src.read(1, window=Window(col0, row0, col1 - col0, row1 - row0))
        codes = data[py[inside] - row0, px[inside] - col0].astype("<u2")
        strip = grid[r0:r1].reshape(-1)
        target = np.flatnonzero(inside)
        valid = codes != 0  # 0 is no data in WorldCover
        strip[target[valid]] = codes[valid]
        grid[r0:r1] = strip.reshape(r1 - r0, -1)


def worldcover(terrain: pathlib.Path, out: pathlib.Path, year: int) -> None:
    if year != 2021:
        raise SystemExit("only the 2021 v200 map is wired (the 2020 v100 map used another algorithm)")
    header, transform = read_header(terrain)
    west, south, east, north = grid_bounds_lonlat(header, transform)
    grid = np.full((header["rows"], header["cols"]), NODATA, dtype="<u2")
    tiles = [
        f"{'N' if lat >= 0 else 'S'}{abs(lat):02d}{'E' if lon >= 0 else 'W'}{abs(lon):03d}"
        for lat in range(3 * math.floor(south / 3), 3 * math.floor(north / 3) + 3, 3)
        for lon in range(3 * math.floor(west / 3), 3 * math.floor(east / 3) + 3, 3)
    ]
    for tile in tiles:
        with rasterio.open("/vsicurl/" + WORLDCOVER_URL.format(tile=tile)) as src:
            window = from_bounds(west, south, east, north, src.transform).round_offsets().round_lengths()
            window = window.intersection(Window(0, 0, src.width, src.height))
            if window.width * window.height > LARGE_WINDOW:
                sample_tile(src, grid, header, transform)
                print(f"tile {tile}: sampled at the cell centres", flush=True)
                continue
            data = src.read(1, window=window)
            win_transform = src.window_transform(window)
        print(f"tile {tile}: window {data.shape}", flush=True)
        reproject(
            data,
            grid,
            src_transform=win_transform,
            src_crs=src.crs,
            src_nodata=0,
            dst_transform=transform,
            dst_crs=header["crs"],
            dst_nodata=NODATA,
            resampling=Resampling.nearest,
            init_dest_nodata=False,
        )
    write(out, grid, header, "ESA WorldCover 10 m 2021 v200, CC BY 4.0", year=year)


def corine_at(terrain: pathlib.Path, out: pathlib.Path, shapefile: pathlib.Path) -> None:
    import pyogrio

    header, transform = read_header(terrain)
    info = pyogrio.read_info(shapefile)
    code_field = next(f for f in info["fields"] if str(f).upper().startswith("CODE"))
    to_data = Transformer.from_crs(header["crs"], info["crs"], always_xy=True)
    x0, y0, x1, y1 = to_data.transform_bounds(
        transform.c, transform.f + transform.e * header["rows"],
        transform.c + transform.a * header["cols"], transform.f,
    )
    pad = 5000.0
    df = pyogrio.read_dataframe(shapefile, bbox=(x0 - pad, y0 - pad, x1 + pad, y1 + pad), columns=[code_field])
    df = df.to_crs(header["crs"])
    codes = df[code_field].astype(int).to_numpy()
    shapes = ((geom, int(code)) for geom, code in zip(df.geometry, codes))
    grid = rasterize(
        shapes, out_shape=(header["rows"], header["cols"]), transform=transform, fill=NODATA, dtype="uint16"
    )
    year = int("".join(ch for ch in code_field if ch.isdigit())[-2:])
    year += 1900 if year > 50 else 2000
    write(out, grid, header, "CORINE Land Cover, Umweltbundesamt Austria / EEA, CC BY 4.0", year=year,
          polygons=len(df))


def hilda(terrain: pathlib.Path, out_prefix: pathlib.Path, states: pathlib.Path, years: list[int]) -> None:
    import h5py

    header, transform = read_header(terrain)
    west, south, east, north = grid_bounds_lonlat(header, transform)
    with h5py.File(states) as f:
        lat, lon, time = f["latitude"][:], f["longitude"][:], f["time"][:]
        pad = 0.02
        rows = np.where((lat >= south - pad) & (lat <= north + pad))[0]
        cols = np.where((lon >= west - pad) & (lon <= east + pad))[0]
        r0, r1, c0, c1 = rows.min(), rows.max() + 1, cols.min(), cols.max() + 1
        dy, dx = (lat[r1 - 1] - lat[r0]) / (r1 - r0 - 1), (lon[c1 - 1] - lon[c0]) / (c1 - c0 - 1)
        # Pixel edges from the cell-centre coordinates (latitude runs north to south).
        src_transform = Affine(dx, 0, lon[c0] - dx / 2, 0, dy, lat[r0] - dy / 2)
        for year in years:
            t = int(np.where(time == year)[0][0])
            data = f["LULC_states"][t, r0:r1, c0:c1]
            grid = np.full((header["rows"], header["cols"]), NODATA, dtype="<u2")
            reproject(
                data, grid, src_transform=src_transform, src_crs="EPSG:4326", src_nodata=99,
                dst_transform=transform, dst_crs=header["crs"], dst_nodata=NODATA,
                resampling=Resampling.nearest, init_dest_nodata=False,
            )
            write(out_prefix.parent / f"{out_prefix.name}-{year}", grid, header,
                  "HILDA+ GLOB-1.0-f, Winkler et al. 2021, CC BY 4.0", year=year)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="source", required=True)
    for name in ("worldcover", "corine-at", "hilda"):
        p = sub.add_parser(name)
        p.add_argument("terrain", type=pathlib.Path)
        p.add_argument("out", type=pathlib.Path)
        if name == "worldcover":
            p.add_argument("--year", type=int, default=2021)
        elif name == "corine-at":
            p.add_argument("shapefile", type=pathlib.Path)
        else:
            p.add_argument("states", type=pathlib.Path)
            p.add_argument("years", type=int, nargs="+")
    args = parser.parse_args()
    if args.source == "worldcover":
        worldcover(args.terrain, args.out, args.year)
    elif args.source == "corine-at":
        corine_at(args.terrain, args.out, args.shapefile)
    else:
        hilda(args.terrain, args.out, args.states, args.years)


if __name__ == "__main__":
    main()
