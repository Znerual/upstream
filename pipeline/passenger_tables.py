"""Tables of passenger travel for the game (docs/research/mobility-model.md), in these steps:

  study    regions/<country>/passengers/*.csv from the recorded base year of the offline study (data/logs/mobility/base,
           not versioned: only its results are in the repository)
  package  the tables of the region checked against the transport links of a package and written into its folder
           transport/passengers/

  timetable  base/timetable.csv of the study: mean time of the trains by line in the timetable of the base year (GTFS)

Usage: python -I pipeline/passenger_tables.py study --study DIR --out DIR
       python -I pipeline/passenger_tables.py timetable --gtfs ZIP --nodes CSV --study DIR
       python -I pipeline/passenger_tables.py package --region DIR --package DIR

links.csv    lines of road and railway: load of the base year by light and heavy vehicles or by trains, both directions
             together for roads, one direction for trains; `kind` count: from a counting station, rule: from the model;
             `time` of the hours: timetable (measured), else estimated from the class of the line; `estimated_hours` keeps the estimate
pairs.csv    trips a mean day in both directions between two nodes, or inside one, by market and mode, with their mean km
openings.csv lines that open on a date
history.csv  real prices of fuel and railway travel, and passenger train-km, against the base year; `ordinary`: real fares without the
             flat-rate tickets (docs/research/klimaticket.md, section 10.3); `after`: after-effect of the pandemic on public transport (section 14.7)
tickets.csv  price of the national ticket by season, EUR a year in prices of 2020 (`price`) and as sold (`nominal`), with the day or month `from` which
             this price was sold and its `mark` (`marks`)
state_tickets.csv  the same for the ticket of each state
state_passes.csv   by state: people, tickets in force at the end of the base year, price of the yearly pass for the whole state before the ticket,
             share of public transport in the trips, and passes of any kind that were counted before the ticket (`old_k`, at the people of the base year)
holders.csv  counted holders by area (0: the national ticket), category (0 full price or all, 1 reduced price) and time: thousand persons and
             share of the adults (docs/research/klimaticket.md, section 16.2), with the `mark` of a count (`marks`)
expense.csv  what the national ticket cost in a year, and what of it the holders and the federal budget paid, million EUR
"""

import argparse
import collections
import csv
import datetime
import io
import math
import pathlib
import re
import zipfile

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
}
# Minutes at a node on the way (change, stop), part of the time of every railway line (estimate).
STOP_MIN = 3.0
# Weeks of the timetable whose mean counts, and the least trains a day and direction for which a line takes the time of the timetable.
WEEKS = ["2024-09-09", "2024-10-07", "2024-11-04"]
LEAST_TRAINS = 2.0
# Main station of a node where the busiest one nearby is another, and lines beside each other that the time of the train tells apart (minutes).
STATIONS = {"RIE": "Ried im Innkreis Bahnhof", "WIE": "Wien Hauptbahnhof"}
PARALLEL = {"rail:STP-WIE:new": (0, 40), "rail:STP-WIE:old": (40, 999)}
# Keeps its estimate: today only stopping trains use it, but it is the only line until 2012 and the detour since.
NOT_TIMETABLE = {"rail:STP-WIE:old"}
# No direct train in the timetables of 2024, 2026 and 2027 (docs/research/mobility-model.md, section 14.1): no line for passengers.
NO_TRAINS = {"rail:WRN-EIS"}
# Weeks of the timetable of 2026 of all operators (MVO), whose times are taken only for lines that the timetable of the base year lacks.
# Their licence has conditions (CREDITS.md, row 98): such a value has the mark "mvo" in the column `time`, and `package` counts them.
WEEKS_MVO = ["2026-09-07", "2026-10-05", "2026-11-09"]
RAILWAYS = {"2", "100", "101", "102", "103", "106", "109"}
# Season 0 is the winter that begins in December of the year before. The times of planned lines are estimates from the published savings.
OPENINGS = [
    # link, from, to, km, hours, trains a day and direction, paths, tunnel km, year, season (0 winter), opens, source
    ["rail:STP-WIE:new", "", "", "", "", "", "", "", 2013, 0, "yes", "New line Vienna to St. Poelten, 9 December 2012"],
    ["rail:KLU-WOB:koralm", "KLU", "WOB", 58, 0.33, 29, 145, 11, 2026, 0, "yes", "Koralm railway, 14 December 2025"],
    ["rail:WOB-GRZ:koralm", "WOB", "GRZ", 69, 0.42, 29, 145, 36, 2026, 0, "yes", "Koralm railway, 14 December 2025"],
    ["rail:BRU-WRN:semmering", "BRU", "WRN", 98, 0.94, 50, 290, 27, 2030, 0, "yes", "Semmering base tunnel, planned for 2030; 30 minutes less than today, trains as today"],
    ["rail:IBK-BRE:tunnel", "IBK", "BRE", 32, 0.25, 34, 145, 32, 2033, 0, "yes", "Brenner base tunnel, planned for the end of 2032; trains as today"],
]
# After-effect of the pandemic on railway travel, against 2019: median of ten countries at equal people, trains, income and fares (klimaticket.md, 14.7).
PANDEMIC = {2019: 1.0, 2020: 0.614, 2021: 0.631, 2022: 0.847, 2023: 0.909, 2024: 0.940}
# Full price of the national ticket, EUR a year. Season 0 is the winter from December: each step stands at the season whose begin is nearest.
TICKET_STEPS = [
    # year, season, sold from (day, or month where the source names no day), price as sold, status, source
    [2022, 0, "2021-10-26", 1095.0, "published", "In force on 26 October 2021 (Court of Audit 2025/38)"],
    [2025, 0, "2025-01-01", 1179.3, "published", "1 January 2025 (ministry)"],
    [2025, 3, "2025-08-01", 1300.0, "published", "1 August 2025 (ministry)"],
    [2026, 0, "2026-01-01", 1400.0, "published", "1 January 2026 (ministry)"],
]
# Expense, revenue from the holders and grant of the federal budget for the national ticket, million EUR (Court of Audit 2025/38).
EXPENSE = [[2024, 426.0, 244.05, 181.95, "published", "Court of Audit 2025/38"]]
# Full price of the ticket of a state, by code of the state (docs/research/klimaticket.md, section 12). Seasons as above.
VOR = [
    [2022, 0, "2021-10", 550.0, "published", "VOR Region, October 2021 (Court of Audit 2025/38)"],
    [2023, 0, "2022-11-01", 495.0, "published", "VOR Region, 1 November 2022 (Court of Audit 2025/38)"],
    [2025, 3, "2025-09-01", 533.0, "published", "VOR Region, 1 September 2025 (press)"],
    [2026, 3, "2026-09-01", 552.0, "published", "VOR Region, 1 September 2026 (press)"],
]


