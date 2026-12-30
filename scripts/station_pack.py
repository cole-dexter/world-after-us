"""Map Portland station observations to the 360-day model. No online dependencies."""
from __future__ import annotations

import argparse
import calendar
from collections import Counter
import csv
import datetime as dt
import math
from pathlib import Path
import re
import struct

from station_inputs import DATA, YEARS, acquire

MISSING = 65535
HOUR = struct.Struct("<hHHBBHHHH")
EPOCH = dt.date(YEARS.start, 1, 1)
DAYS = (dt.date(YEARS.stop, 1, 1) - EPOCH).days
TIDE = struct.Struct("<h")
TIDE_MISSING = -32768


def source_days(year, month):
    return [dt.date(year, month, d + 1) for d in range(calendar.monthrange(year, month)[1])]


def value(raw, lo, hi, missing=MISSING, scale=1.0, offset=0.0):
    if not raw or raw.endswith(("s", "S", "V", "*")):
        return missing
    try:
        x = (float(raw) + offset) * scale
    except ValueError:
        return missing
    return round(x) if math.isfinite(x) and lo <= x <= hi else missing


def air_obs(folder, y):
    obs = {}
    with (folder / f"air-{y}.csv").open(encoding="utf8", newline="") as file:
        for row in csv.DictReader(file):
            kind = row["REPORT_TYPE"].strip()
            if kind not in {"SAO", "SY-SA", "FM-15", "SY-MT", "SY-ME"}:
                continue
            date = dt.datetime.fromisoformat(row["DATE"])
            hour = (date + dt.timedelta(minutes=30)).replace(minute=0, second=0)
            if abs((date - hour).total_seconds()) > 1200:
                continue
            # Assign an interval ending near 12:00 to [11,12). Avoid summing
            # multiple reports from the same hour and special storm reports.
            score = (int(kind in {"SAO", "FM-15", "SY-SA"}), -abs((date-hour).total_seconds()))
            if hour in obs and score <= obs[hour][0]:
                continue
            val = lambda name: row["Hourly" + name].strip()  # noqa: E731
            temperature = value(val("DryBulbTemperature"), -700, 600, 32767, 50/9, -32)
            rain = val("Precipitation")
            wet = 0 if rain == "T" else value(rain, 0, 16000, scale=2540.)
            cloud = re.findall(r"(?:CLR|SKC|FEW|SCT|BKN|OVC|VV):([0-8][0-8])", val("SkyConditions"))
            cover = max((int(x) for x in cloud if int(x) <= 8), default=255)
            rh = value(val("RelativeHumidity"), 0, 100, 255)
            wind = value(val("WindSpeed"), 0, 750, scale=4.4704)
            direction = value(val("WindDirection"), 0, 360)
            gust = value(val("WindGustSpeed"), 0, 900, scale=4.4704)
            vis = value(val("Visibility"), 0, 20000, scale=160.9344)
            pressure = value(val("StationPressure"), 830, 1100, scale=33.86389)
            obs[hour] = (score, (temperature, wind, rh, cover, direction, vis, pressure, gust), wet)
    return obs


def split_depth(centimm, mass):
    # Rounded prefix sums carry every hundredth of a mm across the clock.
    total = sum(mass)
    emitted = 0
    part = 0
    for weight in mass:
        part += weight
        next_total = round(centimm * part / total) if total else 0
        yield next_total - emitted
        emitted = next_total
    if total and centimm != emitted:
        raise ValueError("rain does not balance")


