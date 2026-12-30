"""Audit the Strata runs and export the small public tables, entirely offline.

    python3 scripts/field_tables.py RESULTS TABLES [--readings READINGS]

Use the RESULTS produced by strata_runs.py. Each file in READINGS, if given,
comes from one invocation of the desktop executable with --field and --readings.
No source constants or solver records are modified by this program.
"""
import argparse
from collections import Counter, defaultdict
import csv
import json
import math
from pathlib import Path
import statistics as st

from strata_runs import COASTS, SEEDS, design, digest, fingerprint

DAY = 86400
YEAR = DAY * 360
AREA_HA = 61 * 76 * 16 / 10000
EXPERIMENTS = (
    ("Member weathering", 22), ("Steel penetration", 35),
    ("Consolidation", 30), ("Mineral wash", 50),
    ("Pipe degradation", 40), ("Tree increment", 24),
    ("Wood respiration", 38), ("Seepage rate", 40),
)


def require(condition, name):
    if not condition:
        raise ValueError(name)


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def tab(path):
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def write(dest, rows):
    with dest.open("w", newline="", encoding="utf-8") as f:
        out = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        out.writeheader()
        out.writerows(rows)


def group_failures(case, state):
    """The support check is counted once even when it brings down several floors."""
    grouped = defaultdict(list)
    ids = set()
    for item in state["failures"]:
        lot, bay, floor = (item[k] for k in ("lot", "bay", "level"))
        key = lot, bay, floor
        require(key not in ids, ("same floor counted twice", key))
        ids.add(key)
        fact = item["fracture"]
        require(fact["capacity"] < fact["demand"], ("missing failure", key))
        grouped[item["time"], lot, bay].append(item)
    out = []
    for (t, lot, bay), floors in sorted(grouped.items()):
        cut = floors[0]["fracture"]
        origin = cut["origin"]
        for item in floors:
            for name in ["member", "origin", "audit", "demand", "capacity", "settlement_m"]:
                require(cut[name] == item["fracture"][name], ("inconsistent cause", lot, bay, t))
        require(sorted(f["level"] for f in floors) == list(range(origin, origin + len(floors))),
                ("non-contiguous loss", lot, bay, t))
        contacts = [x for f in floors for x in f["fracture"]["impacts"]]
        audit = cut["audit"]
        out.append(dict(case=case, day=t // DAY, lot=lot, bay=bay, from_level=origin,
                        through_level=origin + len(floors) - 1, count=len(floors),
                        member=cut["member"], driver=audit["driver"], load=cut["demand"],
                        capacity=cut["capacity"], deduction=audit["deducted"],
                        unshared=audit["unshared"], settlement_mm=round(cut["settlement_m"]*1000, 5),
                        fragments=len(contacts), wall_deflections=sum(x["deflection"] > 0 for x in contacts),
                        ground_contacts=sum(a > 0 for x in contacts for a, _ in x["hits"]),
                        trapped=sum(x["trapped"] for x in contacts)))
    return out


def audit(folder, spec):
    climate, seed, trial = spec
    case = folder.name
    hashes = read(folder / "timing.json")["outputs"]
    for f in ("visits.csv", "forest.csv", "end.json"):
        require(digest(folder / f) == hashes[f], (case, f, "hash mismatch"))
    world = read(folder / "end.json")
    require(tuple(world[key] for key in ("climate", "seed", "trial")) == spec, case)
    require(world["seconds"] == 1000 * YEAR and world["version"] == 10, case)
    visits = tab(folder / "visits.csv")
    forest = tab(folder / "forest.csv")
    require(len(visits) == 23 and len(forest) == 505, case)
    start = int(visits[0]["floors"])
    counts = Counter()
    for tree in forest:
        age = int(tree["year"])
        require(age % 10 == 0 and 0 <= age <= 1000, case)
        counts[age, tree["species"]] += 1
    require(len(counts) == 505, ("missing census", case))
    last = -1
    for v in visits:
        y = int(v["year"])
        require(y > last, ("visit order", case))
        last = y
        require((v["climate"], int(v["seed"]), int(v["trial"])) == spec, case)
        require(all(math.isfinite(float(n)) for name, n in v.items() if name != "climate"), case)
        require(abs(float(v["error_kg"])) < .05 and float(v["worst_step_mm"]) < .0001, case)
        require(int(v["floors"]) + int(v["lost"]) == start, ("floor balance", case))
        require(0 <= float(v["road_breakup"]) <= 1 and 0 <= float(v["glass"]) <= 1, case)
        if y % 10 == 0:
            rows = [r for r in forest if int(r["year"]) == y]
            for field, ref, norm in (("living", "trees", 1), ("large", "stems_ha_127mm", AREA_HA),
                                     ("area_m2", "basal_m2_ha_127mm", AREA_HA),
                                     ("biomass_kg", "live_Mg_ha", AREA_HA*1000)):
                observed = sum(float(r[field]) for r in rows) / norm
                require(abs(observed - float(v[ref])) < .00001, (case, y, ref, "census mismatch"))
    losses = sorted(f["time"] / YEAR for f in world["failures"])
    require(last == 1000 and len(losses) == int(visits[-1]["lost"]), ("last visit", case))
    cuts = group_failures(case, world)
    require(sum(r["count"] for r in cuts) == len(losses), case)
    require(sum(1 for c in world["cells"] if c["tree"] > 0) == int(visits[-1]["trees"]), case)
    for v in visits:
        require(sum(day <= int(v["year"]) for day in losses) == int(v["lost"]), ("chronology", case))
    end = visits[-1]
    mature = [b["stand"]["dbh_cm"] for b, c in zip(world["land"]["bed"], world["cells"], strict=True)
              if c["tree"] > 0 and b["stand"]["dbh_cm"] >= 12.7]
    require(abs(len(mature)/AREA_HA - float(end["stems_ha_127mm"])) < .00001, case)
    mid = (start - 1)//2
    metrics = dict(case=case, climate=climate, seed=seed, trial=trial,
                   initial=start, checks=len(cuts), deflections=sum(r["wall_deflections"] for r in cuts),
                   first_year=round(losses[0], 6), half_year=round(losses[mid], 6) if mid < len(losses) else "",
                   last_year=round(losses[-1], 6) if len(losses) == start else "",
                   floors100=next(int(v["floors"]) for v in visits if v["year"] == "100"),
                   median_large_dbh_cm=round(st.median(mature), 5) if mature else "",
                   **{k: end[k] for k in end if k not in ("climate", "year", "seed", "trial")},
                   max_abs_mass_error_kg=max(abs(float(v["error_kg"])) for v in visits),
                   point_sha256=hashes["end.json"])
    return visits, forest, cuts, metrics


