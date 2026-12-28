"""Tests of rain_from_gauges.py: the interpolation and the move of rain to calendar days."""

import numpy as np
import rain_from_gauges as r


def test_interpolation_returns_the_residual_of_a_station_without_error_and_nothing_far_away():
    n = r.MIN_STATIONS
    x = np.arange(n) * 40.0
    between = np.exp(-np.abs(x[:, None] - x) / 25.0)
    residual = np.random.default_rng(1).normal(size=(n, 2))
    far = np.exp(-np.abs(x + 1e4) / 25.0)
    out = r.interpolate(residual, between, np.vstack([between[3], far]), np.array([True, False]), 0.0)
    assert np.isclose(out[0, 0], residual[3, 0])
    assert abs(out[1, 0]) < 1e-9
    assert (out[:, 1] == 0).all()


def test_too_few_stations_change_nothing():
    n = r.MIN_STATIONS - 1
    assert (r.interpolate(np.ones((n, 1)), np.eye(n), np.ones((1, n)), np.array([True]), 0.1) == 0).all()


def test_calendar_days_keep_the_old_shares_and_the_water():
    old = np.array([[10.0, 0.0, 4.0, 0.0]])
    moved = np.array([[7.0, 3.0, 4.0, 0.0]])
    assert np.allclose(r.move_to_calendar_days(old, old, moved), moved)
    twice = r.move_to_calendar_days(2 * old, old, moved)
    assert np.allclose(twice, 2 * moved)
    assert (twice >= 0).all()
