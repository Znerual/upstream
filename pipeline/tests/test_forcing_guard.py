"""Tests of the forcing coverage guard in build_region.py.

Run: uv run --project pipeline python -I pipeline/tests/test_forcing_guard.py
"""

import importlib.util
import pathlib
import unittest

SPEC = importlib.util.spec_from_file_location(
    "build_region", pathlib.Path(__file__).resolve().parent.parent / "build_region.py")
build_region = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build_region)


class ForcingCoverageGuard(unittest.TestCase):
    def test_complete_package_passes(self):
        meta = {"gridded_coverage": [1.0, 0.8], "reanalysis_coverage": [1.0, 1.0]}
        self.assertEqual(build_region.forcing_coverage_problems(meta, 0.5), [])

    def test_unit_below_threshold_is_reported(self):
        meta = {"gridded_coverage": [1.0, 0.2, 0.0], "reanalysis_coverage": [1.0, 1.0, 1.0]}
        problems = build_region.forcing_coverage_problems(meta, 0.5)
        self.assertEqual(len(problems), 1)
        self.assertIn("unit 2: 0.0 %", problems[0])
        self.assertIn("2 units below 50 %", problems[0])

    def test_nan_coverage_counts_as_low(self):
        meta = {"gridded_coverage": [float("nan")], "reanalysis_coverage": [1.0]}
        self.assertEqual(len(build_region.forcing_coverage_problems(meta, 0.5)), 1)

    def test_package_without_coverage_record_warns(self):
        problems = build_region.forcing_coverage_problems({"units": 3}, 0.5)
        self.assertEqual(len(problems), 2)
        self.assertTrue(all("built before the coverage guard" in p for p in problems))


if __name__ == "__main__":
    unittest.main()
