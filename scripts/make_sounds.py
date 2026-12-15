#!/usr/bin/env -S uv run --quiet
# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy"]
# ///
"""Synthesises every sound of the game (frontend/assets/audio/*.wav) from noise and sine waves.

Nothing is sampled or downloaded, so the sounds carry no licence of their own: they are generated
here, with fixed random seeds, and the same script gives the same files. See docs/modules/audio.md.

Usage:
    scripts/make_sounds.py            synthesise into frontend/assets/audio and check the files
    scripts/make_sounds.py --check    only check the committed files (peak, clipping, DC offset, loop seam)
    scripts/make_sounds.py --out DIR  synthesise into DIR

Format: mono, 22.05 kHz, 16 bit PCM WAV (about 1.6 MB for the loops, 3.4 MB in all). The Godot imports
(`*.wav.import`) are set to uncompressed PCM, loops to forward loops over the whole file.

Loops are periodic by construction: the noise is shaped in the frequency domain on the circular
buffer of the loop and every droplet or bubble is added with wrap-around, so the last sample is
followed by the first without a jump. The check measures it at the seam all the same.

Ink on paper, in sound: everything is soft, low in level and without a sharp attack.
"""

from __future__ import annotations

import argparse
import hashlib
import sys
import wave
from pathlib import Path

import numpy as np

SR = 22050
ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "frontend" / "assets" / "audio"

# Limits of the check, all in dB relative to full scale or as a share of it.
PEAK_LIMIT_DB = -1.0  # no file may reach this
DC_LIMIT = 0.002  # |mean| of a file, share of full scale
EDGE_LIMIT = 0.004  # first and last sample of a one-shot, share of full scale
SEAM_RATIO_LIMIT = 5.0  # jump at the loop point against the typical sample-to-sample step
SEAM_LEVEL_LIMIT_DB = 3.0  # level difference between the last and the first 500 ms of a loop

# name -> (kind, seconds, peak in dBFS); kind "loop" or "shot".
SPEC = {
    "rain_light": ("loop", 10.0, -4.0),
    "rain_heavy": ("loop", 10.0, -4.0),
    "wind": ("loop", 16.0, -4.0),
    "river": ("loop", 12.0, -4.0),
    "thunder_1": ("shot", 7.0, -3.0),
    "thunder_2": ("shot", 6.0, -3.0),
    "thunder_3": ("shot", 8.0, -3.0),
    "flood": ("shot", 4.5, -4.0),
    "pen_1": ("shot", 0.22, -8.0),
    "pen_2": ("shot", 0.18, -8.0),
    "page": ("shot", 0.6, -7.0),
    "stamp": ("shot", 0.7, -5.0),
    "warn": ("shot", 0.9, -9.0),
}


def rng_for(name: str) -> np.random.Generator:
    """A generator seeded from the sound's name: the files never depend on the order of synthesis."""
    return np.random.default_rng(int(hashlib.sha256(name.encode()).hexdigest()[:8], 16))


# ---------------------------------------------------------------------------------------------
# Building blocks
# ---------------------------------------------------------------------------------------------


def shaped_noise(n: int, rng: np.random.Generator, gain) -> np.ndarray:
    """White noise of n samples multiplied by gain(frequency in Hz) in the frequency domain.

    The inverse transform is periodic with n samples, so a loop made of it has no seam."""
    spectrum = np.fft.rfft(rng.standard_normal(n))
    freqs = np.fft.rfftfreq(n, 1.0 / SR)
    g = np.asarray(gain(np.maximum(freqs, 1e-9)), dtype=float)
    g[0] = 0.0  # no DC component
    out = np.fft.irfft(spectrum * g, n)
    return out / (np.std(out) + 1e-12)


def band(f_lo: float, f_hi: float, slope: float = 0.0, order: float = 4.0):
    """Gain of a smooth band-pass (Butterworth-like edges) with a spectral tilt of `slope` (per octave in power-ish terms)."""

    def gain(f):
        hp = 1.0 / np.sqrt(1.0 + (f_lo / f) ** (2 * order))
        lp = 1.0 / np.sqrt(1.0 + (f / f_hi) ** (2 * order))
        return hp * lp * (f / 1000.0) ** slope

    return gain


def slow_modulation(n: int, rng: np.random.Generator, cycles: float, lo: float, hi: float) -> np.ndarray:
    """A periodic, smoothly wandering curve between lo and hi: filtered noise below `cycles` per loop."""
    spectrum = np.fft.rfft(rng.standard_normal(n))
    k = np.arange(spectrum.size)
    g = np.where(k == 0, 0.0, 1.0 / (1.0 + (k / cycles) ** 4))
    x = np.fft.irfft(spectrum * g, n)
    x = (x - x.min()) / (x.max() - x.min() + 1e-12)
    return lo + (hi - lo) * x