def upper_austria(*prices: float) -> float:
    """Mean price of the tickets sold: without city zones, with Linz, with Wels or Steyr, with all; mean of the shares of 15 June 2022 and of
    1 October 2024 (state of Upper Austria: 68, 28, 1.5, 2.5 and 52, 37, 2, 9 %)."""
    return round(sum(p * share for p, share in zip(prices, (0.60, 0.325, 0.0175, 0.0575), strict=True)), 1)


STATE_TICKET_STEPS = {
    1: VOR,
    2: [
        [2022, 0, "2022-01", 550.0, "published", "January 2022 (Court of Audit 2025/38)"],
        [2023, 0, "2023-01-01", 399.0, "published", "1 January 2023 (Court of Audit 2025/38; press)"],
        [2025, 0, "2025-01-01", 430.0, "published", "1 January 2025 (press)"],
        [2026, 2, "2026-07-01", 449.0, "published", "1 July 2026 (press)"],
    ],
    3: VOR,
    # Mean of the variants: the counts of the tickets hold all of them, and in 2023 only those with a city became cheaper.
    4: [
        [2022, 0, "2021-10", upper_austria(365, 621, 604, 695), "published", "October 2021, mean of the variants (state of Upper Austria)"],
        [2023, 1, "2023-03-01", upper_austria(365, 495, 480, 550), "published", "1 March 2023, mean of the variants (state of Upper Austria)"],
        [2025, 0, "2025-01-01", 452.2, "published", "1 January 2025, mean of the variants, all variants +7.7 % (OOeVV)"],
        [2026, 0, "2026-01-01", 536.8, "published", "1 January 2026, mean of the variants, all variants +18.71 % (OOeVV)"],
    ],
    5: [
        [2022, 0, "2022-01", 365.0, "published", "January 2022 (Court of Audit 2025/38)"],
        [2025, 0, "2025-01-01", 393.0, "published", "1 January 2025 (city of Salzburg)"],
        [2026, 0, "2026-01-01", 399.0, "published", "1 January 2026 (city of Salzburg)"],
    ],
    6: [
        [2022, 0, "2022-01", 588.0, "published", "January 2022 (state of Styria)"],
        [2023, 1, "2023-03-01", 468.0, "published", "1 March 2023 (state of Styria)"],
        [2024, 2, "2024-07-01", 499.0, "published", "1 July 2024 (Court of Audit 2025/38)"],
        [2025, 2, "2025-07-01", 514.0, "published", "1 July 2025 (press)"],
        [2026, 2, "2026-07-01", 532.0, "published", "1 July 2026 (press)"],
    ],
    7: [
        [2022, 1, "2022-03", 519.6, "published", "March 2022 (Court of Audit 2025/38)"],
        [2024, 1, "2024-04-01", 561.8, "published", "1 April 2024 (VVT)"],
        [2025, 1, "2025-04-01", 590.0, "published", "1 April 2025 (press)"],
        [2026, 1, "2026-04-01", 625.6, "published", "1 April 2026 (VVT)"],
    ],
    8: [
        [2022, 0, "2021-11", 355.0, "published", "November 2021 (Court of Audit 2025/38)"],
        [2024, 0, "2024-01", 421.0, "estimated", "Price of August 2024 (Court of Audit 2025/38); its begin in January 2024 is inferred"],
        [2025, 0, "2025-01", 434.0, "published", "January 2025 (press)"],
        [2026, 2, "2026-06-01", 448.0, "published", "1 June 2026 (press)"],
    ],
    9: [
        [2012, 2, "2012-05-01", 365.0, "published", "1 May 2012 (Wiener Linien)"],
        [2026, 0, "2026-01-01", 467.0, "published", "1 January 2026 (Wiener Linien)"],
    ],
}
# Yearly pass for the whole state before that (year of its price, EUR), and tickets in force at the end of 2024.
PASSES_BEFORE = {5: (2021, 595.0), 7: (2021, 509.4), 8: (2021, 385.0), 9: (2011, 449.0)}
# Passes of the association counted before the ticket of the state, for a route, zones or the state; their holders moved over (klimaticket.md, 15.3).
# Carinthia: route passes of January 2022 (associations). Upper Austria: sold in 2019, Salzburg: end of 2020 (Court of Audit 2025/38). Styria:
# passes turned into the new ticket at its start (ORF, December 2021). With the year whose 1 January is nearest to the count.
# Vienna: end of 2011 (open data of the city, MA 23).
OLD_PASSES = {2: (2022, 1200), 4: (2020, 10595), 5: (2021, 34764), 6: (2022, 10000), 9: (2012, 373000)}
TICKETS_2024 = {(1, 3): 68026, (2,): 15691, (4,): 40928, (5,): 64243, (6,): 95965, (7,): 123827, (8,): 80406, (9,): 828205}
NUTS = {"AT11": 1, "AT21": 2, "AT12": 3, "AT31": 4, "AT32": 5, "AT22": 6, "AT33": 7, "AT34": 8, "AT13": 9}
# The ordinary fares follow the price index of railway travel up to this year; later the index holds the tickets.
LAST_ORDINARY = 2021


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
            kind, n * CARS_LANE_DAY if motorway else 24_000, link["abroad"], float(link["tunnel_km"]), int(motorway), "estimated", round(float(link["ch"]), 3)]


