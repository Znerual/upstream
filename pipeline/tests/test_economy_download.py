"""Pure functions of economy_download.py: Eurostat queries and the selection of the ESEF reports."""

import importlib.util
import pathlib

SPEC = importlib.util.spec_from_file_location(
    "economy_download", pathlib.Path(__file__).resolve().parent.parent / "economy_download.py"
)
ed = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ed)


def test_estat_url_joins_the_filters():
    url = ed.estat_url("bd_size", {"geo": "AT", "TIME_PERIOD": "2022"})
    assert url.endswith("/ESTAT/bd_size/1.0?c[geo]=AT&c[TIME_PERIOD]=2022&format=csvdata&formatVersion=1.0")
    assert ed.estat_url("irt_st_q", {}).endswith("/irt_st_q/1.0?format=csvdata&formatVersion=1.0")


def test_estat_ticket_only_for_xml_answers():
    assert ed.estat_ticket(b"DATAFLOW,LAST UPDATE\n") is None
    assert ed.estat_ticket(b"<?xml version='1.0'?><queued><id>150b-7d</id></queued>") == "150b-7d"


def test_rejected_codes_leave_the_filter():
    fault = "The following values for dimension are not allowed: GEO=AT111, GEO=AT112.</faultstring>"
    assert ed.without_unknown({"geo": "AT,AT111,AT112", "sex": "T"}, fault) == {"geo": "AT", "sex": "T"}
    assert ed.without_unknown({"geo": "AT"}, "Server error") == {"geo": "AT"}


def test_latest_report_per_firm_austrian_first():
    def filing(firm: str, end: str, country: str, url: str | None = "/x.json") -> dict:
        return {"attributes": {"fxo_id": f"{firm}-{end}-ESEF", "period_end": end, "country": country, "json_url": url}}

    index = [
        filing("A", "2022-12-31", "DE"),
        filing("A", "2023-12-31", "DE"),
        filing("A", "2024-12-31", "DE", None),
        filing("B", "2021-12-31", "AT"),
    ]
    got = ed.latest_filings(index)
    assert [(a["fxo_id"][0], a["period_end"]) for a in got] == [("B", "2021-12-31"), ("A", "2023-12-31")]


def test_esef_facts_keep_group_totals_only():
    def fact(value: str, **extra: str) -> dict:
        return {"value": value, "dimensions": {"concept": "ifrs-full:Revenue", "period": "p", "unit": "u", **extra}}

    report = {"facts": {"a": fact("10"), "b": fact("4", **{"ifrs-full:SegmentsAxis": "x"}), "c": fact("10")}}
    assert ed.esef_facts(report) == [["ifrs-full:Revenue", "u", "p", "10"]]


NOTICE = b"""<KD xmlns="http://www.brz.gv.at/eproc/kd/v1_7_4"><ADDRESS_CONTRACTING_BODY><OFFICIALNAME>Buyer</OFFICIALNAME>
<NATIONALID>FN 191155k</NATIONALID></ADDRESS_CONTRACTING_BODY><CPV_MAIN><CPV_CODE CODE="72000000" /></CPV_MAIN>
<AWARDED_CONTRACT><DATE_CONCLUSION_CONTRACT>2024-02-19</DATE_CONCLUSION_CONTRACT>
<CONTRACTOR><ADDRESS_CONTRACTOR><OFFICIALNAME>Firm</OFFICIALNAME><NATIONALID>162454d</NATIONALID></ADDRESS_CONTRACTOR>
</CONTRACTOR><CONTRACTOR><ADDRESS_CONTRACTOR><OFFICIALNAME>A person</OFFICIALNAME></ADDRESS_CONTRACTOR></CONTRACTOR>
<VAL_TOTAL CURRENCY="EUR">54300</VAL_TOTAL></AWARDED_CONTRACT></KD>"""


def test_awards_leave_out_possible_persons():
    row = ["u", "2024-02-19", "Buyer", "191155k", "Firm", "162454d", "54300", "EUR", "72000000"]
    assert ed.awards("u", NOTICE) == [row]
    company = ed.awards("u", NOTICE.replace(b"A person", b"Bau Ges.m.b.H."))
    assert [r[4:6] for r in company] == [["Firm", "162454d"], ["Bau Ges.m.b.H.", ""]]


def test_register_number():
    assert ed.register_number("FN 012345 a") == "12345a"
    assert ed.register_number("ATU12345678") == ""


def test_notice_urls_and_large_filers():
    assert ed.notice_urls('<item id="1"><url>https://a/b?x=1&amp;y=2</url></item>') == ["https://a/b?x=1&y=2"]
    frames = [{"data": [{"cik": 2, "val": 5}, {"cik": 1, "val": 20}]}, {"data": [{"cik": 2, "val": 30}]}]
    assert ed.large_filers(frames, 10) == [1, 2]


def test_firmenbuch_messages_and_answers():
    body = ed.soap("SucheUrkunde", "FNR", "629a")
    assert b'xmlns:r="ns://firmenbuch.justiz.gv.at/Abfrage/SucheUrkundeRequest"' in body
    assert b"<r:SUCHEURKUNDEREQUEST><r:FNR>629a</r:FNR></r:SUCHEURKUNDEREQUEST>" in body
    entry = (
        "<n:ERGEBNIS><n:KEY>{0}</n:KEY><n:DOKUMENTART><n:CODE>{1}</n:CODE></n:DOKUMENTART>"
        "<n:DATEIENDUNG>{2}</n:DATEIENDUNG><n:STICHTAG>{3}</n:STICHTAG></n:ERGEBNIS>"
    )
    rows = [("a", 48, "xml", "2023-12-31"), ("b", 48, "xml", "2024-12-31"), ("c", 48, "pdf", "2025-12-31"), ("d", 7, "xml", "2026-01-01")]
    answer = '<r xmlns:n="ns://x">' + "".join(entry.format(*r) for r in rows) + "</r>"
    assert ed.newest_accounts(answer.encode()) == "b"
    assert ed.newest_accounts(b"<r/>") is None


def test_firmenbuch_figures_name_no_person():
    document = b"""<J><FNR>629a</FNR><BILANZ><AKTIVA>1200.50</AKTIVA><VERLUST>-3</VERLUST><TEXT>gut</TEXT></BILANZ>
      <UNTERZEICHNER><NAME>Erika Muster</NAME><NR>17</NR></UNTERZEICHNER><GEBURTSDATUM>1970</GEBURTSDATUM></J>"""
    assert ed.figures(document) == [("/J/BILANZ/AKTIVA", "1200.50"), ("/J/BILANZ/VERLUST", "-3")]


def test_firmenbuch_is_skipped_without_a_key(monkeypatch, capsys, tmp_path):
    monkeypatch.delenv(ed.FIRMENBUCH_KEY, raising=False)
    monkeypatch.setattr(ed, "RAW", tmp_path)
    monkeypatch.setattr("sys.argv", ["x", "--folders", "economy-firmenbuch"])
    ed.main()
    assert "skipped" in capsys.readouterr().out
    assert not list(tmp_path.iterdir())
