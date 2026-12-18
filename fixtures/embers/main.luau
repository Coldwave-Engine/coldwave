-- Embers: turn and walk the hero round the arena, gather the eight embers, and keep
-- clear of the two wardens, who come faster with every ember gathered. Caught three
-- times, the game is lost. In play the camera follows behind the hero by itself: its
-- `Follow` in arena.toml. On the title and the end the script circles it round the arena.

local WALK, TURN, JUMP, GRAVITY = 5, 160, 5.5, 14
local CHASE, HASTE = 2.2, 0.25
local START_X, START_Z, START_YAW = 0, 6, 180
local EMBERS = 8

local function reset_state(mode)
    state.mode = mode -- "title", "play", "won" or "lost"
    state.yaw = START_YAW
    state.gathered = 0
    state.lives = 3
    state.safe = 0
    state.time = 0
    state.t = 0
end

if state.mode == nil then
    reset_state("title")
end

-- The panel is 560 units wide. A frame narrower than that (a phone held upright fills
-- one about 250 wide) gets a panel that fits it: the title made smaller, the line broken
-- into lines, and the panel as tall as they are. A wider frame is left as the scene has it.
local PANEL, PAD, MARGIN = 560, 22, 12
-- The frame is input taken when the game starts, so it is read once, here.
local FRAME_W = frame.size()

-- The words of a line, broken into lines no wider than `width` at a text size.
local function broken(line, size, width)
    local lines, now = {}, ""
    for word in string.gmatch(line, "%S+") do
        local next = if now == "" then word else now .. " " .. word
        if now ~= "" and ui.measure(next) * size > width then
            table.insert(lines, now)
            now = word
        else
            now = next
        end
    end
    table.insert(lines, now)
    return table.concat(lines, "\n")
end

local function show_panel(title, line, button)
    local w = FRAME_W
    if w < PANEL + 2 * MARGIN then
        local inner = w - 2 * MARGIN - 2 * PAD
        local size = get(find("panel_line"), "Text", "size")
        set(find("panel"), "Node", "w", w - 2 * MARGIN)
        set(find("panel"), "Node", "h", 0)
        set(find("panel_title"), "Text", "size", math.clamp(math.floor(inner / ui.measure(title)), 2, 7))
        line = broken(line, size, inner)
    end
    set(find("panel_title"), "Text", "text", title)
    set(find("panel_line"), "Text", "text", line)
    set(find("panel_go"), "Text", "text", button)
    set(find("panel"), "Node", "shown", true)
end

local function hud()
    set(find("count"), "Text", "text", "EMBERS " .. state.gathered .. "/" .. EMBERS)
    set(find("lives"), "Text", "text", "LIVES " .. state.lives)
end

-- The count and the lives are hidden on the title, and shown from the start of play.
local function show_hud(shown)
    set(find("count"), "Node", "shown", shown)
    set(find("lives"), "Node", "shown", shown)
end

local function fall(mover, dt)
    if get(mover, "Mover", "grounded") then
        return 0
    end
    return math.max(get(mover, "Mover", "vy") - GRAVITY * dt, -20)
end

-- Puts a mover at a place on the ground, facing along a yaw in degrees.
local function put(mover, x, z, yaw)
    local qx, qy, qz, qw = quat.turn(yaw, 0, 0)
    place(mover, x, 0.8, z, qx, qy, qz, qw)
    set(mover, "Mover", "vx", 0)
    set(mover, "Mover", "vy", 0)
    set(mover, "Mover", "vz", 0)
end

function on_scene(name)
    music.play("sounds/dusk.wav", { volume = 0.5 })
    hud()
    put(find("hero"), START_X, START_Z, state.yaw)
    show_hud(state.mode ~= "title")
    if state.mode == "title" then
        show_panel("EMBERS", "GATHER THE EIGHT EMBERS. KEEP CLEAR OF THE WARDENS.", "START")
    else
        set(find("panel"), "Node", "shown", false)
    end
end

