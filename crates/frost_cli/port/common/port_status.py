#!/usr/bin/env python3
"""PORT-STATUS.md: every part of a game being ported, and how far each has got.

    python3 -I port_status.py inventory ENGINE SOURCE [--out PORT-STATUS.md]
    python3 -I port_status.py set ID STATUS [--by CHECK] [--note TEXT] [--file PORT-STATUS.md]
    python3 -I port_status.py next [--file PORT-STATUS.md]
    python3 -I port_status.py summary [--file PORT-STATUS.md]

ENGINE is unity, godot, defold or unreal. `inventory` walks the source project (read
only; files that hold keys or credentials are never opened) and writes one row per
scene, prefab or sub-scene, script, input action, physics setup, sound, UI screen,
behaviour (each test the original has, and each gameplay script's job) and asset
folder. Run again on an existing file, it adds rows for anything new and keeps every
status already written.

A row's status is one of:
  todo                 nothing done yet
  converted            in the port, not yet proven
  verified             proven by the check named in its `verified by` column
  blocked: GAP         cannot be ported until the engine has GAP (say exactly what)
  skipped: REASON      deliberately not ported (an editor tool, a store SDK the maintainers dropped)

`set ID verified` needs --by: the command or test that proves it (a `frost test` run with
its golden shot, a `frost run --headless --state` assertion, a behaviour test). `next`
prints the first row still to do: where a new session resumes. `summary` prints the
counts and exits 0 only when every row is verified or skipped, 3 when the rest are
blocked, 1 otherwise. The port is complete only at exit 0.
"""
import argparse
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

SECRET = re.compile(r"(GoogleService-Info\.plist|google-services\.json|\.keystore$|\.jks$|\.p12$|\.p8$|\.pem$|"
                    r"\.mobileprovision$|credential|secret|^\.env|apikey|api_key)", re.I)
SKIP_DIRS = {"Library", "Temp", "Logs", "obj", "Build", "Builds", "UserSettings", ".git", ".godot", ".import",
             "build", ".internal", "Intermediate", "Saved", "DerivedDataCache", "Binaries", "node_modules",
             "MemoryCaptures", "__pycache__", "PackageCache"}
STATUSES = ("todo", "converted", "verified", "blocked", "skipped")
HEADER = "| id | kind | item | status | verified by | notes |"
RULE = "| --- | --- | --- | --- | --- | --- |"
IMAGES = (".png", ".jpg", ".jpeg", ".psd", ".tga", ".bmp", ".gif", ".webp", ".exr", ".hdr")
MODELS = (".fbx", ".glb", ".gltf", ".obj", ".blend", ".dae")
SOUNDS = (".wav", ".ogg", ".mp3", ".aiff", ".aif", ".flac")
FONTS = (".ttf", ".otf", ".fnt")


def walk(root):
    out = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS and not d.startswith("."))
        for fn in sorted(filenames):
            if fn.endswith(".meta") or fn.startswith("."):
                continue
            path = os.path.join(dirpath, fn)
            out.append(os.path.relpath(path, root).replace(os.sep, "/"))
    return out


def read(root, rel):
    if SECRET.search(os.path.basename(rel)):
        return ""
    try:
        with open(os.path.join(root, rel), "r", encoding="utf-8", errors="replace") as f:
            return f.read()
    except OSError:
        return ""


class Rows:
    def __init__(self):
        self.rows = []
        self.counters = {}

    def add(self, prefix, kind, item, check, notes="", status="todo"):
        n = self.counters.get(prefix, 0) + 1
        self.counters[prefix] = n
        self.rows.append({"id": "%s%d" % (prefix, n), "kind": kind, "item": item, "status": status,
                          "by": "", "notes": notes, "check": check})


# Inventories -------------------------------------------------------------------------

