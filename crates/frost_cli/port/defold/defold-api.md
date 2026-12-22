# Defold Lua to Coldwave Luau

Every Coldwave name below is in `frost reference` (check one with `frost reference CALL`).

| Defold | Coldwave Luau |
| --- | --- |
| `go.property("speed", 90)` | the script's component (`[components]`): `get(e, "Hero", "speed")` |
| `init(self)` | `on_scene(name)` |
| `update(self, dt)`, `fixed_update` | `step(dt)` (fixed 1/60; physics steps before scripts) |
| `self.x = ...` | a field of the thing's component, or `state` (never a plain `local`) |
| `go.get_position()` / `go.set_position(p)` | `get(e, "Transform", "x")` / `set(e, "Transform", "x", v)`; `placed(e)` in the world |
| `go.get_rotation()` | `Rotation.angle`, degrees anticlockwise |
| `go.animate(".", "position.x", ..., d)` | `tween(e, "Transform", "x", to, d, { ease = "out_quad" })` |
| `go.get_id("hero")`, `"/hero"` | `find("hero")` (a collection instance's object is `"coins/coin1"`) |
| `factory.create("#f", pos)` | `spawn("Transform", "Sprite", { name = "coin7", ... })` with the fields the converter wrote for the .go |
| `go.delete(id)` | `despawn(e)` |
| `msg.post(url, "hit", {...})` / `on_message` | `send("hit", e, value)` and `for _, ev in events("hit") do` |
| `trigger_response` (enter / exit) | `events("sensor_enter")` / `"sensor_exit"`: `ev.entity` the trigger, `ev.other` the visitor |
| `collision_response`, `contact_point_response` | `events("contact_enter")` |
| kinematic object moved by the script | `Body.vx`/`vy` of a kinematic body; a character that resolves its own collisions: a `Mover` |
| `physics.raycast(from, to, groups)` | `physics.linecast(x1, y1, x2, y2, mask)` |
| `on_input(self, action_id, action)` | `input.held("left")` and `input.get("left")` each step; `action.pressed`: `input.just_pressed("left")` |
| `msg.post(".", "acquire_input_focus")` | nothing: every script reads input |
| `action.x`, `action.y` of a touch | the `[input] pointer` actions (-1 to 1); thumbs: `[input] fingers` |
| `sprite.play_flipbook("#sprite", "run")` | `set(e, "Sprite", "image", ...)` or `src_x` frames in `step` |
| `label.set_text("#label", s)` | `set(e, "Text", "text", s)` |
| `sound.play("#sfx")` | `sound.play("sounds/hit.wav")` (the path the converter listed in `sounds`) |
| `particlefx.play("#fx")` | `emit(e, count)` (`frost reference particles`) |
| `msg.post("#proxy", "load")` collection proxy | `scene.load("level2.toml")` |
| `timer.delay(1, false, fn)` | a countdown in `state` |
| `math.random`, `math.randomseed` | `math.random` (seeded by the project's `seed`; do not reseed) |
| `vmath.vector3(x, y, z)`, `vmath.length` | numbers: x and y apart; `math.sqrt(x * x + y * y)` |
| `hash("left")` | the string `"left"` |
| `sys.save` / `sys.load` | `save.set("slot", t)` / `save.get("slot")` |
| `require "main.util"` | a library: `libraries = ["main/util.luau"]`, `library("main/util.luau")` |
| `.gui` and `gui.*` | UI nodes (`frost reference ui`) |
| `pprint`, `print` | `print` |

No counterpart today (mark such rows `blocked:` after a `frost reference --search`):
render scripts and custom materials (Coldwave has `[render]` passes), Spine, native
extensions, `go.property` of a vector or URL (split it into numbers or a name).
