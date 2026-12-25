"""Place names and non-residential built-up area on a population grid, for the map sites abroad.

A country package covers units abroad (docs/modules/country.md, 1.1). Their population comes from the
GHS-POP grid like everywhere, but the municipal tables that name the settlements are the country's own,
and the CORINE extract of the industrial sites ends at the border. This script fetches and converts two
open sources that cover every country of the domain; the selection of towns and industrial sites is done
in Rust (`export_sites`, docs/modules/sites.md, Sites abroad).

Sources (licences in docs/verification.md, section 14):
- GeoNames `cities500` (populated places with at least 500 inhabitants, CC BY 4.0, GeoNames,
  https://www.geonames.org): name, position, feature code, country code and population of every place.
- GHSL GHS-BUILT-S R2023A, non-residential built-up surface (`GHS_BUILT_S_NRES`), 100 m Mollweide,
  epochs 1975 to 2020 (European Commission, Joint Research Centre, CC BY 4.0): m2 of built-up surface
  of non-residential use per 100 m cell (industry, commerce, services, public buildings).

Writes into OUT (the population folder of the country, next to the GHS-POP grids):
- places.csv: id (GeoNames id), name, country (ISO 3166 alpha-2), feature (GeoNames feature code),
  population, x, y (metric CRS of the grid): the places of feature class P inside the grid.
- nres-<epoch>.bin: float32, m2 of non-residential built-up surface per grid cell (row by row, the grid's
  order). As for the GHS-POP grids (export_population.py) the 100 m source cell at the centre of a grid
  cell is read and multiplied by the area ratio, so the sum over a block of cells keeps the source total.
- nres.json: grid, epochs and sources.

Usage: uv run --project pipeline python -I pipeline/sites_abroad.py RAW_DIR POPULATION_JSON
         [--tiles R4_C19,R4_C20] [--epochs 1975-2020]
RAW_DIR receives geonames/ and ghsl-built/; POPULATION_JSON is the header of the population grid
(population/population.json); the outputs go next to it. The tiles default to those of the GHS-POP
download in RAW_DIR/population/ghsl. Existing downloads are skipped.
"""

import argparse
import csv
import io
import json
import pathlib
import time
import urllib.request
import zipfile

import numpy as np
import rasterio
from pyproj import Transformer
from rasterio.windows import Window

MOLLWEIDE = "ESRI:54009"
GEONAMES = "https://download.geonames.org/export/dump/cities500.zip"
NRES = (
    "https://jeodpp.jrc.ec.europa.eu/ftp/jrc-opendata/GHSL/GHS_BUILT_S_GLOBE_R2023A/"
    "GHS_BUILT_S_NRES_E{epoch}_GLOBE_R2023A_54009_100/V1-0/tiles/"
    "GHS_BUILT_S_NRES_E{epoch}_GLOBE_R2023A_54009_100_V1_0_{tile}.zip"
)
# Columns of the GeoNames main table (readme.txt of the dump).
GEONAMES_COLUMNS = ["id", "name", "asciiname", "alternatenames", "lat", "lon", "feature_class", "feature",
                    "country", "cc2", "admin1", "admin2", "admin3", "admin4", "population", "elevation",
                    "dem", "timezone", "modified"]


def fetch(url: str, target: pathlib.Path, timeout: int = 900) -> None:
    """Downloads `url` to `target` unless it exists; retries a few times."""
    if target.exists():
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    partial = target.with_suffix(target.suffix + ".part")
    for attempt in range(4):
        try:
            request = urllib.request.Request(url, headers={"User-Agent": "generic-data-fetch/0.1"})
            with urllib.request.urlopen(request, timeout=timeout) as response, open(partial, "wb") as out:
                while block := response.read(1 << 20):
                    out.write(block)
            partial.rename(target)
            print(f"{target.name}: {target.stat().st_size / 1e6:.1f} MB", flush=True)
            return
        except OSError as error:
            print(f"{target.name}: attempt {attempt + 1} failed: {error}", flush=True)
            time.sleep(10 * (attempt + 1))
    raise SystemExit(f"{target.name}: giving up")


def grid_cells(header: dict):
    """Cell-centre coordinates of the grid as two (rows, cols) arrays."""
    x0, dx, _, y0, _, dy = header["transform"]
    cx = x0 + dx * (np.arange(header["cols"]) + 0.5)
    cy = y0 + dy * (np.arange(header["rows"]) + 0.5)
    return np.meshgrid(cx, cy)


