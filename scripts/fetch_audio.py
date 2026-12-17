#!/usr/bin/env -S uv run --quiet
# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy"]
# ///
"""Fetches and prepares the recorded sound of the game: the music and the ambience (docs/modules/audio.md).

The tables hold everything: source page, address, SHA-256, performer, licence, the part that is used.
    frontend/assets/music/playlist.cfg   the pieces; the game reads the same file. A piece with `use=false` is a
                                         spare: it is neither shipped nor played.
    scripts/ambience_sources.cfg         river, wind, rain, thunder, flood surge, pen strokes, page

Usage:
    scripts/fetch_audio.py                 fetch what is missing, prepare every file in use, remove unused pieces, check
    scripts/fetch_audio.py --only ID       the same for one entry of either table (repeatable)
    scripts/fetch_audio.py --check         only check the committed files (loudness, peak, ends, loop seams, size)
    scripts/fetch_audio.py --spares DIR    prepare the spare pieces into DIR (for listening)

Needs ffmpeg with libvorbis. Downloads go to data/logs/music-src/<id>/ (git-ignored, about 0.6 GB, can be
deleted afterwards); a file whose checksum differs from the table is refused.

Music: cut, faded at both ends, brought to -20 LUFS, true peak limited to -3 dBTP before encoding, Ogg Vorbis
44.1 kHz stereo at about 100 kbit/s (never below 96: the encoder alone would give a piano about 80).
`level=true` first narrows the loudness range of a piece with very soft passages (compressor 1.8 to 1 with slow
times), so that they do not vanish at a low volume.
Loops: the end of the part is crossfaded into its start (equal power), so the last sample is followed by the
first without a jump. No file is synthesised here; the stamp and the warning come from make_sounds.py.
"""

from __future__ import annotations

import argparse
import configparser
import hashlib
import json
import re
import subprocess
import sys
import time
import urllib.parse
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
MUSIC = ROOT / "frontend" / "assets" / "music"
AUDIO = ROOT / "frontend" / "assets" / "audio"
PLAYLIST = MUSIC / "playlist.cfg"
AMBIENCE = ROOT / "scripts" / "ambience_sources.cfg"
CACHE = ROOT / "data" / "logs" / "music-src"
AGENT = "audio-fetch/1.0 (generic)"

MUSIC_LUFS = -20.0
LOOP_LUFS = -26.0
BITRATE = ["-b:a", "100k", "-minrate", "96k", "-maxrate", "160k"]
RATE = 44100
LOOP_RATE = 32000  # nothing above 16 kHz in water, wind or rain is missed
WAV_RATE = 22050  # as make_sounds.py

# Limits of the check.
LICENCES = ("CC0 1.0", "Public domain", "CC BY 3.0", "CC BY 4.0")
LUFS_TOLERANCE = 1.0
KBIT_LIMIT = 95.0  # of the encoded music
PEAK_LIMIT = -2.0  # dBTP of the encoded music
SILENCE_LIMIT = 3.0  # seconds below -60 dB at either end of a piece
SEAM_RATIO_LIMIT = 5.0  # step across the loop point against the typical step
SEAM_LEVEL_LIMIT_DB = 3.0  # last against first 500 ms of a loop
TOTAL_LIMIT_MB = 50.0


def table(path: Path) -> dict[str, dict]:
    """A Godot ConfigFile with one `key=value` per line, values as in JSON."""
    parser = configparser.ConfigParser(interpolation=None, delimiters=("=",), comment_prefixes=(";",))
    parser.optionxform = str
    parser.read_string(path.read_text(encoding="utf-8"))
    return {name: {k: json.loads(v) for k, v in parser[name].items()} for name in parser.sections()}


def ffmpeg(*args: str, data: bytes | None = None) -> subprocess.CompletedProcess:
    run = subprocess.run(["ffmpeg", "-hide_banner", "-nostdin" if data is None else "-nostats", *args], input=data, capture_output=True, check=False)
    if run.returncode != 0:
        raise SystemExit(f"ffmpeg failed: {' '.join(args)}\n{run.stderr.decode(errors='replace')[-1500:]}")
    return run


