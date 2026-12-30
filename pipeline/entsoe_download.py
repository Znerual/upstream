"""Downloads records of the ENTSO-E Transparency Platform for Austria and its borders into data/raw/entsoe/.

Interface: "Transparency Platform Restful API" (Postman collection of ENTSO-E, documenter.getpostman.com/view/7009892/2s93JtP3F6,
read 2026-12-30). Host web-api.tp.entsoe.eu, one path (/api). A request covers at most one year (generation by unit: one day);
an answer holds at most 100 time series (redispatch) or 200 documents (outages, read on with `offset`). The platform allows
400 requests a minute; this script sends at most one a second and one at a time.

The token is personal. It is read from the environment variable UPSTREAM_ENTSOE_TOKEN or from ~/.config/upstream/entsoe-token,
goes only to HOST, in the header SECURITY_TOKEN and never in a URL, redirects are refused, and every logged text and every
saved answer passes through `clean`, which removes it.

Terms (docs/research/power-grid-data.md): the platform is named as the source. Only the items on its list of data for free
re-use are CC BY 4.0 (10.1.A/B, 11.1, 12.1.F/G, 13.1.A/B/C); generation and outages of plants (14 to 16) are not on it and
serve a check only: no value derived from them is shipped.

Every answer is one file, named by its window; an empty answer leaves a file `.none`. Existing files are kept, so the script
resumes. It stops on refused access and after MAX_REFUSALS refusals in a row.

Usage: uv run --project pipeline python -I pipeline/entsoe_download.py [--items redispatch,lines] [--series REGEX] [--day 15]
       [--from 2015] [--dry-run]
"""

import argparse
import datetime
import http.client
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw" / "entsoe"
HOST = "web-api.tp.entsoe.eu"
TOKEN_FILE = pathlib.Path.home() / ".config" / "upstream" / "entsoe-token"
TOKEN_ENV = "UPSTREAM_ENTSOE_TOKEN"
USER_AGENT = "generic-data-fetch/0.1"
PAUSE_S = 1.0
MAX_REFUSALS = 5
FIRST_YEAR = 2015
UNTIL = datetime.datetime(2026, 12, 1)

AT = "10YAT-APG------L"
NEIGHBOURS = {
    "de-lu": "10Y1001A1001A82H",
    "de-at-lu": "10Y1001A1001A63L",
    "de": "10Y1001A1001A83F",
    "tennet": "10YDE-EON------1",
    "transnet": "10YDE-ENBW-----N",
    "amprion": "10YDE-RWENET---I",
    "ch": "10YCH-SWISSGRIDZ",
    "it": "10YIT-GRTN-----B",
    "it-north": "10Y1001A1001A73I",
    "si": "10YSI-ELES-----O",
    "hu": "10YHU-MAVIR----U",
    "cz": "10YCZ-CEPS-----N",
}

# The platform keys an item by control area or by bidding zone, and the common German-Austrian zone ended in September 2018.
AREAS = ["tennet", "transnet", "de-lu", "ch", "it", "si", "hu", "cz"]
ZONES = ["de-lu", "de-at-lu", "tennet", "ch", "it", "it-north", "si", "hu", "cz"]


class Refused(Exception):
    """The platform refused the request; the text holds no token."""


def read_token() -> str:
    token = os.environ.get(TOKEN_ENV, "").strip()
    if not token and TOKEN_FILE.exists():
        token = TOKEN_FILE.read_text().strip()
    if not token:
        raise SystemExit(f"no token: set {TOKEN_ENV} or write it to {TOKEN_FILE}")
    return token


def clean(text: str, token: str = "") -> str:
    """The text without the token: any securityToken parameter or SECURITY_TOKEN header, and the token itself in any spelling."""
    text = re.sub(r"(?i)(security_?token)(\"?\s*(?:=|:|%3D)\s*\"?)[^&\s\"'<>)]+", r"\1\2***", text)
    if token:
        for form in {token, urllib.parse.quote(token, safe=""), urllib.parse.quote_plus(token)}:
            text = re.sub(re.escape(form), "***", text, flags=re.IGNORECASE)
    return text


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def address(params: dict[str, str]) -> str:
    return f"https://{HOST}/api?{urllib.parse.urlencode(params)}"


