# Install `frost`

Install `frost`, the one program you need, then check it works: it makes a game and
replays that game's recorded run to the expected result. It takes about five minutes.

`frost` makes, plays, checks, tests, measures, debugs and exports your games. The editor
and AI agents work through it too. It is a download: you unpack it and put it on your
`PATH`. Nothing else is needed to make a game and export it for the web and the desktop.
What a game may need beyond it is a [part](#parts), added when you need it.

::: ways
::: way By hand
Download the Luau archive into `Downloads` ([where](#download-and-unpack)), then paste these
lines into a terminal, one at a time:

```sh
mkdir -p ~/tools && cd ~/tools
tar -xzf ~/Downloads/coldwave-*-macos-arm64.tar.gz
mv coldwave-*-macos-arm64 coldwave
xattr -dr com.apple.quarantine coldwave
echo 'export PATH="$HOME/tools/coldwave:$PATH"' >> ~/.zshrc
export PATH="$HOME/tools/coldwave:$PATH"
cd ~ && frost new hello --template pong && frost test hello
```

Line by line: make a folder for tools and go there; unpack the download; give its folder
one name, whatever the version; let macOS start it; put `frost` on the `PATH` of every new
terminal; and of this one; make a game and test it. The last line prints
`hello/game.toml: ok`.

If your browser unpacked the download already, move that folder into `~/tools` in place of
the second line. To update later, run `frost update` ([update](#update)).

::: lang-cs
For scripts in C#, run `frost install csharp` and install the .NET SDK, version 10 or
later; `frost` compiles a `.cs` script with it. The templates are written in Luau;
[gameplay in C#](../guides/csharp.md) starts a game in C#.
:::
:::
<!--source-->
::: way One line
Paste this into your coding agent (Claude Code; for Codex or Cursor write `codex` or
`cursor` for `claude`):

> Run `curl -fsSL https://coldwave.sh/install | sh -s -- --agent claude my-game`, show me
> what it printed, and tell me how to open my-game.

It installs `frost` as `~/.coldwave` and puts it on your `PATH`, after checking the
download's sha256, then makes `my-game` with the skills and MCP server that harness reads.
No account, no `sudo`. Run again, it installs nothing new. Then start your agent in
`my-game` ([what each harness asks](../../agent-harnesses.md)).

Run in a terminal yourself, it asks what you write gameplay in (Luau is built in; C# is
the part `csharp`), where the game will run (the desktop and the web are built in;
iPhone and Android need Xcode and the Android SDK), whether you want the C# debugger
and, when no `--agent` says, a game set up for your agent. It then runs `frost install`
for each [part](#parts) chosen. `--csharp` chooses C# without asking, and `--yes` asks nothing.
:::
<!--/source-->
::: way Ask your agent
> Coldwave is unpacked in ~/tools/coldwave. Put it on my PATH, make a game from the pong
> template, and show me that it checks and passes its test.

The agent adds the folder to your shell's `PATH`, runs `frost new`, `frost check` and
`frost test`, and shows you the output below.
:::
:::

## Parts

A part is something a machine can have beyond `frost` itself. `frost doctor` lists them
after its checks, each `here` or `not here` with the command or link that gets it:

| Part | Gives | How you get it |
| --- | --- | --- |
| `csharp` | Scripts in C#, played, tested and exported | `frost install csharp`; it needs `dotnet` |
| `dotnet` | The compiler of your C# scripts | The .NET SDK, version 10 or later, from [dot.net](https://dot.net) |
| `debugger` | Breakpoints in C# scripts with `frost dap` | netcoredbg on your `PATH`, or named by `FROST_NETCOREDBG` ([not 3.2.0 as downloaded, on a Mac](../guides/debugging.md#breakpoints-in-c)) |
| `ffmpeg` | `frost film`'s MP4 files (without it, `frost film --frames` writes PNG files) | ffmpeg on your `PATH`, or named by `FROST_FFMPEG` |
| `ios` | `frost export ios` | Xcode, from the App Store |
| `android` | `frost export android` | Android Studio, then its SDK Manager's NDK |

Luau, the desktop and the web are in `frost` and are no parts.

```sh
frost install csharp
frost remove csharp
```

`frost install csharp` fetches the download with C# of the same version as your `frost`
from the [releases](https://github.com/Coldwave-Engine/coldwave/releases) page with your
system's `curl`, checks it against the sha256 published beside it (a file that differs is
refused and nothing is installed), and unpacks it into `~/.coldwave/parts`. From then on
`frost` hands every command to the `frost` in that part, so `frost --version` ends in
`+csharp +dotnet`. `frost remove csharp` deletes it. To keep parts in another folder, set
`FROST_PARTS` to it.

The other five come from someone else. `frost install ios`, for one, prints the command
or link above and installs nothing.

> **Limit.** There is a `csharp` to fetch only where there is a download: macOS on Apple
> silicon. A `frost` built from source gets C# with
> `cargo build --release -p frost_cli --features dotnet` instead.

## Update

```sh
frost update --check
frost update
frost update --undo
```

`frost update --check` says which release your `frost` is and which is the newest.
`frost update` fetches the newest, and the newest of each part you installed, with your
system's `curl`, checks each against the sha256 published beside it, and only when all of
it arrived whole puts it in place of your `frost`'s folder. It then prints what changed
since your version that a game's author notices (`frost changes`). A file that differs,
or anything that fails on the way, changes nothing.

The folder it replaced is kept once, beside it, as `coldwave.before` (`.coldwave.before`
for the one-line install): `frost update --undo` puts it back.

> **Limit.** Only a `frost` from a download is updated. One built from source says so and
> changes nothing: pull the source and build it again.

## Download and unpack

The downloads are on the [releases](https://github.com/Coldwave-Engine/coldwave/releases) page.
They are for macOS on Apple silicon, in two kinds:

| Download | Scripts in | File |
| --- | --- | --- |
| Luau | Luau | `coldwave-VERSION-macos-arm64.tar.gz` |
| C# | Luau and C# | `coldwave-VERSION-macos-arm64-csharp.tar.gz` |

1. Download the kind you want. It unpacks to one folder named after its version, such as
   `coldwave-0.5.0-rNNN-macos-arm64`.
2. Unpack it where you keep tools, give the folder a name that stays the same, and take
   macOS's download mark off it, once:

   ```sh
   mkdir -p ~/tools && cd ~/tools
   tar -xzf ~/Downloads/coldwave-*-macos-arm64.tar.gz
   mv coldwave-*-macos-arm64 coldwave
   xattr -dr com.apple.quarantine coldwave
   ```

   **How you know it worked:** the commands print nothing. For the C# download, write
   `-macos-arm64-csharp` in place of `-macos-arm64` in the second and third lines.

> **Note.** The build is not signed. Without step 2, macOS refuses to start a program a
> browser downloaded ("cannot be opened because the developer cannot be verified").

> **Warning.** Keep the folder together: `frost` reads `players/` and `templates/` from
> beside itself.

## Put it on your PATH

Add the folder to your `PATH`, so you can type `frost` anywhere; these docs write `frost`.

1. Add the folder to your shell's start file, so every new terminal has it, and to this
   terminal too. For zsh, the shell macOS starts:

   ```sh
   echo 'export PATH="$HOME/tools/coldwave:$PATH"' >> ~/.zshrc
   export PATH="$HOME/tools/coldwave:$PATH"
   ```

   If you unpacked it somewhere else, write that folder in place of `$HOME/tools/coldwave`.
2. Run `frost --version`.

   **How you know it worked:** it prints the version you have.

## Or build it from source

Build `frost` from its source on another system, or to change the engine.

You need:

| Tool | Where from |
| --- | --- |
| git | your system |
| Rust | [rustup](https://rustup.rs); the toolchain the source pins is fetched for you |
| A C and C++ compiler | on macOS, `xcode-select --install` |
| On Linux: `pkg-config` and the headers of ALSA and udev (the sound device and gamepads) | on Debian and Ubuntu, the line below |

```sh
sudo apt-get install -y build-essential pkg-config libasound2-dev libudev-dev
```

> **Limit.** On Linux it is tested on Ubuntu 24.04 on arm64 only, with no window and no
> graphics card ([what works today](../status.md)). A picture (`frost run --shot`, a
> test's shots) needs a graphics adapter: with no graphics card, Mesa's software Vulkan
> driver is one (`sudo apt-get install -y mesa-vulkan-drivers`).

These commands clone the source, build `frost` and ask what this machine can build:

```sh
<!--source-->
git clone {{repository}}
<!--/source-->
cd coldwave
cargo build --release -p frost_cli
export PATH="$PWD/target/release:$PATH"
frost doctor
```

`frost doctor` says what is still to install:

| Command | Looks at |
| --- | --- |
| `frost doctor` | The tools for the desktop and the web |
| `frost doctor --android` | A phone's tools too: Android |
| `frost doctor --ios` | A phone's tools too: iPhone |

Run in a game made for a phone, `frost doctor` looks at that phone's tools too. A game is
made, played and tested without any of it.

## How you know it worked

Make a game from a template, check it, test it and play it:

```sh
frost new --list
frost new hello --template pong
frost check hello/game.toml
frost test hello
frost dev hello/game.toml
```

| Command | Prints or does |
| --- | --- |
| `frost new --list` | The templates, one a line |
| `frost check hello/game.toml` | `checked 7 files: no problems (it loads and plays its first second; ...)` |
| `frost test hello` | `ok: 2124 steps to run checksum ...` |
| `frost dev hello/game.toml` | A window: W and S, Up and Down |

`frost test` replays the template's recorded match and compares the result with the one
written in its project file. If it passes, your `frost` plays games exactly as the engine's
own machines do.

Next: [make your first game](../../first-game.md).

::: details Optional parts: C#, debugging C#, phones
Install these only when you want what they give you. If one is missing, `frost` names it
when you ask for the thing that needs it.

| To | You need | Then you can use |
| --- | --- | --- |
| Write scripts in C# | The part `csharp` (`frost install csharp`, or the `-csharp` download), and the .NET SDK, version 10 or later | Scripts ending in `.cs` |
| Debug C# scripts | netcoredbg on your `PATH` ([on a Mac, not 3.2.0 as it is downloaded](../guides/debugging.md#breakpoints-in-c)) | `frost dap` for a game in C# |
| Export for iPhone or Android | Xcode for an iPhone, or the Android NDK and SDK (the first Android export fetches GameActivity's Java parts once, with `--fetch`) | `frost export ios`, `frost export android` |

> **Note.** Exporting for the web and the desktop needs nothing more: `frost` copies the
> players that came in the download and compiles nothing.
:::

## On other systems

The downloads are for macOS on Apple silicon. On Linux and Windows, build `frost` from
[the source](https://github.com/Coldwave-Engine/coldwave).

> **Limit.** On Linux, the engine's whole test suite has passed on Ubuntu 24.04 on arm64
> with no graphics card. Windows is early: it has been run by hand, as an experiment, and a
> build with C# does not link there yet. A report of what happened is welcome.
> [What works today](../status.md) says how far each system is tested.

## Working with an AI agent

`frost new` sets every new game up for a coding agent: for Claude Code unless you name
another harness with `--agent codex` or `--agent cursor`. It writes:

| File | Holds |
| --- | --- |
| `.claude/skills/` (Codex: `.agents/skills/`; Cursor: `.cursor/skills/`) | One skill, `frost-core`: the core of the reference and its index |
| `AGENTS.md` | The agents' guide to the game |
| `.mcp.json` (Codex: `.codex/config.toml`; Cursor: `.cursor/mcp.json`) | Registers `frost mcp game.toml` |

For a game made another way, or after you upgrade `frost`, run `frost skills --here`
(with the same `--agent`) beside its `game.toml`. See [Claude Code, Codex and
Cursor](../../agent-harnesses.md) and [for AI agents](../../agents/index.md).
