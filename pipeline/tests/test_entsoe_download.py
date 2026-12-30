"""The token never leaves the request header, and windows, batches and halving cover every hour once."""

import datetime
import http.client
import io
import itertools
import sys
import urllib.error
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import entsoe_download as e

TOKEN = "0a1b2c3d-0000-4444-8888-ABCDEFabcdef"
DAY = datetime.timedelta(days=1)


def test_the_token_is_stripped_from_urls_headers_and_free_text():
    for text in (
        f"https://web-api.tp.entsoe.eu/api?securityToken={TOKEN}&documentType=A63",
        f"https://web-api.tp.entsoe.eu/api?documentType=A63&SECURITYTOKEN={TOKEN}",
        f"securityToken%3D{TOKEN}",
        f'{{"SECURITY_TOKEN": "{TOKEN}"}}',
        f"SECURITY_TOKEN: {TOKEN}",
        f"error near '{TOKEN.lower()}' in the query",
    ):
        assert TOKEN.lower() not in e.clean(text, TOKEN).lower()
    assert e.clean(f"a?securityToken={TOKEN}&b=1") == "a?securityToken=***&b=1"
    assert e.clean("a?documentType=A63", TOKEN) == "a?documentType=A63"


class Opener:
    def __init__(self, answers):
        self.answers, self.requests = answers, []

    def open(self, request, timeout):
        self.requests.append(request)
        answer = self.answers.pop(0)
        if isinstance(answer, Exception):
            raise answer
        return io.BytesIO(answer)


def refusal(code, body=b""):
    return urllib.error.HTTPError(f"https://{e.HOST}/api?securityToken={TOKEN}", code, TOKEN, {}, io.BytesIO(body))


def test_the_token_goes_into_the_header_of_the_official_host_only(monkeypatch):
    monkeypatch.setattr(e.time, "sleep", lambda s: None)
    opener = Opener([b"<x/>"])
    assert e.call({"documentType": "A63"}, TOKEN, opener) == b"<x/>"
    request = opener.requests[0]
    assert request.host == "web-api.tp.entsoe.eu" and request.type == "https"
    assert TOKEN not in request.full_url
    assert TOKEN in request.unredirected_hdrs.values() and TOKEN not in request.headers.values()
    assert e.NoRedirect().redirect_request(None, None, 302, "", {}, "https://elsewhere.example") is None


def test_refusals_stop_without_showing_the_token(monkeypatch, capsys):
    waits = []
    monkeypatch.setattr(e.time, "sleep", waits.append)
    with pytest.raises(e.Refused) as found:
        e.call({"a": "b"}, TOKEN, Opener([refusal(429) for _ in range(9)]))
    assert TOKEN not in str(found.value) + capsys.readouterr().out
    assert found.value.__suppress_context__
    assert waits.count(660) == e.MAX_REFUSALS
    opener = Opener([refusal(401)])
    with pytest.raises(e.Refused):
        e.call({"a": "b"}, TOKEN, opener)
    assert len(opener.requests) == 1


def test_an_answer_cut_off_on_the_way_is_asked_again(monkeypatch):
    monkeypatch.setattr(e.time, "sleep", lambda s: None)
    opener = Opener([http.client.IncompleteRead(b"<x"), ACK % b"An unexpected error occurred: Timeout", b"<x/>"])
    assert e.call({"documentType": "A63"}, TOKEN, opener) == b"<x/>"


def test_a_saved_answer_holds_no_token(tmp_path):
    e.save(tmp_path / "a.xml", f"<text>{TOKEN}</text>".encode(), TOKEN)
    assert (tmp_path / "a.xml").read_bytes() == b"<text>***</text>"


def test_windows_cover_the_time_once():
    until = datetime.datetime(2017, 3, 5)
    years = list(e.windows(2015, until, None))
    assert [a.year for a, _ in years] == [2015, 2016, 2017] and years[-1][1] == until
    days = list(e.windows(2016, until, 1))
    assert len(days) == 366 + 63 and all(x[1] == y[0] for x, y in itertools.pairwise(days))


ACK = b"<Acknowledgement_MarketDocument><Reason><text>%s</text></Reason></Acknowledgement_MarketDocument>"


def test_a_window_that_is_too_long_is_halved_and_a_second_run_sends_nothing(tmp_path):
    a = datetime.datetime(2020, 1, 1)
    asked = []

    def get(params, token):
        asked.append(params)
        start, end = (datetime.datetime.strptime(params[k], "%Y%m%d%H%M") for k in ("periodStart", "periodEnd"))
        return ACK % b"The amount of requested data exceeds allowed limit" if end - start > DAY else b"<data/>"

    assert e.fetch(tmp_path, {}, a, a + 4 * DAY, False, TOKEN, get) == 7
    assert len(list(tmp_path.glob("*.xml"))) == 4
    assert e.fetch(tmp_path, {}, a, a + 4 * DAY, False, TOKEN, get) == 0


def test_batches_go_on_until_nothing_is_left(tmp_path):
    a = datetime.datetime(2020, 1, 1)

    def get(params, token):
        return b"PK.." if int(params["offset"]) < 400 else ACK % b"No matching data found"

    assert e.fetch(tmp_path, {}, a, a + DAY, True, TOKEN, get) == 3
    assert len(list(tmp_path.glob("*.zip"))) == 2 and len(list(tmp_path.glob("*.none"))) == 1
