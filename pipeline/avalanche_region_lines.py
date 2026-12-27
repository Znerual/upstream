"""Outlines of the warning regions of the avalanche model for the map of a game package (docs/modules/avalanche.md, section 3): format conversion only.

Takes the raster of the regions that `avalanche_tables.py` writes, so the lines enclose the same terrain as the tables. Every line between two regions
stands once. Simplified to a quarter of a display cell without gaps between neighbours, in display-grid cells as `borders.json` (x to the east, z to the
south, from the upper-left corner of `terrain.json`):

    {"format": 1, "lines": [{"regions": ["AT-07-01", "AT-07-02-01"], "points": [[x, z], ...]}, ...]}

`regions` holds the codes on both sides; one code only where the line is the outer edge of all regions.
"""

import json
import pathlib
from collections import defaultdict
from itertools import pairwise

import numpy as np
import shapely
from rasterio.features import shapes
from rasterio.transform import Affine

NAME = "region_lines.json"
NONE = 65535


def outlines(regions: np.ndarray, grid: Affine, tolerance: float) -> dict[tuple[int, ...], list[np.ndarray]]:
    """Lines by the one or two regions beside them, from a raster of region numbers."""
    found = [(int(v), shapely.geometry.shape(s)) for s, v in shapes(regions.astype("int32"), mask=regions != NONE, transform=grid)]
    simple = shapely.coverage_simplify(np.array([g for _, g in found], dtype=object), tolerance)
    beside = defaultdict(set)
    for (region, _), polygon in zip(found, simple):
        for ring in shapely.get_rings(polygon):
            points = [tuple(p) for p in shapely.get_coordinates(ring)]
            for a, b in pairwise(points):
                beside[(min(a, b), max(a, b))].add(region)
    segments = defaultdict(list)
    for segment, both in beside.items():
        segments[tuple(sorted(both))].append(segment)
    return {both: [shapely.get_coordinates(g) for g in shapely.get_parts(shapely.line_merge(shapely.multilinestrings(s)))]
            for both, s in sorted(segments.items())}


def write(out: pathlib.Path, regions: np.ndarray, grid: Affine, ids: list[str], terrain: dict) -> None:
    """Writes `region_lines.json` into `out`; `terrain`: header of the display grid of the package."""
    x0, y0, cell = terrain["origin_x"], terrain["origin_y"], terrain["cell_m"]
    lines = [{"regions": [ids[r] for r in both], "points": [[round((x - x0) / cell, 2), round((y0 - y) / cell, 2)] for x, y in line]}
             for both, parts in outlines(regions, grid, cell / 4).items() for line in parts]
    (out / NAME).write_text(json.dumps({"format": 1, "lines": lines}, separators=(",", ":")) + "\n")
