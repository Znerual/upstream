"""Food production, trade and virtual water of a country by product group and year (format conversion, aggregation).

Inputs:
- FAOSTAT bulk files of Europe (data/raw/faostat, CC BY 4.0, FAO statistical database terms; SOURCE.txt): crops and
  livestock production (QCL: production t, area harvested ha) and trade (TCL: import and export quantity t, import and
  export value 1000 USD), filtered to the country's FAOSTAT area code (Austria 11), item by item (the FAOSTAT aggregates,
  item codes from 1700 on, are left out).
- The global average water footprint per tonne (green, blue, grey) of Mekonnen and Hoekstra (2011), Tables 2 and 3
  (pipeline/water_footprint_table.py, CC BY 3.0).

Product groups follow the FAOSTAT commodity code ranges (FAO, Definition and classification of commodities): cereals
15-113 (maize 56-68 apart), roots and tubers 116-151, sugar 155-175, pulses 176-211 and oil crops 236-339 together,
nuts 216-235, vegetables 358-463, fruit 486-630 (citrus and tropical fruit apart), beverages 631-634, stimulants and
spices 656-723, livestock products 866-1182. Fibres, tobacco, rubber, feed and fodder (767-865) are left out. Beer (51),
malt (49), wine (564) and the processed foods 1225-1275 count as "beverages and other".

Water footprint of an item: its Table 3 row when the item is a primary crop of the table; the derived product of Table 3
named in DERIVED; rapeseed oil from the text of the article (4300 m3/t, split like rapeseed) and rapeseed cake as 0.6 of
rapeseed (estimate, between the soy and sunflower cakes of Table 3); sugary non-alcoholic beverages as a tenth of refined
sugar (estimate: about 10 % sugar); other items the Table 2 average of their crop category per tonne of product; items
without any (livestock products, food preparations without a category) carry none and are reported as unmapped.

Output (one row per year and group): year,group,production_t,production_trend_t,area_ha,import_t,export_t,import_kusd,
export_kusd,vw_production_green_m3,vw_production_blue_m3,vw_production_grey_m3,vw_import_green_m3,vw_import_blue_m3,
vw_import_grey_m3,vw_export_green_m3,vw_export_blue_m3,vw_export_grey_m3,unmapped_import_t,unmapped_export_t.
production_trend_t is the centred five-year mean of the production (three or four years at the ends).

Usage: uv run --project pipeline python -I pipeline/food_trade.py FAOSTAT_DIR WATER_FOOTPRINT_CSV OUT.csv [--area 11]
"""

import argparse
import csv
import io
import pathlib
import zipfile
from collections import defaultdict

GROUPS = ["cereals", "maize", "oil_protein", "sugar", "potatoes", "vegetables", "fruit", "tropical",
          "beverages_other", "animal"]
TROPICAL_FRUIT = {486, 489, 490, 491, 492, 495, 496, 497, 498, 499, 507, 512, 513, 567, 568, 569, 571, 572, 574, 575,
                  577, 587, 591, 592, 600, 603}
# FAOSTAT item code -> (Table 3 crop code, Table 3 product, factor).
DERIVED = {
    16: (15, "Wheat flour", 1.0), 18: (15, "Dry pasta", 1.0), 20: (15, "Wheat bread", 1.0),
    22: (15, "Wheat bread", 1.0), 49: (44, "Malt, not roasted", 1.0), 51: (44, "Beer made from malt", 1.0),
    58: (56, "Maize (corn) flour", 1.0), 60: (56, "Maize (corn) oil", 1.0), 64: (56, "Maize (corn) starch", 1.0),
    162: (157, "Raw sugar, beet", 1.0), 164: (157, "Raw sugar, beet", 1.0), 165: (156, "Cane molasses", 1.0),
    172: (156, "Refined sugar", 1.0), 237: (236, "Soybean oil, refined", 1.0), 238: (236, "Soybean oilcake", 1.0),
    257: (254, "Palm oil, refined", 1.0), 268: (267, "Sunflower seed oil, refined", 1.0),
    269: (267, "Sunflower seed oilcake", 1.0), 271: (270, "Rapeseed", 4300.0 / 2271.0),
    272: (270, "Rapeseed", 0.6), 564: (560, "Grape wines, sparkling", 1.0),
    633: (156, "Refined sugar", 0.1),
}


