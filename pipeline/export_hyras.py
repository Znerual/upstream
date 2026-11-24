"""Convert the HYRAS-DE cut-outs of hyras_download.py to the per-year raw format of the gridded forcing.

Format and coordinate conversion only, no values change (the second gridded source of `upstream-cli forcing
--gridded-2`, docs/modules/country.md, 1.4): the layout of `export_spartacus.py --national`.
- OUT/<year>/RR.bin, TN.bin, TX.bin (precipitation mm, daily minimum and maximum air temperature C), HURS.bin (daily mean
  relative humidity, %), RSDS.bin (daily mean global radiation, W m-2; NaN in the years without it): float32, days x
  kept cells; OUT/<year>/dates.txt; OUT/years.txt;
- OUT/index.bin: for every cell of the terrain grid the kept HYRAS cell holding its centre (uint32, 2^32-1 outside);
- OUT/hyras.json: sizes and sources (the header keys of spartacus.json).
Kept cells: the 1 km cells under a unit of the units folder (`--labels`) with precipitation data. Radiation comes on a
5 km grid and is taken from the 5 km cell holding the 1 km cell's centre. The years are those with precipitation and both
temperatures (from 1951).

Usage: uv run --project pipeline python -I pipeline/export_hyras.py RAW TERRAIN_PREFIX LABELS_PREFIX OUT
"""

import argparse
import json
import pathlib

import numpy as np
import xarray as xr

# Variable and the unit spellings of the files (the values are taken as they are).
FILES = {"RR": ("pr", ("mm",)), "TN": ("tasmin", ("degree_Celsius", "degC")),
         "TX": ("tasmax", ("degree_Celsius", "degC")), "HURS": ("hurs", ("Percent", "%")),
         "RSDS": ("rsds", ("W m-2",))}


def open_var(raw: pathlib.Path, var: str, year: int):
    path = raw / var / f"{var}_{year}.nc"
    return xr.open_dataset(path, engine="h5netcdf") if path.exists() else None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    years = sorted(int(p.stem.split("_")[1]) for p in (args.raw / "tasmax").glob("tasmax_*.nc"))
    years = [y for y in years if all((args.raw / v / f"{v}_{y}.nc").exists() for v in ("pr", "tasmin", "tasmax"))]

    terrain = json.loads(args.terrain.with_suffix(".json").read_text())
    if terrain["crs"] != "EPSG:3035":
        raise SystemExit("the HYRAS grid is EPSG:3035; another terrain grid needs a reprojection")
    x0, dx, _, y0, _, dy = terrain["transform"]
    rows, cols = terrain["rows"], terrain["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4")
    if labels.size != rows * cols:
        raise SystemExit("the labels do not match the terrain grid")

    first = open_var(args.raw, "pr", years[0])
    x, y = first.x.values, first.y.values
    valid = np.isfinite(first["pr"].isel(time=slice(0, 31)).values).any(axis=0)
    first.close()
    # HYRAS cell of every terrain cell centre (row by row, to bound memory).
    full = np.full(rows * cols, -1, dtype=np.int64)
    cx = x0 + dx * (np.arange(cols) + 0.5)
    ix = np.rint((cx - x[0]) / (x[1] - x[0])).astype(np.int64)
    for r in range(rows):
        cy = y0 + dy * (r + 0.5)
        iy = int(np.rint((cy - y[0]) / (y[1] - y[0])))
        if not 0 <= iy < len(y):
            continue
        inside = (ix >= 0) & (ix < len(x))
        flat = np.where(inside, iy * len(x) + ix, -1)
        ok = inside & valid.ravel()[np.where(inside, flat, 0)] & (labels[r * cols:(r + 1) * cols] != 2**32 - 1)
        full[r * cols:(r + 1) * cols] = np.where(ok, flat, -1)
    kept = np.unique(full[full >= 0])
    compact = np.full(len(y) * len(x), 2**32 - 1, dtype=np.int64)
    compact[kept] = np.arange(len(kept))
    index = np.where(full >= 0, compact[np.where(full >= 0, full, 0)], 2**32 - 1).astype("<u4")
    index.tofile(args.out / "index.bin")
    ky, kx = np.divmod(kept, len(x))

    done = []
    for year in years:
        folder = args.out / str(year)
        if (folder / "dates.txt").exists():
            done.append(year)
            continue
        folder.mkdir(parents=True, exist_ok=True)
        dates = None
        for name, (var, unit) in FILES.items():
            ds = open_var(args.raw, var, year)
            if ds is None:
                if dates is None or name != "RSDS":
                    raise SystemExit(f"{var} {year} missing")
                values = np.full((len(dates), len(kept)), np.nan, dtype="<f4")
            else:
                with ds:
                    if ds[var].attrs.get("units") not in unit:
                        raise SystemExit(f"{var} {year}: units {ds[var].attrs.get('units')}, expected {unit}")
                    cube = ds[var].values
                    if name == "RSDS":
                        rx = np.clip(np.rint((x[kx] - ds.x.values[0]) / (ds.x.values[1] - ds.x.values[0])), 0,
                                     ds.sizes["x"] - 1).astype(np.int64)
                        ry = np.clip(np.rint((y[ky] - ds.y.values[0]) / (ds.y.values[1] - ds.y.values[0])), 0,
                                     ds.sizes["y"] - 1).astype(np.int64)
                        values = cube[:, ry, rx].astype("<f4")
                    else:
                        if ds.sizes["x"] != len(x) or ds.sizes["y"] != len(y):
                            raise SystemExit(f"{var} {year}: another grid")
                        values = cube[:, ky, kx].astype("<f4")
                    d = list(ds.time.values.astype("datetime64[D]").astype(str))
                    if dates is not None and d != dates:
                        raise SystemExit(f"{var} {year}: other days")
                    dates = d
            values.tofile(folder / f"{name}.bin")
        (folder / "dates.txt").write_text("\n".join(dates) + "\n")
        done.append(year)
        print(f"{year}: {len(dates)} days", flush=True)
    (args.out / "years.txt").write_text("\n".join(str(v) for v in done) + "\n")
    header = {
        "days": None, "ny": 1, "nx": int(len(kept)), "variables": list(FILES), "dtype": "<f4", "crs": "EPSG:3035",
        "layout": "per-year", "years": done, "full_grid": [int(len(y)), int(len(x))], "terrain": str(args.terrain),
        "source": str(args.raw), "terrain_rows": rows, "terrain_cols": cols,
    }
    (args.out / "hyras.json").write_text(json.dumps(header, indent=2))
    print(f"{len(done)} years, {len(kept)} cells kept, {(index != 2**32 - 1).mean() * 100:.1f} % of terrain cells mapped")


if __name__ == "__main__":
    main()
