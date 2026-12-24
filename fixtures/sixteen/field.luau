-- Each runner is a player's while a person plays it (`input.person`), else the bot's below.
local SPEED, JUMP, GRAVITY, REACH = 4, 5, 9.81, 40

state.about = {}

-- Whoever opens the game is in it: the room of the link, else any with a seat, else a new one.
function on_scene()
    local room = net.state()
    if room.phase == "alone" then
        net.join(room.invited)
    end
    for n = 0, 23 do
        spawn({
            Transform = { x = n % 6 * 4 - 10, y = 1, z = n // 6 * 4 - 8 },
            Mesh = { file = "art/runner.shape.toml", tint = if n < 16 then 0xe0764a else 0x5b6b8a },
            Collider = { shape = "capsule", w = 0.6, h = 1.8 },
            Mover = {},
            Runner = { player = n },
        })
    end
    for n = 0, 99 do
        local x, z = n % 10 * 3 - 14, n // 10 * 3 - 14
        spawn({
            Transform = { x = x + 1.5, y = 2, z = z + 1.5 },
            Mesh = { file = "art/box.shape.toml", tint = 0xb98b56 },
            Collider = { w = 1, h = 1, d = 1 },
            Body = {},
        })
        spawn({ Transform = { x = z, y = 0.5, z = x }, Loot = {} })
    end
end

local function bot(n, player)
    local turn = n / 60 + player
    return math.sin(turn), math.cos(turn), 1.2, 0, false, (n + player * 7) % 60 < 20
end

local function person(player)
    return input.get("move_x", player), input.get("move_z", player), input.get("look_x", player),
        input.get("look_y", player), input.held("jump", player), input.held("fire", player)
end

function step(dt)
    state.n = (state.n or 0) + 1
    for _, one in each("Runner") do
        local player = get(one, "Runner", "player")
        local here = player < 16 and input.person(player)
        local x, z, look_x, look_y, jump, fire
        if here then
            x, z, look_x, look_y, jump, fire = person(player)
        else
            x, z, look_x, look_y, jump, fire = bot(state.n, player)
        end
        local yaw = (get(one, "Runner", "yaw") - look_x * 0.15) % 360
        local pitch = math.clamp(get(one, "Runner", "pitch") - look_y * 0.15, -80, 80)
        set(one, "Runner", "yaw", yaw)
        set(one, "Runner", "pitch", pitch)
        local turn, tilt = math.rad(yaw), math.rad(pitch)
        set(one, "Transform", "qy", math.sin(turn / 2))
        set(one, "Transform", "qw", math.cos(turn / 2))
        local ground = get(one, "Mover", "grounded")
        set(one, "Mover", "vx", x * SPEED)
        set(one, "Mover", "vz", z * SPEED)
        set(one, "Mover", "vy", if ground then (if jump then JUMP else 0) else get(one, "Mover", "vy") - GRAVITY * dt)

        local key = tostring(one)
        local about = state.about[key] or { health = 100, shield = 50, ammo = { 30, 5, 0 }, holds = "slipper", seen = 0 }
        state.about[key] = about
        about.seen += 1
        if fire and state.n % 6 == 0 then
            local dx, dy, dz = -math.sin(turn) * math.cos(tilt), math.sin(tilt), -math.cos(turn) * math.cos(tilt)
            local at_x, at_y, at_z = get(one, "Transform", "x"), get(one, "Transform", "y"), get(one, "Transform", "z")
            local hit = physics.raycast(at_x, at_y + 0.6, at_z, dx, dy, dz, REACH, nil, one)
            if hit and has(hit.entity, "Runner") then
                set(one, "Runner", "hits", get(one, "Runner", "hits") + 1)
            end
        end
    end
    for _, loot in each("Loot") do
        local key = tostring(loot)
        local about = state.about[key] or { kind = "tin", owner = -1, x = 0.0, z = 0.0 }
        state.about[key] = about
        about.x = get(loot, "Transform", "x")
    end
end
