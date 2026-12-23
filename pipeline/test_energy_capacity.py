"""Tests of energy_capacity.py (the Eurostat answer) and of the opt-in of the step `energy`."""

import json

import pytest
from build_region import ENERGY_FILES, energy_tables, install_energy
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


def test_the_package_gets_the_tables_only_when_all_are_there(tmp_path):
    folder, package = tmp_path / "country", tmp_path / "package"
    (folder / "energy").mkdir(parents=True)
    package.mkdir()
    (package / "manifest.json").write_text('{"format": 1, "exporters": {"display": {}}}')
    for name in ENERGY_FILES[:-1]:
        (folder / "energy" / name).write_text(name)
    assert not install_energy(package, folder)
    assert [p.name for p in package.iterdir()] == ["manifest.json"]
    (folder / "energy" / ENERGY_FILES[-1]).write_text("{}")
    assert install_energy(package, folder)
    assert sorted(p.name for p in (package / "energy").iterdir()) == sorted(ENERGY_FILES)
    exporters = json.loads((package / "manifest.json").read_text())["exporters"]
    assert list(exporters) == ["display", "energy"]
    assert set(exporters["energy"]["outputs"]) == {f"energy/{n}" for n in ENERGY_FILES}
