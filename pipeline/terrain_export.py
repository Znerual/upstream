"""Export a low-resolution terrain package for the game front end.

Reads the 25 m terrain model and the catchment products of `catchment.py`, block-averages
the terrain to a coarser game grid, and writes a package the Godot front end loads:
- <out>/terrain.json: grid size, cell size, origin (upper-left corner, EPSG:3035 metres),
  elevation range, band table, outlet position and the river polylines;
- <out>/elevation.f32: little-endian float32 grid, row-major, north row first, metres
  above sea level (block mean of the 25 m terrain);
- <out>/mask.u8: 1 for cells whose centre lies in the catchment, else 0;
- <out>/band.u8: elevation band index per cell (as in bands.csv), 255 outside the
  catchment.

The simulation inputs next to the catchment directory (bands.csv, forcing_bands.csv,
discharge.csv, params-*.txt) are copied into <out> so the package is self-contained.

Rivers are D8 streams traced on the 25 m terrain (pyflwdir, Eilander et al. 2021, Hydrol.
Earth Syst. Sci. 25, 5287) inside the catchment where the upstream area exceeds a
threshold. Each polyline lists points about 200 m apart in game-grid coordinates (x to
the east, y to the south, unit: cells) with the upstream area in km2 at each point.

Usage: uv run --project pipeline python -I pipeline/terrain_export.py DEM.tif CATCHMENT_DIR OUT_DIR
       [--block 10] [--margin-cells 6] [--river-km2 3]
"""

import argparse
import json
import pathlib
import shutil

import numpy as np
import pyflwdir
import rasterio

NODATA_BAND = 255
POINT_SPACING_CELLS = 8  # on the 25 m grid


