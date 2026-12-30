"""Convert historical and phenology observations into the embedded 360-day records."""
import argparse
import calendar
import csv
from datetime import date, timedelta
from pathlib import Path
import struct

OUT = Path(__file__).resolve().parents[1] / "district/data"
GROUPS = ("QURU", "ACRU", "BEAL")


def read(folder, name):
    with (folder / name).open(encoding="utf-8", newline="") as f:
        yield from csv.DictReader(f)


def weather(folder, station):
    # Units are tenths of degrees Celsius, mm and m/s. Preserve original
    # precision. Skip questionable wind. The temperature records from
    # Fisher retain estimates supplied by the archive.
    days = {}
    if station:
        for r in read(folder, "USW00014764.csv"):
            d = date.fromisoformat(r["DATE"])
            if 1991 <= d.year <= 2020:
                for k in ("TMIN", "TMAX", "PRCP", "AWND"):
                    if r[k] and r[k + "_ATTRIBUTES"].split(",")[1]:
                        raise ValueError(f"NOAA quality flag for {k} on {d}")
                days[d] = (int(r["TMIN"]), int(r["TMAX"]), int(r["PRCP"]),
                           int(r["AWND"]) if r["AWND"] else None)
    else:
        for r in read(folder, "hf001-06-daily-m.csv"):
            d = date.fromisoformat(r["date"])
            if 2002 <= d.year <= 2023:
                wind = None if r["f.wspd"] in {"M", "Q"} else round(float(r["wspd"]) * 10)
                days[d] = (round(float(r["airtmin"]) * 10), round(float(r["airtmax"]) * 10), 0, wind)
    # Keep daily continuity across missing or flagged wind measurements.
    for d in sorted(days):
        low, high, rain, wind = days[d]
        if wind is None:
            days[d] = low, high, rain, days[d - timedelta(days=1)][3]
    first, last = (1991, 2020) if station else (2002, 2023)
    rain_sum, out = 0, bytearray()
    for y in range(first, last + 1):
        for m in range(1, 13):
            n = calendar.monthrange(y, m)[1]
            source = [days[date(y, m, 1) + timedelta(days=i)] for i in range(n)]
            # Map the centre of each measured day to one target day. This
            # keeps storms discrete and the monthly water total exact.
            amounts = [0] * 30
            for j, (_, _, rain, _) in enumerate(source):
                amounts[(2 * j + 1) * 30 // (2 * n)] += rain
            for j, rain in enumerate(amounts):
                low, high, _, wind = source[(2 * j + 1) * n // 60]
                if not (-600 <= low <= high <= 600 and 0 <= wind < 800):
                    raise ValueError(f"bad record {y} {m} {j}")
                out.extend(struct.pack("<hhHH", low, high, rain, wind))
                rain_sum += rain
    assert rain_sum == sum(v[2] for v in days.values())
    print(f"{len(days)} source days, {len(out)//8} model days, {rain_sum/10} mm")
    return out


def trees(folder):
    result = {}
    for name, a, b in [("hf003-06-spring-mean-spp.csv", "bb.doy", "l75.doy"),
                       ("hf003-08-fall-mean-spp.csv", "lc.doy", "lf.doy")]:
        for row in read(folder, name):
            y = int(row["year"])
            sp = row["species"]
            if sp in GROUPS and 2002 <= y <= 2023:
                result.setdefault((y, sp), []).extend((int(row[a]), int(row[b])))
    text = "year,code,budbreak,development,colour,fall\n"
    for y in range(2002, 2024):
        for sp in GROUPS:
            obs = result[y, sp]
            assert len(obs) == 4 and 0 < min(obs) <= max(obs) <= 366
            text += f"{y},{sp}," + ",".join(map(str, obs)) + "\n"
    return text.encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--write", action="store_true", help="Refresh the committed observations")
    args = parser.parse_args()
    for name, data in [("portland.bin", weather(args.folder, True)),
                       ("fisher.bin", weather(args.folder, False)),
                       ("phenology.csv", trees(args.folder))]:
        output = OUT / name
        if args.write:
            output.write_bytes(data)
        elif output.read_bytes() != data:
            raise ValueError(f"Source or processing changed for {name}")
        print(f"{name} verified ({len(data)} bytes)")


if __name__ == "__main__":
    main()
