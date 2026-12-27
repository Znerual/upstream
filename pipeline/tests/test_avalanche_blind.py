"""Unit tests of avalanche_blind.py on invented records: laws, fit, choice, and that the verdicts can fall every way."""

import importlib.util
import json
import pathlib

import numpy as np
import pandas as pd
import pytest

spec = importlib.util.spec_from_file_location("avalanche_blind", pathlib.Path(__file__).resolve().parent.parent / "avalanche_blind.py")
ab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ab)


def test_the_laws_are_the_frozen_ones(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    if ab.LAWS:
        laws = ab.frozen()
        assert len(laws["present"]["features"]) == 21
        assert len(laws["regions"]) == 140
    (tmp_path / "laws.json").write_text("{}")
    monkeypatch.setattr(ab, "FROZEN", tmp_path)
    with pytest.raises(SystemExit, match="not frozen"):
        ab.frozen()


def test_the_highest_level_has_its_own_limit() -> None:
    law = {"features": ["a"], "mean": [1], "sd": [2], "weight": [1], "cuts": [0, 1]}
    x = np.array([[[-1.0, 0.0], [1.0, 0.0], [5.0, 5.0]]])  # the last column is not used by the law
    assert ab.levels(law, x).tolist() == [[1, 2, 3]]
    law["extreme"] = {"limit": 2, "weight": [1]}
    assert ab.levels(law, x).tolist() == [[1, 2, 4]]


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


def test_the_fit_finds_the_weights_it_was_made_with() -> None:
    rng = np.random.default_rng(1)
    z = rng.normal(size=(40000, 3))
    e = z @ np.array([1.0, -0.5, 0.0]) + rng.logistic(size=40000)
    y = 1 + np.searchsorted([-1.0, 1.0, 3.0], e)
    assert np.allclose(ab.ordinal(z, y), [1.0, -0.5, 0.0], atol=0.04)
    assert np.allclose(ab.logistic(z, (y == 4).astype(float)), [1.0, -0.5, 0.0], atol=0.08)


def test_the_variants_change_only_what_the_protocol_names() -> None:
    rng = np.random.default_rng(2)
    x = rng.normal(size=(6000, 3))
    w = np.repeat([2000, 2010, 2022, 2023, 2024, 2024], 1000)
    y = 1 + np.searchsorted([-1.0, 1.0, 2.0], x[:, 0] + 0.3 * x[:, 2])
    base = {"features": ["a", "b"], "mean": [0.0, 0.0], "sd": [1.0, 1.0], "weight": [1.0, 0.1], "cuts": [0.0, 1.0], "extreme": {"limit": 3.0, "weight": [1.0, 0.0]}}
    of = ab.variants(x, y, w, base, (2022, 2023))
    assert all(of[k]["extreme"] == base["extreme"] for k in ("A1", "A2", "A3"))
    assert of["A1"]["weight"] == of["A2"]["weight"] == base["weight"] != of["A3"]["weight"]
    assert all(of[k]["cuts"] == base["cuts"] for k in ("B1", "B2"))
    assert of["B2"]["features"] == ["a", "b", ab.NEXT]
    assert of["B2"]["weight"] == [1.0, 0.1, 0.0]
    # The winter that is not named has no part in the fit.
    y[w == 2024] = 1
    assert ab.variants(x, y, w, base, (2022, 2023)) == of


def test_the_choice_follows_the_rule() -> None:
    row = {"same": 0.5, "found": 0.5, "false": 0.4}
    of = {k: dict(row) for k in ("present", "A1", "A2", "A3", "B1", "B2")}
    assert ab.choose(of) == (None, None)
    of["A2"]["same"] = 0.51
    of["B1"]["found"], of["B2"]["found"] = 0.55, 0.6
    assert ab.choose(of) == ("A2", "B2")
    of["B2"]["false"] = 0.41
    assert ab.choose(of) == ("A2", "B1")


def invented() -> tuple[dict[str, np.ndarray], np.ndarray, np.ndarray, np.ndarray, pd.DatetimeIndex]:
    """One season, 48 regions. The bulletin has level 3 on every sixth day and a storm with level 4 each month; the present law has
    level 3 on every third day and misses half of the storm days."""
    days = ab.season(2025)
    state = np.array(["OOE"] * 12 + ["St"] * 12 + ["T"] * 24)
    n = np.arange(len(days))
    record = np.where((n % 6 == 0)[:, None], 3, np.full((len(days), 48), 2))
    present = np.where((n % 3 == 0)[:, None], 3, record)
    storm = n % 30 < 2
    record[storm] = 4
    present[storm], present[n % 30 == 1] = 4, 3
    a = np.minimum(present, record)
    b, both = present.copy(), a.copy()
    b[storm] = both[storm] = 4
    return {"present": present, "a": a, "b": b, "b_on_a": both}, record, np.ones(record.shape, bool), state, days


def test_verdicts(capsys: pytest.CaptureFixture) -> None:
    of, *rest = invented()
    assert ab.decide(of, *rest) == {"a": "PASSED", "b": "PASSED"}
    out = capsys.readouterr().out
    assert "Step B against a" in out
    # A step that changes nothing fails, and B is then judged on the present law.
    assert ab.decide(of | {"a": of["present"], "b": of["present"]}, *rest) == {"a": "FAILED", "b": "FAILED"}
    assert "Step B against present" in capsys.readouterr().out
    # A step that was given up has no verdict.
    assert ab.decide({"present": of["present"]}, *rest) == {}


def test_too_little_leaves_a_step_open(capsys: pytest.CaptureFixture) -> None:
    _, record, use, state, days = invented()
    # No level 4 in the bulletins: B cannot be judged. No excess with the present law: A1 and A2 cannot.
    calm = np.minimum(record, 3)
    wrong = calm.copy()
    wrong[1:5] = 1
    assert ab.decide({"present": wrong, "a": calm, "b": calm}, calm, use, state, days)["a"] == "UNDECIDED"
    assert "B1 days at 4 found 5 points more: not judged" in capsys.readouterr().out
    assert ab.few(calm)
    assert not ab.few(record)


def test_the_samples_keep_blocks_together() -> None:
    days = ab.season(2025).append(ab.season(2026))
    times = ab.samples(days)
    assert times.shape == (ab.SAMPLES, len(days))
    assert (times[:, :5] == times[:, :1]).all()
    assert (times[:, 180] != times[:, 181]).any()  # a block does not reach into the next season
