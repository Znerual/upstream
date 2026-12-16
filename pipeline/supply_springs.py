"""Spring catchments of the supply lines on the units of a network (used by supply_transfers.py).

A long-distance main collects the springs of a whole massif, not those of the unit under one coordinate. The catchment is
therefore given as an area (`catchment_km2` of a `[[transfer]]` with `source = "spring"`) and placed on the karst cells of
the lithology map: the cells nearest to the spring points, until their karst area (cell area times the karst share of
the rock) reaches the catchment. Every unit then carries the part of the line's capacity that its cells have of that
area. The cells are the same on every unit size, so a finer network splits the same catchment among more units.
"""

import csv
import json
import pathlib

import numpy as np


def karst_grid(lithology: pathlib.Path, table: pathlib.Path) -> np.ndarray:
    """Karst share (0 to 1) of every cell of the lithology raster (prefix of .bin and .json) by the region's class
    table (`class,karst_share`, `#` comments); classes not listed and cells without rock data count as 0."""
    header = json.loads(lithology.with_suffix(".json").read_text())
    codes = np.fromfile(lithology.with_suffix(".bin"), dtype="u1").reshape(header["rows"], header["cols"])
    with open(table, newline="") as handle:
        share = {r["class"]: float(r["karst_share"])
                 for r in csv.DictReader(line for line in handle if not line.startswith("#"))}
    lookup = np.zeros(256)
    for code, name in header["classes"].items():
        lookup[int(code)] = share.get(name, 0.0)
    return lookup[codes]


def spring_units(points: list[tuple[float, float]], catchment_km2: float, labels: np.ndarray, karst: np.ndarray,
                 transform: list[float], no_unit: int, min_part: float = 0.01) -> dict[int, float]:
    """Part of the catchment in every unit, largest first. `points` are grid coordinates (x, y); units with less than
    `min_part` of it are left out and their part is given to the others. Empty without karst cells."""
    x0, dx, _, y0, _, dy = transform
    rows, cols = np.nonzero((karst > 0) & (labels != no_unit))
    x, y = x0 + (cols + 0.5) * dx, y0 + (rows + 0.5) * dy
    distance = np.min([np.hypot(x - px, y - py) for px, py in points], axis=0)
    order = np.argsort(distance, kind="stable")
    area = karst[rows, cols][order] * abs(dx * dy) / 1e6
    count = int(np.searchsorted(np.cumsum(area), catchment_km2)) + 1
    units = labels[rows, cols][order][:count].astype(np.int64)
    total = np.bincount(units, weights=area[:count]) if len(units) else np.zeros(0)
    if total.sum() <= 0:
        return {}
    part = total / total.sum()
    part[part < min_part] = 0.0
    part /= part.sum()
    return {int(u): float(part[u]) for u in np.argsort(-part, kind="stable") if part[u] > 0}