def weather(folder, daily):
    stats = Counter()
    out = bytearray()
    # One source year at a time. Retain both sides of New Year.
    following = air_obs(folder, YEARS.start)
    empty = (None, (32767, MISSING, 255, 255, MISSING, MISSING, MISSING, MISSING), MISSING)
    for year in YEARS:
        obs = following
        following = air_obs(folder, year+1) if year+1 in YEARS else {}
        boundary = dt.datetime(year+1, 1, 1)
        if boundary not in obs and boundary in following:
            obs[boundary] = following[boundary]
        for month in range(1, 13):
            days = source_days(year, month)
            depth = [[0] * 24 for _ in range(30)]
            count = [[0] * 24 for _ in range(30)]
            for j, day in enumerate(days):
                bucket = (2*j+1) * 30 // (2*len(days))
                for hour in range(24):
                    end = dt.datetime.combine(day, dt.time()) + dt.timedelta(hours=hour+1)
                    r = obs.get(end, empty)[2]
                    if r != MISSING:
                        depth[bucket][hour] += r
                        count[bucket][hour] += 1
            for j in range(30):
                day = days[(2*j+1) * len(days) // 60]
                start = dt.datetime.combine(day, dt.time())
                i = len(out) // (24 * HOUR.size)
                total = struct.unpack_from("<H", daily, i*8 + 4)[0]*10
                stats["daily_0.01mm"] += total
                # Hourly depths set timing. GHCN-D supplies the total.
                # An unmatched wet day uses the normal deterministic storm
                # profile in the game. A dry day can have a missing report.
                if total and not sum(depth[j]):
                    stats["unresolved_wet_days"] += 1
                    stats["fallback_0.01mm"] += total
                for h, rain in enumerate(split_depth(total, depth[j])):
                    sample = obs.get(start + dt.timedelta(hours=h), empty)[1]
                    t, wind, rh, cloud, direction, vis, pressure, gust = sample
                    if rain >= 16384:
                        raise ValueError(f"hourly rain exceeds encoding {day}")
                    stats["timed_0.01mm"] += rain
                    stats["hours"] += 1
                    stats["t"] += t != 32767
                    stats["wind"] += wind != MISSING
                    stats["humidity"] += rh != 255
                    stats["bearing"] += direction != MISSING
                    stats["cloud"] += cloud != 255
                    stats["visibility"] += vis != MISSING
                    stats["gust"] += gust != MISSING
                    stats["pressure"] += pressure != MISSING
                    stats["missing_rain"] += not count[j][h]
                    rain |= 0x8000 if total and not sum(depth[j]) else 0
                    rain |= 0x4000 if not count[j][h] else 0
                    out.extend(HOUR.pack(t, rain, wind, rh, cloud, direction, vis, pressure, gust))
    if stats["timed_0.01mm"] + stats["fallback_0.01mm"] != stats["daily_0.01mm"]:
        raise ValueError("rain drift")
    if stats["hours"] != 30 * 360 * 24 or stats["t"] < .92 * stats["hours"]:
        raise ValueError(f"missing station data {stats}")
    return bytes(out), stats


def gauge(folder, name, start, days, minutes=60):
    size = days * (1440 // minutes)
    v = [TIDE_MISSING] * size
    stats = Counter()
    with (folder / name).open(encoding="utf8", newline="") as f:
        records = csv.reader(f, skipinitialspace=True)
        header = next(records)
        if header[:2] != ["Date Time", "Water Level"]:
            raise ValueError(header)
        for fields in records:
            if not fields:
                continue
            when = dt.datetime.fromisoformat(fields[0])
            delta = int((when - start).total_seconds()) // 60
            if delta % minutes or not 0 <= delta < size * minutes:
                raise ValueError(fields)
            if minutes == 6 and fields[-1].strip() != "v":
                continue
            mm = value(fields[1].strip(), -5000, 5000, TIDE_MISSING, 1000.)
            if mm == TIDE_MISSING or fields[3].strip() != "0":
                continue
            if any(s.strip() not in ("", "0") for s in fields[4:(-1 if minutes == 6 else None)]):
                continue
            v[delta // minutes] = mm
    stats["ok"] = size - v.count(TIDE_MISSING)
    stats["missing"] = v.count(TIDE_MISSING)
    return b"".join(TIDE.pack(x) for x in v), stats


def pack(folder):
    if acquire(folder, False) != (DATA / "station-inputs.sha256").read_bytes():
        raise ValueError("NOAA archive has changed")
    files = {}
    hours = bytearray()
    all_tide = Counter()
    for y in YEARS:
        water, stats = gauge(folder, f"water-{y}.csv", dt.datetime(y, 1, 1),
                             365+int(calendar.isleap(y)))
        hours.extend(water)
        all_tide.update(stats)
    if all_tide["ok"] < .90 * DAYS*24:
        raise ValueError(all_tide)
    files["portland-tides.bin"] = bytes(hours)
    print("Hourly tide", all_tide)
    for y, m in [(2007, 4), (2018, 1), (2018, 3)]:
        key = f"fine-{y}{m:02d}"
        data, stats = gauge(folder, key + ".csv", dt.datetime(y, m, 1),
                            calendar.monthrange(y, m)[1], 6)
        print(key, stats)
        if stats["ok"] < 1:
            raise ValueError(f"No verified six-minute records for {key}")
        files[key + ".bin"] = data
    files["portland-hours.bin"], stats = weather(folder, (DATA / "portland.bin").read_bytes())
    print("Hourly station", dict(stats))
    return files


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("folder", type=Path)
    ap.add_argument("--write", action="store_true")
    config = ap.parse_args()
    for name, content in pack(config.folder).items():
        path = DATA / name
        if config.write:
            path.write_bytes(content)
        if path.read_bytes() != content:
            raise ValueError(f"Mismatch {name}")
        print(name, len(content), "bytes verified")
