"""Shares of the small supplies, and the permitted land of the irrigation zones."""

import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from irrigation_districts import placed_by_permits
from small_supplies import unit_shares


def test_unit_share_is_the_mean_over_the_residents():
    got = unit_shares(np.array([0, 0, 1, 2]), np.array([40101, 90001, 40201, 200578215]), np.array([100.0, 300.0, 50.0, 10.0]),
                      [["4"], ["402"]], np.array([0.2, 0.1]))
    assert got == {0: 0.05, 1: 0.1}


def test_irrigated_land_moves_between_zones_and_keeps_its_sum():
    irrigated = np.concatenate([np.full(10, 0.4), np.full(10, 0.2), np.full(5, 0.3)])
    zone = np.concatenate([np.zeros(10, int), np.ones(10, int), np.full(5, -1)])
    out = placed_by_permits(irrigated, zone, np.array([100.0, 200.0]))
    assert abs(out.sum() - irrigated.sum()) < 1e-6
    assert abs(out[:10].sum() * 2.0 - out[10:20].sum()) < 1e-6
    assert np.array_equal(out[20:], irrigated[20:])
    # A zone that cannot carry its part is full, the other takes the rest.
    full = placed_by_permits(irrigated, zone, np.array([1.0, 1e6]))
    assert full.max() <= 1.0 and abs(full.sum() - irrigated.sum()) < 1e-4
