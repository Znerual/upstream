"""Rules of the protocol of research section 27: terms, choice, band and criteria."""

import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import avalanche_band as band
import avalanche_blind as blind

BASE = blind.present()


def features(today: float, yesterday: float = 0.0, before: float = 0.0) -> np.ndarray:
    x = np.array(BASE["mean"], float)
    at = BASE["features"].index
    x[at("new_snow_1d")] = today / 20
    x[at("new_snow_3d")] = (today + yesterday + before) / 40
    x[at("new_snow_3d_root")] = np.sqrt((today + yesterday + before) / 40)
    for name, mm in zip(band.DAILY, (today, yesterday, before)):
        x[at(name)] = np.sqrt(mm / 20)
    return x


def test_small_snowfall_has_no_threshold_terms_and_dry_terms_end_at_five_millimetres():
    at, n = BASE["features"].index, len(BASE["features"])
    little = band.terms(features(2.0, 2.0), BASE, True)
    assert little[at("new_snow_3d_root")] == 0 and not any(little[at(k)] for k in band.DAILY)
    assert np.isclose(little[n], 0.2) and np.allclose(little[n + 1 :], 0)  # the other features are at their mean
    much = band.terms(features(22.0, 23.0), BASE, True)
    assert np.isclose(much[at("new_snow_3d_root")], 1.0) and np.isclose(much[at("snow_today_root")], 1.0) and much[n] == 0
    assert len(band.terms(features(1.0), BASE, False)) == n


def test_levels_of_the_present_law_are_those_of_the_first_script():
    x = np.random.default_rng(1).normal(BASE["mean"], BASE["sd"], (2000, len(BASE["mean"])))
    level = band.levels(BASE, x)
    assert (level == blind.levels(BASE, x)).all() and len(np.unique(level)) == 4
    d = band.distance(BASE, x, level)
    assert np.isinf(d[(level == 1) | (level == 4)]).all() and np.isfinite(d[(level == 2) | (level == 3)]).all()


def test_choice_needs_all_three_conditions():
    now = {"same": 0.55, "missed_dry": 100, "false_small": 100, "right": 55}
    good = {"same": 0.565, "missed_dry": 80, "false_small": 80, "right": 56}
    table = {"present": now, "L1": good, "L2": good | {"right": 57}, "L3": good | {"right": 60, "missed_dry": 81}, "L4": now}
    assert band.choose(table) == "L2"
    assert band.choose({k: now for k in ("present", *band.VARIANTS)}) is None


def test_band_figures_and_criteria():
    record = np.array([[2, 3, 2, 1, 4, 3, 0]])
    level = np.array([[2, 2, 3, 3, 3, 3, 3]])
    marked = np.array([[False, True, True, True, False, False, True]])
    f = band.band_figures(level, record, marked, record > 0)
    assert f["days"] == 6 and f["n_marked"] == 3 and f["n_false"] == 2 and f["false_in"] == 1
    assert np.isclose(f["same"], 2 / 6) and np.isclose(f["inside"], 4 / 6) and np.isclose(f["middle"], 2 / 3)
    good = {"days": 9000, "marked": 0.15, "n_marked": 900, "n_false": 900, "false_in": 0.34, "middle": 0.8, "same": 0.56}
    good |= {"inside": 0.601, "same_marked": 0.45, "same_other": 0.55, "two": 0.6, "three": 0.2}
    assert all(band.judge_d(good, 0.03).values())
    assert band.judge_d(good | {"middle": 0.79}, 0.03)["D3 bulletin 2 or 3 on 80 % of the marked days"] is False
    assert list(band.judge_d(good | {"n_marked": 499}, 0.03).values()).count(None) == 3


def test_count_of_the_ratings_decides_what_is_judged():
    record = np.full((60, 100), 2)
    assert band.enough(record) == (False, False)
    record[:25, :20] = 3
    assert band.enough(record) == (True, False)
    record[:4, :15] = 4
    assert band.enough(record) == (True, True)
