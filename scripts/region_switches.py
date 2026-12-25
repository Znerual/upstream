"""A copy of regions/ with some values set differently, for checks of a switch that is off by default (scripts/gate.sh --with).

Usage: python -I scripts/region_switches.py REGIONS OUT FILE:KEY=VALUE[,FILE:KEY=VALUE...]
  FILE   table without its ending, e.g. austria/market or common/economy2
  KEY    path of the value; of an entry with value, status and source the value is set
  VALUE  as in TOML: true, 0.4, "table"
Example: austria/market:enabled=true,common/economy2:chains.enabled=true

The files of the copy are links to the originals except those changed. A key that does not exist, a value that is set already and
a change of anything else are errors.
"""

import re
import sys
import tomllib
from pathlib import Path


def flat(table: dict, prefix: str = "") -> dict:
    """Every value under its dotted path."""
    out = {}
    for key, value in table.items():
        if isinstance(value, dict):
            out |= flat(value, f"{prefix}{key}.")
        else:
            out[prefix + key] = value
    return out


def changed(text: str, key: str, value: str) -> str:
    """The table with the value at `key`, where it stands in one line."""
    before = flat(tomllib.loads(text))
    path = next((p for p in (key, f"{key}.value") if p in before), None)
    if path is None:
        raise SystemExit(f"no value {key}")
    wanted = tomllib.loads(f"x = {value}")["x"]
    if before[path] == wanted:
        raise SystemExit(f"{key} is {value} already")
    lines = text.splitlines(keepends=True)
    for i, line in enumerate(lines):
        for start in re.finditer(r"=\s*", line):
            old = re.match(r'"(?:[^"\\]|\\.)*"|[^\s,}#]+', line[start.end() :])
            if old is None:
                continue
            new = line[: start.end()] + value + line[start.end() + old.end() :]
            try:
                after = flat(tomllib.loads("".join([*lines[:i], new, *lines[i + 1 :]])))
            except tomllib.TOMLDecodeError:
                continue
            if after == before | {path: wanted}:
                return "".join([*lines[:i], new, *lines[i + 1 :]])
    raise SystemExit(f"{key} does not stand in one line")


def main() -> None:
    regions, out, switches = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), sys.argv[3]
    for source in regions.rglob("*"):
        target = out / source.relative_to(regions)
        if source.is_dir():
            target.mkdir(parents=True, exist_ok=True)
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.symlink_to(source)
    for switch in switches.split(","):
        match = re.fullmatch(r"([\w/-]+):([\w.-]+)=(.+)", switch)
        if match is None:
            raise SystemExit(f"{switch!r} is not FILE:KEY=VALUE")
        name, key, value = match.groups()
        path = out / f"{name}.toml"
        if not path.exists():
            raise SystemExit(f"no table {name}")
        text = changed(path.read_text(), key, value)
        path.unlink()
        path.write_text(text)
        print(f"{name}: {key} = {value}")


if __name__ == "__main__":
    main()
