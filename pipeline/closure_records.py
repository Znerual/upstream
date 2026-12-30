"""Download of open records of closed roads by debris flow, flood and deep snow (docs/research/closure-cases.md).

British Columbia: Historical DriveBC Events, Open Government Licence - British Columbia. The files are read from their
download addresses with the pause of 10 seconds that the robots.txt of the catalogue asks for; its programming interface is
closed to robots and not used. Kept: messages that name a slide, debris, a washout, a flood, snow or a stalled vehicle.
Norway: slides on roads (type 445) of the national road data bank NVDB, NLOD 2.0, earth slides and debris flows with the
time of the closure. Nothing of either is committed or shipped.

    uv run --project pipeline python -I pipeline/closure_records.py bc OUT
    uv run --project pipeline python -I pipeline/closure_records.py norway OUT
"""

import csv
import gzip
import io
import json
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

CATALOGUE = "https://catalogue.data.gov.bc.ca/dataset/cdf6ab31-fa03-479a-b6e0-f9a0c71edf91/resource"
BC = {
    2025: "e402a618-8368-4f2d-a376-88cfddbe0d2a/download/drivebc_events_hist_2025.csv",
    2024: "b1639255-776f-416e-8f13-331110ea1d02/download/drivebc_events_hist_2024.csv",
    2023: "bcb7b1a6-6f46-4911-8889-860acb112fca/download/drivebc_events_hist_2023.csv",
    2022: "1ad14e4d-5d2d-4b8c-8b10-e25e20a40b3f/download/drivebc_events_hist_2022.csv",
    2021: "f5b630b6-e1d3-4368-973a-248c3ca26175/download/drivebc_events_hist_2021.csv",
    2020: "30d8c7df-a100-43fc-9243-d5057380bf44/download/drivebc_events_hist_2020.csv",
    2019: "b8190690-ff9a-467e-93b1-01ae3e139147/download/drivebc_events_hist_2019.csv",
    2018: "7db8b239-fb19-4be8-82b5-f6e541f77acc/download/drivebc_events_hist_2018.csv",
    2017: "59276202-b0b5-490b-be33-497dc1ac8a3f/download/drivebceventshist2017.csv",
    2016: "ae3280c9-6a3d-4663-a025-f04fb69d5e83/download/drivebceventshist2016.csv",
    2015: "2c00f954-92bb-44d7-8253-94bbc7a01ff9/download/drivebceventshist2015.csv",
    2014: "0362540e-2539-4090-a0b6-59ff85714690/download/drivebceventshist2014.csv",
    2013: "c502411c-003a-4881-b808-126e8bdb3f06/download/drivebceventshist2013.csv",
    2012: "b982beff-dfd4-4cf4-92c3-fed65985b30a/download/drivebceventshist2012.csv",
    2011: "ac48e099-ad2d-4a4d-9c9d-901319d71a0c/download/drivebceventshist2011.csv",
    2010: "44ffe010-8d34-4b83-a677-d2078a3d3253/download/drivebceventshist2010.csv",
    2009: "8fd3dadd-72f9-481b-ba8f-269c6cb528df/download/drivebceventshist2009.csv",
    2008: "a3009573-81a6-4ffb-870b-3c56939dd27e/download/drivebceventshist2008.csv",
    2007: "574f7678-9487-48d8-bbde-15ab3a553e86/download/drivebceventshist2007.csv",
    2006: "c4238fe1-7047-4279-acfa-727d03496fc5/download/drivebceventshist2006.csv",
}
PAUSE_S = 10.0
KEPT = re.compile(r"slide|debris|wash ?out|flood|high water|snow|stalled|stuck|spun out", re.IGNORECASE)
NVDB = "https://nvdbapiles.atlas.vegvesen.no/vegobjekter/api/v4/vegobjekter/445"
SLIDES = {4199: "earth", 4202: "debris flow", 13103: "road slid away"}


def bc(out: Path) -> None:
    csv.field_size_limit(10**9)
    for year, path in sorted(BC.items()):
        file = out / f"{year}.jsonl.gz"
        if file.exists():
            continue
        part = file.with_suffix(".part")
        ask = urllib.request.Request(f"{CATALOGUE}/{path}", headers={"User-Agent": "closure-study"})
        n = kept = 0
        with urllib.request.urlopen(ask, timeout=600) as answer, gzip.open(part, "wt") as to:
            for row in csv.DictReader(io.TextIOWrapper(answer, "utf-8-sig", errors="replace")):
                n += 1
                row = {(k or "").lower(): v for k, v in row.items()}
                text = " ".join(str(row.get(k) or "") for k in ("cause", "headline", "event_subtype", "description", "advisorymessage"))
                if KEPT.search(text):
                    kept += 1
                    to.write(json.dumps(row) + "\n")
        part.rename(file)
        print(year, n, kept, flush=True)
        time.sleep(PAUSE_S)


def norway(out: Path) -> None:
    rows = []
    for kind, name in SLIDES.items():
        query = {"egenskap": f"egenskap(2326)={kind}", "inkluder": "egenskaper,lokasjon", "antall": 200}
        url = f"{NVDB}?{urllib.parse.urlencode(query)}"
        while True:
            ask = urllib.request.Request(url, headers={"X-Client": "closure-study", "Accept": "application/json"})
            with urllib.request.urlopen(ask, timeout=60) as answer:
                d = json.load(answer)
            if not d["objekter"]:
                break
            for x in d["objekter"]:
                roads = (x.get("lokasjon") or {}).get("vegsystemreferanser", [])
                r = {"id": x["id"], "kind": name, "road": [v.get("kortform") for v in roads][:1]}
                r |= {e["navn"]: e["verdi"] for e in x.get("egenskaper", []) if "verdi" in e and "Geometri" not in e["navn"]}
                rows.append(r)
            url = d["metadata"]["neste"]["href"]
            time.sleep(0.3)
        print(name, len(rows), flush=True)
    (out / "slides.json").write_text(json.dumps(rows))


if __name__ == "__main__":
    folder = Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    {"bc": bc, "norway": norway}[sys.argv[1]](folder)
