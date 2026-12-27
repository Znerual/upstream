"""Grid ties between the states and electricity balance of every state, for the outage model (docs/modules/outage.md).

Format conversion, spatial join and sums only. Three commands:

ties   Sums the transfer capacity of the 220 and 380 kV lines between the federal states and to each neighbouring country.
       Input: buses.csv and lines.csv of the "Prebuilt Electricity Network for PyPSA-Eur based on OpenStreetMap Data" v0.7
       (Xiong, Neumann, Brown; Zenodo https://doi.org/10.5281/zenodo.18619025, ODbL 1.0). The state of a bus is the state of the
       unit under it, or of the nearest unit with a state (units-energy.csv). Lines under construction are left out. The
       capacity is the thermal rating `s_nom`; the security factor is a parameter of the model, not of this table.
       OUT.csv is a derived database under the ODbL (share-alike, (c) OpenStreetMap contributors) and stays a file of its own.
load   Reads the sheet "Elektrische_Energie" of the energy balance of every state (Statistik Austria, Energiebilanzen der
       Bundeslaender, <State>DatenPublikation.ods) and writes the last year: consumption by sector, use of the energy sector,
       losses and generation by source, MWh.
years  The same sheets, every year FROM to TO: consumption with the energy sector and losses, and generation by source of every state,
       MWh, for the test of the grid between regions (docs/modules/power.md, section 5). Not a table of the game.

Usage: uv run --project pipeline python -I pipeline/outage_tables.py ties GRID_DIR LABELS_PREFIX UNITS_ENERGY.csv ISO2 OUT.csv
       uv run --project pipeline python -I pipeline/outage_tables.py load OUT.csv CODE=NAME=FILE.ods [CODE=NAME=FILE.ods ...]
       uv run --project pipeline python -I pipeline/outage_tables.py years OUT.csv FROM TO CODE=NAME=FILE.ods [...]
"""

import argparse
import csv
import json
import pathlib
import zipfile
from xml.etree.ElementTree import iterparse

import numpy as np
import pandas as pd
from pyproj import Transformer

NO_UNIT = 0xFFFFFFFF
TABLE = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}"
OFFICE = "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}"
SHEET = "Elektrische_Energie"
BALANCE_MWH = "Energiebilanz – in MWh"
SECTORS_MWH = "Sektoraler Energetischer Endverbrauch – in MWh"
# Column of OUT.csv: label of the sector block of the sheet.
SECTORS = {
    "steel": "Eisen- und Stahlerzeugung", "chemicals": "Chemie und Petrochemie", "nonferrous": "Nicht Eisen Metalle",
    "minerals": "Steine und Erden, Glas", "vehicles": "Fahrzeugbau", "machinery": "Maschinenbau", "mining": "Bergbau",
    "food": "Nahrungs- und Genußmittel, Tabak", "paper": "Papier und Druck", "wood": "Holzverarbeitung", "construction": "Bau",
    "textiles": "Textil und Leder", "other_industry": "Sonst. Produzierender Bereich", "rail": "Eisenbahn",
    "road": "Sonstiger Landverkehr", "pipelines": "Transport in Rohrfernleitungen", "shipping": "Binnenschiffahrt",
    "aviation": "Flugverkehr", "services": "Öffentliche und Private Dienstleistungen", "households": "Private Haushalte",
    "agriculture": "Landwirtschaft",
}


