"""Draw the Bellwater emblem from its geometric primitives. No external input."""

import math
import struct
import zlib
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[1] / "assets"


def mix(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def sample(x, y):
    if math.hypot(max(0, abs(x - 64) - 37), max(0, abs(y - 64) - 37)) > 26:
        return (0, 0, 0, 0)
    night, spruce = (14, 39, 45), (32, 73, 73)
    paper, sun, mint = (255, 236, 184), (253, 173, 99), (147, 215, 172)
    sky = mix(spruce, night, y / 128)
    if (x - 63) ** 2 + (y - 57) ** 2 < 37**2:
        sky = mix(paper, sun, (y - 20) / 74)
    if y > 69 - 4 * math.sin(x / 7) - 2 * math.sin(x / 4):
        sky = (37, 91, 82)
    if (21 < x < 43 and y > 63) or (37 < x < 67 and y > 71) or (78 < x < 106 and y > 66):
        sky = (22, 58, 61)
    if abs(x - 54) < 10 and y > 39 or abs(x - 54) < 13 and 39 < y < 43:
        sky = night
    if (x - 54) ** 2 + (y - 40) ** 2 < 11**2 and y <= 40 or abs(x - 54) < 1.4 and 18 < y < 33:
        sky = night
    if (x - 54) ** 2 + (y - 53) ** 2 < 6.4**2:
        sky = paper
        if (
            abs(x - 54) < 0.9
            and 48 < y < 53
            or abs(y - 53 - (x - 54) * 0.46) < 0.82
            and 54 <= x < 59
        ):
            sky = night
    if y >= 76:
        sky = night

    def leaf(ax, ay, bx, by, width):
        d = (bx - ax) ** 2 + (by - ay) ** 2
        u = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / d
        h = abs((x - ax) * (by - ay) - (y - ay) * (bx - ax)) / math.sqrt(d)
        return 0 < u < 1 and h < width * (4 * u * (1 - u)) ** 0.78

    if abs(x - (74 + (y - 79) * (y - 79) * 0.0044)) < 1.6 and 44 < y < 79:
        sky = mint
    if leaf(74, 68, 107, 49, 7.7) or leaf(76, 57, 68, 30, 5.7):
        sky = night
    if leaf(77, 55, 99, 27, 6.7):
        sky = spruce
    if leaf(73, 77, 103, 60, 6.1) or leaf(74, 77, 67, 57, 4.3):
        sky = mint
    for i, (a, b) in enumerate([(17, 111), (27, 82), (35, 99), (49, 78)]):
        if a < x < b and 79 + i * 7 < y < 82 + i * 7:
            sky = mix(sun, mint, i / 3)
    return (*sky, 255)


def png(n):
    def chunk(label, data):
        return (
            struct.pack(">I", len(data))
            + label
            + data
            + struct.pack(">I", zlib.crc32(label + data))
        )

    rows = bytearray()
    steps = 4 if n <= 64 else 2
    for y in range(n):
        rows.append(0)
        for x in range(n):
            samples = [
                sample((x + (i + 0.5) / steps) * 128 / n, (y + (j + 0.5) / steps) * 128 / n)
                for i in range(steps)
                for j in range(steps)
            ]
            for channel in zip(*samples):
                rows.append(round(sum(channel) / len(channel)))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    images = [(n, png(n)) for n in [16, 32, 48, 64, 128, 256]]
    offset = 6 + 16 * len(images)
    header = struct.pack("<HHH", 0, 1, len(images))
    for n, data in images:
        header += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    (ASSETS / "bellwater.ico").write_bytes(header + b"".join(data for _, data in images))
    (ASSETS / "bellwater.png").write_bytes(images[-1][1])
