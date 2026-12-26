"""Tables of passenger travel for the game (docs/research/mobility-model.md), in two steps:

  study    regions/<country>/passengers/*.csv from the recorded base year of the offline study (data/logs/mobility/base,
           not versioned: only its results are in the repository)
  package  the tables of the region checked against the transport links of a package and written into its folder
           transport/passengers/

Usage: python -I pipeline/passenger_tables.py study --study DIR --out DIR
       python -I pipeline/passenger_tables.py package --region DIR --package DIR

links.csv    lines of road and railway: load of the base year by light and heavy vehicles or by trains, both directions
             together for roads, one direction for trains; `kind` count: from a counting station, rule: from the model
pairs.csv    trips a mean day in both directions between two nodes, or inside one, by market and mode, with their mean km
openings.csv lines that open on a date
history.csv  real prices of fuel and railway travel, and passenger train-km, against the base year
"""

import argparse
import csv
import math
import pathlib

BASE_YEAR = 2024
MARKETS = ["work", "other", "long"]
# Least trips a day of a pair and market; the rest is added to the pairs that stay.
LEAST_TRIPS = 5.0
# A lane carries this many cars a day before it is full: 2,000 cars an hour, a tenth of the day in the peak hour (estimate).
CARS_LANE_DAY = 20_000
# From this many vehicles a day a motorway has three lanes in each direction (estimate).
THREE_LANES = 70_000
# Train paths a day and direction at the 60 % use of the UIC leaflet 406 for mixed traffic (estimate by class of line).
PATHS = {"single": 45, "double": 145, "four": 290}
FOUR_TRACKS = {"rail:LNZ-WEL", "rail:MOD-WIE", "rail:STP-AMS", "rail:AMS-LNZ"}
DOUBLE_TRACK = {
    "rail:FKB-DOR", "rail:BLU-FKB", "rail:IBK-LAN", "rail:IBK-BRE", "rail:IBK-WGL", "rail:WGL-KUF", "rail:WGL-ZEL", "rail:ZEL-BHF",
    "rail:SBG-BHF", "rail:BHF-SPI", "rail:SPI-VIL", "rail:VIL-TAR", "rail:VIL-KLU", "rail:JUD-LEO", "rail:BRU-GRZ", "rail:LEO-BRU",
    "rail:LEO-SEL", "rail:BRU-WRN", "rail:MOD-WRN", "rail:WIE-BRL", "rail:BRL-NIC", "rail:WIE-KOR", "rail:WIE-DRA", "rail:WIE-MIS",
    "rail:WEL-VOB", "rail:VOB-SBG", "rail:WEL-PAS", "rail:STP-WIE:new", "rail:STP-WIE:old", "rail:SBG-ROS", "rail:KUF-ROS",
}
# Sections of the Eurostat count of trains (rail_tf_ns20_at) that stand for a link; numbers of the first direction.
SEGMENTS = {
    "rail:STP-WIE:old": [3], "rail:STP-WIE:new": [100], "rail:STP-AMS": [4, 5, 105], "rail:AMS-LNZ": [6, 7], "rail:LNZ-WEL": [8],
    "rail:WEL-VOB": [9], "rail:VOB-SBG": [10, 11], "rail:SBG-ROS": [12], "rail:SBG-BHF": [13, 14], "rail:ZEL-BHF": [23],
    "rail:WGL-ZEL": [23], "rail:BHF-SPI": [16, 17, 18], "rail:SPI-VIL": [18], "rail:WEL-PAS": [22], "rail:WGL-KUF": [24],
    "rail:IBK-WGL": [25, 102], "rail:IBK-BRE": [26], "rail:IBK-LAN": [27, 28], "rail:LAN-BLU": [29, 30], "rail:BLU-FKB": [31],
    "rail:FKB-DOR": [32], "rail:DOR-LIN": [36], "rail:LEO-SEL": [37], "rail:SEL-BHF": [41], "rail:MOD-WIE": [43], "rail:MOD-WRN": [44],
    "rail:BRU-WRN": [92], "rail:BRU-GRZ": [91], "rail:GRZ-LEI": [46], "rail:GRZ-GLE": [47], "rail:LEO-BRU": [48], "rail:JUD-LEO": [51],
    "rail:KLU-JUD": [52], "rail:VIL-KLU": [53], "rail:VIL-TAR": [55], "rail:VIL-KAR": [21], "rail:LNZ-FRE": [56], "rail:FRE-WUL": [58],
    "rail:WIE-BRL": [61], "rail:BRL-NIC": [64], "rail:WIE-DRA": [77], "rail:WIE-MIS": [76], "rail:KID-LNZ": [93], "rail:SEL-KID": [94],
    "rail:WRN-EIS": [73],
}
# Season 0 is the winter that begins in December of the year before. The times of planned lines are estimates from the published savings.
OPENINGS = [
    # link, from, to, km, hours, trains a day and direction, paths, tunnel km, year, season (0 winter), opens, source
    ["rail:STP-WIE:new", "", "", "", "", "", "", "", 2013, 0, "yes", "New line Vienna to St. Poelten, 9 December 2012"],
    ["rail:KLU-WOB:koralm", "KLU", "WOB", 58, 0.33, 29, 145, 11, 2026, 0, "yes", "Koralm railway, 14 December 2025"],
    ["rail:WOB-GRZ:koralm", "WOB", "GRZ", 69, 0.42, 29, 145, 36, 2026, 0, "yes", "Koralm railway, 14 December 2025"],
    ["rail:BRU-WRN:semmering", "BRU", "WRN", 98, 1.14, 50, 290, 27, 2030, 0, "yes", "Semmering base tunnel, planned for 2030; trains as today"],
    ["rail:IBK-BRE:tunnel", "IBK", "BRE", 32, 0.25, 34, 145, 32, 2033, 0, "yes", "Brenner base tunnel, planned for the end of 2032; trains as today"],
]


