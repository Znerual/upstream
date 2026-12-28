#!/usr/bin/env python3
"""Turns the share market and the simulated news on in the region tables that economy_fixture.py wrote to OUT, and lists three of its
invented firms (docs/modules/market.md). The failures of firms pass through the firm network there (`[chains]`, docs/modules/economy.md, 6b), and the
travel of persons is on (`couplings.passengers`, 5e).

    uv run -q --no-project python -I frontend/tools/market_fixture.py OUT
"""

import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

tables = sorted(Path(sys.argv[1]).glob("regions/*/economy2.toml"))
for region in {p.parent for p in tables} - {Path(sys.argv[1]) / "regions/common"}:
    for name in ("market.toml", "news.toml"):
        text = re.sub(r"(?m)^enabled = false$", "enabled = true", (region / name).read_text())
        text = re.sub(r"(?ms)^value = \[.*?^\]$", 'value = ["T0", "T1", "T2"]', text)
        (region / name).write_text(text)
# The recorded tickets stand below the travel (ticket_history.gd); their model stays off.
for package in Path(sys.argv[1]).glob("*/transport/passengers"):
    for name in ("tickets.csv", "state_tickets.csv", "holders.csv", "expense.csv"):
        shutil.copy(ROOT / "regions/austria/passengers" / name, package)
rules = Path(sys.argv[1]) / "regions/common/economy2.toml"
text, found = re.subn(r"(?m)^(enabled|slow_links|passengers) = \{ value = false", r"\1 = { value = true", rules.read_text())
if found != 3:
    sys.exit(f"market fixture: {found} of 3 switches of the firm network and the travel in {rules}")
rules.write_text(text)
print("market fixture")
