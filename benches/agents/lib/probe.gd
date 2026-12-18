extends SceneTree
## The Godot adapter of the agent bench's probes (benches/agents/lib/probe.py says what a
## probe is). Run as:
##   godot --headless --fixed-fps 60 --path PROJECT --script probe.gd -- PROBE.json
## It loads the project's main scene, holds each segment's input for its steps (one
## physics tick a frame: `--fixed-fps 60` and the project's 60 ticks a second), and prints
## one JSON line a reading: before the first step and after each. Positions are given with
## y up (540 - global_position.y for 2D), as Hop's numbers are.
##
## A reading after step N is taken at the start of tick N + 1, before any node's
## `_physics_process` and after the physics server has reported what step N's moves
## touched (an Area2D's `body_entered` is emitted then, as in a game played live), so
## it sees what the game shows after step N. The input of step N + 1 is given after
## tick N, in the idle frame between the two, where a player's key presses arrive.
##
## Names: `NAME.x`/`NAME.y`/`NAME.z` read the node named NAME anywhere under the main
## scene (3D: global_position, y already up); `state:KEY` reads the main scene's script
## property KEY; `exists:NAME` whether that node is in the tree; `texts` every visible
## Label's and RichTextLabel's text. An axis action `move_x` with value v is pressed as
## itself when the project has it, else as `move_left`/`move_right` (with the same suffix:
## `move_x2` is `move_left2`/`move_right2`; `move_z` is `move_forward`/`move_back`).
## A segment that names `keys` (["Right", "Space"]) in place of `input` presses those keys
## as key events (a key by its name, `OS.find_keycode_from_string`), and the game's own
## input map makes of them what it makes of a player's.
##
## With `--main-pack GAME.pck` in place of `--path`, the same script plays what an export
## wrote: the pack's project settings and main scene.

var probe: Dictionary
var root_scene: Node
var total := 0
var step := 0
var ticks := 0
var sent := 0 ## the step whose input is held
var held := {}
var keys_down := {}


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	probe = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
	for seg in probe["segments"]:
		total += int(seg["steps"])
	var main_path: String = ProjectSettings.get_setting("application/run/main_scene")
	var packed = load(main_path) if main_path != "" else null
	if packed == null:
		printerr("the main scene does not load: " + main_path)
		quit(1)
		return
	Input.use_accumulated_input = false
	root_scene = packed.instantiate()
	root.add_child(root_scene)
	for name in probe.get("place", {}):
		var node := find(name)
		var at: Dictionary = probe["place"][name]
		if node is Node2D:
			if at.has("x"):
				node.global_position.x = at["x"]
			if at.has("y"):
				node.global_position.y = 540.0 - at["y"]
		elif node is Node3D:
			for k in at:
				node.global_position[k] = at[k]
	if not _hold(_input_at(0)):
		quit(1)


func find(name: String) -> Node:
	return root_scene.find_child(name, true, false)


func _physics_process(_delta: float) -> bool:
	if root_scene == null:
		return true
	if ticks > 0:
		step += 1
	_print_reading()
	if step >= total:
		return true
	if sent != step:
		printerr("the probe lost a step: two physics ticks in one frame")
		quit(1)
		return true
	ticks += 1
	return false


## Between ticks, as a player's keys arrive: the input of the next step. Godot counts an
## action pressed during a physics tick as just pressed in the tick after it, so the
## input is given here, outside the tick, and is the next tick's from its start.
func _process(_delta: float) -> bool:
	if root_scene == null or ticks >= total:
		return false
	if not _hold(_input_at(ticks)):
		quit(1)
		return true
	sent = ticks
	return false


## The segment step `at` (from 0) falls in.
func _segment_at(at: int) -> Dictionary:
	var start := 0
	for seg in probe["segments"]:
		if at < start + int(seg["steps"]):
			return seg
		start += int(seg["steps"])
	return {}


## The input of the segment step `at` falls in: its actions, or `{"keys": [...]}`.
func _input_at(at: int) -> Dictionary:
	var seg := _segment_at(at)
	if seg.has("keys"):
		return {"keys": seg["keys"]}
	return seg.get("input", {})


## Presses what the input names and releases what it no longer names; an action held
## from one segment into the next stays held (no new press), as in the Coldwave adapter.
func _hold(input: Dictionary) -> bool:
	if input.has("keys"):
		return _press(input["keys"])
	if not keys_down.is_empty():
		_press([])
	var want := {}
	for action in input:
		var v: float = input[action]
		if v == 0:
			continue
		var name: String = action
		if not InputMap.has_action(action):
			var pair := _pair(action)
			if pair.is_empty() or not InputMap.has_action(pair[0 if v < 0 else 1]):
				printerr("this game has no input action named " + action)
				return false
			name = pair[0 if v < 0 else 1]
		want[name] = abs(v)
	for name in held.keys():
		if not want.has(name):
			_send(name, false, 0.0)
	for name in want:
		if not held.has(name):
			_send(name, true, want[name])
	held = want
	return true


## An action pressed or released as an event, so that a game which reads its input in
## `_input` or `_unhandled_input` sees it as well as one that asks `Input`. With input
## accumulation off the event is handled at once, in this tick.
func _send(action: String, pressed: bool, strength: float) -> void:
	var event := InputEventAction.new()
	event.action = action
	event.pressed = pressed
	event.strength = strength
	Input.parse_input_event(event)


## Holds these keys and no others, each pressed or released as a key event.
func _press(names: Array) -> bool:
	var want := {}
	for name in names:
		var code := OS.find_keycode_from_string(name)
		if code == KEY_NONE:
			printerr("no key is named " + str(name))
			return false
		want[code] = true
	for code in keys_down.keys():
		if not want.has(code):
			_key(code, false)
	for code in want:
		if not keys_down.has(code):
			_key(code, true)
	keys_down = want
	return true


func _key(code: int, pressed: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code as Key
	event.physical_keycode = code as Key
	event.pressed = pressed
	Input.parse_input_event(event)


func _pair(action: String) -> Array:
	for axis in [["move_x", "move_left", "move_right"], ["move_z", "move_forward", "move_back"]]:
		if action.begins_with(axis[0]):
			var suffix := action.substr(axis[0].length())
			return [axis[1] + suffix, axis[2] + suffix]
	return []


func _print_reading() -> void:
	var out := {"step": step}
	var every: Dictionary = probe.get("every", {})
	for name in probe["read"]:
		if every.has(name) and step % int(every[name]) != 0 and step != total:
			continue  ## read only every N steps, and at the first and the last (probe.py's `wanted`)
		out[name] = _read(name)
	print(JSON.stringify(out, "", false, true))


func _read(name: String) -> Variant:
	if name == "texts":
		var texts := []
		for node in root_scene.find_children("*", "Label", true, false) + root_scene.find_children("*", "RichTextLabel", true, false):
			if node.is_visible_in_tree() and not node.is_queued_for_deletion():
				texts.append(node.text)
		return texts
	if name.begins_with("state:"):
		return root_scene.get(name.substr(6))
	if name.begins_with("exists:"):
		var n := find(name.substr(7))
		return n != null and not n.is_queued_for_deletion()
	var parts := name.rsplit(".", true, 1)
	var node := find(parts[0])
	if node == null or node.is_queued_for_deletion():
		return null
	if node is Node2D:
		var at: Vector2 = node.global_position
		return at.x if parts[1] == "x" else 540.0 - at.y
	if node is Node3D:
		return node.global_position[parts[1]]
	return null
