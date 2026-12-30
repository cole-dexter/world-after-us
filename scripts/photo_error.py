"""Measure display-space error against independent, higher-sample photographs.

Takes an extracted desktop executable with the reference visits beside it.
Requires Pillow. All RGB inputs are direct PNG exports of the executable.
"""
import argparse
from math import sqrt
from pathlib import Path
import subprocess

from PIL import Image


def pixels(path):
    with Image.open(path) as f:
        if f.mode != "RGB" or f.size != (256, 144):
            raise ValueError(path)
        return f.tobytes()


def rmse(a, b):
    return sqrt(sum((x-y)**2 for x, y in zip(a, b, strict=True)) / len(a))


def compare(app, directory, stop, exposure, threads):
    finished, raw, reference = (directory / f"{stop}-{label}.png" for label in
                                ("filtered", "raw", "reference"))
    command = [app, "--field", str(stop), "--ev", str(exposure), "--size", "256x144",
               "--threads", str(threads)]
    subprocess.run([*command, "--samples", "8", "--photo", finished, "--compare", raw],
                   check=True)
    subprocess.run([*command, "--samples", "128", "--scramble", "32491",
                    "--unfiltered", "--photo", reference], check=True)
    target = pixels(reference)
    before, after = (rmse(pixels(item), target) for item in (raw, finished))
    print(f"Visit {stop} raw {before:.3f} filtered {after:.3f} RGB levels, "
          f"reduction {100*(1-after/before):.2f}%", flush=True)
    return after < before


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--threads", type=int, default=2)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    results = [compare(args.app.resolve(), args.output, stop, ev, args.threads)
               for stop, ev in [(1, 1.75), (13, 0.375)]]
    if not all(results):
        raise SystemExit("Reconstruction failed to reduce error at one or more visits")
