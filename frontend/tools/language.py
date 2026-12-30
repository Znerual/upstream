#!/usr/bin/env python3
"""Catalogues of the translation (docs/modules/language.md): finds the player's text in the scripts, the
Rust sources and the region tables and compares it with the catalogues `frontend/lang/<language>/*.po`.

    uv run -q --no-project python frontend/tools/language.py check    missing, unused and faulty entries
    uv run -q --no-project python frontend/tools/language.py update   write missing entries (empty) and references
    uv run -q --no-project python frontend/tools/language.py todo [FILE]   the entries without a translation

A source text is the key. Catalogues: `scripts.po` (frontend/scripts, news captions, pieces of music), `rules.po` (regions),
`simulation.po` (Rust), and `patterns.po`, written by hand: texts that the code puts together from
parts, so that no source holds them in one piece.
"""

import ast
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LANG = ROOT / "frontend/lang"
CATALOGUES = ("scripts", "rules", "simulation")

# --- what is text ------------------------------------------------------------------------------

#: Scripts without text for the player.
NO_TEXT_SCRIPTS = re.compile(r"(_checks|^smoke.*|^check_.*|^make_theme|^load_timing|^data_paths|^ink_box)\.gd$")
#: Lines of a script whose strings are not shown.
NO_TEXT_LINES = re.compile(
    r"push_error|push_warning|printerr|\bprint\(|preload\(|\bload\(|create_from_string|\.compile\(|OS\.|theme_type_variation|"
    r"Native\.make|\.set_(color|constant|stylebox|font|font_size|type_variation)\(|^\s*##|shader|cfg\.(get|set)_value|is_class|res://|^const \w*FONT_FILES"
)
#: Rust modules whose text is never shown in the game: exporters, tools, file formats.
NO_TEXT_RUST = re.compile(
    r"(^|/)(bin/|tests|.*_tests|.*_export|export|flood_cache|package|package_manifest|package_api|snapshot|geology|terrain|"
    r"params|assembly|data|normals|language|feature_classes|save_tests)"
)
#: Rust files of the simulation crate that name things for the player.
SIM_TEXT = ["observe/observation.rs", "observe/knowledge.rs", "amoc.rs"]
#: Text fields of the region tables: file name -> fields (dotted paths end with them), "*" for all but
#: those with a minus.
TABLES = {
    "common/advisors.toml": {"name", "quiet", "text"},
    "common/amoc.toml": {"probability"},
    "common/climate_game.toml": {"name"},
    "common/explain.toml": {"*"},
    "common/feature_classes.toml": {"name", "what", "source", "years", "cases_are", "unit", "draw", "because"},
    "common/food.toml": {"name"},
    "common/groups.toml": {"name"},
    "common/knowledge_tree.toml": {"name", "tier_names", "health_surveillance", "oral_rehydration", "multi_decade_plume",
        "emission_scenario_sliders"},
    "common/landscape.toml": {"name", "note"},
    "common/modes.toml": {"name", "note", "text"},
    "common/politics.toml": {"*", "-id", "-status", "-source", "-group", "-law", "-stricter", "-looser", "-field"},
    "common/policies.toml": {"name", "explain", "text", "off"},
    "austria/state_tickets.toml": {"name", "explain", "text", "off"},
    "common/projects.toml": {"name", "capacity_unit"},
    "common/site_sources.toml": {"*"},
    "common/stations.toml": {"name"},
    "common/treaties.toml": {"name", "explain"},
    "common/views.toml": {"name", "description", "note"},
    "common/news.toml": {"label", "headline", "deck", "story", "after_supplier", "after_customer"},
    "common/world_events.toml": {"label", "headline", "deck", "story", "reason"},
    "austria/catchment_titles.toml": {"*"},
    "austria/market.toml": {"index_name"},
    "austria/population_abroad.toml": {"name"},
    "austria/scenarios.toml": {"title", "briefing", "task", "text"},
    "austria/society.toml": {"name", "capital_city", "rivers"},
    "austria/supply.toml": {"name"},
    "austria/world_events.toml": {"label", "headline", "deck", "story", "reason"},
}
NOT_TEXT = LANG / "not-text.txt"  # strings that the search finds and the player never reads


#: Faults of a file or a table, for whoever makes a package: they stay English.
TECHNICAL = re.compile(
    r"^(?!cannot |the save |Station |the kept )[^{]*\{e\}|:\?\}|\.(toml|csv|json|bin|sh)\b|^(unknown|bad(?! relations)|cannot(?! (save|write|start))|empty|negative|duplicate) |^(event|node|view|preset|feature|scenario|reference) ?'?\{|"
    r"^(energy|food|site|code) (history|map)|^(history|size steps|start|scoring|karst parameters|AMOC pattern|demand (years|table))\b|^no (demand|forcing|state|value|source|status|column)\b|"
    r"^(score weights|anchors|grades must|quality table|weather generator has|shares file|history entry|prerequisites contain|band multiplier|duplicate)|"
    r"^(enact|repeal|build|motion|enforcement|propose|law|work) \{|expected \w+=|is missing$|column \{|^expected "
)


