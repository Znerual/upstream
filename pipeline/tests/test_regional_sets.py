"""Choice of the parameter sets by the gauges and the precipitation factors on a small network."""

import csv
import json
import pathlib
import sys

import numpy as np
import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import parameter_sets
import precipitation_factors

UNITS = 8
PERIOD = "1963_1992"


def table(path, header, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", newline="") as handle:
        csv.writer(handle).writerows([header, *rows])


@pytest.fixture
def country(tmp_path):
    """Two rivers of four units each, 10 km apart along a row and 200 km from one another; a gauge at each mouth."""
    units = tmp_path / "units-50"
    table(units / "units.csv", ["unit", "downstream", "area_km2"],
          [[u, -1 if u in (3, 7) else u + 1, 100] for u in range(UNITS)])
    table(units / "country.csv", ["unit", "centroid_row", "centroid_col"],
          [[u, 25 if u < 4 else 1025, 50 * (u % 4)] for u in range(UNITS)])
    (units / "labels.json").write_text(json.dumps({"transform": [0, 200, 0, 0, 0, -200]}))
    table(tmp_path / "similar.csv", ["unit", "donor", "elevation_m", "karst_share", "precipitation_mm", "aridity"],
          [[u, "a", 500, 0.0, 1000, 0.6] for u in range(UNITS)])
    return tmp_path


HEADER = ["hzb", "unit", "area_km2", "unit_area_km2", *(f"{k}_{PERIOD}" for k in ("days", "r", "alpha", "beta", "logkge", "peak"))]


def test_a_unit_takes_the_set_that_fits_the_gauge_below_it(country, monkeypatch):
    for name, good in (("a", "1"), ("b", "2")):
        table(country / f"runs/{name}/validation.csv", HEADER,
              [[g, unit, 400, 400, 10000, 0.9 if g == good else 0.4, 1.0, 1.0, 0.8 if g == good else 0.2, 1.0]
               for g, unit in (("1", 3), ("2", 7))])
    out = country / "sets.csv"
    argv = ["x", str(country / "units-50"), "--runs", str(country / "runs"), "--similar", str(country / "similar.csv"),
            "--out", str(out)]
    monkeypatch.setattr(sys, "argv", argv)
    parameter_sets.main()
    assert [r["donor"] for r in precipitation_factors.read(out)] == ["a"] * 4 + ["b"] * 4
    # Without the gauge of the second river its units keep the set by similarity.
    monkeypatch.setattr(sys, "argv", [*argv, "--hold-out", "2"])
    parameter_sets.main()
    assert [r["donor"] for r in precipitation_factors.read(out)] == ["a"] * 8


def test_a_set_that_damps_the_floods_loses():
    row = {f"{k}_{PERIOD}": v for k, v in (("r", "0.8"), ("alpha", "0.9"), ("beta", "1.0"), ("logkge", "0.7"))}
    smooth, sharp = ({**row, f"peak_{PERIOD}": v} for v in ("0.6", "1.0"))
    assert parameter_sets.score(sharp, PERIOD) > parameter_sets.score(smooth, PERIOD) + 0.1


def test_the_factors_close_the_water_balance_where_the_gauge_is(country, monkeypatch):
    monkeypatch.setattr(precipitation_factors, "ROOT", country)
    (country / "a.txt").write_text("rain_correction = 1.0\nsnow_correction = 1.0\n")
    table(country / "donors.csv", ["name", "params"], [["a", "a.txt"]])
    for g in "12":
        table(country / f"{g}.csv", ["date", "q_m3s"], [["1970-01-01", 6.0], ["1970-01-02", 4.0], ["2000-01-01", 99.0]])
    table(country / "gauges.csv", ["hzb", "series"], [["1", "1.csv"], ["2", "2.csv"]])
    table(country / "validation.csv", HEADER,
          [["1", 3, 400, 400, 10000, 0.9, 1.0, 0.9, 0.8, 1.0], ["2", 7, 400, 400, 10000, 0.9, 1.0, 1.0, 0.8, 1.0]])
    monkeypatch.setattr(sys, "argv", [
        "x", str(country / "units-50"), "--validation", str(country / "validation.csv"), "--gauges",
        str(country / "gauges.csv"), "--donors", str(country / "donors.csv"), "--unit-donors",
        str(country / "similar.csv"), "--covariance", "0,0.15,30,0.01", "--out", str(country / "f.csv")])
    precipitation_factors.main()
    f = np.array([float(r["factor"]) for r in precipitation_factors.read(country / "f.csv")])
    # The first river lacks a tenth of its water, the second none; the two are too far apart to share an error.
    assert (f[:4] > 1.02).all() and (f[:4] < 1.15).all()
    assert np.allclose(f[4:], 1.0, atol=1e-3)
    phi = 0.6
    gain = 1000 * 100 * precipitation_factors.marginal_runoff(np.array([phi]))[0] / 31557.6
    assert gain * np.log(f[:4]).sum() == pytest.approx(0.1 * 5.0, rel=0.05)
