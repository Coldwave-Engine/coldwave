-- The Coldwave script API as types, for an editor's Luau language server (luau-lsp).
-- Written by `frost reference --types`: do not edit it; make it again when the game's
-- components or libraries change. `step(dt)`, `on_scene(name)` and `on_restore()` are
-- the script's own to define. The names `ComponentName`, `Parts` and `Ease`, and `get`, `set`, `each`,
-- `spawn` and `library`, are declared further down, from what this game has.
-- A comment that starts with three dashes is what the language server shows for the
-- declaration under it.

--- An entity is a number: keep it, compare it, use it as a key.
export type Entity = number
--- What an event carries. A number was sent as a 32-bit float.
export type Sent = number | boolean | string
--- A queued event. `other` is the second entity of an event between two: a contact, a
--- sensor visit.
export type Event = { entity: Entity?, other: Entity?, value: Sent? }
--- What `physics.linecast`, `physics.raycast` or `physics.cast` met: where, the surface's direction there, and how
--- far along the line (or the move) that is.
export type RayHit = { entity: Entity, x: number, y: number, nx: number, ny: number, fraction: number }
--- What `physics.linecast` or `physics.cast` met in a 3D game: as `RayHit`, with `z` and `nz`.
export type RayHit3d = {
    entity: Entity, x: number, y: number, z: number, nx: number, ny: number, nz: number, fraction: number,
}
--- One wheel of a 3D game's `Vehicle`, as `physics.wheels` answers: its middle, its turn
--- as a quaternion, and whether it is on something.
export type Wheel = {
    x: number, y: number, z: number,
    qx: number, qy: number, qz: number, qw: number,
    touching: boolean,
}
--- A 3D game's joint as the last step left it, as `physics.joint` answers: `at` a hinge's
--- angle in degrees (counting whole turns for one with no limits) or a slider's travel,
--- `rate` its speed, `effort` its motor's turning force or force, `limit` -1 at `min`, 1 at
--- `max`, 0 between, and `fx`, `fy`, `fz` the force holding the body at the joint's point.
export type JointState = {
    kind: string, at: number, rate: number, effort: number, limit: number,
    fx: number, fy: number, fz: number,
}
--- What `tween` takes last: the easing, where to start from (left out: where the field
--- is), whether to go round again, and an event to send when it ends.
export type TweenOptions = { ease: Ease?, from: number?, loop: ("restart" | "pingpong")?, done: string? }

--- The script's own table: it survives a reload and is saved with the world.
declare state: { [string]: any }

--- Read-only information about the world.
declare world: {
    --- Last completed world checksum: step N-1 during step N; at step 0, the loaded
    --- world before any step (before initial on_scene while it runs). 16 lowercase hex digits.
    checksum: () -> string,
}

--- Says which numbers the script keeps in `state` are things: paths of keys with a dot
--- between, `*` for any key. At the script's top level only.
declare function keeps_things(paths: { string }): ()
--- The entity that has that name, from the scene file or from `spawn`, or nil when
--- there is none or it was despawned.
declare function find(name: string): Entity?
--- Whether the entity has the component. False for an entity that is gone.
declare function has(entity: Entity, component: ComponentName): boolean
--- Removes an entity. Returns false if it was already gone.
declare function despawn(entity: Entity): boolean
--- Lets n of a thing's specks go, as its `Emitter` says they look: one `Burst`, returned.
declare function emit(entity: Entity, n: number): Entity
--- Queues a world event. A number is sent as a 32-bit float.
declare function send(event: string, entity: Entity?, value: Sent?)
--- The queued events of that name.
declare function events(event: string): { Event }
--- Takes one number field of an entity from what it is to `to` over `seconds`, a little
--- each step, and returns the tween: an entity, `despawn` it to stop.
declare function tween(entity: Entity, component: ComponentName, field: string, to: number, seconds: number, options: TweenOptions?): Entity
--- Sends a plain event once `seconds` have passed, about `entity` when given, and again
--- each `seconds` with `loop`. Returns the timer: an entity, `despawn` it to stop.
declare function timer(seconds: number, event: string, entity: Entity?, options: { loop: boolean? }?): Entity
--- Plays a clip: a 2D `Clip` from its first frame, or a 3D `Pose`, eased in over `fade`.
declare function play(entity: Entity, clip: string, options: { fade: number? }?): ()
--- The entities whose `Tags` list holds that word.
declare function tagged(tag: string): { Entity }
--- Writes its values as one line to standard error, for the author.
declare function print(...: any)
--- A data file of the project, as a new plain table.
declare function data(name: string): { [any]: any }
--- In a 3D game: writes where an entity is and how it is turned, in one call.
declare function place(entity: Entity, x: number, y: number, z: number, qx: number, qy: number, qz: number, qw: number)
--- Where an entity is in the world, its place composed with its parents': x, y and its
--- angle in 2D; x, y, z and its turn's qx, qy, qz, qw in 3D.
declare function placed(entity: Entity): ...number
--- A named model joint's world position and quaternion, including this step's writes.
declare function bone(entity: Entity, joint: string): (number, number, number, number, number, number, number)
--- World/pointer conversion with the live 3D camera and frame aspect.
declare screen: {
    --- Pointer x/y (-1 to 1, y down) and signed forward depth; no clipping.
    project: (camera: Entity, x: number, y: number, z: number) -> (number, number, number),
    --- World origin x/y/z at the camera, then unit direction dx/dy/dz.
    ray: (camera: Entity, x: number, y: number) -> (number, number, number, number, number, number),
}

