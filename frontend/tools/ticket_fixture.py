#!/usr/bin/env python3
"""Turns the travel of persons and the national flat-rate ticket on in the tables that economy_fixture.py wrote to OUT, and adds the scenario
`ticket-check`, which begins in 2023 with the recorded ticket in force (docs/modules/economy.md, section 5e).

    uv run -q --no-project python -I frontend/tools/ticket_fixture.py OUT [states|history]

`states` also turns on the tickets of the nine states, with their prices and passes of `regions/austria/passengers/`, and adds journeys inside each
state: without them such a ticket has nothing to act on.
`history` leaves every switch as in the game that is shipped (the tickets without the travel of persons), and adds only the recorded tables and the
scenario `ticket-history`, which begins in 2021, before the national ticket.

The prices of the ticket are those of `regions/austria/passengers/tickets.csv`. The journeys are invented like the rest of the package, with so
many by railway that some trains are crowded.
"""

import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def changed(path: Path, pattern: str, new: str, count: int) -> None:
    text, found = re.subn(pattern, new, path.read_text())
    if found != count:
        sys.exit(f"ticket fixture: {found} of {count} places of {pattern!r} in {path}")
    path.write_text(text)


def scenario(out: Path, name: str, year: int) -> None:
    """Adds the first scenario once more under another name and from another year."""
    scenarios = out / "regions/austria/scenarios.toml"
    text = scenarios.read_text()
    first = "[[scenario]]" + text.split("[[scenario]]")[1]
    for old, new in (("recovery", name), ("start_year = 1950", f"start_year = {year}"), ("end_year = 1970", "end_year = 2060"), ("first_election_year = 1966", "first_election_year = 2027")):
        if old not in first:
            sys.exit(f"ticket fixture: no {old!r} in the first scenario")
        first = first.replace(old, new, 1)
    scenarios.write_text(text + "\n" + first)


def record(out: Path) -> None:
    for package in out.glob("*/transport/passengers"):
        for name in ("tickets.csv", "state_tickets.csv", "holders.csv", "expense.csv"):
            shutil.copy(ROOT / "regions/austria/passengers" / name, package)


def main() -> int:
    if sys.argv[2:] == ["history"]:
        record(Path(sys.argv[1]))
        for package in Path(sys.argv[1]).glob("*/transport/passengers"):
            shutil.copy(ROOT / "regions/austria/passengers/state_passes.csv", package)
        scenario(Path(sys.argv[1]), "ticket-history", 2021)
        print("ticket fixture")
        return 0
    out, states = Path(sys.argv[1]), sys.argv[2:] == ["states"]
    common = out / "regions/common"
    changed(common / "economy2.toml", r"(?m)^passengers = \{ value = false", "passengers = { value = true", 1)
    changed(common / "passengers.toml", r"(?m)^\[tickets\]\nenabled = false$", "[tickets]\nenabled = true", 1)
    if states:
        changed(common / "passengers.toml", r"(?m)^\[state_tickets\]\nenabled = false$", "[state_tickets]\nenabled = true", 1)
    for package in out.glob("*/transport/passengers"):
        for name in ("tickets.csv", "holders.csv"):
            shutil.copy(ROOT / "regions/austria/passengers" / name, package)
        (package / "history.csv").write_text("year,fuel,fare,trains,ordinary\n1950,1,1,1,1\n2024,1,1,1,1\n")
        # Cars, railway and other public transport by pair: three times the railway journeys, on the first pairs still more.
        head, *rows = (package / "pairs.csv").read_text().splitlines()
        cells = [row.split(",") for row in rows]
        for row in cells:
            row[4] = "3200" if row[1] == "N0" else "1200"
        if states:
            for name in ("state_tickets.csv", "state_passes.csv"):
                shutil.copy(ROOT / "regions/austria/passengers" / name, package)
            places = sorted({row[k] for row in cells for k in (1, 2)})
            cells += [["work", n, n, "200000", "20000", "60000", "10", "15", "6"] for n in places]
        (package / "pairs.csv").write_text("\n".join([head, *(",".join(row) for row in cells)]) + "\n")
    scenario(out, "ticket-check", 2023)
    print("ticket fixture")
    return 0


if __name__ == "__main__":
    sys.exit(main())
