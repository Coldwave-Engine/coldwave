# Contributing to Coldwave

These rules apply to everyone, and to any coding agent working on their behalf.
The binding rules are in [DISCIPLINE.md](DISCIPLINE.md). Layout, commands and working
practice are in [AGENTS.md](AGENTS.md).

## Issues

- One problem or request per issue.
- Bugs: steps that reproduce the problem from a fresh start. A replay file or a minimal
  project is the fastest way to a fix.
- Features: state the problem and the acceptance criteria, and answer the no-bloat test.
  A feature is ready to build once a maintainer labels it `planned`.
- Labels track status: `needs-info` waits on the reporter, `needs-decision` waits on a
  maintainer, `planned` is accepted.

## Pull requests

- One problem per pull request. Link the issue with `Closes #123`.
- Reproduce the problem first, or write a test that fails before the fix.
- Fix the cause, and check whether the same cause breaks anything nearby.
- Keep the diff focused. Unrelated refactors go in their own pull request.
- Title in [Conventional Commits](https://www.conventionalcommits.org/) form, for example
  `fix(scene): keep overrides when a prefab is renamed`.
- **How it was verified** is required: the commands you ran and their results.
- If a change needs a product decision you cannot make, ask in the issue and stop.

## Writing docs

The pages under `docs/guide/` are for people new to the engine. Outside readers told us
they read some pages three or four times. These rules came from what made them stop:

1. **What you can do first, in plain words.** A page opens with one paragraph of what the
   reader can do and why it matters. The "Ask your agent / In the editor / By hand" boxes
   come after it, never before the idea.
2. **Define a word where it is first used.** Use the exact words of the docs home's
   "Words you will meet" table (`docs/guide/docs.md`): a step is "one sixtieth of a
   second of game time", a recorded run is "what was pressed, step by step, while someone
   played".
3. **One idea per sentence.** Two ideas joined by a colon or a parenthesis become two
   sentences.
4. **Purpose before mechanism.** Say what a feature lets the reader do, then how it works.
5. **Say where, exactly.** Not "on every machine": "on every platform Coldwave tests
   ([see Status](docs/guide/status.md))". Never claim what no test runs, a real phone or
   Windows, without saying who ran it and that no test does.
6. **A number needs a measure.** Say what it measures or drop it. Sizes and counts come
   from `docs/site/facts.json` placeholders, never typed into prose.
7. **Captions say what to look at.** A picture's caption names what the reader should
   notice in it.

Leave reference pages (`docs/reference/`, generated, held to token budgets) and code
blocks (compiled and run by `scripts/site --check`) alone unless they are wrong.

## How a pull request lands

This repository is published from the project's own main line: each release of it is one
export commit (its message names the version, the date and the commit it came from). So a
pull request here is not merged with GitHub's button. A maintainer applies your commits to the
main line with your name and sign-off kept as their author, the gate checks them there, and
they come back in the next export, which credits you with a `Co-authored-by:` line. The pull
request is then closed with a link to that export.

## The gate

There is no hosted CI: `.github/workflows/ci.yml` runs only when a maintainer starts it by
hand, and has not been run yet. A change is checked on the machine it was made on, by one
script:

    git config core.hooksPath .githooks    # once per checkout
    scripts/verify                         # everything: minutes
    scripts/verify fast                    # format, lengths, layers, banned words, public, the smallest player: seconds

The hooks run it for you: `pre-commit` runs the fast part and `pre-push` what the pushed
change can reach, everything for `main` (`scripts/verify push`; of the
tests, the lints, the docs, every fixture's recorded game and shots, the budgets, the
licences, and the web tests when the Emscripten SDK is on `PATH`). Paste its summary under
**How it was verified**. It runs on macOS on Apple silicon: Linux has been tested by hand (below), and
**nothing checks Linux, Windows or x64 on each change today**, so say what you ran
where if you have one of those.

## Linux

The engine has been built from a fresh clone and tested on Ubuntu 24.04 on arm64, in a
virtual machine with no graphics card and no display: `cargo build --workspace` (6 min
13 s on 6 cores, downloads included), `cargo clippy --workspace --all-targets -- -D
warnings`, and `cargo nextest run --workspace --profile gate`. With no graphics adapter all
2,666 tests pass: the fixtures' and templates' recorded runs hold their checksums, the cook
makes the same bytes as on macOS, and the tests that draw (268) or need a browser (139)
skip and say so. With Mesa's lavapipe 2,658 of 2,664 passed (before the last two tests
were added); the 6 that failed compare pictures kept on Apple's GPUs, which a software
rasteriser draws a few pixels apart (no checksum moves).
Built for x86-64 and run under Rosetta, every fixture's recorded run holds its checksum.
Nothing has run with a real GPU, in a window, or with a sound device. It needs:

