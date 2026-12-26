"""Pure functions of passenger_tables.py, and the tables of the repository against their rules."""

import importlib.util
import pathlib

import pytest

PIPELINE = pathlib.Path(__file__).resolve().parent.parent
TABLES = PIPELINE.parent / "regions/austria/passengers"

spec = importlib.util.spec_from_file_location("passenger_tables", PIPELINE / "passenger_tables.py")
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)


def test_small_pairs_leave_and_the_totals_hold():
    cells = {("work", "A", "B"): [100.0, 10, 0, 5000, 600, 0], ("work", "A", "C"): [1.0, 1, 0, 90, 80, 0], ("long", "A", "C"): [1.0, 0, 0, 150, 0, 0]}
    out = t.merged_pairs(cells, 5.0)
    assert set(out) == {("work", "A", "B")}
    assert out["work", "A", "B"] == pytest.approx([101, 11, 0, 5090, 680, 0])


def test_counted_trains_take_the_mean_of_both_directions():
    rows = [{"net_seg20": f"ATS{d}0026_TEN", "train": "TRN_GD", "OBS_VALUE": str(366 * n)} for d, n in ((1, 40), (2, 30))]
    rows.append({"net_seg20": "ATS10026_TEN", "train": "TRN_PAS", "OBS_VALUE": "9999"})
    assert t.counted_trains(rows, "TRN_GD") == {"rail:IBK-BRE": 35}
    assert t.passenger_trains(271, 30) == 30 and t.passenger_trains(40, 30) == 40 and t.passenger_trains(12, None) == 12


def road(**kw) -> dict:
    return {"link": "road:A-B", "from": "A", "to": "B", "km": "50", "ch": "0.5", "toll_eur": "20", "abroad": "0", "tunnel_km": "0"} | kw


def test_a_road_takes_its_count_only_as_a_motorway():
    counts = [{"light": "30000", "lorry": "3000"}, {"light": "50000", "lorry": "5000"}]
    row = dict(zip(t.LINK_HEADER, t.road_row(road(), counts, 7.0)))
    assert (row["own"], row["heavy"], row["kind"], row["capacity"], row["main"]) == (40000, 4000, "count", 80000, 1)
    row = dict(zip(t.LINK_HEADER, t.road_row(road(toll_eur="0"), counts, 7000.0)))
    assert (row["own"], row["heavy"], row["kind"], row["main"]) == (7000, 560, "rule", 0)
    assert t.lanes(80000, True) == 6


def test_a_line_has_a_path_for_every_train():
    link = {"link": "rail:X-Y", "from": "X", "to": "Y", "km": "50", "ph": "0.6", "trains": "80", "abroad": "0", "tunnel_km": "0"}
    row = dict(zip(t.LINK_HEADER, t.rail_row(link, {"rail:X-Y": 20.0}, {})))
    assert row["capacity"] >= row["own"] + row["heavy"] and row["kind"] == "count"


def test_tables_that_do_not_fit_the_package_are_refused():
    nodes, graph = [{"node": "A"}, {"node": "B"}], [{"link": "road:A-B", "mode": "road", "from": "A", "to": "B"}]
    links, pairs = [{"link": "road:A-B", "from": "A", "to": "B"}], [{"market": "work", "from": "A", "to": "B"}]
    assert t.check(links, pairs, [], graph, nodes) == []
    faults = t.check([{"link": "road:A-C", "from": "A", "to": "C"}], [{"market": "x", "from": "A", "to": "Z"}], [{"link": "n", "from": "", "to": ""}], graph, nodes)
    assert len(faults) == 5, faults


def test_the_tables_of_the_region():
    links, pairs = t.read(TABLES / "links.csv"), t.read(TABLES / "pairs.csv")
    assert len({r["link"] for r in links}) == len(links)
    assert all(float(r["capacity"]) > 0 and float(r["hours"]) > 0 for r in links)
    year = lambda mode: sum(float(r[mode]) * float(r[f"{mode}_km"]) for r in pairs) * 365 / 1e9
    # Residents in 2024, bn person-km: the totals of the base year.
    assert year("car") == pytest.approx(86.3, abs=0.5)
    assert year("rail") == pytest.approx(13.05, abs=0.1)
    history = {int(r["year"]): r for r in t.read(TABLES / "history.csv")}
    assert all(float(history[t.BASE_YEAR][k]) == 1 for k in ("fuel", "fare", "trains"))
