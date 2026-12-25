"""Unit tests of avalanche_tables.py: the regions in force on a day and the raster of shapes."""

import importlib.util
import pathlib

import geopandas as gpd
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
