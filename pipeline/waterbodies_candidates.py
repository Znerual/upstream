"""Candidate table of lakes and reservoirs for a catchment from open global data.

Format conversion and merging only; every model decision (snapping to the unit network,
weir width, rule curves) is made by `upstream-cli waterbodies`.

Sources (named in the country's region.toml, [waterbodies] sources):
  hydrolakes  HydroLAKES v1.0 points (Messager et al. 2016), CC BY 4.0, area, volume,
              mean depth, mean outflow, outlet (pour point) and catchment area.
  gdw         Global Dam Watch v1.0 reservoirs (Lehner et al. 2024), CC BY 4.0, includes
              GRanD: capacity, year, main use, lake-control flag, link to HydroLAKES.
  globathy    GLOBathy basic parameters (Khazaei et al. 2022), CC0: maximum depth per
              HydroLAKES id.
An optional regions/<country>/reservoirs.csv (id,name,year,purpose,volume_mm3,area_km2[,max_depth_m])
overrides single values by candidate id (national data).

Output columns: id,name,kind,purpose,source,year,area_km2,volume_mm3,max_depth_m,
mean_flow_m3s,catchment_km2,lon,lat,row,col. Row and column are on the terrain grid
(PREFIX.json from export_grid.py).

Usage: uv run --project pipeline python -I pipeline/waterbodies_candidates.py OUT.csv
         --grid PREFIX --bbox LAT0,LON0,LAT1,LON1 --raw DATA_RAW_DIR --defaults FILE[,FILE]
         [--sources hydrolakes,gdw,globathy] [--overrides reservoirs.csv]
"""

import argparse
import csv
import json
import math
import pathlib
import tomllib

import geopandas as gpd
import pandas as pd
from pyproj import Transformer

PURPOSE = {
    "Hydroelectricity": "hydropower",
    "Irrigation": "irrigation",
    "Water supply": "supply",
    "Flood control": "flood_control",
    "Recreation": "recreation",
    "Navigation": "navigation",
}


def clean(value) -> str:
    return "" if value is None or (isinstance(value, float) and math.isnan(value)) else str(value).replace(",", " ").strip()


def number(value, default=float("nan")) -> float:
    try:
        v = float(value)
    except (TypeError, ValueError):
        return default
    return default if math.isnan(v) or v <= -98 else v


