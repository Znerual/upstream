"""Placement of the own water of industry and power stations (pipeline/works_water.py)."""

import pathlib
import sys
import tomllib

import numpy as np
import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "pipeline"))

from works_water import is_open, rows_of, scaled, spread, state_of, weight_at


def test_weights_run_linearly_between_their_years():
    assert weight_at("1960:100;1980:300", 1970) == 200.0
    assert weight_at("1960:100;1980:300", 1951) == 100.0
    assert weight_at("1960:100;1980:300", 2020) == 300.0


def test_a_works_is_open_from_its_first_to_its_last_year():
    assert [is_open(1960, 1980, y) for y in (1959, 1960, 1980, 1981)] == [False, True, True, False]
    assert is_open(1960, 0, 2024)


def test_every_year_sums_to_the_volume_of_the_record():
    out = scaled(np.array([[1.0, 0.0], [3.0, 2.0]]), np.array([8.0, 5.0]))
    assert out.sum(axis=0).tolist() == [8.0, 5.0]
    assert out[0].tolist() == [2.0, 0.0]
    with pytest.raises(SystemExit):
        scaled(np.array([[1.0, 0.0]]), np.array([1.0, 1.0]))


def test_small_parts_go_to_the_larger_units():
    out = spread(100.0, np.array([60.0, 39.0, 1.0]), 5.0)
    assert out[2] == 0.0
    assert out.sum() == pytest.approx(100.0)


def test_the_state_is_the_first_digit_of_an_austrian_code():
    assert state_of("40101") == "4"
    assert state_of("1000123") == ""


def test_the_table_of_austria_names_works_of_the_map():
    table = tomllib.loads((ROOT / "regions/austria/works_water.toml").read_text(encoding="utf-8"))
    known = {r["id"] for r in rows_of(ROOT / "regions/austria/industry_history.csv")}
    named = [w["id"] for w in table["works"] + table["stations"]]
    assert set(named) <= known and len(named) == len(set(named))
    n = table["national"]
    assert n["years"] == sorted(n["years"])
    assert len(n["years"]) == len(n["manufacturing"]) == len(n["cooling"])
