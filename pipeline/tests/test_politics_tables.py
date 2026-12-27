"""Pure functions of politics_tables.py: dates, camps, election diagrams and candidates."""

import importlib.util
import pathlib

import pytest

SPEC = importlib.util.spec_from_file_location(
    "politics_tables", pathlib.Path(__file__).resolve().parent.parent / "politics_tables.py"
)
pt = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(pt)


def test_dates_are_sundays():
    assert pt.day("fand am 26.&nbsp;Jänner statt", 2020) == "2020-01-26"
    with pytest.raises(SystemExit):
        pt.day("am 20. Jänner", 2020)


def test_camps_join_predecessors_and_sum_to_100():
    c = pt.camps({"SPÖ": 40, "FPÖ": 10, "BZÖ": 10, "XY": 20})
    assert c["nat"] == pytest.approx(25) and c["other"] == pytest.approx(25)
    assert sum(c.values()) == pytest.approx(100)


def test_diagram_reads_both_ways_of_writing():
    text = "x{{Wahldiagramm\n| PARTEI1 = ÖVP\n| ERGEBNISNEU1 = 64.64\n| ERGEBNISALT1 = 62\n|PARTEI2=[[A|B]]|ERGEBNIS2=4.5}} y"
    assert pt.diagram(text) == {"ÖVP": 64.64, "B": 4.5}


def test_turnout_from_counts():
    text = '|Wahlberechtigte\n|colspan="3"|782.674\n|----\n|Abgegebene Stimmen\n|align="right"|700.000\n'
    assert pt.turnout(text) == pytest.approx(100 * 700 / 782.674)


def test_candidates_with_a_second_round():
    text = "{{Wahl Kandidaten\n| [[A B|A]]\n| ÖVP\n| 10\n| z1=30\n| C\n| SPÖ\n| 12\n| z2=20\n}}"
    assert pt.candidates(text) == [("A", "ÖVP", 10, 30), ("C", "SPÖ", 12, 20)]
