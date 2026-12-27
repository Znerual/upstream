"""Download population data for Austria into one raw folder.

Sources (all verified CC BY 4.0, see docs/research/population.md):
- GHSL GHS-POP R2023A, 100 m Mollweide (ESRI:54009), epochs 1975-2020 in steps of five
  years: one 1000 km tile (the one covering the Alps east of Salzburg) per epoch. European
  Commission, Joint Research Centre. https://human-settlement.emergency.copernicus.eu/
- Statistik Austria open data (data.statistik.gv.at): resident population of the municipalities
  from the censuses since 1869 (current municipality borders, OGD_f0743_VZ_HIS_GEM_3), annual
  population by municipality, sex and age from 2002 (OGD_bevstandjbab2002_BevStand_<year>),
  and the municipality boundaries (WFS GEODATA, ETRS89 / MGI).

Usage: uv run --project pipeline python -I pipeline/population_download.py OUT_DIR
       [--ghsl-tile R4_C20] [--ghsl-epochs 1975-2020] [--years 2002-2025]
Existing files are skipped, so the script can be rerun after an interruption.
"""

import argparse
import pathlib
import time
import urllib.request

GHSL = (
    "https://jeodpp.jrc.ec.europa.eu/ftp/jrc-opendata/GHSL/GHS_POP_GLOBE_R2023A/"
    "GHS_POP_E{epoch}_GLOBE_R2023A_54009_100/V1-0/tiles/"
    "GHS_POP_E{epoch}_GLOBE_R2023A_54009_100_V1_0_{tile}.zip"
)
OGD = "https://data.statistik.gv.at/data/{name}.csv"
BOUNDARIES = (
    "https://www.statistik.gv.at/gs-open/GEODATA/ows?service=WFS&version=1.0.0&request=GetFeature"
    "&typeName=GEODATA:STATISTIK_AUSTRIA_GEM_{date}&outputFormat=SHAPE-ZIP&format_options=CHARSET:UTF-8"
)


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


def span(text: str) -> range:
    first, last = (int(v) for v in text.split("-"))
    return range(first, last + 1, 1)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out_dir", type=pathlib.Path)
    parser.add_argument("--ghsl-tile", default="R4_C20")
    parser.add_argument("--ghsl-epochs", default="1975-2020")
    parser.add_argument("--years", default="2002-2025")
    parser.add_argument("--boundaries", default="20260101", help="municipality borders date")
    args = parser.parse_args()
    out = args.out_dir
    stat = out / "statistik-austria"

    for name in ("OGD_f0743_VZ_HIS_GEM_3", "OGD_f0743_VZ_HIS_GEM_3_C-H88-0", "OGD_f0743_VZ_HIS_GEM_3_C-GRGEMAKT-0"):
        fetch(OGD.format(name=name), stat / f"{name}.csv")
    for year in span(args.years):
        fetch(OGD.format(name=f"OGD_bevstandjbab2002_BevStand_{year}"), stat / f"bevstand-{year}.csv")
    fetch(BOUNDARIES.format(date=args.boundaries), stat / f"gemeinden-{args.boundaries}.zip", timeout=300)
    for epoch in range(span(args.ghsl_epochs).start, span(args.ghsl_epochs).stop, 5):
        fetch(GHSL.format(epoch=epoch, tile=args.ghsl_tile), out / "ghsl" / f"ghs-pop-{epoch}-{args.ghsl_tile}.zip")


if __name__ == "__main__":
    main()
