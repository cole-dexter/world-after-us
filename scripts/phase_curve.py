"""Fit an hourly rain/snow transition from Portland present-weather codes.

The weather code is a label. It is never an input to the executable. Estimate
event probability, not the mass fraction of a measured mixed-phase storm.
"""
import argparse
import csv
import datetime as dt
import hashlib
from pathlib import Path
import re

import numpy as np

from station_inputs import DATA, YEARS
from station_pack import value

SPLIT = "2010-07-01"
# Accept unambiguous rain or snow. Exclude blowing snow, ice pellets,
# freezing rain, fog-only observations, unknown and mixed phases.
CODE = re.compile(r"(?<![A-Z])(?:SH)?(RA|SN)(?![A-Z])")
OTHER = re.compile(r"FZ|BLSN|DRSN|DZ|SG|IC|PL|GS|GR|UP")


def phase(text):
    kinds = set(CODE.findall(text))
    return int("SN" in kinds) if len(kinds) == 1 and not OTHER.search(text) else None


def data(folder):
    hashes = {name: digest for digest, name in
              (line.split() for line in (DATA / "station-inputs.sha256").read_text().splitlines())}
    for year in YEARS:
        source = folder / f"air-{year}.csv"
        if hashlib.sha256(source.read_bytes()).hexdigest() != hashes[source.name]:
            raise ValueError(f"Unexpected source {source}")
        selected = {}
        with source.open(encoding="utf8", newline="") as raw:
            for row in csv.DictReader(raw):
                kind = row["REPORT_TYPE"].strip()
                if kind not in {"SAO", "SY-SA", "FM-15", "SY-MT", "SY-ME"}:
                    continue
                date = dt.datetime.fromisoformat(row["DATE"])
                hour = (date + dt.timedelta(minutes=30)).replace(minute=0, second=0)
                offset = abs((date - hour).total_seconds())
                if offset > 1200 or hour.year != year:
                    continue
                priority = (kind in {"SAO", "FM-15", "SY-SA"}, -offset)
                if hour in selected and selected[hour][0] >= priority:
                    continue
                t = value(row["HourlyDryBulbTemperature"].strip(), -700, 600, 32767, 50/9, -32)
                rh = value(row["HourlyRelativeHumidity"].strip(), 0, 100, 255)
                actual = phase(row["HourlyPresentWeatherType"])
                selected[hour] = priority, t, rh, actual
        for hour in sorted(selected):
            _, t, rh, actual = selected[hour]
            if -120 <= t <= 120 and 20 <= rh <= 100 and actual is not None:
                yield hour.date().isoformat(), t/10, (100-rh)/100, actual


def fit(x, y):
    # Fisher scoring. A column of ones, degrees Celsius and 1 - RH.
    coeff = np.zeros(x.shape[1])
    for _ in range(60):
        p = 1 / (1 + np.exp(-x @ coeff))
        update = np.linalg.solve((x.T * (p * (1-p))) @ x, x.T @ (y - p))
        coeff += update
        if np.max(abs(update)) < 1e-10:
            if coeff[1] >= 0 or coeff[2] <= 0:
                raise ValueError("Unexpected direction for air temperature or humidity")
            return coeff
    raise ValueError("Transition did not converge")


def report(folder, test_set):
    days, t, dry, labels = zip(*data(folder))
    t, labels = np.asarray(t), np.asarray(labels)
    x = np.column_stack((np.ones_like(t), t, dry))
    train = np.asarray(days) < SPLIT
    coeff = fit(x[train], labels[train])
    print("log odds", *[round(v, 8) for v in coeff])
    # Use the same constants and all-rain/all-snow limits as the runtime.
    rounded = np.round(coeff, 5)
    if not np.array_equal(rounded, [-0.20695, -1.62931, 9.06576]):
        raise ValueError("Estimated log odds differ from runtime")
    score = x @ rounded
    snow = 1 / (1 + np.exp(-score))
    snow[(score <= -4.6) | (t >= 8)] = 0.
    snow[(score >= 4.6) | (t <= -6)] = 1.
    for name, mask in (("fit", train), ("evaluation", ~train)):
        if name == "evaluation" and not test_set:
            continue
        for group, ids in (("all", mask), ("near freezing", mask & (abs(t) <= 3))):
            y = labels[ids]
            print(name, group, len(y), int(y.sum()), "snow reports")
            for kind, p in (("fixed", np.clip(0.5 - 0.5*t[ids], 0, 1)),
                            ("humidity", snow[ids])):
                print(kind, "brier", round(float(((p-y)**2).mean()), 6),
                      "accuracy", round(float(((p >= 0.5) == y).mean()), 6))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("folder", type=Path)
    ap.add_argument("--evaluate", action="store_true")
    opt = ap.parse_args()
    report(opt.folder, opt.evaluate)
