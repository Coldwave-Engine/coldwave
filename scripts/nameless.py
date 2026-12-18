"""What no file that leaves this machine may hold: the home folder, the name of whoever is
logged in, the checkout's folder, and cargo's and rustup's folders (a player built with
them compiled in, as the file names of panics and of C's asserts, would publish them to
everyone who plays the game). `frost export` builds its players with those folders written
short (crates/frost_cli/src/export/build.rs, `remapped`); scripts/release holds its
downloads and their exports to this and scripts/site the site's players, as
crates/frost_cli/tests/browser/mod.rs's `nameless` holds the tests' exports.

    named(paths, checkout)   a line for each file under `paths` that holds one of them
"""
import getpass
import os
from pathlib import Path

# A user name this short, or a word this common, is found where no folder put it.
COMMON = {"admin", "build", "builder", "runner", "ubuntu", "users", "guest", "player", "frost", "engine"}


def folders(checkout):
    """What is looked for, each with what it is called, and why the user name is not, if not."""
    home = Path.home()
    found = {
        "the checkout": str(Path(checkout).resolve()),
        "cargo's folder": os.environ.get("CARGO_HOME") or str(home / ".cargo"),
        "rustup's folder": os.environ.get("RUSTUP_HOME") or str(home / ".rustup"),
        "the home folder": str(home),
    }
    user = getpass.getuser()
    why = None
    if len(user) < 5 or user.lower() in COMMON:
        why = "the user name is not looked for: it is shorter than 5 letters or a common word"
    else:
        found["the user name"] = user
    return found, why


def named(paths, checkout):
    """A line for each file under `paths` (files, or folders walked whole) that holds one of
    `folders`, as UTF-8 or as UTF-16 (.NET's own strings), naming the file and what it holds;
    and the line that says the user name was not looked for, when it was not."""
    found, why = folders(checkout)
    lines = []
    for path in map(Path, paths):
        files = [path] if path.is_file() else sorted(p for p in path.rglob("*") if p.is_file() and not p.is_symlink())
        for file in files:
            held = file.read_bytes()
            for what, text in found.items():
                if text.encode() in held or text.encode("utf-16-le") in held:
                    at = held.find(text.encode())
                    shown = held[max(0, at - 40):at + len(text) + 60].decode(errors="replace") if at >= 0 else text
                    lines.append(f"{file} holds {what} ({text}): ...{shown.strip()}...")
                    break
    return lines, why
