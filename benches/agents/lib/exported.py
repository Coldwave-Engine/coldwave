"""What an export wrote, found and started, for the checks that play an exported build.

The rules are the same for every engine, each found where that engine's export puts it:

- a desktop build is a program and the game it plays: Coldwave's `frost export desktop`
  writes a program beside `game/game.pack` (or `game/game.toml` when the files are loose);
  Godot's macOS export writes `NAME.app` (or a `.zip` of it) with the game in its
  `Contents/Resources/*.pck`, or a program beside `NAME.pck`;
- a web build is a page, `index.html` (or one other `.html`), beside the `.wasm` it runs
  and every `.js` file the page names;
- a build starts when its program plays 60 steps with no window and ends with no error.

What the probes then play is the exported game itself where the engine can be driven
from outside it, and where it cannot, a project proven to be the same bytes:

- Godot: the exported `.pck`, played by `godot --main-pack` under the probe script.
- Coldwave: an exported player plays live input or its own recording and takes no input
  from outside, and `frost` does not open a pack. So the check exports each project file
  in the folder again with the same `frost` and keeps the one whose `game.pack` is the
  export's byte for byte; the probes play that project through `frost serve`. The pack is
  the game whole (its scenes, scripts and assets, each with its SHA-256, sealed), so the
  same bytes are the same game, played by the same engine release.

Standard library only.
"""

import os
import re
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path


def executable(path):
    return path.is_file() and os.access(path, os.X_OK) and path.suffix not in (".sh", ".py", ".txt", ".json")


def desktop(engine, folder):
    """(program, game) of the desktop build under folder, or (None, reason)."""
    folder = Path(folder)
    if not folder.is_dir():
        return None, "there is no folder %s" % folder.name
    if engine == "coldwave":
        for game in sorted(folder.rglob("game/game.pack")) + sorted(folder.rglob("game/game.toml")):
            home = game.parent.parent
            programs = [p for p in sorted(home.iterdir()) if executable(p)]
            if programs:
                return (programs[0], game), None
        return None, "no program beside a game/game.pack under %s" % folder.name
    if engine == "godot":
        for zipped in sorted(folder.rglob("*.zip")):
            if not any(folder.rglob("*.app")):
                with zipfile.ZipFile(zipped) as z:
                    z.extractall(folder)
                for p in folder.rglob("*.app/Contents/MacOS/*"):
                    p.chmod(0o755)
        for app in sorted(folder.rglob("*.app")):
            programs = [p for p in sorted((app / "Contents" / "MacOS").glob("*")) if executable(p)]
            packs = sorted((app / "Contents" / "Resources").glob("*.pck"))
            if programs:
                return (programs[0], packs[0] if packs else programs[0]), None
        for pck in sorted(folder.rglob("*.pck")):
            programs = [p for p in sorted(pck.parent.iterdir()) if executable(p)]
            if programs:
                return (programs[0], pck), None
        return None, "no .app and no program beside a .pck under %s" % folder.name
    return None, "no rule for engine " + engine


def web(folder):
    """None when folder holds a page that can run (its .wasm and the .js it names), else why not."""
    folder = Path(folder)
    if not folder.is_dir():
        return "there is no folder %s" % folder.name
    pages = [folder / "index.html"] if (folder / "index.html").exists() else sorted(folder.glob("*.html"))
    if not pages:
        return "no .html page in %s" % folder.name
    if not list(folder.rglob("*.wasm")):
        return "no .wasm beside the page"
    text = pages[0].read_text(errors="replace")
    for src in re.findall(r"""src\s*=\s*["']([^"':]+\.js)["']""", text):
        if not (pages[0].parent / src).exists():
            return "the page names %s, which is not there" % src
    return None


def starts(engine, program, scratch):
    """None when the exported program plays 60 steps with no window and ends cleanly."""
    try:
        if engine == "coldwave":
            done = subprocess.run([str(program), "--picture-at", "60", "--out", str(Path(scratch) / "start.png")],
                                  cwd=program.parent, capture_output=True, text=True, timeout=120, stdin=subprocess.DEVNULL)
            if done.returncode != 0 or "step 60 checksum" not in done.stdout:
                return "the program did not play 60 steps: " + (done.stderr.strip() or done.stdout.strip())[-200:]
            return None
        if engine == "godot":
            done = subprocess.run([str(program), "--headless", "--fixed-fps", "60", "--quit-after", "60"],
                                  capture_output=True, text=True, timeout=120, stdin=subprocess.DEVNULL)
            errors = [l for l in done.stderr.splitlines() if l.startswith(("ERROR", "SCRIPT ERROR"))]
            if done.returncode != 0 or errors:
                return "the program did not play 60 frames cleanly: " + (errors[0] if errors else "exit %d" % done.returncode)
            return None
    except subprocess.TimeoutExpired:
        return "the program did not end within 120 s"
    return "no rule for engine " + engine


def project_files(folder, skip):
    """Coldwave project files in folder: TOML with a top-level `scene` or `scripts`."""
    found = []
    for path in sorted(Path(folder).rglob("*.toml")):
        if any(part in skip or part.startswith(".") for part in path.relative_to(folder).parts[:-1]):
            continue
        head = path.read_text(errors="replace").split("\n[", 1)[0]
        if re.search(r"^(scene|scripts)\s*=", head, re.M):
            found.append(path)
    return found[:12]


def played(engine, folder, game, frost=None):
    """What the probes play for this export: (path, None), or (None, why there is none)."""
    if engine == "godot":
        return Path(game), None
    if game.name == "game.toml":
        return game, None  # a loose export: the exported files themselves
    tried = []
    with tempfile.TemporaryDirectory(prefix="bench-export-") as aside:
        for n, project in enumerate(project_files(folder, {"export"})):
            out = Path(aside) / str(n)
            done = subprocess.run([frost, "export", "desktop", str(project), "--out", str(out)], capture_output=True,
                                  text=True, timeout=600, stdin=subprocess.DEVNULL)
            pack = out / "game" / "game.pack"
            if done.returncode == 0 and pack.exists() and pack.read_bytes() == Path(game).read_bytes():
                return project, None
            tried.append(project.relative_to(folder).as_posix())
            shutil.rmtree(out, ignore_errors=True)
    return None, ("no project file here exports to the exported game.pack (tried %s)" % ", ".join(tried)) if tried else \
        "no project file in the folder"
