"""Tests of eprtr_convert.py on a synthetic fixture (no real facility)."""

import csv
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).parent


def run(tmp_path):
    out = tmp_path / "out.csv"
    subprocess.run(
        [sys.executable, "-I", str(HERE / "eprtr_convert.py"), "--facilities",
         str(HERE / "testdata/eprtr/facilities.csv"), "--releases", str(HERE / "testdata/eprtr/releases.csv"),
         "--country", "AT", str(out)],
        check=True)
    with open(out, newline="") as handle:
        return list(csv.DictReader(handle))


def test_keeps_direct_water_releases_of_the_country_only(tmp_path):
    rows = run(tmp_path)
    assert {r["facility"] for r in rows} == {"AT.TEST/0001", "AT.TEST/0002"}  # no plant, no German site
    assert all(r["pollutant"] in {"tn", "tp", "cod", "toc", "zn"} for r in rows)
    assert not any(r["pollutant"] == "tn" and r["kg_yr"] == "500.000" for r in rows)  # the air release


def test_accidental_part_is_flagged(tmp_path):
    rows = run(tmp_path)
    tn = {r["year"]: r for r in rows if r["facility"] == "AT.TEST/0001" and r["pollutant"] == "tn"}
    assert tn["2020"]["accidental"] == "1" and float(tn["2020"]["accidental_kg"]) == 1000.0
    assert tn["2018"]["accidental"] == "0"


def test_version_16_columns_and_codes(tmp_path):
    """The layout of the v16 tables (2_ProductionFacility, 2f_PollutantRelease as exported by
    eprtr_duckdb_export.py): the converter finds every column without --map and maps the run-together codes."""
    out = tmp_path / "out.csv"
    subprocess.run(
        [sys.executable, "-I", str(HERE / "eprtr_convert.py"), "--facilities",
         str(HERE / "testdata/eprtr-v16/facilities.csv"), "--releases", str(HERE / "testdata/eprtr-v16/releases.csv"),
         "--country", "AT", str(out)],
        check=True)
    with open(out, newline="") as handle:
        rows = list(csv.DictReader(handle))
    by = {r["pollutant"]: r for r in rows}
    assert {r["facility"] for r in rows} == {"AT.TEST/0001.FACILITY"}  # 5(f) plant dropped
    assert set(by) == {"tn", "tp", "toc", "zn"}  # the TOC name mentions COD but is TOC; NOx is air; NP not modelled
    assert by["tn"]["name"] == "Synthetic Paper Mill" and by["tn"]["sector"] == "6(b)"
    assert float(by["tn"]["accidental_kg"]) == 1000.0 and by["tn"]["accidental"] == "1"
    assert by["tp"]["accidental"] == "0"


def test_reregistered_facility_is_joined(tmp_path):
    """Two ids at one position with disjoint reporting years are one facility (the newer id); two ids that report
    in the same year stay apart."""
    fac = tmp_path / "f.csv"
    rel = tmp_path / "r.csv"
    fac.write_text("Facility_INSPIRE_ID,nameOfFeature,countryCode,pointGeometryLat,pointGeometryLon,mainActivityCode\n"
                   "AT.OLD/1,Mill old name,AT,48.0000,15.0000,6(a)\n"
                   "AT.NEW/1,Mill,AT,48.0005,15.0005,6(b)\n"
                   "AT.NEW/2,Second works on the site,AT,48.0001,15.0001,4(a)\n")
    rel.write_text("Facility_INSPIRE_ID,reportingYear,pollutantName,medium,totalPollutantQuantityKg\n"
                   "AT.OLD/1,2010,Total nitrogen,WATER,100\n"
                   "AT.OLD/1,2012,Total nitrogen,WATER,90\n"
                   "AT.NEW/1,2016,Total nitrogen,WATER,80\n"
                   "AT.NEW/2,2016,Total nitrogen,WATER,7\n")
    out = tmp_path / "out.csv"
    subprocess.run([sys.executable, "-I", str(HERE / "eprtr_convert.py"), "--facilities", str(fac), "--releases",
                    str(rel), "--country", "AT", str(out)], check=True)
    with open(out, newline="") as handle:
        rows = list(csv.DictReader(handle))
    assert {(r["facility"], r["year"]) for r in rows} == {("AT.NEW/1", "2010"), ("AT.NEW/1", "2012"),
                                                         ("AT.NEW/1", "2016"), ("AT.NEW/2", "2016")}
    assert {r["name"] for r in rows if r["facility"] == "AT.NEW/1"} == {"Mill"}


def test_one_national_id_joins_records_at_two_places(tmp_path):
    """The old record of a works can lie far from it (Chemiepark Linz: 37 km): one national id and disjoint years
    are one facility at the newest position. Distant works without a national id stay apart."""
    fac = tmp_path / "f.csv"
    rel = tmp_path / "r.csv"
    fac.write_text("Facility_INSPIRE_ID,ProductionFacility_thematicId,nameOfFeature,countryCode,pointGeometryLat,"
                   "pointGeometryLon,mainActivityCode\n"
                   "AT.OLD/1,N1,Works old name,AT,48.02,14.04,4(c)\n"
                   "AT.NEW/1,N1,Works,AT,48.29,14.32,4(c)\n"
                   "AT.NEW/2,,Mill,AT,47.00,13.00,6(b)\n"
                   "AT.NEW/3,,Dye works,AT,47.50,13.50,4(a)\n")
    rel.write_text("Facility_INSPIRE_ID,reportingYear,pollutantName,medium,totalPollutantQuantityKg\n"
                   "AT.OLD/1,2008,Total nitrogen,WATER,500\n"
                   "AT.NEW/1,2018,Total nitrogen,WATER,400\n"
                   "AT.NEW/2,2010,Total nitrogen,WATER,60\n"
                   "AT.NEW/3,2012,Total nitrogen,WATER,70\n")
    out = tmp_path / "out.csv"
    subprocess.run([sys.executable, "-I", str(HERE / "eprtr_convert.py"), "--facilities", str(fac), "--releases",
                    str(rel), "--country", "AT", str(out)], check=True)
    with open(out, newline="") as handle:
        rows = list(csv.DictReader(handle))
    assert {(r["facility"], r["year"], r["lat"]) for r in rows} == {
        ("AT.NEW/1", "2008", "48.290000"), ("AT.NEW/1", "2018", "48.290000"),
        ("AT.NEW/2", "2010", "47.000000"), ("AT.NEW/3", "2012", "47.500000")}