def is_text(s: str) -> bool:
    """Words for the player, not an identifier, a path or a pattern."""
    words = re.findall(r"[A-Za-zÄÖÜäöüß]{2,}", re.sub(r"%[-+0-9.*]*[sdf]|\{[^}]*\}", " ", s))
    if not words or TECHNICAL.search(s) or re.search(r"\\\\|\(\?|^res:|^user:|^UPSTREAM_|^#[0-9a-f]|^--|://", s):
        return False
    if " " in s.strip():
        return True
    return bool(re.fullmatch(r"[A-ZÄÖÜ][a-zäöüß\-]+[.:?!]?|\W*[A-ZÄÖÜ][a-z\-]+\W*", s.strip()))


#: A single word in small letters, with a space or a sign around it.
SMALL_WORD = re.compile(r"[ (,;:.]*[a-zäöü][a-zäöüß\-]+[ ),;:.]*")


def is_branch(s: str, before: str, after: str) -> bool:
    """A small word as one of two answers: `"met" if done else "missed"`, `if done { "met" } else { "missed" }`, or given to a variable
    for a text (`var word := "hostile"`). Such a word goes into a sentence; elsewhere a word in small letters is mostly a name of the code. Those that are names here too stand in
    not-text.txt."""
    if not SMALL_WORD.fullmatch(s) or s.strip(" (),;:.") in ("s", "es", "ies"):
        return False
    script = re.match(r"\s+if\b(?!.*:\s*$)", after) or re.search(r"\belse \(?\s*$|\b(word|text|line|label)\s*:?=\s*$", before)
    rust = re.search(r"\{\s*$", before) and re.match(r"\s*\}", after) and re.search(r"\bif [^;]*\{\s*$|\belse\s*\{\s*$", before)
    return bool(script or rust)


def plain(s: str) -> str:
    """The spelling under which the game looks a text up (upstream-language, `plain`)."""
    for a, b in (("\u00a0", " "), ("m³", "m3"), ("m²", "m2"), ("degrees C", "°C"), ("deg C", "°C"), ("degC", "°C"), ("+/-", "±"), ("+-", "±")):
        s = s.replace(a, b)
    return s


# --- sources -----------------------------------------------------------------------------------


def script_texts():
    """(text, reference) of the GDScript files."""
    string = re.compile(r'"((?:[^"\\]|\\.)*)"')
    for path in sorted((ROOT / "frontend/scripts").glob("*.gd")):
        if NO_TEXT_SCRIPTS.search(path.name):
            continue
        table = False  # in a table of texts ("const TEXTS := {"): every value is text, a single word too
        for number, line in enumerate(path.read_text().split("\n"), 1):
            table = (table and not line.startswith("}")) or bool(re.match(r"const (T|\w*TEXTS?|LABELS|\w*_WORDS|\w*_NAMES) := \{", line))
            if NO_TEXT_LINES.search(line) or line.lstrip().startswith("#"):
                continue
            for m in string.finditer(line):
                before, after = line[: m.start()], line[m.end() :]
                # Comments after code, keys and comparisons.
                if re.search(r"(?<!\")#(?![0-9a-f]{3,8}\b)[^\"]*$", before) and before.count('"') % 2 == 0:
                    break
                raw = m.group(1)
                text = ast.literal_eval('"' + raw.replace("\\$", "$") + '"') if "\\" in raw else raw
                if re.match(r"\s*:(?!=)", after) and " " not in text:
                    continue
                if re.search(r"(\.get|has|get_node|find_children|is_action|contains|begins_with|ends_with|trim_\w+|_override)\(\s*$|[\w\])]\[\s*$", before):
                    continue
                word = table and re.search(r":\s*$", before) and re.search(r"[a-z]{2}", text)
                if word or is_text(text) or is_branch(text, before, after):
                    yield text, f"frontend/scripts/{path.name}:{number}"
    for section, fields in (
        (ROOT / "frontend/assets/news/credits.cfg", "title|caption|credit"),
        (ROOT / "frontend/assets/music/playlist.cfg", "title|composer|performer|licence"),
    ):
        for number, line in enumerate(section.read_text().split("\n"), 1):
            m = re.match(rf'({fields})\s*=\s*"(.*)"\s*$', line)
            if m:
                yield m.group(2).replace('\\"', '"'), f"{section.relative_to(ROOT)}:{number}"


