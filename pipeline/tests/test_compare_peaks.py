"""Flood peaks of country runs against eHYD (compare_peaks.py)."""

import pathlib
import sys

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import compare_peaks as cp


def test_ratios_need_ten_common_years(tmp_path):
    run, ehyd = tmp_path / "run", tmp_path / "ehyd"
    for folder in (run, ehyd / "Q-Monatsmaxima", ehyd / "Q-Tagesmittel"):
        folder.mkdir(parents=True)
    (run / "validation.csv").write_text("hzb,unit_area_km2\n1,120.0\n2,120.0\n")
    years = range(1980, 1990)
    (run / "peaks.csv").write_text("hzb,unit,year,hourly_m3s,daily_m3s\n" + "".join(
        f"{h},0,{y},{30.0},{20.0}\n" for h in (1, 2) for y in years))
    for name, q in (("Q-Monatsmaxima", "40,0"), ("Q-Tagesmittel", "16,0")):
        for h, n in ((1, 10), (2, 9)):
            lines = [f"01.03.{y} 00:00:00 ; {q}" for y in years][:n] + ["02.03.1980 00:00:00 ; Lücke"]
            (ehyd / name / f"{name}-{h}.csv").write_bytes(("Kopf;1\nWerte:\n" + "\n".join(lines)).encode("latin-1"))
    rows = cp.gauges(run, ehyd, 1976, 1992)
    assert len(rows) == 1
    assert rows[0] == pytest.approx({"area": 120.0, "observed": 2.5, "simulated": 1.5, "peak": 0.75, "day": 1.25})
