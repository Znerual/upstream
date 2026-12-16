"""Hydromorphological survey of the rivers per unit and per water body for the ecology model (format conversion,
spatial join; docs/modules/ecology.md).

Inputs (Umweltbundesamt / BMLUK, NGP 2021, data.gv.at, CC BY 4.0; data/raw/wisa-pressures-ngp2021/SOURCE.txt):
- typologie.gpkg: the river typology (90,828 segments) with the fish region code FISCHREGIO and the water body DETAIL;
- querbauwerke.gpkg: 71,118 transverse structures with FISCHPASSIERBAR (natural obstacles are left out);
- stau.gpkg: impounded reaches; only the type above the significance length of the NGP (longer than 100 m in the
  network above 10 km2, longer than 500 m above 100 km2) counts;
- restwasser.gpkg: residual-flow reaches with their type RW_TYP;
- schwall.gpkg: hydropeaking reaches with the impairment BEEINTRAECHTIGUNG;
- OWK_FliessgewNGP21.gpkg (data/raw/wisa-ecostatus/geometry): the river water bodies, for the unit of each body.

Morphology (bank and bed modification), with `--morphology REGION_TOML` (`[ecology] morphology` and `corridor`):
- the regional hydromorphological survey layers where a province publishes one (Tirol, Salzburg: classes 1 natural
  to 5 piped or dry per section of about 500 m for bank dynamics and bed dynamics, CC BY 4.0; Upper Austria: the
  reaches of very good hydromorphology only, class 1), each sample taking the worse of bank and bed;
- the land cover of the river corridor (CORINE 2018 polygons, Copernicus): every sample looks at the land four
  `CORRIDOR_M` metres away (north, east, south, west), and the shares of artificial surfaces (CLC 1xx) and of arable
  land and permanent crops (CLC 21x, 22x) count as urban and arable corridor length: the floodplain land-use proxies of
  hydromorphological alteration of Grizzetti et al. (2017, Scientific Reports 7, 205; search summary);
- the straightened length: samples of the water body lines whose chord over `SINUOSITY_KM` of river is longer than
  the river length divided by `STRAIGHT_SINUOSITY` (sinuosity below 1.05; class boundary of straight channels,
  estimate).

Catchment, with `--landcover RASTER` (the present land cover of the landcover step, pipeline/ecology_catchment.py): the
share of cropland and of built-up land in the catchment of every water body, carried to its typology samples.

Classes of the surveyed reaches (the QZV Oekologie OG 2010 terms the layers use):
- residual flow RW_TYP: "oekologischer Mindestabfluss (guter Zustand)" good; "Basisabfluss (Fischpassierbarkeit)"
  moderate (the base flow without the dynamic part of section 13 (2) QZV); "minimaler Basisabfluss" poor; "nicht
  ganzjaehrig ... trockenfallen" bad; quantity not assignable or unknown: moderate (estimate);
- hydropeaking BEEINTRAECHTIGUNG: "< 1:3 ... ohne signifikante" good, "1:3 bis 1:5 ... moeglicher signifikanter"
  moderate, "> 1:5 ... sehr signifikanter" poor (section 13 (3) QZV and the NGP 2021 criteria).

Every layer is sampled every `--step` metres; a sample takes the unit of the label grid and, for the pressure
layers, the fish region and water body of the nearest typology segment within `--snap` metres.

Outputs in OUT_DIR:
- reaches.csv (package): unit,river_km,fish_km,fish_region,impounded_km,residual_good_km,residual_moderate_km,
  residual_poor_km,residual_bad_km,peaking_good_km,peaking_moderate_km,peaking_poor_km and, with --morphology,
  morph_1_km .. morph_5_km (surveyed length per class), corridor_km (length with a corridor land cover),
  urban_km, arable_km (corridor length weighted by the urban and arable shares), sinuosity_km (length with a
  sinuosity window), straight_km; with --landcover, catchment_km (length with a known catchment), cropland_upstream_km
  and built_upstream_km (that length weighted by the two shares)
- barriers.csv (package): unit,fish_region,impassable,passable (fish region code of the segment, 0 outside the fish
  regions)
- with --status (validation only, not shipped): waterbodies.csv with the same survey columns per water body plus
  wb,unit (the unit holding most of its length),length_km,area_km2 (catchment of the water body, DETAIL_EZGKM2),
  unit_upstream_km2 (catchment at the outlet of the unit, units.csv),reported (1 to 5, the potential counted as 2 and 3),
  habitat and pollution (the class of the component for hydromorphology and of the component for the general
  physico-chemical conditions, 0 not given),assessment (A measured, B grouped, C provisional),habitat_assessment,
  pollution_assessment,half (0 or 1 by a hash of the river number, the first six digits
  of the water body number, so that a river stays in one half), and waterbody_barriers.csv (wb,fish_region,
  impassable,passable).

Usage: uv run --project pipeline python -I pipeline/ecology_reaches.py PRESSURES_DIR WATERBODIES_GPKG UNITS_DIR OUT_DIR
       [--status STATUS_CSV] [--morphology REGION_TOML] [--landcover RASTER_BIN] [--directions D8_BIN]
       [--step 100] [--snap 50]
"""

