"""Tests of the irrigated share by district (pipeline/irrigation_districts.py).

Run: uv run --project pipeline python -I pipeline/tests/test_irrigation_districts.py
"""

import importlib.util
import pathlib
import unittest

import numpy as np

SPEC = importlib.util.spec_from_file_location(
    "irrigation_districts", pathlib.Path(__file__).resolve().parent.parent / "irrigation_districts.py")
districts = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(districts)


class IrrigationDistricts(unittest.TestCase):
    def test_the_longest_prefix_wins_and_codes_abroad_have_no_district(self):
        codes = np.array([0, 10713, 10101, 30801, 500000000])
        found = districts.district_of(codes, [["107"], ["1"], ["308", "9"]])
        self.assertEqual(found.tolist(), [-1, 0, 1, 2, -1])

    def test_the_scale_gives_the_area_of_the_district(self):
        area, share = np.array([100.0, 100.0]), np.array([0.9, 0.3])
        self.assertAlmostEqual(districts.scale_for(area, share, 60.0), 0.5)
        # The first crop is wholly irrigated; the second carries the rest.
        self.assertAlmostEqual(districts.scale_for(area, share, 160.0), 2.0)
        with self.assertRaises(SystemExit):
            districts.scale_for(area, np.array([0.9, 0.0]), 160.0)

    def test_a_cell_weighs_as_much_as_the_water_of_its_body(self):
        # Body 1: 1,000 m3 on 2 ha of irrigable crops = 50 mm; body 2 has no wells; index 0 = outside.
        weight = districts.body_weight(np.array([1, 1, 2, 0]), np.ones(4), np.array([0.0, 1000.0, 0.0]), 2.0)
        self.assertEqual(weight.tolist(), [52.0, 52.0, 2.0, 2.0])


if __name__ == "__main__":
    unittest.main()