def call(params: dict[str, str], token: str, opener=None) -> bytes:
    """One answer. HTTP 400 with an acknowledgement is an answer too. Waits on 429 and 503 and gives up after MAX_REFUSALS."""
    url = address(params)
    if urllib.parse.urlsplit(url).hostname != HOST:
        raise Refused("wrong host")
    opener = opener or urllib.request.build_opener(NoRedirect)
    last = ""
    for attempt in range(MAX_REFUSALS):
        request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        request.add_unredirected_header("SECURITY_TOKEN", token)
        time.sleep(PAUSE_S)
        try:
            with opener.open(request, timeout=300) as answer:
                body = answer.read()
            if "unexpected error" not in (acknowledgement(body) or ""):
                return body
            last, wait = "error inside the platform", 30 * (attempt + 1)  # its own timeout, sent as an acknowledgement
        except urllib.error.HTTPError as e:
            body = e.read()
            if e.code == 400 and "unexpected error" not in (acknowledgement(body) or "unexpected error"):
                return body
            last = f"HTTP {e.code}"
            if e.code in (401, 403):
                raise Refused(f"{last} for {clean(url, token)}") from None
            wait = 660 if e.code == 429 else 30 * (attempt + 1)
        except (OSError, http.client.HTTPException) as e:  # the second: an answer cut off on the way
            last = clean(f"{type(e).__name__}: {e}", token)
            wait = 30 * (attempt + 1)
        print(f"  {last}, waiting {wait} s", flush=True)
        time.sleep(wait)
    raise Refused(f"{last} after {MAX_REFUSALS} attempts for {clean(url, token)}") from None


def acknowledgement(body: bytes) -> str | None:
    """The reason of an answer without data, or None."""
    if b"Acknowledgement_MarketDocument" not in body[:2000]:
        return None
    found = re.search(rb"<text>(.*?)</text>", body, re.DOTALL)
    return found.group(1).decode("utf-8", "replace") if found else "no reason given"


def stamp(t: datetime.datetime) -> str:
    return t.strftime("%Y%m%d%H%M")


def windows(first_year: int, until: datetime.datetime, days: int | None):
    """Calendar years in UTC, or pieces of `days` days, up to `until`."""
    t = datetime.datetime(first_year, 1, 1)
    while t < until:
        end = datetime.datetime(t.year + 1, 1, 1) if days is None else t + datetime.timedelta(days=days)
        yield t, min(end, until)
        t = min(end, until)


def jobs(items: list[str]) -> list[tuple[str, dict[str, str], int | None, bool]]:
    """(folder, parameters, days of a window or None for a year, answer in batches)."""
    out: list[tuple[str, dict[str, str], int | None, bool]] = []
    areas, zones = ({n: {"out_Domain": o, "in_Domain": i} for k in keys for n, o, i in
                     ((f"at-{k}", AT, NEIGHBOURS[k]), (f"{k}-at", NEIGHBOURS[k], AT))} for keys in (AREAS, ZONES))
    inside = {"out_Domain": AT, "in_Domain": AT}
    if "redispatch" in items:
        out.append(("redispatch/at-at", {"documentType": "A63", "businessType": "A85", **inside}, None, False))
        out += [(f"redispatch/{n}", {"documentType": "A63", "businessType": "A46", **e}, None, False) for n, e in areas.items()]
    if "countertrade" in items:
        out += [(f"countertrade/{n}", {"documentType": "A91", **e}, None, False) for n, e in areas.items()]
    if "costs" in items:
        out.append(("costs/at-at", {"documentType": "A92", **inside}, None, False))
    if "lines" in items:
        out += [(f"lines/{n}", {"documentType": "A78", "Out_Domain": e["out_Domain"], "In_Domain": e["in_Domain"]}, None, True)
                for n, e in zones.items()]
        out.append(("lines/area", {"documentType": "A78", "ControlArea_Domain": AT}, None, True))
    if "flows" in items:
        out += [(f"flows/{n}", {"documentType": "A11", **e}, None, False) for n, e in zones.items()]
    if "schedules" in items:
        out += [(f"schedules/{n}", {"documentType": "A09", "contract_MarketAgreement.Type": "A05", **e}, None, False)
                for n, e in zones.items()]
    if "capacities" in items:
        out += [(f"capacities-{k}/{n}", {"documentType": "A61", "contract_MarketAgreement.Type": c, **e}, None, False)
                for k, c in (("day", "A01"), ("year", "A04")) for n, e in zones.items()]
    if "units" in items:
        out.append(("units/generation", {"documentType": "A80", "BiddingZone_Domain": AT}, None, True))
        out.append(("units/production", {"documentType": "A77", "BiddingZone_Domain": AT}, None, True))
        out.append(("units/installed", {"documentType": "A71", "processType": "A33", "in_Domain": AT}, None, False))
    if "generation" in items:
        out.append(("generation/unit", {"documentType": "A73", "processType": "A16", "in_Domain": AT}, 1, False))
    return out


