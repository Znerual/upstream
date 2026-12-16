"""Land cover of the catchment above every river water body, for the ecology survey (pipeline/ecology_reaches.py,
docs/modules/ecology.md).

The nutrient and organic pollution of a river comes from its whole catchment, not only from its corridor: the share of
cropland and of built-up land upstream is the predictor with the most skill on the biology for organic and nutrient
pollution (Allan 2004, Annual Review of Ecology, Evolution, and Systematics 35, 257-284, on land use and stream
ecosystems; docs/validation). The shares are counted on the land-cover raster of the landcover step along the flow
directions of the units, at the cell of the water body whose catchment is nearest to the published one.
"""

import json
import pathlib

import numpy as np
import shapely

# D8 codes of upstream-cli (0 north, clockwise), as row and column steps; every other code ends the flow path.
STEPS = [(-1, 0), (-1, 1), (0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1)]
# ESA WorldCover classes.
CROPLAND, BUILT = 40, 50
NAMES = ["cropland", "built"]


def downstream(codes: np.ndarray) -> np.ndarray:
    """Flat index of the next cell of every cell of a D8 grid, -1 at the end of a flow path."""
    rows, cols = codes.shape
    r, c = np.divmod(np.arange(codes.size), cols)
    out = np.full(codes.size, -1, dtype=np.int64)
    flat = codes.ravel()
    for k, (dr, dc) in enumerate(STEPS):
        here = np.flatnonzero(flat == k)
        rr, cc = r[here] + dr, c[here] + dc
        inside = (rr >= 0) & (rr < rows) & (cc >= 0) & (cc < cols)
        out[here[inside]] = rr[inside] * cols + cc[inside]
    return out


def accumulate(down: np.ndarray, values: np.ndarray) -> np.ndarray:
    """Sum of every column of `values` (cells, columns) over each cell and all cells above it."""
    total = values.astype(np.float64)
    waiting = np.bincount(down[down >= 0], minlength=len(down))
    front = np.flatnonzero(waiting == 0)
    while len(front):
        front = front[down[front] >= 0]
        target = down[front]
        np.add.at(total, target, total[front])
        np.subtract.at(waiting, target, 1)
        target = np.unique(target)
        front = target[waiting[target] == 0]
    return total


def shares(units_dir: pathlib.Path, landcover: pathlib.Path, directions: pathlib.Path, bodies) -> dict:
    """{water body: [cropland share, built-up share of its catchment]} for the rows of `bodies` (PK, DETAIL_EZGKM2,
    geometry in the projection of the labels); bodies outside the grid are left out. `directions`: D8 codes per cell."""
    meta = json.loads((units_dir / "labels.json").read_text())
    shape = meta["rows"], meta["cols"]
    x0, dx, _, y0, _, dy = meta["transform"]
    about = json.loads(landcover.with_suffix(".json").read_text())
    cover = np.fromfile(landcover, dtype=about["dtype"])
    codes = np.fromfile(directions, dtype=np.uint8).reshape(shape)
    if cover.size != codes.size:
        raise SystemExit(f"{landcover}: {cover.size} cells, the units have {codes.size}")
    known = (cover != about.get("nodata")) & (cover > 0)
    total = accumulate(downstream(codes), np.column_stack([np.ones(codes.size), known, cover == CROPLAND, cover == BUILT]))
    km2 = total[:, 0] * abs(dx * dy) / 1e6
    out = {}
    for name, area, line in zip(bodies["PK"].astype(str).str.strip(), bodies["DETAIL_EZGKM2"], bodies.geometry.values):
        if line is None or line.is_empty:
            continue
        xy = shapely.get_coordinates(shapely.segmentize(line, 0.75 * abs(dx)))
        r, c = np.floor((xy[:, 1] - y0) / dy).astype(int), np.floor((xy[:, 0] - x0) / dx).astype(int)
        # The line of the plan and the flow path of the grid differ by up to a cell.
        near = [((r + i), (c + j)) for i in (-1, 0, 1) for j in (-1, 0, 1)]
        cells = np.unique(np.concatenate([
            a[(a >= 0) & (a < shape[0]) & (b >= 0) & (b < shape[1])] * shape[1]
            + b[(a >= 0) & (a < shape[0]) & (b >= 0) & (b < shape[1])] for a, b in near]))
        cells = cells[total[cells, 1] > 0] if len(cells) else cells
        if not len(cells):
            continue
        published = float(str(area).replace(",", ".")) if str(area) not in ("nan", "None", "") else 0.0
        target = published if published > 0 else km2[cells].max()
        cell = cells[np.argmin(np.abs(np.log(km2[cells] / target)))]
        out[name] = (total[cell, 2:] / total[cell, 1]).tolist()
    return out
