"""Reads the answers of the ENTSO-E Transparency Platform in data/raw/entsoe/ (pipeline/entsoe_download.py) and lists what they hold.

`inventory` prints for every series and year what the platform holds. Of the years from SEALED on it says only whether there
are data, because the counts of outages and measures of these years are themselves the unseen set of the protocol
(docs/modules/power.md, section 8); `--open-the-seal` prints them after the test.

Usage: uv run --project pipeline python -I pipeline/entsoe_records.py inventory [--open-the-seal]
"""

import argparse
import collections
import datetime
import pathlib
import re
import xml.etree.ElementTree as ET
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw" / "entsoe"
SEALED = datetime.datetime(2022, 1, 1)
STEP = {"PT1M": 1 / 60, "PT15M": 0.25, "PT30M": 0.5, "PT60M": 1.0, "P1D": 24.0}


def tag(e: ET.Element) -> str:
    return e.tag.rsplit("}", 1)[-1]


def child(e: ET.Element, *path: str) -> ET.Element | None:
    for name in path:
        e = next((c for c in e if tag(c) == name), None)
        if e is None:
            return None
    return e


def text(e: ET.Element, *path: str) -> str:
    found = child(e, *path)
    return (found.text or "").strip() if found is not None else ""


def moment(s: str) -> datetime.datetime:
    """UTC, without zone: 2023-01-03T11:54Z or 2023-01-03 with 11:54:00Z."""
    return datetime.datetime.strptime(s[:16], "%Y-%m-%dT%H:%M")


def documents(folder: pathlib.Path, until: datetime.datetime | None = None):
    """The documents of a series, files in the order of time. `until`: files whose window begins later stay closed."""
    for path in sorted(folder.glob("*")):
        if path.suffix not in (".xml", ".zip"):
            continue
        if until and datetime.datetime.strptime(path.name[:12], "%Y%m%d%H%M") >= until:
            continue
        if path.suffix == ".xml":
            yield ET.fromstring(path.read_bytes())
        else:
            with zipfile.ZipFile(path) as z:
                for name in sorted(z.namelist()):
                    yield ET.fromstring(z.read(name))


def points(period: ET.Element) -> list[tuple[datetime.datetime, float, float]]:
    """(start, hours, value) of every step; a missing position repeats the value before (curve type A03)."""
    start, end = moment(text(period, "timeInterval", "start")), moment(text(period, "timeInterval", "end"))
    step = STEP.get(text(period, "resolution"))
    if step is None:
        return []
    given = {}
    for p in period:
        if tag(p) == "Point":
            value = next((c.text for c in p if tag(c) != "position"), None)
            given[int(text(p, "position"))] = float(value or 0.0)
    out, value = [], 0.0
    for k in range(round((end - start).total_seconds() / 3600 / step)):
        value = given.get(k + 1, value)
        out.append((start + datetime.timedelta(hours=k * step), step, value))
    return out


def outages(folder: pathlib.Path, until: datetime.datetime | None = None) -> list[dict]:
    """One row for each outage and series of the latest revision, cancelled and withdrawn ones left out."""
    latest: dict[str, tuple[int, ET.Element]] = {}
    for doc in documents(folder, until):
        key, revision = text(doc, "mRID"), int(text(doc, "revisionNumber") or 0)
        if key not in latest or revision > latest[key][0]:
            latest[key] = (revision, doc)
    rows = []
    for key, (revision, doc) in latest.items():
        if text(doc, "docStatus", "value") in ("A09", "A13"):
            continue
        reasons = [(text(r, "code"), text(r, "text")) for r in doc if tag(r) == "Reason"]
        for ts in doc:
            if tag(ts) != "TimeSeries":
                continue
            get = {tag(c): (c.text or "").strip() for c in ts}
            start = moment(f"{get['start_DateAndOrTime.date']}T{get['start_DateAndOrTime.time']}")
            end = moment(f"{get['end_DateAndOrTime.date']}T{get['end_DateAndOrTime.time']}")
            if until and start >= until:
                continue
            assets = [(text(a, "mRID"), text(a, "asset_PSRType.psrType") or text(a, "pSRType.psrType"), text(a, "location.name"))
                      for a in ts if tag(a) == "Asset_RegisteredResource"]
            unit = "production_RegisteredResource."
            psr = unit + "pSRType."
            rows.append({
                "id": key, "revision": revision, "start": start, "end": end, "forced": get.get("businessType") == "A54",
                "from": get.get("out_Domain.mRID", ""), "to": get.get("in_Domain.mRID", ""), "assets": assets,
                "plant": get.get(unit + "name", ""), "type": get.get(psr + "psrType", ""),
                "unit": get.get(psr + "powerSystemResources.name", ""),
                "nominal": float(get.get(psr + "powerSystemResources.nominalP") or 0.0),
                "available": [x for p in ts if tag(p) in ("Available_Period", "WindPowerFeedin_Period") for x in points(p)],
                "reasons": reasons + [(text(r, "code"), text(r, "text")) for r in ts if tag(r) == "Reason"],
            })
    return rows


