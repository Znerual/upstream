"""Write the display catchment files (mask.tif, bands.tif, catchment.json) from unit labels.

Format conversion for the game's display terrain (terrain_export.py): the catchment mask
is every cell with a unit label from the simulation's terrain analysis (so map and model
agree exactly), elevation bands of `--band-width` metres classify the terrain for colour
only, and catchment.json carries the outlet position and the band table. Nothing here
feeds the simulation.

Usage: uv run --project pipeline python -I pipeline/labels_to_catchment.py DEM.tif LABELS_PREFIX
       UNITS_CSV OUT_DIR [--band-width 200]
"""

import argparse
import csv
import json
import pathlib

import numpy as np
import rasterio


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("dem", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--band-width", type=float, default=200.0)
    args = parser.parse_args()

    with rasterio.open(args.dem) as src:
        dem = src.read(1)
        profile, transform = src.profile, src.transform
    header = json.loads(args.labels.with_suffix(".json").read_text())
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    if labels.shape != dem.shape:
        raise SystemExit("label grid and terrain differ in size")
    mask = labels != 2**32 - 1
    cell_km2 = abs(transform.a * transform.e) / 1e6

    elevations = dem[mask]
    low = np.floor(elevations.min() / args.band_width) * args.band_width
    high = np.ceil(elevations.max() / args.band_width) * args.band_width
    limits = np.arange(low, high + args.band_width, args.band_width)
    band = np.full(dem.shape, 255, dtype=np.uint8)
    band[mask] = np.clip(np.digitize(dem[mask], limits) - 1, 0, len(limits) - 2)
    bands = []
    for i in range(len(limits) - 1):
        inside = band == i
        if inside.any():
            bands.append({
                "index": i,
                "lower_m": float(limits[i]),
                "upper_m": float(limits[i + 1]),
                "mean_elevation_m": float(dem[inside].mean()),
                "area_km2": float(inside.sum() * cell_km2),
                "fraction": float(inside.sum() / mask.sum()),
            })

    # The outlet unit; of several (a country model drains through several rivers), the largest river.
    outlet = max((r for r in csv.DictReader(args.units.read_text().splitlines()) if int(r["downstream"]) < 0),
                 key=lambda r: float(r["upstream_km2"]))
    ox, oy = transform * (int(outlet["outlet_col"]) + 0.5, int(outlet["outlet_row"]) + 0.5)

    args.out.mkdir(parents=True, exist_ok=True)
    raster = profile | {"dtype": "uint8", "compress": "deflate"}
    with rasterio.open(args.out / "mask.tif", "w", **(raster | {"nodata": None})) as dst:
        dst.write(mask.astype(np.uint8), 1)
    with rasterio.open(args.out / "bands.tif", "w", **(raster | {"nodata": 255})) as dst:
        dst.write(band, 1)
    summary = {
        "crs": str(profile["crs"]),
        "outlet_snapped": [ox, oy],
        "delineated_area_km2": float(mask.sum() * cell_km2),
        "elevation_min_m": float(elevations.min()),
        "elevation_max_m": float(elevations.max()),
        "bands": bands,
    }
    (args.out / "catchment.json").write_text(json.dumps(summary, indent=2))
    with open(args.out.parent / "bands.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["band", "fraction", "mean_elevation_m"])
        for b in bands:
            writer.writerow([b["index"], f"{b['fraction']:.6f}", f"{b['mean_elevation_m']:.1f}"])
    print(f"display catchment: {summary['delineated_area_km2']:.1f} km2, {len(bands)} bands")


if __name__ == "__main__":
    main()
