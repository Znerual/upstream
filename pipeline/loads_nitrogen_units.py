"""Nitrogen of every unit: livestock manure per hectare of farmland, the balance of its country and the mean slope.

Format conversion and spatial join only; the regional surplus and the interflow share are computed in Rust
(`quality::sources::regional_surplus_factor`, `interflow_share`). Inputs, the first two CC BY 4.0:
  - Gridded Livestock of the World 4, reference year 2020 (FAO, data.apps.fao.org/catalog
    9d1e149b-d63f-4213-978b-317a8eb42d02): heads per km2 of cattle, pigs, chickens, sheep and goats on 5 arc minutes
    (about 10 km), dasymetric, the same method in every country of the domain;
  - Eurostat aei_pr_gnb (gross nutrient balance, Commission Decision 2011/833/EU): balance, manure by species and utilised
    agricultural area of every country, means of `--years`;
  - the WorldCover codes on the grid of the units (cropland 40, grassland 30 are the farmland of the model).
Natural Earth (public domain) gives the countries of the livestock cells, the elevation raster on the grid of the units
the mean slope, on blocks of about 200 m, so that networks of any cell size compare.

The manure nitrogen of a head is the national manure of its species over the national heads of the grid, so that the
grid holds the manure of the balance. In a grid cell the manure lies on the cell's farmland, at most `--cap` kg N per
hectare (the limit of the Nitrates Directive, 91/676/EEC, annex III; more is carried away); a unit takes the mean over its farmland.

Writes OUT.csv: unit, country, manure_kg_ha, country_manure_kg_ha, country_surplus_kg_ha (kg N per ha and year), slope_pct.

Usage: uv run --project pipeline python -I pipeline/loads_nitrogen_units.py LIVESTOCK_DIR EUROSTAT_DIR COUNTRIES_SHP
       LABELS_PREFIX WORLDCOVER_PREFIX DEM_PREFIX OUT.csv (--owners OWNERS.csv | --geo AT) [--years 2015-2019] [--cap 170]
"""

import argparse
import json
import pathlib
import urllib.request

import geopandas as gpd
import numpy as np
import pandas as pd
import rasterio
from pyproj import Transformer
from rasterio.features import rasterize

API = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/aei_pr_gnb?geo={geo}&format=JSON&lang=en"
GRID = "https://storage.googleapis.com/fao-gismgr-glw4-2020-data/DATA/GLW4-2020/MAPSET/D-DA/GLW4-2020.D-DA.{species}.tif"
# Species of the livestock grid and their manure item in the nutrient balance.
MANURE = {"I_MNR_PCT": ["CTL"], "I_MNR_PPG": ["PGS"], "I_MNR_PPL": ["CHK"], "I_MNR_PSP": ["SHP", "GTS"]}
# Country codes of the owners table (ISO 3166 alpha-3) as Eurostat writes them. Liechtenstein takes Switzerland.
EUROSTAT = {"AUT": "AT", "CZE": "CZ", "DEU": "DE", "SVK": "SK", "HUN": "HU", "SVN": "SI", "ITA": "IT", "CHE": "CH",
            "LIE": "CH", "POL": "PL"}
FARMLAND = (30, 40)
NO_UNIT = 0xFFFFFFFF


def fetch(url: str, path: pathlib.Path) -> pathlib.Path:
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(url, timeout=120) as r:
            path.write_bytes(r.read())
    return path


def balance(path: pathlib.Path, years: range) -> dict[str, float]:
    """Mean nitrogen items of a country over the years that have a value."""
    d = json.loads(path.read_text())
    index = {k: d["dimension"][k]["category"]["index"] for k in d["id"]}

    def value(item: str, year: int):
        place = {"nutrient": index["nutrient"]["N"], "indic_ag": index["indic_ag"][item], "time": index["time"].get(str(year))}
        if place["time"] is None:
            return None
        flat = 0
        for k, n in zip(d["id"], d["size"]):
            flat = flat * n + place.get(k, 0)
        return d["value"].get(str(flat))

    out = {}
    for item in ["BAL_UAA", "UAA", *MANURE]:
        found = [v for v in (value(item, y) for y in years) if v is not None]
        if not found:
            raise SystemExit(f"{path}: no value of {item}")
        out[item] = float(np.mean(found))
    return out


def raster(prefix: pathlib.Path, like: dict) -> np.ndarray:
    """The raster PREFIX.bin/.json, which must lie on the grid of the labels."""
    header = json.loads(prefix.with_suffix(".json").read_text())
    if any(header[k] != like[k] for k in ("rows", "cols", "transform")):
        raise SystemExit(f"{prefix} is not on the grid of the labels")
    return np.fromfile(prefix.with_suffix(".bin"), dtype=header.get("dtype", "uint8")).reshape(like["rows"], like["cols"])


