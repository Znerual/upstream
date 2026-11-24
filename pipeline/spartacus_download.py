"""Download SPARTACUS v2 daily 1 km grids (RR, TN, TX) for a bounding box, one file per year.

SPARTACUS (GeoSphere Austria) covers Austria from 1961. Data hub:
https://data.hub.geosphere.at/dataset/spartacus-v2-1d-1km

Usage: uv run --project pipeline python -I pipeline/spartacus_download.py OUT_DIR
       --bbox LAT_MIN,LON_MIN,LAT_MAX,LON_MAX --years 1961-2023 [--margin-deg M]
       or: ... spartacus_download.py OUT_DIR --full --years 1961-2023
Existing files are skipped, so the script can be rerun after an interruption.

`--full` downloads the national yearly files of the data hub's file listing instead of a box (one
NetCDF per variable and year, the whole SPARTACUS grid, about 85 MB per year for RR, TN and TX). The
dataset API refuses requests above 10 million values, so a country-wide grid (about 191,000 cells)
would need some 1,400 box requests; the files are the same data. They land in OUT_DIR/<VAR>/.

`--national DIR` cuts the box out of the national yearly files of `--full` in DIR instead of asking the
dataset API (which answers many box requests with HTTP 429). The cut is the smallest rectangle of the grid
that holds every cell whose centre (`lat`, `lon` of the files) lies in the box. That is the API's window for the
Ybbs box (checked cell for cell), but not always (the API returned one more row and column for a Weinviertel box),
so when the folder already holds files, the cut takes their exact `x` and `y` and the years fit together.

`--margin-deg` widens the box by M degrees on every side before the request. The catchment box
touches the catchment boundary, so without a margin the 1 km cells whose centres lie just outside
it are cut off and the border units of a fine unit set lose cells (or all of them). The requested
window is recorded in OUT_DIR/request.json; a folder downloaded with another window is refused,
because its years would not fit together (use a new folder).
"""

import argparse
import json
import pathlib
import time
import urllib.parse
import urllib.request

API = "https://dataset.api.hub.geosphere.at/v1/grid/historical/spartacus-v2-1d-1km"
FILES = "https://public.hub.geosphere.at/datahub/resources/spartacus-v2-1d-1km/filelisting/{var}/SPARTACUS2-DAILY_{var}_{year}.nc"


def download_full_year(out_dir: pathlib.Path, year: int) -> None:
    """Downloads the national files of one year (RR, TN, TX) from the data hub's file listing."""
    for var in ("RR", "TN", "TX"):
        target = out_dir / var / f"SPARTACUS2-DAILY_{var}_{year}.nc"
        if target.exists():
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        partial = target.with_suffix(".part")
        for attempt in range(4):
            try:
                with urllib.request.urlopen(FILES.format(var=var, year=year), timeout=600) as response:
                    partial.write_bytes(response.read())
                partial.rename(target)
                print(f"{year} {var}: {target.stat().st_size / 1e6:.1f} MB", flush=True)
                break
            except OSError as error:
                print(f"{year} {var}: attempt {attempt + 1} failed: {error}", flush=True)
                time.sleep(10 * (attempt + 1))
        else:
            raise SystemExit(f"{year} {var}: giving up")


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


def cut_year(national: pathlib.Path, out_dir: pathlib.Path, bbox: str, year: int) -> None:
    """Writes OUT_DIR/spartacus-YEAR.nc with RR, TN and TX of the box, cut from the national files."""
    import numpy as np
    import xarray as xr

    target = out_dir / f"spartacus-{year}.nc"
    if target.exists():
        return
    s, w, n, e = (float(v) for v in bbox.split(","))
    # The window of the files already in the folder (API downloads or earlier cuts), if any.
    earlier = sorted(out_dir.glob("spartacus-*.nc"))
    window = None
    if earlier:
        with xr.open_dataset(earlier[0]) as ds:
            window = (ds.x.values.copy(), ds.y.values.copy())
    parts = []
    for var in ("RR", "TN", "TX"):
        path = national / var / f"SPARTACUS2-DAILY_{var}_{year}.nc"
        if not path.exists():
            raise SystemExit(f"missing national file {path}: run with --full first")
        ds = xr.open_dataset(path)
        if window is not None:
            parts.append(ds.sel(x=window[0], y=window[1]).load())
        else:
            inside = (ds.lat.values >= s) & (ds.lat.values <= n) & (ds.lon.values >= w) & (ds.lon.values <= e)
            rows, cols = np.where(inside.any(axis=1))[0], np.where(inside.any(axis=0))[0]
            if rows.size == 0:
                raise SystemExit(f"the box {bbox} holds no SPARTACUS cell")
            parts.append(ds.isel(y=slice(rows[0], rows[-1] + 1), x=slice(cols[0], cols[-1] + 1)).load())
        ds.close()
    cut = xr.merge(parts, compat="override", join="exact", combine_attrs="override")
    partial = target.with_suffix(".part")
    cut.to_netcdf(partial, format="NETCDF4")
    partial.rename(target)
    print(f"{year}: {target.stat().st_size / 1e6:.1f} MB cut from the national files", flush=True)


def widen(bbox: str, margin_deg: float) -> str:
    """The box LAT_MIN,LON_MIN,LAT_MAX,LON_MAX widened by `margin_deg` on every side."""
    s, w, n, e = (float(v) for v in bbox.split(","))
    m = margin_deg
    return ",".join(f"{v:.6g}" for v in (s - m, w - m, n + m, e + m))


def check_request(out_dir: pathlib.Path, bbox: str) -> None:
    """Records the window of the download; stops if the folder holds a download of another window
    (a folder from before the record is accepted only when it is empty)."""
    record = out_dir / "request.json"
    if record.exists():
        earlier = json.loads(record.read_text())["bbox"]
        if earlier != bbox:
            raise SystemExit(f"{out_dir} holds a download of the window {earlier}, not {bbox}: use a new folder")
    elif any(out_dir.glob("spartacus-*.nc")):
        raise SystemExit(f"{out_dir} holds files of an unknown window (no request.json): use a new folder")
    else:
        record.write_text(json.dumps({"bbox": bbox}) + "\n")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out_dir", type=pathlib.Path)
    parser.add_argument("--bbox")
    parser.add_argument("--full", action="store_true", help="national yearly files instead of a box")
    parser.add_argument("--years", required=True)
    parser.add_argument("--margin-deg", type=float, default=0.0)
    parser.add_argument("--national", type=pathlib.Path, help="cut the box from the national files of --full in this folder")
    args = parser.parse_args()
    first, last = (int(y) for y in args.years.split("-"))
    if args.full:
        args.out_dir.mkdir(parents=True, exist_ok=True)
        for year in range(first, last + 1):
            download_full_year(args.out_dir, year)
        return
    if not args.bbox:
        raise SystemExit("--bbox is required without --full")
    bbox = widen(args.bbox, args.margin_deg) if args.margin_deg else args.bbox
    args.out_dir.mkdir(parents=True, exist_ok=True)
    check_request(args.out_dir, bbox)
    for year in range(first, last + 1):
        if args.national:
            cut_year(args.national, args.out_dir, bbox, year)
        else:
            download_year(args.out_dir, bbox, year)


if __name__ == "__main__":
    main()
