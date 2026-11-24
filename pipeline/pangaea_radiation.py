"""Incoming and reflected shortwave radiation of a weather station from PANGAEA (download and format conversion).

Downloads the tab-delimited text of one or more PANGAEA datasets of one station, keeps the columns
`SWD` (incoming) and `SWU` (reflected shortwave, W m-2) with their time stamps and writes
`OUT.csv` (`datetime,swd_w_m2,swu_w_m2`, UTC as in the files) and `OUT.json` (station name, latitude,
longitude, elevation, licence, DOIs and the cell of the terrain grid that holds the station). The daily
albedo is computed in Rust (`upstream-cli glacier albedo --station`), not here.

Licence: read from each dataset's header (`License:` line) and stored in the JSON; the datasets used
for the Oetztaler Ache are CC BY 3.0 (docs/verification.md). Raw files are cached in
`data/raw/satellite-albedo/stations/`.

Usage: uv run --project pipeline python -I pipeline/pangaea_radiation.py OUT --grid CATCHMENT/grid/dem
    --doi 10.1594/PANGAEA.829516,10.1594/PANGAEA.829517 --name vernagtbach
"""

import argparse
import csv
import json
import pathlib
import urllib.request

from pyproj import Transformer

ROOT = pathlib.Path(__file__).resolve().parent.parent
CACHE = ROOT / "data/raw/satellite-albedo/stations"


def fetch(doi: str) -> str:
    path = CACHE / (doi.replace("/", "_") + ".tab")
    if not path.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        url = f"https://doi.pangaea.de/{doi}?format=textfile"
        print(f"downloading {url}")
        path.write_bytes(urllib.request.urlopen(url, timeout=300).read())
    return path.read_text(encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path, help="output path without suffix")
    parser.add_argument("--grid", type=pathlib.Path, required=True, help="terrain grid prefix (grid/dem)")
    parser.add_argument("--doi", required=True, help="comma-separated DOIs of one station")
    parser.add_argument("--name", required=True)
    args = parser.parse_args()

    rows, meta = [], {"name": args.name, "dois": [], "licences": []}
    for doi in args.doi.split(","):
        text = fetch(doi.strip())
        head, _, body = text.partition("*/\n")
        for line in head.splitlines():
            if line.startswith("License:"):
                meta["licences"].append(line.split("\t", 1)[1].strip())
            if line.startswith("Event(s):") and "LATITUDE" in line:
                fields = dict(part.strip().split(": ", 1) for part in line.split(" * ") if ": " in part)
                meta["latitude"] = float(fields["LATITUDE"])
                meta["longitude"] = float(fields["LONGITUDE"])
                meta["elevation_m"] = float(fields.get("ELEVATION", "nan").split()[0])
        lines = body.splitlines()
        header = lines[0].split("\t")
        i_swd = next(i for i, h in enumerate(header) if h.startswith("SWD ["))
        i_swu = next(i for i, h in enumerate(header) if h.startswith("SWU ["))
        for line in lines[1:]:
            f = line.split("\t")
            if len(f) > max(i_swd, i_swu) and f[i_swd] and f[i_swu]:
                rows.append((f[0], f[i_swd], f[i_swu]))
        meta["dois"].append(doi.strip())
    grid = json.loads(args.grid.with_suffix(".json").read_text())
    x, y = Transformer.from_crs("EPSG:4326", grid["crs"], always_xy=True).transform(meta["longitude"], meta["latitude"])
    t = grid["transform"]
    meta["row"], meta["col"] = int((y - t[3]) / t[5]), int((x - t[0]) / t[1])
    meta["licences"] = sorted(set(meta["licences"]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out.with_suffix(".csv"), "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["datetime", "swd_w_m2", "swu_w_m2"])
        writer.writerows(sorted(rows))
    args.out.with_suffix(".json").write_text(json.dumps(meta, indent=1))
    print(f"{args.out}.csv: {len(rows)} records, {meta['licences']}, cell {meta['row']},{meta['col']}")


if __name__ == "__main__":
    main()
