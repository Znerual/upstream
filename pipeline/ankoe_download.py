"""Downloads the core data of procurement (BVergG 2018) that ANKÖ publishes on ogd.ankoe.at, listed under CC BY 4.0 on data.gv.at.

WHO MAY RUN THIS: a person, by hand. The robots.txt of the host (read 2026-12-30) excludes AI agents (anthropic-ai, ClaudeBot,
Claude-Web and others) with `Disallow: /`, and lets other clients in with `Crawl-delay: 5`. An AI agent must not run this script.
The same file says `Content-Signal: ai-train=no, search=yes, ai-input=no`: the files that this script stores are meant to be read by
ordinary programs; whether a model may ever be given their text is for the person who runs it to decide.

The script stores the answers and reads nothing out of them except the links of the index. One request at a time, at least 5 seconds
apart (longer if robots.txt asks for it). On HTTP 401, 403 or 429 it stops and does not try again, under no other name. A later run
continues where the last one ended.

Written without having seen any answer of the service. Assumptions:

1. The index is the address `https://ogd.ankoe.at/api/v1/notices` (PROCUREMENT["ankoe"] of economy_download.py) and is one XML
   document in the form of a Kerndaten source: elements `item`, each with a child `url`, perhaps with attributes `id` and `lastmod`
   (the form of the other Kerndaten sources; the ankoe records stored on 2026-12-23 confirm item addresses below
   /api/v1/notices/). No paging is known for this form, so none is followed: no "next" link, no query parameters. If the answer
   has no items, the script stops and keeps the answer for a look.
2. Item addresses lie on ogd.ankoe.at. Addresses with `http:` are fetched with `https:`; other hosts are not fetched.
3. The host answers without redirect. A redirect is not followed and counts as a failure.
4. A notice is text in UTF-8 (bytes that are not are replaced).
5. `lastmod` begins with the year; without it the notice goes into the file of the year "unknown".

Output, in the form of the transport research (docs/research/transport.md, sections 26 and 27), below --out
(default data/logs/transport-works-5 of this working copy, not under version control):

    raw/kdq-ankoe.xml       the index as received
    kd/ankoe-<year>.jsonl   one line per notice: {"id": ..., "xml": ...}

The raw notices name contact persons: they stay out of the repository.

The order of the notices is fixed and pseudo-random (by the hash of the address), so that an unfinished download is a random sample.
At one request per 5 seconds, 43,000 notices (the count of economy-data.md) take about 60 hours.

Usage:
  uv run --no-project python -I pipeline/ankoe_download.py [--out DIR] [--hours H] [--refresh-index]
"""

import argparse
import hashlib
import json
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import urllib.robotparser
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
HOST = "ogd.ankoe.at"
INDEX = f"https://{HOST}/api/v1/notices"
ROBOTS = f"https://{HOST}/robots.txt"
# A generic name: requests to other services carry no name of a project or a person.
USER_AGENT = "generic-data-fetch/0.1"
DELAY = 5.0
REFUSED = (401, 403, 429)
MAX_FAILURES = 5


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


class Client:
    """One request at a time, `delay` seconds after the last answer."""

    def __init__(self, delay: float = DELAY, opener=None, sleep=time.sleep):
        self.delay, self.sleep, self.asked = delay, sleep, False
        self.opener = opener or urllib.request.build_opener(_NoRedirect)

    def get(self, url: str) -> bytes:
        if self.asked:
            self.sleep(self.delay)
        self.asked = True
        try:
            with self.opener.open(urllib.request.Request(url, headers={"User-Agent": USER_AGENT}), timeout=120) as answer:
                return answer.read()
        except urllib.error.HTTPError as e:
            if e.code in REFUSED:
                raise SystemExit(f"stopped: the server answered {e.code} for {url}. Do not work around it.") from None
            raise


def delay_from_robots(text: str) -> float:
    """Seconds between requests; stops when robots.txt no longer lets this client read the index."""
    rules = urllib.robotparser.RobotFileParser()
    rules.parse(text.splitlines())
    if not rules.can_fetch(USER_AGENT, INDEX):
        raise SystemExit("stopped: robots.txt does not allow the index")
    return max(DELAY, float(rules.crawl_delay(USER_AGENT) or 0))


