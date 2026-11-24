"""Tests of the Heft 451 row parser and the population tables abroad (bavaria_heft451.py, population_abroad.py).

Run: uv run --project pipeline python -I pipeline/tests/test_population_abroad.py
"""

import importlib.util
import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


heft = load("bavaria_heft451")
abroad = load("population_abroad")

# Ainring (AGS 09172111) as the scan prints it, and Munich's GENESIS values (31 December).
AINRING = "111     Ainring ..............      3295,00       1515       1694       2284           2747       3355       5970       5830       6483       8099         1"
GENESIS = {1960: 5850, 1970: 6600, 1990: 8300}


class Heft451Rows(unittest.TestCase):
    def test_a_clean_row_parses_with_number_name_and_nine_values(self):
        rows, sums, totals, kreis, mode = heft.parse_page("172 Landkreis Berchtesgadener Land\n" + AINRING, None, None)
        self.assertEqual((kreis, mode), ("172", "municipalities"))
        self.assertEqual(rows, [("172", "111", "Ainring", [1515, 1694, 2284, 2747, 3355, 5970, 5830, 6483, 8099])])

    def test_ocr_letters_in_numbers_are_read_and_dashes_are_zero(self):
        self.assertEqual(heft.counts("- - 8ll 922 l215 1363 2338 1973 2232 9"), [0, 0, 811, 922, 1215, 1363, 2338, 1973,
                                                                                 2232])
        self.assertIsNone(heft.counts("807 811 922 ee 1215"))

    def test_sum_lines_and_city_rows(self):
        text = ("172 Landkreis Berchtesgadener Land\n"
                "     Summe    83985,97      27227      29136      36160          46774      59793      84336      81340      86287      90689\n"
                "        Kreisfreie Städte\n"
                "262     Passau ...............                  6971,32        16826    20607    28037          32226     33482      47789        47056     48797     48516     2\n")
        rows, sums, _, _, mode = heft.parse_page(text, None, None)
        self.assertEqual(sums[0][0], "172")
        self.assertEqual(sums[0][1][heft.I1950], 84336)
        self.assertEqual(mode, "cities")
        self.assertEqual(rows[0][0], "262")
        self.assertIsNone(rows[0][1])
        self.assertEqual(rows[0][3][heft.I1950], 47789)

    def test_rows_are_checked_against_the_genesis_series(self):
        v = [1515, 1694, 2284, 2747, 3355, 5970, 5830, 6483, 8099]
        self.assertTrue(heft.row_ok(v, GENESIS))
        shifted = v[1:] + [1]  # a misaligned row
        self.assertFalse(heft.row_ok(shifted, GENESIS))
        misread = v.copy()
        misread[heft.I1950] = 59700  # an extra digit in 1950
        self.assertFalse(heft.row_ok(misread, GENESIS))

    def test_municipality_key_from_number_or_name(self):
        members = {"09172111": "Ainring", "09172116": "Berchtesgaden, M"}
        self.assertEqual(heft.match_ags("172", "111", "Ainring", members), "09172111")
        self.assertEqual(heft.match_ags("172", "7l6", "Berchtesgaden, M", members), "09172116")
        self.assertIsNone(heft.match_ags("172", "999", "Somewhere else", members))


class AbroadTables(unittest.TestCase):
    def test_zone_codes_take_the_digits_of_the_lau_id(self):
        self.assertEqual(abroad.zone_code("09162000", 100_000_000), 109_162_000)
        self.assertEqual(abroad.zone_code("CH0182", 600_000_000), 600_000_182)
        self.assertEqual(abroad.zone_code("582786", 200_000_000), 200_582_786)

    def test_proxy_index_sums_the_complete_keys(self):
        rows = {
            "09772111": [(1950.7, 100, "a"), (1961.0, 120, "b")],
            "09772112": [(1950.7, 50, "a"), (1961.0, 55, "b")],
            "09772444": [(1961.0, 0, "b")],  # an unincorporated area without a 1950 value
            "09162000": [(1950.7, 999, "a"), (1961.0, 999, "b")],  # another prefix
        }
        self.assertEqual(abroad.bavaria_index(rows, "0977"), [(1950.7, 150.0), (1961.0, 175.0)])

    def test_interpolation_holds_outside_the_nodes(self):
        nodes = [(1950.5, 10.0), (1975.5, 20.0)]
        self.assertAlmostEqual(abroad.interpolate(nodes, 1963.0), 15.0)
        self.assertEqual(abroad.interpolate(nodes, 1980.0), 20.0)


if __name__ == "__main__":
    unittest.main()
