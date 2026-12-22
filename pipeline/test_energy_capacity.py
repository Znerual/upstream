"""Tests of energy_capacity.py (the Eurostat answer) and of the opt-in of the step `energy`."""

import pytest
from build_region import energy_tables
from energy_capacity import capacity


def answer(values: dict[str, float]) -> dict:
    return {"id": ["freq", "siec", "plant_tec", "time"], "size": [1, 2, 2, 2], "value": values,
            "dimension": {"freq": {"category": {"index": {"A": 0}}},
                          "siec": {"category": {"index": {"RA300": 0, "RA420": 1}}},
                          "plant_tec": {"category": {"index": {"CAP_NET_ELC": 0, "CAP_NET_ELC_DC": 1}}},
                          "time": {"category": {"index": {"2019": 0, "2020": 1}}}}}


def test_wind_and_pv_of_the_years_that_have_both():
    table = capacity(answer({"0": 10.0, "1": 11.0, "4": 5.0, "6": 99.0}))
    assert table[["year", "wind_mw", "pv_mw"]].values.tolist() == [[2019, 10.0, 5.0]]


def test_the_step_does_nothing_without_a_source_and_refuses_an_unknown_one(tmp_path):
    energy_tables(tmp_path, tmp_path / "units-50", {"sources": {}}, True, national=True)
    assert not list(tmp_path.iterdir())
    with pytest.raises(SystemExit, match="unknown source"):
        energy_tables(tmp_path, tmp_path / "units-50", {"sources": {"energy": "other"}}, True, national=True)
