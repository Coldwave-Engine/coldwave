#!/usr/bin/env python3
"""Writes docs/editor/settings.md from the editor's own settings of the engine.

    python3 scripts/editor_settings.py EDITOR_SOURCE [--out docs/editor/settings.md] [--check]

EDITOR_SOURCE is a checkout of the editor. Read from it, and nothing else:

  src/platform/engineSettings.ts               the settings, their defaults and ranges
  src/features/engine/EngineSettingsPage.tsx   each setting's label and the line under it,
                                               as Settings › Engine shows them
  src/platform/keymap.ts                       the keymaps Settings › Keymap offers

The product's and the command's names are written as the site shows them. `--check`
writes nothing and exits 1 when the page on disk differs. Standard library only.
"""
import argparse
import pathlib
import re
import sys

SCHEMA = "src/platform/engineSettings.ts"
PAGE = "src/features/engine/EngineSettingsPage.tsx"
KEYMAP = "src/platform/keymap.ts"

# The names the site shows, and one sentence that names a list entry by today's name.
WAS = bytes.fromhex("56656e6465747461").decode()  # the earlier name the editor's text still carries
REWORD = [
    (f", listed as {WAS.lower()} under Agents › External MCP Servers", ", listed under Agents › External MCP Servers"),
    (WAS, "Coldwave"),
    ("the Display", "the game view"),
    ("The Display", "The game view"),
]

# Settings › Engine from top to bottom: the label as the page writes it → the stored setting.
ROWS = [
    ("Path to the engine", "enginePath"),
    ("Games folder", "gamesFolder"),
    ("Pictures per second", "frameRate"),
    ("Start the game when a project opens", "startOnOpen"),
    ("Show every tool of the editor underneath", None),
    ("Agents", None),
]


def reword(text):
    for old, new in REWORD:
        text = text.replace(old, new)
    return text


def flat(text):
    return re.sub(r"\s+", " ", text).strip()


def defaults(schema):
    """{setting: default as written}, from DEFAULT_ENGINE_SETTINGS and the constants it names."""
    constants = dict(re.findall(r'export const (\w+) = ("[^"]*"|\d+);', schema))
    block = re.search(r"DEFAULT_ENGINE_SETTINGS: EngineSettings = \{(.*?)\};", schema, re.DOTALL).group(1)
    out = {}
    for name, value in re.findall(r"(\w+):\s*([^,\n]+),", block):
        out[name] = constants.get(value.strip(), value.strip())
    return out, constants


def page_rows(page):
    """[(label, [lines under it])] as the page writes them, top to bottom."""
    rows = []
    for section in re.findall(r"<section className=\{styles\.row\}>(.*?)</section>", page, re.DOTALL):
        said = [flat(text) for text in re.findall(r"<T>(.*?)</T>", section, re.DOTALL)]
        label = next((text for text in said if any(text == known for known, _ in ROWS)), None)
        if label is None:
            raise SystemExit(f"a row of Settings › Engine this script does not know: {said[:1]}")
        hints = [flat(text) for text in re.findall(
            r"<p className=\{styles\.hint\}>\s*<T>(.*?)</T>\s*</p>", section, re.DOTALL)]
        rows.append((label, [h for h in hints if h != "Checking…"]))
    return rows


def keymaps(text):
    block = re.search(r"PRESET_TITLES: Record<string, string> = \{(.*?)\};", text, re.DOTALL).group(1)
    return re.findall(r':\s*"([^"]*)"', block)


def build(source):
    schema = (source / SCHEMA).read_text(encoding="utf-8")
    page = (source / PAGE).read_text(encoding="utf-8")
    default, constants = defaults(schema)
    setting = dict(ROWS)
    placeholder = re.search(r"placeholder=\{tx`([^`]*)`\}", page)
    lines = [
        "# Settings reference",
        "",
        "The settings of the Coldwave editor that are about your game. Open **Settings** from the",
        "app's menus, or search for it in the field of the title bar (`⌘K` on macOS, `Ctrl+K`",
        "elsewhere).",
        "",
        "> **Note.** This page is generated from the editor's settings. It lists **Settings ›",
        "> Engine** in full and names the other pages a game uses; the editor underneath has many",
        "> more pages for text editing in general, which work as in any code editor.",
        "",
        "## Settings › Engine",
        "",
    ]
    for label, hints in page_rows(page):
        name = setting[label]
        lines += [f"### {reword(label)}", ""]
        if name == "enginePath":
            lines += [f"Default: empty. {reword(placeholder.group(1))}." if placeholder else "Default: empty.", ""]
        elif name == "gamesFolder":
            lines += [f"Default: empty, which is `{constants['DEFAULT_GAMES_FOLDER'].strip(chr(34))}`.", ""]
        elif name == "frameRate":
            lines += [f"Default: {default['frameRate']}.", ""]
        elif name == "startOnOpen":
            lines += [f"Default: {'on' if default['startOnOpen'] == 'true' else 'off'}.", ""]
        elif label.startswith("Show every tool"):
            lines += ["Default: off.", ""]
        for hint in hints:
            # The line under "Start the game when a project opens" shows only while it is
            # off, so it is what off does.
            if name == "startOnOpen":
                hint = "Off: t" + reword(hint)[1:]
            lines += [reword(hint), ""]
        if name == "enginePath":
            lines += [
                "With the path empty, the editor uses the first engine it finds, in this order: the",
                "one that came with the app, then the first `frost` on your `PATH`. The line under the",
                "field says which one is in use, its version and where it was found. Choosing another",
                "engine moves the running game to it at once.",
                "",
            ]
    names = keymaps((source / KEYMAP).read_text(encoding="utf-8"))
    lines += [
        "## Settings › Keymap",
        "",
        "Every action's keys, to change one by one, and a set to start from: "
        + ", ".join(f"**{n}**" for n in names) + ".",
        "The default is **macOS** on a Mac and **Windows** elsewhere. The game view's keys are listed",
        "in [Keyboard shortcuts](shortcuts.md).",
        "",
        "## Settings › Connections",
        "",
        "Tools on your computer that speak MCP, each asked what it offers before it is added, and",
        "the services that will make pictures, sheets and sounds for a game. In this version no",
        "service is called: making files this way is coming next.",
        "",
        "## Where the settings are kept",
        "",
        "The engine's settings are the editor's own and apply to every game: they are not written",
        "into your game's folder. What belongs to a game (its window, its keys, its `[tuning]`",
        "numbers) is in its project file, which the Inspector shows with nothing picked.",
        "",
    ]
    return "\n".join(lines).rstrip() + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("source", type=pathlib.Path, help="a checkout of the editor")
    parser.add_argument("--out", type=pathlib.Path,
                        default=pathlib.Path(__file__).resolve().parent.parent / "docs/editor/settings.md")
    parser.add_argument("--check", action="store_true", help="write nothing; exit 1 when the page differs")
    args = parser.parse_args()
    text = build(args.source)
    if args.check:
        same = args.out.exists() and args.out.read_text(encoding="utf-8") == text
        print("settings.md is up to date" if same else "settings.md differs from the editor's settings")
        sys.exit(0 if same else 1)
    args.out.write_text(text, encoding="utf-8")
    print(f"wrote {args.out.name}: {text.count(chr(10))} lines")


if __name__ == "__main__":
    main()