def places(archive: pathlib.Path, header: dict, out: pathlib.Path) -> int:
    """Populated places (feature class P) inside the grid, in the grid's CRS."""
    x0, dx, _, y0, _, dy = header["transform"]
    x1, y1 = x0 + dx * header["cols"], y0 + dy * header["rows"]
    to_grid = Transformer.from_crs(4326, header["crs"], always_xy=True)
    rows = []
    with zipfile.ZipFile(archive) as zf:
        name = next(n for n in zf.namelist() if n.endswith(".txt"))
        with zf.open(name) as f:
            for line in io.TextIOWrapper(f, encoding="utf-8"):
                v = dict(zip(GEONAMES_COLUMNS, line.rstrip("\n").split("\t")))
                if v.get("feature_class") != "P":
                    continue
                x, y = to_grid.transform(float(v["lon"]), float(v["lat"]))
                if not (min(x0, x1) <= x <= max(x0, x1) and min(y0, y1) <= y <= max(y0, y1)):
                    continue
                rows.append((int(v["id"]), v["name"].replace(",", " "), v["country"], v["feature"],
                             int(v["population"] or 0), round(x, 1), round(y, 1)))
    with open(out, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["id", "name", "country", "feature", "population", "x", "y"])
        w.writerows(sorted(rows))
    return len(rows)


def nres_grid(archives: list[pathlib.Path], header: dict, sx, sy, cell_area: float) -> np.ndarray:
    """Non-residential surface per grid cell from the tiles of one epoch (tiles do not overlap)."""
    grid = np.zeros(np.shape(sx), dtype="float64")
    for archive in archives:
        with zipfile.ZipFile(archive) as zf:
            tif = next(n for n in zf.namelist() if n.lower().endswith(".tif"))
        with rasterio.open(f"zip://{archive}!/{tif}") as src:
            inv = ~src.transform
            col_f, row_f = inv * (sx, sy)
            ci, ri = np.floor(col_f).astype(np.int64), np.floor(row_f).astype(np.int64)
            share = cell_area / abs(src.transform.a * src.transform.e)
            pad = 2
            win = Window(ci.min() - pad, ri.min() - pad, ci.max() - ci.min() + 1 + 2 * pad,
                         ri.max() - ri.min() + 1 + 2 * pad)
            values = src.read(1, window=win, boundless=True, fill_value=0).astype("float64")
            nodata = src.nodata
        if nodata is not None:
            values[values == nodata] = 0
        values[values < 0] = 0
        grid += values[ri - win.row_off, ci - win.col_off] * share
    return grid


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("population", type=pathlib.Path)
    parser.add_argument("--tiles", help="GHSL tiles, comma separated (default: those of the GHS-POP download)")
    parser.add_argument("--epochs", default="1975-2020")
    args = parser.parse_args()
    header = json.loads(args.population.read_text())
    out = args.population.parent
    first, last = (int(v) for v in args.epochs.split("-"))
    epochs = list(range(first, last + 1, 5))
    if args.tiles:
        tiles = args.tiles.split(",")
    else:
        tiles = sorted({p.stem.split("-")[-1] for p in (args.raw / "population" / "ghsl").glob("ghs-pop-*.zip")})
    if not tiles:
        raise SystemExit("no GHSL tiles: pass --tiles or download GHS-POP first (population_download.py)")

    geonames = args.raw / "geonames" / "cities500.zip"
    fetch(GEONAMES, geonames)
    print(f"places.csv: {places(geonames, header, out / 'places.csv')} places", flush=True)

    sx, sy = Transformer.from_crs(header["crs"], MOLLWEIDE, always_xy=True).transform(*grid_cells(header))
    cell_area = abs(header["transform"][1] * header["transform"][5])
    written = []
    for epoch in epochs:
        archives = []
        for tile in tiles:
            target = args.raw / "ghsl-built" / f"ghs-built-s-nres-{epoch}-{tile}.zip"
            fetch(NRES.format(epoch=epoch, tile=tile), target)
            archives.append(target)
        grid = nres_grid(archives, header, sx, sy, cell_area)
        grid.astype("<f4").tofile(out / f"nres-{epoch}.bin")
        written.append(epoch)
        print(f"{epoch}: {grid.sum() / 1e6:.1f} km2 non-residential built-up surface on the grid", flush=True)
    meta = {
        "rows": header["rows"], "cols": header["cols"], "dtype": "<f4", "transform": header["transform"],
        "crs": header["crs"], "epochs": written, "unit": "m2 per cell",
        "sources": {"nres": "GHS-BUILT-S R2023A NRES (JRC, CC BY 4.0)", "places": "GeoNames cities500 (CC BY 4.0)"},
    }
    (out / "nres.json").write_text(json.dumps(meta, indent=2))


if __name__ == "__main__":
    main()
