"""Audit nine matching tidal histories and report their spread without a probability model.

Run strata_runs.py --marsh RESULTS, then marsh_range.py RESULTS.
The survey asserts exact rewind equality before writing the final state.
"""
import argparse
import csv
import json
import math
from pathlib import Path
from statistics import median

from strata_runs import digest, fingerprint, tidal_design

YEAR = 360 * 86400
CELL_AREA = 16
CELLS = 4636


def require(test, context):
    if not test:
        raise ValueError(context)


def check(folder, scenario, seed, trial):
    receipt = json.loads((folder / "timing.json").read_bytes())
    for key in ("visits.csv", "end.json"):
        require(digest(folder / key) == receipt["outputs"][key], folder / key)
    return audit(folder / "end.json", folder / "visits.csv", scenario, seed, trial)


def audit(end, observations, scenario, seed, trial):
    folder = end.parent
    world = json.loads(end.read_bytes())
    require((world["version"], world["climate"], world["seed"], world["trial"],
             world["seconds"]) == (10, scenario, seed, trial, YEAR*1000), folder)
    bed = world["land"]["bed"]
    require(len(bed) == CELLS, folder)
    with observations.open(newline="") as stream:
        history = list(csv.DictReader(stream))
    require(len(history) == 23 and history[-1]["year"] == "1000", folder)
    previous = -1
    for snapshot in history:
        record = {k: float(v) for k, v in snapshot.items() if k != "climate"}
        require(all(math.isfinite(x) for x in record.values()), folder)
        require((snapshot["climate"], record["seed"], record["trial"]) ==
                (scenario, seed, trial), folder)
        require(previous < record["year"] and abs(record["error_kg"]) < 0.05 and
                record["worst_step_mm"] < 1e-4, folder)
        previous = record["year"]
        require(abs(record["tidal_in_m3"] - record["tidal_out_m3"] -
                    record["tidal_storage_m3"]) < 1e-6, folder)
        require(0 <= record["tall_m2"] + record["short_m2"] <= CELLS * CELL_AREA, folder)
    fields = ("tall", "short", "imported_mm", "exported_mm", "sediment_mm")
    names = ("tall_m2", "short_m2", "tidal_in_m3", "tidal_out_m3", "tidal_storage_m3")
    for key, name in zip(fields, names):
        value = sum(b.get("marsh", {}).get(key, 0) for b in bed)
        value *= CELL_AREA * (0.001 if key.endswith("_mm") else 1)
        # Area fractions are f32 in the model with shortest-roundtrip JSON.
        require(abs(value - record[name]) < (0.003 if name.endswith("m2") else 1e-6), (folder, name))
    record["cover_m2"] = record["tall_m2"] + record["short_m2"]
    return record


def describe(cases):
    seeds = sorted({seed for seed, _ in cases})
    for name in ("tall_m2", "short_m2", "cover_m2", "tidal_storage_m3", "saline_sites",
                 "flood_hours", "trees", "worst_step_mm", "error_kg"):
        by_trial = [[cases[seed, trial][name] for seed in seeds] for trial in (17, 0, 18)]
        print(name, "minimum / median / maximum across seeds")
        for label, values in zip(("low", "reference", "high"), by_trial):
            print(f"  {label:10s} {min(values):.8g} / {median(values):.8g} / {max(values):.8g}")
        differences = [high-low for high, low in zip(by_trial[2], by_trial[0])]
        print(f"  Paired high minus low {min(differences):.8g} to {max(differences):.8g}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("results", type=Path)
    root = parser.parse_args().results
    require(json.loads((root / "inputs.json").read_text())["source"] == fingerprint(),
            "Source differs from this survey")
    results = {(s, t): check(root / f"{c}-{s}-{t:02}", c, s, t) for c, s, t in tidal_design()}
    describe(results)


if __name__ == "__main__":
    main()