--- Turns for a 3D game, as quaternions of four numbers, the same bits everywhere.
declare quat: {
    --- The quaternion of a turn in degrees: yaw about y, then pitch about x, then roll about z.
    turn: (yaw: number, pitch: number, roll: number) -> (number, number, number, number),
    --- The turn that points a thing's front (+z) along a direction, keeping it upright.
    look: (x: number, y: number, z: number) -> (number, number, number, number),
    --- Turning by `b`, then by `a`, as one turn.
    mul: (ax: number, ay: number, az: number, aw: number, bx: number, by: number, bz: number, bw: number) -> (number, number, number, number),
    --- The turn `t` of the way from `a` to `b`, the short way, at an even speed.
    slerp: (ax: number, ay: number, az: number, aw: number, bx: number, by: number, bz: number, bw: number, t: number) -> (number, number, number, number),
    --- The vector `x, y, z` turned by a quaternion.
    rotate: (qx: number, qy: number, qz: number, qw: number, x: number, y: number, z: number) -> (number, number, number),
}

--- What the players do this step, by the action names of the project file.
declare input: {
    --- A player's value for an action this step. Players count from 0; left out, 0.
    get: (action: string, player: number?) -> number,
    --- Whether a player holds a button action.
    held: (action: string, player: number?) -> boolean,
    --- True only on the step a button action goes down: held now, not the step before.
    just_pressed: (action: string, player: number?) -> boolean,
    --- True only on the step a button action is let go.
    just_released: (action: string, player: number?) -> boolean,
    --- Bound labels for the player's last-used device (player defaults to 0).
    keys: (action: string, player: number?) -> {string},
    --- Asks for a player's pointer to be captured, or let go with `false`.
    capture: (player: number, on: boolean?) -> (),
    --- Whether the device holds the player's pointer captured, as recorded.
    captured: (player: number) -> boolean,
    --- Whether a person plays the player: false for an online seat nobody has.
    person: (player: number) -> boolean,
}
--- A scene-owned loop identity; keep it in state for restores.
export type SoundLoop = {
    --- Changes supplied fields without restarting; at is evaluated now.
    set: (self: SoundLoop, options: { volume: number?, pitch: number?, pan: number?, at: Entity?, cutoff: number? }) -> (),
    --- Stops this loop; repeated stops and updates after stopping do nothing.
    stop: (self: SoundLoop) -> (),
}
--- Sounds, by the names of the project's sound files.
declare sound: {
    --- A scene-owned loop; keep the handle in state. Updates do not restart it.
    loop: (name: string, options: { volume: number?, pitch: number?, pan: number?, at: Entity?, times: number?, cutoff: number?, player: number? }?) -> SoundLoop,
    --- Plays a sound once. The table and its keys are optional. `vary = 0.1` draws the
    --- pitch within a tenth of `pitch`, from `math.random`'s source. `at = entity` or `x`
    --- puts it left or right, by that world x against the camera when asked. `player = 1`
    --- is heard by that player alone.
    play: (name: string, options: { volume: number?, pitch: number?, vary: number?, at: Entity?, x: number?, near: number?, far: number?, player: number? }?) -> (),
    --- Sets the gain of everything that is heard, 0 to 1.
    volume: (level: number) -> (),
    --- Sets the gain of one-shots and loops, 0 to 1; music has its own gain.
    effects: (level: number) -> (),
    --- Sums everything that is heard to one channel (true), the same in both ears, or
    --- leaves left and right as they are mixed (false, as a game starts).
    mono: (on: boolean) -> (),
}
--- A buzz in the player's hand: felt on a phone, nothing elsewhere.
declare haptic: {
    --- Asks for one buzz of a kind. In an app the phone says how strong and how long it is,
    --- and nothing is felt where the player turned haptics off there; on a page it is a
    --- short vibration. Of several in one step the strongest is felt, the last of these.
    --- `player = 1` is felt by that player alone.
    play: (kind: "light" | "medium" | "heavy" | "success" | "warning" | "error", options: { player: number? }?) -> (),
    --- Whether the game's haptics are on, as a game starts. Given true or false, turns
    --- them on or off first: while they are off, `play` asks for nothing.
    on: (on: boolean?) -> boolean,
}
--- The network, as a game's own menu sees it before the game plays with others. Once it
--- does, every call here but `window` is refused (E0544): each peer would be told something else.
declare net: {
    --- Asks to host a game: in a new room of the project's `[net] relay`, or on `address`
    --- (IP:PORT), the project's `[net] address` or a free port. Done after the step;
    --- `state()` says how it went.
    host: (address: string?) -> (),
    --- Asks to join the room of this code (`"K7MX2Q"`) or the host at IP:PORT. With none:
    --- any room of this game with a free seat, a new one when there is none, or the
    --- project's `[net] address`.
    join: (address: string?) -> (),
    --- Stops hosting or joining.
    cancel: () -> (),
    --- Where this machine stands: `phase` is "off", "alone", "hosting", "joining" or
    --- "playing"; `words` what the window's title says; `room` the code others join by;
    --- `invited` the room whose link opened the game; `refused` the last refusal.
    state: () -> { phase: string, player: number?, players: number, joined: number, address: string?, words: string?, room: string?, invited: string?, refused: { code: string, words: string }? },
    --- The player this machine plays, counted from 0, once known.
    player: () -> number?,
    --- `[net] window`: after this many steps nothing is taken back. While playing too.
    window: () -> number,
}
--- The web page the game runs in. What it says to the game is read with `events("page")`.
declare page: {
    --- Tells the page a name and a plain value, once, when the step is certain: its script
    --- hears it with `frost.on(name, ...)`. `player = 1`: that player's page alone. Nothing
    --- without a page and in a replay.
    say: (name: string, said: any?, options: { player: number? }?) -> (),
}
--- The one music track.
declare music: {
    --- Plays a sound over and over as the music track, from its start, in place of the
    --- track before.
    play: (name: string, options: { volume: number?, crossfade: number? }?) -> (),
    --- Stops the music track, fading it out evenly over `seconds` (left out, or held:
    --- at once).
    stop: (seconds: number?) -> (),
    --- Holds the music track where it is. Sounds play on.
    pause: () -> (),
    --- Lets a held music track go on from where it was.
    resume: () -> (),
    --- Moves the music's own volume, 0 to 1, to `level` evenly over `seconds` (left
    --- out: at once). It holds for the next track too.
    volume: (level: number, seconds: number?) -> (),
}
--- Questions to the physics, and pushes. A game without physics fails these calls.
declare physics: {
    --- The first collider a line from one point to another meets, or nil. In a 3D game
    --- each point is x, y and z.
    linecast: ((x1: number, y1: number, x2: number, y2: number, mask: number?, ignore: Entity?) -> RayHit?)
        & ((x1: number, y1: number, z1: number, x2: number, y2: number, z2: number, mask: number?, ignore: Entity?) -> RayHit3d?),
    --- The first collider a ray from a point along a direction meets within `distance`, or nil.
    raycast: ((x: number, y: number, dx: number, dy: number, distance: number, mask: number?, ignore: Entity?) -> RayHit?)
        & ((x: number, y: number, z: number, dx: number, dy: number, dz: number, distance: number, mask: number?, ignore: Entity?) -> RayHit3d?)
        & ((origin: vector, direction: vector, distance: number, mask: number?, ignore: Entity?) -> RayHit3d?),
    --- `linecast`'s name before: it works for one more release, with a warning (W0314).
    ray: ((x1: number, y1: number, x2: number, y2: number, mask: number?, ignore: Entity?) -> RayHit?)
        & ((x1: number, y1: number, z1: number, x2: number, y2: number, z2: number, mask: number?, ignore: Entity?) -> RayHit3d?),
    --- The first collider a box meets when it is moved by `dx`, `dy`, or nil.
    cast: (x: number, y: number, w: number, h: number, dx: number, dy: number, mask: number?, ignore: Entity?) -> RayHit?,
    --- The entities whose colliders touch a box.
    overlap: (x: number, y: number, w: number, h: number, mask: number?, ignore: Entity?) -> { Entity },
    --- What a mover stands on, or nil.
    ground: (mover: Entity) -> Entity?,
    --- A body's mass, or nil for an entity with no moving body.
    mass: (entity: Entity) -> number?,
    --- In a 3D game, the four wheels of an entity's `Vehicle`, front left first, or nil.
    wheels: (car: Entity) -> { Wheel }?,
    --- In a 3D game, an entity's joint as the last step left it, or nil.
    joint: (entity: Entity) -> JointState?,
    --- Pushes a body at once, at its centre or at a point. False when it has no moving body.
    impulse: (entity: Entity, x: number, y: number, px: number?, py: number?) -> boolean,
    --- Pushes a body for this step, at its centre or at a point. False when it has no moving body.
    force: (entity: Entity, x: number, y: number, px: number?, py: number?) -> boolean,
    --- Holds the physics still, or lets it go on.
    pause: (on: boolean) -> (),
    --- Whether the physics is held still.
    paused: () -> boolean,
}

