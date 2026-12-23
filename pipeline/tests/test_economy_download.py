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
