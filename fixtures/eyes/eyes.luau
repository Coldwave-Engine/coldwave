-- Walks both players on their own input, and counts a hit for the one who fires at the other.
-- Nothing here asks who sits at this machine: whose a camera or a HUD is, is its `For`,
-- and whose a sound is, its `player`.

local WALK, TURN, EDGE = 4, 150, 8.2
local NAMES = { [0] = "BLUE hits: ", "AMBER hits: " }

local function walk(player, dt)
    local me = find("player-" .. player)
    local yaw = get(me, "Runner", "yaw") - input.get("turn", player) * TURN * dt
    set(me, "Runner", "yaw", yaw)
    local ahead, way = input.get("walk", player) * WALK * dt, math.rad(yaw)
    local x = math.clamp(get(me, "Transform", "x") + math.sin(way) * ahead, -EDGE, EDGE)
    local z = math.clamp(get(me, "Transform", "z") + math.cos(way) * ahead, -EDGE, EDGE)
    -- A model's front is +z, and the camera that follows it turns with it.
    place(me, x, 0, z, quat.turn(yaw, 0, 0))
end

-- Whether what `me` faces is within a body's width of `other`.
local function aims(me, other)
    local way = math.rad(get(me, "Runner", "yaw"))
    local dx = get(other, "Transform", "x") - get(me, "Transform", "x")
    local dz = get(other, "Transform", "z") - get(me, "Transform", "z")
    local ahead, aside = dx * math.sin(way) + dz * math.cos(way), dx * math.cos(way) - dz * math.sin(way)
    return ahead > 0 and math.abs(aside) < 0.4
end

function step(dt)
    for player = 0, 1 do
        walk(player, dt)
    end
    for player = 0, 1 do
        local me, other = find("player-" .. player), find("player-" .. 1 - player)
        local fired = input.just_pressed("fire", player)
        if fired then
            sound.play("shot.wav", { at = me, volume = 0.5 })
        end
        if fired and aims(me, other) then
            sound.play("hit.wav", { player = player })
            haptic.play("medium", { player = player })
            local hits = get(me, "Runner", "hits") + 1
            set(me, "Runner", "hits", hits)
            set(find("hits-" .. player), "Text", "text", NAMES[player] .. hits)
        end
    end
end
