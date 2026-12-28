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
    row = dict(zip(t.LINK_HEADER, t.rail_row(link, {"rail:X-Y": 20.0}, {}, {}, {})))
    assert row["capacity"] >= row["own"] + row["heavy"] and row["kind"] == "count"
    assert (row["hours"], row["time"]) == (0.65, "estimated")
    row = dict(zip(t.LINK_HEADER, t.rail_row(link, {}, {}, {"rail:X-Y": 42.0}, {"rail:X-Y": 60.0})))
    assert (row["hours"], row["time"], row["estimated_hours"]) == (0.75, "timetable", 0.65)
    row = dict(zip(t.LINK_HEADER, t.rail_row(link, {}, {}, {}, {"rail:X-Y": 60.0})))
    assert (row["hours"], row["time"], row["estimated_hours"]) == (1.05, "mvo", 0.65)


def test_the_time_of_a_line_is_the_mean_of_its_trains():
    calendar = [{"service_id": "x", "start_date": "20240101", "end_date": "20241231"} | dict.fromkeys(
        ["monday", "tuesday", "wednesday", "thursday", "friday"], "1") | {"saturday": "0", "sunday": "0"}]
    share = t.service_days(calendar, [{"service_id": "x", "date": "20240909", "exception_type": "2"}], ["2024-09-09"])
    assert share == {"x": pytest.approx(4 / 7)}
    trips = {"there": [("a", 0, 10), ("m", 20, 21), ("b", 40, 41)], "back": [("b", 0, 100), ("a", 150, 150)], "other": [("a", 0, 0)], "never": [("a", 0, 0), ("b", 9, 9)]}
    ends, link = {"A": {"a"}, "B": {"b"}}, {"link": "rail:A-B", "from": "A", "to": "B"}
    assert t.line_times(trips, {"there": 1, "back": 3, "other": 1}, ends, [link]) == [["rail:A-B", 45, 30, 2]]
    assert t.minutes("24:30:30") == 1470.5


def test_the_main_station_of_a_node():
    stops = {"1": ("Town Hbf", (15.0, 48.0)), "2": ("Town Hbf", (15.0, 48.0)), "3": ("Suburb", (15.02, 48.0)), "4": ("Far", (17.0, 48.0))}
    use = {"1": 30, "2": 30, "3": 100, "4": 500}
    assert t.main_station((15.0, 48.0), None, stops, use) == {"1", "2"}
    assert t.main_station((15.0, 48.0), "Suburb", stops, use) == {"3"} and t.main_station((10.0, 48.0), None, stops, use) == set()


def test_tables_that_do_not_fit_the_package_are_refused():
    nodes, graph = [{"node": "A"}, {"node": "B"}], [{"link": "road:A-B", "mode": "road", "from": "A", "to": "B"}]
    links, pairs = [{"link": "road:A-B", "from": "A", "to": "B"}], [{"market": "work", "from": "A", "to": "B"}]
    assert t.check(links, pairs, [], graph, nodes) == []
    faults = t.check([{"link": "road:A-C", "from": "A", "to": "C"}], [{"market": "x", "from": "A", "to": "Z"}], [{"link": "n", "from": "", "to": ""}], graph, nodes)
    assert len(faults) == 5, faults


def test_years_with_a_footnote_mark_have_a_fuel_price():
    text = "   1984      0,749\n   2010     1,218    1,132\n   2011*    1,379    1,345\n  2022**    1,716    1,816\n* a note 2011 1,000 1,000\n"
    assert t.fuel_prices(text) == {2010: pytest.approx(1.175), 2011: pytest.approx(1.362), 2022: pytest.approx(1.766)}


def test_a_ticket_loses_real_value_between_the_steps_of_its_price():
    steps = [[2021, 0, "2021-01", 1000.0, "published", "a"], [2022, 3, "2022-08-01", 1200.0, "published", "b (press)"]]
    rows = t.ticket_prices(steps, {2020: 1.0, 2021: 1.0, 2022: 1.25, 2023: 1.5})
    assert [[*r[:2], *r[3:5]] for r in rows] == [[2021, 0, 1000, 1000], [2022, 0, 800, 1000], [2022, 3, 960, 1200], [2023, 0, 800, 1200]]
    assert [r[2] for r in rows] == ["2021-01", "2021-01", "2022-08-01", "2022-08-01"] and [r[6] for r in rows] == ["", "", "press", "press"]


def test_a_figure_that_only_the_press_names_is_marked():
    assert t.marks("1 July 2025 (press)") == "press" and t.marks("Sold until then (ORF)", "doubtful") == "doubtful press"
    assert t.marks("1 January 2023 (Court of Audit 2025/38; press)") == "" and t.marks("October 2021, mean of the variants (state)") == "mean"