def add_wrapped(buf: np.ndarray, start: int, burst: np.ndarray) -> None:
    """Adds `burst` at `start` with wrap-around (the loop stays periodic)."""
    idx = (start + np.arange(burst.size)) % buf.size
    np.add.at(buf, idx, burst)


def droplets(n: int, rng: np.random.Generator, per_second: float, f_lo: float, f_hi: float, ms: float, amp_spread: float) -> np.ndarray:
    """Short soft ticks (a damped sine of 2 to 6 ms) at random times of the loop."""
    out = np.zeros(n)
    count = int(per_second * n / SR)
    length = int(ms * 1e-3 * SR)
    t = np.arange(length) / SR
    for _ in range(count):
        f = rng.uniform(f_lo, f_hi)
        decay = rng.uniform(0.8, 1.6) * length / SR / 4.0
        burst = np.sin(2 * np.pi * f * t) * np.exp(-t / decay) * np.exp(rng.normal(0.0, amp_spread))
        add_wrapped(out, int(rng.integers(0, n)), burst)
    return out


def bubbles(n: int, rng: np.random.Generator, per_second: float, f_lo: float, f_hi: float) -> np.ndarray:
    """Water bubbles of a river: short sine glides that rise in pitch under a smooth window."""
    out = np.zeros(n)
    for _ in range(int(per_second * n / SR)):
        ms = rng.uniform(18.0, 60.0)
        length = int(ms * 1e-3 * SR)
        t = np.arange(length) / SR
        f0 = rng.uniform(f_lo, f_hi)
        phase = 2 * np.pi * (f0 * t + 0.5 * (f0 * 2.5) * t**2 / (length / SR))
        window = np.sin(np.pi * np.arange(length) / length) ** 2
        add_wrapped(out, int(rng.integers(0, n)), np.sin(phase) * window * np.exp(rng.normal(-0.3, 0.5)))
    return out


def mix(*parts: tuple[np.ndarray, float]) -> np.ndarray:
    return sum(p * g for p, g in parts)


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


def rain_light(n: int, rng: np.random.Generator) -> np.ndarray:
    """A fine patter: a hush of soft noise (0.8 to 7 kHz) with sparse small drops on leaves."""
    hush = shaped_noise(n, rng, band(800, 7000, -0.4))
    drops = droplets(n, rng, 45, 2200, 5200, 5, 0.45)
    swell = slow_modulation(n, rng, 3, 0.85, 1.0)
    return mix((hush * swell, 1.0), (drops / (np.std(drops) + 1e-9), 0.55))


def rain_heavy(n: int, rng: np.random.Generator) -> np.ndarray:
    """A downpour: a broad roar with a low body, dense drops and a slow surging of the intensity."""
    roar = shaped_noise(n, rng, band(350, 9000, -0.25))
    body = shaped_noise(n, rng, band(120, 700, 0.0))
    drops = droplets(n, rng, 420, 1200, 4200, 6, 0.6)
    surge = slow_modulation(n, rng, 4, 0.75, 1.0)
    return mix((roar * surge, 1.0), (body, 0.45), (drops / (np.std(drops) + 1e-9), 0.7))


def wind(n: int, rng: np.random.Generator) -> np.ndarray:
    """Wind in the trees: a low whoosh and a mid band that rise and fall with the gusts."""
    gust = slow_modulation(n, rng, 5, 0.0, 1.0)
    low = shaped_noise(n, rng, band(60, 450, 0.0))
    mid = shaped_noise(n, rng, band(350, 1800, -0.3))
    hiss = shaped_noise(n, rng, band(1500, 5000, -0.6))
    return mix((low * (0.35 + 0.65 * gust), 1.0), (mid * gust**2.0, 0.55), (hiss * gust**3.0, 0.18))


def river(n: int, rng: np.random.Generator) -> np.ndarray:
    """A brook over stones: a running hiss with a low murmur and many small rising bubbles."""
    run = shaped_noise(n, rng, band(250, 3500, -0.5))
    murmur = shaped_noise(n, rng, band(80, 400, 0.0))
    pops = bubbles(n, rng, 38, 380, 1300)
    flutter = slow_modulation(n, rng, 6, 0.8, 1.0)
    return mix((run * flutter, 1.0), (murmur, 0.5), (pops / (np.std(pops) + 1e-9), 0.45))