import argparse
import csv
import json
import pathlib
import sys
import tomllib
import zlib
from collections import defaultdict

import geopandas as gpd
import numpy as np
import shapely

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import ecology_catchment

RESIDUAL = [("Mindestabfluss (guter Zustand)", "good"), ("Basisabfluss (Fischpassierbarkeit)", "moderate"),
            ("minimaler Basisabfluss", "poor"), ("trockenfallen", "bad")]
PEAKING = [("< 1:3", "good"), ("1:3 bis 1:5", "moderate"), ("> 1:5", "poor")]
SURVEY = ["river_km", "fish_km", "fish_region", "impounded_km", "residual_good_km", "residual_moderate_km",
          "residual_poor_km", "residual_bad_km", "peaking_good_km", "peaking_moderate_km", "peaking_poor_km"]
MORPHOLOGY = ["morph_1_km", "morph_2_km", "morph_3_km", "morph_4_km", "morph_5_km", "corridor_km", "urban_km",
              "arable_km", "sinuosity_km", "straight_km"]
CATCHMENT = ["catchment_km", "cropland_upstream_km", "built_upstream_km"]
# Distance (m) from the river line at which the corridor land cover is read (CORINE maps the river itself as water
# courses where it is wider than 100 m; its minimum mapping unit is 25 ha).
CORRIDOR_M = 100.0
# Window of river length (km) over which the sinuosity is measured, and the sinuosity below which a window counts as
# straight.
SINUOSITY_KM = 1.0
STRAIGHT_SINUOSITY = 1.05
# Snap distance (m) of the regional survey sections to the NGP typology (the provinces digitised on 1:5,000 maps).
MORPH_SNAP_M = 100.0


def morph_class(value) -> int:
    """Class 1 to 5 of a survey text such as "3 - verbaut"; 0 for unassessed or empty."""
    text = str(value).strip()
    return int(text[0]) if text[:1] and text[:1] in "12345" else 0


