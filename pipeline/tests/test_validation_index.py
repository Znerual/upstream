"""Types of entries in the validation log (docs/design/feature-classes.md, section 7)."""

import datetime
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import validation_index as v


@pytest.fixture
def log(tmp_path, monkeypatch):
    (tmp_path / "docs/validation").mkdir(parents=True)
    monkeypatch.setattr(v, "ROOT", tmp_path)
    monkeypatch.setattr(v, "DIR", tmp_path / "docs/validation")
    monkeypatch.setattr(v, "LOG", tmp_path / "docs/validation.md")
    return tmp_path


def test_the_types_stand_apart_in_the_index(log):
    v.new("Discharge against the gauge")
    v.new("spikes, 4 to 14 % a year from 5 cases", "C")
    v.new("Electricity of the states", "B")
    text = v.LOG.read_text()
    places = [text.index(s) for s in ("## Features with a mark", "## Ranges, untested", "(class C): spikes", "## Records, shown", "(class B): Elec", "## Results against", "[Discharge against")]
    assert places == sorted(places)
    assert v.LOG.read_text() == v.index_text()


def test_the_title_alone_decides_and_old_entries_stay_results():
    assert v.class_of("Voter model: range of class C") == ""
    assert v.class_of("Range, untested (class C): x") == "C"
    assert v.class_of("Record, shown (class B): x") == "B"


def test_a_range_has_its_sections_and_no_word_of_a_test(log):
    v.new("spikes", "C")
    path = next(v.DIR.glob("*.md"))
    assert path.name.startswith(datetime.date.today().isoformat())
    text = path.read_text()
    assert v.range_problems(text) == []
    assert v.range_problems(text + "See [the test](2026-01-01-01-passed.md).") == []
    assert v.range_problems(text + "It was Verified.") == ["the word 'verified' in a range that no test has confirmed"]
    assert v.range_problems(text.replace("## Cases\n", "")) == ["no section 'Cases'"]


def test_every_feature_of_the_table_is_listed_with_its_entry():
    lines = "\n".join(v.feature_lines())
    for f in v.tomllib.loads(v.FEATURES.read_text())["feature"]:
        assert f["name"] in lines
        assert (v.DIR / f["entry"]).is_file()
    assert "- Estimate, fewer than five cases: [Lines closed by floods]" in lines
    assert "- Failed its test: [Damage by floods]" in lines
