#!/usr/bin/env python3
"""Writes docs/editor/shortcuts.md from the editor's own keybinding tables.

    python3 scripts/editor_shortcuts.py EDITOR_SOURCE [--out docs/editor/shortcuts.md] [--check]

EDITOR_SOURCE is a checkout of the editor. Read from it, and nothing else:

  src/platform/keymaps/intellij-macos.ts     the default keys on macOS
  src/platform/keymaps/intellij-windows.ts   the default keys on Windows and Linux
  src/features/studio/DisplayEditor.tsx      the letters the picture reads itself (THING_KEYS)
  src/features/studio/**/*.ts(x)             each action's sentence, as the editor's own
                                             key list ("Keys of the editor") says it

Only the game editor's actions are listed (ids that start with `studio.`), and only those
that have a key. `--check` writes nothing and exits 1 when the page on disk differs.
Standard library only.
"""
import argparse
import pathlib
import re
import sys

MAC = "src/platform/keymaps/intellij-macos.ts"
WIN = "src/platform/keymaps/intellij-windows.ts"
ACTIONS = "src/features/studio"
PICTURE = "src/features/studio/DisplayEditor.tsx"

# The page's sections, in order: (heading, one line under it, id prefixes or exact ids).
GROUPS = [
    ("Play and time", "With the pointer over the game.",
     ["studio.game."]),
    ("A script stopped at a line", "While a breakpoint or an error holds a script.",
     ["studio.pause."]),
    ("Undo, search and the window", "",
     ["studio.step.", "studio.find.", "studio.shortcuts", "studio.export", "studio.layout.",
      "studio.conversation.", "studio.assets."]),
    ("The view", "With the pointer over the paused game.",
     ["studio.view."]),
    ("Tools on the picture", "With the pointer over the paused game. One letter picks a tool.",
     ["studio.tool."]),
    ("The picked thing", "With a thing picked and the game paused.",
     ["studio.clearSelection", "studio.thing.", "studio.nudge."]),
    ("Painting tiles", "While a tilemap is being painted.",
     ["studio.tiles."]),
    ("Code", "In a script, with the cursor on a line or a name.",
     ["studio.code."]),
    ("A change on trial", "While an agent's change waits for **Keep** or **Not this one**.",
     ["studio.trial."]),
]

MAC_KEYS = {"Meta": "⌘", "Shift": "⇧", "Alt": "⌥", "Ctrl": "⌃", "Enter": "↩", "Backspace": "⌫",
            "Delete": "⌦", "Escape": "Esc", "Left": "←", "Right": "→", "Up": "↑", "Down": "↓"}
WIN_KEYS = {"Meta": "Win", "Escape": "Esc", "Left": "←", "Right": "→", "Up": "↑", "Down": "↓"}


def bindings(text):
    """{action id: [binding]} of a keymap file, for the game editor's actions."""
    out = {}
    for match in re.finditer(r'^\s*"(studio\.[\w.]+)":\s*\[((?:\s*"(?:[^"\\]|\\.)*"\s*,?)*)\s*\]', text, re.MULTILINE):
        out[match.group(1)] = re.findall(r'"((?:[^"\\]|\\.)*)"', match.group(2))
    return out


