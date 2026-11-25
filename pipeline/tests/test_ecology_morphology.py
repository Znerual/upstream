"""Tests of the morphology inputs of the ecology survey (pipeline/ecology_reaches.py, docs/modules/ecology.md).

Run: uv run --project pipeline python -I pipeline/tests/test_ecology_morphology.py
"""

import importlib.util
import math
import pathlib
import unittest

import shapely

SPEC = importlib.util.spec_from_file_location(
    "ecology_reaches", pathlib.Path(__file__).resolve().parent.parent / "ecology_reaches.py")
ecology_reaches = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ecology_reaches)


class Morphology(unittest.TestCase):
    def test_survey_classes_are_read_from_their_texts(self):
        self.assertEqual(ecology_reaches.morph_class("3 - verbaut"), 3)
        self.assertEqual(ecology_reaches.morph_class("1 - natürlich"), 1)
        self.assertEqual(ecology_reaches.morph_class("Nicht bewertet"), 0)
        self.assertEqual(ecology_reaches.morph_class(None), 0)
        self.assertEqual(ecology_reaches.morph_class(""), 0)

    def test_a_straight_line_is_straight_and_a_meander_is_not(self):
        straight = shapely.LineString([(0, 0), (3000, 0)])
        # A sine meander with a sinuosity of about 1.5.
        xs = [i * 10.0 for i in range(301)]
        meander = shapely.LineString([(x, 300.0 * math.sin(x / 150.0)) for x in xs])
        _, _, flags, km = ecology_reaches.straight_flags([straight], 100.0)
        self.assertEqual(len(flags), 30)
        self.assertTrue(flags.all())
        self.assertAlmostEqual(km.sum(), 3.0)
        _, _, flags, _ = ecology_reaches.straight_flags([meander], 100.0)
        self.assertFalse(flags.any())
        # Lines shorter than the window are left out.
        _, _, flags, _ = ecology_reaches.straight_flags([shapely.LineString([(0, 0), (500, 0)])], 100.0)
        self.assertEqual(len(flags), 0)


if __name__ == "__main__":
    unittest.main()
