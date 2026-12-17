#!/usr/bin/env -S uv run --quiet
# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy"]
# ///
"""Synthesises the two sounds of the game that are not recordings: the stamp of a law and the soft warning.

They are generated from noise and sine waves with fixed random seeds, so they carry no licence of their own and the
same script gives the same files. Music, river, wind, rain, thunder, pen and page are recordings: fetch_audio.py.
See docs/modules/audio.md.

Usage:
    scripts/make_sounds.py            synthesise into frontend/assets/audio and check the WAV files
    scripts/make_sounds.py --check    only check the committed files, the recorded ones too (fetch_audio.py --check)
    scripts/make_sounds.py --out DIR  synthesise into DIR

Format: mono, 22.05 kHz, 16 bit PCM WAV. The Godot imports (`*.wav.import`) are set to uncompressed PCM.
Ink on paper, in sound: everything is soft, low in level and without a sharp attack.
"""

from __future__ import annotations

import argparse
import hashlib
import sys
import wave
from pathlib import Path

import fetch_audio
import numpy as np

SR = 22050
ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "frontend" / "assets" / "audio"

# Limits of the check, all in dB relative to full scale or as a share of it.
PEAK_LIMIT_DB = -1.0  # no file may reach this
DC_LIMIT = 0.002  # |mean| of a file, share of full scale
EDGE_LIMIT = 0.004  # first and last sample of a one-shot, share of full scale

# name -> (seconds, peak in dBFS)
SPEC = {
    "stamp": (0.7, -5.0),
    "warn": (0.9, -9.0),
}
# Recorded interface sounds in the same format (fetch_audio.py): only checked here.
RECORDED = ("pen_1", "pen_2", "page")


def rng_for(name: str) -> np.random.Generator:
    """A generator seeded from the sound's name: the files never depend on the order of synthesis."""
    return np.random.default_rng(int(hashlib.sha256(name.encode()).hexdigest()[:8], 16))


# ---------------------------------------------------------------------------------------------
# Building blocks
# ---------------------------------------------------------------------------------------------


def fade(x: np.ndarray, in_ms: float, out_ms: float) -> np.ndarray:
    """Raised-cosine fades at both ends of a one-shot (never applied to loops)."""
    x = x.copy()
    a, b = int(in_ms * 1e-3 * SR), int(out_ms * 1e-3 * SR)
    if a > 0:
        x[:a] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(a) / a)
    if b > 0:
        x[-b:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(b) / b)
    return x


def lowpass_once(x: np.ndarray, cutoff: float) -> np.ndarray:
    """Zero-phase low-pass through the FFT (for one-shots)."""
    s = np.fft.rfft(x)
    f = np.fft.rfftfreq(x.size, 1.0 / SR)
    return np.fft.irfft(s / np.sqrt(1.0 + (f / cutoff) ** 8), x.size)


def smooth_noise(n: int, rng: np.random.Generator, cutoff: float) -> np.ndarray:
    return lowpass_once(rng.standard_normal(n), cutoff)


# ---------------------------------------------------------------------------------------------
# The sounds
# ---------------------------------------------------------------------------------------------


def stamp(n: int, rng: np.random.Generator) -> np.ndarray:
    """A rubber stamp on a pad: a muffled thump (a falling low tone), a paper tap and a short tail."""
    t = np.arange(n) / SR
    f = 62.0 + 70.0 * np.exp(-t / 0.035)
    thump = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / 0.11) * (1 - np.exp(-t / 0.003))
    tap = smooth_noise(n, rng, 1400.0) * np.exp(-t / 0.022) * (1 - np.exp(-t / 0.0015))
    tail = smooth_noise(n, rng, 500.0) * np.exp(-t / 0.15) * (1 - np.exp(-t / 0.02))
    return fade(thump / np.std(thump) * 1.0 + tap / np.std(tap) * 0.35 + tail / np.std(tail) * 0.18, 1, 150)


def warn(n: int, rng: np.random.Generator) -> np.ndarray:
    """A soft warning: two felt-muted tones (a falling minor third) that ring out gently."""
    t = np.arange(n) / SR
    x = np.zeros(n)
    for start, f, amp in ((0.0, 392.0, 1.0), (0.2, 311.1, 0.85)):
        u = np.maximum(t - start, 0.0)
        tone = (np.sin(2 * np.pi * f * u) + 0.22 * np.sin(2 * np.pi * 2 * f * u) + 0.05 * np.sin(2 * np.pi * 3 * f * u))
        x += amp * tone * np.where(t >= start, (1 - np.exp(-u / 0.018)) * np.exp(-u / 0.22), 0.0)
    return fade(x, 2, 120)