def experiment(metrics):
    base = {(r["seed"], r["trial"]): r for r in metrics if r["climate"] == "Bellwater"}
    rows = []
    for i, (name, span) in enumerate(EXPERIMENTS):
        for seed in SEEDS[:2]:
            entry = dict(factor=name, seed=seed, change_percent=span)
            a, b, c = [base[seed, n] for n in (2*i+1, 0, 2*i+2)]
            for key in ("half_year", "floors100", "last_year", "steel_mm", "basal_m2_ha_127mm",
                        "wood_Mg_ha", "trees", "exported_kg", "out_mm"):
                for label, run in (("low", a), ("reference", b), ("high", c)):
                    entry[key+"_"+label] = run[key]
            rows.append(entry)
    return rows


def visits_at(paths):
    for i in range(1, 17):
        point = read(paths / f"{i:02}.json")
        require(point["model"] == 10 and point["seed"] == "1979" and point["trial"] == 0, i)
        sites, bays, fleet = (point[k] for k in ("sites", "bays", "vehicles"))
        require(len(sites) == 4636 and len(bays) == 264 and len(fleet) == 39, ("geometry", i))
        r = dict(visit=i, climate=point["climate"], seconds=point["seconds"], committed_s=point["committed_seconds"],
                 year=round(point["seconds"]/YEAR, 7), temp_c=round(point["air"]["temp_c"], 4),
                 rain_mm_h=round(point["air"]["rain_mm_h"], 5),
                 solid_fraction=round(point["air"]["solid_fraction"], 5), hour=round(point["air"]["hour"], 5),
                 stage_m=round(point["harbour"]["stage_m"], 6), source=point["harbour"]["tide_source"],
                 connected=sum(s["flooded"] for s in sites),
                 max_depth_m=max(s["depth_m"] for s in sites),
                 pond_sites=sum(s["pond_mm"] > .06 for s in sites),
                 snow_sites=sum(s["snow_water_mm"] >= .1 for s in sites),
                 floors=sum(s["floors"] for s in bays), trees=sum(bool(s["species"]) for s in sites))
        for key in ["pond_mm", "snow_water_mm", "snow_depth_mm", "branch_snow_mm", "basement_mm", "groundwater_mm"]:
            r[key] = round(st.mean(s[key] for s in sites), 7)
        for category in ("Car", "Tram"):
            items = [v for v in fleet if v["kind"] == category]
            for attr in ("standing", "shell", "blocks_walker"):
                r[category.lower()+"_"+attr] = sum(v[attr] for v in items)
        yield r


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("tables", type=Path)
    parser.add_argument("--readings", type=Path)
    parser.add_argument("--points", type=Path, help="Validate the packaged millennium stops against these runs")
    args = parser.parse_args()
    receipt = read(args.runs / "inputs.json")
    require(receipt["source"] == fingerprint(), "Solver sources differ from run manifest")
    require(receipt["binary"] in [digest(p) for p in [args.runs / "survey", args.runs / "survey.exe"]
                                   if p.exists()], "Survey executable differs from manifest")
    rows, stands, fractures, metrics = [], [], [], []
    for spec in design():
        name, seed, idx = spec
        folder = args.runs / f"{name}-{seed}-{idx:02}"
        visits, trees, cuts, record = audit(folder, spec)
        rows.extend(visits)
        metrics.append(record)
        if seed == SEEDS[0] and name in COASTS and idx == 0:
            if args.points:
                for num in {"Bellwater": (8, 9), "Sheltered": (10,), "Exposed": (11,)}[name]:
                    saved = read(args.points / f"{num:02}.json")
                    require(saved["world"] == read(folder / "end.json"), ("packaged result differs", num))
            stands.extend(trees)
            fractures.extend(cuts)
    dest = args.tables
    dest.mkdir(parents=True, exist_ok=True)
    write(dest / "chronology.csv", rows)
    write(dest / "forests.csv", stands)
    write(dest / "fractures.csv", fractures)
    write(dest / "outcomes.csv", metrics)
    write(dest / "pairs.csv", experiment(metrics))
    if args.readings:
        readings = list(visits_at(args.readings))
        for obs in readings:
            if obs["year"] == 1000:
                final = metrics[COASTS.index(obs["climate"])]
                require(int(final["trees"]) == obs["trees"] and int(final["floors"]) == obs["floors"],
                        ("readings differ from endpoint", obs["visit"]))
        write(dest / "readings.csv", readings)
    print(f"Audited {len(metrics)} millennia, {len(rows)} visits and {len(fractures)} reference failures")


if __name__ == "__main__":
    main()
