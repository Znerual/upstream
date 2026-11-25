"""Municipal census populations 1950 and 1987 of Bavaria from Heft 451 (scan with OCR), checked row by row.

Source: Bayerisches Landesamt fuer Statistik und Datenverarbeitung, Beitraege zur Statistik Bayerns, Heft 451, "Die
Einwohnerzahlen der Gemeinden Bayerns ... von 1840 bis 1987" (1991): every municipality at the area of 25 May 1987
with the census populations of 1840, 1871, 1900, 1925, 1939, 1950, 1961, 1970 and 1987, and the sums per Kreis
(docs/research/foreign-population.md). The volume is a slightly rotated scan, so the OCR layer of the PDF interleaves
rows. Two readings are taken of every page: the PDF's own text layer (`pdftotext -layout`) and a fresh OCR of the
page image (`pdftoppm -r 300`, `tesseract -l deu --psm 6`, which finds the rotated lines). Format conversion only:
no value is estimated here except the filling of unread rows described below.

A row is a municipality number (the last three digits of the municipality key, AGS 09 + Kreis + number), a name, the
area and nine populations. A reading of a row is accepted when it has nine numbers and its 1961 and 1970 values
agree with the Landesamt's own series (GENESIS table 12411-002, 31 December 1960 and 1970, within 12 %), its 1987
value with that of 31 December 1990 (within 15 %), and its 1950 value lies between 0.5 and 2.2 times its 1961 value:
these checks tie the row to its municipality and catch misread digits in the neighbouring columns. When both
readings are accepted and differ in a column, the column is not taken from either.

Per Kreis, the printed Kreis sum (also read twice; the overview pages print the Kreis totals once more) closes the
balance: the remainder of the 1950 (1987) sum after the accepted rows is spread over the municipalities without an
accepted value in proportion to their GENESIS value of 1960 (1990) (`status` kreis-residual). When the accepted rows
of a Kreis exceed its sum, or no sum was read, every municipality of the Kreis takes its GENESIS 1960 (1990) value
times the Kreis ratio census 1950 (1987) over GENESIS 1960 (1990) (`kreis-ratio`, the fallback of the research
note); without any Kreis value the municipality gets no 1950 (1987) value.

Writes OUT (CSV): ags, name, pop_1950, status_1950, pop_1987, status_1987 (status read, kreis-residual,
kreis-ratio), and OUT with suffix .kreis.csv: kreis, sum_1950, sum_1987, read_1950, read_1987 (municipalities with a
read value), municipalities, residual_share_1950 (share of the Kreis sum filled).

Usage: uv run --project pipeline python -I pipeline/bavaria_heft451.py RAW_DIR OUT [--ocr-cache DIR] [--jobs N]
RAW_DIR holds bayern-heft451/heft451.pdf and bayern-genesis/12411-002.csv. The OCR text per page is kept in the
cache folder (default: next to OUT) and reused.
"""

import argparse
import concurrent.futures
import csv
import difflib
import os
import pathlib
import re
import subprocess
import tempfile

YEARS = [1840, 1871, 1900, 1925, 1939, 1950, 1961, 1970, 1987]
I1950, I1961, I1970, I1987 = 5, 6, 7, 8
FIRST_PAGE = 40  # the tables start after the introduction and the change lists

HEADING = re.compile(r"^\s*[^\w\s]{0,3}\s*(\d{3})\s*\W{0,3}\s*(noch\s+)?Landkreis\b", re.IGNORECASE)
CITIES = re.compile(r"Kreisfreie\s+St", re.IGNORECASE)
KREISE = re.compile(r"^\s*[^\w\s]{0,3}\s*Landkreise\W*$")
AREA = r"(?P<area>\d{1,3}(?:[ .]?\d{3})*\s?[,.]{1,2}\s?\d\s?\d)"
ROW = re.compile(r"^\s*[^\w\s]{0,3}\s*(?P<num>[0-9A-Za-z]{1,4}(?:\s\d)?)\.?\s*[|I!\]]?\s+(?P<name>\D.*?)\s+" + AREA + r"\s+(?P<rest>.+)$")
SUM = re.compile(r"\bSumme\s+" + AREA + r"\s+(?P<rest>.+)$")
# OCR confusions inside numbers.
DIGIT = str.maketrans({"l": "1", "I": "1", "|": "1", "!": "1", "i": "1", "O": "0", "o": "0", "D": "0", "S": "5",
                       "s": "5", "B": "8", "g": "9", "q": "9", "Z": "2", "z": "2"})


