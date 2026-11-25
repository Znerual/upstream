"""Candidate table of hydropower plants for a region from open plant databases.

Format conversion and merging only; every model decision (snapping to the river network, design
flow, head, full-load hours of the stores) is made by `upstream-cli hydropower` and
`upstream_sim::hydropower`.

Sources (named in the country's region.toml, [hydropower] sources):
  jrc   JRC Hydro-power plants database (energy-modelling-toolkit/hydro-power-database,
        data/raw/hydropower-jrc), CC BY 4.0: name, position, type (HROR run of river, HDAM
        storage, HPHS pumped storage), turbine and pumping MW, reservoir volume and MWh, mean
        annual generation, link to the WRI database.
  wri   WRI Global Power Plant Database v1.3.0 (data/raw/wri-gppd), CC BY 4.0: commissioning year
        through the JRC link.
  opsd  Open Power System Data conventional power plants 2020-10-01 (data/raw/opsd-conventional),
        CC BY 4.0: commissioning year by name where neither JRC nor WRI has one.
An optional regions/<country>/hydropower.csv (national fact table keyed by jrc_id: name, river,
kind, diversion, year, head_m, design_flow_m3s, capacity_mw, pump_mw, storage_mm3, lat, lon,
austrian_share, reported_gwh, status, source_url, optional reservoir: the water-body id of the plant's reservoir or
"none") overrides single values; a status
`duplicate_of:<id>` or `not_austrian` drops the row.

Among the rows the national table does not cover, two JRC rows within `[snapping]
duplicate_distance_m` with the same capacity are one plant (the source lists several plants twice, once as run of river and once as
"HDAM"); the run-of-river row is kept. Rows on the placeholder position of the source (several
plants share one point in the middle of a province) are dropped.

Output columns: id,name,kind,river,source,year,capacity_mw,head_m,design_flow_m3s,diversion,
pump_mw,storage_m3,storage_mwh,share,reported_gwh,reservoir,lon,lat,row,col. Row and column are on the
terrain grid (PREFIX.json from export_grid.py).

An optional scheme table (`--schemes regions/<country>/hydropower_schemes.csv`: id, reservoir, intake_lat, intake_lon,
storage_hm3, catchment_km2, natural_gwh, source_url; docs/modules/hydropower.md, schemes) is written next to OUT.csv as
`schemes.csv` with the intake position on the terrain grid (`intake_row`, `intake_col`; empty without a position) for
`upstream-cli hydropower --schemes`.

Usage: uv run --project pipeline python -I pipeline/hydropower_candidates.py OUT.csv --grid PREFIX
         --raw DATA_RAW_DIR --defaults FILE[,FILE] --country AT [--sources jrc,wri,opsd]
         [--overrides hydropower.csv] [--schemes hydropower_schemes.csv]
"""

import argparse
import collections
import csv
import json
import math
import pathlib
import re
import tomllib
import unicodedata

from pyproj import Transformer

KIND = {"HROR": "run_of_river", "HDAM": "storage", "HPHS": "pumped_storage"}
OPSD_KIND = {"Run-of-river": "run_of_river", "Reservoir": "storage", "Pumped storage": "pumped_storage"}
ISO3 = {"AT": "AUT", "DE": "DEU", "CH": "CHE", "IT": "ITA", "SI": "SVN", "CZ": "CZE", "SK": "SVK", "HU": "HUN"}


def number(value, default=float("nan")) -> float:
    try:
        v = float(value)
    except (TypeError, ValueError):
        return default
    return default if math.isnan(v) else v


def merged_defaults(paths: list[str]) -> dict:
    out: dict = {}
    for p in paths:
        layer = tomllib.loads(pathlib.Path(p).read_text())
        for k, v in layer.items():
            if isinstance(v, dict):
                out.setdefault(k, {}).update(v)
            else:
                out[k] = v
    return out


def key(name: str) -> str:
    """Name key for matching across sources: ASCII, lower case, first word without 'kw'."""
    s = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().lower()
    s = re.sub(r"[^a-z ]", " ", s.replace("-kw", " ").replace("kraftwerk", " "))
    words = [w for w in s.split() if w not in ("kw", "hydroelectric", "power", "plant", "station")]
    return words[0] if words else ""


