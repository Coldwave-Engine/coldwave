-- Flint: three waves of targets rise in a walled yard; hit them all with one pistol
-- before the clock runs out. Looking, walking and the shot itself are fp.luau's; this
-- file is the rules: the round, the waves, the pistol's magazine, and what is shown.

local fp = library("fp.luau")

local EYE = 0.7            -- the eye above the capsule's middle: 1.6 from the floor
local WAVES = 3
local BELOW = 2.2          -- how far under its place a target waits
local RISE = 3             -- a target rises in a third of a second
local PAUSE_BETWEEN = 1.6  -- seconds from the last target of a wave to the next wave
local START_YAW = 0        -- facing north, down the yard to the walkway

-- Points for where a shot lands on a plate, by how far from its middle (the rings of
-- art/target.gltf): the red bull, the cream ring, the red ring, the rest of the plate.
local RINGS = { { 0.1, 100 }, { 0.2, 50 }, { 0.32, 25 }, { 0.46, 10 } }

local function reset(mode)
    state.mode = mode          -- "title", "play", "paused" or "over"
    state.view = { yaw = START_YAW, pitch = -2, kick = 0, grounded = true }
    state.wave = 1
    state.between = 0          -- seconds left before the next wave rises; 0 when one is up
    state.clock = tuning.round
    state.score, state.shots, state.hits = 0, 0, 0
    state.rounds = tuning.magazine
    state.reloading = 0        -- seconds left of a reload
    state.cool = 0             -- seconds before the pistol can fire again
    state.flash = 0            -- steps the muzzle's flash has left
    state.stride = 0           -- metres walked since the last footstep
    state.held = false         -- the game held the pointer the step before
    state.marker = 0           -- seconds the crosshair shows a hit
    state.slide = 0            -- seconds since the slide ran back
    state.t = 0
end

if state.mode == nil then
    reset("title")
end

-- What is written --------------------------------------------------------------------

local function show_panel(title, line, button, keys)
    set(find("panel_title"), "Text", "text", title)
    set(find("panel_line"), "Text", "text", line)
    set(find("panel_go"), "Text", "text", button)
    set(find("panel_keys"), "Text", "text", keys)
    -- An empty line would still take its height at the panel's foot.
    set(find("panel_keys"), "Node", "shown", keys ~= "")
    set(find("panel"), "Node", "shown", true)
end

local KEYS = "MOUSE LOOK   WASD WALK   SPACE JUMP\nCLICK FIRE   R RELOAD   ESC PAUSE"

local function say(text)
    set(find("say"), "Text", "text", text)
    set(find("say"), "Node", "shown", text ~= "")
end