def rail_row(link: dict, goods: dict[str, float], people: dict[str, float], timetable: dict[str, float], mvo: dict[str, float]) -> list:
    """The line with its trains; `timetable`: mean minutes by link in the timetable of the base year, `mvo`: in that of all operators."""
    name = link["link"]
    estimate = round(float(link["ph"]) + STOP_MIN / 60, 3)
    hours, time = (round((timetable[name] + STOP_MIN) / 60, 3), "timetable") if name in timetable else (estimate, "estimated")
    if name in mvo and name not in timetable:
        hours, time = round((mvo[name] + STOP_MIN) / 60, 3), "mvo"
    trains = passenger_trains(float(link["trains"]), people.get(name))
    freight, kind = (round(goods[name], 1), "count") if name in goods else (0.25 * trains, "rule")
    track = "four" if name in FOUR_TRACKS else "double" if name in DOUBLE_TRACK else "single"
    # A line never has fewer paths than trains run on it.
    paths = max(PATHS[track], math.ceil(1.1 * (trains + freight)))
    return [name, "rail", link["from"], link["to"], float(link["km"]), hours, trains, freight, kind, paths,
            link["abroad"], float(link["tunnel_km"]), 1, time, estimate]


LINK_HEADER = ["link", "mode", "from", "to", "km", "hours", "own", "heavy", "kind", "capacity", "abroad", "tunnel_km", "main", "time", "estimated_hours"]


def minutes(text: str) -> float:
    """Minutes since midnight; a train after midnight has 24 hours and more."""
    h, m, x = (int(v) for v in text.split(":"))
    return 60 * h + m + x / 60


