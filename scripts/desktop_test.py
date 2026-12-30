"""Drive a real extracted X11 build with XTest. Run inside an isolated xvfb-run."""

import argparse
import json
import os
from pathlib import Path
from queue import Queue, Empty
import shutil
import subprocess
import tempfile
import threading
import time
import zipfile
from render_log import check_renderer

YEAR = 360 * 86400
# First bakery loss in the "century" example at seed 1979, snapshot version 6.
BAKERY_LOSS = 24330 * 86400


def xdo(*args):
    return subprocess.check_output(["xdotool", *map(str, args)], text=True).strip()


def test(archive, results, full, collapse=False, lighting=False, seasons=False, watershed=False):
    results.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp) / "save-test"
        with zipfile.ZipFile(archive) as z:
            z.extractall(temp)
        app = next(Path(temp).glob("*/world-after-us"))
        app.chmod(0o755)
        env = dict(os.environ, WORLD_AFTER_US_HOME=str(home), WGPU_BACKEND="vulkan")
        args = [app, "--low", "--size", "800x450", "--windowed", "--paused", "--trace"]
        if watershed:
            args += ["--days", "175"]
        if collapse:
            # Approach the measured transition in real time.
            args += ["--view", "6", "--seconds", str(BAKERY_LOSS - 5)]
        events = Queue()
        start = time.monotonic()
        with (
            (results / "renderer.log").open("w") as log,
            (results / "frames.jsonl").open("w") as frames,
        ):
            process = subprocess.Popen(
                args,
                cwd=app.parent,
                env=env,
                stdout=subprocess.PIPE,
                stderr=log,
                text=True,
                bufsize=1,
            )

            def reader():
                for line in process.stdout:
                    if line.startswith("FRAME "):
                        obj = json.loads(line[6:])
                        obj["wall"] = time.monotonic() - start
                        print(json.dumps(obj), file=frames, flush=True)
                        events.put(obj)
                events.put(None)

            threading.Thread(target=reader, daemon=True).start()
            current = {}

            def wait(label, predicate, timeout=180):
                nonlocal current
                deadline = time.monotonic() + timeout
                while time.monotonic() < deadline:
                    try:
                        event = events.get(timeout=max(0.1, deadline - time.monotonic()))
                    except Empty:
                        break
                    if event is None:
                        raise RuntimeError(
                            f"Unexpected exit before {label}. See {results}/renderer.log"
                        )
                    current = event
                    assert event["building"] <= 4 and event["uploads"] <= 3
                    assert sum(event["resident"]) <= event["active"] <= 20
                    if predicate(event):
                        print(
                            f"{event['wall']:7.2f}s  {label:<31}  {event['age'] / YEAR:6.2f} y  "
                            f"pending {event['pending']:2}  meshes {event['completed']:4}  "
                            f"Mesh sum {event['compile_ms']:7.1f} ms",
                            flush=True,
                        )
                        return event
                raise TimeoutError(f"{label} timed out, last frame {current}")

            def key(key, label, predicate):
                xdo("key", key)
                return wait(label, predicate)

            def still(label):
                return wait(label, lambda e: e["ready"] and not e["seeking"] and not e["pending"])

            def quit_cleanly():
                xdo("keydown", "ctrl")
                wait("hold Ctrl", lambda e: True)
                xdo("key", "q")
                assert process.wait(timeout=30) == 0
                xdo("keyup", "ctrl")
                check_renderer((results / "renderer.log").read_text(errors="replace").splitlines())
                print("PASS  Clean exit through Ctrl+Q", flush=True)

            def photo(name):
                captures = home / "captures"
                before = set(captures.glob("*.png"))
                key(
                    "F12",
                    name,
                    lambda e: any(
                        p.stat().st_size > 30_000 for p in set(captures.glob("*.png")) - before
                    ),
                )
                path = (set(captures.glob("*.png")) - before).pop()
                # Wait until the file's end marker is written by the render readback observer.
                wait("PNG written", lambda e: path.read_bytes().endswith(b"IEND\xaeB\x60\x82"))
                shutil.copy2(path, results / f"{name}.png")

            try:
                wait("native window", lambda e: True)
                window = xdo("search", "--name", "^The World After Us$").splitlines()[0]
                xdo("windowfocus", "--sync", window)
                initial = still("opening settled")
                if watershed:
                    assert initial["age"] == 175 * 86400 and initial["paused"]
                    key("F5", "save wet district", lambda e: "Saved point 1" in e["message"])
                    path = home / "point-1.json"
                    before = json.loads(path.read_text())["world"]
                    assert before["version"] == 6
                    trapped = before["cells"][2377]["cycle"]["grate_kg"]
                    assert 1.9 < trapped <= 2.0
                    assert any(c["cycle"]["basement_mm"] > 0 for c in before["cells"])
                    print(f"Grate 2377 at day 175 holds {trapped:.3f} kg", flush=True)
                    key("n", "climate panel", lambda e: e["menu"] == "Seed")
                    for scenario in ["Portland", "Warm", "HighWater", "Historical"]:
                        key("c", scenario, lambda e, s=scenario: e["scenario"] == s)
                    xdo("type", "--delay", 40, "1979")
                    wait("seed entered", lambda e: e["seed_input"] == "1979")
                    photo("observed")
                    key("Return", "start 1991", lambda e: e["climate"] == "Historical" and e["age"] == 0)
                    still("historical world ready")
                    key("i", "inspect", lambda e: e["inspect"])
                    photo("historical")
                    key("F9", "back to Bellwater", lambda e: "Restored point 1" in e["message"])
                    loaded = still("settle after restore")
                    assert loaded["age"] == initial["age"] and loaded["climate"] == "Bellwater"
                    key("F5", "resave Bellwater", lambda e: "Saved point 1" in e["message"])
                    assert json.loads(path.read_text())["world"] == before
                    quit_cleanly()
                    return
                if seasons:
                    key("h", "open menu", lambda e: e["menu"] == "Explore")
                    key("Tab", "time menu", lambda e: e["menu"] == "Time")
                    photo("seasons-panel")
                    key("Escape", "close menu", lambda e: e["menu"] == "World")
                    first = 55 * 86400 - 4 * 3600 - 24 * 60
                    visits = []
                    for i, name in enumerate(["summer", "autumn", "winter", "spring"]):
                        target = first + i * YEAR // 4
                        key("r", name, lambda e, t=target: e["age"] == t and e["paused"] and not e["seeking"])
                        scene = still(f"{name} settled")
                        assert scene["pose"] == initial["pose"]
                        visits.append(scene)
                        photo(name)
                        if name == "autumn":
                            key("F5", "save October", lambda e: "Saved point 1" in e["message"])
                    xdo("keydown", "Shift_L")
                    try:
                        wait("hold shift", lambda e: True)
                        key("r", "back to January", lambda e: e["age"] == visits[2]["age"])
                    finally:
                        xdo("keyup", "Shift_L")
                    assert still("winter rewind")["vertices"] == visits[2]["vertices"]
                    key("F9", "restore October", lambda e: "Restored point 1" in e["message"])
                    loaded = still("restored autumn")
                    for field in ("age", "pose", "vertices", "resident"):
                        assert loaded[field] == visits[1][field], field
                    quit_cleanly()
                    return
                if lighting:
                    # A cut between views invalidates temporal history. A
                    # return to Low must also remove the deferred prepass.
                    key("F2", "photo mode", lambda e: e["hide"])
                    for quality, view in [("Medium", 5), ("High", 1), ("Ultra", 1), ("Low", 6)]:
                        key("p", quality, lambda e: e["quality"] == quality)
                        key(str(view), f"view {view}", lambda e: e["view"] == view)
                        still("scene settled")
                        for _ in range(3):
                            wait("history", lambda e: not e["pending"])
                        photo(quality.lower())
                    quit_cleanly()
                    return
                if collapse:
                    assert initial["seed"] == 1979 and initial["view"] == 6
                    photo("before")
                    key("space", "resume in real time", lambda e: not e["paused"])
                    flight = wait("localized failure", lambda e: e["airborne"] > 0, timeout=45)
                    assert flight["failures"] > initial["failures"]
                    assert flight["age"] >= BAKERY_LOSS
                    photo("fall")
                    wait("fragments at rest", lambda e: e["airborne"] == 0, timeout=45)
                    key("space", "pause at rest", lambda e: e["paused"])
                    photo("after")
                    quit_cleanly()
                    return
                assert initial["seed"] == 1979 and initial["age"] == 0 and initial["paused"]
                xdo("mousemove", "--window", window, 408, 218)
                xdo("click", 1)
                wait("capture pointer", lambda e: e["captured"])
                xdo("mousemove_relative", "--", 24, -15)
                wait(
                    "mouse look",
                    lambda e: abs(e["pose"]["pitch"] - initial["pose"]["pitch"]) > 0.01,
                )
                key("Tab", "release pointer", lambda e: not e["captured"])
                xdo("keydown", "w")
                wait("walking", lambda e: e["pose"]["xyz"][2] < initial["pose"]["xyz"][2] - 0.03)
                xdo("keyup", "w")
                key("f", "start flight", lambda e: e["pose"]["fly"])
                xdo("keydown", "e")
                wait("fly upward", lambda e: e["pose"]["xyz"][1] > 1.94)
                xdo("keyup", "e")
                key("4", "high crossing", lambda e: e["view"] == 4)
                still("high LOD settled")
                if full:
                    key("5", "east breakwater", lambda e: e["view"] == 5)
                    shore = still("coast eviction settled")
                    assert shore["active"] < initial["active"]
                    assert shore["resident"][0] >= 1
                key("1", "Tideway", lambda e: e["view"] == 1 and not e["pose"]["fly"])
                if full:
                    returned = still("return LOD settled")
                    assert returned["active"] == initial["active"]
                    assert returned["resident"] == initial["resident"]
                    assert returned["vertices"] == initial["vertices"]
                key("F5", "save point 1", lambda e: "Saved point 1" in e["message"])
                point = json.loads((home / "point-1.json").read_text())
                assert point["world"]["seconds"] == 0
                key("j", "century jump", lambda e: e["target"] == 100 * YEAR)
                wait("century simulation complete", lambda e: e["age"] == 100 * YEAR)
                still("century meshes settled")
                key("F6", "second save slot", lambda e: e["slot"] == 2)
                key("F5", "save point 2", lambda e: "Saved point 2" in e["message"])
                second = json.loads((home / "point-2.json").read_text())
                assert second["world"]["seconds"] == 100 * YEAR
                assert second["world"]["cells"] != point["world"]["cells"]
                key("c", "compare origin", lambda e: e["age"] == 0)
                key("c", "compare return", lambda e: e["age"] == 100 * YEAR)
                key("bracketleft", "decade back", lambda e: e["age"] == 90 * YEAR)
                key("F9", "restore second slot", lambda e: "Restored point 2" in e["message"])
                assert current["age"] == 100 * YEAR
                key("F5", "round trip", lambda e: "Saved point 2" in e["message"])
                assert json.loads((home / "point-2.json").read_text()) == second
                key("i", "inspector", lambda e: e["inspect"])
                key("o", "moisture map", lambda e: e["layer"] == "Moisture")
                if full:
                    still("map settled")
                    photo("inspection")
                key("o", "roots map", lambda e: e["layer"] == "Roots")
                key("o", "damage map", lambda e: e["layer"] == "Damage")
                key("o", "close map", lambda e: e["layer"] == "Off")
                key("i", "close inspector", lambda e: not e["inspect"])
                key("h", "open menu", lambda e: e["menu"] == "Explore")
                if full:
                    photo("explore")
                key("Tab", "time menu", lambda e: e["menu"] == "Time")
                if full:
                    photo("time")
                    key("k", "exact anniversary", lambda e: e["menu"] == "Year")
                    xdo("type", "--delay", 35, "1001")
                    wait("out-of-range year", lambda e: e["seed_input"] == "1001")
                    key(
                        "Return",
                        "year refused",
                        lambda e: e["menu"] == "Year" and "between" in e["message"],
                    )
                    key("BackSpace", "edit year", lambda e: e["seed_input"] == "100")
                    xdo("type", "--delay", 35, "0")
                    wait("enter year 1000", lambda e: e["seed_input"] == "1000")
                    limit = 1000 * YEAR
                    key(
                        "Return",
                        "seek to year 1000",
                        lambda e: e["menu"] == "World" and e["target"] == limit,
                    )
                    wait("millennium reached", lambda e: e["age"] == limit and not e["seeking"], timeout=360)
                    end = still("millennium meshes settled")
                    assert end["paused"] and end["age"] == end["target"] == limit
                    # The changed rate proves this frame followed the playback request.
                    key("equal", "resume at limit", lambda e: e["rate"] == 1 and e["paused"])
                    assert current["age"] == current["target"] == limit
                    key("bracketleft", "rewind from limit", lambda e: e["age"] == 990 * YEAR)
                    assert current["paused"] and current["target"] == 990 * YEAR
                    key("j", "clamp century jump", lambda e: e["target"] == limit)
                    wait("back at limit", lambda e: e["age"] == limit and not e["seeking"])
                    assert current["paused"]
                    key("F6", "third save slot", lambda e: e["slot"] == 3)
                    key("F5", "save millennium", lambda e: "Saved point 3" in e["message"])
                    third = json.loads((home / "point-3.json").read_text())
                    final = third["world"]
                    assert final["seconds"] == limit and final["version"] == 6
                    assert len(final["remains"]) == len(final["cells"])
                    assert len(final["ruins"]) == len(final["buildings"])
                    assert any(r["loss_mm"] > 5 for r in final["remains"])
                    assert any(r["burial_mm"] > 100 for bays in final["ruins"] for r in bays)
                    key("k", "earlier anniversary", lambda e: e["menu"] == "Year")
                    xdo("type", "--delay", 35, "23")
                    wait("enter year", lambda e: e["seed_input"] == "23")
                    photo("anniversary")
                    key(
                        "Return",
                        "go to anniversary",
                        lambda e: e["menu"] == "World" and e["age"] == 23 * YEAR,
                    )
                    key("F9", "restore millennium", lambda e: "Restored point 3" in e["message"])
                    assert current["paused"] and current["age"] == current["target"] == limit
                    key("F6", "cycle to first slot", lambda e: e["slot"] == 1)
                    key("F6", "return to second slot", lambda e: e["slot"] == 2)
                    key("F9", "restore century", lambda e: "Restored point 2" in e["message"])
                    assert current["age"] == current["target"] == 100 * YEAR
                    key("h", "return to controls", lambda e: e["menu"] == "Explore")
                    key("Tab", "return to time", lambda e: e["menu"] == "Time")
                key("Right", "settings menu", lambda e: e["menu"] == "Options")
                key("t", "larger text", lambda e: e["large_text"])
                key("m", "motion off", lambda e: not e["motion"])
                if full:
                    photo("options")
                    key("Left", "large time panel", lambda e: e["menu"] == "Time")
                    photo("large-time")
                    key("Left", "large movement panel", lambda e: e["menu"] == "Explore")
                    photo("large-explore")
                key("Escape", "close menu", lambda e: e["menu"] == "World")
                key("b", "mute", lambda e: not e["sound"])
                key("b", "restore sound", lambda e: e["sound"])
                key("n", "choose seed", lambda e: e["menu"] == "Seed")
                xdo("type", "--delay", 40, "847")
                wait("numeric entry", lambda e: e["seed_input"] == "847")
                key("c", "coastal climate", lambda e: e["scenario"] == "Portland")
                if full:
                    photo("seed")
                key("Return", "new seed", lambda e: e["seed"] == 847 and e["age"] == 0 and e["climate"] == "Portland")
                key("F9", "restore seed", lambda e: e["climate"] == "Bellwater" and e["seed"] == 1979 and e["age"] == 100 * YEAR)
                key("g", "guided first stop", lambda e: e["tour"] == 0)
                key(
                    "Return",
                    "guided second stop",
                    lambda e: e["tour"] == 1 and e["age"] == 12 * YEAR,
                )
                if full:
                    still("guided stop settled")
                    photo("walk")
                key("BackSpace", "guide back", lambda e: e["tour"] == 0 and e["age"] == 0)
                key("Escape", "end guide", lambda e: e["tour"] is None)
                key("equal", "minute speed", lambda e: e["rate"] == 1 and not e["paused"])
                for i in range(2, 7):
                    key("equal", f"rate {i}", lambda e: e["rate"] == i)
                wait("decade playback", lambda e: e["age"] >= 10 * YEAR)
                key("space", "pause", lambda e: e["paused"])
                still("playback settled")
                key("Home", "reset", lambda e: e["age"] == 0)
                if full:
                    xdo("mousemove", "--window", window, 664, 414)
                    xdo("mousedown", 1)
                    wait("click dial", lambda e: e["rate"] == 2 and not e["paused"])
                    xdo("mousemove", "--window", window, 690, 414)
                    wait("drag dial", lambda e: e["rate"] == 3 and not e["paused"])
                    xdo("mousemove", "--window", window, 588, 414)
                    wait("drag to pause", lambda e: e["paused"])
                    xdo("mouseup", 1)
                    key("Home", "return to opening", lambda e: e["age"] == 0)
                key("F2", "photo mode", lambda e: e["hide"])
                still("camera settled")
                photo("street")
                key("F2", "restore display", lambda e: not e["hide"])
                if full:
                    key("F11", "fullscreen", lambda e: e["fullscreen"])
                    key("F11", "windowed", lambda e: not e["fullscreen"])
                    key("p", "balanced preset", lambda e: e["quality"] == "Medium")
                    still("balanced settled")
                    key("p", "high preset", lambda e: e["quality"] == "High")
                    still("high settled")
                    key("p", "ultra preset", lambda e: e["quality"] == "Ultra")
                    still("ultra settled")
                    key("p", "low preset", lambda e: e["quality"] == "Low")
                    still("low settled")
                saved = json.loads((home / "settings.json").read_text())
                assert saved["slot"] == 2 and not saved["motion"] and saved["large_text"]
                quit_cleanly()
            finally:
                if process.poll() is None:
                    process.terminate()
                    process.wait(timeout=15)
                xdo("keyup", "ctrl", "w", "e")
                xdo("mouseup", 1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("results", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--full", action="store_true")
    mode.add_argument("--watershed", action="store_true", help="Check coupled water, historical weather and save recovery")
    mode.add_argument("--seasons", action="store_true", help="Compare four noons, rewind and restore October")
    mode.add_argument("--lighting", action="store_true", help="Render all presets through live camera cuts")
    mode.add_argument("--collapse", action="store_true", help="Watch one simulated floor failure")
    args = parser.parse_args()
    test(args.archive.resolve(), args.results.resolve(), args.full, args.collapse, args.lighting, args.seasons, args.watershed)
