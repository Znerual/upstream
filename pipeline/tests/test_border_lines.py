"""Tests of the border lines of the map (pipeline/border_lines.py).

Run: uv run --project pipeline python -I pipeline/tests/test_border_lines.py
"""

import importlib.util
import pathlib
import unittest

import shapely

SPEC = importlib.util.spec_from_file_location(
    "border_lines", pathlib.Path(__file__).resolve().parent.parent / "border_lines.py")
border_lines = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(border_lines)


class BorderLines(unittest.TestCase):
    def test_outline_is_split_by_the_nearest_neighbour(self):
        # Player 0..10 x 0..10; neighbour W west of x = 0, neighbour E east of x = 10.
        outline = shapely.LineString([(0, 0), (0, 5), (0, 10), (5, 10), (10, 10), (10, 5), (10, 0)])
        neighbours = {"W": shapely.box(-10, -5, 0, 15), "E": shapely.box(10, -5, 20, 15)}
        runs = border_lines.label_runs(outline, neighbours)
        self.assertEqual([code for code, _ in runs], ["W", "E"])
        # The runs share their joining vertex, so the outline has no gap.
        self.assertEqual(runs[0][1].coords[-1], runs[1][1].coords[0])
        self.assertAlmostEqual(sum(line.length for _, line in runs), outline.length)

    def test_lines_of_drops_points_and_merges_parts(self):
        geometry = shapely.GeometryCollection([
            shapely.Point(3, 3), shapely.LineString([(0, 0), (1, 0)]), shapely.LineString([(1, 0), (2, 0)])])
        lines = border_lines.lines_of(geometry)
        self.assertEqual(len(lines), 1)
        self.assertAlmostEqual(lines[0].length, 2.0)

    def test_cells_run_east_and_south_from_the_upper_left_corner(self):
        header = {"origin_x": 1000.0, "origin_y": 5000.0, "cell_m": 250.0, "width": 4, "height": 4}
        line = shapely.LineString([(1000.0, 5000.0), (1500.0, 4750.0)])
        self.assertEqual(border_lines.to_cells(line, header), [[0.0, 0.0], [2.0, 1.0]])
        self.assertEqual(border_lines.grid_box(header).bounds, (1000.0, 4000.0, 2000.0, 5000.0))


if __name__ == "__main__":
    unittest.main()
