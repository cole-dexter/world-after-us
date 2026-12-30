"""Exercise the actual app offline. Run this against an extracted binary.

Use --check EXISTING_LOG to verify a previously captured run. No window
system or simulated OS focus is required. --rehearse creates the archive
beside the script in a new directory. It will never overwrite player slots.
"""
import argparse
import json
from pathlib import Path
import re
import struct
import subprocess

YEAR = 360 * 86400
KEYS = [
    "Wait",
    "KeyW",
    "KeyF",
    "KeyE",
    "Digit7",
    "KeyI",
    "KeyZ",
    "KeyX",
    "KeyO",
    "KeyO",
    "KeyO",
    "KeyO",
    "F12",
    "KeyZ",
    "KeyI",
    "Digit1",
    "F3",
    "ArrowRight",
    "ArrowDown",
    "ArrowDown",
    "Enter",
    "F12",
    "Backspace",
    "KeyY",
    "F6",
    "F5",
    "KeyK",
    "Digit2",
    "Digit1",
    "Enter",
    "F9",
    "KeyC",
    "KeyC",
    "Home",
    "KeyG",
    "Escape",
    "KeyN",
    "Digit4",
    "Digit2",
    "KeyC",
    "KeyR",
    "Enter",
    "KeyT",
    "F11",
    "F11",
    "KeyM",
    "KeyU",
    "KeyL",
    "KeyP",
    "KeyP",
    "Equal",
    "Space",
    "Wait",
    "Space",
    "F8",
    "F8",
    "KeyH",
    "F12",
    "Wait",
    "Wait",
    "Wait",
    "ControlLeft+KeyQ"
]


def check(condition, detail):
    if not condition:
        raise ValueError(detail)


def validate(log, run):
    groups = {}
    cursor = 0
    for line in log.read_text(encoding="utf8", errors="replace").splitlines():
        if line.startswith("INPUT "):
            _, number, name = line.split()
            cursor = int(number)
            check(cursor == len(groups)+1 and KEYS[cursor-1] == name, line)
            groups[cursor] = []
        elif line.startswith("FRAME ") and cursor:
            groups[cursor].append(json.loads(line[6:]))
        elif re.search(r"panicked at|(?:^| )ERROR |Validation Error|Quit was not handled", line):
            raise ValueError(line)
    check(len(groups) == len(KEYS) and all(groups.values()), "Missing input or rendered frame")

    def state(i):
        return groups[i][-1]

    def expect(i, **attributes):
        for k, v in attributes.items():
            check(state(i)[k] == v, f"Step {i} ({KEYS[i-1]}) expected {k}={v}, got {state(i)[k]}")

    expect(1, paused=True, ready=True, quality="Low", age=0, seed=1979, menu="World")
    check(state(2)["pose"]["xyz"][2] < state(1)["pose"]["xyz"][2], "W did not move")
    check(state(3)["pose"]["fly"], "Flight did not engage")
    check(state(4)["pose"]["xyz"][1] > state(3)["pose"]["xyz"][1], "E did not climb")
    expect(5, view=7)
    expect(6, inspect=True)
    check(state(7)["pin"] is not None, "Site was not pinned")
    expect(8, report=1, pin=state(7)["pin"])
    for n, layer in enumerate(["Moisture", "Roots", "Damage", "Ground"], 9):
        expect(n, layer=layer, pin=state(7)["pin"])
    expect(14, pin=None)
    expect(15, inspect=False)
    expect(16, view=1)
    expect(17, menu="Field")
    expect(18, field_row=8)
    expect(20, field_row=10)
    expect(21, menu="World", field=10, layer="Off", climate="Exposed",
           age=1000*YEAR, can_return=True, paused=True)
    expect(23, field=9, climate="Sheltered", age=1000*YEAR)
    expect(24, age=1000*YEAR, paused=True)
    expect(25, slot=2)
    check(state(26)["message"].startswith("Saved point 2"), "Save failed")
    expect(27, menu="Year")
    expect(29, seed_input="21")
    expect(30, age=21*YEAR, seeking=False)
    expect(31, age=1000*YEAR, pose=state(26)["pose"], climate="Sheltered")
    expect(32, age=0)
    expect(33, age=1000*YEAR, pose=state(26)["pose"])
    expect(34, age=0, view=1)
    expect(35, tour=0)
    expect(36, tour=None)
    expect(37, menu="Seed")
    expect(39, seed_input="42")
    expect(42, seed=42, trial=1, climate="Exposed", age=0)
    expect(43, large_text=True)
    expect(44, fullscreen=True)
    expect(45, fullscreen=False)
    expect(46, motion=False)
    expect(47, invert_y=True)
    expect(48, sensitivity=1.25)
    expect(49, quality="Medium")
    expect(50, quality="High")
    expect(51, rate=1, paused=False)
    expect(52, paused=True)
    expect(53, paused=True, age=state(52)["age"])
    expect(54, paused=False)
    check(groups[55][0]["message"].startswith("Photograph started"), "F8 did not engage")
    check(groups[56][0]["message"] in {"Stopping the photograph", "Photograph stopped"},
          "The second F8 did not stop the worker")
    expect(57, menu="Explore")
    expect(62, menu="Explore")
    restored = json.loads((run / "point-2.json").read_text())
    check(restored["world"]["seconds"] == YEAR*1000, "Unexpected date in slot 2")
    check(restored["world"]["climate"] == "Sheltered", "Unexpected climate in slot 2")
    prefs = json.loads((run / "settings.json").read_text())
    for k in ("quality", "large_text", "slot", "motion", "invert_y", "sensitivity", "fullscreen"):
        check(prefs[k] == state(62)[k], f"Did not persist {k}")
    screens = sorted((run / "captures").glob("*.png"))
    check(len(screens) == 3, "Expected three native F12 captures")
    for shot in screens:
        with shot.open("rb") as f:
            header = f.read(24)
        check(header.startswith(b"\x89PNG\r\n\x1a\n") and struct.unpack(">II", header[16:]) == (800, 450)
              and shot.stat().st_size > 25000, f"Capture failed at {shot}")
    print(f"Passed {len(groups)} inputs, three captures, persisted settings and a year-1000 save/load")


def launch(binary, folder):
    folder.mkdir(parents=True, exist_ok=True)
    script = folder / "walk.json"
    with script.open("x") as f:
        json.dump(KEYS, f)
    log = script.with_suffix(".log")
    with log.open("xb") as f:
        subprocess.run([binary.resolve(), "--low", "--size", "800x450", "--rehearse", script],
                       stdout=f, stderr=subprocess.STDOUT, check=True, timeout=1800)
    return log


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    group = ap.add_mutually_exclusive_group(required=True)
    group.add_argument("--check", type=Path)
    group.add_argument("--binary", type=Path)
    ap.add_argument("--directory", type=Path, default=Path("rehearsal"))
    opt = ap.parse_args()
    output = opt.check or launch(opt.binary, opt.directory)
    validate(output, output.with_suffix(".run"))
