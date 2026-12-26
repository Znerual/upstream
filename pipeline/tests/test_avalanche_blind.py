"""Unit tests of avalanche_blind.py on invented records: frozen files, laws, ratings, and that the verdicts can fall every way."""

import importlib.util
import json
import pathlib

import numpy as np
import pandas as pd
import pytest

spec = importlib.util.spec_from_file_location("avalanche_blind", pathlib.Path(__file__).resolve().parent.parent / "avalanche_blind.py")
ab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ab)


def test_the_laws_are_the_frozen_ones(tmp_path: pathlib.Path) -> None:
    laws = ab.frozen()
    assert [len(laws[k]["features"]) for k in ("before", "merged", "candidate")] == [18, 21, 23]
    assert len(laws["regions"]) == len(laws["snow_max_mm"]) == 140
    for name in ab.HASHES:
        (tmp_path / name).write_text("{}")
    with pytest.raises(SystemExit, match="not the frozen file"):
        ab.frozen(tmp_path)


def test_the_highest_level_has_its_own_limit() -> None:
    law = {"features": ["b", "a"], "mean": [1, 0], "sd": [2, 1], "weight": [0, 1], "cuts": [0, 1]}
    x = np.array([[[-1.0, 0.0], [0.0, 0.0], [5.0, 5.0]]])
    assert ab.levels(law, x, ["a", "b"]).tolist() == [[1, 2, 3]]
    law["extreme"] = {"limit": 2, "weight": [1, 0]}
    assert ab.levels(law, x, ["a", "b"]).tolist() == [[1, 2, 4]]


def test_the_candidate_saturates_the_drift_and_compares_the_snowfall() -> None:
    x, names = ab.corrected(np.array([[[1.0, 1.0]]]), ["new_snow_3d", "drift"], {"saturated": ["drift"]}, [160.0])
    assert names == ["new_snow_3d", "drift", "snow_ratio", "snow_ratio_root"]
    assert x.tolist() == [[[1.0, 0.5, 0.25, 0.5]]]


def test_ratings_take_the_highest_of_the_region(tmp_path: pathlib.Path) -> None:
    given = {"AT-07-01": 5, "AT-07-02-01": 2, "AT-07-02-02": 3, "AT-5": 4, "AT-07-01:am": 1, "CH-1": 2}
    (tmp_path / "2024-01-02.json").write_text(json.dumps({"maxDangerRatings": given}))
    days = pd.date_range("2024-01-01", "2024-01-02")
    assert ab.ratings(tmp_path, days, ["AT-07-01", "AT-07-02", "AT-05-03", "AT-07-01-02"]).tolist() == [[0] * 4, [4, 3, 0, 4]]


def test_other_weather_on_the_common_days_stops() -> None:
    old, new = pd.date_range("2023-11-01", "2023-12-31"), pd.date_range("2023-12-01", "2024-01-31")
    a, b = np.zeros((len(old), 2, 6)), np.zeros((len(new), 2, 6))
    b[31:] = 9  # only the new days differ
    ab.compare(old, a, new, b, np.array([0, 1]))
    b[10, 1, 0] = 1
    ab.compare(old, a, new, b, np.array([0]))
    with pytest.raises(SystemExit, match="not that of the package"):
        ab.compare(old, a, new, b, np.array([0, 1]))


def invented(rim_days: int, model_days: int) -> tuple[dict[str, np.ndarray], np.ndarray, np.ndarray]:
    """120 days, 12 regions of the rim, 12 of Styria, 24 of Tyrol. Level 4 in the bulletin on `rim_days` at the rim and 10 days elsewhere;
    the law before keeps every spell two days longer, the merged law has `model_days` at the rim."""
    state = np.array(["OOE"] * 12 + ["St"] * 12 + ["T"] * 24)
    record = np.full((120, 48), 2)
    record[10 : 10 + rim_days, :12] = 4
    record[10:15, 12:] = record[40:45, 12:] = 4
    merged = record.copy()
    for k in range(model_days - rim_days):  # single days too much, spread over the winter
        merged[(30 + 7 * k) % 120, :12] = 4
    before = merged.copy()
    before[15:17, 12:] = before[45:47, 12:] = 4
    return {"before": before, "merged": merged, "candidate": record.copy()}, record, state


def test_verdicts(capsys: pytest.CaptureFixture) -> None:
    of, record, state = invented(5, 14)
    winter = np.ones_like(record, bool)
    assert ab.decide(of, record, winter, state) == ("CONFIRMED", "CONFIRMED")
    # A candidate that harms Styria fails whatever the rim says.
    worse = of | {"candidate": np.where((state == "St") & (np.arange(120) % 20 == 0)[:, None], 1, of["candidate"])}
    assert ab.decide(worse, record, winter, state)[1] == "NOT CONFIRMED"
    # No gain against the law before.
    assert ab.decide(of | {"before": of["merged"]}, record, winter, state)[0] == "NOT CONFIRMED"
    # Without an excess at the rim there is nothing to judge.
    of, record, state = invented(5, 5)
    assert ab.decide(of, record, winter, state)[1] == "UNDECIDED"
    assert "not judged" in capsys.readouterr().out