def sentences(folder):
    """{action id: what it does}, as the actions declare it: `sentence`, else `title`."""
    found = {}

    def keep(action, sentence):
        if sentence and action not in found:
            found[action] = sentence.replace('\\"', '"')

    for path in sorted(folder.rglob("*.ts*")):
        if ".test." in path.name:
            continue
        text = path.read_text(encoding="utf-8")
        # An action written out: { id: "studio.x", title: "…", sentence: "…", … }
        for match in re.finditer(r'\bid:\s*"(studio\.[\w.]+)"', text):
            rest = text[match.end():match.end() + 1500]
            cut = re.search(r'\n\s*id:\s*["`]', rest)
            rest = rest[:cut.start()] if cut else rest
            said = re.search(r'\bsentence:\s*"((?:[^"\\]|\\.)*)"', rest) or \
                re.search(r'\btitle:\s*"((?:[^"\\]|\\.)*)"', rest)
            keep(match.group(1), said.group(1) if said else None)
        # The moves of a stopped script: id `studio.pause.${how}`, sentence: { how: "…" }[how]
        made = re.search(r'id:\s*`studio\.pause\.\$\{how\}`.*?sentence:\s*\{(.*?)\}\[how\]', text, re.DOTALL)
        if made:
            for match in re.finditer(r'(\w+):\s*"([^"]*)"', made.group(1)):
                keep("studio.pause." + match.group(1), match.group(2))
        # The flat views of a 3D game: [flat, title, description] → studio.eye.FLAT
        block = re.search(r'const FLATS:[^=]*=\s*\[(.*?)\n\];', text, re.DOTALL)
        if block:
            for match in re.finditer(r'\[\s*"(\w+)",\s*"([^"]*)",', block.group(1)):
                keep("studio.eye." + match.group(1), match.group(2))
        # The arrow keys: ["studio.nudge.left", title, sentence, dx, dy]
        for match in re.finditer(r'\[\s*"(studio\.nudge\.\w+)",\s*"[^"]*",\s*"([^"]*)"', text):
            keep(match.group(1), match.group(2))
        # The tools of the picture: [tool, title, sentence, description] → studio.tool.TOOL
        block = re.search(r'const TOOLS:[^=]*=\s*\[(.*?)\n\];', text, re.DOTALL)
        if block:
            for match in re.finditer(r'\[\s*"(\w+)",\s*"[^"]*",\s*"([^"]*)",', block.group(1)):
                keep("studio.tool." + match.group(1), match.group(2))
        # The tile painter's tools: [tool, id, title, sentence, description] → studio.tiles.ID
        block = re.search(r'const PAINT_TOOLS:[^=]*=\s*\[(.*?)\n\];', text, re.DOTALL)
        if block:
            for match in re.finditer(r'\[\s*"\w+",\s*"(\w+)",\s*"[^"]*",\s*"([^"]*)",', block.group(1)):
                keep("studio.tiles." + match.group(1), match.group(2))
    return found


def picture_keys(source):
    """The letters the picture reads itself over a paused game (`THING_KEYS`): {id: key}."""
    text = (source / PICTURE).read_text(encoding="utf-8")
    block = re.search(r'const THING_KEYS:[^=]*=\s*\{(.*?)\n\};', text, re.DOTALL)
    out = {}
    for code, action in re.findall(r'(\w+):\s*"(studio\.[\w.]+)"', block.group(1) if block else ""):
        out[action] = code.replace("Key", "").replace("Digit", "")
    return out


def shown(binding, names, joiner):
    """A binding as a person reads it: `Meta+Shift+Z` → `⌘⇧Z` or `Ctrl+Shift+Z`."""
    if binding == "Shift+/":
        return "?"
    parts = [names.get(part, part) for part in binding.split("+")]
    return joiner.join(parts)


def cell(keys, names, joiner):
    return ", ".join(f"`{shown(key, names, joiner)}`" for key in keys) if keys else ""