ITEMS = ["costs", "redispatch", "lines", "units", "capacities", "countertrade", "flows", "schedules", "generation"]


def save(path: pathlib.Path, body: bytes, token: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if token.encode() in body:
        body = body.replace(token.encode(), b"***")
    part = path.with_name(path.name + ".part")
    part.write_bytes(body)
    part.rename(path)


def fetch(folder: pathlib.Path, params: dict[str, str], a: datetime.datetime, b: datetime.datetime, batches: bool, token: str,
          get=call) -> int:
    """Saves the window a to b, halved where the answer would be too long. Returns the requests sent."""
    sent, offset = 0, 0
    while True:
        name = f"{stamp(a)}-{stamp(b)}" + (f"-o{offset:05d}" if batches else "")
        if (folder / f"{name}.none").exists():
            return sent
        if (folder / f"{name}.split").exists():
            break
        have = [folder / f"{name}{e}" for e in (".xml", ".zip") if (folder / f"{name}{e}").exists()]
        if not have:
            ask = {**params, "periodStart": stamp(a), "periodEnd": stamp(b)}
            if batches:
                ask["offset"] = str(offset)
            body = get(ask, token)
            sent += 1
            reason = acknowledgement(body)
            if reason is not None:
                reason = clean(reason, token)
                if "No matching data" in reason:
                    save(folder / f"{name}.none", reason.encode(), token)
                    return sent
                if re.search(r"exceed|maximum|too many|allowed", reason, re.IGNORECASE) and b - a > datetime.timedelta(hours=2):
                    save(folder / f"{name}.split", reason.encode(), token)
                    break
                raise Refused(f"{folder.name} {name}: {reason[:300]}")
            save(folder / f"{name}{'.zip' if body[:2] == b'PK' else '.xml'}", body, token)
        if not batches:
            return sent
        offset += 200
    middle = a + datetime.timedelta(hours=int((b - a).total_seconds() // 7200))
    sent += fetch(folder, params, a, middle, batches, token, get)
    return sent + fetch(folder, params, middle, b, batches, token, get)


SOURCE = """entsoe: fetched by pipeline/entsoe_download.py from the ENTSO-E Transparency Platform (https://transparency.entsoe.eu/)
Licence: CC BY 4.0 for the items on the platform's list of data available for free re-use (lines, capacities, flows,
schedules, redispatch, countertrade, costs). units/ and generation/ are not on that list: check only, nothing derived ships.
Source line: "Source: ENTSO-E Transparency Platform (transparency.entsoe.eu), CC BY 4.0; modified"
"""


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--items", default=",".join(ITEMS))
    parser.add_argument("--from", dest="first", type=int, default=FIRST_YEAR)
    parser.add_argument("--series", default="", help="only series whose folder matches this regular expression")
    parser.add_argument("--day", type=int, help="generation by unit: only this day of every month (a sample)")
    parser.add_argument("--dry-run", action="store_true", help="print the first request of every series, send nothing")
    args = parser.parse_args()
    items = args.items.split(",")
    if set(items) - set(ITEMS):
        raise SystemExit(f"unknown items: {sorted(set(items) - set(ITEMS))}")
    token = "" if args.dry_run else read_token()
    RAW.mkdir(parents=True, exist_ok=True)
    (RAW / "SOURCE.txt").write_text(SOURCE)
    refused = 0
    for folder, params, days, batches in jobs(items):
        if not re.search(args.series, folder):
            continue
        if args.dry_run:
            print(folder, clean(address(params)))
            continue
        sent = 0
        for a, b in windows(args.first, UNTIL, days):
            if days == 1 and args.day and a.day != args.day:
                continue
            try:
                sent += fetch(RAW / folder, params, a, b, batches, token)
                refused = 0
            except Refused as e:
                refused += 1
                print(f"  refused: {clean(str(e), token)}", flush=True)
                if refused >= MAX_REFUSALS or "HTTP 401" in str(e) or "HTTP 403" in str(e):
                    sys.exit("stopped: the platform refuses")
        files = [p for p in (RAW / folder).glob("*") if p.suffix in (".xml", ".zip")]
        print(f"{folder}: {sent} requests, {len(files)} files, {sum(p.stat().st_size for p in files) / 1e6:.1f} MB", flush=True)


if __name__ == "__main__":
    main()
