"""Places river monitoring stations on the cells of a unit network by the size of their catchment (validation only)."""

import json
import pathlib

import numpy as np

NO_UNIT = 0xFFFFFFFF


class Network:
    """The labels and upstream areas of a units folder."""

    def __init__(self, units: pathlib.Path):
        header = json.loads((units / "labels.json").read_text())
        shape = header["rows"], header["cols"]
        self.crs = header["crs"]
        self.labels = np.fromfile(units / "labels.bin", dtype="<u4").reshape(shape)
        self.upstream = np.fromfile(units / "upstream_km2.bin", dtype="<f4").reshape(shape)
        self.x0, self.dx, _, self.y0, _, self.dy = header["transform"]

    def place(self, x: float, y: float, area_km2: float | None, radius: int, tolerance: float = 0.3):
        """(unit, upstream km2) of the cell within `radius` cells whose catchment is nearest to `area_km2`, or of the
        largest river without one; None outside the units or when the catchment is off by more than `tolerance`."""
        row, col = int((y - self.y0) / self.dy), int((x - self.x0) / self.dx)
        rows, cols = self.labels.shape
        r0, r1 = max(row - radius, 0), min(row + radius + 1, rows)
        c0, c1 = max(col - radius, 0), min(col + radius + 1, cols)
        if r0 >= r1 or c0 >= c1:
            return None
        labels, upstream = self.labels[r0:r1, c0:c1], self.upstream[r0:r1, c0:c1]
        inside = (labels != NO_UNIT) & (upstream > 0)
        if not inside.any():
            return None
        if area_km2 is None or not area_km2 > 0:
            k = np.argmax(np.where(inside, upstream, -1.0))
        else:
            k = np.argmin(np.where(inside, np.abs(np.log(np.maximum(upstream, 1e-3) / area_km2)), np.inf))
            if abs(upstream.flat[k] / area_km2 - 1.0) > tolerance:
                return None
        return int(labels.flat[k]), float(upstream.flat[k])