BUILT_BY_CODE = {
    "unity": re.compile(r"new GameObject\s*\(|AddComponent\s*<|Instantiate\s*\("),
    "godot": re.compile(r"\.instantiate\s*\(|\.new\s*\(\s*\)|add_child\s*\("),
    "defold": re.compile(r"factory\.create\s*\(|collectionfactory\.create\s*\("),
    "unreal": re.compile(r"SpawnActor\s*<|NewObject\s*<|CreateDefaultSubobject\s*<"),
}


def inventory(engine, root):
    files = walk(root)
    rows = Rows()
    facts = []
    secret = [f for f in files if SECRET.search(os.path.basename(f))]
    code_ext = {"unity": (".cs",), "godot": (".gd", ".cs"), "defold": (".script", ".lua", ".gui_script", ".render_script"),
                "unreal": (".cpp", ".h")}[engine]
    scripts = [f for f in files if f.endswith(code_ext)]
    if engine == "unity":
        scripts = [f for f in scripts if f.startswith("Assets/")]
    built = []
    for s in scripts:
        hits = len(BUILT_BY_CODE[engine].findall(read(root, s)))
        if hits:
            built.append((hits, s))
    built.sort(key=lambda x: (-x[0], x[1]))
    if engine == "unity":
        unity_rows(root, files, scripts, rows)
    elif engine == "godot":
        godot_rows(root, files, scripts, rows)
    elif engine == "defold":
        defold_rows(root, files, scripts, rows)
    else:
        unreal_rows(root, files, scripts, rows)
    for kind, exts in (("art", IMAGES), ("models", MODELS), ("fonts", FONTS)):
        folders = {}
        for f in files:
            if f.lower().endswith(exts) and not (engine == "unity" and not f.startswith("Assets/")):
                folders.setdefault(os.path.dirname(f) or ".", []).append(f)
        for folder in sorted(folders):
            items = folders[folder]
            convert = [f for f in items if kind == "art" and not f.lower().endswith(".png")]
            convert += [f for f in items if kind == "models" and not f.lower().endswith((".glb", ".gltf"))]
            note = "%d to convert (%s)" % (len(convert), "PNG" if kind == "art" else "glTF" if kind == "models" else "") if convert else ""
            rows.add("A", kind, "%s/ (%d files)" % (folder, len(items)),
                     "copied into the game; `frost check` reads every one a scene names", note)
    total_lines = sum(read(root, s).count("\n") for s in scripts)
    facts.append("%d scripts (%d lines)" % (len(scripts), total_lines))
    if built:
        share = sum(h for h, _ in built)
        facts.append("the world is built by code: %d construction calls (%s) in %d scripts, most in %s. "
                     "Scene converters bring across only what the scene files hold; port the building code, "
                     "and its level data into `data` files" % (
                         share, BUILT_BY_CODE[engine].pattern.replace("\\s*", "").replace("\\", ""), len(built),
                         ", ".join(s for _, s in built[:3])))
    if secret:
        facts.append("%d files that hold keys or credentials were listed and never opened: %s" % (
            len(secret), ", ".join(secret[:5]) + (" ..." if len(secret) > 5 else "")))
    return rows.rows, facts


def is_editor_only(path):
    parts = path.split("/")
    return "Editor" in parts or "Tests" in parts or "Test" in parts or "tests" in parts


