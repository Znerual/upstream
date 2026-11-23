"""Download SPARTACUS v2 daily 1 km grids (RR, TN, TX) for a bounding box, one file per year.

SPARTACUS (GeoSphere Austria) covers Austria from 1961. Data hub:
https://data.hub.geosphere.at/dataset/spartacus-v2-1d-1km

Usage: uv run --project pipeline python -I pipeline/spartacus_download.py OUT_DIR
       --bbox LAT_MIN,LON_MIN,LAT_MAX,LON_MAX --years 1961-2023
Existing files are skipped, so the script can be rerun after an interruption.
"""

import argparse
import pathlib
import time
import urllib.parse
import urllib.request

API = "https://dataset.api.hub.geosphere.at/v1/grid/historical/spartacus-v2-1d-1km"


def download_year(out_dir: pathlib.Path, bbox: str, year: int) -> None:
    target = out_dir / f"spartacus-{year}.nc"
    if target.exists():
        return
    query = urllib.parse.urlencode(
        {
            "parameters": "RR,TN,TX",
            "start": f"{year}-01-01T00:00",
            "end": f"{year}-12-31T00:00",
            "bbox": bbox,
            "output_format": "netcdf",
        }
    )
    partial = target.with_suffix(".part")
    for attempt in range(4):
        try:
            with urllib.request.urlopen(f"{API}?{query}", timeout=300) as response:
                partial.write_bytes(response.read())
            partial.rename(target)
            print(f"{year}: {target.stat().st_size / 1e6:.1f} MB", flush=True)
            return
        except OSError as error:
            print(f"{year}: attempt {attempt + 1} failed: {error}", flush=True)
            time.sleep(10 * (attempt + 1))
    raise SystemExit(f"{year}: giving up")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out_dir", type=pathlib.Path)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--years", required=True)
    args = parser.parse_args()
    first, last = (int(y) for y in args.years.split("-"))
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for year in range(first, last + 1):
        download_year(args.out_dir, args.bbox, year)


if __name__ == "__main__":
    main()