def distance_m(a: dict, b: dict) -> float:
    dy = (a["lat"] - b["lat"]) * 111_195.0
    dx = (a["lon"] - b["lon"]) * 111_195.0 * math.cos(math.radians(a["lat"]))
    return math.hypot(dx, dy)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--grid", type=pathlib.Path, required=True)
    p.add_argument("--schemes", type=pathlib.Path, help="scheme table of the storage plants")
    p.add_argument("--raw", type=pathlib.Path, required=True)
    p.add_argument("--defaults", required=True)
    p.add_argument("--country", required=True, help="ISO 3166 alpha-2 code of the plants' country")
    p.add_argument("--sources", default="jrc,wri,opsd")
    p.add_argument("--overrides", type=pathlib.Path)
    args = p.parse_args()
    d = merged_defaults(args.defaults.split(","))
    sources = args.sources.split(",")
    min_mw = d["selection"]["min_capacity_mw"]
    dup_m = d["snapping"]["duplicate_distance_m"]

    rows: dict[str, dict] = {}
    with open(args.raw / "hydropower-jrc/jrc-hydro-power-plant-database.csv", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if r["country_code"] != args.country:
                continue
            cap = number(r["installed_capacity_MW"])
            if not cap >= min_mw:
                continue
            rows[r["id"]] = {
                "name": r["name"].replace(",", " ").strip(), "kind": KIND.get(r["type"], "run_of_river"),
                "river": "", "source": "jrc", "year": float("nan"), "capacity_mw": cap, "head_m": float("nan"),
                "design_flow_m3s": float("nan"), "diversion": "", "pump_mw": number(r["pumping_MW"], 0.0),
                "storage_m3": number(r["volume_Mm3"], 0.0) * 1e6, "storage_mwh": number(r["storage_capacity_MWh"], 0.0),
                "share": 1.0, "reported_gwh": number(r["avg_annual_generation_GWh"]), "reservoir": "",
                "lat": number(r["lat"]), "lon": number(r["lon"]), "wri": r["WRI"].strip(),
            }
    # Commissioning year: WRI through the JRC link, then OPSD by name.
    if "wri" in sources:
        years = {}
        with open(args.raw / "wri-gppd/global_power_plant_database.csv", encoding="utf-8") as f:
            for r in csv.DictReader(f):
                if r["country"] == ISO3.get(args.country) and r["primary_fuel"] == "Hydro":
                    years[r["gppd_idnr"]] = number(r["commissioning_year"])
        for r in rows.values():
            y = years.get(r["wri"], float("nan"))
            if not math.isnan(y):
                r["year"], r["source"] = int(y), r["source"] + "+wri"
    if "opsd" in sources:
        opsd = collections.defaultdict(list)
        with open(args.raw / "opsd-conventional/conventional_power_plants_EU.csv", encoding="utf-8") as f:
            for r in csv.DictReader(f):
                if r["country"] == args.country and r["energy_source"] == "Hydro":
                    opsd[key(r["name"])].append((number(r["capacity"]), number(r["commissioned"])))
        for r in rows.values():
            if not math.isnan(float(r["year"])):
                continue
            for cap, year in opsd.get(key(r["name"]), []):
                if not math.isnan(year) and abs(cap - r["capacity_mw"]) <= 0.15 * r["capacity_mw"] + 1.0:
                    r["year"], r["source"] = int(year), r["source"] + "+opsd"
                    break

    # Placeholder positions: several plants on one point.
    at_point = collections.Counter((round(r["lat"], 4), round(r["lon"], 4)) for r in rows.values())
    placeholder = {pt for pt, n in at_point.items() if n >= 4}

    national = {}
    if args.overrides and args.overrides.exists():
        national = {o["jrc_id"]: o for o in csv.DictReader(args.overrides.read_text(encoding="utf-8").splitlines())}
    dropped = []
    for cid in list(rows):
        r, o = rows[cid], national.get(cid)
        if o is not None:
            status = o.get("status", "").strip()
            if status.startswith("duplicate_of") or status == "not_austrian":
                dropped.append(f"{cid} {r['name']}: {status}")
                del rows[cid]
                continue
            for k in ("name", "river", "kind", "diversion", "reservoir"):
                if o.get(k, "").strip():
                    r[k] = o[k].strip()
            for k in ("year", "head_m", "design_flow_m3s", "capacity_mw", "pump_mw", "lat", "lon", "reported_gwh"):
                if o.get(k, "").strip():
                    r[k] = number(o[k])
            if o.get("storage_mm3", "").strip():
                r["storage_m3"] = number(o["storage_mm3"]) * 1e6
            if o.get("austrian_share", "").strip():
                r["share"] = number(o["austrian_share"], 1.0)
            r["source"] += "+national"
        if (round(r["lat"], 4), round(r["lon"], 4)) in placeholder and not (o and o.get("lat", "").strip()):
            dropped.append(f"{cid} {r['name']}: placeholder position")
            del rows[cid]
    # Duplicates of the source among the rows the national table does not cover: same capacity
    # within the distance; keep the run-of-river row (or the row the national table confirms).
    ids = sorted(rows, key=lambda i: (i not in national, rows[i]["kind"] != "run_of_river", i))
    for i, a in enumerate(ids):
        if a not in rows:
            continue
        for b in ids[i + 1:]:
            if b in rows and b not in national and abs(rows[a]["capacity_mw"] - rows[b]["capacity_mw"]) < 0.01 * rows[a]["capacity_mw"] + 0.05 \
                    and distance_m(rows[a], rows[b]) < dup_m:
                dropped.append(f"{b} {rows[b]['name']}: duplicate of {a}")
                del rows[b]

    grid = json.loads(args.grid.with_suffix(".json").read_text())
    to_grid = Transformer.from_crs(4326, grid["crs"], always_xy=True)
    x0, dx, _, y0, _, dy = grid["transform"]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    def fmt(v, n):
        return "" if v == "" or math.isnan(float(v)) else f"{float(v):.{n}f}"
    kept = 0
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["id", "name", "kind", "river", "source", "year", "capacity_mw", "head_m", "design_flow_m3s",
                    "diversion", "pump_mw", "storage_m3", "storage_mwh", "share", "reported_gwh", "reservoir", "lon", "lat", "row",
                    "col"])
        for cid, c in sorted(rows.items()):
            gx, gy = to_grid.transform(c["lon"], c["lat"])
            row, col = int((gy - y0) / dy), int((gx - x0) / dx)
            if not (0 <= row < grid["rows"] and 0 <= col < grid["cols"]):
                continue
            w.writerow([cid, c["name"], c["kind"], c["river"], c["source"], fmt(c["year"], 0), fmt(c["capacity_mw"], 3),
                        fmt(c["head_m"], 2), fmt(c["design_flow_m3s"], 3), c["diversion"], fmt(c["pump_mw"], 3),
                        f"{c['storage_m3']:.0f}", f"{c['storage_mwh']:.0f}", f"{c['share']:.2f}", fmt(c["reported_gwh"], 1),
                        c["reservoir"],
                        f"{c['lon']:.5f}", f"{c['lat']:.5f}", row, col])
            kept += 1
    for line in dropped:
        print("dropped", line)
    print(f"{kept} plant candidates of {len(rows)} on the grid ({len(dropped)} dropped) -> {args.out}")
    if args.schemes:
        columns = ["id", "reservoir", "intake_row", "intake_col", "storage_hm3", "catchment_km2", "natural_gwh"]
        out = args.out.parent / "schemes.csv"
        with open(args.schemes, encoding="utf-8") as f, open(out, "w", newline="") as handle:
            w = csv.writer(handle)
            w.writerow(columns)
            n = 0
            for r in csv.DictReader(f):
                row = col = ""
                if r["intake_lat"].strip() and r["intake_lon"].strip():
                    gx, gy = to_grid.transform(float(r["intake_lon"]), float(r["intake_lat"]))
                    row, col = int((gy - y0) / dy), int((gx - x0) / dx)
                w.writerow([r["id"], r["reservoir"].strip(), row, col, r["storage_hm3"].strip(),
                            r["catchment_km2"].strip(), r["natural_gwh"].strip()])
                n += 1
        print(f"{n} plants of the scheme table -> {out}")


if __name__ == "__main__":
    main()