--- A point of a path, as `nav.path` answers. `z` in a 3D game only.
export type NavPoint = { x: number, y: number, z: number? }

--- Paths round the colliders that never move, found on a grid baked from them.
declare nav: {
    --- Asks for a path between two points and gives the ask's number. In a 3D game each point has three numbers: `(x1, y1, z1, x2, y2, z2)`.
    request: (x1: number, y1: number, x2_or_z1: number, y2_or_x2: number, y2: number?, z2: number?) -> number,
    --- The path asked for and whether it stops short, once; nil while it is not found yet.
    path: (id: number) -> ({ NavPoint }?, boolean?),
    --- Forgets an ask. False when there is none.
    cancel: (id: number) -> boolean,
}

--- The ground under a point of a 3D world, as `ground.at` answers.
export type GroundAt = {
    entity: Entity, height: number, nx: number, ny: number, nz: number, layers: { number },
}

--- The grounds of a 3D world: height fields, each a thing's `Ground`.
declare ground: {
    --- In a 3D game, the ground under `x`, `z`: the lowest thing whose `Ground` is there, or nil.
    at: (x: number, z: number) -> GroundAt?,
}

--- Meshes a 3D game's scripts build, kept in the world by name: what `Mesh.file` names.
declare mesh: {
    --- Builds the mesh `name`, or makes it again: three numbers a corner, three corners a triangle counted from 1, and a normal, a uv and a colour a corner if wanted. No points: removed.
    make: (name: string, parts: { points: { number }, triangles: { number }, normals: { number }?, uvs: { number }?, colors: { number }? }) -> (),
    --- New places, and normals if given, for the corners of the mesh `name`, as many as it has.
    rewrite: (name: string, points: { number }, normals: { number }?) -> (),
}