def read(path: pathlib.Path) -> list[dict]:
    with path.open(newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f))


def write(path: pathlib.Path, header: list[str], rows: list[list]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(header)
        w.writerows(rows)


def median(values: list[float]) -> float:
    v = sorted(values)
    n = len(v)
    return v[n // 2] if n % 2 else (v[n // 2 - 1] + v[n // 2]) / 2


def counted_trains(rows: list[dict], kind: str) -> dict[str, float]:
    """Trains of a kind (TRN_GD goods, TRN_PAS passengers) a day and direction by link, median of its sections; 2020 is the last count."""
    n = {r["net_seg20"].removesuffix("_NOT_TEN").removesuffix("_TEN"): float(r["OBS_VALUE"]) for r in rows
         if r["train"] == kind and r["OBS_VALUE"]}
    out = {}
    for link, sections in SEGMENTS.items():
        both = [(n[f"ATS{10000 + s}"] + n.get(f"ATS{20000 + s}", n[f"ATS{10000 + s}"])) / 2 / 366 for s in sections if f"ATS{10000 + s}" in n]
        if both:
            out[link] = median(both)
    return out


def passenger_trains(timetable: float, counted: float | None) -> int:
    """Trains a day and direction from the timetable; where it holds a city line beside the link, the count of the section."""
    trains = timetable if counted is None or timetable <= 1.5 * counted else counted
    return max(1, round(trains))


def merged_pairs(cells: dict[tuple, list[float]], least: float) -> dict[tuple, list[float]]:
    """Pairs with fewer trips than `least` leave; the others of the same market take their person-km, so that every total of a mode holds.

    A cell is (market, from, to): trips by car, railway and other public transport, then their person-km."""
    out = {}
    for market in {k[0] for k in cells}:
        mine = {k: v for k, v in cells.items() if k[0] == market}
        kept = {k: list(v) for k, v in mine.items() if sum(v[:3]) >= least}
        for i in range(6):
            total, have = sum(v[i] for v in mine.values()), sum(v[i] for v in kept.values())
            for v in kept.values():
                v[i] *= total / have if have > 0 else 1.0
        out |= kept
    return out


def lanes(vehicles: float, motorway: bool) -> int:
    """Lanes in both directions together (estimate from the class and the load; the graph has no lanes)."""
    if not motorway:
        return 2
    return 6 if vehicles >= THREE_LANES else 4


def road_row(link: dict, counts: list[dict], model: float) -> list:
    """The link with the load of its stations, or with that of the model."""
    # A motorway or expressway has a toll per km in the freight graph.
    motorway = float(link["toll_eur"]) / float(link["km"]) > 0.2
    # All stations stand on motorways and expressways: beside another road they count for the wrong one.
    if counts and motorway:
        light, heavy, kind = median([float(c["light"]) for c in counts]), median([float(c["lorry"]) for c in counts]), "count"
    else:
        light, heavy, kind = model, 0.08 * model, "rule"
    n = lanes(light + heavy, motorway)
    return [link["link"], "road", link["from"], link["to"], float(link["km"]), round(float(link["ch"]), 3), round(light), round(heavy),
            kind, n * CARS_LANE_DAY if motorway else 24_000, link["abroad"], float(link["tunnel_km"]), int(motorway)]


def rail_row(link: dict, goods: dict[str, float], people: dict[str, float]) -> list:
    name = link["link"]
    trains = passenger_trains(float(link["trains"]), people.get(name))
    freight, kind = (round(goods[name], 1), "count") if name in goods else (0.25 * trains, "rule")
    track = "four" if name in FOUR_TRACKS else "double" if name in DOUBLE_TRACK else "single"
    # A line never has fewer paths than trains run on it.
    paths = max(PATHS[track], math.ceil(1.1 * (trains + freight)))
    return [name, "rail", link["from"], link["to"], float(link["km"]), round(float(link["ph"]) + 0.05, 3), trains, freight, kind, paths,
            link["abroad"], float(link["tunnel_km"]), 1]


LINK_HEADER = ["link", "mode", "from", "to", "km", "hours", "own", "heavy", "kind", "capacity", "abroad", "tunnel_km", "main"]


def study(folder: pathlib.Path, out: pathlib.Path) -> None:
    import re

    import numpy as np

    base = folder / "base"
    z = np.load(base / "base.npz")
    nodes, occupants = [str(n) for n in z["nodes"]], float(z["occ"])
    trips = np.stack([z["D"][0], z["D"][1], z["LT"]])
    km = np.stack([z["DK"][0], z["DK"][1], z["LT"] * z["rkm"]])
    cells = {}
    for g, market in enumerate(MARKETS):
        for i, a in enumerate(nodes):
            for j in range(i, len(nodes)):
                both = [(i, j)] if i == j else [(i, j), (j, i)]
                v = [float(sum(t[g, m][p] for p in both)) for t in (trips, km) for m in range(3)]
                if sum(v[:3]) > 0:
                    cells[market, a, nodes[j]] = v
    pairs = merged_pairs(cells, LEAST_TRIPS)
    rows = []
    for (market, a, b), v in sorted(pairs.items(), key=lambda x: (MARKETS.index(x[0][0]), x[0])):
        rows.append([market, a, b, *(round(x, 1) for x in v[:3]), *(round(v[3 + m] / v[m], 2) if v[m] > 0 else 0 for m in range(3))])
    write(out / "pairs.csv", ["market", "from", "to", "car", "rail", "transit", "car_km", "rail_km", "transit_km"], rows)

    counts = {}
    for c in read(base / "station_links.csv"):
        if float(c["dist"]) < 10:
            counts.setdefault(c["link"], []).append(c)
    model = {r["link"]: float(r["model"]) for r in read(base / "road_load.csv")}
    sections = read(folder / "raw/eurostat/rail_tf_ns20_at.csv")
    goods, people = counted_trains(sections, "TRN_GD"), counted_trains(sections, "TRN_PAS")
    links = [road_row(r, counts.get(r["link"], []), model[r["link"]] / occupants) for r in read(base / "road.csv")]
    links += [rail_row(r, goods, people) for r in read(base / "rail.csv")]
    write(out / "links.csv", LINK_HEADER, links)
    write(out / "openings.csv", ["link", "from", "to", "km", "hours", "trains", "capacity", "tunnel_km", "year", "season", "opens", "source"], OPENINGS)

    index = {}
    for r in read(folder / "raw/eurostat/prc_hicp_aind.csv"):
        if r["unit"] == "INX_A_AVG" and r["coicop"] in ("CP00", "CP0731") and r["OBS_VALUE"]:
            index[r["coicop"], int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    trains = {int(r["TIME_PERIOD"]): float(r["OBS_VALUE"]) for r in read(folder / "raw/eurostat/rail_tf_trainmv.csv")
              if r["train"] == "TRN_PAS" and r["OBS_VALUE"]}
    fuel = {int(m[1]): (float(m[2].replace(",", ".")) + float(m[3].replace(",", "."))) / 2 for m in
            re.finditer(r"^\s+((?:19|20)\d\d)\s+(\d,\d+)\s+(\d,\d+)", (folder / "raw/oeamtc/jahreswerte.txt").read_text(), re.MULTILINE)}
    real = lambda y: index["CP00", y] / index["CP00", BASE_YEAR]
    years = sorted(set(fuel) & {y for c, y in index if c == "CP00"} & {y for c, y in index if c == "CP0731"})
    nearest = lambda y: trains[min(trains, key=lambda x: abs(x - y))]
    write(out / "history.csv", ["year", "fuel", "fare", "trains"], [
        [y, round(fuel[y] / fuel[BASE_YEAR] / real(y), 4), round(index["CP0731", y] / index["CP0731", BASE_YEAR] / real(y), 4),
         round(nearest(y) / nearest(BASE_YEAR), 4)] for y in years])
    print(f"{out}: {len(rows)} pairs, {len(links)} links ({sum(r[8] == 'count' for r in links)} with a count), {len(years)} years")


def check(links: list[dict], pairs: list[dict], openings: list[dict], graph: list[dict], nodes: list[dict]) -> list[str]:
    """What does not fit between the tables of the region and the transport links of a package."""
    known, ids = {n["node"] for n in nodes}, {g["link"]: g for g in graph}
    out = [f"links.csv: {r['link']} is no link of the package" for r in links if r["link"] not in ids]
    out += [f"links.csv: {r['link']} has other ends in the package" for r in links
            if r["link"] in ids and (r["from"], r["to"]) != (ids[r["link"]]["from"], ids[r["link"]]["to"])]
    out += [f"links.csv: {g} is missing" for g, r in ids.items() if r["mode"] in ("road", "rail") and g not in {x["link"] for x in links}]
    out += [f"pairs.csv: unknown node {n}" for n in sorted({r[k] for r in pairs for k in ("from", "to")} - known)]
    out += [f"pairs.csv: unknown market {m}" for m in sorted({r["market"] for r in pairs} - set(MARKETS))]
    own = {r["link"] for r in links}
    out += [f"openings.csv: {r['link']} has no ends" for r in openings if r["link"] not in own and not {r["from"], r["to"]} <= known]
    return out


def package(region: pathlib.Path, folder: pathlib.Path) -> None:
    source, transport = region / "passengers", folder / "transport"
    names = ["links.csv", "pairs.csv", "openings.csv", "history.csv"]
    faults = check(*(read(source / n) for n in names[:3]), read(transport / "links.csv"), read(transport / "nodes.csv"))
    if faults:
        raise SystemExit("\n".join(faults))
    target = transport / "passengers"
    target.mkdir(exist_ok=True)
    for n in names:
        (target / n).write_bytes((source / n).read_bytes())
    print(f"passengers: {target}")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = p.add_subparsers(dest="step", required=True)
    a = s.add_parser("study")
    a.add_argument("--study", type=pathlib.Path, required=True)
    a.add_argument("--out", type=pathlib.Path, required=True)
    a = s.add_parser("package")
    a.add_argument("--region", type=pathlib.Path, required=True)
    a.add_argument("--package", type=pathlib.Path, required=True)
    args = p.parse_args()
    if args.step == "study":
        study(args.study, args.out)
    else:
        package(args.region, args.package)


if __name__ == "__main__":
    main()