def unity_rows(root, files, scripts, rows):
    for f in files:
        if f.startswith("Assets/") and f.endswith(".unity"):
            text = read(root, f)
            objects = text.count("--- !u!1 &")
            rows.add("SC", "scene", "%s (%d objects)" % (f, objects),
                     "unity_scene.py, `frost check`, a recorded run with a golden shot of it")
    for f in files:
        if f.startswith("Assets/") and f.endswith(".prefab"):
            rows.add("PF", "prefab", f, "converted with its first instance, or spawned by a script; seen in a shot")
    for s in scripts:
        if is_editor_only(s):
            continue
        text = read(root, s)
        cls = re.search(r"class\s+(\w+)\s*(?::\s*([\w.]+))?", text)
        base = cls.group(2) if cls and cls.group(2) else ""
        lines = text.count("\n")
        kind = "ui" if re.search(r"/UI/|Canvas|UnityEngine\.UI|TMPro|UIDocument", s + text[:4000]) else "script"
        rows.add("SR", kind, "%s (%d lines%s)" % (s, lines, ", " + base if base else ""),
                 "ported to C#; `frost check` clean; its behaviour row verified")
        if kind == "script" and re.search(r"void\s+(Update|FixedUpdate|Start|Awake|OnTrigger|OnCollision)", text):
            rows.add("BH", "behaviour", "what %s does each frame" % os.path.basename(s),
                     "a recorded run whose state or shot shows it (`frost run --headless --state`)")
    for s in scripts:
        if "Tests" in s.split("/"):
            for m in re.finditer(r"\[(?:Test|UnityTest)\][^\n]*\n\s*public\s+\w+\s+(\w+)", read(root, s)):
                rows.add("BH", "behaviour", "test %s.%s" % (os.path.basename(s)[:-3], m.group(1)),
                         "the same assertion as a Coldwave recorded run or a state check")
    for s in scripts:
        if is_editor_only(s) and "Tests" not in s.split("/"):
            rows.add("SR", "tool", s, "", "an editor tool", status="skipped: an editor tool, not part of the game")
    sys.path.insert(0, os.path.join(HERE, "..", "unity"))
    try:
        import unity_scene
        import coldwave_scene as cw
        port = cw.Port("unity", root)
        found = [f for f in files if f.endswith(".inputactions")]
        for f in found:
            unity_scene.input_actions(port, os.path.join(root, f), f)
        for a in port.actions:
            rows.add("IN", "input", "action %s (%s)" % (a, ", ".join(found)), "[input] in game.toml; a recording that presses it")
    except Exception:  # noqa: BLE001 - an unreadable input file is a row to do by hand
        pass
    custom = [s for s in scripts if re.search(r"Input\.(GetKey|GetAxis|GetButton|GetMouse|touch)|Keyboard\.current|Gamepad\.current|Touchscreen", read(root, s))]
    for s in custom:
        rows.add("IN", "input", "input read in code: %s" % s, "each control bound in [input.keys] and pressed in a recording")
    for p in ("ProjectSettings/Physics2DSettings.asset", "ProjectSettings/DynamicsManager.asset", "ProjectSettings/TagManager.asset"):
        if p in files:
            rows.add("PH", "physics", p, "gravity, layers and masks in game.toml and the colliders; a run where things land and touch")
    for f in files:
        if f.startswith("Assets/") and f.lower().endswith(SOUNDS):
            rows.add("SD", "sound", f, "listed in `sounds`, played by sound.play/music.play at the moment the original plays it",
                     "" if f.lower().endswith((".wav", ".ogg")) else "convert to .ogg or .wav")


def godot_rows(root, files, scripts, rows):
    main = ""
    proj = read(root, "project.godot")
    m = re.search(r'run/main_scene="res://([^"]+)"', proj)
    if m:
        main = m.group(1)
    instanced = set()
    for f in files:
        if f.endswith(".tscn"):
            for r in re.finditer(r'\[ext_resource[^\]]*type="PackedScene"[^\]]*path="res://([^"]+)"', read(root, f)):
                instanced.add(r.group(1))
    for f in files:
        if f.endswith(".tscn"):
            text = read(root, f)
            root_type = re.search(r'\[node name="[^"]*" type="(\w+)"\]', text)
            kind = "ui" if root_type and root_type.group(1) in ("Control", "CanvasLayer", "Panel", "MarginContainer") else (
                "prefab" if f in instanced and f != main else "scene")
            rows.add({"scene": "SC", "prefab": "PF", "ui": "UI"}[kind], kind,
                     "%s (%d nodes)%s" % (f, text.count("[node "), " (main scene)" if f == main else ""),
                     "godot_scene.py, `frost check`, a recorded run with a golden shot of it")
    for s in scripts:
        text = read(root, s)
        rows.add("SR", "script", "%s (%d lines)" % (s, text.count("\n")), "ported to Luau; `frost check` clean; its behaviour row verified")
        if re.search(r"func\s+(_process|_physics_process|_on_\w+|_input|_unhandled_input)", text):
            rows.add("BH", "behaviour", "what %s does" % os.path.basename(s),
                     "a recorded run whose state or shot shows it (`frost run --headless --state`)")
    sec = re.search(r"\n\[input\]\n(.*?)(?:\n\[|\Z)", proj, re.S)
    if sec:
        for a in re.findall(r"^(\w+)=\{", sec.group(1), re.M):
            if not a.startswith("ui_"):
                rows.add("IN", "input", "action %s" % a, "[input] in game.toml; a recording that presses it")
    if re.search(r"\n\[physics\]", proj) or any(re.search(r"Body(2D|3D)|Area(2D|3D)", read(root, f)) for f in files if f.endswith(".tscn")):
        rows.add("PH", "physics", "gravity, collision layers and masks (project.godot, the bodies)",
                 "game.toml [physics] and the colliders; a run where things land and touch")
    for f in files:
        if f.lower().endswith(SOUNDS):
            rows.add("SD", "sound", f, "listed in `sounds`, played where the original plays it",
                     "" if f.lower().endswith((".wav", ".ogg")) else "convert to .ogg or .wav")


