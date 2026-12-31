#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.10,<3.14"
# dependencies = ["numpy", "numba"]
# ///
"""Synthesize creature calls by simulating a throat.

    scripts/creature_voice.py [CALL...] [--takes N] [--seed N] [--to DIR]

Writes numbered takes of each call (default: all of them) as WAV files, for `sfx_picker.py` to
sort. The same seed gives the same takes.

A throat is up to two voices blowing into one tube. A voice is a pair of vocal folds, each two
masses on springs (Steinecke and Herzel, 1995). A mismatched pair closes unevenly, but on its own
keeps a steady pitch, so the script also shakes the folds within each cycle, harder the worse the
mismatch: the roughness of a real animal. The two voices share one breath, so each flutters at the
other's pitch. The tube is a chain of short sections (Kelly and Lochbaum, 1962), whose length
sets how large the animal sounds and whose front section is the mouth.

A call is a set of curves, each a list of (seconds, value) points:

    pitch, pitch2   Hz, of each voice
    push, push2     air pressure: 0 silent, 1 ordinary, 3 forced
    uneven, uneven2 mismatch of the folds: 0 matched and clear, 0.3 rough, 0.5 breaking up
    breath          hiss of air through the throat
    growl           depth, 0 to 1, of a slow flutter over everything
    mouth           0 nearly shut, 1 wide open
"""

import argparse
import wave
from pathlib import Path

import numpy as np
from numba import njit

RATE = 44100
OVERSAMPLE = 2
SIM_RATE = RATE * OVERSAMPLE
SPEED_OF_SOUND = 35000.0  # cm/s, in warm damp air
FOLD_PITCH = 140.0  # Hz, what matched folds sing when their time is not scaled
# How far a mismatch lowers the folds' pitch, measured: (uneven, fraction of FOLD_PITCH).
SAG = [(0, 1.0), (0.1, 0.94), (0.2, 0.86), (0.3, 0.71), (0.4, 0.57), (0.5, 0.44), (0.6, 0.35)]