- Rust by [rustup](https://rustup.rs) (the repository pins the toolchain), a C and C++
  compiler, and `pkg-config`;
- the headers of ALSA and udev, which `frost` and the default player link for the sound
  device and gamepads: `sudo apt-get install -y build-essential pkg-config libasound2-dev
  libudev-dev` on Debian and Ubuntu. Without them the build stops in `alsa-sys` or
  `libudev-sys`;
- for the tests that draw, a graphics adapter: a GPU's Vulkan driver, or with none Mesa's
  lavapipe (`mesa-vulkan-drivers`), which wgpu takes with no display; without one they
  skip and say so. The tests that open a window need a display too
  (`FROST_WINDOW_TESTS=1`);
- for the web tests, the Emscripten SDK on `PATH`, `rustup target add
  wasm32-unknown-emscripten` and Chrome;
- for the gate, `scripts/verify`, `python3`, and cargo-nextest if you want its runner.

What is still unknown: the shots on a real GPU's driver, the save folder's place, the
window under X11 and Wayland, sound, and the file watch. Report what you ran and what failed.

The `public` stage (`scripts/public`) fails on a path of your own machine, a link to
something private, or a name on a private list kept outside the repository, in the tree
and in each commit you have not pushed. Without that list it checks paths and links. It
also fails on an issue's number written in a file (`#123`, "issue 123"): a comment or a
doc says what was decided and why, not where it was discussed.

## Windows

**Windows is early.** The engine has been run there by hand, as an experiment; the test suite
is not known to pass there. What is below was found by reading and by checking and linting the
workspace from a Mac for `x86_64-pc-windows-gnu`. It needs, on an x64 PC:

- Visual Studio 2022 17.9 or later, or its Build Tools, with "Desktop development with C++"
  (the compiler and a Windows SDK);
- Rust by [rustup](https://rustup.rs) with its default host, `x86_64-pc-windows-msvc`, and
  Git for Windows;
- Python 3 that answers to `python3`, which three tests of the scripts start;
- a checkout in a short folder (`C:\coldwave`): the build's own paths are long and Microsoft's
  compiler stops at 260 characters;
- for the tests that draw, nothing more: wgpu takes the card's driver, or with no card
  Windows' software Direct3D 12 adapter.

One command, in PowerShell, builds `frost` and the player and runs every test:

    cargo test --workspace --no-fail-fast

`.github/workflows/windows.yml` runs the same on GitHub's machine and keeps the logs; it
starts by hand only, each minute is paid for, and it has not been started.

Not there yet, or left out there:

- a build with `dotnet`, `csharp` or `fusion-native` does not link: the .NET host and Fusion's
  machine code are opened by `dlopen`, which Windows does not have;
- the relay (`relay`) refuses to make its secrets, which it reads from `/dev/urandom`;
- `frost export android` and `ios`; a download, and with it `frost update` and the part `csharp`;
- the tests that fake a program as a shell script (the doctor's machine, the iPhone's tools,
  the installer, the site's facts) and those of a download are not built there, so what
  they hold is held on macOS and Linux alone.

Kept pictures come from Apple's GPUs, so some shots may differ by a few pixels, as on Linux.
A checksum that differs is a fault: report the game and the step.

## Sign-off

There is no contributor licence agreement. Sign off each commit with `git commit -s`: a
contribution comes in under the Coldwave License (`LICENSE`, its section 5), the licence
of the rest of the engine.