def thunder(n: int, rng: np.random.Generator, rolls: int, length: float) -> np.ndarray:
    """Distant thunder: a soft crack, then a low rolling rumble in several swells that dies away."""
    t = np.arange(n) / SR
    rumble = smooth_noise(n, rng, 260.0)
    rumble += 0.6 * smooth_noise(n, rng, 110.0)
    env = np.zeros(n)
    at = 0.05
    for i in range(rolls):
        rise = rng.uniform(0.15, 0.5)
        decay = rng.uniform(0.7, 1.7) * (1.0 - 0.5 * i / rolls) * length / 6.0
        amp = (0.55 ** i) * rng.uniform(0.8, 1.0)
        u = t - at
        shape = np.where(u > 0, (1 - np.exp(-u / rise)) * np.exp(-u / decay), 0.0)
        env += amp * shape
        at += rng.uniform(0.5, 1.4)
    rumble = rumble * env
    crack = smooth_noise(n, rng, 1800.0) - lowpass_once(rng.standard_normal(n), 300.0)
    crack = crack * np.exp(-t / 0.09) * (1 - np.exp(-t / 0.012))
    x = rumble / (np.std(rumble) + 1e-12) * 1.0 + crack / (np.std(crack) + 1e-12) * 0.22 * np.exp(-t / 0.2)
    return fade(x, 25, 600)


def flood(n: int, rng: np.random.Generator) -> np.ndarray:
    """A flash-flood mark: a low surge of water that swells for a second and runs out, with gurgling."""
    t = np.arange(n) / SR
    surge = smooth_noise(n, rng, 420.0) + 0.7 * smooth_noise(n, rng, 120.0)
    env = (1 - np.exp(-t / 0.9)) * np.exp(-t / 1.6)
    gurgle = np.zeros(n)
    for _ in range(int(26 * n / SR)):
        length = int(rng.uniform(25, 70) * 1e-3 * SR)
        u = np.arange(length) / SR
        f0 = rng.uniform(180, 520)
        burst = np.sin(2 * np.pi * (f0 * u + 0.5 * f0 * 2.2 * u**2 / (length / SR))) * np.sin(np.pi * np.arange(length) / length) ** 2
        add_wrapped(gurgle, int(rng.integers(0, n)), burst * rng.uniform(0.4, 1.0))
    x = surge * env / (np.std(surge * env) + 1e-12) + 0.5 * gurgle * env / (np.std(gurgle * env) + 1e-12)
    return fade(x, 40, 900)


def pen(n: int, rng: np.random.Generator, tilt: float) -> np.ndarray:
    """A pen stroke on paper: a short scratch of band-passed noise whose brightness drifts."""
    t = np.arange(n) / SR
    d = n / SR
    noise = rng.standard_normal(n)
    s = np.fft.rfft(noise)
    f = np.fft.rfftfreq(n, 1.0 / SR)
    lo = 1400.0 + 900.0 * tilt
    scratch = np.fft.irfft(s * band(lo, lo * 3.2, 0.0, 3.0)(np.maximum(f, 1e-9)), n)
    tremor = 0.75 + 0.25 * np.sin(2 * np.pi * (38.0 + 10 * tilt) * t + rng.uniform(0, 6.28))
    env = np.sin(np.pi * np.clip(t / d, 0, 1)) ** 1.5 * (1.0 - 0.3 * t / d)
    return fade(scratch * tremor * env, 6, 40)


