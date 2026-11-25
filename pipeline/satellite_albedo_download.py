"""Landsat and Sentinel-2 surface reflectance over the glaciers of a catchment (download and format conversion).

Searches the Microsoft Planetary Computer STAC API (anonymous; assets are signed with the anonymous
SAS token endpoint, no account) for Landsat 4/5/7/8/9 Collection 2 Level-2 (`landsat-c2-l2`) and
Sentinel-2 Level-2A (`sentinel-2-l2a`) scenes of the melt season, reads only the window around the
glaciers from the cloud-optimised GeoTIFFs, resamples the bands onto the terrain grid of the catchment
(25 m; bilinear for Landsat reflectance, average for the Sentinel-2 bands, the 10 m bands read from their
20 m overview, nearest for the quality bands) and keeps the cells of a glacier mask. No reflectance is changed: the digital numbers,
the scale and offset of the product and the quality bands are stored as they are; the albedo, the
masks and every correction are computed by `upstream-cli glacier albedo` (Rust).

Glacier mask: every cell of the catchment (unit labels of `units-<N>`) that is glacier in any of the
given glacier rasters (`rasterize_glaciers.py` output, for example the inventories of 1969 to 2015
and RGI 7.0), dilated by `--buffer-cells`. Written once as `cells.bin` (uint32 linear indices into the
terrain grid, row-major) with `cells.json`.

Scenes: one file pair per acquisition, `<collection>/<scene>.bin` (uint16, band-major, one value per
mask cell, 0 = no data; for Sentinel-2 the two MGRS tiles of one datatake are merged) and `.json`
(date, platform, sun elevation and azimuth from the STAC item, scale and offset per band, processing
baseline). A scene is skipped (listed in `skipped.csv`) when less than `--min-clear` of the glacier cells
are valid and clear in its own quality band (QA_PIXEL bits 1 to 4 for Landsat, SCL classes 3 and 8 to
10 for Sentinel-2): this only avoids downloading cloud-covered scenes; the Rust step masks again per cell.

Licences (checked 2026-11-23, docs/verification.md): Landsat Collection 2 is USGS public domain; Sentinel-2
data are free and open under the Copernicus Sentinel data terms (attribution "Contains modified
Copernicus Sentinel data <year>"). Offline use only; the derived albedo table enters the model.

Usage: uv run --project pipeline python -I pipeline/satellite_albedo_download.py CATCHMENT_DIR OUT_DIR
    --units 200 --glacier-grids glaciers/inventory-1969/glacier-grid,glaciers/glacier-grid
    [--collections landsat-c2-l2,sentinel-2-l2a] [--years 1984-2025] [--months 5-10] [--workers 4]
    [--points 'LAT,LON;...']
"""

import argparse
import concurrent.futures
import csv
import json
import pathlib
import threading
import time
import urllib.error
import urllib.request

import numpy as np
import rasterio
from rasterio.enums import Resampling
from rasterio.vrt import WarpedVRT
from rasterio.warp import transform_bounds

STAC = "https://planetarycomputer.microsoft.com/api/stac/v1/search"
TOKEN = "https://planetarycomputer.microsoft.com/api/sas/v1/token/{}"

# Bands per collection: (asset, stored name, resampling).
LANDSAT_BANDS = [
    ("blue", "blue", Resampling.bilinear),
    ("green", "green", Resampling.bilinear),
    ("red", "red", Resampling.bilinear),
    ("nir08", "nir", Resampling.bilinear),
    ("swir16", "swir1", Resampling.bilinear),
    ("swir22", "swir2", Resampling.bilinear),
    ("qa_pixel", "qa_pixel", Resampling.nearest),
]
S2_BANDS = [
    ("B02", "blue", Resampling.average),
    ("B03", "green", Resampling.average),
    ("B04", "red", Resampling.average),
    ("B8A", "nir", Resampling.average),
    ("B11", "swir1", Resampling.average),
    ("B12", "swir2", Resampling.average),
    ("SCL", "scl", Resampling.nearest),
]