-- The camera off play (the title, the end): over the walls, circling the arena
-- slowly, looking at its middle. When play starts, Follow takes it back and eases it down
-- behind the hero.
local function orbit()
    set(find("camera"), "Follow", "of", "")
    local turn = math.rad(state.t * 7)
    local x, z = math.sin(turn) * 15, math.cos(turn) * 15
    local qx, qy, qz, qw = quat.look(x, 4.2, z + 3)
    place(find("camera"), x, 5.6, z, qx, qy, qz, qw)
end

-- A mote of light rises from one ember every tenth of a second, from each in turn: the
-- `motes` thing, moved there, lets one go (its `Emitter` in arena.toml).
local function mote(dt)
    local before, now = math.floor((state.t - dt) * 10), math.floor(state.t * 10)
    if now == before then
        return
    end
    local ember = find("ember_" .. (now % EMBERS + 1))
    if ember == nil then
        return
    end
    local motes = find("motes")
    set(motes, "Transform", "x", get(ember, "Transform", "x"))
    set(motes, "Transform", "y", get(ember, "Transform", "y") + 0.2)
    set(motes, "Transform", "z", get(ember, "Transform", "z"))
    emit(motes, 1)
end

-- Visual history is a scene component, so reload/restore keeps it without touching state.
-- At most six specks every 0.14 seconds, living 0.35 seconds: at most 18 alive.
local function footsteps(hero, dt)
    local grounded = get(hero, "Mover", "grounded")
    local wait = math.max(0, get(hero, "Footfall", "wait") - dt)
    local landed = grounded and not get(hero, "Footfall", "grounded")
    local turning = grounded and math.abs(input.get("turn")) > 0.75 and math.abs(input.get("walk")) > 0.4
    if wait <= 0 and (landed or turning) then
        local specks = find("foot_specks")
        set(specks, "Transform", "x", get(hero, "Transform", "x"))
        set(specks, "Transform", "y", get(hero, "Transform", "y") - 0.76)
        set(specks, "Transform", "z", get(hero, "Transform", "z"))
        emit(specks, if landed then 6 else 2)
        wait = 0.14
    end
    set(hero, "Footfall", "grounded", grounded)
    set(hero, "Footfall", "wait", wait)
end

local function steer(hero, dt)
    state.yaw = (state.yaw - input.get("turn") * TURN * dt) % 360
    local yaw = math.rad(state.yaw)
    local walk = input.get("walk") * WALK
    local vy = fall(hero, dt)
    if get(hero, "Mover", "grounded") and input.held("jump") then
        vy = JUMP
        sound.play("sounds/jump.wav", { volume = 0.6 })
    end
    set(hero, "Mover", "vx", math.sin(yaw) * walk)
    set(hero, "Mover", "vz", math.cos(yaw) * walk)
    set(hero, "Mover", "vy", vy)
    local qx, qy, qz, qw = quat.turn(state.yaw, 0, 0)
    place(hero, get(hero, "Transform", "x"), get(hero, "Transform", "y"), get(hero, "Transform", "z"), qx, qy, qz, qw)
end

local function chase(hero, dt)
    local hx, hy, hz = get(hero, "Transform", "x"), get(hero, "Transform", "y"), get(hero, "Transform", "z")
    local speed = CHASE + HASTE * state.gathered
    local caught = false
    for _, warden in each("Warden") do
        local alpha = get(warden, "Opacity", "alpha")
        if alpha < 1 then
            set(warden, "Opacity", "alpha", math.min(1, alpha + dt * 2))
        end
        local x, y, z = get(warden, "Transform", "x"), get(warden, "Transform", "y"), get(warden, "Transform", "z")
        local dx, dz = hx - x, hz - z
        local far = math.sqrt(dx * dx + dz * dz)
        if far > 0.01 then
            set(warden, "Mover", "vx", dx / far * speed)
            set(warden, "Mover", "vz", dz / far * speed)
            local qx, qy, qz, qw = quat.look(dx, 0, dz)
            place(warden, x, y, z, qx, qy, qz, qw)
        end
        set(warden, "Mover", "vy", fall(warden, dt))
        -- It sees the hero when nothing stands between them within 12 metres, and growls,
        -- heard from where it is, the moment it first does.
        local hit = if far < 12 then physics.linecast(x, y + 0.5, z, hx, hy + 0.5, hz, nil, warden) else nil
        local sees = hit ~= nil and hit.entity == hero
        if sees and not get(warden, "Warden", "sees") then
            sound.play("sounds/growl.wav", { at = warden, volume = 0.55 })
        end
        set(warden, "Warden", "sees", sees)
        if far < 0.9 and math.abs(hy - y) < 1.4 then
            caught = true
        end
    end
    return caught