def group_of(code: int) -> str | None:
    if code >= 1700:
        return None
    if 56 <= code <= 68:
        return "maize"
    if code in (49, 51, 564) or 631 <= code <= 634 or 1225 <= code <= 1275:
        return "beverages_other"
    if 15 <= code <= 113:
        return "cereals"
    if 116 <= code <= 151:
        return "potatoes"
    if 155 <= code <= 175:
        return "sugar"
    if 176 <= code <= 211 or 236 <= code <= 339:
        return "oil_protein"
    if 216 <= code <= 235 or 656 <= code <= 723 or code in TROPICAL_FRUIT:
        return "tropical"
    if 358 <= code <= 463:
        return "vegetables"
    if 486 <= code <= 630:
        return "fruit"
    if 866 <= code <= 1182:
        return "animal"
    return None


def category_of(code: int, group: str) -> str | None:
    if group in ("cereals", "maize"):
        return "Cereals"
    if group == "potatoes":
        return "Roots and tubers"
    if group == "sugar":
        return "Sugar crops"
    if group == "oil_protein":
        return "Pulses" if 176 <= code <= 211 else "Oil crops"
    if group == "vegetables":
        return "Vegetables"
    if group == "fruit":
        return "Fruits"
    if group == "tropical":
        if 216 <= code <= 235:
            return "Nuts"
        if 656 <= code <= 674:
            return "Stimulants"
        if 687 <= code <= 723:
            return "Spices"
        return "Fruits"
    return None


