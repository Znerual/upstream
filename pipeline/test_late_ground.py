"""Tests of late_ground.py."""
import numpy as np

import late_ground


def test_share_of_a_unit_above_the_height():
    label = np.array([0, 0, 0, 0, 1, 1, 9], "<u4")
    height = np.array([1500, 1900, 2000, np.nan, 500, 600, 3000], "<f4")
    share = late_ground.shares_above(label, height, 3, 1900.0)
    assert np.allclose(share, [2 / 3, 0, 0])
