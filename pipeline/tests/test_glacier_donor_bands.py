"""Tests of the band table of a glacier donor (pipeline/glacier_donor_bands.py).

Run: uv run --project pipeline python -I pipeline/tests/test_glacier_donor_bands.py
"""

import importlib.util
import pathlib
import unittest

SPEC = importlib.util.spec_from_file_location(
    "glacier_donor_bands", pathlib.Path(__file__).resolve().parent.parent / "glacier_donor_bands.py")
glacier_donor_bands = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(glacier_donor_bands)


def band(glacier: str, **extra: str) -> dict:
    return {"glacier": glacier, "area_km2": "1.0", **extra}


class GlacierDonorBands(unittest.TestCase):
    def test_outlines_take_their_own_factor_and_small_ones_that_of_their_group(self):
        country = [band("2125", precipitation_factor="1.2"), band("2125", precipitation_factor="1.2"),
                   band("2133", precipitation_factor="0.8")]
        factor = glacier_donor_bands.factors(country)
        rows = glacier_donor_bands.with_factors(
            [band("2125"), band("2133"), band("2055")], factor, {"group-2-small": 1.5}, 1000)
        self.assertEqual([r["precipitation_factor"] for r in rows], ["1.2000", "0.8000", "1.5000"])

    def test_contradicting_or_missing_factors_are_errors(self):
        with self.assertRaises(ValueError):
            glacier_donor_bands.factors(
                [band("1", precipitation_factor="1.0"), band("1", precipitation_factor="1.1")])
        with self.assertRaises(ValueError):
            glacier_donor_bands.with_factors([band("3001")], {}, {"group-2-small": 1.0}, 1000)


if __name__ == "__main__":
    unittest.main()
