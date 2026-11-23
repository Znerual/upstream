"""Sum the gross area of INVEKOS parcels per crop-use class (for point checks).

Format conversion only: reads the GeoJSON of invekos_download.py and writes a CSV
`class,area_ha` (commas inside class names become semicolons: the CLI reads plain CSV) that `upstream-cli irrigation point --areas` reads.

Usage: uv run --project pipeline python -I pipeline/invekos_class_areas.py PARCELS.geojson OUT.csv
"""

import argparse
import collections
import csv
import json
import pathlib


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("parcels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    area: dict[str, float] = collections.defaultdict(float)
    for f in json.loads(args.parcels.read_text())["features"]:
        p = f["properties"]
        area[str(p["snar_bezeichnung"]).strip().replace(",", ";")] += float(p["sl_flaeche_brutto_ha"] or 0.0)
    with args.out.open("w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(["class", "area_ha"])
        for name, a in sorted(area.items(), key=lambda kv: -kv[1]):
            w.writerow([name, f"{a:.3f}"])
    print(f"{args.out}: {len(area)} classes, {sum(area.values()):.0f} ha")


if __name__ == "__main__":
    main()