def page(source):
    mac = bindings((source / MAC).read_text(encoding="utf-8"))
    win = bindings((source / WIN).read_text(encoding="utf-8"))
    says = sentences(source / ACTIONS)
    ids = [a for a in mac if mac[a] or win.get(a)]
    missing = [a for a in ids if a not in says]
    if missing:
        raise SystemExit("no sentence found for: " + ", ".join(missing))
    lines = [
        "# Keyboard shortcuts",
        "",
        "The keys of the Coldwave editor as it ships, for the game view. Press `?` over the game",
        "for the same list inside the editor (**Keys of the editor**), with a field to find a key;",
        "it shows your own keys when you have changed any in **Settings › Keymap**.",
        "",
        "> **Note.** This page is generated from the editor's keybinding tables. A single letter",
        "> is a shortcut only while the pointer is over the game and you are not typing in a field;",
        "> while the game has the keyboard, every key is the game's until `Esc` gives them back.",
        "",
    ]
    placed = set()
    for heading, under, prefixes in GROUPS:
        rows = [a for a in ids if a not in placed and any(a == p or (p.endswith(".") and a.startswith(p)) for p in prefixes)]
        if not rows:
            continue
        placed.update(rows)
        lines += [f"## {heading}", ""]
        if under:
            lines += [under, ""]
        lines += ["| Does | macOS | Windows and Linux |", "| --- | --- | --- |"]
        # The four ways of one move ("... a pixel left", "right", "up", "down") are one row:
        # the sentence once, and the keys in that order.
        ways = {}
        for action in rows:
            said = re.match(r"^(.*) (left|right|up|down)$", says[action])
            ways.setdefault(said.group(1) if said else action, []).append(action)
        for key, actions in ways.items():
            text = says[actions[0]] if len(actions) == 1 else f"{key}: left, right, up, down"
            lines.append(f"| {text} | {', '.join(cell(mac.get(a, []), MAC_KEYS, '') for a in actions)} | "
                         f"{', '.join(cell(win.get(a, []), WIN_KEYS, '+') for a in actions)} |")
        lines.append("")
    left = [a for a in ids if a not in placed]
    if left:
        raise SystemExit("no section for: " + ", ".join(left))
    # The picture's own letters that the keymap does not also hold: a 3D game's views.
    extra = {a: k for a, k in picture_keys(source).items() if a not in mac}
    if extra:
        unknown = [a for a in extra if a not in says]
        if unknown:
            raise SystemExit("no sentence found for: " + ", ".join(unknown))
        lines += ["## A 3D game's view", "",
                  "With the pointer over a paused 3D game. These letters are the picture's own:",
                  "they are the same on every system and are not in **Settings › Keymap**.", "",
                  "| Does | Key |", "| --- | --- |"]
        lines += [f"| {says[a]} | `{k}` |" for a, k in extra.items()]
        lines.append("")
    lines += TAIL
    return "\n".join(lines).rstrip() + "\n"


# Keys the tables above do not hold: they are read by the picture itself, not the keymap.
TAIL = [
    "## Keys that are not in the keymap",
    "",
    "These belong to the picture and cannot be rebound.",
    "",
    "| Does | Key |",
    "| --- | --- |",
    "| Move the view with any tool | Hold `Space` and drag (let go without a drag and the game plays) |",
    "| Zoom at the pointer | The wheel, or a pinch |",
    "| Write a typed value to the scene at once | `⌘↩` on macOS, `Ctrl+Enter` elsewhere, in a field of the Inspector |",
    "| In a 3D game, take the X, Y or Z arrow, ring or handle of the picked thing | `X`, `Y`, `Z` (the same letter again lets go) |",
    "| Give the keyboard back from the game | `Esc` (the first press lets go of the picked thing) |",
    "",
    "## Other keymaps",
    "",
    "**Settings › Keymap** changes any key and offers other sets to start from. The tables",
    "above are the default set: the one named **macOS** on a Mac and **Windows** elsewhere.",
    "",
]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("source", type=pathlib.Path, help="a checkout of the editor")
    parser.add_argument("--out", type=pathlib.Path,
                        default=pathlib.Path(__file__).resolve().parent.parent / "docs/editor/shortcuts.md")
    parser.add_argument("--check", action="store_true", help="write nothing; exit 1 when the page differs")
    args = parser.parse_args()
    text = page(args.source)
    if args.check:
        same = args.out.exists() and args.out.read_text(encoding="utf-8") == text
        print("shortcuts.md is up to date" if same else "shortcuts.md differs from the editor's tables")
        sys.exit(0 if same else 1)
    args.out.write_text(text, encoding="utf-8")
    print(f"wrote {args.out.name}: {text.count(chr(10))} lines")


if __name__ == "__main__":
    main()