def merged_defaults(paths: list[str]) -> dict:
    out: dict = {}
    for p in paths:
        for section, values in tomllib.loads(pathlib.Path(p).read_text()).items():
            out.setdefault(section, {}).update(values)
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--grid", type=pathlib.Path, required=True)
    parser.add_argument("--bbox", required=True)
    parser.add_argument("--raw", type=pathlib.Path, required=True)
    parser.add_argument("--defaults", required=True)
    parser.add_argument("--sources", default="hydrolakes,gdw,globathy")
    parser.add_argument("--overrides", type=pathlib.Path)
    args = parser.parse_args()

    sources = set(args.sources.split(","))
    lat0, lon0, lat1, lon1 = (float(v) for v in args.bbox.split(","))
    box = (lon0, lat0, lon1, lat1)
    sel = merged_defaults(args.defaults.split(","))["selection"]
    min_lake, min_res = sel["min_lake_area_km2"], sel["min_reservoir_capacity_mm3"]

    hl = gpd.GeoDataFrame()
    if "hydrolakes" in sources:
        hl = gpd.read_file(args.raw / "hydrolakes/HydroLAKES_points_v10_shp/HydroLAKES_points_v10.shp", bbox=box)
    gdw = gpd.GeoDataFrame()
    if "gdw" in sources:
        gdw = gpd.read_file(args.raw / "gdw/GDW_v1_0_shp/GDW_reservoirs_v1_0.shp", bbox=box)
    dmax = {}
    ids = set(hl.Hylak_id) if len(hl) else set()
    if "globathy" in sources and ids:
        table = pd.read_csv(
            args.raw / "globathy/GLOBathy_basic_parameters/GLOBathy_basic_parameters(ALL_LAKES).csv",
            usecols=["Hylak_id", "Dmax_use_m"],
        )
        dmax = dict(zip(table.Hylak_id, table.Dmax_use_m))

    rows: dict[str, dict] = {}
    gdw_by_hylak = {int(r.HYLAK_ID): r for r in gdw.itertuples() if number(r.HYLAK_ID) > 0} if len(gdw) else {}

    for r in hl.itertuples():
        g = gdw_by_hylak.get(int(r.Hylak_id))
        control = g is not None and (clean(g.LAKE_CTRL) == "Yes" or "Lake Control" in clean(g.DAM_TYPE))
        reservoir = (r.Lake_type == 2 or g is not None) and not control
        area = r.Lake_area
        if reservoir:
            capacity = number(g.CAP_MCM) if g is not None else number(r.Vol_res)
            volume = capacity if capacity > 0 else r.Vol_total
            if volume < min_res:
                continue
            year = number(g.YEAR_DAM) if g is not None else float("nan")
            use = PURPOSE.get(clean(g.MAIN_USE), "other") if g is not None else "other"
            name = clean(g.RES_NAME) or clean(g.DAM_NAME) or clean(r.Lake_name)
            kind, src = "reservoir", "hydrolakes+gdw" if g is not None else "hydrolakes"
            catchment = number(g.CATCH_SKM) if g is not None else r.Wshd_area
            if not catchment > 0:
                catchment = r.Wshd_area
        else:
            if area < min_lake:
                continue
            volume, year, use, kind = r.Vol_total, float("nan"), "none", "lake"
            name = clean(r.Lake_name)
            src = "hydrolakes" + ("+gdw" if g is not None else "")
            catchment = r.Wshd_area
        if "globathy" in sources and int(r.Hylak_id) in dmax:
            src += "+globathy"
        rows[f"hl{int(r.Hylak_id)}"] = {
            "name": name, "kind": kind, "purpose": use, "source": src, "year": year,
            "area_km2": area, "volume_mm3": volume, "max_depth_m": dmax.get(int(r.Hylak_id), float("nan")),
            "mean_flow_m3s": r.Dis_avg, "catchment_km2": catchment,
            "lon": r.Pour_long, "lat": r.Pour_lat,
        }

    # Dams of Global Dam Watch that HydroLAKES does not list.
    for g in gdw.itertuples():
        if number(g.HYLAK_ID) > 0 and f"hl{int(g.HYLAK_ID)}" in rows:
            continue
        if number(g.HYLAK_ID) > 0 and "hydrolakes" in sources:
            continue  # known to HydroLAKES but filtered out above (too small)
        volume = number(g.CAP_MCM)
        if not volume >= min_res or not number(g.AREA_SKM) > 0:
            continue
        rows[f"gdw{int(g.GDW_ID)}"] = {
            "name": clean(g.RES_NAME) or clean(g.DAM_NAME), "kind": "reservoir",
            "purpose": PURPOSE.get(clean(g.MAIN_USE), "other"), "source": "gdw", "year": number(g.YEAR_DAM),
            "area_km2": number(g.AREA_SKM), "volume_mm3": volume, "max_depth_m": float("nan"),
            "mean_flow_m3s": number(g.DIS_AVG_LS) / 1000, "catchment_km2": number(g.CATCH_SKM),
            "lon": g.LONG_RIV, "lat": g.LAT_RIV,
        }

    if args.overrides and args.overrides.exists():
        for o in csv.DictReader(args.overrides.read_text().splitlines()):
            if o["id"] in rows:
                for key in ("name", "year", "purpose", "volume_mm3", "area_km2", "max_depth_m"):
                    if o.get(key, "").strip():
                        rows[o["id"]][key] = o[key].strip()
                rows[o["id"]]["source"] += "+national"

    grid = json.loads(args.grid.with_suffix(".json").read_text())
    to_grid = Transformer.from_crs(4326, grid["crs"], always_xy=True)
    x0, dx, _, y0, _, dy = grid["transform"]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    kept = 0
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["id", "name", "kind", "purpose", "source", "year", "area_km2", "volume_mm3", "max_depth_m",
                    "mean_flow_m3s", "catchment_km2", "lon", "lat", "row", "col"])
        for cid, c in sorted(rows.items()):
            gx, gy = to_grid.transform(c["lon"], c["lat"])
            row, col = int((gy - y0) / dy), int((gx - x0) / dx)
            if not (0 <= row < grid["rows"] and 0 <= col < grid["cols"]):
                continue
            w.writerow([cid, c["name"], c["kind"], c["purpose"], c["source"],
                        "" if math.isnan(float(c["year"])) else int(float(c["year"])),
                        f"{float(c['area_km2']):.4f}", f"{float(c['volume_mm3']):.3f}",
                        "" if math.isnan(float(c["max_depth_m"])) else f"{float(c['max_depth_m']):.2f}",
                        f"{float(c['mean_flow_m3s']):.3f}", f"{float(c['catchment_km2']):.1f}",
                        f"{c['lon']:.5f}", f"{c['lat']:.5f}", row, col])
            kept += 1
    print(f"{kept} water body candidates of {len(rows)} in the bounding box -> {args.out}")


if __name__ == "__main__":
    main()
