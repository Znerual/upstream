"""Extract moisture-recycling links for a region from the UTrack climatology.

Format conversion only (no simulation logic): from the global monthly source-to-target
evaporation footprints (Tuinenburg, Theeuwen and Staal 2020, Earth System Science Data 12,
3177-3188; PANGAEA doi:10.1594/PANGAEA.912710; licence CC BY 4.0, verified on the dataset
page) it keeps, for the 1-degree grid cells that hold the catchment's units,
  - the outflow: where each region cell's evaporation precipitates (all target cells with a
    share of at least the threshold), and
  - the inflow: which source cells supply each region cell's precipitation (same threshold).
Shares are renormalised by the mean row sum of the region cells (the integer storage of the
dataset makes rows sum to about 1.05; the dataset paper says to divide by the sum).

The 0.5 degree files are 9.6 GB each (115 GB in all); the 1 degree files used here are about
0.95 GB each. Each month is downloaded, extracted and deleted (use --keep-raw to keep it).
The dataset does not state how its integer labels (latitude 90 to -89, longitude 0 to 359)
relate to cells; a cell centred on 90 N cannot exist, so they are taken as north-west
corners, and the coordinates written to the CSV files are the cell centres (label - 0.5,
label + 0.5).

Output in OUT: links.csv (month, src_lat, src_lon, tgt_lat, tgt_lon, fraction), unit_cells.csv
(unit, lat, lon, weight: pixel share of the unit in each cell) and moisture.json.

Usage: uv run --project pipeline python -I pipeline/landcover_moisture.py TERRAIN LABELS OUT RAW_DIR
       [--threshold 5e-5] [--keep-raw]   (TERRAIN, LABELS: grid prefixes with .json/.bin)
"""

import argparse
import json
import pathlib
import time
import urllib.request

import h5py
import numpy as np
from pyproj import Transformer

URL = "https://hs.pangaea.de/Maps/Tuinenburg-etal_2020/utrack_climatology_1.0_{month:02d}.nc"


def fetch(month: int, raw: pathlib.Path) -> pathlib.Path:
    target = raw / f"utrack_climatology_1.0_{month:02d}.nc"
    if not target.exists():
        raw.mkdir(parents=True, exist_ok=True)
        part = target.with_suffix(".part")
        print(f"download {target.name}", flush=True)
        for attempt in range(20):
            try:
                # A dropped transfer continues where it stopped (HTTP range request).
                have = part.stat().st_size if part.exists() else 0
                request = urllib.request.Request(URL.format(month=month), headers={"Range": f"bytes={have}-"})
                with urllib.request.urlopen(request, timeout=120) as r, open(part, "ab" if have else "wb") as out:
                    if have and r.status != 206:
                        out.truncate(0)
                        have = 0
                    size = have + int(r.headers["Content-Length"])
                    while chunk := r.read(1 << 22):
                        out.write(chunk)
                if part.stat().st_size != size:
                    raise OSError("truncated download")
                break
            except OSError as error:  # the PANGAEA server answers 503 now and then
                print(f"  retry after {error}", flush=True)
                time.sleep(30 * (attempt + 1))
        else:
            raise SystemExit(f"could not download {target.name}")
        part.rename(target)
    return target