CALLS = {
    # A bark that opens into a wail, splits into two voices, and collapses.
    "wail": dict(
        length=2.9, tube=27.0, flutter=38.0,
        pitch=[(0, 170), (0.12, 390), (0.3, 430), (0.42, 820), (1.1, 980), (1.9, 760), (2.6, 330)],
        push=[(0, 0), (0.05, 2.2), (0.35, 1.6), (0.5, 1.3), (1.7, 1.5), (2.2, 1.9), (2.75, 0)],
        uneven=[(0, 0.45), (0.3, 0.35), (0.5, 0.04), (1.5, 0.08), (2.0, 0.45), (2.7, 0.5)],
        pitch2=[(0, 900), (0.7, 930), (1.1, 1060), (1.7, 1420), (2.1, 1290), (2.7, 620)],
        push2=[(0, 0), (0.6, 0), (0.95, 1.1), (1.8, 1.3), (2.3, 0.8), (2.6, 0)],
        uneven2=[(0, 0.05), (1.4, 0.1), (2.2, 0.4)],
        breath=[(0, 0.6), (0.4, 0.15), (1.6, 0.25), (2.3, 0.7), (2.9, 0)],
        growl=[(0, 0.7), (0.35, 0.4), (0.55, 0.05), (1.6, 0.1), (2.1, 0.6), (2.8, 0.8)],
        mouth=[(0, 0.2), (0.12, 0.9), (0.45, 0.45), (1.1, 0.6), (1.9, 0.8), (2.7, 0.15)],
    ),
    # A shepherd's bark with a shriek riding on it.
    "bark": dict(
        length=0.55, tube=25.0, flutter=52.0,
        pitch=[(0, 230), (0.05, 470), (0.14, 430), (0.3, 210)],
        push=[(0, 0), (0.02, 2.8), (0.14, 2.2), (0.3, 0)],
        uneven=[(0, 0.4), (0.06, 0.3), (0.2, 0.5)],
        pitch2=[(0, 900), (0.08, 1250), (0.25, 980), (0.45, 600)],
        push2=[(0, 0), (0.05, 0.9), (0.2, 1.0), (0.42, 0)],
        uneven2=[(0, 0.1), (0.3, 0.35)],
        breath=[(0, 0), (0.02, 1.0), (0.2, 0.5), (0.5, 0)],
        growl=[(0, 0.5), (0.3, 0.6)],
        mouth=[(0, 0.1), (0.07, 1.0), (0.2, 0.7), (0.4, 0.1)],
    ),
    # A low growl with a faint moan above it, rising to a snap.
    "snarl": dict(
        length=1.9, tube=29.0, flutter=27.0,
        pitch=[(0, 75), (0.8, 90), (1.3, 125), (1.5, 260), (1.75, 120)],
        push=[(0, 0), (0.15, 1.2), (1.2, 1.8), (1.5, 2.8), (1.8, 0)],
        uneven=[(0, 0.35), (1.0, 0.45), (1.5, 0.5)],
        pitch2=[(0, 420), (0.9, 510), (1.45, 900), (1.8, 500)],
        push2=[(0, 0), (0.4, 0), (0.9, 0.35), (1.4, 0.8), (1.75, 0)],
        uneven2=[(0, 0.1), (1.4, 0.4)],
        breath=[(0, 0.3), (1.0, 0.6), (1.5, 1.2), (1.9, 0)],
        growl=[(0, 0.8), (1.2, 0.7), (1.6, 0.4)],
        mouth=[(0, 0.12), (1.1, 0.3), (1.5, 0.95), (1.8, 0.1)],
    ),
    # A breath dragged in, the throat catching on it: for between the other calls.
    "gasp": dict(
        length=1.3, tube=27.0, flutter=33.0,
        pitch=[(0, 380), (0.6, 620), (1.1, 900)],
        push=[(0, 0), (0.25, 0.3), (0.7, 0.9), (1.05, 0.7), (1.15, 0)],
        uneven=[(0, 0.5), (0.7, 0.3), (1.1, 0.5)],
        pitch2=[(0, 700), (1.1, 1300)],
        push2=[(0, 0), (0.5, 0), (0.9, 0.5), (1.1, 0)],
        uneven2=[(0, 0.4)],
        breath=[(0, 0), (0.3, 1.2), (0.9, 1.8), (1.15, 0.8), (1.25, 0)],
        growl=[(0, 0.6), (1.1, 0.3)],
        mouth=[(0, 0.5), (0.6, 0.35), (1.1, 0.2)],
    ),
}


# --- The simulation ------------------------------------------------------------------------------


@njit(cache=True)
def fold_flow(pitch, push, uneven, kick):
    """Air flow through one pair of folds, per sample. Units inside: cm, g, ms.

    `kick` is a small random force, without which still folds would never start.
    """
    m1, m2, k1, k2, kc, damp = 0.125, 0.025, 0.08, 0.008, 0.025, 0.02
    rest, width, thick, rho = 0.05, 1.4, 0.25, 0.00113
    x = np.zeros((2, 2))
    v = np.zeros((2, 2))
    x[0, 0] = 0.01
    out = np.zeros(len(pitch))
    for n in range(len(pitch)):
        pressure = 0.008 * push[n]
        # Speeding up the folds' time raises the pitch and leaves their behaviour alone.
        step = pitch[n] / FOLD_PITCH * 1000.0 / SIM_RATE
        parts = int(np.ceil(step / 0.05))
        dt = step / parts
        flow = 0.0
        for _ in range(parts):
            a1 = rest + width * (x[0, 0] + x[1, 0])
            a2 = rest + width * (x[0, 1] + x[1, 1])
            narrow = max(0.0, min(a1, a2))
            below = pressure * (1.0 - (narrow / a1) ** 2) if a1 > 0 else 0.0
            hit1 = 3 * k1 * a1 / (2 * width) if a1 < 0 else 0.0
            hit2 = 3 * k2 * a2 / (2 * width) if a2 < 0 else 0.0
            for s in range(2):
                q = 1.0 if s == 0 else 1.0 - uneven[n]
                pull = q * kc * (x[s, 0] - x[s, 1])
                f1 = width * thick * below - damp * v[s, 0] - q * k1 * x[s, 0] - q * hit1 - pull
                f1 += 1e-4 * kick[n] * push[n]
                f2 = -damp * v[s, 1] - q * k2 * x[s, 1] - q * hit2 + pull
                v[s, 0] += dt * f1 * q / m1
                v[s, 1] += dt * f2 * q / m2
            x += dt * v
            flow += narrow * np.sqrt(2 * pressure / rho)
        out[n] = flow / parts
    return out


