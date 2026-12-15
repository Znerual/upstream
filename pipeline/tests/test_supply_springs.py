"""Tests of the spring catchments of the supply lines (pipeline/supply_springs.py).

Run: uv run --project pipeline python -I pipeline/tests/test_supply_springs.py
"""

import importlib.util
import json
import pathlib
import tempfile
import unittest

import numpy as np

SPEC = importlib.util.spec_from_file_location(
    "supply_springs", pathlib.Path(__file__).resolve().parent.parent / "supply_springs.py")
supply_springs = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(supply_springs)

NO_UNIT = 0xFFFFFFFF
# 1 km cells, north up: column c spans x = 1000 c to 1000 (c + 1), row r spans y = -1000 r to -1000 (r + 1).
TRANSFORM = [0.0, 1000.0, 0.0, 0.0, 0.0, -1000.0]


class SpringUnits(unittest.TestCase):
    def test_split_follows_the_karst_area_and_adds_up(self):
        karst = np.array([[1.0, 1.0, 0.5, 0.5, 1.0]])
        labels = np.array([[0, 0, 1, 1, 2]])
        parts = supply_springs.spring_units([(0.0, -500.0)], 3.0, labels, karst, TRANSFORM, NO_UNIT)
        self.assertEqual(list(parts), [0, 1])
        self.assertAlmostEqual(parts[0], 2 / 3)
        self.assertAlmostEqual(parts[1], 1 / 3)

    def test_finer_units_split_the_same_catchment(self):
        karst = np.ones((8, 8))
        row, col = np.mgrid[:8, :8]
        coarse, fine = (row // 4) * 2 + col // 4, (row // 2) * 4 + col // 2
        points = [(3000.0, -3000.0)]
        a = supply_springs.spring_units(points, 20.0, coarse, karst, TRANSFORM, NO_UNIT, min_part=0.0)
        b = supply_springs.spring_units(points, 20.0, fine, karst, TRANSFORM, NO_UNIT, min_part=0.0)
        self.assertGreater(len(b), len(a))
        # Parts of the fine units inside a coarse unit add up to the part of the coarse unit.
        for unit, part in a.items():
            inside = {int(f) for f in np.unique(fine[coarse == unit])}
            self.assertAlmostEqual(sum(b.get(f, 0.0) for f in inside), part)

    def test_several_points_small_parts_and_cells_without_unit(self):
        karst = np.ones((1, 10))
        labels = np.array([[0, 0, 0, NO_UNIT, NO_UNIT, NO_UNIT, NO_UNIT, 1, 1, 1]])
        parts = supply_springs.spring_units([(0.0, -500.0), (10000.0, -500.0)], 6.0, labels, karst, TRANSFORM, NO_UNIT)
        self.assertEqual({u: round(p, 6) for u, p in parts.items()}, {0: 0.5, 1: 0.5})
        self.assertEqual(supply_springs.spring_units([(0.0, 0.0)], 5.0, labels, 0 * karst, TRANSFORM, NO_UNIT), {})

    def test_karst_grid_reads_classes_by_name(self):
        with tempfile.TemporaryDirectory() as folder:
            base = pathlib.Path(folder)
            (base / "rock.json").write_text(json.dumps({"rows": 1, "cols": 3, "classes": {"0": "lime", "1": "clay"}}))
            np.array([0, 1, 255], dtype="u1").tofile(base / "rock.bin")
            (base / "karst.csv").write_text("# note\nclass,karst_share\nlime,0.5\n")
            grid = supply_springs.karst_grid(base / "rock", base / "karst.csv")
        self.assertEqual(grid.tolist(), [[0.5, 0.0, 0.0]])


if __name__ == "__main__":
    unittest.main()
