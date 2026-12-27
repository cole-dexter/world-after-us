#!/usr/bin/env python3
"""Fit bounded size curves to HF339 and measure *plot-held-out* errors.

Sullivan F, Ducey M, Palace M (2023). Harvard Forest Data Archive HF339 v3.
https://doi.org/10.6073/pasta/4de496ce2e8e3d0ce1242edfd1a0b4bd

No tree tags, measurements or coordinates are redistributed. Supply a folder
of original tables. Optional --download obtains missing files from Harvard.
Only the Python standard library is needed.
"""
import argparse
from collections import Counter
import csv
import hashlib
import math
from pathlib import Path
from statistics import mean, median
import sys
import urllib.request

SITE = "https://harvardforest.fas.harvard.edu/data/p33/hf339/"
TREE = "hf339-01-hf-tree-2013.csv"
CODES = "hf339-02-species.csv"
FILES = {
    TREE: "9965dbdae21420d03ca40657df62c6622b06789b85319d21529b8da6aeab5066",
    CODES: "9087543aca663853c0317a8c6413d8b25d13beff459526d14e799482aa9beeb0",
}

# These are the three represented taxa with > 30 complete individuals.
GROUPS = {
    "querru": ("Quercus rubra", 29),
    "acerru": ("Acer rubrum", 25),
    "pinust": ("Pinus strobus", 32),
}


def read(folder, filename, download):
    path = folder / filename
    if path.is_file():
        data = path.read_bytes()
    elif download:
        with urllib.request.urlopen(SITE + filename, timeout=90) as request:
            data = request.read(1024 * 1024)
    else:
        raise FileNotFoundError(path)
    if hashlib.sha256(data).hexdigest() != FILES[filename]:
        raise ValueError(f"{filename} does not match the HF339 v3 input")
    if not path.exists():
        folder.mkdir(exist_ok=True, parents=True)
        with path.open("xb") as out:
            out.write(data)
    return list(csv.DictReader(data.decode("utf8").splitlines()))


def observations(trees, code):
    # Each observation gets unit weight. The original variable-radius
    # sampling favours large trees. Don't use it for density per hectare.
    for t in trees:
        if t["species"] != code:
            continue
        fields = [t[k] for k in ("dbh", "height", "cbh", "rad.in", "rad.out")]
        if "NA" in fields:
            continue
        d, h, base, a, b = map(float, fields)
        # Three crowns have a negative inward radius. Keep signed
        # offsets in the span (a+b) of the overhanging crown.
        if not (d > 0 and h > 1.3 and 0 < base < h and a + b >= 0):
            raise ValueError(f"Unexpected size for {code}")
        yield (t["plot"], d, h, (a + b) * 0.5, base / h)


def fit(rows, field):
    # For each fixed e-folding rate, least squares has an analytic optimum
    # for the amplitude. Bound the asymptote to avoid unphysical extrapolation.
    offset, low, high = (1.3, 20, 39) if field == 2 else (0, 3, 9)
    best = (math.inf, 0, 0)
    for j in range(15, 221):
        rate = j * 0.0005
        x = [-math.expm1(-rate * row[1]) for row in rows]
        y = [row[field] - offset for row in rows]
        amplitude = sum(a * b for a, b in zip(x, y)) / sum(a * a for a in x)
        amplitude = min(high, max(low, amplitude))
        loss = sum((a * amplitude - b) ** 2 for a, b in zip(x, y))
        best = min(best, (loss, amplitude, rate))
    return round(best[1], 4), round(best[2], 4)


def parameters(rows):
    return (*fit(rows, 2), *fit(rows, 3), round(median(r[4] for r in rows), 4))


def predict(p, d):
    return (1.3 - p[0] * math.expm1(-p[1] * d), -p[2] * math.expm1(-p[3] * d), p[4])


def scores(residual):
    return (mean(residual), mean(map(abs, residual)), math.sqrt(mean(e * e for e in residual)))


def assess(rows, older):
    plots = sorted({r[0] for r in rows})
    residuals = []
    for omit in plots:
        fitted = parameters([r for r in rows if r[0] != omit])
        for plot, d, h, rad, b in rows:
            if plot == omit:
                height, radius, base = predict(fitted, d)
                legacy = 1.3 - older * math.expm1(-0.039 * d)
                prior = min(5.6, 0.17 + 0.11 * d)
                residuals.append((height - h, radius - rad, base - b, legacy - h, prior - rad))
    assert len(residuals) == len(rows)
    return len(plots), [scores(v) for v in zip(*residuals)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--download", action="store_true")
    args = parser.parse_args()
    trees = read(args.folder, TREE, args.download)
    if len(trees) != 374:
        raise ValueError("Unexpected number of trees")
    codes = {r["species.code"]: r["species.name"] for r in read(args.folder, CODES, args.download)}
    counts = Counter(t["species"] for t in trees)
    out = csv.writer(sys.stdout, lineterminator="\n")
    quantities = ["height_m", "radius_m", "base_fraction", "prior_height_m", "prior_radius_m"]
    out.writerow(["code", "species", "total", "trees", "plots", "min_cm", "max_cm", "height_a", "height_k",
                  "radius_a", "radius_k", "base"] +
                 [f"{q}_{stat}" for q in quantities for stat in ["bias", "mae", "rmse"]])
    for code, (name, old) in GROUPS.items():
        rows = list(observations(trees, code))
        if codes[code] != name or len(rows) < 30:
            raise ValueError(code)
        plots, errors = assess(rows, old)
        d = [row[1] for row in rows]
        out.writerow([code, name, counts[code], len(rows), plots, min(d), max(d), *parameters(rows)] +
                     [f"{x:.5f}" for triple in errors for x in triple])


if __name__ == "__main__":
    main()
