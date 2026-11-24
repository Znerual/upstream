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
    return list(csv.DictReader(open(out)))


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
