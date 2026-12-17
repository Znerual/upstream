"""Compares simulated groundwater nitrate with the Austrian groundwater bodies (validation only).

Format conversion, spatial join and scores. Inputs:
  - SIM.csv, the table of `upstream-godot --example river_quality` (gw_n_mg_l, mg N/L, per unit);
  - the text (`pdftotext -layout`) of the Austrian report under the Nitrate Directive 2024, Zusatzband, table 4:
    mean nitrate 2015-2019 of every groundwater body, mg NO3/L (as `pipeline/quality_obs_nitrate_at.py`);
  - the near-surface groundwater bodies of the third river basin plan (Umweltbundesamt, "Oberflaechennahe
    Grundwasserkoerper, NGP", data.gv.at 071880b2-9790-4e8f-9659-a9fe1e36110e, CC BY 4.0), a GeoPackage;
  - the folder of the unit labels.

The simulated value of a body is the mean of its units, weighted by the area they share. A unit has one groundwater
store, so a narrow valley body in a unit of slopes is not resolved: `cover` is the share of those units that lies in
the body (weighted the same way), and the scores take the bodies with `cover` of at least `--cover`. The bodies are
split into halves by a hash of their code, fixed before the first comparison: changes are decided on half 0.

Usage: uv run --project pipeline python -I pipeline/quality_groundwater_at.py SIM.csv REPORT_TXT BODIES_GPKG UNITS_DIR
       [--cover 0.25] [--out BODIES.csv] [--list]
"""

import argparse
import pathlib
import re
import sys
import zlib

import geopandas as gpd
import numpy as np
import pandas as pd
from rasterio.features import rasterize
from rasterio.transform import Affine

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import quality_obs_snap

NITRATE_PER_N = 62.0 / 14.0
ROW = re.compile(r"^\s*(GK\d{6})\s+(.*?)\s{2,}(.*)$")


def table_four(text: str) -> dict[str, tuple[str, float]]:
    """Name and mean nitrate 2015-2019 (mg NO3/L) of every body: the fifth of the six concentrations of a row."""
    rows = {}
    for line in text[text.rindex("Tabelle 4 Nitrat in Grundwasserkörpern"):].splitlines():
        m = ROW.match(line)
        values = re.findall(r"(?<!\S)-?\d+,\d+(?!\S)", m[3]) if m else []
        if len(values) == 8:
            rows[m[1]] = (m[2], float(values[4].replace(",", ".")))
    return rows


def overlap(bodies: gpd.GeoDataFrame, network: quality_obs_snap.Network) -> pd.DataFrame:
    """Cells that body and unit share, and the share of the unit's cells in the body."""
    transform = Affine(network.dx, 0.0, network.x0, 0.0, network.dy, network.y0)
    burnt = rasterize(((g, k + 1) for k, g in enumerate(bodies.geometry)), network.labels.shape, 0, transform=transform,
                      dtype="int32")
    inside = (network.labels != quality_obs_snap.NO_UNIT) & (burnt > 0)
    cells = pd.DataFrame({"body": burnt[inside] - 1, "unit": network.labels[inside]})
    shared = cells.value_counts().rename("cells").reset_index()
    sizes = np.bincount(network.labels[network.labels != quality_obs_snap.NO_UNIT])
    shared["cover"] = shared.cells / sizes[shared.unit]
    shared["code"] = bodies.PK.values[shared.body]
    return shared


def scores(pairs: pd.DataFrame) -> str:
    if len(pairs) < 3:
        return f"{len(pairs):4d}"
    log = np.log(pairs.sim / pairs.obs)
    rank = pairs.sim.rank().corr(pairs.obs.rank())
    return (f"{len(pairs):4d} {pairs.obs.median():6.2f} {pairs.sim.median():6.2f} {np.exp(log.median()):6.2f} "
            f"{log.abs().mean():6.2f} {(log.abs() <= np.log(2.0)).mean():6.2f} {rank:6.2f}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("simulated", type=pathlib.Path)
    parser.add_argument("report", type=pathlib.Path)
    parser.add_argument("bodies", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path)
    parser.add_argument("--cover", type=float, default=0.25)
    parser.add_argument("--out", type=pathlib.Path)
    parser.add_argument("--list", action="store_true", help="prints every resolved body")
    args = parser.parse_args()
    observed = table_four(args.report.read_text(encoding="utf-8"))
    network = quality_obs_snap.Network(args.units)
    bodies = gpd.read_file(args.bodies).to_crs(network.crs).reset_index(drop=True)
    shared = overlap(bodies, network)
    shared["sim"] = shared.unit.map(pd.read_csv(args.simulated).set_index("unit").gw_n_mg_l)
    shared = shared[shared.sim.notna() & shared.code.isin(list(observed))]
    rows = []
    for code, part in shared.groupby("code"):
        name, nitrate = observed[code]
        weight = part.cells / part.cells.sum()
        rows.append([code, name, zlib.crc32(code.encode()) & 1, len(part), float((weight * part.cover).sum()),
                     int(part.unit[part.cells.idxmax()]), nitrate / NITRATE_PER_N,
                     max(float((weight * part.sim).sum()), 1e-2)])
    pairs = pd.DataFrame(rows, columns=["code", "name", "half", "units", "cover", "main_unit", "obs", "sim"])
    pairs = pairs[pairs.obs > 0]
    resolved = pairs[pairs.cover >= args.cover]
    print(f"{len(observed)} bodies in table 4, {len(pairs)} on the units, {len(resolved)} resolved")
    print("mg N/L            number    obs    sim  ratio  |log|  in x2   rank")
    for name, rows in (("half 0", resolved[resolved.half == 0]), ("half 1", resolved[resolved.half == 1]),
                       ("all", resolved), ("not resolved", pairs[pairs.cover < args.cover])):
        print(f"{name:18s}{scores(rows)}")
    if args.list:
        print(resolved.assign(ratio=resolved.sim / resolved.obs).round(2).sort_values("ratio").to_string(index=False))
    if args.out:
        pairs.to_csv(args.out, index=False)


if __name__ == "__main__":
    main()
