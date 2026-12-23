"""Pure functions of economy_tables.py and economy_firms.py: codes, names, quarters and the units by state."""

import importlib.util
import json
import pathlib
import zipfile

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


def test_builders_are_companies_with_two_awards(tmp_path):
    file = tmp_path / "awards-x.csv"
    rows = [("1", "Alpha Bau GmbH", "45230000"), ("2", "ALPHA BAU GmbH, Zentrale", "45221000"), ("2", "ALPHA BAU GmbH, Zentrale", "45221000"),
            ("3", "Alpha Bau GmbH", "45110000"), ("4", "Erika Muster", "45230000"), ("5", "Erika Muster", "45230000"),
            ("6", "Beta AG", "45230000"), ("7", "Gamma AG", "45210000"), ("8", "Gamma AG", "45210000")]
    pd.DataFrame(rows, columns=["notice", "contractor", "cpv"]).to_csv(file, index=False)
    assert et.builders([file]).values.tolist() == [["Alpha Bau GmbH", 3]]


def test_industry_water_needs_both_supplies_and_all_parts(tmp_path):
    use, accounts = tmp_path / "u.csv", tmp_path / "a.csv"
    rows = [("DE", 2020, "C19-C21", "PWS", 1.0), ("DE", 2020, "C19-C21", "SOWS", 9.0), ("DE", 2021, "C19-C21", "SOWS", 9.0),
            ("DE", 2020, "C17", "PWS", 1.0), ("DE", 2020, "C17", "SOWS", 0.0)]
    pd.DataFrame(rows, columns=["geo", "TIME_PERIOD", "nace_r2", "wat_proc", "OBS_VALUE"]).to_csv(use, index=False)
    codes = ["C", "C10-C12", "C13-C15", "C17", "C19", "C20", "C21", "C24", "C29_C30"]
    pd.DataFrame([("DE", y, c, 2.0) for y in (2020, 2021) for c in codes],
                 columns=["geo", "TIME_PERIOD", "nace_r2", "OBS_VALUE"]).to_csv(accounts, index=False)
    assert et.industry_water(use, accounts).values.tolist() == [["DE", "C17", 2020, 1.0, 2.0], ["DE", "C19-C21", 2020, 10.0, 6.0]]


def test_state_growth_takes_manufacturing_out_of_industry(tmp_path):
    file = tmp_path / "g.csv"
    codes = [*(c for c in et.SECTIONS if c != "TOTAL"), "TOTAL", "C"]
    rows = [(g, 2020, c, u, 5.0 if c == "C" else 8.0) for g in ("AT", "AT11") for c in dict.fromkeys(codes) for u in ("CP_MEUR", "PYP_MEUR")]
    pd.DataFrame(rows, columns=["geo", "TIME_PERIOD", "nace_r2", "unit", "OBS_VALUE"]).to_csv(file, index=False)
    d = et.state_growth(file, "AT", {"AT11": 1}).set_index(["state", "sections"]).now
    assert d[(1, et.SECTIONS["B-E"])] == 3.0 and d[(0, "total")] == 8.0


def test_partners_are_grouped_and_weighted_by_the_exports_before(tmp_path):
    countries = [{"id": i, "iso2Code": c, "region": {"value": r}} for i, c, r in (
        ("DEU", "DE", "Europe & Central Asia"), ("CHE", "CH", "Europe & Central Asia"), ("NAM", "NA", "Latin America & Caribbean"),
        ("WLD", "1W", "Aggregates"))]
    (tmp_path / "countries.json").write_text(json.dumps([{}, countries]))
    groups = et.country_groups(tmp_path / "countries.json", ["DE"])
    assert dict(zip(groups.iso2, groups.group)) == {"CH": "europe", "DE": "euro_area", "NA": "others"}
    (tmp_path / "ex.csv").write_text("partner,product,TIME_PERIOD,OBS_VALUE\n" + "".join(
        f"{c},{p},{y},{v}\n" for y in (2002, 2003) for c, p, v in (("DE", "10", 2e6), ("DE", "12", 1e6), ("NA", "24", 4e6), ("DE", "TOTAL", 9e6))))
    with zipfile.ZipFile(tmp_path / "g.zip", "w") as z:
        z.writestr("API_x.csv", "a\n\nb\n\n" + "Country Name,Country Code,2003\nGermany,DEU,1.5\nNamibia,NAM,4\n")
    exports, growth = et.partners(tmp_path / "ex.csv", tmp_path / "g.zip", groups)
    row = exports[(exports.year == 2003) & (exports["product"] == "C10-12")]
    assert row.meur.tolist() == [3.0] and set(exports["product"]) == {"C10-12", "C24"}
    assert dict(zip(growth.group, growth.growth)) == {"euro_area": 1.5, "others": 4.0}