def fetch(name: str, entry: dict) -> Path:
    suffix = Path(urllib.parse.unquote(urllib.parse.urlparse(entry["url"]).path)).suffix
    path = CACHE / name / f"{name}{suffix}"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        part = path.with_suffix(suffix + ".part")
        print(f"fetching {name}: {entry['url']}", flush=True)
        subprocess.run(
            ["curl", "-sSfL", "-C", "-", "-A", AGENT, "--retry", "8", "--retry-delay", "15", "--retry-all-errors", "-o", str(part), entry["url"]],
            check=True,
        )
        part.rename(path)
        time.sleep(2)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest != entry["sha256"]:
        raise SystemExit(f"{name}: SHA-256 of {path} is {digest}, the table says {entry['sha256']}")
    return path


def loudness(path: Path, before: str = "anull") -> dict[str, float]:
    """Integrated loudness (LUFS), loudness range (LU) and true peak (dBTP) after the filters `before`."""
    run = ffmpeg("-i", str(path), "-map", "0:a:0", "-af", f"{before},ebur128=peak=true:framelog=quiet", "-f", "null", "-")
    text = run.stderr.decode(errors="replace")
    text = text[text.rfind("Summary") :]

    def value(pattern: str) -> float:
        found = re.search(pattern, text)
        return float(found.group(1)) if found else float("nan")

    return {"lufs": value(r"I:\s+(-?[\d.]+) LUFS"), "range": value(r"LRA:\s+([\d.]+)"), "peak": value(r"Peak:\s+(-?[\d.]+|-inf) dBFS")}


def samples(path: Path, rate: int, channels: int, start: float = 0.0, length: float | None = None, filters: str = "anull") -> np.ndarray:
    cut = ["-ss", str(start)] + (["-t", str(length)] if length else [])
    run = ffmpeg("-v", "error", *cut, "-i", str(path), "-map", "0:a:0", "-af", filters, "-ac", str(channels), "-ar", str(rate), "-f", "f32le", "-")
    return np.frombuffer(run.stdout, np.float32).reshape(-1, channels).astype(float)


OGG = ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis"]


def prepare_piece(name: str, entry: dict, out: Path) -> None:
    source = fetch(name, entry)
    start, end = float(entry["start"]), float(entry["end"])
    rise, fall = float(entry["fade_in"]), float(entry["fade_out"])
    chain = f"atrim=start={start}:end={end},asetpts=PTS-STARTPTS"
    if entry.get("level", False):
        gain = MUSIC_LUFS - loudness(source, chain)["lufs"]
        chain += f",volume={gain:.2f}dB,acompressor=threshold=-36dB:ratio=1.8:knee=6dB:attack=150:release=2500:makeup=1"
    gain = MUSIC_LUFS - loudness(source, chain)["lufs"]
    chain += f",volume={gain:.2f}dB,aformat=channel_layouts=stereo,aresample=176400,alimiter=limit={10 ** (-3 / 20):.4f}:attack=5:release=80:level=0,aresample={RATE}"
    chain += f",afade=t=in:d={rise},afade=t=out:st={end - start - fall:.3f}:d={fall}:curve=qsin"
    out.mkdir(parents=True, exist_ok=True)
    tags = ["-metadata", f"TITLE={entry['title']}", "-metadata", f"COMPOSER={entry['composer']}", "-metadata", f"ARTIST={entry['performer']}"]
    tags += ["-metadata", f"LICENSE={entry['licence']}", "-metadata", f"SOURCE={entry['page']}"]
    ffmpeg("-y", "-i", str(source), "-map", "0:a:0", "-vn", "-af", chain, *OGG, *tags, *BITRATE, "-ar", str(RATE), str(out / f"{name}.ogg"))


def write_ogg(path: Path, x: np.ndarray, rate: int, quality: float) -> None:
    raw = ["-f", "f32le", "-ac", str(x.shape[1]), "-ar", str(rate), "-i", "pipe:0"]
    ffmpeg("-y", *raw, *OGG, "-q:a", str(quality), str(path), data=x.astype("<f4").tobytes())


