"""Closures of roads by cause and event (docs/research/closure-cases.md)."""

import datetime as dt
import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "pipeline"))

import closure_cases as cc


def test_the_first_cause_counts_and_other_kinds_are_left_out():
    assert cc.cause_of("closed because of a mudslide and flooding") == "debris flow"
    assert cc.cause_of("washout, debris flow above") == "flood"
    assert cc.cause_of("vehicles spun out in heavy snow") == "snow"
    assert cc.cause_of("avalanche control, snow") is None
    assert cc.cause_of("paving") is None


def test_a_closure_runs_from_closed_to_the_next_message_that_says_otherwise():
    def message(day, pattern, text):
        return {"localupdatetime": f"2015-06-{day:02d} 12:00:00", "trafficpattern": pattern, "advisorymessage": text}

    slide = "Highway 1 closed because of mudslide."
    rows = [message(2, "CLOSED", slide), message(1, "OPEN", "Watch for debris"), message(3, "CLOSED", slide), message(5, "SINGLE LANE", "Alternating traffic")]
    [(start, end, cause, _)] = cc.spans_old(rows)
    assert (start.day, end.day, cause) == (2, 5, "debris flow")


def test_norway_counts_only_whole_roads_of_the_main_network(tmp_path):
    base = {"Utgår_Stengt fra dato": "2020-05-01", "Utgår_Stengt fra klokkeslett": "0600", "Utgår_Åpent fra dato": "2020-05-02",
        "Utgår_Åpent fra klokkeslett": "1800", "Stengning": "Stengt for all trafikk", "road": ["EV6 S1D1"]}
    rows = [base, base | {"road": ["FV5 S1D1"]}, base | {"Stengning": "Ett felt"}, base | {"Utgår_Åpent fra dato": None}]
    file = tmp_path / "slides.json"
    file.write_text(json.dumps(rows))
    [closure] = cc.norway(file)
    assert closure["days"] == 1.5


def test_closures_of_one_storm_are_one_event():
    def closure(day, cause="flood", country="Norway"):
        return {"start": dt.datetime(2020, 5, day), "days": 1.0, "cause": cause, "from": country}

    groups = cc.events([closure(9), closure(1), closure(3), closure(3, "snow"), closure(2, country="British Columbia")])
    assert sorted(len(g) for g in groups) == [1, 1, 1, 2]
    assert cc.quantile([1.0, 2.0, 3.0, 4.0, 5.0], 0.9) == 4.6


def test_the_table_of_the_game_has_the_numbers_of_events_that_the_page_names():
    rules = tomllib.loads((ROOT / "regions/common/transport.toml").read_text())["closures"]
    page = (ROOT / "docs/research/closure-cases.md").read_text()
    for key, events in {"debris_days_road": 80, "flood_days_road": 51, "stuck_hours_road": 82, "debris_days_rail": 5}.items():
        values = rules[key]["value"]
        assert len(values) == events
        assert str(events) in page
        assert values == sorted(values)
