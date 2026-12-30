"""Closed roads by cause from the records of closure_records.py: closures, independent events and the spread of their length.

Results: docs/research/closure-cases.md. A closure is a time without passage in both directions on a numbered highway (British Columbia) or
on a European or national road (Norway). Closures of one cause that begin within three days of each other are one event of the weather and
count once, with their median length: the spread is that of the events.

    uv run --project pipeline python -I pipeline/closure_cases.py BC_FOLDER NORWAY_JSON

The last lines are the lengths for regions/common/transport.toml: the days of every event of debris flow (both countries) and of flood
(British Columbia) with a closure of half a day or more, and the hours of the events by snow of any length.
"""

import datetime as dt
import gzip
import json
import re
import statistics
import sys
from pathlib import Path

CAUSES = {
    "debris flow": re.compile(r"mud ?slide|debris (flow|slide|torrent)|land ?slide|\bslide\b", re.IGNORECASE),
    "flood": re.compile(r"flood|wash ?-?out|washed out|high water|water pooling", re.IGNORECASE),
    "snow": re.compile(r"snow|stuck|spun out|stalled", re.IGNORECASE),
}
NOT = re.compile(r"avalanche|snow ?slide|rock ?slide|rock ?fall|planned|scheduled|maintenance|exercise", re.IGNORECASE)
FORMS = ("%m/%d/%Y %H:%M:%S", "%Y-%m-%d %H:%M:%S")
ONE_WAY = re.compile(r"\b(north|south|east|west)bound", re.IGNORECASE)
CLOSED = re.compile(r"^closed\b|\b(?:is|highway|road) closed\b", re.IGNORECASE)
SEASONAL = 60.0  # days: a road closed for longer after a message without an end is a message that nobody closed, or a new route
APART_DAYS = 3
LEAST_DAYS = 0.5  # the length from which the game counts a closure in days
LAST_YEAR = 2025


def when(text: str | None) -> dt.datetime | None:
    for form in FORMS:
        try:
            return dt.datetime.strptime(text or "", form)
        except ValueError:
            pass
    return None


def cause_of(text: str) -> str | None:
    """The cause named first in a text; None for avalanches, rock and planned works."""
    if NOT.search(text):
        return None
    found = [(m.start(), c) for c, form in CAUSES.items() if (m := form.search(text))]
    return min(found)[1] if found else None


def spans_new(messages: list[dict]) -> list[tuple]:
    """Messages since 2019: each has the time from which and until which it held."""
    out = []
    for r in messages:
        text = r.get("description") or ""
        head = text.split(".")[0]
        # Without the names of the places: "Flood Hope Rd" is no flood.
        what = re.split(r"\b(?:between|at|from|near)\b", text.split(".", 1)[-1])[0] + ". " + (r.get("headline") or "")
        rest = " ".join(s for s in text.split(".")[2:] if re.search(r"flood|wash|slide|debris", s, re.IGNORECASE) and len(s) < 60)
        cause = cause_of(what) or cause_of(rest)
        start, end = when(r.get("start_datetime")), when(r.get("end_datetime"))
        if "Road closed" not in text or ONE_WAY.search(head) or cause is None or start is None:
            continue
        out.append((start, end or start, cause, r))
    out.sort(key=lambda v: v[0])
    joined: list[tuple] = []
    for s in out:
        if joined and (s[0] - joined[-1][1]).total_seconds() < 7200:
            joined[-1] = (joined[-1][0], max(joined[-1][1], s[1]), *joined[-1][2:])
        else:
            joined.append(s)
    return joined


def spans_old(messages: list[dict]) -> list[tuple]:
    """Messages before 2019: closed from the first message that says so until the first that says otherwise."""
    timed = sorted(((t, r) for r in messages if (t := when(r.get("localupdatetime") or r.get("updated")))), key=lambda v: v[0])
    out, start, last, first, cause = [], None, None, None, None
    for t, r in timed:
        text = r.get("advisorymessage") or r.get("description") or ""
        named = re.search(r"because of ([^.,]*)", text)
        kind = cause_of(named[1] if named else "") or cause_of(r.get("cause") or r.get("headline") or "")
        opened = re.search(r"re-?opened|now (?:open|clear)|has been cleared|is open", text, re.IGNORECASE)
        # The messages of 2018 have no pattern of the traffic of their own; there the text decides.
        shut = CLOSED.search(text) if "trafficpattern" not in r else (r["trafficpattern"] or "").upper() == "CLOSED"
        closed = shut and not opened and not ONE_WAY.search(text)
        if closed and start is None and kind:
            start, first, cause = t, r, kind
        elif not closed and start is not None:
            out.append((start, t, cause, first))
            start = None
        last = t
    if start is not None:
        out.append((start, last, cause, first))
    return out