def read_zip_csv(path: pathlib.Path, member_suffix: str, area: str):
    with zipfile.ZipFile(path) as zf:
        name = next(n for n in zf.namelist() if n.endswith(member_suffix))
        with zf.open(name) as f:
            for row in csv.DictReader(io.TextIOWrapper(f, encoding="latin-1")):
                if row["Area Code"] == area:
                    yield row


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("faostat", type=pathlib.Path)
    p.add_argument("footprint", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--area", default="11")
    args = p.parse_args()

    table, primary, category = {}, {}, {}
    with open(args.footprint) as f:
        for r in csv.DictReader(f):
            c = int(r["crop_code"])
            v = (float(r["green"]), float(r["blue"]), float(r["grey"]))
            if c == 0:
                category[r["product"].removeprefix("category: ")] = v
            else:
                table[(c, r["product"])] = v
                primary.setdefault(c, v)

    def footprint(code: int, group: str):
        if code in DERIVED:
            c, name, k = DERIVED[code]
            v = table.get((c, name))
            if v is not None:
                return tuple(k * x for x in v)
        if code in primary:
            return primary[code]
        cat = category_of(code, group)
        return category.get(cat) if cat else None

    years = range(1961, 2100)
    sums = defaultdict(lambda: defaultdict(float))  # (year, group) -> column -> value

    def add(year, group, key, value):
        sums[(year, group)][key] += value

    for row in read_zip_csv(args.faostat / "Production_Crops_Livestock_E_Europe.zip", "_E_Europe_NOFLAG.csv", args.area):
        code = int(row["Item Code"])
        group = group_of(code)
        if group is None or row["Element"] not in ("Production", "Area harvested"):
            continue
        # Production counts the primary products only (CPC 01 crops, 02 live animals, milk and eggs, 211 meat): the
        # processed products (flour, sugar, oil, wine, cheese) are made of them and would count twice.
        cpc = row["Item Code (CPC)"].lstrip("'")
        if not (cpc.startswith("01") or cpc.startswith("02") or cpc.startswith("211")):
            continue
        # Livestock production counts in tonnes of product only; crops also give the area and the water.
        if group == "animal" and row["Unit"] != "t":
            continue
        for y in years:
            v = row.get(f"Y{y}", "")
            if not v:
                continue
            x = float(v)
            if row["Element"] == "Area harvested":
                add(y, group, "area_ha", x)
                continue
            if row["Unit"] != "t":
                continue
            add(y, group, "production_t", x)
            wf = footprint(code, group)
            if wf:
                for k, part in zip(("green", "blue", "grey"), wf):
                    add(y, group, f"vw_production_{k}_m3", x * part)

    unit_of = {"Import quantity": ("import_t", "t"), "Export quantity": ("export_t", "t"),
               "Import value": ("import_kusd", "1000 USD"), "Export value": ("export_kusd", "1000 USD")}
    for row in read_zip_csv(args.faostat / "Trade_CropsLivestock_E_Europe.zip", "_E_Europe_NOFLAG.csv", args.area):
        code = int(row["Item Code"])
        group = group_of(code)
        key = unit_of.get(row["Element"])
        if group is None or key is None or row["Unit"] != key[1]:
            continue
        wf = footprint(code, group) if group != "animal" else None
        for y in years:
            v = row.get(f"Y{y}", "")
            if not v:
                continue
            x = float(v)
            add(y, group, key[0], x)
            if key[0] in ("import_t", "export_t"):
                flow = key[0].split("_")[0]
                if wf:
                    for k, part in zip(("green", "blue", "grey"), wf):
                        add(y, group, f"vw_{flow}_{k}_m3", x * part)
                else:
                    add(y, group, f"unmapped_{flow}_t", x)

    columns = ["production_t", "production_trend_t", "area_ha", "import_t", "export_t", "import_kusd", "export_kusd",
               *[f"vw_{f}_{k}_m3" for f in ("production", "import", "export") for k in ("green", "blue", "grey")],
               "unmapped_import_t", "unmapped_export_t"]
    present = sorted({y for (y, _) in sums})
    for g in GROUPS:
        prod = {y: sums[(y, g)].get("production_t", 0.0) for y in present}
        for y in present:
            window = [prod[z] for z in range(y - 2, y + 3) if z in prod]
            sums[(y, g)]["production_trend_t"] = sum(window) / len(window)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as f:
        f.write("# Food production, trade and virtual water by product group (pipeline/food_trade.py). FAOSTAT "
                "(FAO 2026, QCL and TCL, CC BY 4.0) and Mekonnen and Hoekstra 2011 (HESS 15, 1577, CC BY 3.0).\n")
        w = csv.writer(f)
        w.writerow(["year", "group", *columns])
        for y in present:
            for g in GROUPS:
                s = sums[(y, g)]
                w.writerow([y, g, *(f"{s.get(c, 0.0):.0f}" for c in columns)])
    last = present[-1]
    tot = lambda key, y: sum(sums[(y, g)].get(key, 0.0) for g in GROUPS)  # noqa: E731
    for y in (1961, 1990, 2010, 2019, last):
        if y not in present:
            continue
        vwi = sum(tot(f"vw_import_{k}_m3", y) for k in ("green", "blue", "grey")) / 1e9
        vwe = sum(tot(f"vw_export_{k}_m3", y) for k in ("green", "blue", "grey")) / 1e9
        vwp = sum(tot(f"vw_production_{k}_m3", y) for k in ("green", "blue", "grey")) / 1e9
        print(f"{y}: production {tot('production_t', y) / 1e6:.1f} Mt, imports {tot('import_t', y) / 1e6:.1f} Mt "
              f"(unmapped {tot('unmapped_import_t', y) / 1e6:.1f}), exports {tot('export_t', y) / 1e6:.1f} Mt; "
              f"virtual water production {vwp:.1f}, import {vwi:.1f}, export {vwe:.1f} km3")
    print(f"{len(present)} years ({present[0]}-{last}) -> {args.out}")


if __name__ == "__main__":
    main()
