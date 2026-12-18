# Settings reference

The settings of the Coldwave editor that are about your game. Open **Settings** from the
app's menus, or search for it in the field of the title bar (`⌘K` on macOS, `Ctrl+K`
elsewhere).

> **Note.** This page is generated from the editor's settings. It lists **Settings ›
> Engine** in full and names the other pages a game uses; the editor underneath has many
> more pages for text editing in general, which work as in any code editor.

## Settings › Engine

### Path to the engine

Default: empty. Empty: the engine that came with the app.

The engine's command-line tool. It serves the game you see here.

With the path empty, the editor uses the first engine it finds, in this order: the
one that came with the app, then the first `frost` on your `PATH`. The line under the
field says which one is in use, its version and where it was found. Choosing another
engine moves the running game to it at once.

### Games folder

Default: empty, which is `~/Documents/Coldwave`.

Where the start screen makes a new game, in a folder with the game's name. ~ is your home folder.

### Pictures per second

Default: 60.

How often the game is drawn while it plays, from 1 to 60.

### Start the game when a project opens

Default: on.

Off: the game view stays empty until you start the game yourself.

### Show every tool of the editor underneath

Default: off.

Databases, containers, other machines, build systems of other languages, devices, notebooks and a web browser. They have nothing to do with making a game. Takes effect when Coldwave starts again.

### Agents

A game project offers agents the engine's MCP server, listed as coldwave under Agents › External MCP Servers. It stays off until you turn it on there.

It runs its own copy of the game, apart from the one you see here.

## Settings › Keymap

Every action's keys, to change one by one, and a set to start from: **macOS**, **Windows**, **VS Code (macOS)**, **VS Code (Windows)**, **Eclipse (macOS)**, **Eclipse**.
The default is **macOS** on a Mac and **Windows** elsewhere. The game view's keys are listed
in [Keyboard shortcuts](shortcuts.md).

## Settings › Connections

Tools on your computer that speak MCP, each asked what it offers before it is added, and
the services that will make pictures, sheets and sounds for a game. In this version no
service is called: making files this way is coming next.

## Where the settings are kept

The engine's settings are the editor's own and apply to every game: they are not written
into your game's folder. What belongs to a game (its window, its keys, its `[tuning]`
numbers) is in its project file, which the Inspector shows with nothing picked.
