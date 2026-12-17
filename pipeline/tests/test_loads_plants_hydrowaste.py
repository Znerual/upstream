"""Outfalls on their receiving river (pipeline/loads_plants_hydrowaste.py): the regional runoff limit and the search."""

import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import loads_plants_hydrowaste as plants


def test_the_runoff_limit_follows_the_gauges_nearby_and_never_exceeds_the_highest():
    dry = [[0, k, 0.003] for k in range(5)]
    wet = [[1000, k, 0.06] for k in range(5)]
    gauges = np.array(dry + wet)
    assert np.isclose(plants.runoff_limit(gauges, 1, 1, 0.05), 0.006)
    assert plants.runoff_limit(gauges, 999, 1, 0.05) == 0.05
    assert plants.runoff_limit(np.empty((0, 3)), 1, 1, 0.05) == 0.05


def test_the_nearest_river_is_the_largest_of_the_nearest_cells_that_drain_enough():
    upstream = np.array([[5.0, 200.0, 900.0], [5.0, 5.0, 300.0], [5.0, 5.0, 5.0]])
    labels = np.zeros((3, 3), dtype="<u4")
    near = sorted(((i, j) for i in range(-2, 3) for j in range(-2, 3)), key=lambda o: o[0] ** 2 + o[1] ** 2)
    assert plants.nearest_river(upstream, labels, 1, 1, 100.0, near) == (1, 2)
    assert plants.nearest_river(upstream, labels, 1, 1, 500.0, near) == (0, 2)
    assert plants.nearest_river(upstream, labels, 1, 1, 5000.0, near) is None
    labels[1, 2] = 0xFFFFFFFF
    assert plants.nearest_river(upstream, labels, 1, 1, 100.0, near) == (0, 1)