def footprint(v: np.ndarray) -> np.ndarray:
    """Decodes stored bytes (exp(-0.1 * byte); 255 = missing) to shares."""
    v = v.astype(np.float32)
    return np.where(v == 255, 0.0, np.exp(-0.1 * v))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("--threshold", type=float, default=5e-5)
    parser.add_argument("--keep-raw", action="store_true")
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    t = header["transform"]
    stride = 8
    rows, cols = np.where(labels[::stride, ::stride] != np.uint32(0xFFFFFFFF))
    rows, cols = rows * stride, cols * stride
    unit = labels[rows, cols].astype(int)
    x = t[0] + (cols + 0.5) * t[1]
    y = t[3] + (rows + 0.5) * t[5]
    lon, lat = Transformer.from_crs(header["crs"], 4326, always_xy=True).transform(x, y)
    # Cell labels are integer degrees running from 90 to -89 north and 0 to 359 east, i.e. the
    # north-west corner of 1 degree cells (a cell centred on 90 N cannot exist): label L
    # covers (L - 1, L] in latitude and [K, K + 1) in longitude.
    lat_idx = 90 - np.ceil(lat).astype(int)
    lon_idx = np.floor(lon).astype(int) % 360
    cell = lat_idx * 360 + lon_idx
    pairs, counts = np.unique(np.stack([unit, cell]), axis=1, return_counts=True)
    totals = np.bincount(pairs[0], weights=counts)
    args.out.mkdir(parents=True, exist_ok=True)
    def wrap(lo):
        return lo - 360 if lo >= 180 else lo
    def clat(row):
        return 89.5 - row  # centre latitude of grid row
    def clon(col):
        return wrap(col) + 0.5  # centre longitude of grid column
    with open(args.out / "unit_cells.csv", "w") as handle:
        handle.write("unit,lat,lon,weight\n")
        for (u, c), n in zip(pairs.T, counts):
            handle.write(f"{u},{clat(c // 360):.1f},{clon(c % 360):.1f},{n / totals[u]:.6f}\n")
    region = sorted(set(cell.tolist()))
    print(f"{len(region)} cells hold the region: " + ", ".join(f"({clat(c // 360)},{clon(c % 360)})" for c in region))

    cache = args.out / "months"
    cache.mkdir(exist_ok=True)
    sums = []
    for month in range(1, 13):
        done = cache / f"month-{month:02d}.csv"
        if not done.exists():
            path = fetch(month, args.raw)
            rows_month = []
            with h5py.File(path) as f:
                d = f["moisture_flow"]
                row_sum = np.mean([footprint(d[c // 360, c % 360]).sum() for c in region])
                tracked = 0
                for c in region:
                    fp = footprint(d[c // 360, c % 360]) / row_sum
                    for i, j in zip(*np.where(fp >= args.threshold)):
                        rows_month.append((month, clat(c // 360), clon(c % 360), clat(i), clon(j), fp[i, j]))
                    tracked += fp[fp >= args.threshold].sum()
                for c in region:
                    inflow = footprint(d[:, :, c // 360, c % 360]) / row_sum
                    for i, j in zip(*np.where(inflow >= args.threshold)):
                        if i * 360 + j not in region:
                            rows_month.append((month, clat(i), clon(j), clat(c // 360), clon(c % 360), inflow[i, j]))
            print(f"month {month}: row sum {row_sum:.4f}, tracked share kept {tracked / len(region):.4f}", flush=True)
            done.write_text(f"# row_sum {row_sum:.5f} tracked {tracked / len(region):.5f}\n" + "".join(
                f"{r[0]},{r[1]:.1f},{r[2]:.1f},{r[3]:.1f},{r[4]:.1f},{r[5]:.6f}\n" for r in rows_month))
            if not args.keep_raw:
                path.unlink()
        sums.append(float(done.read_text().splitlines()[0].split()[2]))
    rows_out = [line for m in range(1, 13) for line in (cache / f"month-{m:02d}.csv").read_text().splitlines()[1:]]
    with open(args.out / "links.csv", "w") as handle:
        handle.write("month,src_lat,src_lon,tgt_lat,tgt_lon,fraction\n")
        handle.write("\n".join(rows_out) + "\n")
    (args.out / "moisture.json").write_text(json.dumps({
        "source": "UTrack climatology 1 degree, Tuinenburg et al. 2020, doi:10.1594/PANGAEA.912710, CC BY 4.0",
        "cell_deg": 1.0, "threshold": args.threshold, "mean_row_sums": sums, "links": len(rows_out),
        "cell_label": "labels are north-west corners; coordinates written are cell centres",
    }, indent=2))
    print(f"{len(rows_out)} links written to {args.out / 'links.csv'}")


if __name__ == "__main__":
    main()