def prepare_ambience(name: str, entry: dict, out: Path) -> None:
    source = fetch(name, entry)
    kind, channels = entry["kind"], int(entry["channels"])
    start, length = float(entry["start"]), float(entry["length"])
    filters = entry.get("filter", "anull")
    rate = WAV_RATE if kind == "wav" else LOOP_RATE
    if kind == "loop":
        fade = float(entry["crossfade"])
        x = samples(source, rate, channels, start, length + fade, filters)
        n, f = int(length * rate), int(fade * rate)
        x = x[: n + f]
        t = np.linspace(0.0, np.pi / 2, f, endpoint=False)[:, None]
        # What follows the last sample of the loop in the recording blends into what the loop starts with.
        x[:f] = x[n : n + f] * np.cos(t) + x[:f] * np.sin(t)
        x = x[:n] - x[:n].mean(axis=0)
        write_ogg(out / f"{name}.ogg", x, rate, 3)
        gain = LOOP_LUFS - loudness(out / f"{name}.ogg")["lufs"]
        x *= 10 ** (gain / 20)
        write_ogg(out / f"{name}.ogg", x, rate, 3)
        return
    x = samples(source, rate, channels, start, length, filters)
    x -= x.mean(axis=0)
    rise, fall = int(entry["fade_in"] * rate), int(entry["fade_out"] * rate)
    x[:rise] *= (0.5 - 0.5 * np.cos(np.linspace(0, np.pi, rise)))[:, None]
    x[-fall:] *= (0.5 + 0.5 * np.cos(np.linspace(0, np.pi, fall)))[:, None]
    x *= 10 ** (float(entry["peak"]) / 20) / np.abs(x).max()
    if kind == "wav":
        with wave.open(str(out / f"{name}.wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(np.round(x[:, 0] * 32767).astype("<i2").tobytes())
    else:
        write_ogg(out / f"{name}.ogg", x, rate, 3)


def patch_import(path: Path, loop: bool) -> None:
    """The import of an Ogg file: loops run over the whole file, all else plays once."""
    settings = path.with_name(path.name + ".import")
    if settings.exists():
        text = settings.read_text()
        settings.write_text(re.sub(r"^loop=\w+$", f"loop={str(loop).lower()}", text, flags=re.MULTILINE))


def db(x: float) -> float:
    return 20.0 * np.log10(max(float(x), 1e-9))


def check_piece(path: Path) -> tuple[list[str], str]:
    m = loudness(path)
    x = samples(path, RATE, 2)
    seconds = len(x) / RATE
    block = RATE // 10
    level = np.sqrt((x[: len(x) // block * block].reshape(-1, block * 2) ** 2).mean(axis=1))
    loud = np.flatnonzero(level > 10 ** (-60 / 20))
    head, tail = loud[0] / 10, (len(level) - 1 - loud[-1]) / 10
    # The noise floor: the quietest 2 % of the blocks between the first and the last note, energy above 2 kHz.
    inside = np.arange(loud[0], loud[-1] + 1)
    quiet = inside[np.argsort(level[inside])[: max(5, len(inside) // 50)]]
    mono = x.mean(axis=1)
    window = np.hanning(block)
    power = np.mean([np.abs(np.fft.rfft(mono[i * block : (i + 1) * block] * window)) ** 2 for i in quiet], axis=0) * 2 / (block**2 * 0.375)
    hiss = 10 * np.log10(power[np.fft.rfftfreq(block, 1 / RATE) > 2000].sum() + 1e-15)
    kbit = path.stat().st_size * 8 / seconds / 1000
    line = (f"{path.stem:22s} {int(seconds) // 60}:{int(seconds) % 60:02d}  {m['lufs']:6.1f} LUFS  range {m['range']:4.1f} LU  peak {m['peak']:5.1f} dBTP  "
            f"hiss {hiss:6.1f} dB  ends {head:.1f}/{tail:.1f} s  {kbit:3.0f} kbit/s")  # fmt: skip
    faults = []
    if abs(m["lufs"] - MUSIC_LUFS) > LUFS_TOLERANCE:
        faults.append(f"loudness {m['lufs']} LUFS, wanted {MUSIC_LUFS}")
    if m["peak"] > PEAK_LIMIT:
        faults.append(f"true peak {m['peak']} dBTP above {PEAK_LIMIT}")
    if kbit < KBIT_LIMIT:
        faults.append(f"only {kbit:.0f} kbit/s")
    if max(head, tail) > SILENCE_LIMIT:
        faults.append(f"silence of {head:.1f} s at the start, {tail:.1f} s at the end")
    return faults, line


def check_ambience(name: str, entry: dict, path: Path) -> tuple[list[str], str]:
    x = samples(path, LOOP_RATE, int(entry["channels"]))
    faults, peak = [], db(np.abs(x).max())
    line = f"{name:22s} {len(x) / LOOP_RATE:5.1f} s  peak {peak:5.1f} dBFS"
    if peak > -1.0:
        faults.append(f"peak {peak:.1f} dBFS")
    if entry["kind"] == "loop":
        m = loudness(path)
        step = np.sqrt((np.diff(x, axis=0) ** 2).mean(axis=0))
        ratio = float(np.max(np.abs(x[0] - x[-1]) / step))
        half = LOOP_RATE // 2
        level = db(np.sqrt((x[-half:] ** 2).mean())) - db(np.sqrt((x[:half] ** 2).mean()))
        line += f"  {m['lufs']:6.1f} LUFS  range {m['range']:.1f} LU  seam {ratio:.2f} x the typical step, {level:+.1f} dB"
        if ratio > SEAM_RATIO_LIMIT or abs(level) > SEAM_LEVEL_LIMIT_DB:
            faults.append("loop seam")
        if abs(m["lufs"] - LOOP_LUFS) > LUFS_TOLERANCE:
            faults.append(f"loudness {m['lufs']} LUFS, wanted {LOOP_LUFS}")
    elif max(np.abs(x[0]).max(), np.abs(x[-1]).max()) > 0.01:
        faults.append("starts or ends with a click")
    return faults, line


def check() -> int:
    failed = total = 0
    pieces, sounds = table(PLAYLIST), table(AMBIENCE)
    used = {name for name, entry in pieces.items() if entry["use"]}
    for name, entry in {**pieces, **sounds}.items():
        for key in ("title", "performer", "licence", "page", "url", "sha256", "retrieved"):
            if not entry.get(key):
                print(f"FAIL {name}: no {key} in the table")
                failed += 1
        if entry["licence"] not in LICENCES:
            print(f"FAIL {name}: licence {entry['licence']}")
            failed += 1
    for extra in sorted({p.stem for p in MUSIC.glob("*.ogg")} - used):
        print(f"FAIL {extra}.ogg is in {MUSIC.name}/ but not in use in the playlist")
        failed += 1
    jobs = [(name, MUSIC / f"{name}.ogg", None) for name in pieces if name in used]
    jobs += [(name, AUDIO / f"{name}.{'wav' if e['kind'] == 'wav' else 'ogg'}", e) for name, e in sounds.items()]
    for name, path, entry in jobs:
        if not path.exists():
            print(f"FAIL {name}: missing {path}")
            failed += 1
            continue
        faults, line = check_piece(path) if entry is None else check_ambience(name, entry, path)
        total += path.stat().st_size
        print(("FAIL " if faults else "ok   ") + line)
        for fault in faults:
            print(f"     - {fault}")
        failed += bool(faults)
    print(f"{len(used)} pieces, {len(sounds)} recorded sounds, {total / 1e6:.1f} MB, {failed} failing")
    if total > TOTAL_LIMIT_MB * 1e6:
        print(f"FAIL more than {TOTAL_LIMIT_MB:.0f} MB")
        failed += 1
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="only check the committed files")
    parser.add_argument("--only", action="append", default=[], metavar="ID", help="only this entry (repeatable)")
    parser.add_argument("--spares", type=Path, metavar="DIR", help="prepare the spare pieces into DIR")
    args = parser.parse_args()
    if args.check:
        return check()
    pieces, sounds = table(PLAYLIST), table(AMBIENCE)
    if args.spares:
        for name, entry in pieces.items():
            if not entry["use"]:
                prepare_piece(name, entry, args.spares)
                print(check_piece(args.spares / f"{name}.ogg")[1])
        return 0
    for name, entry in pieces.items():
        path = MUSIC / f"{name}.ogg"
        if not entry["use"]:
            path.unlink(missing_ok=True)
            path.with_name(path.name + ".import").unlink(missing_ok=True)
        elif not args.only or name in args.only:
            prepare_piece(name, entry, MUSIC)
            patch_import(path, False)
    for name, entry in sounds.items():
        if not args.only or name in args.only:
            prepare_ambience(name, entry, AUDIO)
            if entry["kind"] != "wav":
                patch_import(AUDIO / f"{name}.ogg", entry["kind"] == "loop")
    return check()


if __name__ == "__main__":
    sys.exit(main())