def items(index: bytes) -> list[tuple[str, str, str]]:
    """(id, year, address) of every item of the index, without doubles, in the fixed order."""
    found = {}
    for node in ET.fromstring(index).iter():
        if node.tag.rsplit("}", 1)[-1] != "item":
            continue
        url = next((c.text.strip() for c in node if c.tag.rsplit("}", 1)[-1] == "url" and c.text), "")
        parts = urllib.parse.urlsplit(url)
        if parts.scheme not in ("http", "https") or parts.netloc.lower() != HOST:
            continue
        url = urllib.parse.urlunsplit(("https", HOST, parts.path, parts.query, ""))
        key = node.get("id") or parts.path.rstrip("/").rsplit("/", 1)[-1]
        year = re.match(r"\d{4}", node.get("lastmod", ""))
        found[key] = (key, year[0] if year else "unknown", url)
    return sorted(found.values(), key=lambda i: hashlib.sha256(i[2].encode()).digest())


def stored(folder: pathlib.Path) -> set[str]:
    """Ids of the notices on disk. A last line cut off by a stop of the machine is removed."""
    have = set()
    for path in folder.glob("ankoe-*.jsonl"):
        data = path.read_bytes()
        whole = data[: data.rfind(b"\n") + 1]
        if whole != data:
            path.write_bytes(whole)
        have |= {json.loads(line)["id"] for line in whole.splitlines()}
    return have


def download(out: pathlib.Path, client: Client, hours: float | None = None, refresh: bool = False, clock=time.monotonic) -> int:
    """Fetches the index once and then the missing notices; returns how many failed."""
    index, notices = out / "raw" / "kdq-ankoe.xml", out / "kd"
    index.parent.mkdir(parents=True, exist_ok=True)
    notices.mkdir(parents=True, exist_ok=True)
    if refresh or not index.exists():
        part = index.with_suffix(".part")
        part.write_bytes(client.get(INDEX))
        part.replace(index)
    try:
        listed = items(index.read_bytes())
    except ET.ParseError as e:
        raise SystemExit(f"stopped: {index} is not XML ({e}); look at it, then use --refresh-index") from None
    if not listed:
        raise SystemExit(f"stopped: no items in {index}; the assumption about its form does not hold")
    have = stored(notices)
    todo = [i for i in listed if i[0] not in have]
    print(f"{len(listed)} notices listed, {len(todo)} missing, about {len(todo) * client.delay / 3600:.0f} hours", flush=True)
    end = None if hours is None else clock() + hours * 3600
    failed = in_a_row = 0
    for n, (key, year, url) in enumerate(todo, 1):
        if end is not None and clock() > end:
            break
        try:
            answer = client.get(url)
        except OSError as e:
            failed, in_a_row = failed + 1, in_a_row + 1
            print(f"  {url}: {e}", file=sys.stderr, flush=True)
            if in_a_row >= MAX_FAILURES:
                raise SystemExit(f"stopped after {MAX_FAILURES} failures in a row") from None
            continue
        in_a_row = 0
        with (notices / f"ankoe-{year}.jsonl").open("a", encoding="utf-8") as f:
            f.write(json.dumps({"id": key, "xml": answer.decode("utf-8", "replace")}, ensure_ascii=False) + "\n")
        if n % 100 == 0:
            print(f"  {n} of {len(todo)}, {failed} failed", flush=True)
    return failed


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", type=pathlib.Path, default=ROOT / "data" / "logs" / "transport-works-5")
    parser.add_argument("--hours", type=float, help="stop after this time (default: until complete)")
    parser.add_argument("--refresh-index", action="store_true", help="fetch the index again")
    args = parser.parse_args()
    client = Client()
    client.delay = delay_from_robots(client.get(ROBOTS).decode("utf-8", "replace"))
    failed = download(args.out, client, args.hours, args.refresh_index)
    print(f"done, {failed} failed (a later run tries them again)")


if __name__ == "__main__":
    main()