@njit(cache=True)
def tube_sound(source, mouth, sections):
    """What leaves the mouth when `source` is blown into the throat end of the tube."""
    right = np.zeros(sections)
    left = np.zeros(sections)
    area = np.zeros(sections)
    out = np.zeros(len(source))
    lip = 0.0
    for n in range(len(source)):
        if n % 32 == 0:
            for i in range(sections):
                at = i / (sections - 1)
                # A narrow throat, a wider cavity behind the tongue, then the long muzzle.
                base = 1.2 + 3.0 * np.exp(-(((at - 0.38) / 0.16) ** 2)) + 1.6 * at
                front = min(1.0, max(0.0, (at - 0.45) / 0.55))
                area[i] = base * (1 - front) + front * (0.35 + 9.0 * mouth[n])
        new_right = np.empty(sections)
        new_left = np.empty(sections)
        new_right[0] = 0.8 * left[0] + source[n]
        for i in range(sections - 1):
            k = (area[i] - area[i + 1]) / (area[i] + area[i + 1])
            change = k * (right[i] - left[i + 1])
            new_right[i + 1] = right[i] + change
            new_left[i] = left[i + 1] + change
        # High notes escape the mouth; low ones are reflected back inverted.
        lip += 0.55 * (right[-1] - lip)
        new_left[-1] = -0.9 * lip
        out[n] = right[-1] + new_left[-1]
        right = new_right * 0.9985
        left = new_left * 0.9985
    return out


# --- One take ------------------------------------------------------------------------------------


def drift(rng, count, speed):
    """Smooth random wandering, about -1 to 1, changing `speed` times a second."""
    knots = rng.normal(0, 0.5, int(count / SIM_RATE * speed) + 3)
    return np.interp(np.arange(count) / SIM_RATE * speed, np.arange(len(knots)), knots)


def low_pass(signal, cutoff):
    """Zero-phase, and gentle: half power at `cutoff`."""
    spectrum = np.fft.rfft(signal)
    freq = np.fft.rfftfreq(len(signal), 1 / SIM_RATE)
    return np.fft.irfft(spectrum / (1 + (freq / cutoff) ** 4), len(signal))


def soften(signal, cutoff):
    """Roll off above `cutoff` by 12 dB an octave."""
    freq = np.fft.rfftfreq(len(signal), 1 / SIM_RATE)
    return np.fft.irfft(np.fft.rfft(signal) / (1 + (freq / cutoff) ** 2), len(signal))


