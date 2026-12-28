"""The formats in which the release of ParlGov may arrive (politics_panel.view)."""

import pathlib
import sqlite3
import sys

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

from politics_panel import text, view

WANTED = [{"country_name_short": "AAA", "vote_share": "12.5", "cabinet_party": "1", "seats": ""}]


def test_views_in_every_format(tmp_path: pathlib.Path) -> None:
    for name, sep in (("csv", ","), ("tab", "\t")):
        folder = tmp_path / name
        folder.mkdir()
        lines = [sep.join(WANTED[0]), sep.join(WANTED[0].values())]
        (folder / f"view_election.{name}").write_text("\n".join(lines) + "\n")
        assert view(folder, "election") == WANTED
    folder = tmp_path / "db"
    folder.mkdir()
    with sqlite3.connect(folder / "parlgov.db") as db:
        db.execute("CREATE TABLE view_election (country_name_short, vote_share REAL, cabinet_party INT, seats REAL)")
        db.execute("INSERT INTO view_election VALUES ('AAA', 12.5, 1, NULL)")
    assert view(folder, "election") == WANTED
    with pytest.raises(SystemExit):
        view(tmp_path / "csv", "cabinet")


def test_cells_read_as_in_the_copy() -> None:
    assert [text(v) for v in (None, "NA", 3.0, 3.25, True, "2024-01-02 00:00:00")] == ["", "", "3", "3.25", "1", "2024-01-02"]


def test_the_collected_elections_keep_the_rules_of_the_protocol() -> None:
    """Section 15.5 of docs/modules/politics-voters.md: known parties, one entry each, a source with a licence for every election."""
    folder = pathlib.Path(__file__).resolve().parents[1] / "politics_test"
    lists, parties, sources = view(folder, "election"), view(folder, "party"), view(folder, "sources")
    new = {r["party_id"] for r in parties}
    licensed = {(r["country"], r["date"]) for r in sources if r["used"] == "1"}
    assert all(r["licence"] not in ("", "NONE STATED") for r in sources if r["used"] == "1")
    elections: dict = {}
    for r in lists:
        elections.setdefault((r["country_name_short"], r["election_date"]), []).append(r)
        assert abs(100 * float(r["votes"]) / float(r["valid_votes"]) - float(r["vote_share"])) < 1e-3
        assert r["party_id"].isdigit() or r["party_id"] in new
    assert set(elections) == licensed
    for rows in elections.values():
        assert len({r["party_id"] for r in rows}) == len(rows)
        assert 80 <= sum(float(r["vote_share"]) for r in rows) <= 100.001