def straight_flags(lines, step: float) -> tuple:
    """Points every `step` m along the merged parts of `lines` that are at least `SINUOSITY_KM` long, with a flag
    whether the window of `SINUOSITY_KM` centred on the point (clipped at the ends) is straight; returns (row index of
    the line, points, straight flags, piece length km)."""
    idx, pts, flags, km = [], [], [], []
    window = SINUOSITY_KM * 1000.0
    k = round(window / step)
    for i, g in enumerate(lines):
        if g is None or g.is_empty:
            continue
        merged = shapely.line_merge(g)
        parts = list(merged.geoms) if hasattr(merged, "geoms") else [merged]
        for part in parts:
            length = part.length
            if length < window:
                continue
            n = int(length // step)
            if n <= k:
                continue
            q = shapely.line_interpolate_point(part, (np.arange(n) + 0.5) * step)
            xy = shapely.get_coordinates(q)
            lo = np.clip(np.arange(n) - k // 2, 0, n - 1 - k)
            chord = np.hypot(*(xy[lo + k] - xy[lo]).T)
            flags.append(chord * STRAIGHT_SINUOSITY > k * step)
            idx.append(np.full(n, i))
            pts.append(q)
            km.append(np.full(n, step / 1000.0))
    if not idx:
        return np.array([], dtype=np.int64), np.array([]), np.array([], dtype=bool), np.array([])
    return np.concatenate(idx), np.concatenate(pts), np.concatenate(flags), np.concatenate(km)


def residual_class(text: str) -> str:
    for key, cls in RESIDUAL:
        if key in text:
            return cls
    return "moderate"


def peaking_class(text: str) -> str:
    for key, cls in PEAKING:
        if key in text:
            return cls
    return "moderate"


class Labels:
    def __init__(self, units_dir: pathlib.Path):
        meta = json.loads((units_dir / "labels.json").read_text())
        self.crs = meta["crs"]
        self.labels = np.fromfile(units_dir / "labels.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
        self.x0, self.dx, _, self.y0, _, self.dy = meta["transform"]
        self.nodata = meta.get("nodata", 4294967295)

    def units(self, x: np.ndarray, y: np.ndarray) -> np.ndarray:
        """Unit of every point, -1 outside."""
        r = np.floor((y - self.y0) / self.dy).astype(np.int64)
        c = np.floor((x - self.x0) / self.dx).astype(np.int64)
        ok = (r >= 0) & (r < self.labels.shape[0]) & (c >= 0) & (c < self.labels.shape[1])
        out = np.full(len(x), -1, dtype=np.int64)
        v = self.labels[r[ok], c[ok]].astype(np.int64)
        v[v == self.nodata] = -1
        out[ok] = v
        return out


def samples(gdf: gpd.GeoDataFrame, step: float):
    """Points every `step` m along every line: (row index of the feature, point geometry, length km of the piece)."""
    geoms = gdf.geometry.values
    lengths = shapely.length(geoms)
    n = np.maximum(1, np.ceil(lengths / step)).astype(np.int64)
    n[lengths <= 0] = 0
    idx = np.repeat(np.arange(len(gdf)), n)
    k = np.concatenate([np.arange(m) for m in n]) if len(n) else np.array([], dtype=np.int64)
    frac = (k + 0.5) / n[idx]
    merged = shapely.line_merge(geoms[idx])
    pts = shapely.line_interpolate_point(merged, frac, normalized=True)
    piece = lengths[idx] / n[idx] / 1000.0
    return idx, pts, piece


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("pressures", type=pathlib.Path)
    p.add_argument("waterbodies", type=pathlib.Path)
    p.add_argument("units_dir", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--status", type=pathlib.Path)
    p.add_argument("--morphology", type=pathlib.Path, help="region.toml with [ecology] morphology and corridor")
    p.add_argument("--landcover", type=pathlib.Path, help="raster of the landcover step for the upstream shares")
    p.add_argument("--directions", type=pathlib.Path, help="flow directions of the grid (default UNITS/d8.bin)")
    p.add_argument("--step", type=float, default=100.0)
    p.add_argument("--snap", type=float, default=50.0)
    args = p.parse_args()
    grid = Labels(args.units_dir)

    def to_grid(pts):
        g = gpd.GeoSeries(pts, crs="EPSG:31287").to_crs(grid.crs)
        return grid.units(g.x.values, g.y.values)

    # Survey sums per key (unit or water body).
    unit_sum = defaultdict(lambda: defaultdict(float))
    wb_sum = defaultdict(lambda: defaultdict(float))
    unit_region = defaultdict(lambda: defaultdict(float))
    wb_region = defaultdict(lambda: defaultdict(float))

    typ = gpd.read_file(args.pressures / "typologie.gpkg", columns=["FISCHREGIO", "DETAIL"]).to_crs("EPSG:31287")
    typ["region"] = typ["FISCHREGIO"].astype(str).str.strip().replace("", "0").astype(float).astype(int)
    typ["wb"] = typ["DETAIL"].astype(str).str.strip()
    idx, pts, piece = samples(typ, args.step)
    units = to_grid(pts)
    regions = typ["region"].values[idx]
    wbs = typ["wb"].values[idx]
    for u, r, w, km in zip(units, regions, wbs, piece):
        fish = r > 0
        if u >= 0:
            unit_sum[u]["river_km"] += km
            if fish:
                unit_sum[u]["fish_km"] += km
                unit_region[u][r] += km
        wb_sum[w]["river_km"] += km
        if fish:
            wb_sum[w]["fish_km"] += km
            wb_region[w][r] += km
    print(f"typology: {len(typ)} segments, {piece.sum():.0f} km, {piece[regions > 0].sum():.0f} km in fish regions")
    sindex_geoms = typ.geometry.values

    def snap(points):
        """Index of the nearest typology segment within the snap distance, -1 without."""
        tree = shapely.STRtree(sindex_geoms)
        (src, dst), _ = tree.query_nearest(points, max_distance=args.snap, return_distance=True, all_matches=False)
        out = np.full(len(points), -1, dtype=np.int64)
        out[src] = dst
        return out

    # Barriers.
    bar = gpd.read_file(args.pressures / "querbauwerke.gpkg", columns=["FISCHPASSIERBAR", "QE_TYP_TEXT"]).to_crs("EPSG:31287")
    bar = bar[~bar["QE_TYP_TEXT"].astype(str).str.lower().str.contains("nat")]
    bar = bar[bar.geometry.notna()]
    seg = snap(bar.geometry.values)
    bunits = to_grid(bar.geometry.values)
    passable = bar["FISCHPASSIERBAR"].astype(str).str.strip().str.lower().str.startswith("fischpassierbar").values
    unit_bar = defaultdict(lambda: [0, 0])
    wb_bar = defaultdict(lambda: [0, 0])
    for s, u, ok in zip(seg, bunits, passable):
        r = int(typ["region"].values[s]) if s >= 0 else 0
        if u >= 0:
            unit_bar[(u, r)][1 if ok else 0] += 1
        if s >= 0:
            wb_bar[(typ["wb"].values[s], r)][1 if ok else 0] += 1
    print(f"barriers: {len(bar)} without natural obstacles, {int((seg < 0).sum())} not on the typology network "
          f"(counted outside the fish regions)")

    # Reach layers: impoundments, residual flow, hydropeaking.
    def reach_layer(name: str, column: str, classify):
        g = gpd.read_file(args.pressures / name).to_crs("EPSG:31287")
        g = g[g.geometry.notna()].reset_index(drop=True)
        i, q, km = samples(g, args.step)
        s = snap(q)
        uu = to_grid(q)
        labels = [classify(str(v)) for v in g[column].values]
        total = 0.0
        for j, sj, u, k in zip(i, s, uu, km):
            key = labels[j]
            if key is None:
                continue
            total += k
            if u >= 0:
                unit_sum[u][key] += k
            if sj >= 0:
                wb_sum[typ["wb"].values[sj]][key] += k
        print(f"{name}: {len(g)} reaches, {total:.0f} km counted")

    reach_layer("stau.gpkg", "STAU_TYP", lambda t: "impounded_km" if "> 100m" in t else None)
    reach_layer("restwasser.gpkg", "RW_TYP", lambda t: f"residual_{residual_class(t)}_km")
    reach_layer("schwall.gpkg", "BEEINTRAECHTIGUNG", lambda t: f"peaking_{peaking_class(t)}_km")

    columns = list(SURVEY)
    if args.morphology is not None:
        columns += MORPHOLOGY
        morphology(args, typ, pts, piece, units, wbs, to_grid, unit_sum, wb_sum)

    if args.landcover is not None:
        columns += CATCHMENT
        lines = gpd.read_file(args.waterbodies).to_crs(grid.crs)
        upstream_share = ecology_catchment.shares(
            args.units_dir, args.landcover, args.directions or args.units_dir / "d8.bin", lines)
        for u, w, km in zip(units, wbs, piece):
            if w not in upstream_share:
                continue
            crop, built = upstream_share[w]
            for table in ([unit_sum[u]] if u >= 0 else []) + [wb_sum[w]]:
                table["catchment_km"] += km
                table["cropland_upstream_km"] += km * crop
                table["built_upstream_km"] += km * built
        print(f"catchment: land cover above {len(upstream_share)} water bodies")

    def majority(table) -> int:
        return max(table.items(), key=lambda kv: kv[1])[0] if table else 0

    def row(sums, region_table) -> list:
        out = []
        for c in columns:
            if c == "fish_region":
                out.append(majority(region_table))
            else:
                out.append(f"{sums.get(c, 0.0):.3f}")
        return out

    args.out.mkdir(parents=True, exist_ok=True)
    with open(args.out / "reaches.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["unit", *columns])
        for u in sorted(unit_sum):
            w.writerow([u, *row(unit_sum[u], unit_region[u])])
    with open(args.out / "barriers.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["unit", "fish_region", "impassable", "passable"])
        for (u, r) in sorted(unit_bar):
            w.writerow([u, r, *unit_bar[(u, r)]])
    print(f"{len(unit_sum)} units -> {args.out / 'reaches.csv'}")
    if args.status is None:
        return

    # Validation tables per water body.
    status = {}
    with open(args.status, encoding="utf-8") as f:
        for r in csv.DictReader(f):
            code = r["oez_code"].strip().rstrip("*")
            cls = {"1": 1, "2": 2, "3": 3, "4": 4, "5": 5, "22": 2, "33": 3}.get(code)
            if cls is not None:
                parts = [r[k].strip() if r[k].strip() in {"1", "2", "3", "4", "5"} else "0"
                         for k in ("hydromorph_component", "physchem_component")]
                kinds = [r[k].strip() for k in ("oez_assessment_type", "hym_assessment_type", "physchem_assessment_type")]
                status[r["wb_id"].strip()] = [cls, *parts, *kinds]
    bodies = gpd.read_file(args.waterbodies).to_crs("EPSG:31287")
    bodies["wb"] = bodies["PK"].astype(str).str.strip()
    bodies = bodies[bodies.geometry.notna()].reset_index(drop=True)
    with open(args.units_dir / "units.csv") as f:
        upstream = {int(r["unit"]): r["upstream_km2"] for r in csv.DictReader(f)}
    i, q, km = samples(bodies, args.step)
    uu = to_grid(q)
    per = defaultdict(lambda: defaultdict(float))
    for j, u, k in zip(i, uu, km):
        if u >= 0:
            per[bodies["wb"].values[j]][u] += k
    rows = 0
    with open(args.out / "waterbodies.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["wb", "unit", "length_km", "area_km2", "unit_upstream_km2", "reported", "habitat", "pollution",
                    "assessment", "habitat_assessment", "pollution_assessment", "half", *columns])
        for b in bodies.itertuples():
            if b.wb not in status or not per.get(b.wb):
                continue
            unit = majority(per[b.wb])
            half = zlib.crc32(b.wb[:6].encode()) & 1
            length = sum(per[b.wb].values())
            area = float(str(b.DETAIL_EZGKM2).replace(",", ".") or "nan")
            w.writerow([b.wb, unit, f"{length:.3f}", f"{area:.2f}", upstream.get(unit, ""), *status[b.wb], half,
                        *row(wb_sum.get(b.wb, {}), wb_region.get(b.wb, {}))])
            rows += 1
    with open(args.out / "waterbody_barriers.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["wb", "fish_region", "impassable", "passable"])
        for (b, r) in sorted(wb_bar):
            w.writerow([b, r, *wb_bar[(b, r)]])
    print(f"{rows} water bodies with a reported status -> {args.out / 'waterbodies.csv'}")


def morphology(args, typ, pts, piece, units, wbs, to_grid, unit_sum, wb_sum) -> None:
    """Adds the morphology columns (module documentation) to the sums per unit and per water body."""
    root = pathlib.Path(__file__).resolve().parent.parent
    eco = tomllib.loads(args.morphology.read_text()).get("ecology", {})
    # Regional survey sections, snapped to the typology segment within MORPH_SNAP_M.
    tree = shapely.STRtree(typ.geometry.values)
    for layer in eco.get("morphology", []):
        g = gpd.read_file(root / layer["path"]).to_crs("EPSG:31287")
        g = g[g.geometry.notna() & ~g.geometry.is_empty].reset_index(drop=True)
        if "class" in layer:
            cls = np.full(len(g), int(layer["class"]))
        else:
            cls = np.maximum(g[layer["bank"]].map(morph_class).values, g[layer["bed"]].map(morph_class).values)
        i, q, km = samples(g, args.step)
        (src, dst), _ = tree.query_nearest(q, max_distance=MORPH_SNAP_M, return_distance=True, all_matches=False)
        seg = np.full(len(q), -1, dtype=np.int64)
        seg[src] = dst
        uu = to_grid(q)
        counted = 0.0
        for j, sj, u, k in zip(i, seg, uu, km):
            c = cls[j]
            if c <= 0 or sj < 0:
                continue
            counted += k
            key = f"morph_{c}_km"
            if u >= 0:
                unit_sum[u][key] += k
            wb_sum[typ["wb"].values[sj]][key] += k
        print(f"{layer['path']}: {len(g)} sections, {counted:.0f} km on the typology network")
    # Corridor land cover at the typology samples.
    corridor = eco.get("corridor")
    if corridor:
        clc = gpd.read_file(root / corridor).to_crs("EPSG:31287")
        code = clc["CODE_18"].astype(str).str.strip()
        urban = code.str[0].eq("1").values
        arable = code.str[:2].isin(["21", "22"]).values
        ctree = shapely.STRtree(clc.geometry.values)
        xy = shapely.get_coordinates(pts)
        hits_u = np.zeros(len(pts))
        hits_a = np.zeros(len(pts))
        hits = np.zeros(len(pts))
        for dx, dy in ((CORRIDOR_M, 0.0), (-CORRIDOR_M, 0.0), (0.0, CORRIDOR_M), (0.0, -CORRIDOR_M)):
            probe = shapely.points(xy[:, 0] + dx, xy[:, 1] + dy)
            pi, poly = ctree.query(probe, predicate="within")
            hits[pi] += 1.0
            hits_u[pi] += urban[poly]
            hits_a[pi] += arable[poly]
        seen = hits > 0
        share_u = np.where(seen, hits_u / np.maximum(hits, 1.0), 0.0)
        share_a = np.where(seen, hits_a / np.maximum(hits, 1.0), 0.0)
        for u, w, km, ok, su, sa in zip(units, wbs, piece, seen, share_u, share_a):
            if not ok:
                continue
            for table in ([unit_sum[u]] if u >= 0 else []) + [wb_sum[w]]:
                table["corridor_km"] += km
                table["urban_km"] += km * su
                table["arable_km"] += km * sa
        print(f"corridor: {piece[seen].sum():.0f} km with land cover, urban {np.sum(piece * share_u):.0f} km, "
              f"arable {np.sum(piece * share_a):.0f} km")
    # Straightened length along the water body lines (continuous lines; the typology segments are short).
    bodies = gpd.read_file(args.waterbodies).to_crs("EPSG:31287")
    bodies = bodies[bodies.geometry.notna()].reset_index(drop=True)
    names = bodies["PK"].astype(str).str.strip().values
    i, q, flags, km = straight_flags(bodies.geometry.values, args.step)
    uu = to_grid(q) if len(q) else np.array([], dtype=np.int64)
    for j, u, f, k in zip(i, uu, flags, km):
        for table in ([unit_sum[u]] if u >= 0 else []) + [wb_sum[names[j]]]:
            table["sinuosity_km"] += k
            if f:
                table["straight_km"] += k
    print(f"sinuosity: {km.sum():.0f} km of water body lines, {km[flags].sum():.0f} km straight")


if __name__ == "__main__":
    main()
