-- A stand-in for Flint's main.luau: the same names on `state`, a round of waves played by
-- recorded input, with no yard. A shot hits by the seeded random; a wave is cleared by
-- four hits. `publish` is the one thing Flint needs to show this screen: it writes what
-- the screen reads into the `Round` of the thing `round`, and the shot sends its events.

local WAVES = 3
local PER_WAVE = 4
local PAUSE_BETWEEN = 1.6
local RINGS = { 100, 50, 25, 10 }

local function reset(mode)
    state.mode = mode
    state.view = { kick = 0 }
    state.wave, state.between, state.clock = 1, 0, tuning.round
    state.score, state.shots, state.hits, state.down = 0, 0, 0, 0
    state.rounds, state.reloading, state.cool, state.marker = tuning.magazine, 0, 0, 0
    state.bonus, state.cleared, state.held = 0, false, true
    state.best, state.last = state.best or 0, state.last or 0
end

if state.mode == nil then
    reset("title")
end

-- What the screen reads, written each step.
local function publish()
    local round = find("round")
    for _, field in { "mode", "score", "shots", "hits", "wave", "between", "clock", "rounds", "reloading", "marker", "bonus", "cleared", "held", "best", "last" } do
        set(round, "Round", field, state[field])
    end
    set(round, "Round", "waves", WAVES)
    set(round, "Round", "round", tuning.round)
    set(round, "Round", "magazine", tuning.magazine)
    set(round, "Round", "reload", tuning.reload)
    set(round, "Round", "kick", state.view.kick)
end

local function finish(cleared)
    state.mode, state.cleared = "over", cleared
    state.bonus = if cleared then math.floor(state.clock) * 10 else 0
    state.score += state.bonus
    state.best = math.max(state.best, state.score)
    state.last = if state.shots > 0 then math.floor(state.hits / state.shots * 100 + 0.5) else 0
end

local function fire()
    state.rounds -= 1
    state.shots += 1
    state.cool = 1 / tuning.rate
    state.view.kick = 1.5
    send("fired")
    if math.random() < 0.8 then
        local points = RINGS[math.random(4)]
        state.score += points
        state.hits += 1
        state.down += 1
        state.marker = 0.18
        send("hit", nil, points)
    end
    if state.rounds == 0 then
        state.reloading = tuning.reload
    end
end

local function play(dt)
    if input.just_pressed("pause") then
        state.mode = "paused"
        return
    end
    state.cool = math.max(0, state.cool - dt)
    state.marker = math.max(0, state.marker - dt)
    state.view.kick = math.max(0, state.view.kick - dt * 8)
    if state.reloading > 0 then
        state.reloading = math.max(0, state.reloading - dt)
        if state.reloading == 0 then
            state.rounds = tuning.magazine
        end
    elseif input.just_pressed("reload") and state.rounds < tuning.magazine then
        state.reloading = tuning.reload
    elseif input.held("fire") and state.cool == 0 then
        if state.rounds > 0 and state.between == 0 then
            fire()
        elseif state.rounds == 0 then
            send("dry")
        end
    end
    if state.between > 0 then
        state.between = math.max(0, state.between - dt)
    elseif state.down >= PER_WAVE then
        state.down = 0
        if state.wave == WAVES then
            finish(true)
            return
        end
        state.wave += 1
        state.between = PAUSE_BETWEEN
    end
    state.clock = math.max(0, state.clock - dt)
    if state.clock == 0 then
        finish(false)
    end
end

-- The camera and the stage. On the front end and its screens the camera frames the
-- mannequin at the right, turned a little by the pointer; in play it settles to the eye
-- and the mannequin is put away. Eased each step, so START glides into the round.
local STAGE = { x = 0, y = 1.1, z = 4.0 }
local EYE = { x = 0, y = 1.6, z = 6.0 }

local function stage(dt)
    local front = state.mode == "title"
    local to = if front then STAGE else EYE
    local cam = state.cam or { x = to.x, y = to.y, z = to.z }
    local k = 1 - math.exp(-dt * 6)
    cam.x += (to.x - cam.x) * k
    cam.y += (to.y - cam.y) * k
    cam.z += (to.z - cam.z) * k
    state.cam = cam
    place(find("camera"), cam.x, cam.y, cam.z, 0, 0, 0, 1)
    local subject = find("stage")
    local yaw = math.rad(-20 + 10 * input.get("point_x"))
    place(subject, 2.4, 0, -1.5, 0, math.sin(yaw / 2), 0, math.cos(yaw / 2))
    local shown = if front then 1 else 0
    set(subject, "Transform", "sx", shown)
    set(subject, "Transform", "sy", shown)
    set(subject, "Transform", "sz", shown)
    set(find("key"), "Light", "energy", 6.0 * shown)
    set(find("rim"), "Light", "energy", 7.0 * shown)
end

function on_scene(name)
    publish()
end

function step(dt)
    for _ in events("go") do
        if state.mode == "title" then
            state.mode = "play"
        elseif state.mode == "paused" then
            state.mode = "play"
        elseif state.mode == "over" then
            reset("play")
        end
    end
    for _ in events("restart") do
        reset("play")
    end
    for _ in events("menu") do
        reset("title")
    end
    if state.mode == "play" then
        play(dt)
    elseif state.mode == "paused" and input.just_pressed("pause") then
        state.mode = "play"
    end
    stage(dt)
    publish()
end
