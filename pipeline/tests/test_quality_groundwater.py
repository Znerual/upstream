"""Placing of the nitrate stations on border rivers and the groundwater table of the Nitrate Directive report."""

import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import quality_groundwater_at
import quality_obs_nitrate_at
from quality_obs_snap import Network


def network(upstream: list[list[float]]) -> Network:
    """A window of 1 km cells, every cell a unit of its own."""
    net = Network.__new__(Network)
    net.upstream = np.array(upstream, dtype="<f4")
    net.labels = np.arange(net.upstream.size, dtype="<u4").reshape(net.upstream.shape)
    net.x0, net.dx, net.y0, net.dy = 0.0, 1000.0, 0.0, -1000.0
    return net


def test_a_border_river_takes_the_river_and_not_a_ditch():
    net = network([[2.2, 1.0, 210.0]])
    # 2.3 km2 lie in the country: the ditch fits that number, the river beside it is meant.
    assert quality_obs_nitrate_at.place(net, 500.0, -500.0, 2.3, True, 2) == (2, 210.0)
    assert quality_obs_nitrate_at.place(net, 500.0, -500.0, 2.3, False, 2)[0] == 0


def test_a_station_beside_a_large_river_is_not_put_on_it():
    net = network([[3.0, 1.0, 100000.0]])
    assert quality_obs_nitrate_at.place(net, 500.0, -500.0, 2700.0, False, 2) is None
    # The Danube enters with its catchment within the country.
    assert quality_obs_nitrate_at.place(net, 500.0, -500.0, 47000.0, False, 2) == (2, 100000.0)


def test_the_mean_of_the_last_period_is_read():
    text = """Tabelle 4 Nitrat in Grundwasserkörpern – Konzentrationen und Trends ..... 25
Tabelle 4 Nitrat in Grundwasserkörpern – Konzentrationen und Trends
 GK100020   Marchfeld [DUJ]                        55,3         72,1           54,8           69,9         48,6         57,2      -6,7            -6,2
 GK100039        Mittleres Ennstal (Trautenfels bis      0,9          1,8       1,6          5,6           3,6          12,6      2,6             1,9
"""
    rows = quality_groundwater_at.table_four(text)
    assert rows["GK100020"] == ("Marchfeld [DUJ]", 48.6)
    assert rows["GK100039"][1] == 3.6