def service_days(calendar: list[dict], exceptions: list[dict], weeks: list[str]) -> dict[str, float]:
    """Share of the days of these weeks on which a service runs."""
    days = [datetime.date.fromisoformat(w) + datetime.timedelta(i) for w in weeks for i in range(7)]
    names = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
    text = [d.strftime("%Y%m%d") for d in days]
    runs = collections.Counter()
    for r in calendar:
        runs[r["service_id"]] += sum(r[names[d.weekday()]] == "1" and r["start_date"] <= t <= r["end_date"] for d, t in zip(days, text))
    known = set(text)
    for r in exceptions:
        if r["date"] in known:
            runs[r["service_id"]] += 1 if r["exception_type"] == "1" else -1
    return {k: n / len(days) for k, n in runs.items()}


def line_times(trips: dict[str, list[tuple]], share: dict[str, float], ends: dict[str, set], links: list[dict]) -> list[list]:
    """Link, mean minutes, minutes of the fastest train, trains a day and direction. A trip: stops in order as (stop, arrival, departure)."""
    out = []
    for link in links:
        a, b = ends[link["from"]], ends[link["to"]]
        low, high = PARALLEL.get(link["link"], (0, 9999))
        found = []
        for t, stops in trips.items():
            i, j = (next((k for k, s in enumerate(stops) if s[0] in end), None) for end in (a, b))
            if share.get(t, 0) > 0 and i is not None and j is not None and i != j:
                first, last = min(i, j), max(i, j)
                time = stops[last][1] - stops[first][2]
                if low <= time < high:
                    found.append((time, share[t]))
        n = sum(w for _, w in found)
        if n > 0:
            out.append([link["link"], round(sum(t * w for t, w in found) / n, 1), round(min(found)[0], 1), round(n / 2, 1)])
    return out


def main_station(at: tuple[float, float], wanted: str | None, stops: dict[str, tuple], use: dict[str, float]) -> set[str]:
    """Stops of the main station within 9 km: the busiest name, a main station before others and one within 5 km before one further off."""
    km = lambda p: math.hypot((at[0] - p[0]) * 75, (at[1] - p[1]) * 111.2)
    near = {s: (name, km(p)) for s, (name, p) in stops.items() if use.get(s, 0) > 0 and km(p) < 9}
    weight = collections.Counter()
    for s, (name, d) in near.items():
        weight[name] += use[s] * (0.3 if d > 5 else 1) * (3 if "Hauptbahnhof" in name or "Hbf" in name else 1)
    if not weight:
        return set()
    best = wanted if wanted in weight else weight.most_common(1)[0][0]
    return {s for s, (name, _) in near.items() if name == best}


def timetable(gtfs: pathlib.Path, nodes: pathlib.Path, folder: pathlib.Path, mvo: bool = False) -> None:
    with zipfile.ZipFile(gtfs) as z:
        file = {n.rsplit("/", 1)[-1]: n for n in z.namelist()}
        rows = lambda name: csv.DictReader(io.TextIOWrapper(z.open(file[name]), encoding="utf-8-sig"))
        rail = {r["route_id"] for r in rows("routes.txt") if r["route_type"] in RAILWAYS}
        days = service_days(list(rows("calendar.txt")), list(rows("calendar_dates.txt")), WEEKS_MVO if mvo else WEEKS)
        share = {r["trip_id"]: days.get(r["service_id"], 0) for r in rows("trips.txt") if r["route_id"] in rail}
        # The name without the number of the platform.
        stops = {r["stop_id"]: (re.sub(r" \d+[A-Z]?$", "", r["stop_name"]), (float(r["stop_lon"]), float(r["stop_lat"]))) for r in rows("stops.txt")}
        trips, use = collections.defaultdict(list), collections.Counter()
        for r in rows("stop_times.txt"):
            if share.get(r["trip_id"], 0) > 0:
                trips[r["trip_id"]].append((int(r["stop_sequence"]), r["stop_id"], minutes(r["arrival_time"]), minutes(r["departure_time"])))
                use[r["stop_id"]] += share[r["trip_id"]]
    trips = {t: [s[1:] for s in sorted(v)] for t, v in trips.items()}
    ends = {r["node"]: main_station((float(r["lon"]), float(r["lat"])), STATIONS.get(r["node"]), stops, use) for r in read(nodes)}
    links = [r for r in read(folder / "base/rail.csv") if float(r["abroad"]) == 0]
    found = line_times(trips, share, ends, links)
    write(folder / f"base/timetable{'_mvo' if mvo else ''}.csv", ["link", "minutes", "fastest", "trains"], found)
    print(f"{len(found)} of {len(links)} lines at home in the timetable, {sum(r[3] >= LEAST_TRAINS for r in found)} with enough trains")


