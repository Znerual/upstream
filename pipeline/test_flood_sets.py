"""Tests of flood_sets.py and country_peaks.py: measures, the choice of sets, the changes of a parameter file."""

import country_peaks
import flood_sets as f
import numpy as np
import pytest


class Net:
    """Two units side by side, each its own river, 200 km apart."""

    def __init__(self):
        self.n = 2
        self.area = np.array([100.0, 100.0])
        self.xy = np.array([[0.0, 0.0], [200.0, 0.0]])
        self.children = [[], []]

    def upstream(self, unit):
        return [unit]


GAUGES = [{"hzb": str(u), "unit": str(u), "through": "all", "area_km2": "100", "grid_km2": "100", "through_km2": "0"}
          for u in (0, 1)]
DAY = np.arange(np.datetime64("1961-01-01"), np.datetime64("1996-01-01"))


def flow():
    rng = np.random.default_rng(3)
    return np.exp(rng.normal(size=(len(DAY), 2)).cumsum(0) * 0.02) + rng.gamma(0.2, 4.0, (len(DAY), 2))


def test_a_perfect_run_scores_one_and_finds_every_flood():
    q = flow().astype("f4")
    m = f.measure(Net(), GAUGES, q.T.astype(float), q, DAY)
    assert np.allclose(m[:, :3], 1.0) and np.allclose(m[:, 5:], 0.0)
    assert (m[:, 3] == m[:, 4]).all() and m[:, 4].min() > 0
    weights = {"kge": 2, "log": 0, "maximum": 1, "floods": 3, "low_flow": 4}
    assert f.score(m[0], weights) == pytest.approx(1.0)
    wrong = f.measure(Net(), GAUGES, q.T.astype(float), 1.5 * q, DAY)
    # A run with half as much water again keeps its own floods (each side has its own ten-year flood), not its low flow.
    assert np.allclose(wrong[:, 3], m[:, 3]) and (wrong[:, 6] > 0.3).all()


def test_a_unit_takes_the_set_of_its_own_gauge():
    good, bad = [1.0, 1.0, 1.0, 9, 9, 0, 0.0, 0.0], [0.2, 0.2, 1.4, 2, 9, 5, 0.5, 0.5]
    measures = np.array([[good, bad], [bad, good]], float)
    similar = [{"unit": str(u), "donor": "a", "elevation_m": "500", "karst_share": "0"} for u in (0, 1)]
    weights = {"kge": 2, "log": 0, "maximum": 1, "floods": 3, "low_flow": 4}
    assert f.choose(Net(), GAUGES, measures, ["a+fast", "b+fast"], similar, weights, lambda s: s.split("+")[0]) == [
        "a+fast", "b+fast"]


def test_a_gauge_inside_a_unit_takes_its_share():
    net = Net()
    net.children = [[1], []]
    gauge = {"unit": "0", "through": "1", "area_km2": "125", "grid_km2": "125", "through_km2": "100"}
    outflow = np.array([[10.0, 6.0]])
    assert f.flow_at(gauge, outflow, net) == pytest.approx(6 + 4 * 0.25)


def test_changes_of_a_parameter_file():
    text = "k0 = 2.0\nupper_threshold = 30\nt_snow = -1.0\n"
    new = country_peaks.changed(text, {"k0": "*2.6", "upper_threshold": "<10", "t_snow": "+-1.5",
                                       "saturation_runoff_share": "=0.25"})
    assert new == "k0 = 5.2\nupper_threshold = 10.0\nt_snow = -2.5\nsaturation_runoff_share = 0.25\n"
    with pytest.raises(SystemExit):
        country_peaks.changed(text, {"k9": "*2"})


def test_the_switch_moves_the_forcing_and_back(tmp_path):
    used = tmp_path / "forcing"
    used.mkdir()
    (used / "forcing.json").write_text("{}")
    assert country_peaks.arrange_forcing(tmp_path, True).name == "forcing-grid"
    assert not used.exists()
    used.mkdir()
    (used / "forcing.json").write_text('{"rain_gauges": {}}')
    assert country_peaks.arrange_forcing(tmp_path, True).name == "forcing-grid"
    assert country_peaks.arrange_forcing(tmp_path, False) == used
    assert not country_peaks.corrected(used) and not (tmp_path / "forcing-grid").exists()
