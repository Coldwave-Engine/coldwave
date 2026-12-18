# Install and first launch

<!--source-->
There is no download of the editor yet: you build it from [its source]({{editor_repository}}),
as its README says, and it uses the `frost` you installed ([Install](../guide/start/install.md)).
You need Git, Node 22.18 or later with pnpm, Rust with Tauri's
[prerequisites](https://v2.tauri.app/start/prerequisites/) and Python 3.9 or later:

```sh
git clone {{editor_repository}}
cd coldwave-editor
./coldwave install
pnpm tauri dev
```

The first build takes a while; later starts are quick. This page says what the first start
asks of you.
<!--/source-->
<!--no-source-->
The editor is not in the 0.5 download, which is the command line, `frost`. This page says
what the editor's first start asks of you, so nothing about it is a surprise.
<!--/no-source-->

![The start screen you land on: the game you left with Continue, your games under it, and the finished games to start from at the right, with the box to say the game you want](img/start-dark.webp)

## The first start

Start the app, press **Skip for now** on the setup window, and pick a finished game on
the start screen: [Get started with the editor](../guide/start/editor.md) walks through
it.

## If no engine is found

1. The start screen says **No engine found**. Press **Choose the engine…**.
2. Choose the `frost` file.

**How you know it worked.** The finished games appear on the start screen. An app that
carries its engine never asks this.

## What you may want beside it

Each of these is optional, and the editor says so in plain words when one is missing.

| For | You need |
| --- | --- |
| A game with C# scripts | An engine built with C#, and the .NET SDK, version 10 or later |
| Breakpoints in C# scripts | netcoredbg on your computer |
| Working with an agent | A coding agent's command-line tool, installed and signed in by you |

Without an agent the start screen says **No coding agent is set up** and offers **Set one
up…**. For C#, see [Troubleshooting](troubleshooting.md#a-game-in-c-does-not-play).

## Where things are kept

New games go to your games folder, `~/Documents/Coldwave` unless you change it in
**Settings › Engine**. A game is its own folder of files. The editor's settings stay with
the app, not in your game. A game folder that came from somewhere else is asked about once
before any of its scripts run: see [a game from elsewhere](open.md#a-game-from-elsewhere).

## Updates

**Coming next.** The app does not update itself yet.
