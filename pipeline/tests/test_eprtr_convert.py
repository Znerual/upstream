"""Tests of the join of re-registered facilities (pipeline/eprtr_convert.py).

Run: uv run --project pipeline python -I pipeline/tests/test_eprtr_convert.py
"""

import importlib.util
import pathlib
import unittest

SPEC = importlib.util.spec_from_file_location(
    "eprtr_convert", pathlib.Path(__file__).resolve().parent.parent / "eprtr_convert.py")
eprtr_convert = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(eprtr_convert)


def works(lat: float, lon: float, national: str = "") -> dict:
    return {"name": "works", "lat": lat, "lon": lon, "national_id": national, "activity": "4(c)"}


class JoinReregistered(unittest.TestCase):
    def test_one_national_id_joins_records_at_two_places(self):
        # The old record lies 37 km from the works; the newer one keeps its position.
        facilities = {"old": works(48.02, 14.04, "N1"), "new": works(48.29, 14.32, "N1")}
        rows, joined = eprtr_convert.join_reregistered(
            {("old", "tn", 2008): [500.0, 0.0], ("new", "tn", 2018): [400.0, 0.0]}, facilities, 0.002)
        self.assertEqual(joined, 1)
        self.assertEqual({k[0] for k in rows}, {"new"})

    def test_records_of_the_same_year_and_distant_works_stay_apart(self):
        facilities = {"a": works(48.0, 14.0, "N1"), "b": works(48.0, 14.0, "N1"), "c": works(47.0, 13.0)}
        rows, joined = eprtr_convert.join_reregistered(
            {("a", "tn", 2008): [1.0, 0.0], ("b", "tn", 2008): [2.0, 0.0], ("c", "tn", 2010): [3.0, 0.0]},
            facilities, 0.002)
        self.assertEqual((joined, len(rows)), (0, 3))

    def test_an_empty_national_id_joins_nothing(self):
        facilities = {"a": works(48.0, 14.0), "b": works(47.0, 13.0)}
        _, joined = eprtr_convert.join_reregistered(
            {("a", "tn", 2008): [1.0, 0.0], ("b", "tn", 2010): [2.0, 0.0]}, facilities, 0.002)
        self.assertEqual(joined, 0)


if __name__ == "__main__":
    unittest.main()
