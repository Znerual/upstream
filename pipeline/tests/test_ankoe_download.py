"""Tests of ankoe_download.py on a hand-written index; nothing is requested from any server."""

import io
import json
import urllib.error

import ankoe_download as ankoe
import pytest

INDEX = b"""<?xml version="1.0" encoding="UTF-8"?>
<kdq>
  <item id="a" lastmod="2021-03-01T00:00:00Z"><url>http://ogd.ankoe.at/api/v1/notices/a</url></item>
  <item id="b" lastmod="2022-03-01T00:00:00Z"><url>https://ogd.ankoe.at/api/v1/notices/b</url></item>
  <item><url>https://ogd.ankoe.at/api/v1/notices/c</url></item>
  <item id="a" lastmod="2021-03-01T00:00:00Z"><url>http://ogd.ankoe.at/api/v1/notices/a</url></item>
  <item id="x" lastmod="2021-03-01T00:00:00Z"><url>https://elsewhere.example/x</url></item>
</kdq>"""


class Server:
    """Stands for the opener: answers from a table, or with a status."""

    def __init__(self, status=None):
        self.asked, self.status = [], status or {}

    def open(self, request, timeout):
        url = request.full_url
        self.asked.append(url)
        if url in self.status:
            raise urllib.error.HTTPError(url, self.status[url], "", None, None)
        return io.BytesIO(INDEX if url == ankoe.INDEX else f"<n>{url[-1]}</n>".encode())


def client(server, waits):
    return ankoe.Client(opener=server, sleep=waits.append)


def rows(out):
    return {j["id"]: (p.name, j["xml"]) for p in (out / "kd").glob("*.jsonl") for j in map(json.loads, p.read_text().splitlines())}


def test_items_are_single_on_the_host_and_secure():
    found = ankoe.items(INDEX)
    assert sorted(found) == [("a", "2021", "https://ogd.ankoe.at/api/v1/notices/a"),
                             ("b", "2022", "https://ogd.ankoe.at/api/v1/notices/b"),
                             ("c", "unknown", "https://ogd.ankoe.at/api/v1/notices/c")]


def test_all_notices_once_with_a_pause_before_each_request_after_the_first(tmp_path):
    server, waits = Server(), []
    assert ankoe.download(tmp_path, client(server, waits)) == 0
    assert len(server.asked) == 4 and waits == [5.0, 5.0, 5.0]
    assert (tmp_path / "raw" / "kdq-ankoe.xml").read_bytes() == INDEX
    assert rows(tmp_path)["a"] == ("ankoe-2021.jsonl", "<n>a</n>")
    assert set(rows(tmp_path)) == {"a", "b", "c"}


def test_a_later_run_asks_only_for_what_is_missing_and_repairs_a_cut_line(tmp_path):
    ankoe.download(tmp_path, client(Server(), []))
    path = tmp_path / "kd" / "ankoe-2022.jsonl"
    path.write_bytes(path.read_bytes()[:-5])
    server = Server()
    ankoe.download(tmp_path, client(server, []))
    assert server.asked == ["https://ogd.ankoe.at/api/v1/notices/b"]
    assert rows(tmp_path)["b"] == ("ankoe-2022.jsonl", "<n>b</n>")


@pytest.mark.parametrize("status", [403, 429])
def test_a_refusal_ends_the_run_at_once(tmp_path, status):
    server = Server({f"https://ogd.ankoe.at/api/v1/notices/{k}": status for k in "abc"})
    with pytest.raises(SystemExit, match=str(status)):
        ankoe.download(tmp_path, client(server, []))
    assert len(server.asked) == 2  # the index and one notice


def test_a_missing_notice_is_counted_and_the_run_goes_on(tmp_path):
    server = Server({"https://ogd.ankoe.at/api/v1/notices/a": 404})
    assert ankoe.download(tmp_path, client(server, [])) == 1
    assert set(rows(tmp_path)) == {"b", "c"}


def test_an_index_without_items_stops(tmp_path):
    (tmp_path / "raw").mkdir()
    (tmp_path / "raw" / "kdq-ankoe.xml").write_bytes(b"<kdq/>")
    with pytest.raises(SystemExit, match="no items"):
        ankoe.download(tmp_path, client(Server(), []))


def test_robots_rules():
    assert ankoe.delay_from_robots("User-agent: *\nDisallow:\nCrawl-delay: 9") == 9
    assert ankoe.delay_from_robots("User-agent: *\nDisallow:") == 5
    with pytest.raises(SystemExit):
        ankoe.delay_from_robots("User-agent: *\nDisallow: /")
