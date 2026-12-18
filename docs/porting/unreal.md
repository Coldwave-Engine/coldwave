# Porting a Unreal game to Coldwave

An agent skill does the port with you, in Claude Code or Codex, inside your Unreal
project. It aims at a whole, verified port and tells you plainly how far it got. Expect
the mechanical part (scenes, art, input, physics setup) to take minutes; the scripts
take as long as rewriting them takes, which the skill does one at a time and proves
as it goes.

## Start

Install `frost` ([Install](https://coldwave.sh/start/install)), then in your Unreal project:

```sh
frost skills --port                     # Claude Code: .claude/skills/port-from-*
frost skills --port --out .agents/skills  # Codex
```

Ask: "port this game to Coldwave". The skill works in a new folder beside your project
and never writes inside it, never builds or runs your Unreal project unless you ask,
and never opens files that hold keys or credentials.

## What happens

1. **Inventory.** Every scene, Blueprint, script, input action, physics setup, sound, UI
   screen and behaviour of your game becomes a row of `PORT-STATUS.md`, with how it will
   be proven. The plan goes in `PORT-PLAN.md`.
2. **Mechanical conversion.** Unreal keeps levels and Blueprints in binary files, which the skill does not parse. You export each level as glTF from the editor; `gltf_scene.py` turns it into a scene (the level as one model, its lights and cameras, and a named marker for each empty actor). Your input mappings in Config/DefaultInput.ini convert with `unreal_input.py`; models go through glTF.
3. **Scripts.** C++ and Blueprints are rewritten in C#, from the source and from the graphs you show it, with a mapping of Unreal calls (`Tick` to `Step`, overlaps to sensor events, `SpawnActor` to `World.Spawn`).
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

## What to expect from Unreal

An Unreal port is mostly a rebuild: the skill measures it row by row rather than converting it. Coldwave's renderer draws lit glTF with shadows, sky and fog; Lumen, Nanite, material graphs and Chaos have no counterpart, and the report says what look was given up.