def state_of_points(labels: np.ndarray, transform: list[float], x, y, state: list[str]) -> list[str]:
    """State of the unit under every point; without one (outside, or a unit without a state) that of the nearest cell with one."""
    known = np.array([bool(s) for s in state])
    cell_known = (labels != NO_UNIT) & known[np.where(labels == NO_UNIT, 0, labels)]
    rows, cols = np.nonzero(cell_known)
    x0, dx, _, y0, _, dy = transform
    result = []
    for px, py in zip(x, y):
        c, r = int((px - x0) // dx), int((py - y0) // dy)
        if not (0 <= r < labels.shape[0] and 0 <= c < labels.shape[1] and cell_known[r, c]):
            k = int(np.argmin((rows - r) ** 2 + (cols - c) ** 2))
            r, c = rows[k], cols[k]
        result.append(state[labels[r, c]])
    return result


def tie_sums(buses: pd.DataFrame, lines: pd.DataFrame, iso2: str) -> pd.DataFrame:
    """Thermal ratings summed over the lines between two areas (a state of the country, or a neighbouring country).
    `buses`: index bus_id, columns country and state."""
    area = buses.state.where(buses.country == iso2, buses.country)
    home = buses.country == iso2
    ends = lines[lines.bus0.isin(buses.index) & lines.bus1.isin(buses.index)]
    ends = ends[~ends.under_construction.astype(str).str.lower().str.startswith("t")]
    ends = ends[home[ends.bus0].to_numpy() | home[ends.bus1].to_numpy()]
    a, b = area[ends.bus0].to_numpy(), area[ends.bus1].to_numpy()
    # States first (digits sort before letters), so that a neighbour is always in the second column.
    pairs = pd.DataFrame({"from": np.minimum(a, b), "to": np.maximum(a, b), "s_nom_mva": ends.s_nom.to_numpy(),
                          "circuits": ends.circuits.to_numpy()})
    pairs = pairs[pairs["from"] != pairs["to"]]
    return pairs.groupby(["from", "to"], as_index=False).agg(lines=("s_nom_mva", "size"), circuits=("circuits", "sum"),
                                                              s_nom_mva=("s_nom_mva", "sum"))


def sheet(path: pathlib.Path, name: str) -> list[list[str]]:
    """Rows of one sheet of an .ods file, read as a stream (the balances unpack to 300 MB each)."""
    rows, current = [], None
    with zipfile.ZipFile(path) as archive, archive.open("content.xml") as content:
        for event, element in iterparse(content, events=("start", "end")):
            if event == "start" and element.tag == TABLE + "table":
                current = element.get(TABLE + "name")
            elif event == "end" and element.tag == TABLE + "table-row":
                if current == name:
                    row = []
                    for cell in element:
                        repeat = int(cell.get(TABLE + "number-columns-repeated", "1"))
                        value = cell.get(OFFICE + "value") or "".join(cell.itertext())
                        row += [value] * (repeat if repeat < 200 else 1)
                    rows.append(row)
                element.clear()
            elif event == "end" and element.tag == TABLE + "table":
                element.clear()
                if current == name:
                    return rows
    raise SystemExit(f"{path}: no sheet {name}")


def block(rows: list[list[str]], title: str, wanted: int | None = None) -> tuple[int, list[tuple[str, float]]]:
    """The year `wanted` (None: the last one) and its values (label, value) of the block that starts with `title`, up to the next
    title."""
    start = next(i for i, r in enumerate(rows) if r and r[0].strip().startswith(title))
    years = [c for c in rows[start][1:] if c and (wanted is None or float(c) == wanted)]
    if not years:
        raise SystemExit(f"{title}: no year {wanted}")
    column = max(i for i, c in enumerate(rows[start]) if c == years[-1])
    values = []
    for row in rows[start + 1:]:
        label = row[0].strip() if row else ""
        if " – in " in label:
            break
        if label and len(row) > column:
            text = row[column]
            values.append((label, float(text) if text not in (".", "") else 0.0))
    return int(float(years[-1])), values


def balance(rows: list[list[str]], wanted: int | None = None) -> dict[str, float]:
    """Year, consumption by sector, use of the energy sector, losses and generation by source of a state, MWh."""
    year, sectors = block(rows, SECTORS_MWH, wanted)
    by_label = dict(sectors)
    out = {"year": year} | {key: by_label[label] for key, label in SECTORS.items()}
    _, lines = block(rows, BALANCE_MWH, wanted)
    out["energy_sector"] = dict(lines)["Verbrauch des Sektors Energie"]
    out["losses"] = dict(lines)["Transportverluste"]
    labels = [label for label, _ in lines]
    output = lines[labels.index("Umwandlungsausstoß") + 1:labels.index("Verbrauch des Sektors Energie")]
    total = dict(lines)["Umwandlungsausstoß"]
    # Every source appears once per plant class (public and own generation, with and without heat): sum over them.
    for key, label in (("hydro", "aus Wasserkraft"), ("wind", "aus Wind"), ("pv", "aus PV")):
        out["gen_" + key] = sum(v for name, v in output if name == label)
    out["gen_thermal"] = total - out["gen_hydro"] - out["gen_wind"] - out["gen_pv"]
    return out


FOSSIL = ("aus Steinkohle", "aus Braunkohle", "aus Öl", "aus Erdgas")


def year_row(rows: list[list[str]], year: int) -> dict[str, float]:
    """Consumption with the energy sector and losses, and generation by source of a state in `year`, MWh."""
    b = balance(rows, year)
    lines = block(rows, BALANCE_MWH, year)[1]
    labels = [label for label, _ in lines]
    output = lines[labels.index("Umwandlungsausstoß") + 1:labels.index("Verbrauch des Sektors Energie")]
    fossil = sum(v for name, v in output if name in FOSSIL)
    return {"year": year, "use": sum(b[k] for k in SECTORS) + b["energy_sector"] + b["losses"], "hydro": b["gen_hydro"],
            "wind": b["gen_wind"], "pv": b["gen_pv"], "fossil": fossil, "other": b["gen_thermal"] - fossil}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    ties = commands.add_parser("ties")
    for name in ("grid", "labels", "units_energy"):
        ties.add_argument(name, type=pathlib.Path)
    ties.add_argument("iso2")
    ties.add_argument("out", type=pathlib.Path)
    load = commands.add_parser("load")
    load.add_argument("out", type=pathlib.Path)
    load.add_argument("states", nargs="+")
    years = commands.add_parser("years")
    years.add_argument("out", type=pathlib.Path)
    years.add_argument("first", type=int)
    years.add_argument("last", type=int)
    years.add_argument("states", nargs="+")
    args = parser.parse_args()

    if args.command == "ties":
        buses = pd.read_csv(args.grid / "buses.csv", quotechar="'").set_index("bus_id")
        lines = pd.read_csv(args.grid / "lines.csv", quotechar="'",
                            usecols=["bus0", "bus1", "circuits", "s_nom", "under_construction"])
        header = json.loads(args.labels.with_suffix(".json").read_text())
        labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(header["rows"], header["cols"])
        state = pd.read_csv(args.units_energy, dtype={"state": str}, keep_default_na=False).state.tolist()
        home = buses[buses.country == args.iso2]
        x, y = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True).transform(home.x.to_numpy(), home.y.to_numpy())
        buses["state"] = ""
        buses.loc[home.index, "state"] = state_of_points(labels, header["transform"], x, y, state)
        table = tie_sums(buses, lines, args.iso2)
        with open(args.out, "w", newline="") as f:
            f.write("# Transfer capacity (thermal ratings) between states and to neighbouring countries: 220 and 380 kV lines.\n"
                    "# Derived database under the Open Database License (ODbL) 1.0, (c) OpenStreetMap contributors; kept as a file of its own.\n"
                    "# Source: PyPSA-Eur prebuilt network from OpenStreetMap v0.7, https://doi.org/10.5281/zenodo.18619025\n"
                    "# Written by pipeline/outage_tables.py ties; do not edit.\n")
            table.to_csv(f, index=False, float_format="%.0f")
        print(table.to_string(index=False))
        return

    if args.command == "years":
        rows = []
        for text in args.states:
            code, _, path = text.split("=", 2)
            table = sheet(pathlib.Path(path), SHEET)
            rows += [{"state": code} | year_row(table, y) for y in range(args.first, args.last + 1)]
        pd.DataFrame(rows).to_csv(args.out, index=False, float_format="%.0f")
        return

    records = []
    for text in args.states:
        code, name, path = text.split("=", 2)
        records.append({"state": code, "name": name} | balance(sheet(pathlib.Path(path), SHEET)))
    with open(args.out, "w", newline="") as f:
        f.write("# Electricity by state, MWh: consumption by sector, energy sector, losses, generation by source.\n"
                "# Source: STATISTIK AUSTRIA, Energiebilanzen der Bundeslaender (sheet Elektrische Energie, last year), summed.\n"
                "# Written by pipeline/outage_tables.py load; do not edit.\n")
        writer = csv.DictWriter(f, fieldnames=list(records[0]))
        writer.writeheader()
        for r in records:
            writer.writerow({k: round(v) if isinstance(v, float) else v for k, v in r.items()})
    print(f"{len(records)} states, {sum(sum(r[k] for k in SECTORS) for r in records) / 1e6:.2f} TWh of final consumption")


if __name__ == "__main__":
    main()