def place(r: dict) -> tuple[float, float] | None:
    try:
        return float(r["head_latitude"]), float(r["head_longitude"])
    except (KeyError, TypeError, ValueError):
        return None


def british_columbia(folder: Path) -> list[dict]:
    old: dict[str, list] = {}
    new: dict[str, list] = {}
    for file in sorted(folder.glob("*.jsonl.gz")):
        with gzip.open(file, "rt") as lines:
            for line in lines:
                r = json.loads(line)
                (new if "DBC-" in (r.get("id") or "") else old).setdefault(r.get("id") or "", []).append(r)
    out = []
    for messages, spans in ((old, spans_old), (new, spans_new)):
        for m in messages.values():
            for start, end, cause, r in spans(m):
                road = re.search(r"Highway (\d+[A-Z]?)", r.get("route") or r.get("road_name") or r.get("description") or "")
                days = (end - start).total_seconds() / 86400
                if road and 0.0 < days <= SEASONAL and start.year <= LAST_YEAR:
                    out.append({"start": start, "days": days, "cause": cause, "road": road[1], "from": "British Columbia", "at": place(r)})
    return out


def norway(file: Path) -> list[dict]:
    def at(r: dict, day: str, clock: str) -> dt.datetime | None:
        if not r.get(day):
            return None
        c = int(r.get(clock) or 1200)
        return dt.datetime.fromisoformat(r[day]) + dt.timedelta(hours=c // 100, minutes=c % 100)

    out = []
    for r in json.loads(file.read_text()):
        start = at(r, "Utgår_Stengt fra dato", "Utgår_Stengt fra klokkeslett")
        end = at(r, "Utgår_Åpent fra dato", "Utgår_Åpent fra klokkeslett")
        road = (r["road"] or [""])[0] or ""
        if r.get("Stengning") != "Stengt for all trafikk" or not start or not end or road[:1] not in ("E", "R"):
            continue
        days = (end - start).total_seconds() / 86400
        if 0.0 < days <= SEASONAL:
            out.append({"start": start, "days": days, "cause": "debris flow", "road": road, "from": "Norway"})
    return out


def events(closures: list[dict]) -> list[list[dict]]:
    """Closures of one cause and country that follow each other within APART_DAYS."""
    out: list[list[dict]] = []
    for c in sorted(closures, key=lambda c: (c["from"], c["cause"], c["start"])):
        last = out[-1][-1] if out else None
        same = last and (last["from"], last["cause"]) == (c["from"], c["cause"])
        if same and (c["start"] - last["start"]).total_seconds() <= APART_DAYS * 86400:
            out[-1].append(c)
        else:
            out.append([c])
    return out


def quantile(values: list[float], q: float) -> float:
    v = sorted(values)
    at = q * (len(v) - 1)
    i = int(at)
    return v[i] + (at - i) * (v[min(i + 1, len(v) - 1)] - v[i])


def main() -> None:
    closures = british_columbia(Path(sys.argv[1])) + norway(Path(sys.argv[2]))
    print("| Country | Cause | Closures | of half a day or more | Events of these | 10 % | median | 90 % | longest |")
    print("|---|---|---|---|---|---|---|---|---|")
    for country in ("British Columbia", "Norway"):
        for cause in CAUSES:
            mine = [c for c in closures if (c["from"], c["cause"]) == (country, cause)]
            long = [c for c in mine if c["days"] >= LEAST_DAYS]
            if not long:
                continue
            groups = [statistics.median(c["days"] for c in e) for e in events(long)]
            row = [quantile(groups, q) for q in (0.1, 0.5, 0.9, 1.0)]
            print(f"| {country} | {cause} | {len(mine)} | {len(long)} | {len(groups)} | " + " | ".join(f"{v:.1f}" for v in row) + " |")
            short = [24 * c["days"] for c in mine if c["days"] < LEAST_DAYS]
            print(f"  closures under half a day: {len(short)}, hours 10/50/90 %: " + ", ".join(f"{quantile(short, q):.1f}" for q in (0.1, 0.5, 0.9)), file=sys.stderr)
            by_year = {y: sum(c["start"].year == y for c in long) for y in range(2006, LAST_YEAR + 1)}
            print("  by year", by_year, "longest", sorted(((round(c["days"], 1), c["road"], str(c["start"])[:10]) for c in long), reverse=True)[:8], file=sys.stderr)
    for cause, least, unit in (("debris flow", LEAST_DAYS, 1.0), ("flood", LEAST_DAYS, 1.0), ("snow", 0.0, 24.0)):
        kept = [c for c in closures if c["cause"] == cause and c["days"] >= least]
        lengths = sorted(round(unit * statistics.median(c["days"] for c in e), 1) for e in events(kept))
        print(f"{cause}: {len(lengths)} events, 10 to 90 %: {quantile(lengths, 0.1):.1f} to {quantile(lengths, 0.9):.1f}: {lengths}")


if __name__ == "__main__":
    main()