def synthesise(name: str) -> np.ndarray:
    seconds, peak_db = SPEC[name]
    n = round(seconds * SR)
    x = {"stamp": stamp, "warn": warn}[name](n, rng_for(name))
    # DC removal that keeps the ends at zero: subtract the mean under a plateau window (50 ms ramps).
    ramp = int(0.05 * SR)
    w = np.ones(n)
    w[:ramp] = 0.5 - 0.5 * np.cos(np.pi * np.arange(ramp) / ramp)
    w[-ramp:] = w[:ramp][::-1]
    for _ in range(4):
        x = x - w * np.mean(x) / np.mean(w)
    return x / (np.max(np.abs(x)) + 1e-12) * 10 ** (peak_db / 20.0)


def write_wav(path: Path, x: np.ndarray) -> None:
    data = np.round(np.clip(x, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(data.tobytes())


def patch_import(path: Path) -> None:
    """Sets the Godot import of a WAV to uncompressed PCM (the default, QOA, is lossy) without a loop.

    Godot writes `<name>.wav.import` when the project is imported; the file is committed like the other
    imports. Does nothing for a sound that has not been imported yet: import (frontend/check.sh), run again."""
    imp = path.with_name(path.name + ".import")
    if not imp.exists():
        return
    text = imp.read_text()
    text = "\n".join(
        "compress/mode=0" if line.startswith("compress/mode=") else
        "edit/loop_mode=1" if line.startswith("edit/loop_mode=") else line
        for line in text.split("\n")
    )
    imp.write_text(text)


def read_wav(path: Path) -> tuple[np.ndarray, int]:
    with wave.open(str(path), "rb") as w:
        assert w.getnchannels() == 1 and w.getsampwidth() == 2, f"{path}: expected mono 16 bit"
        raw = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2")
        return raw.astype(float) / 32768.0, w.getframerate()


# ---------------------------------------------------------------------------------------------
# The check
# ---------------------------------------------------------------------------------------------


def db(v: float) -> float:
    return 20.0 * np.log10(max(v, 1e-12))


def check_file(name: str, path: Path) -> tuple[list[str], str]:
    """Problems and a one-line report of one file, measured on the stored 16 bit samples."""
    x, rate = read_wav(path)
    problems = []
    if rate != SR:
        problems.append(f"sample rate {rate}")
    if name in SPEC and abs(x.size / SR - SPEC[name][0]) > 1.0 / SR:
        problems.append(f"length {x.size / SR:.3f} s, expected {SPEC[name][0]}")
    peak = float(np.max(np.abs(x)))
    clipped = int(np.sum(np.abs(x) >= 32767.0 / 32768.0))
    dc = float(np.mean(x))
    rms = float(np.sqrt(np.mean(x**2)))
    if db(peak) > PEAK_LIMIT_DB:
        problems.append(f"peak {db(peak):.1f} dBFS above {PEAK_LIMIT_DB}")
    if clipped:
        problems.append(f"{clipped} clipped samples")
    if abs(dc) > DC_LIMIT:
        problems.append(f"DC offset {dc:.5f}")
    line = f"{name:11s} {x.size / SR:5.2f} s  peak {db(peak):6.1f} dBFS  rms {db(rms):6.1f} dBFS  dc {dc:+.6f}  clipped {clipped}"
    edge = max(abs(float(x[0])), abs(float(x[-1])))
    line += f"  edge {edge:.5f}"
    if edge > EDGE_LIMIT:
        problems.append(f"starts or ends at {edge:.4f}, expect a click")
    return problems, line


def check(out: Path) -> int:
    failed = 0
    total = 0
    names = [*SPEC, *RECORDED] if out == DEFAULT_OUT else [*SPEC]
    for name in names:
        path = out / f"{name}.wav"
        if not path.exists():
            print(f"FAIL {name}: missing {path}")
            failed += 1
            continue
        problems, line = check_file(name, path)
        total += path.stat().st_size
        print(("ok   " if not problems else "FAIL ") + line)
        for p in problems:
            print(f"     - {p}")
        failed += bool(problems)
    print(f"{len(names)} files, {total / 1e6:.2f} MB, {failed} failing")
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="only check the existing files")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = parser.parse_args()
    if not args.check:
        args.out.mkdir(parents=True, exist_ok=True)
        for name in SPEC:
            write_wav(args.out / f"{name}.wav", synthesise(name))
            patch_import(args.out / f"{name}.wav")
    failed = check(args.out)
    if args.check and args.out == DEFAULT_OUT:
        failed |= fetch_audio.check()
    return failed


if __name__ == "__main__":
    sys.exit(main())
