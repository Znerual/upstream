"""Tests of the glacier records the model is compared with (pipeline/glacier_geodetic.py, glacier_response.py).

Run: uv run --project pipeline python -I pipeline/tests/test_glacier_response.py
"""

import pathlib
import sys
import unittest

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import glacier_geodetic
import glacier_response


class GlacierRecords(unittest.TestCase):
    def test_parts_of_a_split_glacier_are_weighted_by_their_area(self):
        result = glacier_geodetic.balances([("7", 3.0, -20.0, 1.0), ("7", 1.0, 0.0, 5.0), ("8", 2.0, 10.0, 2.0)], 20.0)
        # -15 m in 20 years are -0.75 m of ice a year, times 850 kg m-3.
        self.assertAlmostEqual(result["7"][1], -0.75 * 850)
        self.assertEqual(result["7"][0], 4.0)
        self.assertAlmostEqual(result["8"][1], 425.0)
        self.assertAlmostEqual(result["7"][2], 2.0 / 20 * 850)

    def test_consecutive_periods_are_weighted_by_their_length_with_independent_errors(self):
        result = glacier_geodetic.combine([(5.0, {"7": (4.0, -600.0, 300.0), "8": (1.0, 0.0, 1.0)}), (10.0, {"7": (4.0, -900.0, 200.0)})])
        self.assertEqual(set(result), {"7"})
        self.assertAlmostEqual(result["7"][1], -800.0)
        self.assertAlmostEqual(result["7"][2], (1500.0**2 + 2000.0**2) ** 0.5 / 15)

    def test_a_point_beside_the_ice_takes_the_nearest_outline_within_reach(self):
        grid = np.zeros((9, 9), "<u4")
        grid[2, 2], grid[2, 7] = 4, 5
        self.assertEqual(glacier_geodetic.nearest_outline(grid, 2, 2, 3), 4)
        self.assertEqual(glacier_geodetic.nearest_outline(grid, 2, 5, 3), 5)
        self.assertEqual(glacier_geodetic.nearest_outline(grid, 8, 2, 3), 0)

    def test_the_sensitivity_and_the_change_are_those_of_the_series(self):
        summer = {y: 5.0 + 0.1 * (y - 1980) + (y % 3) for y in range(1980, 2020)}
        observed = {y: -500.0 * t for y, t in summer.items()}
        modelled = {y: 100.0 - 250.0 * t for y, t in summer.items()}
        s = glacier_response.compare(observed, modelled, summer, 1999)
        self.assertAlmostEqual(s["sensitivity"][0], -500.0)
        self.assertAlmostEqual(s["sensitivity"][1], -250.0)
        self.assertAlmostEqual(s["change"][0], 2 * s["change"][1])
        self.assertIsNone(glacier_response.compare({1980: 1.0}, modelled, summer, 1999))


if __name__ == "__main__":
    unittest.main()