--- What the game keeps from one run to the next: named slots, each one table.
declare save: {
    --- The table kept in a slot, or nil when nothing is.
    get: (slot: string) -> { [string]: any }?,
    --- Keeps a table in a slot, in place of what was there.
    set: (slot: string, data: { [string]: any }) -> (),
    --- Forgets a slot.
    delete: (slot: string) -> (),
    --- The names of the slots that hold something, in order.
    slots: () -> { string },
}
--- The interface.
declare ui: {
    --- Width and height in design units; omit style for the built-in font.
    measure: (text: string, style: string?) -> (number, number),
    --- Gives a node the focus, if it can be used now.
    focus: (node: Entity) -> (),
    --- The node that has the focus, as the interface keeps it; nil when none has.
    focused: () -> Entity?,
}
--- The frame.
declare frame: {
    --- Its width and its height: the project's `[window] size`.
    size: () -> (number, number),
    --- How far in from its left, right, top and bottom its safe part begins: 0 on a desktop.
    safe: () -> (number, number, number, number),
    --- The colour behind everything from now on, 0xRRGGBB.
    background: (colour: number) -> (),
    --- The most pictures drawn a second: given one, asks for it (1 to 240; 0: as many as the display shows). Returns what the game asks now.
    fps: (fps: number?) -> number,
    --- How large a 3D scene is drawn, of the frame each way: given one, asks for it (0.5 to 1). Returns what the game asks now.
    scale: (scale: number?) -> number,
    --- The quality tier the game is drawn in, of the project file's `[tiers]`: given a name, asks for all that tier writes. Returns the tier's name, nil while the game is drawn as its file is written.
    tier: (name: string?) -> string?,
}

--- The numbers of the project file's `[tuning]` table, by name. Read-only.
declare tuning: { [string]: number }
--- The scene the game is in.
declare scene: {
    --- Replaces every entity with those of a scene, once this step is over.
    load: (name: string) -> (),
    --- The name of the scene the game is in, as the project file writes it.
    name: () -> string,
}


--- Cell residency on the project's grid; world coordinates (x/y in 2D, x/z in 3D).
declare stream: {
    --- Whether this position's cell is fully resident; false without a grid.
    loaded: (x: number, z: number) -> boolean,
    --- Hold a cell at the next boundary, or release it with false; defaults to true.
    hold: (x: number, z: number, on: boolean?) -> (),
}