def table_texts():
    """(text, reference) of the region tables."""
    def walk(value, key, wanted):
        if isinstance(value, dict):
            for k, v in value.items():
                yield from walk(v, k, wanted)
        elif isinstance(value, list):
            for v in value:
                yield from walk(v, key, wanted)
        elif isinstance(value, str) and "-" + key not in wanted and ("*" in wanted or key in wanted):
            yield value

    for name, wanted in TABLES.items():
        path = ROOT / "regions" / name
        for text in walk(tomllib.loads(path.read_text()), "", wanted):
            if re.search(r"[A-Za-z]{2}", re.sub(r"\{\w*\}", "", text)):
                yield text, f"regions/{name}"


def rust_strings(source: str):
    """(text, line, the code before it) of every string literal outside comments and tests."""
    i, line, n = 0, 1, len(source)
    code_start = 0
    while i < n:
        c = source[i]
        if source.startswith("//", i):
            i = source.find("\n", i)
            if i < 0:
                return
        elif source.startswith("/*", i):
            end = source.find("*/", i)
            line += source.count("\n", i, end)
            i = end + 2
        elif c == "'" and re.match(r"'(\\.[^']*|[^'\\])'", source[i : i + 12]):
            i += re.match(r"'(\\.[^']*|[^'\\])'", source[i : i + 12]).end()
        elif m := re.match(r'r(#*)"', source[i:]):
            close = '"' + m.group(1)
            end = source.find(close, i + m.end())
            line += source.count("\n", i, end)
            i = end + len(close)
        elif c == '"':
            j, out, at = i + 1, [], line
            while source[j] != '"':
                if source[j] == "\\":
                    e = source[j + 1]
                    if e == "\n":
                        j += 2
                        line += 1
                        while source[j] in " \t\n":
                            line += source[j] == "\n"
                            j += 1
                        continue
                    if e == "u":
                        end = source.find("}", j)
                        out.append(chr(int(source[j + 3 : end], 16)))
                        j = end + 1
                        continue
                    out.append({"n": "\n", "t": "\t", "r": "\r", "0": "\0"}.get(e, e))
                    j += 2
                    continue
                line += source[j] == "\n"
                out.append(source[j])
                j += 1
            yield "".join(out), at, source[max(code_start, i - 160) : i], source[j + 1 : j + 12]
            i = j + 1
        else:
            line += c == "\n"
            i += 1


def rust_texts():
    """(text, reference) of the Rust sources of the game."""
    files = sorted((ROOT / "sim/upstream-godot/src").rglob("*.rs")) + sorted((ROOT / "sim/upstream-game/src").rglob("*.rs"))
    files += [ROOT / "sim/upstream-sim/src" / f for f in SIM_TEXT]
    for path in files:
        name = path.relative_to(ROOT / "sim").as_posix()
        if NO_TEXT_RUST.search(name.split("/src/")[1]):
            continue
        source = re.split(r"#\[cfg\(test\)\]\s*(#\[[^\]]*\]\s*)*mod \w+\s*\{", path.read_text())[0]
        for text, number, before, after in rust_strings(source):
            if re.search(r"(expect|panic!|unreachable!|assert\w*!|debug_assert\w*!|eprintln!|println!|var|var_os|\.set|\.get|alias|rename|include_str!|class)\(?\s*$"
                         r"|\bassert\w*!\([^;]*$|eprintln!\($|#\[[^\]]*$|(expect|panic!|unreachable!)\(\s*(&?format!\(\s*)?$", before):
                continue
            if is_text(text) or is_branch(text, before, after):
                yield text, f"sim/{name}:{number}"


SOURCES = {"scripts": script_texts, "rules": table_texts, "simulation": rust_texts}

# --- catalogues --------------------------------------------------------------------------------


def unquote(s: str) -> str:
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)


