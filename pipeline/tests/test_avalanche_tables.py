"""Unit tests of avalanche_tables.py: the regions in force on a day and the raster of shapes."""

import importlib.util
import json
import pathlib

import geopandas as gpd
import numpy as np
import pandas as pd
from rasterio.transform import Affine
from shapely.geometry import box

spec = importlib.util.spec_from_file_location("avalanche_tables", pathlib.Path(__file__).resolve().parent.parent / "avalanche_tables.py")
at = importlib.util.module_from_spec(spec)
spec.loader.exec_module(at)


def test_regions_in_force_on_a_day() -> None:
    r = pd.DataFrame({"start_date": [None, "2022-10-01", "2026-08-01", None], "end_date": [None, None, None, "2022-10-01"]})
    assert at.in_force(r, "2024-01-01").tolist() == [True, True, False, False]
    assert at.in_force(r[["end_date"]], "2022-01-01").tolist() == [True] * 4


def test_shapes_become_positions() -> None:
    a = at.burn(gpd.GeoSeries([box(0, 0, 100, 200), box(100, 100, 200, 200)]), (2, 2), Affine(100, 0, 0, 0, -100, 200))
    assert a.tolist() == [[0, 1], [0, at.NONE]]
    assert (at.burn(gpd.GeoSeries([]), (1, 2), Affine.identity()) == at.NONE).all()


def test_points_of_links_become_cells_once() -> None:
    points = pd.DataFrame({"link": ["a", "a", "b", "b"], "x": [10.0, 60.0, 150.0, 500.0], "y": [190.0, 150.0, 20.0, 20.0]})
    cells = at.link_points(points, Affine(100, 0, 0, 0, -100, 200), (2, 2))
    assert cells.to_numpy().tolist() == [["a", 0, 0], ["b", 1, 1]]


def test_names_of_regions_are_one_field() -> None:
    names = at.region_names(pd.Series(["AT-1", "AT-2", "AT-3"]), {"AT-1": 'Berge, "West"', "AT-2": "Ötscher"})
    assert names.to_numpy().tolist() == [["AT-1", "Berge West"], ["AT-2", "Ötscher"]]


def test_outlines_stand_once_and_know_both_regions() -> None:
    raster = np.full((40, 60), at.NONE, "<u2")
    raster[5:35, 5:30], raster[5:35, 30:55] = 0, 1
    lines = at.region_lines.outlines(raster, Affine(100, 0, 0, 0, -100, 4000), 250.0)
    assert set(lines) == {(0,), (0, 1), (1,)}
    [shared] = lines[(0, 1)]
    assert sorted(map(tuple, shared.tolist())) == [(3000.0, 500.0), (3000.0, 3500.0)]


def test_outlines_are_written_in_display_cells(tmp_path: pathlib.Path) -> None:
    raster = np.zeros((20, 20), "<u2")
    at.region_lines.write(tmp_path, raster, Affine(100, 0, 1000, 0, -100, 5000), ["AT-1"], {"origin_x": 0.0, "origin_y": 6000.0, "cell_m": 1000.0})
    [line] = json.loads((tmp_path / "region_lines.json").read_text())["lines"]
    assert line["regions"] == ["AT-1"] and {tuple(p) for p in line["points"]} == {(1.0, 1.0), (3.0, 1.0), (3.0, 3.0), (1.0, 3.0)}