def defold_rows(root, files, scripts, rows):
    for f in files:
        if f.endswith(".collection"):
            rows.add("SC", "scene", "%s (%d objects)" % (f, read(root, f).count("instances {")),
                     "defold_scene.py, `frost check`, a recorded run with a golden shot of it")
        elif f.endswith(".go"):
            rows.add("PF", "prefab", f, "converted where a collection places it, or spawned by a script")
        elif f.endswith(".gui"):
            rows.add("UI", "ui", f, "rebuilt with Coldwave UI nodes; seen in a golden shot")
    for s in scripts:
        text = read(root, s)
        rows.add("SR", "ui" if s.endswith(".gui_script") else "script", "%s (%d lines)" % (s, text.count("\n")),
                 "ported to Luau; `frost check` clean; its behaviour row verified")
        if re.search(r"function\s+(update|fixed_update|on_message|on_input)\s*\(", text):
            rows.add("BH", "behaviour", "what %s does" % os.path.basename(s),
                     "a recorded run whose state or shot shows it (`frost run --headless --state`)")
    for f in files:
        if f.endswith(".input_binding"):
            for a in sorted(set(re.findall(r'action:\s*"([^"]+)"', read(root, f)))):
                rows.add("IN", "input", "action %s (%s)" % (a, f), "[input] in game.toml; a recording that presses it")
    if any("collisionobject" in read(root, f) for f in files if f.endswith((".go", ".collection"))):
        rows.add("PH", "physics", "gravity (game.project), collision groups and masks",
                 "game.toml [physics] and the colliders; a run where things land and touch")
    for f in files:
        if f.lower().endswith(SOUNDS):
            rows.add("SD", "sound", f, "listed in `sounds`, played where the original plays it",
                     "" if f.lower().endswith((".wav", ".ogg")) else "convert to .ogg or .wav")


def unreal_rows(root, files, scripts, rows):
    for f in files:
        if f.endswith(".umap"):
            rows.add("SC", "scene", f, "exported as glTF, rebuilt as a scene; a golden shot beside the original's")
        elif f.endswith(".uasset"):
            name = os.path.basename(f)
            if name.startswith(("BP_", "WBP_", "ABP_")):
                kind = "ui" if name.startswith("WBP_") else "script"
                rows.add("UI" if kind == "ui" else "SR", kind, "%s (Blueprint: read it in the editor)" % f,
                         "rewritten in C#; `frost check` clean; its behaviour row verified")
    for s in scripts:
        if s.endswith(".cpp") and s.startswith("Source/"):
            text = read(root, s)
            rows.add("SR", "script", "%s (%d lines)" % (s, text.count("\n")), "rewritten in C#; its behaviour row verified")
            if "Tick(" in text or "BeginPlay(" in text:
                rows.add("BH", "behaviour", "what %s does" % os.path.basename(s), "a recorded run whose state or shot shows it")
    ini = read(root, "Config/DefaultInput.ini")
    for a in sorted(set(re.findall(r'(?:ActionName|AxisName)="([^"]+)"', ini))):
        rows.add("IN", "input", "mapping %s (Config/DefaultInput.ini)" % a, "[input] in game.toml; a recording that presses it")
    if any(f.endswith(".uasset") and os.path.basename(f).startswith("IA_") for f in files):
        rows.add("IN", "input", "Enhanced Input actions (IA_*.uasset)", "read them in the editor; [input] in game.toml")
    rows.add("PH", "physics", "gravity and collision channels (Config/DefaultEngine.ini, the actors)",
             "game.toml [physics] and the colliders; a run where things land and touch")
    for f in files:
        if f.lower().endswith(SOUNDS):
            rows.add("SD", "sound", f, "listed in `sounds`, played where the original plays it")