# Part of the people from 26 to 64, and from 18 to 25 with those from 65 (Court of Audit 2025/38, table 5).
ADULTS = (0.5418, 0.2824)
# Counted paying holders by areas (0: the national ticket, full and reduced price; states: all), in thousand persons. A
# mean of a year stands in its middle. AB: answer of the ministry to parliament. The full national price without, the reduced one with disabled persons.
COURT = "Court of Audit 2025/38"
HOLDERS = {
    (0,): [
        ("2021-10-31", (37.404, 36.658), "measured", "12683/AB XXVII. GP"),
        ("2021-11-30", (69.996, 59.116), "measured", "12683/AB XXVII. GP"),
        ("2021-12-31", (73.175, 60.916), "measured", "12683/AB XXVII. GP"),
        ("2022-01-31", (76.346, 62.686), "measured", "12683/AB XXVII. GP"),
        ("2022-02-28", (79.13, 65.061), "measured", "12683/AB XXVII. GP"),
        ("2022-03-31", (82.805, 67.811), "measured", "12683/AB XXVII. GP"),
        ("2022-04-30", (86.205, 69.546), "measured", "12683/AB XXVII. GP"),
        ("2022-05-31", (89.461, 71.381), "measured", "12683/AB XXVII. GP"),
        ("2022-06-30", (92.337, 73.093), "measured", "12683/AB XXVII. GP"),
        ("2022-07-31", (97.417, 76.855), "measured", "12683/AB XXVII. GP"),
        ("2022-08-31", (101.563, 80.952), "measured", "12683/AB XXVII. GP"),
        ("2022-09-30", (107.164, 91.363), "measured", "12683/AB XXVII. GP"),
        ("2022-10-31", (108.483, 89.174), "measured", "12683/AB XXVII. GP"),
        ("2023-07-01", (131.3, 101.1), "estimated", f"Mean of 2023 ({COURT}), disabled persons moved to the reduced price"),
        ("2023-12-31", (142.945, 109.12), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (169.78, 125.14), "measured", "3707/AB XXVIII. GP"),
        ("2025-07-31", (174.913, 131.275), "measured", "6816/AB XXVIII. GP"),
        ("2025-11-30", (167.217, 126.9), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (163.84, 126.249), "measured", "6816/AB XXVIII. GP"),
        ("2026-04-30", (159.823, 125.093), "measured", "6816/AB XXVIII. GP"),
        ("2026-07-31", (159.57, 123.559), "measured", "6816/AB XXVIII. GP"),
    ],
    (1, 3): [
        ("2021-12-31", (23.674,), "measured", "In circulation (APA, 15 March 2026)"),
        ("2023-06-30", (48.0,), "measured", "In circulation, rounded (press, 27 August 2023)"),
        ("2023-12-31", (56.615,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (68.026,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (85.557,), "measured", "6816/AB XXVIII. GP"),
    ],
    (2,): [
        ("2023-01-31", (6.0,), "estimated", "Sold until then, rounded (press)"),
        ("2023-12-31", (10.566,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (15.691,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (16.902,), "measured", "6816/AB XXVIII. GP"),
    ],
    (4,): [
        ("2022-10-24", (26.0,), "estimated", "More than, customers of the first year (state of Upper Austria)"),
        ("2023-12-31", (35.691,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (40.928,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (42.522,), "measured", "6816/AB XXVIII. GP"),
    ],
    (5,): [
        ("2023-12-31", (54.792,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (64.243,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (64.583,), "measured", "6816/AB XXVIII. GP"),
    ],
    (6,): [
        ("2021-12-28", (12.0,), "estimated", "Sold and turned over from the old passes, rounded (ORF)"),
        ("2022-09-30", (18.222,), "estimated", "Sold until then (ORF)"),
        ("2023-12-31", (83.278,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (95.965,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (100.838,), "measured", "6816/AB XXVIII. GP"),
    ],
    (7,): [
        ("2023-12-31", (115.728,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (123.827,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (128.977,), "measured", "6816/AB XXVIII. GP"),
    ],
    (8,): [
        ("2021-12-31", (69.131,), "measured", "With route passes (Court of Audit 2024/33, table 5)"),
        ("2022-12-31", (75.884,), "measured", "With route passes (Court of Audit 2024/33, table 5)"),
        ("2023-12-31", (78.765,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (80.406,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (83.203,), "measured", "6816/AB XXVIII. GP"),
    ],
    (9,): [
        ("2012-12-31", (511.552,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2013-12-31", (593.475,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2014-12-31", (659.905,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2015-12-31", (711.25,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2016-12-31", (740.018,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2017-12-31", (778.162,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2018-12-31", (822.174,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2019-12-31", (852.3,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2020-12-31", (818.813,), "measured", "Yearly passes of Wiener Linien (open data of the city, MA 23)"),
        ("2021-12-31", (757.723,), "measured", "Yearly passes without KlimaTickets (energy report of the city)"),
        ("2022-12-31", (774.516,), "measured", "Yearly passes without KlimaTickets (energy report of the city)"),
        ("2023-12-31", (793.644,), "measured", "3707/AB XXVIII. GP"),
        ("2024-12-31", (828.205,), "measured", "3707/AB XXVIII. GP"),
        ("2025-12-31", (867.182,), "measured", "6816/AB XXVIII. GP"),
    ],
}


# Tickets sold until then, in Styria; the holders of the end of 2023 can hardly be the same kind of count (docs/research/klimaticket.md, 15.8).
DOUBTFUL = {((6,), "2021-12-28"), ((6,), "2022-09-30")}

# Share of public transport in the trips of all days by state, 2013/14 (Österreich unterwegs, annex C).
PUBLIC = {1: 0.068, 2: 0.054, 3: 0.106, 4: 0.077, 5: 0.096, 6: 0.095, 7: 0.098, 8: 0.128, 9: 0.354}


def fuel_prices(text: str) -> dict[int, float]:
    """Yearly mean price of petrol and diesel, EUR a litre, from the list of the ÖAMTC; a year may have a footnote mark ("2022**")."""
    rows = re.finditer(r"^\s+((?:19|20)\d\d)\**\s+(\d,\d+)\s+(\d,\d+)", text, re.MULTILINE)
    return {int(m[1]): (float(m[2].replace(",", ".")) + float(m[3].replace(",", "."))) / 2 for m in rows}


PRICE_COLUMNS = ["year", "season", "from", "price", "nominal", "status", "mark", "source"]


def marks(source: str, *more: str) -> str:
    """What a reader must know about a figure, separated by spaces: `press`, known only from the press; `mean`, of variants with prices of their own;
    `split`, a count for several states divided by their people; `doubtful`, hardly the same kind of count as the later ones."""
    found = [*more]
    if re.search(r"\b(press|ORF|APA)\b", source) and "Court of Audit" not in source:
        found.append("press")
    if "mean of the variants" in source:
        found.append("mean")
    return " ".join(found)


def ticket_prices(steps: list[list], prices: dict[int, float]) -> list[list]:
    """A row for each step and each new year: the price as sold loses value between the steps. `prices`: consumer prices, 2020 = 1."""
    rows, last = [], max(prices)
    for year in range(steps[0][0], last + 1):
        for season in range(4):
            step = [x for x in steps if (x[0], x[1]) <= (year, season)]
            if step and (season == 0 or step[-1][:2] == [year, season]):
                _, _, since, nominal, status, source = step[-1]
                rows.append([year, season, since, round(nominal / prices[year], 1), nominal, status, marks(source), source])
    return rows


def state_passes(people: dict[int, float], prices: dict[int, float], january: dict[tuple[int, int], float]) -> list[list]:
    """A row by state; a count for several states is split by their people. `people`: mean of the base year; `prices`: 2020 = 1.
    The passes before the ticket are scaled to the people of the base year. `january`: people by state and year."""
    rows = []
    for states, count in TICKETS_2024.items():
        for s in states:
            year, nominal = PASSES_BEFORE.get(s, (None, None))
            before = "" if year is None else round(nominal / prices[year], 1)
            part = count * people[s] / sum(people[x] for x in states)
            year, old = OLD_PASSES.get(s, (None, None))
            old = "" if year is None else round(old * people[s] / january[s, year] / 1e3, 3)
            rows.append([s, round(people[s] / 1e3, 1), round(part / 1e3, 1), before, nominal or "", PUBLIC[s], old])
    return sorted(rows)


def holder_rows(counts: dict, people: dict[tuple[int, int], float]) -> list[list]:
    """A row for each count. `people`: on 1 January by state and year; a count for several states is split by them."""
    january = {}
    for (s, y), n in people.items():
        january[s, y] = n
        january[0, y] = january.get((0, y), 0) + n
    last = max(y for _, y in january)

    def at(area: int, time: float) -> float:
        year = min(int(time), last - 1)
        # After the last count of the people their number of that day holds.
        part = min(time - year, 1.0)
        return january[area, year] * (1 - part) + january[area, year + 1] * part

    rows = []
    for areas, series in counts.items():
        for date, thousand, status, source in series:
            day = datetime.date.fromisoformat(date)
            time = day.year + (day.timetuple().tm_yday - 0.5) / (366 if day.year % 4 == 0 else 365)
            persons = {a: at(a, time) for a in areas}
            mark = marks(source, *["split"] * (len(areas) > 1), *["doubtful"] * ((areas, date) in DOUBTFUL))
            for a in areas:
                part = persons[a] / sum(persons.values())
                for category, n in enumerate(thousand if a == 0 else [sum(thousand)]):
                    adults = ADULTS[category] if a == 0 else sum(ADULTS)
                    rows.append([a, category, round(time, 3), date, round(n * part, 3), round(1e3 * n * part / persons[a] / adults, 6), status, mark, source])
    return sorted(rows)


def price_level(folder: pathlib.Path) -> dict[int, float]:
    """Consumer prices by year, 2020 = 1; the last year is the mean of its published months."""
    rows = [r for r in read(folder / "raw/eurostat/prc_hicp_aind.csv") if r["unit"] == "INX_A_AVG" and r["coicop"] == "CP00" and r["OBS_VALUE"]]
    index = {int(r["TIME_PERIOD"]): float(r["OBS_VALUE"]) for r in rows}
    level = {y: v / index[2020] for y, v in index.items() if y <= 2025}
    months = [float(r["OBS_VALUE"]) for r in read(folder / "raw/eurostat_prices/prc_hicp_minr.csv") if r["TIME_PERIOD"].startswith("2026")]
    level[2026] = level[2025] * sum(months) / len(months) / 100
    return level


def after_pandemic(year: int) -> float:
    """Against the base year; no change before the pandemic and after the last year of the record."""
    return round(PANDEMIC[min(max(year, min(PANDEMIC)), max(PANDEMIC))] / PANDEMIC[BASE_YEAR], 4)


def states(folder: pathlib.Path, out: pathlib.Path) -> None:
    """Tables of the tickets of the states."""
    level = price_level(folder)
    january = {(NUTS[r["geo"]], int(r["TIME_PERIOD"])): float(r["OBS_VALUE"]) for r in read(folder / "raw/eurostat/demo_r_d2jan.csv")}
    people = {s: (january[s, BASE_YEAR] + january[s, BASE_YEAR + 1]) / 2 for s in STATE_TICKET_STEPS}
    rows = [[s, *r] for s, steps in STATE_TICKET_STEPS.items() for r in ticket_prices(steps, level)]
    write(out / "state_tickets.csv", ["state", *PRICE_COLUMNS], rows)
    write(out / "holders.csv", ["area", "category", "time", "date", "holders_k", "share", "status", "mark", "source"], holder_rows(HOLDERS, january))
    write(out / "state_passes.csv", ["state", "people_k", "tickets_k", "before", "before_nominal", "public", "old_k"], state_passes(people, level, january))


def study(folder: pathlib.Path, out: pathlib.Path) -> None:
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
    times, mvo = ({r["link"]: float(r["minutes"]) for r in read(base / name) if float(r["trains"]) >= LEAST_TRAINS and r["link"] not in NOT_TIMETABLE}
                  for name in ("timetable.csv", "timetable_mvo.csv"))
    links += [rail_row(r, goods, people, times, mvo) for r in read(base / "rail.csv") if r["link"] not in NO_TRAINS]
    write(out / "links.csv", LINK_HEADER, links)
    write(out / "openings.csv", ["link", "from", "to", "km", "hours", "trains", "capacity", "tunnel_km", "year", "season", "opens", "source"], OPENINGS)

    index = {}
    for r in read(folder / "raw/eurostat/prc_hicp_aind.csv"):
        if r["unit"] == "INX_A_AVG" and r["coicop"] in ("CP00", "CP0731") and r["OBS_VALUE"]:
            index[r["coicop"], int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    trains = {int(r["TIME_PERIOD"]): float(r["OBS_VALUE"]) for r in read(folder / "raw/eurostat/rail_tf_trainmv.csv")
              if r["train"] == "TRN_PAS" and r["OBS_VALUE"]}
    fuel = fuel_prices((folder / "raw/oeamtc/jahreswerte.txt").read_text())
    real = lambda y: index["CP00", y] / index["CP00", BASE_YEAR]
    years = sorted(set(fuel) & {y for c, y in index if c == "CP00"} & {y for c, y in index if c == "CP0731"})
    nearest = lambda y: trains[min(trains, key=lambda x: abs(x - y))]
    fare = lambda y: index["CP0731", y] / index["CP0731", BASE_YEAR] / real(y)
    write(out / "history.csv", ["year", "fuel", "fare", "trains", "ordinary", "after"], [
        [y, round(fuel[y] / fuel[BASE_YEAR] / real(y), 4), round(fare(y), 4), round(nearest(y) / nearest(BASE_YEAR), 4),
         round(fare(min(y, LAST_ORDINARY)) / fare(LAST_ORDINARY), 4), after_pandemic(y)] for y in years])
    write(out / "tickets.csv", PRICE_COLUMNS, ticket_prices(TICKET_STEPS, price_level(folder)))
    write(out / "expense.csv", ["year", "meur", "sales_meur", "budget_meur", "status", "source"], EXPENSE)
    states(folder, out)
    print(f"{out}: {len(rows)} pairs, {len(links)} links ({sum(r[8] == 'count' for r in links)} with a count), {len(years)} years")


def check(links: list[dict], pairs: list[dict], openings: list[dict], graph: list[dict], nodes: list[dict]) -> list[str]:
    """What does not fit between the tables of the region and the transport links of a package."""
    known, ids = {n["node"] for n in nodes}, {g["link"]: g for g in graph}
    out = [f"links.csv: {r['link']} is no link of the package" for r in links if r["link"] not in ids]
    out += [f"links.csv: {r['link']} has other ends in the package" for r in links
            if r["link"] in ids and (r["from"], r["to"]) != (ids[r["link"]]["from"], ids[r["link"]]["to"])]
    out += [f"links.csv: {g} is missing" for g, r in ids.items()
            if r["mode"] in ("road", "rail") and g not in {x["link"] for x in links} | NO_TRAINS]
    out += [f"pairs.csv: unknown node {n}" for n in sorted({r[k] for r in pairs for k in ("from", "to")} - known)]
    out += [f"pairs.csv: unknown market {m}" for m in sorted({r["market"] for r in pairs} - set(MARKETS))]
    own = {r["link"] for r in links}
    out += [f"openings.csv: {r['link']} has no ends" for r in openings if r["link"] not in own and not {r["from"], r["to"]} <= known]
    return out


def from_mvo(links: list[dict]) -> list[str]:
    """Links whose time comes from the timetable of the Mobilitätsverbünde Österreich (licence: CREDITS.md, row 98)."""
    return [r["link"] for r in links if r["time"] == "mvo"]


def package(region: pathlib.Path, folder: pathlib.Path) -> None:
    source, transport = region / "passengers", folder / "transport"
    names = ["links.csv", "pairs.csv", "openings.csv", "history.csv", "tickets.csv", "state_tickets.csv", "state_passes.csv", "holders.csv", "expense.csv"]
    faults = check(*(read(source / n) for n in names[:3]), read(transport / "links.csv"), read(transport / "nodes.csv"))
    if faults:
        raise SystemExit("\n".join(faults))
    target = transport / "passengers"
    target.mkdir(exist_ok=True)
    for n in names:
        (target / n).write_bytes((source / n).read_bytes())
    marked = from_mvo(read(target / "links.csv"))
    print(f"passengers: {target}; {len(marked)} values under the MVO licence (CREDITS.md, row 98){': ' if marked else ''}{', '.join(marked)}")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = p.add_subparsers(dest="step", required=True)
    a = s.add_parser("study")
    a.add_argument("--study", type=pathlib.Path, required=True)
    a.add_argument("--out", type=pathlib.Path, required=True)
    a = s.add_parser("states", help="only the tables of the tickets of the states")
    a.add_argument("--study", type=pathlib.Path, required=True)
    a.add_argument("--out", type=pathlib.Path, required=True)
    a = s.add_parser("timetable")
    a.add_argument("--gtfs", type=pathlib.Path, required=True)
    a.add_argument("--nodes", type=pathlib.Path, required=True)
    a.add_argument("--study", type=pathlib.Path, required=True)
    a.add_argument("--mvo", action="store_true", help="the file is the timetable of all operators; writes base/timetable_mvo.csv")
    a = s.add_parser("package")
    a.add_argument("--region", type=pathlib.Path, required=True)
    a.add_argument("--package", type=pathlib.Path, required=True)
    args = p.parse_args()
    if args.step == "study":
        study(args.study, args.out)
    elif args.step == "states":
        states(args.study, args.out)
    elif args.step == "timetable":
        timetable(args.gtfs, args.nodes, args.study, args.mvo)
    else:
        package(args.region, args.package)


if __name__ == "__main__":
    main()
