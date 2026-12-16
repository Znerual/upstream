"""Measured river biology of two provinces: how far the reported status can be reproduced at all (validation only;
docs/modules/ecology.md, section 4).

Inputs (Land Oberoesterreich and Land Kaernten, data.gv.at, CC BY 4.0; SOURCE.txt of the folders):
- ooe-biology/EUWRR_NGP15_BIO_UNT_PROGRAMM.shp: samples with the class of the bed animals (MZB_ZUST_K) and of the algae
  and water plants (PHB_ZUST_K);
- ktn-biology/x/Zustandsbewertung_QZV_{MZB,PHB}_2016_2024.txt: the same per survey, tab separated, Latin-1, the
  coordinates in EPSG:31258;
- the river water bodies and the status table of the NGP 2021 (wisa-ecostatus).

Prints two ceilings: the weighted kappa between surveys of the same site in different years (the repeatability of the
class), and between these surveys and the components of the reported status. `--out` writes the surveys with the water
body, the year and the two classes.

Usage: uv run --project pipeline python -I pipeline/ecology_biology_obs.py RAW_DIR [--out CSV]
"""

import argparse
import csv
import io
import pathlib
import sys

import geopandas as gpd
import numpy as np
import pandas as pd

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from ecology_pressure_fit import confusion, kappa  # noqa: E402

# Longest name first: "sehr gut" and "gut" share their end, not their start.
CLASSES = [("sehr gut", 1), ("gut", 2), ("mäßig", 3), ("unbefriedigend", 4), ("schlecht", 5)]
# Farthest water body (m) that a survey point belongs to.
SNAP_M = 150.0


def class_of(text) -> float:
    text = str(text).strip().lower()
    return next((float(c) for name, c in CLASSES if text.startswith(name)), np.nan)


def carinthia(path: pathlib.Path) -> list[list[str]]:
    """Rows of a table of Carinthia (quoted headers with line breaks), filled up to the length of the header."""
    rows = list(csv.reader(io.StringIO(path.read_text(encoding="latin-1")), delimiter="\t"))
    return [r + [""] * (len(rows[0]) - len(r)) for r in rows[1:]]


def surveys(raw: pathlib.Path) -> gpd.GeoDataFrame:
    """One row per survey: source, site, year, mzb, phb and the point."""
    upper = gpd.read_file(raw / "ooe-biology/EUWRR_NGP15_BIO_UNT_PROGRAMM.shp").to_crs("EPSG:31287")
    parts = [gpd.GeoDataFrame({
        "source": "ooe", "site": upper.MESSSTELLE.astype("int64").astype(str),
        "year": pd.to_datetime(upper.UNTERS_DAT).dt.year, "mzb": upper.MZB_ZUST_K.map(class_of),
        "phb": upper.PHB_ZUST_K.map(class_of)}, geometry=upper.geometry, crs="EPSG:31287")]
    for element, column in (("mzb", 8), ("phb", 11)):
        rows = pd.DataFrame(carinthia(raw / f"ktn-biology/x/Zustandsbewertung_QZV_{element.upper()}_2016_2024.txt"))
        x, y = (pd.to_numeric(rows[c], errors="coerce") for c in (3, 4))
        table = gpd.GeoDataFrame({
            "source": "ktn", "site": rows[0], "year": pd.to_datetime(rows[6], format="%d.%m.%Y", errors="coerce").dt.year,
            element: rows[column].map(class_of)}, geometry=gpd.points_from_xy(x, y), crs="EPSG:31258")
        parts.append(table[x.between(3.5e5, 6.5e5) & y.between(1e5, 2.5e5)].to_crs("EPSG:31287"))
    return pd.concat(parts, ignore_index=True)


def agreement(name: str, a: pd.Series, b: pd.Series) -> None:
    a, b = a.to_numpy(int) - 1, b.to_numpy(int) - 1
    print(f"{name:58s} n {len(a):4d}  same class {(a == b).mean():.2f}  kappa {kappa(confusion(a, b, np.ones(len(a)))):.2f}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("--out", type=pathlib.Path)
    args = parser.parse_args()
    bodies = gpd.read_file(args.raw / "wisa-ecostatus/geometry/OWK_FliessgewNGP21.gpkg").to_crs("EPSG:31287")[["PK", "geometry"]]
    table = surveys(args.raw).sjoin_nearest(bodies, max_distance=SNAP_M)
    table = table[~table.index.duplicated()].rename(columns={"PK": "wb"})
    table["wb"] = table.wb.astype(str)
    for element in ("mzb", "phb"):
        seen = table[table[element].notna()].sort_values("year")
        pairs = seen.merge(seen, on=["source", "site"], suffixes=("", "_later"))
        pairs = pairs[pairs.year < pairs.year_later]
        agreement(f"{element}: same site, other year", pairs[element], pairs[f"{element}_later"])
    status = pd.read_csv(args.raw / "wisa-ecostatus/owk_fg_ngp2021_status_joined.csv", dtype=str)
    worst = table.assign(biology=table[["mzb", "phb"]].max(axis=1)).groupby("wb").biology.median().round().dropna()
    for column, kind in (("physchem_component", "physchem_assessment_type"), ("hydromorph_component", "hym_assessment_type")):
        rows = status[(status[kind] == "A") & status.wb_id.isin(worst.index)]
        rows = rows[rows[column].isin(list("12345"))]
        agreement(f"bed animals and plants against NGP {column}", rows.wb_id.map(worst), rows[column].astype(int))
    if args.out:
        table[["source", "site", "wb", "year", "mzb", "phb"]].to_csv(args.out, index=False)


if __name__ == "__main__":
    main()
