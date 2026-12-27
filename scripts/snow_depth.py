"""Compare snowline model noons with quality-screened Portland GHCN-D.

Python standard library. Input files are never changed or fetched. See
docs/SNOW.md for the geographic mismatch, model dates and selection design.
"""
import argparse
import csv
import hashlib
from collections import defaultdict
from datetime import date
from math import isfinite, sqrt
from pathlib import Path
from statistics import mean

SPLIT = "2010-07-01"
FIELDS = ("STATION", "DATE", "SNWD", "SNWD_ATTRIBUTES", "WESD", "WESD_ATTRIBUTES")
SHA = "cb313246376279b7b77856cda7273241f1718c59ddae7254d20757db1f4e35d6"


def observations(source):
    with source.open(encoding="utf8", newline="") as stream:
        rows = [r for r in csv.DictReader(stream) if "1991" < r["DATE"] < "2021"]
    normalized = "\n".join("|".join(r[k].strip() for k in FIELDS) for r in rows)
    if hashlib.sha256(normalized.encode()).hexdigest() != SHA:
        raise ValueError("Jetport data changed. Inspect the source revision before comparing.")

    def usable(r, col):
        return r[col].strip() and not r[col+"_ATTRIBUTES"].split(",")[1]

    for r in rows:
        key = r["DATE"]
        if not usable(r, "SNWD") or 6 <= int(key[5:7]) <= 9:
            continue
        depth = int(r["SNWD"])
        swe = int(r["WESD"]) / 10 if usable(r, "WESD") else 0.
        # Zero WESD, including on many deep-snow days after 1996,
        # does not certify that the water-equivalent inventory was zero.
        yield key, (depth, swe if depth > 0 and swe > 0 else None)


def noons(path, area, baseline):
    by_date = defaultdict(list)
    with path.open(encoding="utf8", newline="") as f:
        for day, r in enumerate(csv.DictReader(f), 143):
            key = r["date"]
            if int(r["model_day"]) != day or day >= 10800 or int(r["n_open"]) <= 0:
                raise ValueError(f"Inconsistent model day at {day}")
            d = date.fromisoformat(key)
            if (d.year, d.month) != (1991 + day//360, 1+(day % 360)//30):
                raise ValueError(f"Incorrect calendar at {key}")
            swe = float(r[area + "_mm"])
            depth = swe * 3 if baseline else float(r[area + "_depth_mm"])
            if not (0 <= depth and isfinite(depth) and 0 <= swe <= 4096):
                raise ValueError(f"Invalid pack on {key}")
            by_date[key].append((depth, swe))
    if sum(map(len, by_date.values())) != 10657:
        raise ValueError("Expected 10,657 model noons")
    return {day: tuple(map(mean, zip(*rows))) for day, rows in by_date.items()}


def score(rows):
    err = [pred-obs for obs, pred in rows]
    return dict(n=len(err), mean_obs_mm=mean(o for o, _ in rows),
                mean_model_mm=mean(m for _, m in rows), bias_mm=mean(err),
                mae_mm=mean(map(abs, err)), rmse_mm=sqrt(mean(e*e for e in err)))


def comparisons(obs, model, evaluate):
    groups = defaultdict(list)
    for k in sorted(obs.keys() & model.keys()):
        period = "fit" if k < SPLIT else "evaluation"
        if not evaluate and period == "evaluation":
            continue
        obs_depth, obs_swe = obs[k]
        pred_depth, pred_swe = model[k]
        season = int(k[:4]) + int(int(k[5:7]) >= 10)
        for end in (season, "all"):
            groups[(period, "depth", end)].append((obs_depth, pred_depth))
            if obs_swe is not None:
                groups[(period, "positive_swe", end)].append((obs_swe, pred_swe))
    for (period, kind, end), rows in groups.items():
        metric = score(rows)
        if kind == "depth":
            tp = sum(o >= 25 and p >= 25 for o, p in rows)
            fp = sum(o < 25 <= p for o, p in rows)
            fn = sum(p < 25 <= o for o, p in rows)
            metric.update(hits_25mm=tp, false_alarms=fp, misses=fn,
                          accuracy=1-(fp+fn)/len(rows), csi=tp/(tp+fp+fn) if tp+fp+fn else "")
        yield dict(period=period, metric=kind, winter_end=end, **metric)


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("station", type=Path)
    parser.add_argument("noons", type=Path)
    parser.add_argument("--previous", type=Path, help="Temperature-only solver before calibration")
    parser.add_argument("--evaluate", action="store_true", help="Include July 2010 onward")
    parser.add_argument("--csv", type=Path)
    args = parser.parse_args()
    obs = dict(observations(args.station))
    report = []
    for label, path in [("previous", args.previous), ("hourly", args.noons)]:
        if path is None:
            continue
        for area in ("open", "district"):
            estimates = noons(path, area, label == "previous")
            for raw in comparisons(obs, estimates, args.evaluate):
                row = dict(model=label, area=area,
                           **{k: round(v, 6) if isinstance(v, float) else v for k, v in raw.items()})
                report.append(row)
                if row["winter_end"] == "all":
                    print(*(str(x) for x in row.values()))
    if args.csv:
        with args.csv.open("w", encoding="utf8", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(report[0]), lineterminator="\n")
            writer.writeheader()
            writer.writerows(report)


if __name__ == "__main__":
    run()