def quote(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


def read_po(path: Path) -> dict:
    """msgid -> msgstr, in the order of the file."""
    out, key, value, target = {}, None, None, None

    def close():
        if key is not None and value is not None and key != "":
            if key in out:
                raise SystemExit(f"{path}: two entries for {key!r}")
            out[key] = value

    for line in path.read_text().splitlines() if path.exists() else []:
        if line.startswith("#"):
            continue
        if line.startswith("msgid "):
            close()
            key, value, target = unquote(line[7:-1]), None, "key"
        elif line.startswith("msgstr "):
            value, target = unquote(line[8:-1]), "value"
        elif line.startswith('"'):
            if target == "key":
                key += unquote(line[1:-1])
            else:
                value += unquote(line[1:-1])
    close()
    return out


def write_po(path: Path, language: str, entries: dict, references: dict, comment: str):
    """Writes a catalogue; long texts stay on one line, as translation editors read them."""
    out = [f"# {comment}", "#", "# Written by frontend/tools/language.py update; translate the msgstr lines (docs/modules/language.md).",
        'msgid ""', 'msgstr ""', f'"Language: {language}\\n"', '"Content-Type: text/plain; charset=UTF-8\\n"',
        '"Content-Transfer-Encoding: 8bit\\n"', ""]
    for key, value in entries.items():
        for ref in sorted(references.get(key, []))[:1]:
            out.append(f"#: {ref.split(':')[0]}")
        out += [f"msgid {quote(key)}", f"msgstr {quote(value)}", ""]
    path.write_text("\n".join(out))


def collect() -> tuple[dict, dict]:
    """Catalogue -> texts in source order, and text -> references."""
    skip = {unquote(x) for x in NOT_TEXT.read_text().splitlines() if x and not x.startswith("# ")} if NOT_TEXT.exists() else set()
    # An option of a sentence ("{1|won=gewonnen|lost=verloren}") needs no entry of its own.
    for path in LANG.glob("*/*.po"):
        for target in read_po(path).values():
            for options in re.findall(r"\{\d+#?\|([^}]*)\}", target):
                skip |= {k for o in options.split("|") if "=" in o and SMALL_WORD.fullmatch(k := o.split("=")[0])}
    texts, references, seen = {}, {}, set()
    for name in CATALOGUES:
        texts[name] = []
        for text, ref in SOURCES[name]():
            text = text.strip()
            references.setdefault(text, []).append(ref)
            if text not in seen and text not in skip:
                seen.add(text)
                texts[name].append(text)
    return texts, references


def placeholders(source: str) -> list:
    """The placeholders of a source text: the word before a plural ending ("season{}") or ""."""
    s = source.replace("%%", "").replace("{{", "").replace("}}", "")
    return [s[m.start() - 1 : m.start()] for m in re.finditer(r"\{[\w.]*(:[^}]*)?\}|%[-+0-9.*]*[sdf]", s)]


def faults_of(source: str, target: str) -> list:
    """What is wrong with a translation."""
    out = []
    marks = placeholders(source)
    used = {int(n) for n in re.findall(r"\{(\d+)", target)} if marks else set()
    for i, before in enumerate(marks, 1):
        if i not in used and not before.isalpha():
            out.append(f"placeholder {{{i}}} is missing")
    if used and max(used) > len(marks):
        out.append(f"placeholder {{{max(used)}}} of {len(marks)}")
    if marks and re.search(r"%[-+0-9.]*[sdf]\b|\{[a-z_]*\}", target):
        out.append("a placeholder of the source instead of {1}")
    if source[-1:] in ".:?!" and target[-1:] != source[-1:]:
        out.append(f"does not end with {source[-1]!r}")
    if re.search(r"\b(Oe|oe|Ae(?!ro)|Ue)[a-z]|fuer\b|ueber|koenn|muess|grösse|strasse\b", target):
        out.append("umlaut or ß written out")
    return out


def main() -> int:
    command = sys.argv[1] if len(sys.argv) > 1 else "check"
    texts, references = collect()
    bad = 0
    for folder in sorted(p for p in LANG.iterdir() if p.is_dir()):
        language = folder.name
        patterns = read_po(folder / "patterns.po")
        catalogues = {n: read_po(folder / f"{n}.po") for n in CATALOGUES}
        known = {k: v for c in catalogues.values() for k, v in c.items()}
        if command == "update":
            for name in CATALOGUES:
                entries = {t: known.get(t, "") for t in texts[name] if t not in patterns}
                write_po(folder / f"{name}.po", language, entries, references, f"Upstream, {language}: text of {name}")
            continue
        wanted = {t for c in texts.values() for t in c}
        missing = [t for c in texts.values() for t in c if not known.get(t) and not patterns.get(t)]
        if command == "todo":
            for t in missing:
                if len(sys.argv) < 3 or any(sys.argv[2] in r for r in references[t]):
                    print(quote(t))
            continue
        problems = [f"no translation: {quote(t)[:120]}  ({references[t][0]})" for t in missing]
        problems += [f"not in the sources any more (run language.py update): {quote(t)[:120]}" for t in known if t not in wanted]
        problems += [f"{f}: {quote(s)[:90]} -> {quote(t)[:90]}" for s, t in {**known, **patterns}.items() if t for f in faults_of(s, t)]
        bad += len(problems)
        print("\n".join(problems[:60]))
        print(f"{language}: {len(known) + len(patterns)} entries, {len(problems)} problems")
    if command == "check":
        print("LANGUAGE CATALOGUES OK" if bad == 0 else "LANGUAGE CATALOGUES FAIL")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
