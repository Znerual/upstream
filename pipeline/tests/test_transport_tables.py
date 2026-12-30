"""Pure functions of transport_tables.py and transport_download.py."""

import importlib.util
import pathlib
import tomllib

import geopandas as gpd
import numpy as np
import pandas as pd
import pytest
from shapely.geometry import box

PIPELINE = pathlib.Path(__file__).resolve().parent.parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, PIPELINE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


tt = load("transport_tables")
td = load("transport_download")


def test_groups_of_goods():
    assert tt.group_number("GT01") == 1
    assert tt.group_number("TOTAL") is None
    assert tt.group_number("GTX") is None


def test_road_regions_keep_a_group_that_is_only_loaded():
    loaded = pd.DataFrame({"geo": ["A", "A"], "nst07": ["GT01", "TOTAL"], "OBS_VALUE": [5.0, 9.0]})
    unloaded = pd.DataFrame({"geo": ["B"], "nst07": ["GT01"], "OBS_VALUE": [4.0]})
    got = tt.road_regions(loaded, unloaded).to_numpy().tolist()
    assert got == [["A", 1, 5.0, 0.0], ["B", 1, 0.0, 4.0]]


def test_trade_takes_the_larger_report():
    # Germany exports 1,000 t to Italy (flow 2); Italy reports 1,200 t of imports from Germany (flow 1). Values in 100 kg.
    t = pd.DataFrame({"reporter": ["DE", "IT"], "partner": ["IT", "DE"], "flow": [2, 1], "OBS_VALUE": [10_000.0, 12_000.0]})
    assert tt.trade(t).to_numpy().tolist() == [["DE", "IT", pytest.approx(1.2)]]


def test_rail_countries_are_merged_and_sums_left_out():
    t = pd.DataFrame({"c_load": ["RS", "XS", "EU27_2020", "DE"], "c_unload": ["DE", "DE", "DE", "DE"], "OBS_VALUE": [1.0, 2.0, 50.0, 7.0]})
    assert tt.rail_transit(t, {"RS": "XS"}).to_numpy().tolist() == [["XS", "DE", 3.0]]
    got = tt.rail_partners(t, t, {"RS": "XS"}).set_index("country")
    assert got.inbound_kt.to_dict() == {"DE": 7.0, "XS": 3.0}
    assert got.outbound_kt["DE"] == 60.0


def test_a_ridge_steeper_than_the_grade_is_a_tunnel():
    # 1 km flat, a ridge of 300 m over 2 km, 1 km flat, in pieces of 500 m; the line may climb 3.5 %.
    z = np.array([500, 500, 500, 650, 800, 650, 500, 500, 500], float)
    closed, line = tt.tunnels(z, np.full(8, 0.5), np.zeros(8, bool), 0.035, 30.0)
    assert closed.tolist() == [False, False, True, True, True, True, False, False]
    assert line.max() == pytest.approx(500 + 0.035 * 1000)
    # A mark in the network data counts as well.
    marked = np.zeros(8, bool)
    marked[0] = True
    assert tt.tunnels(z, np.full(8, 0.5), marked, 0.035, 30.0)[0][0]


def test_great_circle():
    # One degree along the equator.
    assert tt.great_circle_km((0, 0), (1, 0)) == pytest.approx(111.2, abs=0.1)


def test_settings_name_known_nodes_and_links():
    root = PIPELINE.parent / "regions"
    cfg = tomllib.loads((root / "austria/transport.toml").read_text())
    nodes = {n[0] for n in cfg["nodes"]["value"]}
    everywhere = nodes | set(cfg["abroad"])
    for mode in ("road", "rail"):
        assert {n for link in cfg["links"][mode] for n in link.split(":")[0].split("-")} <= nodes
        assert {n for link in cfg["links"][f"{mode}_abroad"] for n in link.split("-")} <= everywhere
    water = {f"{a}-{b}" for a, b, _, foreign in cfg["links"]["water"] if not foreign}
    assert set(cfg["links"]["water_places"]) == water
    common = tomllib.loads((root / "common/transport.toml").read_text())
    values = [v for table in ("routes", "freight", "protection", "closures") for v in common[table].values()]
    assert all(v["status"] in {"measured", "published", "estimated", "range, untested", "game design"} and v["source"] for v in values)


def test_requests_name_no_project():
    assert "upstream" not in td.USER_AGENT
    assert set(td.SOURCES) <= {"transport-eurostat", "transport-comext"}


def test_ruggedness_is_the_height_above_by_the_size_of_the_circle():
    z = np.zeros((9, 9))
    z[4, 4] = 1000.0
    r = tt.ruggedness(z, 200.0, 400.0)
    size = np.sqrt(np.pi * 400.0**2)
    assert r[4, 4] == 0.0
    assert r[4, 6] == pytest.approx(1000.0 / size)
    assert r[2, 2] == 0.0  # Outside the circle.


def test_avalanche_paths_leave_out_collections_and_full_works(tmp_path):
    square = [box(0, 0, 100, 100), box(200, 0, 300, 100), box(400, 0, 5000, 5000)]
    file = tmp_path / "paths.gpkg"
    gpd.GeoDataFrame({"works": [None, "Full (a)", "None"]}, geometry=square, crs=3035).to_file(file)
    paths = tt.AvalanchePaths(file, {"works_column": "works", "built": "Full"}, 3035, 10.0)
    assert paths.at(np.array([50.0, 250.0, 1000.0, 150.0]), np.full(4, 50.0)).tolist() == [True, False, False, False]