def page_count(pdf: pathlib.Path) -> int:
    info = subprocess.run(["pdfinfo", str(pdf)], capture_output=True, text=True, check=True).stdout
    return int(re.search(r"Pages:\s+(\d+)", info).group(1))


def layer_text(pdf: pathlib.Path, page: int) -> str:
    return subprocess.run(["pdftotext", "-f", str(page), "-l", str(page), "-layout", str(pdf), "-"],
                          capture_output=True, text=True, check=True).stdout


def ocr_text(pdf: pathlib.Path, page: int, cache: pathlib.Path) -> str:
    target = cache / f"page-{page:03d}.txt"
    if not target.exists():
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(["pdftoppm", "-f", str(page), "-l", str(page), "-r", "300", "-gray", "-png", str(pdf),
                            f"{tmp}/p"], check=True)
            image = next(pathlib.Path(tmp).glob("p*.png"))
            subprocess.run(["tesseract", str(image), f"{tmp}/out", "-l", "deu", "--psm", "6"], check=True,
                           capture_output=True, env={**os.environ, "OMP_THREAD_LIMIT": "1"})
            target.write_text((pathlib.Path(tmp) / "out.txt").read_text())
    return target.read_text()


def counts(rest: str) -> list[int] | None:
    """The nine populations after the area: '-' and similar marks are 0; None if fewer than nine."""
    values = []
    for token in rest.split():
        t = token.strip(".,;:'\"`´‚„")
        if t in {"-", "—", "–", "=", "+", "_", "~"}:
            values.append(0)
        else:
            t = t.translate(DIGIT)
            if re.fullmatch(r"\d{1,7}", t):
                values.append(int(t))
            elif re.fullmatch(r"\d{1,3}\.\d{3}", t):
                values.append(int(t.replace(".", "")))
            else:
                continue
        if len(values) == len(YEARS):
            return values
    return None


def norm(name: str) -> str:
    return re.sub(r"[^a-zäöüß]", "", name.lower().split(",")[0])


def parse_page(text: str, kreis: str | None, mode: str | None):
    """Rows, sums and overview totals of one page. Returns (rows, sums, totals, kreis, mode); rows are
    (kreis, number, name, values) in municipality mode and (code, None, name, values) for cities and Kreis totals."""
    rows, sums, totals = [], [], []
    for line in text.splitlines():
        if m := HEADING.match(line):
            kreis, mode = m.group(1), "municipalities"
            continue
        if CITIES.search(line):
            mode = "cities"
            continue
        if KREISE.match(line):
            mode = "kreise"
            continue
        if m := SUM.search(line):
            v = counts(m.group("rest"))
            if v and mode == "municipalities" and kreis:
                sums.append((kreis, v))
            continue
        m = ROW.match(line)
        if not m or mode is None:
            continue
        v = counts(m.group("rest"))
        if v is None:
            continue
        num = re.sub(r"\s", "", m.group("num")).translate(DIGIT)
        name = re.sub(r"[ .•·…,:;'´`\"]+$", "", m.group("name")).strip(" |")
        if mode == "municipalities" and kreis:
            rows.append((kreis, num, name, v))
        elif mode == "cities":
            rows.append((num, None, name, v))
        elif mode == "kreise":
            totals.append((num, name, v))
    return rows, sums, totals, kreis, mode


