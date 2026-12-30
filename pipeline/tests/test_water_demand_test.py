"""Tests of pipeline/water_demand_test.py on made-up series with a known answer."""

import datetime as dt
import math
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import water_demand_test as w


def series(rng: random.Random, e: float, years: range) -> tuple[dict, dict]:
    water, driver = {}, {}
    for g in "ABCDEF":
        x, y = 100.0, 500.0
        water[g], driver[g] = {}, {}
        for year in years:
            step = rng.gauss(0.01, 0.06)
            x *= math.exp(step)
            y *= math.exp(e * step - 0.01 + rng.gauss(0, 0.005))
            driver[g][year], water[g][year] = x, y
    return water, driver


def test_the_slope_of_yearly_changes_is_found_again():
    water, driver = series(random.Random(1), 0.4, range(1990, 2020))
    e, error = w.slope(w.changes(water, driver, 0.4, 20.0))
    assert abs(e - 0.4) < 3 * error < 0.1


def test_the_true_law_forecasts_better_than_a_constant():
    water, driver = series(random.Random(2), 0.8, range(1990, 2020))
    assert w.ahead(water, driver, 20.0, 0.8, -0.01) < w.ahead(water, driver, 20.0, 0.0, 0.0)


def test_a_straight_line_between_surveys_is_left_out():
    line = {y: 100.0 + 3.0 * (y - 2000) for y in range(2000, 2015)}
    assert w.interpolated(line)
    water, _ = series(random.Random(3), 0.4, range(1990, 2020))
    assert not w.interpolated(water["A"])


def test_the_response_to_heat_is_found_again():
    rng = random.Random(4)
    days, use = {}, {}
    for y in range(2008, 2016):
        for m in range(1, 13):
            n = w.calendar.monthrange(y, m)[1]
            days[key := f"{y}-{m:02d}"] = rng.uniform(0, 90) if m in w.SUMMER else 0.0
            use[key] = 1000.0 * n * math.exp(0.02 * days[key] / n)
    response, _ = w.monthly_response(use, days, range(2008, 2016))
    assert abs(response - 0.02) < 1e-6
    assert w.monthly_response(use, days, range(2008, 2011)) is None


def test_the_holidays_follow_easter():
    assert w.easter(2024) == dt.date(2024, 3, 31)
    assert w.holiday(dt.date(2024, 5, 9)) and w.holiday(dt.date(2024, 5, 20)) and w.holiday(dt.date(2024, 8, 15))
    assert not w.holiday(dt.date(2024, 7, 1))