end

local function caught(hero)
    state.lives -= 1
    state.safe = 1.5
    hud()
    if state.lives <= 0 then
        state.mode = "lost"
        sound.play("sounds/lose.wav", { volume = 0.8 })
        show_panel("CAUGHT", "THE WARDENS HAVE YOU. " .. state.gathered .. " OF " .. EMBERS .. " EMBERS GATHERED.", "AGAIN")
        return
    end
    sound.play("sounds/hurt.wav", { volume = 0.8 })
    state.yaw = START_YAW
    put(hero, START_X, START_Z, START_YAW)
    for _, warden in each("Warden") do
        put(warden, get(warden, "Warden", "home_x"), get(warden, "Warden", "home_z"), 0)
    end
end

-- A gathered ember bursts into sparks where it was: the `sparks` thing, moved there, lets
-- thirty-two go (its `Emitter` in arena.toml says how they look).
local function spark(ember)
    local sparks = find("sparks")
    local x, y, z = get(ember, "Transform", "x"), get(ember, "Transform", "y"), get(ember, "Transform", "z")
    set(sparks, "Transform", "x", x)
    set(sparks, "Transform", "y", y)
    set(sparks, "Transform", "z", z)
    emit(sparks, 32)
end

local function gather(hero)
    for _, touch in events("sensor_enter") do
        if touch.other == hero and has(touch.entity, "Ember") then
            spark(touch.entity)
            sound.play("sounds/ember.wav", { at = touch.entity, volume = 0.7, vary = 0.05 })
            despawn(touch.entity)
            state.gathered += 1
            hud()
        end
    end
    if state.gathered >= EMBERS then
        state.mode = "won"
        sound.play("sounds/win.wav", { volume = 0.8 })
        local left = if state.lives == 1 then "1 LIFE" else state.lives .. " LIVES"
        show_panel("ALL EIGHT", string.format("GATHERED IN %.1f SECONDS WITH %s LEFT.", state.time, left), "AGAIN")
    end
end

function step(dt)
    local hero = find("hero")
    state.t += dt

    if state.mode ~= "play" then
        orbit()
    end
    mote(dt)

    -- The embers' stones turn and bob above their sensors.
    for _, glow in each("Glow") do
        local qx, qy, qz, qw = quat.turn(state.t * 90, 0, 0)
        place(glow, 0, math.sin(state.t * 3) * 0.1, 0, qx, qy, qz, qw)
    end

    for _ in events("go") do
        if state.mode == "title" then
            state.mode = "play"
            set(find("panel"), "Node", "shown", false)
            set(find("camera"), "Follow", "of", "hero")
            show_hud(true)
            sound.play("sounds/start.wav", { volume = 0.7 })
        elseif state.mode == "won" or state.mode == "lost" then
            reset_state("play")
            sound.play("sounds/start.wav", { volume = 0.7 })
            scene.load("arena.toml")
        end
    end

    if state.mode == "play" then
        state.time += dt
        footsteps(hero, dt)
        steer(hero, dt)
        state.safe = math.max(0, state.safe - dt)
        if chase(hero, dt) and state.safe <= 0 then
            caught(hero)
        end
        if state.mode == "play" then
            gather(hero)
        end
    else
        -- Off play, everything stands where it is but still falls.
        for _, mover in each("Mover") do
            set(mover, "Mover", "vx", 0)
            set(mover, "Mover", "vz", 0)
            set(mover, "Mover", "vy", fall(mover, dt))
        end
    end
end
