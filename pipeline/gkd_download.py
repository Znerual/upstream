"""Download daily mean discharge of Bavarian gauges from the Gewaesserkundlicher Dienst Bayern (GKD).

Source: Bayerisches Landesamt fuer Umwelt, www.gkd.bayern.de, data under Creative Commons Attribution 4.0
(CC BY 4.0). The country model uses these gauges for cut points and boundary inflows on German rivers that
eHYD does not cover (docs/modules/country.md). Format conversion only, no values change.

The download centre packs the whole record of a gauge ("Gesamtzeitraum", daily means "tmw") into a zip on
request: the script queues the request, waits until the zip is ready, unpacks it into OUT_DIR/<id>/ and writes

- OUT_DIR/<id>.csv: `date,q_m3s` (every day with a value, raw and checked data alike);
- OUT_DIR/<id>.json: name, river and position (x, y, EPSG) from the file header, first and last day,
  and the share of unchecked raw data ("Rohdaten").

Existing stations are skipped. No account and no e-mail address are needed for the full record.

Usage: uv run --project pipeline python -I pipeline/gkd_download.py OUT_DIR --stations 10039802,14008006
"""

import argparse
import http.cookiejar
import io
import json
import pathlib
import re
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile

BASE = "https://www.gkd.bayern.de/de/downloadcenter"
# The portal rejects requests without browser-like headers; a generic client string is enough.
HEADERS = {
    "User-Agent": "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0",
    "Accept-Language": "de,en;q=0.5",
}
UTM = {"ETRS89 / UTM Zone 32N": 25832, "ETRS89 / UTM Zone 33N": 25833}


def opener() -> urllib.request.OpenerDirector:
    return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))


def request(op, url: str, data: dict | None = None, accept: str = "text/html") -> bytes:
    body = urllib.parse.urlencode(data).encode() if data is not None else None
    req = urllib.request.Request(url, data=body, headers=HEADERS | {"Accept": accept})
    if data is not None:
        req.add_header("X-Requested-With", "XMLHttpRequest")
    for attempt in range(5):
        try:
            with op.open(req, timeout=300) as response:
                return response.read()
        except (urllib.error.URLError, ConnectionError, TimeoutError):
            if attempt == 4:
                raise
            time.sleep(10 * (attempt + 1))
    raise AssertionError("unreachable")


def fetch_zip(station: str) -> bytes:
    op = opener()
    answer = json.loads(request(op, f"{BASE}/enqueue_download", {
        "zr": "gesamt", "beginn": "", "ende": "", "email": "", "geprueft": 0, "wertart": "tmw",
        "t": json.dumps({station: ["fluesse.abfluss"]}), "f": ""}, accept="application/json"))
    if answer.get("result") != "success":
        raise SystemExit(f"{station}: request refused: {answer.get('message')}")
    link = answer["deeplink"]
    for _ in range(120):
        page = request(op, link).decode("utf-8", "replace")
        if "steht zur Verf" in page:
            return request(op, link + "&dl=1", accept="application/zip")
        time.sleep(5)
    raise SystemExit(f"{station}: download not ready after 10 minutes")


def convert(folder: pathlib.Path, station: str, out: pathlib.Path) -> dict:
    """Merges the files of the zip (the long record and the recent months) into one date,q_m3s series."""
    values, meta, raw_days = {}, {}, 0
    for path in sorted(folder.rglob("*.csv")):
        text = path.read_bytes().decode("utf-8-sig", "replace")
        for line in text.splitlines():
            parts = [p.strip().strip('"') for p in line.split(";")]
            if re.fullmatch(r"\d{4}-\d{2}-\d{2}", parts[0]):
                if len(parts) > 1 and parts[1]:
                    values[parts[0]] = float(parts[1].replace(",", "."))
                    raw_days += len(parts) > 4 and parts[4] == "Rohdaten"
            elif parts[0] == "Messstellen-Name:":
                meta["name"] = parts[1]
            elif parts[0] in ("Gewässer:", "Gewässer:"):
                meta["river"] = parts[1]
            elif parts[0] == "Ostwert:" and len(parts) >= 5:
                meta["x"], meta["y"] = float(parts[1]), float(parts[3])
                meta["epsg"] = UTM.get(parts[4])
    if not values:
        raise SystemExit(f"{station}: no daily values in the download")
    days = sorted(values)
    out.write_text("date,q_m3s\n" + "".join(f"{d},{values[d]}\n" for d in days))
    return meta | {"id": station, "first": days[0], "last": days[-1], "days": len(days),
                   "raw_share": round(raw_days / len(days), 4),
                   "source": "Bayerisches Landesamt fuer Umwelt, www.gkd.bayern.de, CC BY 4.0"}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--stations", required=True, help="comma-separated GKD station numbers")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for station in [s.strip() for s in args.stations.split(",") if s.strip()]:
        csv_path, json_path = args.out / f"{station}.csv", args.out / f"{station}.json"
        if csv_path.exists() and json_path.exists():
            continue
        folder = args.out / station
        if not any(folder.rglob("*.csv")):
            data = fetch_zip(station)
            folder.mkdir(parents=True, exist_ok=True)
            with zipfile.ZipFile(io.BytesIO(data)) as zf:
                for member in zf.namelist():
                    target = (folder / member).resolve()
                    if folder.resolve() not in target.parents:
                        raise SystemExit(f"{station}: unsafe path {member} in the zip")
                zf.extractall(folder)
        meta = convert(folder, station, csv_path)
        json_path.write_text(json.dumps(meta, indent=1, ensure_ascii=False))
        print(f"{station} {meta.get('name')} ({meta.get('river')}): {meta['first']} to {meta['last']}, "
              f"{meta['days']} days", flush=True)


if __name__ == "__main__":
    main()