def read_genesis(path: pathlib.Path):
    """Municipal and Kreis values of GENESIS 12411-002 by key and year (31 December)."""
    values, names = {}, {}
    with open(path, encoding="latin-1") as f:
        for r in csv.DictReader(f, delimiter=";"):
            level = r["1_variable_code"]
            if level not in ("GEMEIN", "KREISE"):
                continue
            key, year = r["1_variable_attribute_code"], int(r["time"][:4])
            try:
                values.setdefault(key, {})[year] = int(r["value"])
            except ValueError:
                continue
            names[key] = r["1_variable_attribute_label"]
    return values, names


def within(a: float, b: float, tol: float) -> bool:
    return b > 0 and abs(a / b - 1.0) <= tol


def row_ok(v: list[int], g: dict) -> bool:
    """The checks of the module documentation against the GENESIS series of the municipality."""
    if not all(k in g for k in (1960, 1970, 1990)):
        return False
    return (within(v[I1961], g[1960], 0.12) and within(v[I1970], g[1970], 0.12)
            and within(v[I1987], g[1990], 0.15) and v[I1961] > 0 and 0.5 <= v[I1950] / v[I1961] <= 2.2)


def sum_ok(v: list[int], g: dict) -> bool:
    """A Kreis sum: its 1961 and 1970 values within 8 % of the GENESIS Kreis values, its 1950 value between 0.5 and
    2.2 times its 1961 value, its 1987 value within 15 % of GENESIS 1990."""
    if not all(k in g for k in (1960, 1970, 1990)) or v[I1961] <= 0:
        return False
    return (within(v[I1961], g[1960], 0.08) and within(v[I1970], g[1970], 0.08)
            and within(v[I1987], g[1990], 0.15) and 0.5 <= v[I1950] / v[I1961] <= 2.2)


