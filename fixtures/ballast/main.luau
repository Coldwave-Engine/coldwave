-- Ballast: the rules. The physics moves everything; this reads the switches, drives the
-- lift, the hatch, the platform and the launcher, walks the hero, goes from room to
-- room, and holds it all still under the pause menu. What must survive a step is in `state`; `state.r` is the room's own and is made
-- again whenever a room starts.

local kit = library("kit.luau")

-- Every sound but the music, at a level where the loudest moment of a game (a crate's
-- thud over the motor and the theme) is still under what can be played. `frost test`
-- warns of a recorded game that goes over. A settings screen would write this from a
-- slider.
sound.effects(0.65)

local ROOMS = { "room1.toml", "room2.toml", "room3.toml" }
-- Where the hero starts in each room, and goes back to after a fall.
local START = { { x = 120, y = 28 }, { x = 36, y = 28 }, { x = 40, y = 28 } }

-- The hero: a jump clears two tiles (32 units) and no more.
local RUN, JUMP, GRAVITY, FASTEST = 80, 300, 1200, 500
local COYOTE, BUFFER = 5, 6 -- steps a jump is still good after a ledge, and before a landing
-- The lift's top goes from the floor (16) to the ledge (96); its centre is 3 lower.
local LIFT_LOW, LIFT_HIGH, LIFT_SPEED, LIFT_WAIT = 13, 93, 40, 60
-- The platform of room 3 goes between these, and waits at each end.
local PLATFORM_LEFT, PLATFORM_RIGHT, PLATFORM_SPEED, PLATFORM_WAIT = 372, 412, 30, 40
-- The launcher: a dart every 90 steps, its lamp lit for the last 24 of them.
local FIRE_EVERY, FIRE_WARN, DART_SPEED = 90, 24, 900

local THINGS = "art/things.png"

local function say(name, text)
    set(find(name), "Text", "text", text)
end

local function show(name, shown)
    set(find(name), "Opacity", "alpha", if shown then 1 else 0)
end

local function place(e, x, y)
    set(e, "Transform", "x", x)
    set(e, "Transform", "y", y)
end

-- A switch's picture: up, or down and lit.
local function lit(switch, down)
    set(switch, "Sprite", "src_y", if down then 8 else 0)
end

-- Specks ------------------------------------------------------------------------------

-- A speck that flies and fades: dust under a boot, sparks off a dart.
local function burst(x, y, count, speed, color)
    for _ = 1, count do
        if #state.bits >= 40 then
            return
        end
        local e = spawn("Speck", { Transform = { x = x, y = y }, Rect = { w = 1, h = 1, color = color, layer = 5 } })
        table.insert(state.bits, {
            e = e,
            x = x,
            y = y,
            vx = (math.random() - 0.5) * 2 * speed,
            vy = math.random() * speed,
            life = 10 + math.random(10),
        })
    end
end

local function specks(dt)
    for at = #state.bits, 1, -1 do
        local bit = state.bits[at]
        bit.life -= 1
        if bit.life <= 0 then
            despawn(bit.e)
            table.remove(state.bits, at)
        else
            bit.vy -= 500 * dt
            bit.x += bit.vx * dt
            bit.y += bit.vy * dt
            place(bit.e, kit.round(bit.x), kit.round(bit.y))
        end
    end
end

-- The look -----------------------------------------------------------------------------
-- What is only seen: sea light falling from the portholes, the lamps' glow, dust in the
-- light, the camera shaken by what lands hard, a red flash on a fall, and the name rising
-- on the title. None of it touches the rules, and none of it calls math.random, which the
-- rules' specks draw from: its scatter is a hash of the step.

local PORTHOLES, LAMPS, MOTES = 3, 2, 12 -- the things in common.toml

local function scatter(n)
    return (n * 2654435761 % 4294967296) / 4294967296
end

-- 0 to 1 and back over `period` steps, eased: a swell with no sine, whose last digits
-- differ between machines (and what is drawn is in the checksum).
local function swell(t, period)
    return kit.ease.in_out(math.abs(t % period / period * 2 - 1))
end

-- A thud to feel: the camera shakes by up to `amount` units, and a fall flashes red.
local function jolt(amount, flash)
    state.look.shake = math.max(state.look.shake, amount)
    state.look.flash = math.max(state.look.flash, flash or 0)
end

