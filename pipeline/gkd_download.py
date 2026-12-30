"""Convert daily mean discharge of Bavarian gauges, downloaded by hand from the Gewaesserkundlicher Dienst Bayern (GKD).

Source: Bayerisches Landesamt fuer Umwelt, www.gkd.bayern.de, data under Creative Commons Attribution 4.0
(CC BY 4.0). The country model uses these gauges for cut points and boundary inflows on German rivers that
eHYD does not cover (docs/modules/country.md). Format conversion only, no values change.

**This script sends no request.** https://www.gkd.bayern.de/robots.txt (state of April 2026, read 2026-12-28) disallows
/de/downloadcenter/enqueue_download and /de/downloadcenter/download (and the English paths) for every automated client. They are the only way to
the full record of a gauge, so no allowed path is left for a program. Until 2026-12-28 the script used them, with the header of a browser. A person
downloads the records instead (steps in MANUAL below), and the script unpacks and converts what lies in OUT_DIR:

- OUT_DIR/<id>.csv: `date,q_m3s` (every day with a value, raw and checked data alike);
- OUT_DIR/<id>.json: name, river and position (x, y, EPSG) from the file header, first and last day,
  and the share of unchecked raw data ("Rohdaten").

Stations converted before are skipped. A station without a record stops the script with the steps of the manual download.

Usage: uv run --project pipeline python -I pipeline/gkd_download.py OUT_DIR --stations 10039802,14008006
"""

import argparse
import json
import pathlib
import re
import zipfile

UTM = {"ETRS89 / UTM Zone 32N": 25832, "ETRS89 / UTM Zone 33N": 25833}
MANUAL = """{station}: no record of this gauge in {out}, and this script does not fetch it: the robots.txt of
www.gkd.bayern.de closes the download paths to programs. Download it by hand in a browser:
  1. open https://www.gkd.bayern.de/de/downloadcenter and add the gauge {station}, parameter Abfluss;
  2. choose the whole period (Gesamtzeitraum) and daily means (Tagesmittelwerte), and request the file;
  3. save the zip as {out}/{station}.zip and run this step again."""


def unpack(archive: pathlib.Path, folder: pathlib.Path) -> None:
    """Unpacks a zip into a new folder; refuses members that would leave it."""
    with zipfile.ZipFile(archive) as zf:
        for member in zf.namelist():
            if folder.resolve() not in (folder / member).resolve().parents:
                raise SystemExit(f"{archive}: unsafe path {member} in the zip")
        folder.mkdir(parents=True, exist_ok=True)
        zf.extractall(folder)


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
    for station in [s.strip() for s in args.stations.split(",") if s.strip()]:
        csv_path, json_path = args.out / f"{station}.csv", args.out / f"{station}.json"
        if csv_path.exists() and json_path.exists():
            continue
        folder, archive = args.out / station, args.out / f"{station}.zip"
        if not any(folder.rglob("*.csv")):
            if not archive.exists():
                raise SystemExit(MANUAL.format(station=station, out=args.out))
            unpack(archive, folder)
        meta = convert(folder, station, csv_path)
        json_path.write_text(json.dumps(meta, indent=1, ensure_ascii=False))
        print(f"{station} {meta.get('name')} ({meta.get('river')}): {meta['first']} to {meta['last']}, "
              f"{meta['days']} days", flush=True)


if __name__ == "__main__":
    main()