def test_the_recorded_prices_and_the_expense_of_the_region():
    rows = t.read(TABLES / "tickets.csv") + t.read(TABLES / "state_tickets.csv")
    for r in rows:
        # A step stands at the season whose begin is nearest to its day.
        year, month = map(int, r["from"].split("-")[:2])
        begin = 12 * int(r["year"]) + 3 * int(r["season"]) - 1
        assert 12 * year + month - 1 - begin <= 1 and r["source"] and set(r["mark"].split()) <= {"press", "mean"}
    [cost] = t.read(TABLES / "expense.csv")
    assert float(cost["meur"]) == pytest.approx(float(cost["sales_meur"]) + float(cost["budget_meur"]), abs=0.01) and cost["source"]


def test_a_count_for_two_states_is_split_by_their_people():
    people = {s: 1e6 for s in t.STATE_TICKET_STEPS} | {1: 0.25e6, 3: 0.75e6}
    january = {(s, y): 0.5e6 if s == 9 else n for s, n in people.items() for y in range(2011, 2023)}
    rows = {r[0]: r for r in t.state_passes(people, {2021: 1.25, 2011: 0.5}, january)}
    assert len(rows) == 9 and rows[1][2] == pytest.approx(17.0) and rows[3][2] == pytest.approx(51.0)
    assert rows[3][3:5] == ["", ""] and rows[9][3:5] == [898.0, 449.0] and rows[5][3] == 476.0
    # Passes counted before the ticket, in thousand at the people of the base year; none where no count is known.
    assert rows[9][6] == pytest.approx(746.0)
    assert rows[5][6] == pytest.approx(34.764) and rows[4][3] == "" and rows[1][6] == ""


def test_a_count_of_holders_becomes_a_share_of_the_adults_of_its_day():
    people = {(s, y): 1e6 * (1 + 0.1 * (y - 2020)) for s in (1, 3) for y in (2020, 2021)}
    counts = {(0,): [("2020-07-01", (10.0, 5.0), "measured", "a")], (1, 3): [("2021-12-31", (22.0,), "measured", "b")]}
    rows = {tuple(r[:2]): r for r in t.holder_rows(counts, people)}
    assert set(rows) == {(0, 0), (0, 1), (1, 0), (3, 0)}
    assert rows[0, 0][5] == pytest.approx(10 / 2100 / t.ADULTS[0], rel=1e-3) and rows[0, 1][4] == 5
    # After the last count of the people that number stays.
    assert rows[1, 0][4] == 11 and rows[1, 0][5] == pytest.approx(11 / 1100 / sum(t.ADULTS), rel=1e-3)


def test_the_counted_holders_of_the_region():
    rows = t.read(TABLES / "holders.csv")
    assert {int(r["area"]) for r in rows} == set(range(10))
    for area in range(10):
        for category in (0, 1) if area == 0 else (0,):
            own = [r for r in rows if (int(r["area"]), int(r["category"])) == (area, category)]
            times = [float(r["time"]) for r in own]
            assert times == sorted(set(times)) and all(0 < float(r["share"]) < 1 for r in own)
            assert all(r["source"] and r["status"] in ("measured", "estimated") for r in own)
    marked = lambda mark: {(int(r["area"]), r["date"]) for r in rows if mark in r["mark"].split()}
    assert marked("doubtful") == {(6, "2021-12-28"), (6, "2022-09-30")} and {area for area, _ in marked("split")} == {1, 3}


def test_the_tables_of_the_region():
    links, pairs = t.read(TABLES / "links.csv"), t.read(TABLES / "pairs.csv")
    assert len({r["link"] for r in links}) == len(links)
    # A line without a direct train is none for passengers, and its absence from the package is no fault.
    assert not t.NO_TRAINS & {r["link"] for r in links}
    assert all(float(r["capacity"]) > 0 and float(r["hours"]) > 0 for r in links)
    # Values under the licence of the MVO (CREDITS.md, row 98) are known by number; a new one needs a decision and a change here.
    print(f"{len(t.from_mvo(links))} values under the MVO licence: {t.from_mvo(links)}")
    assert t.from_mvo(links) == [] and {r["time"] for r in links} == {"timetable", "estimated"}
    assert all(r["hours"] == r["estimated_hours"] for r in links if r["time"] == "estimated")
    year = lambda mode: sum(float(r[mode]) * float(r[f"{mode}_km"]) for r in pairs) * 365 / 1e9
    # Residents in 2024, bn person-km: the totals of the base year.
    assert year("car") == pytest.approx(86.3, abs=0.5)
    assert year("rail") == pytest.approx(13.05, abs=0.1)
    history = {int(r["year"]): r for r in t.read(TABLES / "history.csv")}
    assert all(float(history[t.BASE_YEAR][k]) == 1 for k in ("fuel", "fare", "trains"))
    assert set(range(1996, t.BASE_YEAR + 1)) <= set(history)
    assert all(float(r["after"]) == t.after_pandemic(y) for y, r in history.items())