# The file ----------------------------------------------------------------------------

def render(engine, source, rows, facts):
    done = sum(1 for r in rows if r["status"] == "verified" or r["status"].startswith("skipped"))
    blocked = sum(1 for r in rows if r["status"].startswith("blocked"))
    out = ["# Port status", "",
           "Porting `%s` (%s) to Coldwave. Kept by `port_status.py`; a new session resumes at" % (source, engine.capitalize()),
           "`python3 -I port_status.py next`. The port is complete only when every row is verified or skipped.", "",
           "Progress: %d of %d rows verified or skipped; %d blocked." % (done, len(rows), blocked), ""]
    if facts:
        out.append("What the inventory found:")
        out.extend("- " + f for f in facts)
        out.append("")
    out.append("Statuses: todo, converted, verified (with the check that proves it), blocked: GAP, skipped: REASON.")
    out.append("")
    out.append(HEADER)
    out.append(RULE)
    for r in rows:
        by = r["by"] or ("(to do) " + r["check"] if r["check"] and not r["status"].startswith(("verified", "skipped")) else "")
        out.append("| %s | %s | %s | %s | %s | %s |" % (r["id"], r["kind"], esc(r["item"]), esc(r["status"]), esc(by), esc(r["notes"])))
    return "\n".join(out) + "\n"


def esc(s):
    return str(s).replace("|", "\\|").replace("\n", " ")


