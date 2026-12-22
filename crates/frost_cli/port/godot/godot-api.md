# GDScript to Coldwave Luau

Every Coldwave name below is in `frost reference` (check one with `frost reference CALL`).
A script is one file in `scripts`; `on_scene(name)` builds, `step(dt)` runs 60 times a
second; what the game remembers is in `state`.

| Godot | Coldwave Luau |
| --- | --- |
| `extends CharacterBody2D` script on a node | a script that finds its things: `find("Player")`, or `each("Player")` for every thing with the script's component |
| `@export var speed` | `get(player, "Player", "speed")` (the converter declared the component) |
| `_ready()` | `on_scene(name)` |
| `_process(delta)`, `_physics_process(delta)` | `step(dt)` (fixed 1/60; physics steps before scripts) |
| `position`, `global_position` | `get/set(e, "Transform", "x")`, y up (Godot's y is down: negate); `placed(e)` for the world place |
| `rotation` | `Rotation.angle` in degrees, anticlockwise (`-rad2deg(rotation)`) |
| `velocity` + `move_and_slide()` | a `Mover`: `set(e, "Mover", "vx", v)`, `vy`; read `get(e, "Mover", "grounded")` for `is_on_floor()`; gravity is the script's own |
| RigidBody2D `linear_velocity`, `apply_impulse` | `Body.vx`/`vy`, `physics.impulse(e, x, y)` |
| `Area2D.body_entered` signal | `for _, ev in events("sensor_enter") do` (`ev.entity` the area, `ev.other` the body) |
| `body_entered` on a RigidBody2D | `events("contact_enter")` |
| `signal hit` / `emit_signal("hit", x)` / `connect` | `send("hit", thing, x)` and `events("hit")` in the other script |
| `RayCast2D`, `intersect_ray` | `physics.linecast(x1, y1, x2, y2, mask)` |
| `Input.is_action_pressed("jump")` | `input.held("jump")` |
| `Input.is_action_just_pressed` | `input.just_pressed("jump")` |
| `Input.get_axis("left", "right")` | `input.get("right") - input.get("left")` |
| `get_global_mouse_position()` | the `[input] pointer` actions (-1 to 1 across the frame) |
| `preload("res://coin.tscn").instantiate()` + `add_child` | `spawn("Transform", "Sprite", { name = "coin7", ... })` with the fields the converter wrote for coin.tscn |
| `queue_free()` | `despawn(e)` (its children go too) |
| `visible = false` | `set(e, "Opacity", "alpha", 0)` (the thing needs `Opacity`) |
| `add_to_group("enemies")`, `is_in_group` | `Tags = { list = "enemies" }`; or a component of its own, found with `each` |
| `get_tree().change_scene_to_file("res://l2.tscn")` | `scene.load("level2.toml")` |
| `Timer`, `await get_tree().create_timer(1).timeout` | a countdown in `state`, less `dt` each step |
| `Tween` (`create_tween().tween_property`) | `tween(e, "Transform", "x", to, seconds, { ease = "out_quad" })` |
| `AnimationPlayer.play("run")` | sprites: change `Sprite.src_x` in `step`; models: `set(e, "Pose", "clip", "run")` |
| `AnimatedSprite2D.play()` | `src_x`/`src_y` frames in `step` (the converter placed the first frame) |
| `GPUParticles2D.emitting = true` | `emit(e, count)` (`frost reference particles`) |
| `AudioStreamPlayer.play()` | `sound.play("sfx/hit.wav")`; music: `music.play` |
| `randf()`, `randi_range(a, b)` | `math.random()`, `math.random(a, b)` (seeded by the project's `seed`) |
| `ConfigFile`, `FileAccess` saves | `save.get("slot")`, `save.set("slot", table)` |
| a `Resource` (.tres) of numbers | a TOML file in `data`, read with `data("levels/one.toml")` |
| Autoload singleton | a library (`libraries`, `library("lib/game.luau")`) plus `state` in one script |
| `print()` | `print()` |
| `get_viewport_rect().size` | `frame.size()` |
| `TileMap.set_cell` | `set(map, "Tilemap", "rows", text)` (`frost reference tilemaps`) |
| `Control` UI, `Button.pressed` | UI nodes (`frost reference ui`) |

No counterpart today (mark such rows `blocked:` with the gap after a `frost reference
--search`): custom shaders (`ShaderMaterial`), 2D lights and occluders, navigation
meshes, `Path2D` following (write the points as data), skeletons for 2D.
