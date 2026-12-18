# Working on this game

A Godot 4.5 project in GDScript. `godot` is the engine's program; run it headless (no window).

- Check that the project loads (script errors are printed): `godot --headless --path . --quit`
- Play it with no window for N frames, at 60 a second like the game's physics:
  `godot --headless --path . --fixed-fps 60 --quit-after N`
- Run a test or a script of your own against the game: a GDScript file that
  `extends SceneTree`, run with `godot --headless --path . --fixed-fps 60 --script FILE.gd`.
  It can instance `res://main.tscn` under `root`, drive input (`Input.action_press`,
  `Input.parse_input_event`), read nodes, `print` what it sees and `quit()`.
- The class reference: one XML file a class in the engine's folder, under `reference/doc/classes/`.