def parse(text):
    rows, facts, meta = [], [], {}
    m = re.search(r"Porting `(.*)` \((\w+)\) to Coldwave", text)
    if m:
        meta = {"source": m.group(1), "engine": m.group(2).lower()}
    fm = re.search(r"What the inventory found:\n((?:- .*\n)+)", text)
    if fm:
        facts = [l[2:] for l in fm.group(1).splitlines()]
    in_table = False
    for line in text.splitlines():
        if line.strip() == HEADER:
            in_table = True
            continue
        if not in_table or not line.startswith("| ") or line.startswith("| ---"):
            continue
        cells = [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", line)[1:-1]]
        if len(cells) != 6:
            continue
        by = cells[4]
        check = ""
        if by.startswith("(to do) "):
            check, by = by[8:], ""
        rows.append({"id": cells[0], "kind": cells[1], "item": cells[2], "status": cells[3], "by": by,
                     "notes": cells[5], "check": check})
    return meta, rows, facts


def load(path):
    with open(path, "r", encoding="utf-8") as f:
        return parse(f.read())


def save(path, meta, rows, facts):
    text = render(meta.get("engine", "unknown"), meta.get("source", "?"), rows, facts)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def main(argv=None):
    ap = argparse.ArgumentParser(description="Keep PORT-STATUS.md.")
    sub = ap.add_subparsers(dest="cmd", required=True)
    inv = sub.add_parser("inventory")
    inv.add_argument("engine", choices=["unity", "godot", "defold", "unreal"])
    inv.add_argument("source")
    inv.add_argument("--out", default="PORT-STATUS.md")
    st = sub.add_parser("set")
    st.add_argument("id")
    st.add_argument("status")
    st.add_argument("--by", default="")
    st.add_argument("--note", default=None)
    st.add_argument("--file", default="PORT-STATUS.md")
    nx = sub.add_parser("next")
    nx.add_argument("--file", default="PORT-STATUS.md")
    sm = sub.add_parser("summary")
    sm.add_argument("--file", default="PORT-STATUS.md")
    args = ap.parse_args(argv)

    if args.cmd == "inventory":
        source = os.path.abspath(args.source)
        out = os.path.abspath(args.out)
        if os.path.commonpath([out, source]) == source:
            print("port_status: write PORT-STATUS.md in the port's folder, not inside the source project", file=sys.stderr)
            return 2
        rows, facts = inventory(args.engine, source)
        if os.path.isfile(out):
            _, old, _ = load(out)
            by_item = {(r["kind"], r["item"]): r for r in old}
            merged = []
            for r in rows:
                o = by_item.pop((r["kind"], r["item"]), None)
                merged.append(o if o is not None else r)
            merged.extend(by_item.values())  # rows a person added by hand stay
            rows = merged
        save(out, {"engine": args.engine, "source": os.path.basename(source.rstrip("/"))}, rows, facts)
        kinds = {}
        for r in rows:
            kinds[r["kind"]] = kinds.get(r["kind"], 0) + 1
        print("%s: %d rows (%s)" % (args.out, len(rows), ", ".join("%s %d" % kv for kv in sorted(kinds.items()))))
        for f in facts:
            print("- " + f)
        return 0

    if not os.path.isfile(args.file):
        print("port_status: no %s here: run `port_status.py inventory` first" % args.file, file=sys.stderr)
        return 2
    meta, rows, facts = load(args.file)
    if not rows:
        print("port_status: %s has no rows: run `port_status.py inventory` again" % args.file, file=sys.stderr)
        return 2
    if args.cmd == "set":
        status = args.status.strip()
        if status.split(":")[0] not in STATUSES:
            print("port_status: a status is one of %s" % ", ".join(STATUSES), file=sys.stderr)
            return 2
        if status == "verified" and not args.by:
            print("port_status: `verified` needs --by: the check that proves it", file=sys.stderr)
            return 2
        if status.startswith(("blocked", "skipped")) and ":" not in status:
            print("port_status: say why: \"blocked: the engine feature missing\" or \"skipped: the reason\"", file=sys.stderr)
            return 2
        for r in rows:
            if r["id"] == args.id:
                r["status"] = status
                if args.by:
                    r["by"] = args.by
                if args.note is not None:
                    r["notes"] = args.note
                save(args.file, meta, rows, facts)
                print("%s %s: %s" % (r["id"], r["item"], status))
                return 0
        print("port_status: no row %s" % args.id, file=sys.stderr)
        return 2
    if args.cmd == "next":
        for r in rows:
            if r["status"] in ("todo", "converted"):
                print("%s | %s | %s | %s | prove it by: %s" % (r["id"], r["kind"], r["item"], r["status"], r["check"]))
                return 0
        print("nothing left to do" + (" but blocked rows" if any(r["status"].startswith("blocked") for r in rows) else ""))
        return 0
    counts = {}
    for r in rows:
        key = r["status"].split(":")[0]
        counts[key] = counts.get(key, 0) + 1
    total = len(rows)
    done = counts.get("verified", 0) + counts.get("skipped", 0)
    print("%d rows: %s" % (total, ", ".join("%s %d" % (k, counts[k]) for k in STATUSES if counts.get(k))))
    if done == total:
        print("COMPLETE: every row is verified or skipped")
        return 0
    if done + counts.get("blocked", 0) == total:
        print("NOT COMPLETE: %d rows blocked by engine gaps" % counts["blocked"])
        for r in rows:
            if r["status"].startswith("blocked"):
                print("  %s %s: %s" % (r["id"], r["item"], r["status"]))
        return 3
    print("NOT COMPLETE: %d of %d rows verified or skipped" % (done, total))
    return 1


if __name__ == "__main__":
    sys.exit(main())
