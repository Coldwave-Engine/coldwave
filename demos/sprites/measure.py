#!/usr/bin/env python3
"""Sprite throughput on the reference scene (README.md): what a sprite costs, and how many
are drawn at a steady 60 pictures a second.

    python3 demos/sprites/measure.py --frost target/release/frost [--variants one,pages,...]
        [--counts 5000,20000,50000,100000] [--search] [--web] [--out FILE.json]

COUNTS. For each variant at each count, instructions retired (`/usr/bin/time -l`) by
difference, so that what a process pays to start and load cancels: `frost bench` of 330
steps less one of 90 (30 to warm up in both), over the 240 between. Without `--draw` that
is the step (the script and the world); with `--draw` the step and the drawing (the batch
built, packed, uploaded and handed to the card, the driver's own work in the process
included), so the drawing is the second less the first. They hold at any load. Beside them
`frost bench --draw`'s own medians, in milliseconds: the step, the batch built
(`render.build`), the rest of the processor's side of the frame (`gpu.submit`), and the
card's own time (`gpu`); and its counters: quads, draw calls, instance bytes put on the card.

SEARCH (`--search`). The most sprites drawn at a steady 60: natively, the largest count whose
99th percentile of `frame.overlapped` (the larger of the processor's part and the card's, as
a window overlaps them, drawn off-screen at the game's 960 by 540) is within 16.667 ms; in a
page (`--web`), by each player in headless Chrome at a canvas of 960 by 540, the largest
whose median time from one shown frame to the next is within 17.0 ms and 99th percentile
within 25 ms (no more than one frame in a hundred misses a refresh). Doubled from 1,000
until one fails, then halved between to 2 percent. Frame times hold only on a quiet machine:
each is printed with the 1-minute load as it began, and marked NOT QUIET above 4.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
QUIET = 4.0
# name: (project, tuning values beside the count)
VARIANTS = {
    "one": ("game.toml", {}),
    "pages": ("game.toml", {"pages": 4}),
    "see": ("game.toml", {"see": 1}),
    "layers": ("game.toml", {"layers": 4, "ysort": 1}),
    "scalar": ("scalar.toml", {}),
    "still": ("game.toml", {"still": 1}),
    "tween": ("game.toml", {"tween": 1}),
    # With --dotnet: motion.cs under .NET; with --fusion: as Fusion's machine code.
    "dotnet": ("csharp.toml", {}),
    "fusion": ("csharp.toml", {}),
}
SHORT, LONG = 90, 330

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("--frost", type=Path, default=ROOT / "target/release/frost")
p.add_argument("--variants", default=",".join(VARIANTS))
p.add_argument("--counts", default="5000,20000,50000,100000")
p.add_argument("--search", action="store_true", help="find the most sprites at a steady 60")
p.add_argument("--web", action="store_true", help="with --search: in both web players too")
p.add_argument("--native", action="store_true", help="with --web: search natively too")
p.add_argument("--dotnet", type=Path, help="a frost built with --features dotnet: the dotnet and fusion variants")
p.add_argument("--fusion", type=Path, help="the project file of csharp.toml exported for the desktop with its files "
               "loose and FROST_FUSION_NATIVE=1: the fusion variant plays it")
p.add_argument("--out", type=Path)
a = p.parse_args()
frost = a.frost.resolve()


def load():
    return round(os.getloadavg()[0], 2)


def sets(variant, count):
    project, values = VARIANTS[variant]
    out = []
    for name, value in {"count": count, **values}.items():
        out += ["--set", f"tuning.{name}={value}"]
    if variant == "fusion":
        return a.fusion.resolve(), out
    return HERE / project, out


def program(variant):
    """The frost that plays VARIANT."""
    return a.dotnet.resolve() if variant in ("dotnet", "fusion") else frost


class Refused(Exception):
    pass


def counted(argv):
    done = subprocess.run(["/usr/bin/time", "-l", *map(str, argv)], capture_output=True, text=True, cwd=ROOT)
    if done.returncode != 0:
        said = done.stderr.split("\n")
        refused = next((line for line in said if "E0305" in line), None)
        if refused:
            raise Refused("the script's step budget (E0305)")
        sys.exit(f"failed: {' '.join(map(str, argv))}\n{done.stderr[-2000:]}")
    found = re.search(r"(\d+)\s+instructions retired", done.stderr)
    return int(found.group(1)), done.stdout


def bench(variant, count, steps, draw):
    project, values = sets(variant, count)
    argv = [program(variant), "bench", "--json", "--warm", 30, "--steps", steps, *values, project]
    if draw:
        argv.insert(2, "--draw")
    instructions, said = counted(argv)
    game = json.loads(said[said.index("{"):])["games"][0]
    spans = {s["name"]: s for s in game["spans_ms"]}
    counters = {s["name"]: s["median"] for s in game.get("counters", [])}
    return instructions, spans, counters


def costs(variant, count):
    began = load()
    step = (bench(variant, count, LONG, False)[0] - bench(variant, count, SHORT, False)[0]) / (LONG - SHORT)
    framed, spans, counters = bench(variant, count, LONG, True)
    frame = (framed - bench(variant, count, SHORT, True)[0]) / (LONG - SHORT)
    median = lambda name: spans[name]["median"] if name in spans else 0.0
    return {
        "variant": variant, "count": count, "load": [began, load()],
        "instructions": {"step": step, "draw": frame - step, "frame": frame},
        "per_sprite": {"step": step / count, "draw": (frame - step) / count},
        "ms": {k: median(k) for k in ("step", "render.build", "gpu.submit", "draw", "gpu", "frame", "frame.overlapped")},
        "p99_ms": {k: spans[k]["p99"] for k in ("frame", "frame.overlapped") if k in spans},
        "counters": {k: counters.get(k) for k in ("quads", "draw_calls", "instance_bytes", "buffer_bytes")},
    }


def native_holds(variant, count):
    project, values = sets(variant, count)
    began = load()
    try:
        _, said = counted([program(variant), "bench", "--draw", "--json", "--warm", 30, "--steps", 210, *values, project])
    except Refused as why:
        return False, {"refused": str(why), "load": began}
    spans = {s["name"]: s for s in json.loads(said[said.index("{"):])["games"][0]["spans_ms"]}
    p99 = spans["frame.overlapped"]["p99"]
    return p99 <= 1000 / 60, {"p99_ms": p99, "load": began}


CHROME = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
PAGE = HERE / "page.mjs"


def web_holds(variant, count, backend):
    """The page at COUNT by BACKEND: exported into a temporary folder with the count written
    into a copy of the project, played in headless Chrome by page.mjs."""
    project, _ = VARIANTS[variant]
    with tempfile.TemporaryDirectory(prefix="sprites-web-") as tmp:
        game = Path(tmp) / "game"
        shutil.copytree(HERE, game, ignore=shutil.ignore_patterns(".frost", "shots", "*.py", "*.mjs", "*.md"))
        text = (game / project).read_text()
        for name, value in {"count": count, **VARIANTS[variant][1]}.items():
            text, n = re.subn(rf"(?m)^({name} = \{{ value = )\d+", rf"\g<1>{value}", text)
            assert n == 1, name
        (game / project).write_text(text)
        out = Path(tmp) / "web"
        subprocess.run([frost, "export", "web", game / project, "--out", out], check=True, capture_output=True)
        began = load()
        said = subprocess.run(["node", PAGE, out, backend, CHROME], capture_output=True, text=True, timeout=600)
        if said.returncode != 0:
            sys.exit(f"page failed: {said.stderr[-1500:]}")
        timed = json.loads(said.stdout)
    timed["load"] = began
    return timed["p50"] <= 17.0 and timed["p99"] <= 25.0, timed


def search(holds):
    """The largest count HOLDS holds at, to 2 percent, and every probe."""
    probes, good, bad = [], 0, None
    count = 1000
    while bad is None:
        ok, said = holds(count)
        probes.append({"count": count, "holds": ok, **said})
        print(f"  {count}: {'holds' if ok else 'misses'} {said}", flush=True)
        if ok:
            good, count = count, count * 2
            if count > 400000:
                break
        else:
            bad = count
    while bad is not None and good > 0 and bad - good > good * 0.02:
        middle = (good + bad) // 2
        ok, said = holds(middle)
        probes.append({"count": middle, "holds": ok, **said})
        print(f"  {middle}: {'holds' if ok else 'misses'} {said}", flush=True)
        good, bad = (middle, bad) if ok else (good, middle)
    return good, probes


def machine():
    ask = lambda *argv: subprocess.run(argv, capture_output=True, text=True).stdout.strip()
    return f"{ask('sysctl', '-n', 'machdep.cpu.brand_string')} ({ask('sysctl', '-n', 'hw.model')}), " \
           f"{os.cpu_count()} cores, macOS {ask('sw_vers', '-productVersion')}"


result = {"machine": machine(), "commit": subprocess.run(["git", "rev-parse", "--short=12", "HEAD"], capture_output=True,
          text=True, cwd=ROOT).stdout.strip(), "date": time.strftime("%Y-%m-%d"), "rows": [], "searches": []}
variants = a.variants.split(",")
if any(v in ("dotnet", "fusion") for v in variants) and not a.dotnet or "fusion" in variants and not a.fusion:
    sys.exit("the dotnet variant needs --dotnet, the fusion one --dotnet and --fusion")
if not a.search:
    print(f"{'variant':8} {'count':>7} | {'step i/spr':>10} {'draw i/spr':>10} | {'step ms':>8} {'build':>6} {'submit':>6} "
          f"{'gpu':>6} {'frame':>6} | {'calls':>5} {'bytes up':>9} | load")
    for variant in variants:
        for count in map(int, a.counts.split(",")):
            try:
                row = costs(variant, count)
            except Refused as why:
                result["rows"].append({"variant": variant, "count": count, "refused": str(why)})
                print(f"{variant:8} {count:>7} | refused: {why}", flush=True)
                continue
            result["rows"].append(row)
            ms, c, lo = row["ms"], row["counters"], max(row["load"])
            print(f"{variant:8} {count:>7} | {row['per_sprite']['step']:>10.0f} {row['per_sprite']['draw']:>10.0f} | "
                  f"{ms['step']:>8.3f} {ms['render.build']:>6.3f} {ms['gpu.submit']:>6.3f} {ms['gpu']:>6.3f} "
                  f"{ms['frame']:>6.2f} | {c['draw_calls'] or 0:>5.0f} {c['instance_bytes'] or 0:>9.0f} | "
                  f"{lo}{' NOT QUIET' if lo > QUIET else ''}", flush=True)
else:
    for variant in variants:
        kinds = ([("native", lambda n, v=variant: native_holds(v, n))] if a.native or not a.web else []) + \
                ([(f"web_{b}", lambda n, v=variant, b=b: web_holds(v, n, b)) for b in ("gpu", "gl")] if a.web else [])
        for kind, holds in kinds:
            print(f"{variant} {kind}:", flush=True)
            most, probes = search(holds)
            loads = [p["load"] for p in probes]
            quiet = max(loads) <= QUIET
            result["searches"].append({"variant": variant, "kind": kind, "most": most, "quiet": quiet, "probes": probes})
            print(f"{variant} {kind}: {most} sprites at a steady 60 (load {min(loads)} to {max(loads)}"
                  f"{'' if quiet else ', NOT QUIET: not a valid time'})", flush=True)
if a.out:
    a.out.write_text(json.dumps(result, indent=1) + "\n")