def match_ags(kreis: str, num: str, name: str, members: dict[str, str]) -> str | None:
    """Key of a municipality row: the printed number when its name fits, else the closest name in the Kreis."""
    key = f"09{kreis}{num}"
    n = norm(name)
    if key in members and difflib.SequenceMatcher(None, n, norm(members[key])).ratio() >= 0.5:
        return key
    best = max(members, key=lambda k: difflib.SequenceMatcher(None, n, norm(members[k])).ratio(), default=None)
    if best and difflib.SequenceMatcher(None, n, norm(members[best])).ratio() >= 0.8:
        return best
    return None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--ocr-cache", type=pathlib.Path)
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    pdf = args.raw / "bayern-heft451" / "heft451.pdf"
    cache = args.ocr_cache or args.out.parent / "heft451-ocr"
    cache.mkdir(parents=True, exist_ok=True)
    pages = list(range(FIRST_PAGE, page_count(pdf) + 1))
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        ocr = list(pool.map(lambda p: ocr_text(pdf, p, cache), pages))
    layer = [layer_text(pdf, p) for p in pages]

    genesis, gnames = read_genesis(args.raw / "bayern-genesis" / "12411-002.csv")
    municipalities = {k: n for k, n in gnames.items() if len(k) == 8}
    by_kreis: dict[str, dict[str, str]] = {}
    for k, n in municipalities.items():
        by_kreis.setdefault(k[2:5], {})[k] = n

    # Accepted readings per municipality, sums per Kreis, from both readings.
    readings: dict[str, list[list[int]]] = {}
    kreis_sums: dict[str, list[list[int]]] = {}
    for texts in (ocr, layer):
        kreis = mode = None
        for text in texts:
            rows, sums, totals, kreis, mode = parse_page(text, kreis, mode)
            for k, num, name, v in rows:
                if num is None:  # a city row: the number is the Kreis code
                    key = f"09{k}000"
                    if key in genesis and row_ok(v, genesis[key]):
                        readings.setdefault(key, []).append(v)
                    continue
                key = match_ags(k, num, name, by_kreis.get(k, {}))
                if key and row_ok(v, genesis[key]):
                    readings.setdefault(key, []).append(v)
            for k, v in sums + [(code, v) for code, _, v in totals]:
                if sum_ok(v, genesis.get(f"09{k}", {})):
                    kreis_sums.setdefault(k, []).append(v)

    def agreed(values: list[list[int]], i: int) -> int | None:
        seen = {v[i] for v in values}
        return seen.pop() if len(seen) == 1 else None

    def voted(values: list[list[int]], i: int) -> int | None:
        """Kreis sums: the value most readings give; on a tie the text layer's (read last; it reads the sums
        cleanly, docs/research/foreign-population.md)."""
        if not values:
            return None
        tally: dict[int, int] = {}
        for v in values:
            tally[v[i]] = tally.get(v[i], 0) + 1
        best = max(tally.values())
        return [v[i] for v in values if tally[v[i]] == best][-1]

    out_rows, kreis_rows = {}, []
    kreise = sorted({k[2:5] for k in municipalities})
    for kreis in kreise:
        members = sorted(by_kreis[kreis])
        sums = kreis_sums.get(kreis, [])
        if f"09{kreis}000" in members and len(members) == 1:  # a kreisfreie Stadt: its row is its sum
            sums = sums + readings.get(f"09{kreis}000", [])
        row = {"kreis": kreis, "municipalities": len(members)}
        for col, base in ((I1950, 1960), (I1987, 1990)):
            year = YEARS[col]
            total = voted(sums, col)
            read = {k: agreed(readings[k], col) for k in members if k in readings}
            read = {k: v for k, v in read.items() if v is not None}
            weight = {k: genesis[k].get(base, 0) for k in members}
            rest = [k for k in members if k not in read]
            residual = None if total is None else total - sum(read.values())
            if total is not None and residual >= 0 and (rest or residual <= 0.005 * total):
                spread = sum(weight[k] for k in rest)
                for k, v in read.items():
                    out_rows.setdefault(k, {})[year] = (v, "read")
                for k in rest:
                    share = weight[k] / spread if spread > 0 else 0.0
                    out_rows.setdefault(k, {})[year] = (round(residual * share), "kreis-residual")
            elif total is not None:
                g = genesis.get(f"09{kreis}", {}).get(base, 0)
                for k in members:
                    out_rows.setdefault(k, {})[year] = (round(weight[k] * total / g) if g else 0, "kreis-ratio")
            row[f"sum_{year}"] = total if total is not None else ""
            row[f"read_{year}"] = len(read)
            if year == 1950:
                row["residual_share_1950"] = (round(max(residual or 0, 0) / total, 4) if total else "")
        kreis_rows.append(row)

    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["ags", "name", "pop_1950", "status_1950", "pop_1987", "status_1987"])
        for k in sorted(out_rows):
            v = out_rows[k]
            a, b = v.get(1950, ("", "")), v.get(1987, ("", ""))
            w.writerow([k, municipalities[k].replace(",", ";"), a[0], a[1], b[0], b[1]])
    with open(args.out.with_suffix(".kreis.csv"), "w", newline="", encoding="utf-8") as f:
        fields = ["kreis", "sum_1950", "sum_1987", "read_1950", "read_1987", "municipalities", "residual_share_1950"]
        w = csv.DictWriter(f, fieldnames=fields)
        w.writeheader()
        w.writerows(kreis_rows)
    n = len(municipalities)
    read50 = sum(1 for v in out_rows.values() if v.get(1950, (0, ""))[1] == "read")
    fill50 = sum(1 for v in out_rows.values() if v.get(1950, (0, ""))[1] == "kreis-residual")
    ratio50 = sum(1 for v in out_rows.values() if v.get(1950, (0, ""))[1] == "kreis-ratio")
    print(f"{n} municipalities: 1950 read {read50}, Kreis remainder {fill50}, Kreis ratio {ratio50}, "
          f"none {n - read50 - fill50 - ratio50}; Kreise with a sum: {sum(1 for r in kreis_rows if r['sum_1950'] != '')}"
          f" of {len(kreis_rows)}")


if __name__ == "__main__":
    main()
