"""Rough map of a continent drawn around the basin: coast, seas, lakes, large rivers, borders and names.

The game shows the land outside its package as a quiet ink sheet (`frontend/scripts/continent.gd`). This script writes
that sheet once per continent into `regions/common/continents/`, committed and shipped with the region tables; every package
whose map has the same reference system can be laid on it. It is a drawing: nothing here enters the simulation.

Source: Natural Earth 1:10 million (public domain, naturalearthdata.com), simplified to `--tolerance` metres:
- countries, in the German point of view of Natural Earth (`ne_10m_admin_0_countries_deu`), today's borders for every year
  of a campaign;
- cities (`ne_10m_populated_places`);
- rivers (`ne_10m_rivers_lake_centerlines`, `ne_10m_rivers_europe`), lakes (`ne_10m_lakes`), names of the seas
  (`ne_10m_geography_marine_polys`).

Output:
- `<name>.json`: `crs`, `box_km` [west, south, east, north], `lines` (`kind` "coast", "border" with `countries`, or "river" with
  `rank`, 0 the largest; `points` in km, x east, y north) and `labels` (`kind` "country" with `iso3`, "sea", "city" or "river", `en`, `de`,
  `at` in km, `rank`);
- `<name>-water.png`: 8-bit signed distance to the shore of the sea and of lakes above `--lake-km2` on a grid of `--texel` metres,
  north up: 128 at the shore, one step `step_km` km, larger values in the water.

Usage: uv run --project pipeline python -I pipeline/continent_map.py [--raw data/raw/naturalearth] [--out regions/common/continents]
"""

import argparse
import json
import pathlib
import warnings

import numpy as np
import pyogrio
import rasterio
import rasterio.features
import shapely
from affine import Affine
from scipy.ndimage import distance_transform_edt

CRS = "EPSG:3035"
# Europe with the Atlantic coast, Iceland, the Maghreb coast and the Black Sea (m, EPSG:3035).
BOX_M = (2_450_000, 1_200_000, 7_350_000, 5_450_000)
SOURCE = "Natural Earth 1:10m (public domain), naturalearthdata.com"
# Islands smaller than this are left out (km2).
ISLAND_KM2 = 120.0
# Largest `scalerank` of the rivers that are drawn (Natural Earth, 0 the largest).
RIVER_RANK = 9
# River pieces shorter than this are left out (km).
RIVER_KM = 25.0
# Countries below this visible area get no name (km2).
NAME_KM2 = 8_000.0
STEP_KM = 1.0
# Shorter names than those of Natural Earth, as the game writes them.
SHORT = {"Czech Republic": "Czechia", "Republik Zypern": "Zypern", "Republik Moldau": "Moldau",
         "Vereinigtes Königreich": "Großbritannien"}
# Largest `scalerank` of the rivers that are named, and the distance between two names of one river (km).
RIVER_NAME_RANK = 6
RIVER_NAME_KM = 450.0
# Cities by `scalerank` of Natural Earth (0 the largest): rank 0 up to the first limit, 1 to the second, 2 to the third.
CITY_RANKS = (1, 3, 6)
# Cities of one rank keep this distance (km), the larger first.
CITY_GAP_KM = (150.0, 70.0, 30.0)
# Seas that are named, by their English name in Natural Earth, with a rank (0 the largest).
SEAS = {"North Sea": 0, "Baltic Sea": 0, "Norwegian Sea": 0, "Black Sea": 0, "Adriatic Sea": 1, "Tyrrhenian Sea": 1,
        "Ionian Sea": 1, "Aegean Sea": 1, "Bay of Biscay": 1, "Balearic Sea": 1}


def layer(raw: pathlib.Path, name: str, columns: list):
    path = raw / name / f"{name}.shp"
    if not path.exists():
        raise SystemExit(f"{path} is missing: run pipeline/raw_fetch.py for the folder naturalearth")
    # A generous frame in degrees first: the projection is not defined far from Europe.
    frame = pyogrio.read_dataframe(path, bbox=(-45, 20, 75, 78), encoding="UTF-8")
    frame.columns = [c if c == "geometry" else c.lower() for c in frame.columns]
    frame = frame[[*columns, "geometry"]]
    frame["geometry"] = shapely.intersection(shapely.make_valid(frame.geometry.values), shapely.box(-45, 20, 75, 78))
    return frame[~frame.geometry.is_empty].to_crs(CRS)