def block_mean(values: np.ndarray, valid: np.ndarray, block: int) -> np.ndarray:
    """Mean of the valid 25 m cells in each block x block window (NaN if none)."""
    rows, cols = (values.shape[0] // block) * block, (values.shape[1] // block) * block
    v = np.where(valid, values, 0.0)[:rows, :cols].astype(np.float64)
    n = valid[:rows, :cols].astype(np.float64)
    shape = (rows // block, block, cols // block, block)
    total, count = v.reshape(shape).sum(axis=(1, 3)), n.reshape(shape).sum(axis=(1, 3))
    return np.where(count > 0, total / np.maximum(count, 1), np.nan)


def block_mode_band(band: np.ndarray, block: int) -> np.ndarray:
    """Most frequent catchment band per block; NODATA_BAND unless the block is mostly inside."""
    rows, cols = (band.shape[0] // block) * block, (band.shape[1] // block) * block
    windows = band[:rows, :cols].reshape(rows // block, block, cols // block, block)
    windows = windows.transpose(0, 2, 1, 3).reshape(rows // block, cols // block, block * block)
    out = np.full(windows.shape[:2], NODATA_BAND, dtype=np.uint8)
    for r in range(out.shape[0]):
        for c in range(out.shape[1]):
            cell = windows[r, c]
            inside = cell[cell != NODATA_BAND]
            if inside.size * 2 > cell.size:
                out[r, c] = np.bincount(inside).argmax()
    return out


def trace_rivers(dem, nodata, transform, mask, threshold_km2, origin_row, origin_col, block):
    """River polylines inside the mask, in game-grid cells relative to the crop."""
    flw = pyflwdir.from_dem(data=dem, nodata=nodata, transform=transform, latlon=False)
    area = flw.upstream_area(unit="km2")
    stream = (area >= threshold_km2) & mask
    flat_stream = stream.ravel()
    flat_area = area.ravel()
    downstream = flw.idxs_ds
    width = dem.shape[1]
    has_upstream = np.zeros(flat_stream.size, dtype=bool)
    heads_candidates = np.flatnonzero(flat_stream)
    ds = downstream[heads_candidates]
    keep = flat_stream[ds] & (ds != heads_candidates)
    has_upstream[ds[keep]] = True
    heads = heads_candidates[~has_upstream[heads_candidates]]

    def point(idx):
        r, c = divmod(int(idx), width)
        return [
            round((c + 0.5 - origin_col) / block, 3),
            round((r + 0.5 - origin_row) / block, 3),
            round(float(flat_area[idx]), 3),
        ]

    visited = np.zeros(flat_stream.size, dtype=bool)
    lines = []
    for head in heads:
        idx, path = int(head), []
        while True:
            path.append(idx)
            nxt = int(downstream[idx])
            if nxt == idx or not flat_stream[nxt]:
                break
            idx = nxt
            if visited[idx]:
                path.append(idx)
                break
            visited[idx] = True
        sampled = path[::POINT_SPACING_CELLS]
        if sampled[-1] != path[-1]:
            sampled.append(path[-1])
        if len(sampled) >= 2:
            lines.append([point(i) for i in sampled])
    return lines


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("dem", type=pathlib.Path)
    parser.add_argument("catchment", type=pathlib.Path, help="output dir of catchment.py")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--block", type=int, default=10, help="25 m cells per game cell side")
    parser.add_argument("--margin-cells", type=int, default=6, help="game cells around the catchment")
    parser.add_argument("--river-km2", type=float, default=3.0, help="minimum upstream area of a river")
    args = parser.parse_args()

    with rasterio.open(args.dem) as src:
        dem, transform, nodata = src.read(1), src.transform, src.nodata
        crs = src.crs.to_string()
    with rasterio.open(args.catchment / "mask.tif") as src:
        mask = src.read(1) > 0
    with rasterio.open(args.catchment / "bands.tif") as src:
        band = src.read(1)
    summary = json.loads((args.catchment / "catchment.json").read_text())

    block, margin = args.block, args.margin_cells * args.block
    rows, cols = np.nonzero(mask)
    r0 = max(0, (rows.min() - margin) // block * block)
    c0 = max(0, (cols.min() - margin) // block * block)
    r1 = min(dem.shape[0], rows.max() + margin)
    c1 = min(dem.shape[1], cols.max() + margin)
    r1, c1 = r0 + (r1 - r0) // block * block, c0 + (c1 - c0) // block * block
    window = (slice(r0, r1), slice(c0, c1))

    valid = dem != nodata
    crop_dem, crop_valid = dem[window], valid[window]
    elevation = block_mean(crop_dem, crop_valid, block)
    elevation = np.where(np.isnan(elevation), np.nanmin(elevation), elevation).astype(np.float32)
    game_band = block_mode_band(band[window], block)
    game_mask = (game_band != NODATA_BAND).astype(np.uint8)

    lines = trace_rivers(dem, nodata, transform, mask, args.river_km2, r0, c0, block)

    outlet_x, outlet_y = summary["outlet_snapped"]
    x0, y0 = transform * (c0, r0)
    cell_m = abs(transform.a) * block
    height, width = elevation.shape
    header = {
        "crs": crs,
        "width": width,
        "height": height,
        "cell_m": cell_m,
        "origin_x": x0,
        "origin_y": y0,
        "elevation_min_m": float(elevation.min()),
        "elevation_max_m": float(elevation.max()),
        "outlet_cell": [round((outlet_x - x0) / cell_m, 3), round((y0 - outlet_y) / cell_m, 3)],
        "bands": summary["bands"],
        "rivers": lines,
    }
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "terrain.json").write_text(json.dumps(header, separators=(",", ":")))
    elevation.astype("<f4").tofile(args.out / "elevation.f32")
    game_mask.tofile(args.out / "mask.u8")
    game_band.tofile(args.out / "band.u8")
    inputs = args.catchment.resolve().parent
    for name in ["bands.csv", "forcing_bands.csv", "discharge.csv", *sorted(p.name for p in inputs.glob("params-*.txt"))]:
        if (inputs / name).exists():
            shutil.copy2(inputs / name, args.out / name)
    print(
        f"grid {width} x {height} cells of {cell_m:.0f} m, {int(game_mask.sum())} in catchment, "
        f"{len(lines)} river lines, elevation {elevation.min():.0f}-{elevation.max():.0f} m"
    )


if __name__ == "__main__":
    main()
