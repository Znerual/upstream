"""gkd_download.py converts records downloaded by hand and never asks the server (its robots.txt closes the download to programs)."""

import json
import pathlib
import sys
import zipfile

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gkd_download as gkd

RECORD = """"Messstellen-Name:";"Musterort"
"Gewässer:";"Musterbach"
"Ostwert:";"600000";"Nordwert:";"5400000";"ETRS89 / UTM Zone 32N"
"Datum";"Mittelwert";"Maximum";"Minimum";"Prüfstatus"
"2020-01-01";"1,50";"2,0";"1,0";"Geprueft"
"2020-01-02";"";"";"";"Rohdaten"
"2020-01-03";"2,25";"3,0";"1,0";"Rohdaten"
"""


def run(monkeypatch, out, station="1"):
    monkeypatch.setattr(sys, "argv", ["gkd_download.py", str(out), "--stations", station])
    gkd.main()


def test_a_missing_record_names_the_manual_download(monkeypatch, tmp_path):
    with pytest.raises(SystemExit, match="Download it by hand"):
        run(monkeypatch, tmp_path)
    assert not hasattr(gkd, "urllib")


def test_a_zip_saved_by_hand_is_converted(monkeypatch, tmp_path):
    with zipfile.ZipFile(tmp_path / "1.zip", "w") as zf:
        zf.writestr("1/record.csv", RECORD)
    run(monkeypatch, tmp_path)
    assert (tmp_path / "1.csv").read_text() == "date,q_m3s\n2020-01-01,1.5\n2020-01-03,2.25\n"
    meta = json.loads((tmp_path / "1.json").read_text())
    assert (meta["name"], meta["epsg"], meta["raw_share"]) == ("Musterort", 25832, 0.5)


def test_a_zip_may_not_leave_its_folder(monkeypatch, tmp_path):
    with zipfile.ZipFile(tmp_path / "1.zip", "w") as zf:
        zf.writestr("../../elsewhere.csv", RECORD)
    with pytest.raises(SystemExit, match="unsafe path"):
        run(monkeypatch, tmp_path)
