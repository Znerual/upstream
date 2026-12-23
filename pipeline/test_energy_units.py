"""Tests of energy_units.py: the turbine ratings, the shares and the state of a unit."""

import numpy as np
import pandas as pd
from energy_units import (
    NO_UNIT,
    rating_mw,
    shares,
    states,
    turbine_weights,
    unit_of_points,
)


def test_ratings_in_mw():
    assert [rating_mw(t) for t in ("3 MW", "600 kW", "2,35MW", "3000 kW")] == [3.0, 0.6, 2.35, 3.0]
    assert np.isnan([rating_mw(t) for t in ("yes", "small_installation", None)]).all()


def test_turbines_without_a_rating_take_the_median():
    elements = [{"tags": {"generator:output:electricity": t}} for t in ("1 MW", "2 MW", "6 MW", "yes")] + [{}]
    assert turbine_weights(elements).tolist() == [1.0, 2.0, 6.0, 2.0, 2.0]


def test_points_outside_the_units_are_dropped_or_snapped():
    labels = np.array([[0, NO_UNIT, NO_UNIT], [1, 1, NO_UNIT]], dtype="<u4")
    transform = [0.0, 10.0, 0.0, 20.0, 0.0, -10.0]
    x, y = [5.0, 15.0, 25.0, 500.0], [15.0, 5.0, 5.0, 5.0]
    assert unit_of_points(labels, transform, x, y, False).tolist() == [0, 1, NO_UNIT, NO_UNIT]
    assert unit_of_points(labels, transform, x, y, True).tolist() == [0, 1, 1, 1]


def test_shares_are_of_the_national_total():
    out = shares(np.array([0, 1, 1, NO_UNIT]), np.array([1.0, 2.0, 3.0, 4.0]), 3)
    assert np.allclose(out, [0.1, 0.5, 0.0])


def test_state_from_residents_else_the_nearest_unit_unless_abroad():
    zones = pd.DataFrame({"unit": [0, 0, 0, 1, 3], "zone": ["30101", "10101", "10102", "90001", "9162000"],
                          "country": ["", "", "", "", "DEU"], "persons": [50.0, 30.0, 30.0, 5.0, 100.0]})
    centres = np.array([[0.0, 0.0], [0.0, 10.0], [0.0, 9.0], [0.0, 1.0], [0.0, 2.0]])
    # Unit 0: 60 residents in state 1 against 50 in state 3. Unit 2 has nobody and takes unit 1; unit 3 has foreigners only.
    assert states(zones, centres, None) == ["1", "9", "9", "", "1"]
    # With the country mask, a unit without residents abroad stays empty as well.
    assert states(zones, centres, np.array([True, True, True, False, False])) == ["1", "9", "9", "", ""]
    # A plant of the country gives a border unit the nearest state all the same.
    plants = np.array([False, False, False, True, False])
    assert states(zones, centres, np.array([True, True, True, False, False]), plants) == ["1", "9", "9", "1", ""]