class Tokens:
    """Anonymous SAS tokens of the Planetary Computer, refreshed before they expire."""

    def __init__(self):
        self.lock = threading.Lock()
        self.cache = {}

    def get(self, collection: str) -> str:
        with self.lock:
            token, until = self.cache.get(collection, (None, 0.0))
            if token is None or time.time() > until - 300:
                data = json.loads(urllib.request.urlopen(TOKEN.format(collection), timeout=60).read())
                token = data["token"]
                # Tokens live about an hour; renew after 20 minutes regardless of the stated expiry.
                until = time.time() + 1200
                self.cache[collection] = (token, until)
            return token

    def drop(self, collection: str) -> None:
        with self.lock:
            self.cache.pop(collection, None)


def search(collection, bbox, start, end, max_cloud):
    """All STAC items of `collection` intersecting `bbox` between two dates."""
    body = {"collections": [collection], "bbox": bbox, "datetime": f"{start}/{end}", "limit": 500,
            "query": {"eo:cloud_cover": {"lt": max_cloud}}}
    items, url, data = [], STAC, json.dumps(body).encode()
    while url:
        req = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"})
        for attempt in range(5):
            try:
                page = json.loads(urllib.request.urlopen(req, timeout=120).read())
                break
            except (urllib.error.URLError, TimeoutError):
                time.sleep(5 * (attempt + 1))
        else:
            raise SystemExit(f"STAC search failed for {collection} {start}/{end}")
        items += page["features"]
        nxt = next((link for link in page.get("links", []) if link["rel"] == "next"), None)
        if nxt is None:
            break
        url = nxt["href"]
        data = json.dumps(nxt["body"]).encode() if nxt.get("body") else None
    return items


def group_scenes(collection, items):
    """Acquisitions: Landsat one item per scene (path/row duplicates of one overpass are merged);
    Sentinel-2 one entry per datatake with the newest processing of every tile."""
    groups = {}
    for it in items:
        p = it["properties"]
        if collection == "landsat-c2-l2":
            # Scene id without the row: LT05_L2SP_193027_19850914 -> LT05_193_19850914.
            parts = it["id"].split("_")
            key = f"{parts[0]}_{parts[2][:3]}_{parts[3]}"
        else:
            # The datatake id ends with the processing baseline (_N05.10); reprocessed copies share the rest.
            key = f"{it['id'][:3]}_{p['s2:datatake_id'].rsplit('_N', 1)[0]}"
        groups.setdefault(key, []).append(it)
    out = {}
    for key, members in groups.items():
        if collection == "sentinel-2-l2a":
            newest = {}
            for it in members:
                tile = it["properties"]["s2:mgrs_tile"]
                if tile not in newest or it["properties"]["s2:generation_time"] > newest[tile]["properties"]["s2:generation_time"]:
                    newest[tile] = it
            members = list(newest.values())
        out[key] = members
    return out


def read_band(href, token, grid, resampling, fill=None):
    """One asset resampled onto the terrain grid window `grid` = (crs, transform, rows, cols);
    cells without data become 0. `fill` overrides the file's nodata value (Landsat QA_PIXEL marks
    fill with bit 0, value 1, without declaring it)."""
    crs, transform, rows, cols = grid
    env = {"GDAL_DISABLE_READDIR_ON_OPEN": "EMPTY_DIR", "GDAL_HTTP_MAX_RETRY": "4", "GDAL_HTTP_RETRY_DELAY": "3",
           "CPL_VSIL_CURL_ALLOWED_EXTENSIONS": ".tif,.TIF"}
    with rasterio.Env(**env):
        # The 10 m Sentinel-2 bands are read from their first overview (20 m), still finer than the grid.
        opts = {"overview_level": 0} if "/R10m/" in href else {}
        with rasterio.open(f"{href}?{token}", **opts) as src:
            nodata = fill if fill is not None else (src.nodata if src.nodata is not None else 0)
            with WarpedVRT(src, crs=crs, transform=transform, width=cols, height=rows,
                           resampling=resampling, src_nodata=nodata, nodata=0) as vrt:
                return vrt.read(1)


