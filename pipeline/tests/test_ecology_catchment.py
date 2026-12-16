"""Tests of the catchment land cover of the ecology survey (pipeline/ecology_catchment.py, docs/modules/ecology.md).

Run: uv run --project pipeline python -I pipeline/tests/test_ecology_catchment.py
"""

import importlib.util
import pathlib
import unittest

import numpy as np

SPEC = importlib.util.spec_from_file_location(
    "ecology_catchment", pathlib.Path(__file__).resolve().parent.parent / "ecology_catchment.py")
ecology_catchment = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ecology_catchment)


class Catchment(unittest.TestCase):
    def test_cells_add_up_along_the_flow_path(self):
        # Two branches join in the middle of the bottom row and leave the grid to the south.
        codes = np.array([[3, 4, 5], [2, 4, 6]], dtype=np.uint8)
        down = ecology_catchment.downstream(codes)
        self.assertEqual(down.tolist(), [4, 4, 4, 4, -1, 4])
        total = ecology_catchment.accumulate(down, np.column_stack([np.ones(6), [1, 0, 0, 0, 0, 1]]))
        self.assertEqual(total[4].tolist(), [6.0, 2.0])
        self.assertEqual(total[0].tolist(), [1.0, 1.0])

    def test_a_cell_without_direction_ends_the_path(self):
        down = ecology_catchment.downstream(np.array([[2, 254, 2]], dtype=np.uint8))
        self.assertEqual(down.tolist(), [1, -1, -1])


if __name__ == "__main__":
    unittest.main()