def synthesize(call, rng):
    stretch = rng.uniform(0.88, 1.15)
    count = int((call["length"] * stretch + 0.15) * SIM_RATE)
    time = np.arange(count) / SIM_RATE
    detune = 2 ** rng.normal(0, 0.09)

    def curve(name, spread, pitch=False):
        points = np.array(call[name], float)
        times = points[:, 0] * stretch
        times[1:] += rng.normal(0, 0.12, len(times) - 1) * np.diff(times)
        values = points[:, 1]
        if pitch:
            values = np.log2(values * detune) + rng.normal(0, spread, len(values))
        else:
            values = values * np.exp(rng.normal(0, spread, len(values)))
        result = np.interp(time, np.maximum.accumulate(times), values)
        smooth = int(0.012 * SIM_RATE)
        padded = np.pad(result, smooth, mode="edge")
        result = np.convolve(padded, np.hanning(smooth) / np.hanning(smooth).sum(), "same")
        result = result[smooth:-smooth]
        return 2**result if pitch else result

    flutter = call["flutter"] * 2 ** (0.4 * drift(rng, count, 7))
    beat = 0.5 + 0.5 * np.sin(2 * np.pi * np.cumsum(flutter) / SIM_RATE)
    growl = 1 - np.clip(curve("growl", 0.15), 0, 0.95) * beat**2

    flow = np.zeros(count)
    shared = np.ones(count)
    for voice in ("", "2"):
        pitch = curve("pitch" + voice, 0.05, pitch=True)
        pitch *= 2 ** (0.05 * drift(rng, count, 5) + 0.02 * drift(rng, count, 60))
        push = np.clip(curve("push" + voice, 0.12), 0, None) * growl * shared
        uneven = np.clip(curve("uneven" + voice, 0.15) + 0.04 * drift(rng, count, 9), 0, 0.6)
        rough = np.clip((uneven - 0.12) / 0.4, 0, 1)
        speed = float(np.median(pitch))
        pitch *= 2 ** (0.45 * rough * drift(rng, count, 0.7 * speed))
        push *= np.clip(1 + 0.9 * rough * drift(rng, count, 0.5 * speed), 0.1, None)
        pitch /= np.interp(uneven, *np.array(SAG).T)
        # A higher voice moves less air for the same loudness.
        voiced = fold_flow(pitch, push, uneven, rng.normal(0, 1, count))
        shared = 1 - 0.5 * np.clip(voiced / (np.percentile(voiced, 99) + 1e-9), 0, 1)
        flow += voiced * (300 / speed) ** 0.7

    breath = np.clip(curve("breath", 0.15), 0, None) * growl
    hiss = low_pass(rng.normal(0, 1, count), 7000)
    # Air hisses more while the folds are open.
    opened = flow / (flow.max() + 1e-9)
    source = np.diff(flow, prepend=0.0)
    source /= np.sqrt(np.mean(source**2)) + 1e-9
    source += 0.6 * breath * (0.4 + opened) * hiss

    # Soft tissue swallows the high notes.
    source = soften(source, 1500)

    tube = call["tube"] * rng.uniform(0.94, 1.07)
    mouth = np.clip(curve("mouth", 0.12), 0.02, 1.2)
    sound = tube_sound(source, mouth, round(tube * SIM_RATE / SPEED_OF_SOUND))

    sound -= low_pass(sound, 55)
    sound = low_pass(sound, 15000)[::OVERSAMPLE]
    fade = np.minimum(1, np.minimum(np.arange(len(sound)), np.arange(len(sound))[::-1]) / 400)
    sound = np.tanh(1.6 * sound / np.percentile(np.abs(sound), 99.5)) * fade
    return 0.89 * sound / np.abs(sound).max()


def save(path, sound):
    with wave.open(str(path), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes((sound * 32767).astype("<i2").tobytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("calls", nargs="*", metavar="CALL", help=", ".join(CALLS))
    parser.add_argument("--takes", type=int, default=6)
    parser.add_argument("--seed", type=int, default=1, help="the first take's; each take adds one")
    parser.add_argument("--to", type=Path, default=Path.home() / "Downloads/creature-voice")
    args = parser.parse_args()
    for name in args.calls:
        if name not in CALLS:
            parser.error(f"no call named {name}; there are {', '.join(CALLS)}")
    args.to.mkdir(parents=True, exist_ok=True)
    for name in args.calls or CALLS:
        for seed in range(args.seed, args.seed + args.takes):
            sound = synthesize(CALLS[name], np.random.default_rng(seed))
            path = args.to / f"nighthound-{name}-{seed:02}.wav"
            save(path, sound)
            print(f"{path}  {len(sound) / RATE:.2f}s")


if __name__ == "__main__":
    main()