local function look()
    local l = state.look
    l.t += 1
    -- The shake dies away; the camera stays on half units, whole pixels of the frame.
    local dx = (scatter(l.t) - 0.5) * 2 * l.shake
    local dy = (scatter(l.t + 7919) - 0.5) * 2 * l.shake
    place(find("camera"), 240 + math.round(dx * 2) / 2, 135 + math.round(dy * 2) / 2)
    l.shake = if l.shake < 0.1 then 0 else l.shake * 0.82
    set(find("flash"), "Opacity", "alpha", l.flash)
    l.flash = math.max(l.flash - 0.04, 0)
    -- The lamps breathe and now and then gutter; the sea light swells slowly.
    for at = 1, LAMPS do
        local gutter = if scatter(l.t // 6 + at * 101) > 0.93 then 0.55 else 1
        set(find("lamp" .. at), "Opacity", "alpha", (0.75 + 0.25 * swell(l.t + at * 50, 150)) * gutter)
    end
    for at = 1, PORTHOLES do
        local alpha = 0.05 + 0.03 * swell(l.t + at * 130, 400)
        set(find("beam" .. at .. "_34"), "Opacity", "alpha", alpha)
        set(find("beam" .. at .. "_14"), "Opacity", "alpha", alpha)
    end
    -- Dust turning in the shafts: each mote lives 240 steps, rising, faded in and out.
    for at = 1, MOTES do
        local t = l.t + at * 97
        local life, n = t % 240, t // 240 * MOTES + at
        local x = 123 + 160 * (at % PORTHOLES) + scatter(n) * 36 + life / 30
        place(find("mote" .. at), math.round(x), math.round(30 + scatter(n + 1) * 110 + life / 12))
        set(find("mote" .. at), "Opacity", "alpha", 0.7 * swell(life, 480))
    end
    -- The title: the name drops in and settles, warm light behind it.
    local title = state.mode == "title"
    local rise = kit.tween(0, 1, l.t / 24, kit.ease.out_back)
    set(find("logo"), "Transform", "y", if title then 350 + (1 - rise) * 40 else 350)
    set(find("logo"), "Opacity", "alpha", if title then math.min(l.t / 12, 1) else 0)
    set(find("halo"), "Opacity", "alpha", if title then 0.35 * math.min(l.t / 24, 1) else 0)
end

-- The screens --------------------------------------------------------------------------

local function screens()
    local title, win = state.mode == "title", state.mode == "win"
    show("shade", state.mode ~= "play")
    -- The title's band is see-through, so the room it starts in reads behind it.
    set(find("plate"), "Opacity", "alpha", if title then 0.72 else 0)
    show("logo", title)
    say("title", if win then "OUT" else "")
    if title then
        say("hint", "JUMP TO START")
        say("small", "ARROWS OR A D: WALK   SPACE: JUMP   DOWN: DROP")
        say("foot", "R: THE ROOM AGAIN   ESCAPE: PAUSE")
    elseif win then
        say("hint", string.format("THREE ROOMS IN %.1f SECONDS", state.steps / 60))
        say("small", if state.falls == 1 then "1 FALL" else string.format("%d FALLS", state.falls))
        say("foot", "JUMP TO PLAY AGAIN")
    else
        say("hint", "")
        say("small", "")
        say("foot", "")
    end
end

-- The pause menu. `physics.pause` holds every body and the hero where they are, with
-- the speed they have, while this script and the menu go on; the menu is nodes in
-- common.toml, and showing the one they are all in shows them all. The pause outlasts
-- `scene.load`, so it is let go before a room is loaded.
local function pause(on)
    state.mode = if on then "pause" else "play"
    physics.pause(on)
    set(find("pause"), "Node", "shown", on)
    screens()
end

-- What the frame's corners say, and what the protocol reads: written every step, and when
-- a room starts, so that nothing ever reads a room's `Game` as its file left it.
local function report()
    local game, r = find("game"), state.r
    local playing = state.mode == "play" or state.mode == "pause"
    say("hud_room", if playing then string.format("ROOM %d OF %d", state.room, #ROOMS) else "")
    say("hud_time", if playing then string.format("%.1f", state.steps / 60) else "")
    set(game, "Game", "mode", state.mode)
    set(game, "Game", "room", state.room)
    set(game, "Game", "steps", state.steps)
    set(game, "Game", "falls", state.falls)
    set(game, "Game", "a", r.on_a > 0)
    set(game, "Game", "b", r.b)
    set(game, "Game", "c", r.c)
end

-- Called when a room is in place: at the start of the game, and after every `scene.load`.
function on_scene(name)
    state.room = table.find(ROOMS, name) or 1
    if state.mode == nil then
        state.mode, state.steps, state.falls = "title", 0, 0
        music.play("sounds/theme.wav", { volume = 0.4 })
    end
    -- A key that is down when a room starts was pressed for something else.
    local jump = input.held("jump")
    state.keys = { jump = jump, start = jump, pause = input.held("pause") }
    state.bits = {}
    -- The hero: which way it faces, steps since it stood, steps a jump has waited, and
    -- how long it has done what it is doing (for its picture).
    state.hero = { face = 1, coyote = 0, buffer = 0, air = 0, time = 0 }
    state.r = {
        -- Room 1. How many things are on the first switch, whether the second has been
        -- trodden, the lift ("low", "up", "high" or "down") and how long it has waited.
        on_a = 0,
        b = false,
        lift = "low",
        waited = 0,
        landed = false,
        -- Room 2. Whether the chain has been let go, and the bridge has come down.
        c = false,
        down = false,
        -- Room 3. Steps to the next dart, the darts in flight, and the platform's way
        -- (1 right, -1 left) and wait.
        fire = FIRE_EVERY,
        darts = {},
        way = 1,
        held = 0,
    }
    state.look = state.look or { shake = 0, flash = 0, t = 0 }
    screens()
    report()
end

-- Room 1 ---------------------------------------------------------------------------------

-- The switches are sensors: the physics says who came in and who went out.
local function switches(hero)
    local r = state.r
    local a, b = find("switch_a"), find("switch_b")
    local was = r.on_a > 0
    for _, event in events("sensor_enter") do
        if event.entity == a then
            r.on_a += 1
        elseif event.entity == b and event.other == hero and not r.b then
            r.b = true
            sound.play("sounds/switch.wav")
            sound.play("sounds/motor.wav", { volume = 0.6 })
        end
    end
    for _, event in events("sensor_exit") do
        if event.entity == a then
            r.on_a = math.max(r.on_a - 1, 0)
        end
    end
    if r.on_a > 0 and not was then
        sound.play("sounds/switch.wav")
    end
    lit(a, r.on_a > 0)
    lit(b, r.b)
end

-- While the first switch is down the lift goes up, waits, comes down and waits. With
-- the switch up it finishes its trip and stays down.
local function lift(dt)
    local r = state.r
    local body = find("lift")
    local y = get(body, "Transform", "y")
    if r.lift == "low" then
        r.waited += 1
        if r.on_a > 0 and r.waited >= LIFT_WAIT then
            r.lift = "up"
            sound.play("sounds/motor.wav", { volume = 0.7 })
        end
    elseif r.lift == "up" and y >= LIFT_HIGH - 0.01 then
        r.lift, r.waited = "high", 0
    elseif r.lift == "high" then
        r.waited += 1
        if r.waited >= LIFT_WAIT then
            r.lift = "down"
            sound.play("sounds/motor.wav", { volume = 0.7, pitch = 0.8 })
        end
    elseif r.lift == "down" and y <= LIFT_LOW + 0.01 then
        r.lift, r.waited = "low", 0
    end
    -- A kinematic body goes exactly as fast as it is told, so the last step of a trip
    -- is told only as fast as takes it to its stop. (Putting it there by writing its
    -- `Transform` would pull it from under whoever stands on it.)
    local vy = 0
    if r.lift == "up" then
        vy = math.min(LIFT_SPEED, (LIFT_HIGH - y) / dt)
    elseif r.lift == "down" then
        vy = math.max(-LIFT_SPEED, (LIFT_LOW - y) / dt)
    end
    set(body, "Body", "vy", vy)
end

-- The second switch slides the hatch from under the weight, 44 to the left. The weight
-- is heard when it first lands.
local function hatch()
    local r = state.r
    local body = find("hatch")
    local open = r.b and get(body, "Transform", "x") > 296
    set(body, "Body", "vx", if open then -60 else 0)
    if r.b and not r.landed then
        local weight = find("weight")
        for _, event in events("contact_enter") do
            if event.entity == weight or event.other == weight then
                r.landed = true
                sound.play("sounds/thud.wav", { pitch = 0.7 })
                jolt(5)
                burst(get(weight, "Transform", "x"), get(weight, "Transform", "y") - 10, 8, 60, 0xd9b98a)
            end
        end
    end
end

-- Room 2 ---------------------------------------------------------------------------------

-- The switch on the top grating lets the chain go: the joint that holds its last link
-- to the hook is an entity, and despawning it is all it takes. The bridge then falls
-- across the gap.
local function chain(hero)
    local r = state.r
    local switch = find("switch_c")
    for _, event in events("sensor_enter") do
        if event.entity == switch and event.other == hero and not r.c then
            r.c = true
            despawn(find("pin6"))
            sound.play("sounds/switch.wav")
            sound.play("sounds/snap.wav")
            jolt(2)
        end
    end
    lit(switch, r.c)
    if r.c and not r.down and math.abs(get(find("bridge"), "Rotation", "angle")) > 176 then
        r.down = true
        sound.play("sounds/thud.wav")
        jolt(4)
        burst(192, 70, 10, 70, 0xd9b98a)
    end
end

-- Room 3 ---------------------------------------------------------------------------------

-- The launcher counts down, lights its lamp, and spawns a dart: a small dynamic body
-- with no gravity, thrown to the left. `bullet` has the physics check its whole path, so
-- it cannot pass through the shield between two steps. A dart is on collider layer 4
-- and meets layer 1 only, so it does not push the hero: whether it hit the hero is
-- asked here, of the box it swept in the step.
local function launcher(hero)
    local r = state.r
    local body = find("launcher")
    r.fire -= 1
    set(body, "Sprite", "tint", if r.fire <= FIRE_WARN and r.fire % 8 < 4 then 0xffffff else 0xb8b8c8)
    if r.fire <= 0 then
        r.fire = FIRE_EVERY
        local x, y = get(body, "Transform", "x") - 14, get(body, "Transform", "y") + 3
        local dart = spawn("Dart", {
            Transform = { x = x, y = y },
            Sprite = { image = THINGS, src_x = 144, src_y = 0, src_w = 10, src_h = 3, layer = 3 },
            Collider = { w = 10, h = 3, layer = 4, mask = 1, density = 0.3 },
            Body = { vx = -DART_SPEED, gravity = 0, bullet = true, fixed = true },
        })
        table.insert(r.darts, { e = dart, x = x, life = 60 })
        sound.play("sounds/dart.wav", { volume = 0.7 })
    end
    -- What touched something this step.
    local touched = {}
    for _, event in events("contact_enter") do
        touched[event.entity], touched[event.other] = true, true
    end
    local hx, hy = get(hero, "Transform", "x"), get(hero, "Transform", "y")
    local hit = false
    for at = #r.darts, 1, -1 do
        local dart = r.darts[at]
        local x, y = get(dart.e, "Transform", "x"), get(dart.e, "Transform", "y")
        local left, right = math.min(x, dart.x) - 5, math.max(x, dart.x) + 5
        dart.x = x
        dart.life -= 1
        if kit.overlap((left + right) / 2, y, (right - left) / 2, 1.5, hx, hy, 6, 12) then
            hit = true
            despawn(dart.e)
            table.remove(r.darts, at)
        elseif touched[dart.e] or dart.life <= 0 then
            if touched[dart.e] then
                sound.play("sounds/clang.wav", { volume = 0.6 })
                jolt(1.5)
                burst(x - 5, y, 6, 90, 0xffd75e)
            end
            despawn(dart.e)
            table.remove(r.darts, at)
        end
    end
    return hit
end

-- The platform goes from side to side over the gap and waits at each end. It is told
-- its last step's speed exactly, like the lift.
local function platform(dt)
    local r = state.r
    local body = find("platform")
    local x = get(body, "Transform", "x")
    local vx = 0
    if r.held > 0 then
        r.held -= 1
    else
        local goal = if r.way > 0 then PLATFORM_RIGHT else PLATFORM_LEFT
        if math.abs(goal - x) < 0.01 then
            r.way, r.held = -r.way, PLATFORM_WAIT
        else
            vx = kit.clamp((goal - x) / dt, -PLATFORM_SPEED, PLATFORM_SPEED)
        end
    end
    set(body, "Body", "vx", vx)
end

-- The hero -------------------------------------------------------------------------------

-- Back to where the room starts, and one more fall.
local function fall(hero)
    local start = START[state.room]
    state.falls += 1
    sound.play("sounds/hurt.wav")
    jolt(4, 0.45)
    burst(get(hero, "Transform", "x"), get(hero, "Transform", "y"), 10, 80, 0xf2364b)
    place(hero, start.x, start.y)
    set(hero, "Mover", "vx", 0)
    set(hero, "Mover", "vy", 0)
end

-- The mover takes a velocity and says whether it stands; gravity and the jump are the
-- game's. `live` is whether the player's keys count.
local function walk(hero, dt, live)
    local h = state.hero
    local move = if live then input.get("move") else 0
    local jump = live and input.held("jump")
    local grounded = get(hero, "Mover", "grounded")
    local vy = get(hero, "Mover", "vy")
    if kit.pressed(state.keys, "jump", jump) then
        h.buffer = BUFFER
    end
    if grounded then
        if h.air > 8 then
            sound.play("sounds/land.wav", { volume = 0.5 })
            burst(get(hero, "Transform", "x"), get(hero, "Transform", "y") - 12, 4, 30, 0x8b9bb4)
        end
        h.coyote, h.air = COYOTE, 0
        vy = 0
    else
        h.coyote = math.max(h.coyote - 1, 0)
        h.air += 1
        vy = math.max(vy - GRAVITY * dt, -FASTEST)
    end
    if h.buffer > 0 then
        h.buffer -= 1
        if h.coyote > 0 then
            vy, h.buffer, h.coyote = JUMP, 0, 0
            sound.play("sounds/jump.wav", { volume = 0.5 })
        end
    end
    set(hero, "Mover", "vx", move * RUN)
    set(hero, "Mover", "vy", vy)
    set(hero, "Mover", "drop", live and input.held("down"))

    -- Its picture: idle 0-1, run 2-5, up 6, down 7, turned the way it last went.
    if move ~= 0 then
        h.face = if move > 0 then 1 else -1
    end
    h.time += dt
    local frame = kit.loop(h.time, 2, 2)
    if not grounded and h.air > 2 then
        frame = if vy > 0 then 6 else 7
    elseif move ~= 0 then
        frame = 2 + kit.loop(h.time, 10, 4)
    end
    kit.frame(hero, frame, 16, 0, 24)
    set(hero, "Sprite", "flip_x", h.face < 0)
end

-- One step of the room's machines; returns whether something sent the hero back.
local function machines(hero, dt)
    local hurt = false
    if state.room == 1 then
        switches(hero)
        lift(dt)
        hatch()
    elseif state.room == 2 then
        chain(hero)
    else
        hurt = launcher(hero)
        platform(dt)
    end
    local pit = find("pit")
    if pit then
        for _, event in events("sensor_enter") do
            hurt = hurt or event.entity == pit and event.other == hero
        end
    end
    -- A lift that comes down on the hero, or anything else that presses it flat.
    return hurt or get(hero, "Mover", "crushed")
end

function step(dt)
    local hero = find("hero")
    local jump = input.held("jump")
    local paused = kit.pressed(state.keys, "pause", input.held("pause"))
    if state.mode == "pause" then
        -- Nothing of the room runs. The menu's buttons are read as events; the pause
        -- key is the interface's back action here, which sends `resume` too.
        if #events("resume") > 0 then
            pause(false)
            state.keys.jump = input.held("jump") -- the press that used the button is not a jump
        elseif #events("again") > 0 then
            pause(false)
            scene.load(ROOMS[state.room])
        elseif #events("quit") > 0 then
            pause(false)
            state.mode, state.steps, state.falls = "title", 0, 0
            scene.load(ROOMS[1])
        end
        report()
        return
    end
    if state.mode == "title" then
        walk(hero, dt, false)
        if kit.pressed(state.keys, "start", jump) then
            state.mode = "play"
            state.keys.jump = true -- the press that started the game is not a jump
            screens()
        end
    elseif state.mode == "play" and paused then
        pause(true)
    elseif state.mode == "play" then
        state.steps += 1
        local hurt = machines(hero, dt)
        walk(hero, dt, true)
        if hurt then
            fall(hero)
        end
        for _, event in events("sensor_enter") do
            if event.entity == find("door") and event.other == hero then
                if state.room < #ROOMS then
                    sound.play("sounds/door.wav")
                    scene.load(ROOMS[state.room + 1])
                else
                    state.mode = "win"
                    state.keys.start = true
                    music.stop()
                    sound.play("sounds/win.wav")
                    screens()
                end
            end
        end
        if kit.pressed(state.keys, "restart", input.held("restart")) then
            scene.load(ROOMS[state.room])
        end
    else
        -- Out: the machines come to rest and the hero stands where it is, until a jump
        -- starts the game again from the first room.
        machines(hero, dt)
        walk(hero, dt, false)
        if kit.pressed(state.keys, "start", jump) then
            state.mode, state.steps, state.falls = "play", 0, 0
            music.play("sounds/theme.wav", { volume = 0.4 })
            scene.load(ROOMS[1])
        end
    end
    specks(dt)
    look()
    report()
end

-- The numbers of things this script keeps in `state`: a test of a change (a landing)
-- holds them to the same things when a thing added to a scene moves them to other numbers.
keeps_things({ "bits.*.e", "r.darts.*.e" })