def redispatch(folder: pathlib.Path, until: datetime.datetime | None = None) -> list[dict]:
    """One row for each measure: hours, MWh, direction (up, down), kind of resource, assets, reason."""
    rows, seen = [], set()
    for doc in documents(folder, until):
        for ts in doc:
            if tag(ts) != "TimeSeries":
                continue
            values = [x for p in ts if tag(p) == "Period" for x in points(p) if not until or x[0] < until]
            if not values:
                continue
            row = {
                "start": values[0][0], "hours": sum(h for _, h, _ in values), "mwh": sum(v for _, _, v in values), "values": values,
                "direction": {"A01": "up", "A02": "down"}.get(text(ts, "flowDirection.direction"), ""),
                "resource": text(ts, "mktPSRType.psrType"), "from": text(ts, "out_Domain.mRID"), "to": text(ts, "in_Domain.mRID"),
                "assets": [(text(a, "mRID"), text(a, "pSRType.psrType"), text(a, "location.name"))
                           for a in ts if tag(a) == "Asset_RegisteredResource"],
                "reason": [text(r, "code") for r in ts if tag(r) == "Reason"],
            }
            key = (row["start"], row["hours"], row["mwh"], row["direction"], row["resource"], str(row["assets"]), row["from"], row["to"])
            if key not in seen:
                seen.add(key)
                rows.append(row)
    return rows


def table(name: str, by_year: dict[int, str], sealed: dict[int, str]) -> None:
    print(f"\n{name}")
    for y, s in sorted({**by_year, **sealed}.items()):
        print(f"  {y}  {s}")


def held(folder: pathlib.Path) -> dict[int, str]:
    """For the sealed years: does the platform hold anything?"""
    years = collections.defaultdict(set)
    for p in folder.glob("*"):
        match = re.match(r"(\d{4})\d{8}-", p.name)
        if match and p.suffix in (".xml", ".zip", ".none"):
            years[int(match.group(1))].add(p.suffix)
    return {y: "data (sealed)" if s - {".none"} else "none" for y, s in years.items() if y >= SEALED.year}


def inventory(opened: bool) -> None:
    until = None if opened else SEALED
    for folder in sorted(p for p in RAW.glob("*/*") if p.is_dir()):
        name = f"{folder.parent.name}/{folder.name}"
        sealed = {} if opened else held(folder)
        rows: dict[int, str] = {}
        count: dict[int, collections.Counter] = collections.defaultdict(collections.Counter)
        if folder.parent.name in ("lines", "units") and folder.name != "installed":
            for r in outages(folder, until):
                c = count[r["start"].year]
                c["forced" if r["forced"] else "planned"] += 1
                c["named"] += any(n for _, _, n in r["assets"]) or bool(r["unit"] or r["plant"])
            rows = {y: f"{c['forced']} forced, {c['planned']} planned, {c['named']} with a name" for y, c in count.items()}
        elif folder.parent.name in ("redispatch", "countertrade"):
            for r in redispatch(folder, until):
                c = count[r["start"].year]
                c["n"] += 1
                c["hours"] += r["hours"]
                c["mwh"] += r["mwh"]
                c["zero"] += r["mwh"] == 0
                c["real"] += any(n not in ("", "-") and not n.startswith("Virtual") for _, _, n in r["assets"])
            rows = {y: f"{c['n']} measures, {c['hours']:.0f} h, {c['mwh'] / 1000:.1f} GWh, {c['zero']} with 0 MWh, {c['real']} with a real element"
                    for y, c in count.items()}
        elif folder.parent.name == "costs":
            sealed = {}
            for doc in documents(folder):
                year = moment(text(doc, "period.timeInterval", "end")).year
                for ts in doc:
                    if tag(ts) == "TimeSeries":
                        amounts = [float(c.text) for p in ts for q in p if tag(q) == "Point" for c in q if tag(c) != "position"]
                        count[year][text(ts, "businessType")] += sum(amounts)
            rows = {y: ", ".join(f"{k} {v / 1e6:.1f} million EUR" for k, v in sorted(c.items())) for y, c in count.items()}
        else:
            for doc in documents(folder, until):
                for ts in doc:
                    for p in ts:
                        if tag(p) == "Period":
                            for t, h, _ in points(p):
                                count[t.year]["h"] += h
            rows = {y: f"{c['h']:.0f} h" for y, c in count.items()}
        table(name, rows, sealed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["inventory"])
    parser.add_argument("--open-the-seal", action="store_true")
    inventory(parser.parse_args().open_the_seal)
