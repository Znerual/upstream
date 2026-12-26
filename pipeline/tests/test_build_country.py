"""Country tables with a base table and the inputs shared between two networks of one grid (build_country.py)."""

import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import build_country as bc


def test_a_table_varies_its_base(tmp_path):
    (tmp_path / "country.toml").write_text(
        'name = "a"\n[grid]\nresolution_m = 200\nunit_blocks = 50\n[[cut]]\nname = "x"\n')
    (tmp_path / "fine.toml").write_text('base = "country.toml"\nname = "b"\n[grid]\nunit_blocks = 25\n')
    config = bc.load_config(tmp_path / "fine.toml")
    assert config["name"] == "b"
    assert config["grid"] == {"resolution_m": 200, "unit_blocks": 25}
    assert config["cut"] == [{"name": "x"}]
    assert "base" not in config


def test_forcing_without_the_height_of_the_covered_part_is_rebuilt(tmp_path):
    path = tmp_path / "forcing.json"
    assert not bc.elevation_stale(path)
    for text, stale in [("{}", True), ('{"covered_elevation_m": null}', True), ('{"covered_elevation_m": [1.5]}', False)]:
        path.write_text(text)
        assert bc.elevation_stale(path) == stale


def make_country(root: pathlib.Path, name: str, shared_from: str):
    country = object.__new__(bc.Country)
    country.config = {"grid": {"unit_blocks": 25, "shared_from": shared_from}}
    country.dir = root / name
    country.dir.mkdir(parents=True, exist_ok=True)
    return country


def test_shared_inputs_are_linked_file_by_file(tmp_path, monkeypatch):
    monkeypatch.setattr(bc, "ROOT", tmp_path)
    base = tmp_path / "data/processed/coarse"
    for rel in ["dem.tif", "grid/dem.bin", "population/ghsl-2020.bin", "population/units-50/demand-2023.csv",
                "landcover/esa-worldcover-2021.bin", "landcover/landcover.json", "climate/patterns.csv"]:
        (base / rel).parent.mkdir(parents=True, exist_ok=True)
        (base / rel).write_text(rel)
    # A broken year folder: the gridded export is not shared and gets exported again.
    (base / "spartacus-raw").mkdir()
    (base / "spartacus-raw/spartacus.json").write_text("{}")
    (base / "spartacus-raw/1961").symlink_to(tmp_path / "missing")
    fine = make_country(tmp_path / "data/processed", "fine", "coarse")
    fine.share()
    assert (fine.dir / "grid/dem.bin").is_symlink() and (fine.dir / "grid").is_dir()
    assert not (fine.dir / "grid").is_symlink()
    assert (fine.dir / "population/ghsl-2020.bin").is_symlink()
    assert not (fine.dir / "population/units-50").exists()
    assert not (fine.dir / "landcover/landcover.json").exists()
    assert (fine.dir / "climate/patterns.csv").exists() and not (fine.dir / "climate/patterns.csv").is_symlink()
    assert not (fine.dir / "spartacus-raw").exists()


def test_domain_exports_need_the_same_cells(tmp_path, monkeypatch):
    monkeypatch.setattr(bc, "ROOT", tmp_path)
    base = tmp_path / "data/processed/coarse"
    (base / "units-50").mkdir(parents=True)
    (base / "era5land-raw").mkdir()
    (base / "era5land-raw/index.bin").write_bytes(b"0")
    nodata = 2**32 - 1
    np.array([0, 0, 1, nodata], dtype="<u4").tofile(base / "units-50/labels.bin")
    fine = make_country(tmp_path / "data/processed", "fine", "coarse")
    (fine.dir / "units-25").mkdir()
    np.array([0, 1, 2, 3], dtype="<u4").tofile(fine.dir / "units-25/labels.bin")
    fine.share()
    assert not (fine.dir / "era5land-raw").exists()
    np.array([0, 1, 2, nodata], dtype="<u4").tofile(fine.dir / "units-25/labels.bin")
    fine.share()
    assert (fine.dir / "era5land-raw/index.bin").is_symlink()


def test_a_tributary_is_taken_off_a_gauge_on_the_common_days(tmp_path):
    (tmp_path / "a.csv").write_text("date,q_m3s\n2000-01-01,10.0\n2000-01-02,12.5\n2000-01-03,\n2000-01-04,9.0\n")
    (tmp_path / "b.csv").write_text("date,q_m3s\n2000-01-02,2.5\n2000-01-03,1.0\n2000-01-04,\n")
    out = bc.difference(tmp_path / "a.csv", tmp_path / "b.csv", tmp_path / "derived/c.csv")
    assert out.read_text() == "date,q_m3s\n2000-01-02,10.000\n"


def test_the_region_decides_on_the_economy_tables(tmp_path, monkeypatch):
    monkeypatch.setattr(bc, "ROOT", tmp_path)
    region, raw = tmp_path / "regions/a", tmp_path / "data/raw/economy-eurostat"
    region.mkdir(parents=True)
    country = object.__new__(bc.Country)
    country.config, country.region = {"country": "a"}, {"sources": {}}
    assert not country.with_economy()  # no rules
    (region / "economy2.toml").write_text("enabled = true\n")
    assert not country.with_economy()  # no data
    raw.mkdir(parents=True)
    assert country.with_economy()
    (region / "economy2.toml").write_text("enabled = false\n")
    assert not country.with_economy()
    country.region["sources"]["economy"] = "eurostat-figaro"
    assert country.with_economy()


def test_the_avalanche_tables_follow_the_switch(tmp_path, monkeypatch):
    monkeypatch.setattr(bc, "ROOT", tmp_path)
    region = tmp_path / "regions/a"
    region.mkdir(parents=True)
    country = object.__new__(bc.Country)
    country.dir, country.config, country.region = tmp_path / "data/processed/a", {"country": "a"}, {"sources": {}}
    assert not country.with_avalanche()  # no rules of the region
    (region / "avalanche.toml").write_text("[switches]\ndanger = true\nrelease = false\n")
    assert not country.with_avalanche()  # no data
    (tmp_path / "data/raw/eaws-regions").mkdir(parents=True)
    (country.dir / "era5land-raw").mkdir(parents=True)
    assert country.with_avalanche()
    (region / "avalanche.toml").write_text("[switches]\ndanger = false\nrelease = false\n")
    assert not country.with_avalanche()
    country.region["sources"]["avalanche"] = "eaws-wlv"
    assert country.with_avalanche()


def test_the_transport_links_come_with_the_economic_model(tmp_path, monkeypatch):
    monkeypatch.setattr(bc, "ROOT", tmp_path)
    region, common = tmp_path / "regions/a", tmp_path / "regions/common"
    for folder in (region, common, tmp_path / "data/raw/economy-eurostat"):
        folder.mkdir(parents=True)
    country = object.__new__(bc.Country)
    country.config, country.region = {"country": "a"}, {"sources": {}}
    (common / "economy2.toml").write_text("[couplings]\ntransport = { value = true }\n")
    (region / "economy2.toml").write_text("enabled = true\n")
    assert not country.with_transport()  # no rules of the region
    (region / "transport.toml").write_text("")
    assert not country.with_transport()  # no data
    for k in ("gip", "eurostat", "comext"):
        (tmp_path / f"data/raw/transport-{k}").mkdir()
    assert country.with_transport()
    (region / "economy2.toml").write_text("enabled = false\n")
    assert not country.with_transport()
    country.region["sources"]["transport"] = "gip-eurostat"
    assert country.with_transport()
