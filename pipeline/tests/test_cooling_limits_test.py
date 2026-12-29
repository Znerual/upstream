"""The law of the discharge limits and the reader of the messages, on made-up values."""

import csv
import pathlib
import sys

import numpy as np
import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import cooling_limits_test as c

KEYS = ["status", "identifiant", "numero_de_version", "nom", "filiere", "date_de_debut", "date_de_fin", "information_complementaire", "puissance_maximale_mw", "puissance_disponible_mw", "type"]


def test_loss_rises_with_heat_and_low_flow():
    site = c.SITES["ST ALBAN"]
    assert c.lost_share(site, 18.0, 2000.0, 0.0) == 0
    assert c.lost_share(site, 27.0, 600.0, 0.0) == pytest.approx(1 - 1 / c.warming(site, 1.0, 600.0))
    assert c.lost_share(site, 18.0, 300.0, 0.0) == pytest.approx(1 - 3 / c.warming(site, 1.0, 300.0))
    assert c.lost_share(site, 28.5, 600.0, 0.0) == 1


def test_reactors_with_towers_go_down_last():
    site = c.SITES["BUGEY"]
    once = site["once"] / (site["once"] + site["towers"])
    assert 0 < c.lost_share(site, 25.0, 400.0, 0.0) < once
    assert c.lost_share(site, 25.95, 400.0, 0.0) == pytest.approx(once)


def test_area():
    assert c.area(np.array([1.0, 2.0, 3.0, 4.0]), np.array([False, False, True, True])) == 1
    assert c.area(np.zeros(4), np.array([False, False, True, True])) == 0.5


def test_messages(tmp_path):
    cause = c.ENVIRONMENT + " ------------ Environmental issues."
    rows = [
        ("Active", "a", 1, "BUGEY 2", "2026-07-01T02:00:00+02:00", "2026-07-02T02:00:00+02:00", cause, 910, 0, "Fortuite"),
        ("Active", "a", 2, "BUGEY 2", "2026-07-01T02:00:00+02:00", "2026-07-01T14:00:00+02:00", cause, 910, 410, "Fortuite"),
        ("Active", "b", 1, "BUGEY 2", "2026-07-01T12:00:00+02:00", "2026-07-03T02:00:00+02:00", "", 910, 0, "Planifi\u00e9e"),
        ("Annul\u00e9e", "c", 1, "ST ALBAN 1", "2026-07-01T02:00:00+02:00", "2026-07-03T02:00:00+02:00", cause, 1335, 0, "Fortuite"),
        ("Active", "d", 1, "BUGEY 3", "2026-07-01T02:00:00+02:00", "2026-07-03T02:00:00+02:00", "", "", "", "Chronique PMIN"),
    ]
    (tmp_path / "sealed").mkdir()
    with (tmp_path / "sealed/edf_unavail.csv").open("w", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(KEYS)
        for r in rows:
            w.writerow([*r[:4], "Nucl\u00e9aire", *r[4:]])
    lost, out = c.messages(tmp_path)
    assert {k: v for k, v in lost.items() if v} == {("BUGEY", "2026-07-01"): 5000}
    assert out["BUGEY", "2026-07-01"] == 14 * 910
