"""Pure functions of economy_tables.py and economy_firms.py: codes, names, quarters and the units by state."""

import importlib.util
import pathlib

import pandas as pd
import pytest

FOLDER = pathlib.Path(__file__).resolve().parent.parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, FOLDER / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


et = load("economy_tables")
ef = et.ef


def test_products_and_divisions():
    assert len(et.PRODUCTS) == 64 and len(set(et.PRODUCTS)) == 64
    assert ef.divisions("C10-12") == [10, 11, 12]
    assert ef.divisions("F") == [41, 42, 43]
    assert ef.product_of_code("1110", et.PRODUCTS) == "A01"
    assert ef.product_of_code("10510", et.PRODUCTS) == "C10-12"
    assert ef.product_of_code("text", et.PRODUCTS) is None


def test_every_product_has_a_group_of_sections():
    letters = "".join(et.SECTIONS.values())
    assert all(p[0] in letters for p in et.PRODUCTS)


def test_postcode_takes_the_longest_prefix():
    prefixes = {"3": 3, "33": 4}
    assert ef.state_of_postcode("3300", prefixes) == 4
    assert ef.state_of_postcode("3100", prefixes) == 3
    assert ef.state_of_postcode("9999", prefixes) is None


def test_name_key_ignores_case_and_punctuation():
    assert ef.name_key("Example-Works") == ef.name_key("EXAMPLE WORKS")


def test_monthly_series_become_complete_quarters():
    t = pd.DataFrame({"geo": "X", "TIME_PERIOD": ["2001-01", "2001-02", "2001-03", "2001-04"], "OBS_VALUE": [1, 2, 3, 9]})
    assert et.quarterly_series(t, geo="X").to_dict() == {"2001Q1": 2.0}
    with pytest.raises(ValueError):
        et.quarterly_series(t, geo="Y")


def test_units_by_state_share_the_workplaces(tmp_path):
    zones, places = tmp_path / "zones.csv", tmp_path / "places.csv"
    zones.write_text("unit,zone,country,persons\n0,30101,,75\n1,30101,,25\n1,40101,,10\n2,9,DE,50\n")
    places.write_text("JAHR;GCD;BESCH_AST\n2020;30101;1\n2021;30101;200\n2021;40101;30\n")
    d = et.unit_states(zones, places).set_index(["unit", "state"])
    assert d.workplaces.to_dict() == {(0, 3): 150.0, (1, 3): 50.0, (1, 4): 30.0}


def test_input_costs_keep_imports_and_labour(tmp_path):
    rows = [("MIO_EUR", "IMP", "CPA_C24", "CPA_B", 2015, 5.0), ("MIO_EUR", "DOM", "CPA_C24", "CPA_B", 2015, 7.0),
            ("MIO_EUR", "TOTAL", "CPA_C24", "D1", 2015, 3.0), ("MIO_NAC", "IMP", "CPA_C24", "CPA_B", 2015, 9.0),
            ("MIO_EUR", "IMP", "P3_S14", "CPA_B", 2015, 1.0)]
    file = tmp_path / "t.csv"
    pd.DataFrame(rows, columns=["unit", "stk_flow", "prd_use", "prd_ava", "TIME_PERIOD", "OBS_VALUE"]).to_csv(file, index=False)
    out = et.input_costs(file, [2010, 2020])
    assert out[["product", "use", "meur"]].values.tolist() == [["B", "C24", 5.0], ["labour", "C24", 3.0]]


def test_consumer_weights_of_the_last_year(tmp_path):
    file = tmp_path / "w.csv"
    pd.DataFrame([(y, c, v + y) for y in (1, 2) for c, v in (("FOOD", 10), ("NRG", 20), ("IGD_NNRG", 30), ("SERV", 40))],
                 columns=["TIME_PERIOD", "coicop", "OBS_VALUE"]).to_csv(file, index=False)
    assert et.consumer_weights(file).values.tolist() == [["food", 12], ["energy", 22], ["goods", 32], ["services", 42]]
