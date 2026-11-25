"""Global average water footprint of crops and derived crop products (format conversion).

Input: the text layer (`pdftotext -layout`) of Mekonnen and Hoekstra (2011), The green, blue and grey water footprint of
crops and derived crop products, Hydrol. Earth Syst. Sci. 15, 1577-1600 (CC BY 3.0; data/raw/water-footprint/SOURCE.txt),
Table 3 "Global average water footprint of primary crops and derived crop products, 1996-2005". A row with a FAOSTAT
crop code starts a primary crop; the rows below it without a code are its derived products.

Table 2 ("Global average water footprint of 14 primary crop categories") is added with crop code 0 and the product
"category: <name>", for crops that Table 3 does not list (coffee, cocoa and other stimulants, for example).

Output columns: crop_code,product,green,blue,grey,total (m3 per tonne), one row per product of Table 3 and per category of
Table 2.

Usage: uv run --project pipeline python -I pipeline/water_footprint_table.py TEXT_FILE OUT.csv
"""

import csv
import pathlib
import re
import sys

# Four numbers at the end of a line; a number may carry a thin-space thousands separator ("12 964").
NUM = r"(\d{1,3}(?: \d{3})*|\d+)"
ROW = re.compile(rf"^\s*(?:(\d{{1,4}})\s{{2,}})?(\S.*?\S)\s{{2,}}{NUM}\s+{NUM}\s+{NUM}\s+{NUM}\s*$")


def number(text: str) -> int:
    return int(text.replace(" ", ""))


def main() -> None:
    text, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    lines = text.read_text().splitlines()
    rows, code, inside = [], None, False
    # Table 2: category, green, blue, grey, total, then the caloric columns.
    table2 = False
    cat = re.compile(rf"^\s*([A-Z][A-Za-z ,]+?)\s{{2,}}{NUM}\s+{NUM}\s+{NUM}\s+{NUM}\s")
    for line in lines:
        if line.lstrip().startswith("Table 2."):
            table2 = True
            continue
        if table2 and line.lstrip().startswith("∗ Source"):
            break
        m = cat.match(line) if table2 else None
        if m:
            name, g, b, gr, t = m.groups()
            g, b, gr, t = number(g), number(b), number(gr), number(t)
            if abs(g + b + gr - t) <= 2:
                rows.append((0, f"category: {name.strip()}", g, b, gr, t))
    for line in lines:
        if line.lstrip().startswith("Table 3."):
            inside = True
            continue
        if line.lstrip().startswith("Table 4."):
            break
        if not inside:
            continue
        # Two-column pages: Table 3 fills the page width, the running text never matches four numbers at the end
        # after a product name; skip headers.
        m = ROW.match(line)
        if not m:
            continue
        c, name, g, b, gr, t = m.groups()
        g, b, gr, t = number(g), number(b), number(gr), number(t)
        if abs(g + b + gr - t) > 2:
            continue
        if c:
            code = int(c)
        if code is None:
            continue
        rows.append((code, re.sub(r"\s+", " ", name).replace(" ,", ","), g, b, gr, t))
    out.parent.mkdir(parents=True, exist_ok=True)
    with open(out, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["crop_code", "product", "green", "blue", "grey", "total"])
        w.writerows(rows)
    print(f"{len(rows)} products of {len({r[0] for r in rows})} crops -> {out}")


if __name__ == "__main__":
    main()