def clear_share(collection, mask_values):
    """Share of valid, clear cells in a quality band (used only to skip cloudy downloads)."""
    if collection == "landsat-c2-l2":
        valid = mask_values != 0
        # QA_PIXEL bit 0 fill, 1 dilated cloud, 2 cirrus, 3 cloud, 4 cloud shadow.
        clear = valid & ((mask_values & 0b11111) == 0)
    else:
        # SCL 0 no data, 1 saturated, 3 cloud shadow, 8/9 cloud, 10 cirrus.
        clear = ~np.isin(mask_values, [0, 1, 3, 8, 9, 10])
    return float(clear.mean())


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catchment", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--units", default="200")
    parser.add_argument("--glacier-grids", required=True,
                        help="comma-separated glacier raster prefixes relative to the catchment directory")
    parser.add_argument("--collections", default="landsat-c2-l2,sentinel-2-l2a")
    parser.add_argument("--years", default="1984-2025")
    parser.add_argument("--months", default="5-10")
    parser.add_argument("--buffer-cells", type=int, default=8)
    parser.add_argument("--max-cloud", type=float, default=80.0, help="scene cloud cover limit, percent")
    parser.add_argument("--min-clear", type=float, default=0.25)
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--points", default="",
                        help="extra cells, 'lat,lon;lat,lon' (for example weather stations), kept with a 2-cell margin")
    parser.add_argument("--limit", type=int, default=0, help="at most this many scenes per collection (tests)")
    args = parser.parse_args()

    header = json.loads((args.catchment / "grid/dem.json").read_text())
    rows, cols = header["rows"], header["cols"]
    labels = np.fromfile(args.catchment / f"units-{args.units}/labels.bin", dtype="<u4").reshape(rows, cols)
    glacier = np.zeros((rows, cols), dtype=bool)
    for prefix in args.glacier_grids.split(","):
        g = np.fromfile(args.catchment / f"{prefix}.bin", dtype="<u4").reshape(rows, cols)
        glacier |= g > 0
    glacier &= labels != 0xFFFFFFFF
    # Dilation by a square of 2 b + 1 cells (selection of the cells to keep, no values change).
    b = args.buffer_cells
    padded = np.pad(glacier, b)
    mask = np.zeros_like(glacier)
    for dr in range(-b, b + 1):
        for dc in range(-b, b + 1):
            mask |= padded[b + dr:b + dr + rows, b + dc:b + dc + cols]
    if args.points:
        from pyproj import Transformer
        to_grid = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True)
        t = header["transform"]
        for point in args.points.split(";"):
            lat, lon = (float(v) for v in point.split(","))
            x, y = to_grid.transform(lon, lat)
            pr, pc = int((y - t[3]) / t[5]), int((x - t[0]) / t[1])
            mask[max(pr - 2, 0):pr + 3, max(pc - 2, 0):pc + 3] = True
    r, c = np.nonzero(mask)
    r0, r1, c0, c1 = r.min(), r.max() + 1, c.min(), c.max() + 1
    t = header["transform"]
    window_transform = rasterio.Affine(t[1], 0.0, t[0] + c0 * t[1], 0.0, t[5], t[3] + r0 * t[5])
    grid = (header["crs"], window_transform, int(r1 - r0), int(c1 - c0))
    local = (r - r0) * (c1 - c0) + (c - c0)
    linear = (r * cols + c).astype("<u4")
    args.out.mkdir(parents=True, exist_ok=True)
    linear.tofile(args.out / "cells.bin")
    bounds = (t[0] + c0 * t[1], t[3] + r1 * t[5], t[0] + c1 * t[1], t[3] + r0 * t[5])
    bbox = list(transform_bounds(header["crs"], "EPSG:4326", *bounds))
    (args.out / "cells.json").write_text(json.dumps({
        "rows": rows, "cols": cols, "crs": header["crs"], "transform": t, "cells": len(linear),
        "window": {"row0": int(r0), "col0": int(c0), "rows": int(r1 - r0), "cols": int(c1 - c0)},
        "bbox_lonlat": bbox, "glacier_grids": args.glacier_grids.split(","), "buffer_cells": b}, indent=1))
    print(f"mask: {len(linear)} cells ({len(linear) * t[1] ** 2 / 1e6:.1f} km2), window {r1 - r0} x {c1 - c0}")

    y0, y1 = (int(v) for v in args.years.split("-"))
    m0, m1 = (int(v) for v in args.months.split("-"))
    tokens = Tokens()
    for collection in args.collections.split(","):
        bands = LANDSAT_BANDS if collection == "landsat-c2-l2" else S2_BANDS
        folder = args.out / collection
        folder.mkdir(exist_ok=True)
        items = []
        for year in range(y0, y1 + 1):
            items += search(collection, bbox, f"{year}-{m0:02d}-01", f"{year}-{m1:02d}-{31 if m1 in (1, 3, 5, 7, 8, 10, 12) else 30}", args.max_cloud)
        scenes = group_scenes(collection, items)
        # Landsat 4 is rare here and has the TM bands of Landsat 5; keep it.
        keys = sorted(scenes, key=lambda k: scenes[k][0]["properties"]["datetime"])
        if args.limit:
            keys = keys[:args.limit]
        print(f"{collection}: {len(items)} items, {len(keys)} acquisitions")
        skipped_path = folder / "skipped.csv"
        done = {p.stem for p in folder.glob("*.json")}
        skipped = set()
        if skipped_path.exists():
            skipped = {row[0] for row in csv.reader(skipped_path.open()) if row}
        lock = threading.Lock()

        # The per-collection state is bound as defaults: the function belongs to this iteration of the loop.
        def fetch(key, collection=collection, bands=bands, scenes=scenes, done=done, skipped=skipped, lock=lock,
                  skipped_path=skipped_path, folder=folder):
            if key in done or key in skipped:
                return "present"
            members = scenes[key]
            for attempt in range(3):
                try:
                    token = tokens.get(collection)
                    qa_asset, _qa_name, qa_res = bands[-1]
                    qa = np.zeros(grid[2] * grid[3], dtype=np.uint16)
                    for it in members:
                        fill = 1 if collection == "landsat-c2-l2" else None
                        part = read_band(it["assets"][qa_asset]["href"], token, grid, qa_res, fill).ravel()
                        qa = np.where(qa == 0, part, qa)
                    qa_cells = qa[local]
                    share = clear_share(collection, qa_cells)
                    if share < args.min_clear:
                        with lock, skipped_path.open("a") as f:
                            f.write(f"{key},{share:.3f}\n")
                        return f"skip {share:.2f}"
                    stack = []
                    for asset, name, res in bands[:-1]:
                        v = np.zeros(grid[2] * grid[3], dtype=np.uint16)
                        for it in members:
                            part = read_band(it["assets"][asset]["href"], token, grid, res).ravel()
                            v = np.where(v == 0, part, v)
                        stack.append(v[local])
                    stack.append(qa_cells)
                    break
                except rasterio.errors.RasterioIOError as e:
                    tokens.drop(collection)
                    if attempt == 2:
                        return f"error {e}"
                    time.sleep(10)
            p = members[0]["properties"]
            meta = {"scene": key, "items": [it["id"] for it in members], "collection": collection,
                    "datetime": p["datetime"], "platform": p["platform"], "cells": len(local),
                    "bands": [name for _, name, _ in bands], "clear_share": share,
                    "cloud_cover": p.get("eo:cloud_cover")}
            if collection == "landsat-c2-l2":
                rb = members[0]["assets"]["red"].get("raster:bands", [{}])[0]
                meta.update(sun_elevation=p["view:sun_elevation"], sun_azimuth=p["view:sun_azimuth"],
                            scale=rb.get("scale", 2.75e-05), offset=rb.get("offset", -0.2),
                            instrument=",".join(p.get("instruments", [])))
            else:
                zen = float(np.mean([it["properties"]["s2:mean_solar_zenith"] for it in members]))
                azi = float(np.mean([it["properties"]["s2:mean_solar_azimuth"] for it in members]))
                baseline = min(it["properties"]["s2:processing_baseline"] for it in members)
                # Processing baseline 04.00 and later add 1000 to the digital numbers (BOA_ADD_OFFSET).
                offset = -0.1 if float(baseline) >= 4.0 else 0.0
                meta.update(sun_elevation=90.0 - zen, sun_azimuth=azi, scale=1e-4, offset=offset,
                            processing_baseline=baseline, instrument="msi")
            np.stack(stack).astype("<u2").tofile(folder / f"{key}.bin")
            (folder / f"{key}.json").write_text(json.dumps(meta, indent=1))
            return f"ok {share:.2f}"

        with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
            for n, (key, result) in enumerate(zip(keys, pool.map(fetch, keys)), 1):
                print(f"{collection} {n}/{len(keys)} {key}: {result}", flush=True)


if __name__ == "__main__":
    main()