local function clock_text(seconds)
    local whole = math.max(0, math.ceil(seconds))
    return string.format("%d:%02d", whole // 60, whole % 60)
end

local function hud(spread)
    set(find("score"), "Text", "text", "SCORE " .. state.score)
    set(find("wave"), "Text", "text", "WAVE " .. state.wave .. "/" .. WAVES)
    set(find("clock"), "Text", "text", clock_text(state.clock))
    set(find("clock"), "Text", "color", if state.clock < 10 then 0xff8a2a else 0xfff4e0)
    local rounds = if state.reloading > 0 then "--" else tostring(state.rounds)
    set(find("ammo"), "Text", "text", rounds .. " / " .. tuning.magazine)
    set(find("ammo"), "Text", "color", if state.rounds == 0 then 0xff8a2a else 0xfff4e0)
    -- The crosshair's strokes stand off the middle by the spread now: what you see is
    -- how far a shot may stray (eight units a degree, near enough at this field of view).
    local gap = 8 + spread * 8 + state.view.kick * 4
    local colour = if state.marker > 0 then 0xff8a2a else 0xffffff
    for _, name in { "cross_up", "cross_down", "cross_left", "cross_right" } do
        set(find(name), "Rect", "color", colour)
    end
    for _, part in { "", "_back" } do
        set(find("cross_up" .. part), "Anchor", "dy", gap)
        set(find("cross_down" .. part), "Anchor", "dy", -gap)
        set(find("cross_left" .. part), "Anchor", "dx", -gap)
        set(find("cross_right" .. part), "Anchor", "dx", gap)
    end
end

-- The score, the clock, the rounds and the crosshair: shown in play, hidden under a panel,
-- which says what matters of them itself.
local function show_hud(shown)
    for _, name in { "score", "wave", "clock", "ammo", "cross_up", "cross_down", "cross_left", "cross_right",
        "cross_up_back", "cross_down_back", "cross_left_back", "cross_right_back" } do
        set(find(name), "Node", "shown", shown)
    end
end

local function show_play(shown)
    show_hud(shown)
    -- The pistol is out of sight below the eye until play starts.
    if not shown then
        place(find("gun"), 0.085, -1, -0.16, 0, 0, 0, 1)
    end
end

-- Targets ----------------------------------------------------------------------------

-- Each target stands where the scene puts it, which is kept on it before it is sent down.
local function send_down()
    for _, target in each("Target") do
        local x, y = get(target, "Transform", "x"), get(target, "Transform", "y")
        set(target, "Target", "home_x", x)
        set(target, "Target", "home_y", y)
        set(target, "Transform", "y", y - BELOW)
    end
end

-- Rises the targets of the wave, slides those on rails, and tips back and sinks those hit
-- (of this wave or the one just cleared, whose last target is still falling). Answers how
-- many of the wave are still standing.
local function move_targets(dt)
    local standing = 0
    for _, target in each("Target") do
        local this_wave = get(target, "Target", "wave") == state.wave and state.between <= 0
        local up, fall = get(target, "Target", "up"), get(target, "Target", "fall")
        if (this_wave or up > 0) and fall < 1 then
            local hit = get(target, "Target", "hit")
            local t = get(target, "Target", "t") + dt
            set(target, "Target", "t", t)
            if up < 1 and not hit then
                up = math.min(1, up + RISE * dt)
                set(target, "Target", "up", up)
            end
            if hit then
                fall = math.min(1, fall + dt * 2.5)
                set(target, "Target", "fall", fall)
            else
                standing += 1
            end
            local x = get(target, "Target", "home_x")
            local rail = get(target, "Target", "rail")
            if rail > 0 and not hit then
                -- Back and forth along its rail: a slow start and stop at each end.
                x += rail * math.sin(t * get(target, "Target", "speed") / rail)
            elseif rail > 0 then
                x = get(target, "Transform", "x")
            end
            -- Up with a little overshoot; once hit, tipped back a third of the way down
            -- and then sunk.
            local rise = 1 - (1 - up) * (1 - up) * (1 - 2.2 * up)
            local tip = math.min(1, fall * 2) * -35
            local sink = math.max(0, fall * 2 - 1)
            local y = get(target, "Target", "home_y") - BELOW * (1 - rise) - BELOW * sink
            local qx, qy, qz, qw = quat.turn(get(target, "Target", "yaw"), tip, 0)
            place(target, x, y, get(target, "Transform", "z"), qx, qy, qz, qw)
        end
    end
    return standing
end

local function next_wave()
    state.wave += 1
    state.between = PAUSE_BETWEEN
end

-- The knock of the wave's targets coming up, each heard from where it is.
local function rising()
    sound.play("sounds/wave.wav", { volume = 0.45 })
    for _, target in each("Target") do
        if get(target, "Target", "wave") == state.wave then
            sound.play("sounds/rise.wav", { at = target, volume = 0.3 })
        end
    end
end

-- The pistol --------------------------------------------------------------------------

-- Bursts the specks of an emitter at a point, their `up` (the way they fly) along a
-- surface's normal: turned so its +z is the normal, after a quarter turn that takes +y
-- to +z.
local function burst(name, x, y, z, nx, ny, nz, count)
    local emitter = find(name)
    local ax, ay, az, aw = quat.look(nx, ny, nz)
    local bx, by, bz, bw = quat.turn(0, 90, 0)
    local qx, qy, qz, qw = quat.mul(ax, ay, az, aw, bx, by, bz, bw)
    place(emitter, x + nx * 0.02, y + ny * 0.02, z + nz * 0.02, qx, qy, qz, qw)
    emit(emitter, count)
end

local function hit_target(plate, hit)
    local target = find(get(plate, "Parent", "of"))
    if target == nil or get(target, "Target", "hit") or get(target, "Target", "up") < 0.6 then
        return false
    end
    -- How far from the plate's middle, across its face.
    local cx = get(target, "Transform", "x")
    local cy = get(target, "Transform", "y") + 1.45
    local off = math.sqrt((hit.x - cx) ^ 2 + (hit.y - cy) ^ 2)
    local points = 10
    for _, ring in RINGS do
        if off <= ring[1] then
            points = ring[2]
            break
        end
    end
    state.score += points
    state.hits += 1
    state.marker = 0.18
    set(target, "Target", "hit", true)
    burst("chips", hit.x, hit.y, hit.z, hit.nx, hit.ny, hit.nz, if points >= 100 then 24 else 14)
    sound.play(if points >= 100 then "sounds/bull.wav" else "sounds/ring.wav", { at = target, volume = 0.8 })
    return true
end

local function fire(player, eye, mover)
    state.rounds -= 1
    state.shots += 1
    state.cool = 1 / tuning.rate
    state.flash = 2
    state.slide = 0.0001
    local x, y, z = get(player, "Transform", "x"), get(player, "Transform", "y") + EYE, get(player, "Transform", "z")
    local hit = fp.shot(x, y, z, state.view, fp.spread(mover), player)
    fp.kick(state.view)
    sound.play("sounds/shot.wav", { volume = 0.62, vary = 0.04 })
    if hit ~= nil then
        if not (has(hit.entity, "Parent") and hit_target(hit.entity, hit)) then
            burst("dust", hit.x, hit.y, hit.z, hit.nx, hit.ny, hit.nz, 10)
        end
    end
    if state.rounds == 0 then
        state.reloading = tuning.reload
        sound.play("sounds/reload.wav", { volume = 0.6 })
    end
end

local function pistol(player, eye, mover, dt, mouse)
    state.cool = math.max(0, state.cool - dt)
    state.marker = math.max(0, state.marker - dt)
    if state.reloading > 0 then
        state.reloading = math.max(0, state.reloading - dt)
        if state.reloading == 0 then
            state.rounds = tuning.magazine
        end
    end
    -- The mouse's button fires only while the game holds the pointer: in a browser the
    -- click that lets the game take the pointer is not a shot.
    local pulled = (mouse and input.just_pressed("fire")) or input.just_pressed("trigger")
    if input.just_pressed("reload") and state.reloading == 0 and state.rounds < tuning.magazine then
        state.reloading = tuning.reload
        sound.play("sounds/reload.wav", { volume = 0.6 })
    elseif pulled and state.reloading == 0 and state.cool == 0 then
        if state.rounds > 0 then
            fire(player, eye, mover)
        else
            sound.play("sounds/dry.wav", { volume = 0.6 })
        end
    end
end

-- The pistol in the hand: low on the right and turned a little in towards the crosshair,
-- as a hand holds one. It bobs as you walk, kicks back and up as it fires and comes back as
-- the view settles, its slide runs back and returns (and stays back when it is empty), it
-- dips and turns while it reloads, and the flash shows for two steps a shot, its light on
-- the yard with it.
local AIM_IN, AIM_UP = 4.3, 1.5      -- degrees the pistol is turned towards the middle, and up
local SLIDE_BACK, SLIDE_TIME = 0.024, 0.09 -- metres of its run (at the model's size), seconds back and home

local function hold_gun(mover, dt)
    local vx, vz = get(mover, "Mover", "vx"), get(mover, "Mover", "vz")
    local pace = math.min(1, math.sqrt(vx * vx + vz * vz) / tuning.speed)
    local bob = state.stride * math.pi / 1.4
    local kick = state.view.kick
    local x = 0.085 + math.sin(bob) * 0.004 * pace
    local y = -0.084 - math.abs(math.cos(bob)) * 0.003 * pace + kick * 0.0015
    local z = -0.16 + kick * 0.006
    local pitch, roll = AIM_UP + kick * 3, -kick * 0.8
    if state.reloading > 0 then
        local done = 1 - state.reloading / tuning.reload
        local dip = math.sin(done * math.pi)
        y -= dip * 0.05
        pitch -= dip * 25
        roll += dip * 30
    end
    local qx, qy, qz, qw = quat.turn(AIM_IN, pitch, roll)
    place(find("gun"), x, y, z, qx, qy, qz, qw)
    -- The slide: back at once, then home; held back on an empty magazine until a reload.
    local back = 0
    if state.slide > 0 then
        state.slide += dt
        back = math.max(0, 1 - state.slide / SLIDE_TIME)
        if state.slide >= SLIDE_TIME then
            state.slide = 0
        end
    end
    if state.rounds == 0 and state.reloading == 0 then
        back = 1
    end
    place(find("slide"), 0, 0, back * SLIDE_BACK, 0, 0, 0, 1)
    set(find("flash"), "Opacity", "alpha", if state.flash > 0 then 1 else 0)
    set(find("flash_light"), "Light", "energy", if state.flash > 0 then 6 else 0)
    local qfx, qfy, qfz, qfw = quat.turn(0, 0, state.shots * 37 % 360)
    place(find("flash"), 0, 0.0165, -0.185, qfx, qfy, qfz, qfw)
    state.flash = math.max(0, state.flash - 1)
end

-- Footsteps: one every 1.4 metres walked on the ground, and one on landing.
local function feet(mover, dt, landed)
    if landed then
        sound.play("sounds/land.wav", { volume = 0.5 })
        state.stride = 0
        return
    end
    if not get(mover, "Mover", "grounded") then
        return
    end
    local vx, vz = get(mover, "Mover", "vx"), get(mover, "Mover", "vz")
    local before = state.stride
    state.stride += math.sqrt(vx * vx + vz * vz) * dt
    if math.floor(state.stride / 1.4) > math.floor(before / 1.4) then
        sound.play("sounds/step.wav", { volume = 0.35, vary = 0.08 })
    end
end

-- The round --------------------------------------------------------------------------

local function title()
    show_panel("FLINT", "THREE WAVES OF TARGETS RISE IN THE YARD.\nHIT THEM ALL BEFORE THE CLOCK RUNS OUT.", "START", KEYS)
end

-- The flash and its light out, as play stops (a pause, the end).
local function holster()
    state.flash = 0
    set(find("flash"), "Opacity", "alpha", 0)
    set(find("flash_light"), "Light", "energy", 0)
end

local function finish(cleared)
    state.mode = "over"
    say("")
    holster()
    -- The end is a screen of its own, as the title is: the pistol is put away.
    place(find("gun"), 0.085, -1, -0.16, 0, 0, 0, 1)
    show_hud(false)
    local bonus = if cleared then math.floor(state.clock) * 10 else 0
    state.score += bonus
    hud(0)
    sound.play("sounds/end.wav", { volume = 0.7 })
    local hits = if state.shots > 0 then math.floor(state.hits / state.shots * 100 + 0.5) else 0
    -- Two short lines: how the round ended, then how the shooting went. The longest each
    -- can be ("ALL CLEAR - 1:30 LEFT - +900 BONUS", "99 OF 999 SHOTS HIT (100%)") fit the
    -- panel, and a longer one wraps inside it (`Wrap` in yard.toml): tests/flint_screens.rs.
    local ended = if cleared
        then string.format("ALL CLEAR - %s LEFT - +%d BONUS", clock_text(state.clock), bonus)
        else string.format("TIME UP - WAVE %d OF %d", state.wave, WAVES)
    local shooting = string.format("%d OF %d SHOTS HIT (%d%%)", state.hits, state.shots, hits)
    show_panel("SCORE " .. state.score, ended .. "\n" .. shooting, "AGAIN", "")
end

function on_scene(name)
    send_down()
    fp.place_eye(find("eye"), state.view, EYE)
    say("")
    hud(0)
    show_play(state.mode ~= "title")
    if state.mode == "title" then
        title()
    else
        set(find("panel"), "Node", "shown", false)
        rising()
    end
end

local function begin()
    state.mode = "play"
    set(find("panel"), "Node", "shown", false)
    show_play(true)
    sound.play("sounds/start.wav", { volume = 0.7 })
    rising()
end

local function pause()
    state.mode = "paused"
    say("")
    holster()
    show_hud(false)
    show_panel("PAUSED", "SCORE " .. state.score .. "   " .. clock_text(state.clock) .. " LEFT", "RESUME", KEYS)
end

local function resume()
    state.mode = "play"
    set(find("panel"), "Node", "shown", false)
    show_hud(true)
end

local function play(dt)
    local player, eye = find("player"), find("eye")
    physics.pause(false)
    -- Hold the pointer while playing. Whether the device does is input: a browser holds
    -- it only after a press, and Escape (or another window) takes it back, which pauses.
    input.capture(0, true)
    local mouse = input.captured(0)
    if (state.held and not mouse) or input.just_pressed("pause") then
        state.held = false
        pause()
        return
    end
    state.held = mouse

    fp.look(state.view, dt, mouse)
    local jumped, landed = fp.walk(player, state.view, dt)
    if jumped then
        sound.play("sounds/land.wav", { volume = 0.3, pitch = 1.4 })
    end
    feet(player, dt, landed)
    pistol(player, eye, player, dt, mouse)
    -- The eye rises and falls a little with each stride, as a head does.
    local vx, vz = get(player, "Mover", "vx"), get(player, "Mover", "vz")
    local pace = math.min(1, math.sqrt(vx * vx + vz * vz) / tuning.speed)
    local sway = if get(player, "Mover", "grounded") then math.abs(math.sin(state.stride * math.pi / 1.4)) * 0.025 * pace else 0
    fp.place_eye(eye, state.view, EYE - sway)
    hold_gun(player, dt)

    if state.between > 0 then
        state.between = math.max(0, state.between - dt)
        if state.between == 0 then
            rising()
        end
    end
    local standing = move_targets(dt)
    if state.between == 0 and standing == 0 then
        if state.wave == WAVES then
            finish(true)
            return
        end
        next_wave()
    end
    state.clock = math.max(0, state.clock - dt)
    if state.clock == 0 then
        finish(false)
        return
    end
    -- A word below the crosshair when there is one to say.
    if state.reloading > 0 then
        say("RELOADING")
    elseif state.between > 0 then
        say(if state.wave == WAVES then "WAVE " .. state.wave .. ": THEY FACE THE WALKWAY" else "WAVE " .. state.wave)
    elseif not mouse and state.t > 0.5 then
        say("CLICK TO AIM WITH THE MOUSE")
    else
        say("")
    end
    hud(fp.spread(player))
end

function step(dt)
    state.t += dt
    for _ in events("go") do
        if state.mode == "title" then
            begin()
        elseif state.mode == "paused" then
            resume()
        elseif state.mode == "over" then
            reset("play")
            sound.play("sounds/start.wav", { volume = 0.7 })
            scene.load("yard.toml")
            return
        end
    end
    if state.mode == "play" then
        play(dt)
        return
    end
    input.capture(0, false)
    if state.mode == "paused" and input.just_pressed("pause") then
        resume()
    end
    -- On the title the view drifts slowly over the yard; otherwise it holds still.
    if state.mode == "title" then
        state.view.yaw = math.sin(state.t * 0.15) * 25
        state.view.pitch = 2 + math.sin(state.t * 0.11) * 3
        fp.place_eye(find("eye"), state.view, EYE)
    end
    -- Standing still, the player still falls (a pause holds the physics below).
    physics.pause(state.mode == "paused")
end