def line_parts(geometry) -> list:
    """The line parts of a geometry, merged where they join."""
    parts = [g for g in shapely.get_parts(geometry) if g.geom_type in ("LineString", "LinearRing", "MultiLineString")]
    if not parts:
        return []
    merged = shapely.line_merge(shapely.union_all([shapely.LineString(p.coords) if p.geom_type == "LinearRing" else p for p in parts]))
    return [p for p in shapely.get_parts(merged) if p.length > 0]


def points(line) -> list:
    return [[round(x / 1000, 1), round(y / 1000, 1)] for x, y in line.coords]


def polygons(geometry) -> list:
    return [g for g in shapely.get_parts(shapely.get_parts(geometry)) if g.geom_type == "Polygon"]


def label_point(geometry) -> list:
    """A point well inside the largest visible part."""
    largest = max(polygons(geometry), key=lambda p: p.area)
    p = shapely.maximum_inscribed_circle(largest, tolerance=5_000).coords[0]
    return [round(p[0] / 1000), round(p[1] / 1000)]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--raw", type=pathlib.Path, default=pathlib.Path("data/raw/naturalearth"))
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("regions/common/continents"))
    parser.add_argument("--name", default="europe")
    parser.add_argument("--tolerance", type=float, default=5000.0, help="simplification of the lines, m")
    parser.add_argument("--texel", type=float, default=2500.0, help="texel of the water raster, m")
    parser.add_argument("--lake-km2", type=float, default=500.0, help="smallest lake")
    args = parser.parse_args()
    box = shapely.box(*BOX_M)
    margin = box.buffer(50_000)

    countries = layer(args.raw, "ne_10m_admin_0_countries_deu", ["adm0_a3", "name_en", "name_de"])
    countries = countries[countries.intersects(margin)].dissolve("adm0_a3", as_index=False)
    shapes = shapely.coverage_simplify(shapely.make_valid(countries.geometry.values), args.tolerance)
    shapes = [shapely.union_all([p for p in polygons(shapely.make_valid(g)) if p.area >= ISLAND_KM2 * 1e6]) for g in shapes]
    land = shapely.union_all([shapely.buffer(g, 1.0) for g in shapes if not g.is_empty])

    lines = []
    for line in line_parts(shapely.intersection(land.boundary, box)):
        lines.append({"kind": "coast", "points": points(line)})
    codes = list(countries["adm0_a3"])
    for i, a in enumerate(shapes):
        for j in range(i + 1, len(shapes)):
            if a.is_empty or shapes[j].is_empty or not a.intersects(shapes[j]):
                continue
            shared = shapely.intersection(shapely.intersection(a.boundary, shapes[j].boundary), box)
            for line in line_parts(shared):
                lines.append({"kind": "border", "countries": sorted([codes[i], codes[j]]), "points": points(line)})

    labels = []
    for name in ("ne_10m_rivers_lake_centerlines", "ne_10m_rivers_europe"):
        rivers = layer(args.raw, name, ["scalerank", "featurecla", "name_en", "name_de"])
        rivers = rivers[(rivers["scalerank"] <= RIVER_RANK) & rivers["featurecla"].str.startswith("River")]
        for rank, group in rivers.groupby("scalerank"):
            for line in line_parts(shapely.intersection(shapely.union_all(group.geometry.values), box)):
                if line.length >= RIVER_KM * 1000:
                    lines.append({"kind": "river", "rank": int(rank), "points": points(line.simplify(args.tolerance / 8))})

        named = rivers[(rivers["scalerank"] <= RIVER_NAME_RANK) & rivers["name_en"].notna()]
        for river, group in named.groupby("name_en"):
            line = max(line_parts(shapely.intersection(shapely.union_all(group.geometry.values), box.buffer(-60_000))),
                       key=lambda p: p.length, default=None)
            if line is None or line.length < 150_000:
                continue
            count = max(1, round(line.length / 1000 / RIVER_NAME_KM))
            german = group["name_de"].dropna()
            for k in range(count):
                p = line.interpolate((k + 0.5) / count, normalized=True)
                labels.append({"kind": "river", "en": river, "de": german.iloc[0] if len(german) else river,
                               "at": [round(p.x / 1000, 1), round(p.y / 1000, 1)], "rank": 1 if group["scalerank"].min() <= 4 else 2})

    lakes = layer(args.raw, "ne_10m_lakes", ["featurecla"])
    lakes = lakes[lakes["featurecla"] == "Lake"]
    lakes = [p for g in lakes.geometry for p in polygons(g) if p.area >= args.lake_km2 * 1e6 and p.intersects(box)]
    for lake in lakes:
        for line in line_parts(shapely.intersection(lake.simplify(args.tolerance / 2).boundary, box)):
            lines.append({"kind": "coast", "points": points(line)})

    # Signed distance to the shore, sampled at texel centres.
    width, height = round((BOX_M[2] - BOX_M[0]) / args.texel), round((BOX_M[3] - BOX_M[1]) / args.texel)
    fine = 4
    transform = Affine(args.texel / fine, 0, BOX_M[0], 0, -args.texel / fine, BOX_M[3])
    dry = rasterio.features.rasterize([(land, 1)], out_shape=(height * fine, width * fine), transform=transform)
    if lakes:
        dry[rasterio.features.rasterize([(p, 1) for p in lakes], out_shape=dry.shape, transform=transform) == 1] = 0
    pixel_km = args.texel / fine / 1000
    signed = (distance_transform_edt(dry == 0) - distance_transform_edt(dry == 1)) * pixel_km
    signed = signed.reshape(height, fine, width, fine).mean(axis=(1, 3))
    water = np.clip(np.round(128 + signed / STEP_KM), 0, 255).astype(np.uint8)

    for code, en, de, geometry in zip(codes, countries["name_en"], countries["name_de"], shapes):
        seen = shapely.intersection(geometry, box.buffer(-60_000))
        area = seen.area / 1e6
        if area < NAME_KM2:
            continue
        rank = 0 if area > 200_000 else 1 if area > 60_000 else 2
        labels.append({"kind": "country", "iso3": code, "en": SHORT.get(en, en), "de": SHORT.get(de, de), "at": label_point(seen), "rank": rank})
    seas = layer(args.raw, "ne_10m_geography_marine_polys", ["name_en", "name_de"])
    for name, rank in SEAS.items():
        found = seas[seas["name_en"].str.lower() == name.lower()]
        if found.empty:
            print(f"continent: no sea {name!r} in Natural Earth")
            continue
        seen = shapely.intersection(shapely.union_all(found.geometry.values), box.buffer(-60_000))
        labels.append({"kind": "sea", "en": name, "de": found["name_de"].iloc[0], "at": label_point(seen), "rank": rank})

    places = layer(args.raw, "ne_10m_populated_places", ["name_en", "name_de", "name", "scalerank", "pop_max"])
    places = places[places["scalerank"] <= CITY_RANKS[-1]].sort_values(["scalerank", "pop_max"], ascending=[True, False])
    kept = []
    for place in places.itertuples():
        p = place.geometry
        if not box.buffer(-100_000).contains(p):
            continue
        rank = next(k for k, limit in enumerate(CITY_RANKS) if place.scalerank <= limit)
        if any(p.distance(q) < CITY_GAP_KM[rank] * 1000 for q in kept):
            continue
        kept.append(p)
        en = place.name_en or place.name
        labels.append({"kind": "city", "en": en, "de": place.name_de or en, "at": [round(p.x / 1000, 1), round(p.y / 1000, 1)], "rank": rank})

    args.out.mkdir(parents=True, exist_ok=True)
    result = {"format": 1, "crs": CRS, "source": SOURCE, "box_km": [v / 1000 for v in BOX_M], "texel_km": args.texel / 1000,
              "step_km": STEP_KM, "lines": lines, "labels": labels}
    target = args.out / f"{args.name}.json"
    target.write_text(json.dumps(result, separators=(",", ":"), ensure_ascii=False) + "\n")
    warnings.simplefilter("ignore", rasterio.errors.NotGeoreferencedWarning)
    with rasterio.open(args.out / f"{args.name}-water.png", "w", driver="PNG", width=width, height=height, count=1, dtype="uint8",
                       ZLEVEL=9) as image:
        image.write(water, 1)
    count = {k: sum(1 for x in lines if x["kind"] == k) for k in ("coast", "border", "river")}
    print(f"continent {args.name}: {count}, {sum(len(x['points']) for x in lines)} points, {len(labels)} names, {target.stat().st_size / 1e3:.0f} kB, "
          f"water {width} x {height}, {(args.out / f'{args.name}-water.png').stat().st_size / 1e3:.0f} kB")


if __name__ == "__main__":
    main()
