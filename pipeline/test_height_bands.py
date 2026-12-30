"""Tests of height_bands.py."""

import height_bands
import numpy as np


def test_bands_hold_equal_areas_and_keep_the_mean_of_the_unit():
    height = np.random.default_rng(2).uniform(500, 2500, 1000)
    bands = np.array(height_bands.bands_of(height, 5, 6.0, 0.2))
    share, temperature, rain = bands.T
    assert np.allclose(share, 0.2)
    assert abs((share * temperature).sum()) < 1e-9
    assert np.isclose((share * rain).sum(), 1.0)
    assert (np.diff(temperature) < 0).all() and (np.diff(rain) > 0).all()
    assert abs((temperature[0] - temperature[-1]) - 6.0 * 1.6) < 0.5


def test_a_flat_unit_has_no_spread():
    for _, temperature, rain in height_bands.bands_of(np.full(40, 300.0), 5, 6.0, 0.2):
        assert abs(temperature) < 1e-9 and abs(rain - 1.0) < 1e-9
