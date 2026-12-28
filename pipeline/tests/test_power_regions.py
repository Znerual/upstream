"""Tables of the electricity by state and border and the constants that ship (pipeline/power_regions.py)."""

import json
import pathlib
import sys
import tomllib

import pandas as pd
import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "pipeline"))

from power_regions import tables

REGION = ROOT / "regions" / "austria"


def test_tables_convert_to_gwh_and_leave_out_years_not_published(tmp_path):
    states = "year,state,use,hydro,wind,pv,fossil,other\n{0},1,3000,1000,500,100,0,200\n"
    (tmp_path / "states-dev.csv").write_text(states.format(2005))
    (tmp_path / "states-unseen.csv").write_text(states.format(2024))
    (tmp_path / "trade-1990-2012.csv").write_text("year,CZ,DE\n1990,10,-20\n")
    (tmp_path / "trade-2013-2025.csv").write_text("year,CZ,DE\n2024,5,0\n2025,0,0\n")
    tables(tmp_path, tmp_path)
    d = pd.read_csv(tmp_path / "power_states.csv", comment="#")
    assert d.year.tolist() == [2005, 2024]
    assert d.iloc[0][["use", "hydro", "wind_solar", "fossil", "other"]].tolist() == [3.0, 1.0, 0.6, 0.0, 0.2]
    assert pd.read_csv(tmp_path / "power_borders.csv", comment="#").year.tolist() == [1990, 2024]


def test_the_shipped_borders_are_those_of_the_freeze():
    frozen = json.loads((ROOT / "docs/research/power-grid/frozen-regions-2026-12-28.json").read_text())
    borders = tomllib.loads((REGION / "power_regions.toml").read_text())["borders"]
    assert sum(b["response"] for b in borders) == pytest.approx(1.0, abs=1e-4)
    for b in borders:
        assert b["response"] == pytest.approx(frozen["border_response"][b["code"]], abs=1e-6)
        assert b["season_gwh"] == pytest.approx(frozen["border_season"][b["code"]], abs=0.006)
        assert sum(b["season_gwh"]) == pytest.approx(0.0, abs=0.05)
