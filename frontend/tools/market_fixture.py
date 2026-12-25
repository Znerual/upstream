#!/usr/bin/env python3
"""Turns the share market and the simulated news on in the region tables that economy_fixture.py wrote to OUT, and lists three of its
invented firms (docs/modules/market.md).

    uv run -q --no-project python -I frontend/tools/market_fixture.py OUT
"""

import re
import sys
from pathlib import Path

tables = sorted(Path(sys.argv[1]).glob("regions/*/economy2.toml"))
for region in {p.parent for p in tables} - {Path(sys.argv[1]) / "regions/common"}:
    for name in ("market.toml", "news.toml"):
        text = re.sub(r"(?m)^enabled = false$", "enabled = true", (region / name).read_text())
        text = re.sub(r"(?ms)^value = \[.*?^\]$", 'value = ["T0", "T1", "T2"]', text)
        (region / name).write_text(text)
print("market fixture")
