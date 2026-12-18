#!/usr/bin/env python3
"""Writes CLAIMS.md: each non-obvious claim of the editor pages, with the file and line of
the editor's source that makes it true.

    python3 scripts/editor_claims.py EDITOR_SOURCE [--out CLAIMS.md]

Each row below names a file and a text that must stand in it; the line is found at run
time, so the list follows the source. A text that is gone fails the run: the claim has to
be read again. Standard library only.
"""
import argparse
import pathlib
import subprocess
import sys

F = "src/features/"
ST = F + "studio/"
# (page, claim, file, text that must be in the file)
CLAIMS = [
    ("install", "The editor finds the engine in a fixed order: Settings, the app's own, PATH", "crates/ide-engine/src/project.rs", "The engine was not found: none is set in Settings"),
    ("install", "A path in Settings that names no file is reported, not skipped", "crates/ide-engine/src/project.rs", "The engine set in Settings is not there"),
    ("install", "With no agent set up the start screen says so and offers to set one up", F + "start/Landing.tsx", "No coding agent is set up"),
    ("tour", "The left column's tabs are Party, Things, Layers and Assets", ST + "SceneView.tsx", '"Layers"'),
    ("tour", "The + of the left column adds an agent, a thing, a file, a layer, a scene, a script", ST + "AddButton.tsx", "New script"),
    ("tour", "The search field finds things, assets and actions", ST + "Header.tsx", "Search things, assets and actions"),
    ("tour", "The dock's line names the engine in use", ST + "Thread.tsx", "same on every machine"),
    ("tour", "Layouts: Game, Debug, Animation", ST + "ArrangementButton.tsx", "Animation"),
    ("open", "A folder from elsewhere asks once before its scripts run; it can be opened read only", F + "start/Trust.tsx", "Only read its files"),
    ("open", "A new game under a name already taken is refused", F + "start/model.ts", "There is already a folder named"),
    ("open", "A game that has gone from its folder is said so on the start screen", F + "start/ShelfMore.tsx", "is gone from its folder"),
    ("open", "Games are kept in ~/Documents/Coldwave unless Settings says otherwise", "src/platform/engineSettings.ts", "DEFAULT_GAMES_FOLDER"),
    ("play", "Speeds offered: 1, 2, 4, 0.25, 0.5", ST + "store.ts", "0.25, 0.5"),
    ("play", "The naming card of a recorded run adds a shot at the moment on the rail", ST + "RecordRun.tsx", "A shot at the moment on the rail"),
    ("play", "A shot can be left out before the test is saved", ST + "RecordRun.tsx", "Leave this shot out"),
    ("play", "A moment that cannot be restored says so and play goes on", ST + "scrub.ts", "The saved moment could not be opened"),
    ("play", "An engine that cannot take keys says so", ST + "DisplayEditor.tsx", "Keyboard play needs a newer engine"),
    ("scene", "A value set by hand is live at once and written to the scene file after the drag", ST + "tweaks.ts", "export "),
    ("scene", "The tools and their letters", ST + "actions.ts", "const TOOLS"),
    ("scene", "The eye's switches (grid, bodies, interface, camera frame, snap, unseen)", ST + "Eye.tsx", "Snap to the tiles"),
    ("scene", "A thing made by a script: its values are only in the running game", ST + "BeforeAfter.tsx", "Ask the agent to keep it"),
    ("scene", "A thing made by a script cannot be deleted or duplicated from the editor", ST + "things.ts", "is made by a script"),
    ("scene", "Add a part gives a thing a part it lacks", ST + "PartControls.tsx", "Add a part"),
    ("scene", "A field's menu: Why?, Copy, Paste, Reset", ST + "InspectorField.tsx", "Reset"),
    ("scene", "With nothing picked the Inspector shows the game's tables", ST + "GameCard.tsx", "Tuning"),
    ("scene", "A tuning number set in the editor is read by the running game; Write it writes the project file", ST + "GameTuning.tsx", "Write"),
    ("scene", "An empty scene says so and offers first steps", ST + "EmptyScene.tsx", "Nothing is in this scene yet."),
    ("scene", "Undo and Redo take back and put back one step, whichever it was", ST + "actions.ts", '"studio.step.undo"'),
    ("scene", "Tile painting: brush, erase, fill, rectangle", ST + "paintActions.ts", "const PAINT_TOOLS"),
    ("scene", "A 3D game's views and their keys, orbit, own axes", ST + "DisplayEditor.tsx", "const THING_KEYS"),
    ("scene", "Time of day is a preview until Keep; Put back returns the sun", ST + "SunHour.tsx", "Put back"),
    ("assets", "Assets has three modes: Files, Make, Sources", ST + "AssetsModes.tsx", "Sources"),
    ("assets", "Files dropped anywhere on the window are brought in", ST + "AssetsDock.tsx", "Drop files anywhere on the window"),
    ("assets", "A double press opens a file where it is read", ST + "AssetsDock.tsx", "studio.assets.open"),
    ("assets", "A picture dragged onto the game makes a sprite", ST + "AssetsDock.tsx", "DRAGGED_PICTURE"),
    ("assets", "Pressing a frame of an atlas sets the picked sprite's frame", ST + "AssetOpen.tsx", "studio.atlas.frame"),
    ("assets", "A model is shown by its parts, not drawn alone", ST + "ViewerModel.tsx", "does not draw a model alone"),
    ("assets", "Rename, Where it is named, Remove from the game", ST + "FileMenu.tsx", "Where it is named"),
    ("assets", "Sources lists where each file came from and the credits", ST + "Sources.tsx", "export "),
    ("assets", "Making files with a service is not connected in this version", F + "engine/ConnectionsPage.tsx", "has no client for any service"),
    ("code", "The Code view lists the game's files by kind, with Files and Changed", ST + "CodeFiles.tsx", "Changed"),
    ("code", "Under the files: what the file in front reads, writes, plays and keeps", ST + "FileTouches.tsx", "Reads"),
    ("code", "A new script starts empty or with step and on_scene", ST + "NameCard.tsx", "With step and on_scene"),
    ("code", "A saved script is sent to the running game; a project file or scene loads it again", ST + "reload.ts", "Saved game files reach the running game"),
    ("code", "Luau help reads the text and the engine's reference, with no language server", ST + "luau.ts", "no language server"),
    ("code", "Problems come from the engine's check, at start and after any file changes", ST + "problems.ts", "when the game starts and after any file of the project changes"),
    ("code", "C# needs an engine with C#", ST + "Unopened.tsx", "This build's engine plays Luau games."),
    ("code", "C# needs the .NET SDK; the card says where it looked", ST + "Unopened.tsx", "It looked for dotnet in"),
    ("code", "A language with no server installed is said once, quietly", ST + "quietTools.ts", "the text shows without its help"),
    ("code", "Lines on trial are marked in the text", ST + "trialLines.ts", "on trial"),
    ("debugging", "Breakpoints of the text editor reach the running game for .luau and .cs", ST + "breakpoints.ts", ".cs"),
    ("debugging", "The default key for a breakpoint", "src/platform/keymaps/intellij-macos.ts", '"debug.toggleBreakpoint"'),
    ("debugging", "A stop is a breakpoint, a step, or an error the script raised", ST + "pause.ts", "a breakpoint, a step, or an error it raised"),
    ("debugging", "Go on, Next line, Into the call, Out to the caller", ST + "actions.ts", "studio.pause.${how}"),
    ("debugging", "Ask about this stop puts the stop into the message being written", ST + "StopPanel.tsx", "Ask about this stop"),
    ("debugging", "A watch is Luau run where the script stands", ST + "PauseWatches.tsx", "Watch a value"),
    ("debugging", "A script error stops the game with a card; a saved fix lets it go on", ST + "StopCard.tsx", "Everything up to here still plays. The game goes on when you save a fix."),
    ("debugging", "C# breakpoints attach netcoredbg through the engine", "crates/ide-engine/src/csharp_debug.rs", "netcoredbg"),
    ("debugging", "A value watched over the run gets a lane; the game is not touched", ST + "watch.ts", "The game is not"),
    ("agents", "The conversation's field", ST + "layout.ts", "Say what should change"),
    ("agents", "What each mode really does in a game", F + "agents/rowControls.ts", "Reads the game and plans. Changes nothing."),
    ("agents", "Never asks still waits for Keep", F + "agents/rowControls.ts", "Changes in the game still wait for your Keep."),
    ("agents", "The person's own saves are kept; anything else is on trial", ST + "trial.ts", "export "),
    ("agents", "Compare, Keep, Not this one, per file", ST + "BeforeAfter.tsx", "Not this one"),
    ("agents", "What came of a turn, Play from, Undo of a whole turn", ST + "TurnCard.tsx", "Play from"),
    ("agents", "The engine's MCP server is off until turned on", F + "engine/EngineSettingsPage.tsx", "offers agents the engine's MCP server"),
    ("agents", "Party lists everyone on the game", ST + "PartyColumn.tsx", "Everyone on this game"),
    ("agents", "A conversation can work in the game or in its own copy", F + "agents/ComposerRow.tsx", "nothing reaches your game until you land it"),
    ("agents", "A copy's rows and buttons", ST + "CopiesGroup.tsx", "Rebase"),
    ("agents", "A change lands only if it differs only where it said", ST + "LandingPanel.tsx", "it lands only if it differs only where it said"),
    ("agents", "Nothing lands by itself", ST + "LandingPanel.tsx", "Each copy lands when you land it."),
    ("agents", "Two changes at once: tested together, with the choices", ST + "TwoHandsCard.tsx", "Hold both and look"),
    ("export", "The checks run before every export", ST + "ExportView.tsx", "Export runs these every time"),
    ("export", "A failing test holds the export, with Export anyway", ST + "ExportView.tsx", "Export anyway"),
    ("export", "What the export is not: no installer, not signed, one system, no phones, no publishing", ST + "ExportView.tsx", "No phones, no consoles"),
    ("export", "The web export has two players and a browser takes one", ST + "ExportView.tsx", "the WebGPU player"),
    ("export", "A 3D game with physics cannot play in the browser's player yet", ST + "ship.ts", "has no 3D physics"),
    ("export", "The export shortcut", "src/platform/keymaps/intellij-macos.ts", '"studio.export"'),
    ("settings", "The settings, their defaults and ranges", "src/platform/engineSettings.ts", "DEFAULT_ENGINE_SETTINGS"),
    ("shortcuts", "The default keys of the game view", "src/platform/keymaps/intellij-macos.ts", '"studio.game.playPause"'),
    ("shortcuts", "The default keymap per system", "src/platform/keymap.ts", "PRESET_TITLES"),
    ("troubleshooting", "A game that cannot start opens on its text with the problem", ST + "Unopened.tsx", "The game could not start"),
    ("troubleshooting", "A read-only folder: the game plays and changes are not kept", ST + "unwritableDock.ts", "This folder cannot be written"),
    ("troubleshooting", "The words of a refused export", ST + "ExportView.tsx", "Not exported: its players would be another engine's."),
    ("troubleshooting", "An export the engine refuses", ST + "ship.ts", "The game was not exported"),
    ("troubleshooting", "A game that did not load again after a file changed", ST + "gameFile.ts", "The game did not load again"),
    ("troubleshooting", "No finished game to start from", F + "start/model.ts", "No game template is available."),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("source", type=pathlib.Path, help="a checkout of the editor")
    parser.add_argument("--out", type=pathlib.Path,
                        default=pathlib.Path(__file__).resolve().parent.parent / "CLAIMS.md")
    args = parser.parse_args()
    try:
        head = subprocess.run(["git", "-C", str(args.source), "rev-parse", "--short", "HEAD"],
                              capture_output=True, text=True).stdout.strip()
    except OSError:
        head = ""
    lines = ["# Claims", "",
             f"Each non-obvious claim of the editor pages, and where the editor's source makes it true"
             + (f" (at `{head}`)." if head else "."),
             "Written by `scripts/editor_claims.py`; the lines are found again each time it runs.", ""]
    missing, page = [], None
    for where, claim, file, text in CLAIMS:
        path = args.source / file
        found = None
        if path.exists():
            for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
                if text in line:
                    found = number
                    break
        if found is None:
            missing.append(f"{where}: {claim} ({file})")
            continue
        if where != page:
            page = where
            lines += ["", f"## {where}.md", "", "| Claim | Where |", "| --- | --- |"]
        lines.append(f"| {claim} | `{file}:{found}` |")
    if missing:
        sys.exit("not found in the source, read these again:\n  " + "\n  ".join(missing))
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {args.out.name}: {len(CLAIMS)} claims")


if __name__ == "__main__":
    main()
