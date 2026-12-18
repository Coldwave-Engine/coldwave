# Porting a Defold game to Coldwave

An agent skill does the port with you, in Claude Code or Codex, inside your Defold
project. It aims at a whole, verified port and tells you plainly how far it got. Expect
the mechanical part (scenes, art, input, physics setup) to take minutes; the scripts
take as long as rewriting them takes, which the skill does one at a time and proves
as it goes.

## Start

Install `frost` ([Install](https://coldwave.sh/start/install)), then in your Defold project:

```sh
frost skills --port                     # Claude Code: .claude/skills/port-from-*
frost skills --port --out .agents/skills  # Codex
```

Ask: "port this game to Coldwave". The skill works in a new folder beside your project
and never writes inside it, never builds or runs your Defold project unless you ask,
and never opens files that hold keys or credentials.

## What happens

1. **Inventory.** Every scene, game object, script, input action, physics setup, sound, UI
   screen and behaviour of your game becomes a row of `PORT-STATUS.md`, with how it will
   be proven. The plan goes in `PORT-PLAN.md`.
2. **Mechanical conversion.** `defold_scene.py` reads collections and game objects (embedded ones too, children and collection instances): places, sprites from atlases and tile sources, labels, collision objects (bodies, statics, triggers, groups and masks), tilemaps as Coldwave tilemaps with their collision, sound components and each script's `go.property` values. It reads the input binding, display size, clear colour and gravity from game.project.
3. **Scripts.** Defold's Lua becomes Luau, the closest language: most lines stay, engine calls are swapped (`go.set_position` to `set`, `msg.post` to events, `factory.create` to `spawn`, `on_input` to `input.held`).
4. **The loop.** For each row: convert or port it, `frost check` until clean, then prove it:
   a recorded run with golden shots (`frost test`), or a behaviour test written from your
   original code that plays a recording and checks what the script keeps. A row is
   verified only with the check that proves it, named in the table. Failures go back
   into the loop with the exact error.
5. **The report.** `PORT-REPORT.md`: what converted automatically, what was ported by
   hand, what is missing, and the next step for each remaining row.

`PORT-STATUS.md` is the skill's memory: stop at any time, and a new session resumes
at the next row.

## What "done" means

The skill says the port is complete only when every row is verified (or skipped for a
stated reason, such as an editor-only tool) and a final pass is clean: `frost check`,
every recording under `frost test`, every behaviour test, and a long headless play. Until
then it says "NOT COMPLETE: N of M rows verified" and lists what is left. Something
Coldwave cannot do yet stays in the table as `blocked:` with the missing engine feature
named, and the port is not called complete.

## What to expect from Defold

Defold games convert well. GUI scenes, flipbook animation, particle effects, render scripts and native extensions are ported by hand or blocked, each a row. Our test project reached 11 of 11 rows verified or skipped.
