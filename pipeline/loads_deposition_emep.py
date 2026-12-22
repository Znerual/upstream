"""Atmospheric nitrogen deposition of every unit from the EMEP MSC-W model: forest and open land.

Format conversion and spatial join only. Input: yearly results of the EMEP MSC-W model on 0.1 degrees (Norwegian
Meteorological Institute, thredds.met.no, reporting 2024, model version rv5.3; NLOD and CC BY 4.0): wet deposition of oxidised
and reduced nitrogen, and the dry deposition to conifers, broadleaves and semi-natural land. Forest is the mean of conifers and
broadleaves, which differ by about 5 % over Austria; open land is semi-natural land. A unit takes the cells under it, weighted
by area. The nitrogen balance of farmland already holds the deposition on it, so the table serves the other land only
(`nutrients.deposition_on_farmland = 0`).

Writes OUT.csv: unit, forest_kg_ha, open_kg_ha (kg N per ha and year, mean of `--years`).

Usage: uv run --project pipeline python -I pipeline/loads_deposition_emep.py RAW_DIR LABELS_PREFIX OUT.csv [--years 2015-2019]
"""

import argparse
import json
import pathlib
import re
import urllib.request

import numpy as np
import pandas as pd
from pyproj import Transformer

URL = ("https://thredds.met.no/thredds/dodsC/data/EMEP/2024_Reporting/"
       "EMEP01_rv5.3_year.{year}met_{year}emis_rep2024.nc.ascii?{query}")
# Centre of the first cell and the cell size of the model grid, degrees.
LON0, LAT0, STEP = -29.95, 30.05, 0.1
WET = ["WDEP_OXN", "WDEP_RDN"]
DRY = {"conifer": ["DDEP_OXN_m2Conif", "DDEP_RDN_m2Conif"], "broadleaf": ["DDEP_OXN_m2Decid", "DDEP_RDN_m2Decid"],
       "open": ["DDEP_OXN_m2Seminat", "DDEP_RDN_m2Seminat"]}
NO_UNIT = 0xFFFFFFFF


def parse_ascii(text: str) -> dict[str, np.ndarray]:
    """The arrays of an OPeNDAP ASCII answer by name (the coordinate copies of a grid are skipped)."""
    out, name, shape, values = {}, None, (), []
    for line in [*text.split("-----\n", 1)[-1].splitlines(), "end[0]"]:
        head = re.fullmatch(r"([\w.]+)((?:\[\d+\])+)", line.strip())
        if head:
            if name and name not in out:
                out[name] = np.array(values, float).reshape(shape)
            full = head[1].split(".")
            name = full[-1] if len(full) == 1 or full[-1] == full[0] else None
            shape, values = tuple(int(n) for n in re.findall(r"\d+", head[2])), []
        elif name and line.strip():
            values += [float(v) for v in re.sub(r"^(\[\d+\])+,", "", line.strip()).split(",")]
    return out


def deposition(raw: pathlib.Path, year: int, box: tuple[int, int, int, int]) -> dict[str, np.ndarray]:
    """Deposition of a year on the cells `(row0, row1, col0, col1)` (both ends included), kg N per ha."""
    row0, row1, col0, col1 = box
    path = raw / f"deposition-{year}-{row0}-{row1}-{col0}-{col1}.txt"
    if not path.exists():
        cells = f"%5B0%5D%5B{row0}:1:{row1}%5D%5B{col0}:1:{col1}%5D"
        names = [*WET, *(n for group in DRY.values() for n in group)]
        query = ",".join([f"lat%5B{row0}:1:{row1}%5D", f"lon%5B{col0}:1:{col1}%5D", *(f"{n}.{n}{cells}" for n in names)])
        with urllib.request.urlopen(URL.format(year=year, query=query), timeout=300) as r:
            text = r.read().decode()
        raw.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    data = parse_ascii(path.read_text())
    if abs(data["lat"][0] - (LAT0 + STEP * row0)) > 0.01 or abs(data["lon"][0] - (LON0 + STEP * col0)) > 0.01:
        raise SystemExit(f"{path}: not on the expected grid")
    # mg N per m2 are 0.01 kg N per ha.
    wet = sum(data[n].squeeze(0) for n in WET)
    return {k: 0.01 * (wet + sum(data[n].squeeze(0) for n in group)) for k, group in DRY.items()}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("raw", "labels", "out"):
        parser.add_argument(name, type=pathlib.Path)
    parser.add_argument("--years", default="2015-2019")
    args = parser.parse_args()
    first, last = (int(y) for y in args.years.split("-"))

    header = json.loads(args.labels.with_suffix(".json").read_text())
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
    rows, cols = np.nonzero(labels != NO_UNIT)
    unit = labels[rows, cols]
    x0, dx, _, y0, _, dy = header["transform"]
    lon, lat = Transformer.from_crs(header["crs"], "EPSG:4326", always_xy=True).transform(
        x0 + dx * (cols + 0.5), y0 + dy * (rows + 0.5))
    row = np.rint((np.asarray(lat) - LAT0) / STEP).astype(int)
    col = np.rint((np.asarray(lon) - LON0) / STEP).astype(int)
    box = int(row.min()), int(row.max()), int(col.min()), int(col.max())
    years = [deposition(args.raw, y, box) for y in range(first, last + 1)]
    mean = {k: np.mean([y[k] for y in years], axis=0)[row - box[0], col - box[2]] for k in DRY}
    units = int(unit.max()) + 1
    cells = np.bincount(unit, minlength=units)
    of_unit = {k: np.bincount(unit, v, minlength=units) / np.maximum(cells, 1) for k, v in mean.items()}
    table = pd.DataFrame({"unit": range(units), "forest_kg_ha": ((of_unit["conifer"] + of_unit["broadleaf"]) / 2).round(2),
                          "open_kg_ha": of_unit["open"].round(2)})
    args.out.parent.mkdir(parents=True, exist_ok=True)
    table.to_csv(args.out, index=False)
    for name in ("forest_kg_ha", "open_kg_ha"):
        print(f"{name}: {np.percentile(table[name], [10, 50, 90]).round(1)} (10, 50, 90 % of {units} units), {first} to {last}")


if __name__ == "__main__":
    main()
