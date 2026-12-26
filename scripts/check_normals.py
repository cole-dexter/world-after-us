"""Compare embedded climate inputs with a local copy of the NOAA table."""
import argparse
import csv
from decimal import Decimal
from pathlib import Path
import re

TABLE = Path(__file__).resolve().parents[1] / "district/src/climate/normals.rs"
FIELDS = [
    "MLY-TAVG-NORMAL", "MLY-PRCP-NORMAL", "MLY-PRCP-AVGNDS-GE001HI",
    "MLY-PRCP-AVGNDS-GE100HI", "MLY-TMIN-AVGNDS-LSTH032",
]


def check(path):
    with path.open(encoding="utf-8", newline="") as data:
        rows = list(csv.DictReader(data))
    if len(rows) != 12 or any(
        r["STATION"] != "USW00014764" or int(r["month"]) != i
        for i, r in enumerate(rows, start=1)
    ):
        raise ValueError("Expected all twelve months from USW00014764")
    table = TABLE.read_text(encoding="utf-8").split("pub const PORTLAND:", 1)[1]
    entries = re.findall(r"\[([0-9.,\s]+)\]", table.partition("=")[2].partition("];")[0])
    for row, entry in zip(rows, entries, strict=True):
        values = [Decimal(n) for n in entry.split(",") if n.strip()]
        if values != [Decimal(row[name]) for name in FIELDS]:
            raise ValueError(f"Normals differ in month {row['month']}")
    print("USW00014764 verified all 60 monthly values")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("data", type=Path)
    check(cli.parse_args().data)