def page(n: int, rng: np.random.Generator) -> np.ndarray:
    """A page turned: a soft swish of paper rising and falling, with a few small crackles."""
    t = np.arange(n) / SR
    d = n / SR
    swish = shaped_noise(n, rng, band(900, 5500, -0.3, 3.0))
    env = np.sin(np.pi * np.clip(t / (0.85 * d), 0, 1)) ** 2 * np.exp(-0.8 * t / d)
    crackle = np.zeros(n)
    for _ in range(14):
        at = int(rng.uniform(0.05, 0.8) * n)
        length = int(rng.uniform(1.5, 4.0) * 1e-3 * SR)
        u = np.arange(length) / SR
        burst = rng.standard_normal(length) * np.exp(-u / (length / SR / 3.0))
        add_wrapped(crackle, at, burst * rng.uniform(0.3, 1.0))
    crackle = lowpass_once(crackle, 6000.0) * np.sin(np.pi * np.clip(t / d, 0, 1))
    return fade(swish * env + 0.9 * crackle / (np.std(crackle) + 1e-12) * 0.12, 15, 120)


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
    kind, seconds, peak_db = SPEC[name]
    n = int(round(seconds * SR))
    rng = rng_for(name)
    x = {
        "rain_light": lambda: rain_light(n, rng),
        "rain_heavy": lambda: rain_heavy(n, rng),
        "wind": lambda: wind(n, rng),
        "river": lambda: river(n, rng),
        "thunder_1": lambda: thunder(n, rng, 4, seconds),
        "thunder_2": lambda: thunder(n, rng, 3, seconds),
        "thunder_3": lambda: thunder(n, rng, 5, seconds),
        "flood": lambda: flood(n, rng),
        "pen_1": lambda: pen(n, rng, 0.0),
        "pen_2": lambda: pen(n, rng, 0.8),
        "page": lambda: page(n, rng),
        "stamp": lambda: stamp(n, rng),
        "warn": lambda: warn(n, rng),
    }[name]()
    if kind == "loop":
        x = x - np.mean(x)
        # The loop is periodic, so any rotation is the same loop: start it where the signal is calmest
        # (smallest steps within 3 samples of the seam), so that a loud drop never sits on the seam.
        step = np.abs(np.diff(np.concatenate([x, x[:1]])))
        local = np.max(np.stack([np.roll(step, k) for k in range(-3, 4)]), axis=0)
        x = np.roll(x, -(int(np.argmin(local)) + 1))
    else:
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


def patch_import(path: Path, kind: str) -> None:
    """Sets the Godot import of a WAV to uncompressed PCM (the default, QOA, is lossy) and loops to forward loops.

    Godot writes `<name>.wav.import` when the project is imported; the file is committed like the other
    imports. Does nothing for a sound that has not been imported yet: import (frontend/check.sh), run again."""
    imp = path.with_name(path.name + ".import")
    if not imp.exists():
        return
    text = imp.read_text()
    text = "\n".join(
        "compress/mode=0" if line.startswith("compress/mode=") else
        ("edit/loop_mode=2" if kind == "loop" else "edit/loop_mode=1") if line.startswith("edit/loop_mode=") else line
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
    kind, seconds, _ = SPEC[name]
    x, rate = read_wav(path)
    problems = []
    if rate != SR:
        problems.append(f"sample rate {rate}")
    if abs(x.size / SR - seconds) > 1.0 / SR:
        problems.append(f"length {x.size / SR:.3f} s, expected {seconds}")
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
    line = f"{name:11s} {kind:4s} {x.size / SR:5.2f} s  peak {db(peak):6.1f} dBFS  rms {db(rms):6.1f} dBFS  dc {dc:+.6f}  clipped {clipped}"
    if kind == "loop":
        step = np.diff(x)
        typical = float(np.sqrt(np.mean(step**2)))
        jump = abs(float(x[0] - x[-1]))
        ratio = jump / (typical + 1e-12)
        tail, head = x[-SR // 2 :], x[: SR // 2]
        level = abs(db(np.sqrt(np.mean(tail**2))) - db(np.sqrt(np.mean(head**2))))
        # Spectral continuity: the step across the seam against the steps in the body of the loop.
        worst_body = float(np.max(np.abs(step)))
        exceed = float(np.mean(np.abs(step) > jump))
        line += (f"  seam jump {jump:.5f} = {ratio:.2f} x rms step, exceeded by {100 * exceed:.0f} % of the {step.size} steps in the body "
                 f"(max {worst_body:.5f}), 500 ms level diff {level:.2f} dB")
        if ratio > SEAM_RATIO_LIMIT:
            problems.append(f"loop seam jump {ratio:.1f} x the typical step")
        if jump > worst_body:
            problems.append("loop seam jump larger than any step inside the loop")
        if level > SEAM_LEVEL_LIMIT_DB:
            problems.append(f"level differs by {level:.2f} dB across the seam")
    else:
        edge = max(abs(float(x[0])), abs(float(x[-1])))
        line += f"  edge {edge:.5f}"
        if edge > EDGE_LIMIT:
            problems.append(f"one-shot starts or ends at {edge:.4f}, expect a click")
    return problems, line


def check(out: Path) -> int:
    failed = 0
    total = 0
    for name in SPEC:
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
    print(f"{len(SPEC)} files, {total / 1e6:.2f} MB, {failed} failing")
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
            patch_import(args.out / f"{name}.wav", SPEC[name][0])
    return check(args.out)


if __name__ == "__main__":
    sys.exit(main())
