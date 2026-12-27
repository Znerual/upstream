"""Unit tests of avalanche_bern.py on invented records: frozen files, columns, counting, and that the verdict can fall both ways."""

import importlib.util
import pathlib

import geopandas as gpd
import numpy as np
import pandas as pd
import pytest
from shapely.geometry import box

spec = importlib.util.spec_from_file_location("avalanche_bern", pathlib.Path(__file__).resolve().parent.parent / "avalanche_bern.py")
ab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ab)


def test_the_predictions_are_the_frozen_ones(tmp_path: pathlib.Path) -> None:
    law, winters, days = ab.frozen()
    assert len(law["features"]) == 11 and "t3" in law["features"]
    assert set(ab.GREAT) <= set(winters.index)
    assert set(ab.winter_of(days.index)) == set(winters.index)
    for name in ab.HASHES:
        (tmp_path / name).write_text("changed")
    with pytest.raises(SystemExit, match="not the frozen file"):
        ab.frozen(tmp_path)


def shapes(**columns: list) -> gpd.GeoDataFrame:
    n = len(next(iter(columns.values())))
    return gpd.GeoDataFrame(columns, geometry=[box(2_640_000 + 20_000 * i, 1_160_000, 2_640_100 + 20_000 * i, 1_160_100) for i in range(n)], crs=2056)


def test_reads_dated_avalanches_of_the_cold_half_year(tmp_path: pathlib.Path) -> None:
    t = shapes(
        STORME_NR=["a", "a", "b", "c", "d", None, None],
        PROZESS=["Lawine", "Lawine", "Lawine", "Rutschung", "Lawine", "Lawine", "Lawine"],
        DATUM=["1999-02-21", "1999-02-21", "1999-07-01", "1999-02-21", "unbekannt", "22.02.1999", "23.02.1999"],
    )
    t.to_file(tmp_path / "x.gpkg", layer="events")
    r = ab.read(tmp_path / "x.gpkg", None, None, None, None)
    assert r.date.dt.strftime("%Y-%m-%d").tolist() == ["1999-02-21", "1999-02-22", "1999-02-23"]
    assert r.cell.iloc[0] == "264-116"
    t.assign(MUTATIONSDATUM="2020-01-01").to_file(tmp_path / "y.gpkg", layer="events")
    with pytest.raises(SystemExit, match="not clear"):
        ab.read(tmp_path / "y.gpkg", None, None, None, None)
    assert len(ab.read(tmp_path / "y.gpkg", None, None, "DATUM", None)) == 3


def test_the_verdict_follows_the_record(capsys: pytest.CaptureFixture) -> None:
    law, winters, days = ab.frozen()

    def record(weight: np.ndarray) -> pd.DataFrame:
        n = np.floor(np.cumsum(weight / weight.sum() * 3000)).astype(int)
        day = np.repeat(days.index, np.diff(np.r_[0, n]))
        return pd.DataFrame({"date": day, "cell": np.arange(len(day)).astype(str), "event": np.arange(len(day))})

    assert ab.decide(record(days.law.to_numpy()), law, winters, days) == "PASSED"
    assert ab.decide(record((days.snow_3d_mm.to_numpy() + 1) ** 3), law, winters, days) in ("REJECTED", "NOT PASSED, not rejected either")
    few = record(days.law.to_numpy()).iloc[::200]
    assert ab.decide(few, law, winters, days).startswith("UNDECIDED")
    assert "great winters" in capsys.readouterr().out