def slope_pct(elevation: np.ndarray, cell_m: float, block_m: float = 200.0) -> np.ndarray:
    """Slope in percent of every cell: that of its block of about `block_m` (not finite without elevation)."""
    k = max(round(block_m / cell_m), 1)
    rows, cols = (-(-n // k) for n in elevation.shape)
    padded = np.full((rows * k, cols * k), np.nan)
    padded[: elevation.shape[0], : elevation.shape[1]] = elevation
    blocks = padded.reshape(rows, k, cols, k)
    known = np.isfinite(blocks).sum(axis=(1, 3))
    mean = np.where(known > 0, np.nansum(blocks, axis=(1, 3)) / np.maximum(known, 1), np.nan)
    down, right = np.gradient(mean, k * cell_m)
    slope = 100.0 * np.hypot(down, right)
    return np.repeat(np.repeat(slope, k, axis=0), k, axis=1)[: elevation.shape[0], : elevation.shape[1]]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("livestock", "eurostat", "countries", "labels", "worldcover", "dem", "out"):
        parser.add_argument(name, type=pathlib.Path)
    parser.add_argument("--owners", type=pathlib.Path, help="unit,owner (ISO alpha-3) of the units")
    parser.add_argument("--geo", default="AT", help="country of every unit without --owners")
    parser.add_argument("--years", default="2015-2019")
    parser.add_argument("--cap", type=float, default=170.0)
    args = parser.parse_args()
    first, last = (int(y) for y in args.years.split("-"))

    header = json.loads(args.labels.with_suffix(".json").read_text())
    shape = header["rows"], header["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(shape)
    codes = raster(args.worldcover, header)
    inside = labels != NO_UNIT
    farmland = np.isin(codes, FARMLAND)[inside]
    unit = labels[inside]
    units = int(unit.max()) + 1
    if args.owners:
        owners = pd.read_csv(args.owners).set_index("unit").owner.map(EUROSTAT)
        country = owners.reindex(range(units)).fillna(args.geo)
    else:
        country = pd.Series(args.geo, index=range(units))

    # Manure nitrogen of every livestock cell, kg N per km2 and year.
    heads = {}
    for species in (s for group in MANURE.values() for s in group):
        with rasterio.open(fetch(GRID.format(species=species), args.livestock / f"{species}.tif")) as source:
            grid, transform = source.read(1).astype(float), source.transform
        heads[species] = np.where(np.isfinite(grid) & (grid > 0), grid, 0.0)
    lat = transform.f + transform.e * (np.arange(grid.shape[0]) + 0.5)
    cell_km2 = (111.195 * abs(transform.e)) ** 2 * np.cos(np.radians(lat))[:, None]
    shapes = gpd.read_file(args.countries)
    national = {}
    density = np.zeros(grid.shape)
    for geo in sorted(country.unique()):
        items = balance(fetch(API.format(geo=geo), args.eurostat / f"aei_pr_gnb-{geo}.json"), range(first, last + 1))
        national[geo] = items
        outline = shapes[shapes.ISO_A2_EH == geo]
        own = rasterize(outline.geometry, grid.shape, 0, transform=transform, default_value=1, dtype="uint8") == 1
        line = [f"{geo}: balance {items['BAL_UAA']:.1f} kg N/ha, farmland {items['UAA']:.0f} kha"]
        for item, group in MANURE.items():
            total = sum((heads[s] * cell_km2)[own].sum() for s in group)
            per_head = items[item] * 1000.0 / total
            density[own] += per_head * sum(heads[s] for s in group)[own]
            line.append(f"{'+'.join(group)} {total / 1e3:.0f} k heads at {per_head:.1f} kg N")
        items["manure"] = sum(items[i] for i in MANURE) / items["UAA"]
        print(", ".join(line) + f", manure {items['manure']:.1f} kg N/ha")

    # Manure on the farmland of every livestock cell, then the mean over the farmland of every unit.
    x0, dx, _, y0, _, dy = header["transform"]
    rows, cols = np.nonzero(inside)
    lon, lat = Transformer.from_crs(header["crs"], "EPSG:4326", always_xy=True).transform(
        x0 + dx * (cols + 0.5), y0 + dy * (rows + 0.5))
    cell = (np.floor((np.asarray(lat) - transform.f) / transform.e).astype(np.int64) * grid.shape[1]
            + np.floor((np.asarray(lon) - transform.c) / transform.a).astype(np.int64))
    _, cell_index = np.unique(cell, return_inverse=True)
    share = np.bincount(cell_index, farmland) / np.bincount(cell_index)
    own_density = density.ravel()[cell]
    on_farmland = np.minimum(own_density / 100.0 / np.maximum(share[cell_index], 1e-3), args.cap)
    farm_cells = np.bincount(unit, farmland, minlength=units)
    manure = np.bincount(unit, farmland * on_farmland, minlength=units) / np.maximum(farm_cells, 1.0)
    steep = slope_pct(raster(args.dem, header).astype(float), abs(header["transform"][1]))[inside]
    sloped = np.isfinite(steep)
    slope = (np.bincount(unit[sloped], steep[sloped], minlength=units)
             / np.maximum(np.bincount(unit[sloped], minlength=units), 1))
    table = pd.DataFrame({"unit": range(units), "country": country.values, "manure_kg_ha": manure.round(2),
                          "country_manure_kg_ha": [round(national[g]["manure"], 2) for g in country],
                          "country_surplus_kg_ha": [round(national[g]["BAL_UAA"], 2) for g in country],
                          "slope_pct": slope.round(1)})
    args.out.parent.mkdir(parents=True, exist_ok=True)
    table.to_csv(args.out, index=False)
    weight = farm_cells / farm_cells.sum()
    print(f"{units} units, manure {np.percentile(manure, [10, 50, 90]).round(1)} kg N/ha (10, 50, 90 %), mean over the farmland "
          f"{(weight * manure).sum():.1f}")
    for geo, part in table.groupby("country"):
        w = farm_cells[part.unit]
        print(f"  {geo}: {len(part)} units, farmland {w.sum() * abs(dx * dy) / 1e7:.0f} kha, manure "
              f"{(w * part.manure_kg_ha).sum() / max(w.sum(), 1):.1f} kg N/ha")


if __name__ == "__main__":
    main()
