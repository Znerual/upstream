"""Tests of the limit levels of the sub-regions (pipeline/irrigation_zones.py).

Run: uv run --project pipeline python -I pipeline/tests/test_irrigation_zones.py
"""

import importlib.util
import pathlib
import unittest

SPEC = importlib.util.spec_from_file_location(
    "irrigation_zones", pathlib.Path(__file__).resolve().parent.parent / "irrigation_zones.py")
zones = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(zones)


class IrrigationZones(unittest.TestCase):
    def test_the_depths_count_standard_deviations_below_the_mean(self):
        # 0 to 10: mean 5, population variance 10. The lowest tenth ends at the value 1.
        limit, warning = zones.depths([float(v) for v in range(10, -1, -1)])
        self.assertAlmostEqual(limit, 5.0 / 10.0**0.5)
        self.assertAlmostEqual(warning, 4.0 / 10.0**0.5)

    def test_two_of_three_wells_are_below_the_middle_one(self):
        self.assertEqual(zones.middle([(3.0, 1.0), (1.0, 0.5), (2.0, 0.7)]), (2.0, 0.7))


if __name__ == "__main__":
    unittest.main()
