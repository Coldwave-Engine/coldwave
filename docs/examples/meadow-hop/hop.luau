-- Lays the level out from the map below, makes it solid, and runs the hero across it.
-- Nobody plays: the hero runs right and jumps when the ground ends ahead, when a wall
-- stands in his way and when something that walks comes near, which he finds by asking
-- the physics (`physics.linecast`); the physics moves him (`Mover`) and stands him on the
-- tiles. The creatures that walk are movers too and turn at a wall or a drop.

local ATLAS = "art/hop.atlas.toml"
local TILE = 64
local GRAVITY, JUMP, RUN = 1800, 830, 400

-- The level, top row first. # ground, ~ water, = a floating ledge, - a log bridge,
-- ? ! prize blocks, and the things that stand on the ground: b bush, g grass, f fence,
-- m M mushrooms, r rock, s sign, t torch, F the flag, o a coin, * a gem. The creatures
-- are placed by hand under it.
local MAP = {
    "             o o o        ooo                                 ",
    "                                                 o o o        ",
    "              ? !         ===            o                    ",
    "                     o               o          g           b ",
    "        o *                                    ###############",
    "            gbm   r                     b  ###################",
    "  g b  f g  ########    g  b    s mg   #######################",
    "##########~~########~~~#############~~~#######################",
    "##########~~########~~~#############~~~#######################",
}

local function sprite(frame, x, y, layer, more)
    local thing = { Transform = { x = x, y = y }, Sprite = { image = ATLAS, frame = frame, layer = layer or 1 } }
    if more then
        for name, value in more do thing[name] = value end
    end
    return spawn(thing)
end

local STANDS = { b = "bush", g = "grass", f = "fence", m = "mushroom_red", M = "mushroom_brown", r = "rock", s = "sign_right" }
local SOLID = { ["#"] = true, ["="] = true, ["?"] = true, ["!"] = true }

local function at(row, col)
    local line = MAP[row]
    return line and string.sub(line, col, col) or " "
end

function on_scene()
    local rows = #MAP
    for row, line in MAP do
        -- What is solid: one box for each run of solid tiles along the row.
        local from = nil
        for col = 1, #line + 1 do
            if SOLID[at(row, col)] then
                from = from or col
            elseif from then
                local wide = (col - from) * TILE
                spawn({ Transform = { x = (from - 1) * TILE + wide / 2, y = (rows - row + 0.5) * TILE }, Collider = { w = wide, h = TILE } })
                from = nil
            end
        end
        for col = 1, #line do
            local c = at(row, col)
            local x, y = (col - 0.5) * TILE, (rows - row + 0.5) * TILE
            if c == "#" then
                local top = at(row - 1, col) ~= "#"
                local left, right = at(row, col - 1) ~= "#" and col > 1, at(row, col + 1) ~= "#" and col < #line
                local frame = "terrain_grass_block_" .. (if top then "top" else "center")
                if top and left then frame = "terrain_grass_block_top_left"
                elseif top and right then frame = "terrain_grass_block_top_right"
                elseif left and not top then frame = "terrain_grass_block_left"
                elseif right and not top then frame = "terrain_grass_block_right" end
                sprite(frame, x, y, 1)
            elseif c == "~" then
                if at(row - 1, col) ~= "~" then
                    sprite("water_top", x, y, 6, { Clip = { name = "water" }, Opacity = { alpha = 0.85 } })
                else
                    sprite("water", x, y, 6, { Opacity = { alpha = 0.85 } })
                end
            elseif c == "=" then
                sprite("terrain_grass_cloud_" .. (if at(row, col - 1) ~= "=" then "left" elseif at(row, col + 1) ~= "=" then "right" else "middle"), x, y, 1)
            elseif c == "?" then
                sprite("block_coin", x, y, 2)
            elseif c == "!" then
                sprite("block_exclamation", x, y, 2)
            elseif c == "o" then
                sprite("coin_gold", x, y, 4, { Clip = { name = "coin", time = col * 0.07 }, Bob = { reach = 5, at = col * 0.4, home = y } })
            elseif c == "*" then
                sprite("gem_blue", x, y, 4, { Bob = { reach = 7, at = 1, home = y } })
            elseif STANDS[c] then
                sprite(STANDS[c], x, y, 2)
            end
        end
    end
    sprite("flag_green_a", 53.5 * TILE, 5.5 * TILE, 2, { Clip = { name = "flag" } })
    sprite("torch_on_a", 58.5 * TILE, 5.5 * TILE, 2, { Clip = { name = "torch" } })

    -- The creatures that walk: movers, each with its flipbook, turning at a wall, a drop
    -- or the end of its own stretch.
    local function walker(frame, clip, col, high, reach, speed)
        local x = (col - 0.5) * TILE
        sprite(frame, x, high * TILE + 23, 4, {
            Clip = { name = clip, time = col * 0.1 },
            Collider = { shape = "capsule", w = 36, h = 44 },
            Mover = { step = 4 },
            Pacer = { reach = reach, speed = speed, way = 1, home = x },
        })
    end
    walker("slime_normal_walk_a", "slime", 4.5, 2, 40, 26)
    walker("snail_walk_a", "snail", 28, 7, 200, 12)
    walker("ladybug_walk_a", "ladybug", 27, 2, 80, 34)
    walker("mouse_walk_a", "mouse", 58, 5, 60, 50)
    -- Those that fly or swim keep to their own air and water: a home, a reach, a bob.
    local function drifter(frame, clip, x, y, reach, speed, bob)
        sprite(frame, x, y, 4, { Clip = { name = clip, time = x * 0.01 }, Pacer = { reach = reach, speed = speed, home = x, level = y, bob = bob } })
    end
    drifter("bee_a", "bee", 7 * TILE, 7.7 * TILE, 150, 70, 10)
    drifter("bee_a", "bee", 23 * TILE, 7.8 * TILE, 110, 60, 9)
    drifter("fly_a", "fly", 34 * TILE, 7.6 * TILE, 100, 90, 10)
    drifter("bee_a", "bee", 57 * TILE, 7.9 * TILE, 120, 75, 8)
    drifter("fish_blue_swim_a", "fish", 11 * TILE, 0.9 * TILE, 20, 20, 5)
    drifter("fish_blue_swim_a", "fish", 22 * TILE, 0.9 * TILE, 48, 30, 6)
    drifter("fish_blue_swim_a", "fish", 38 * TILE, 0.9 * TILE, 48, 34, 5)
    -- A frog at the far end, and a snail up on the ledge (above), which turns at its drops.
    sprite("frog_idle", 61.5 * TILE, 5 * TILE + 20, 4, { Clip = { name = "frog" } })
    -- A friend waiting by the flag: solid, so the hero stops beside and not inside.
    sprite("character_pink_idle", 55.2 * TILE, 5 * TILE + 44, 4, { Collider = { shape = "capsule", w = 44, h = 88 } })
end

-- Whether a walker at x, y going `way` has a wall just ahead, or no ground to step on.
local function blocked(thing, x, y, half, tall, way)
    local wall = physics.linecast(x, y, x + way * (half + 10), y, nil, thing)
    local floor = physics.linecast(x + way * (half + 6), y, x + way * (half + 6), y - tall / 2 - 20, nil, thing)
    return wall ~= nil, floor == nil
end

function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local t = n / 60

    -- The creatures: walkers turn at a wall or a drop; the others drift about their homes.
    local walkers = {}
    for _, pacer in each("Pacer") do
        if has(pacer, "Mover") then
            local x, y = get(pacer, "Transform", "x"), get(pacer, "Transform", "y")
            local way = get(pacer, "Pacer", "way")
            local wall, drop = blocked(pacer, x, y, 18, 44, way)
            local strayed = (x - get(pacer, "Pacer", "home")) * way > get(pacer, "Pacer", "reach")
            if get(pacer, "Mover", "grounded") and (wall or drop or strayed) then
                way = -way
                set(pacer, "Pacer", "way", way)
            end
            set(pacer, "Mover", "vx", way * get(pacer, "Pacer", "speed"))
            set(pacer, "Mover", "vy", if get(pacer, "Mover", "grounded") then 0 else math.max(get(pacer, "Mover", "vy") - GRAVITY * dt, -900))
            set(pacer, "Sprite", "flip_x", way > 0)
            table.insert(walkers, { x = x, y = y })
        else
            local reach, speed = get(pacer, "Pacer", "reach"), get(pacer, "Pacer", "speed")
            local phase = t * speed / reach + get(pacer, "Pacer", "home") * 0.01
            set(pacer, "Transform", "x", get(pacer, "Pacer", "home") + math.sin(phase) * reach)
            set(pacer, "Transform", "y", get(pacer, "Pacer", "level") + math.sin(phase * 2.3) * get(pacer, "Pacer", "bob"))
            set(pacer, "Sprite", "flip_x", math.cos(phase) > 0)
        end
    end
    for _, thing in each("Bob") do
        set(thing, "Transform", "y", get(thing, "Bob", "home") + math.sin(t * 3 + get(thing, "Bob", "at")) * get(thing, "Bob", "reach"))
    end

    -- The hero: runs right; jumps at a drop, a wall, or a walker near ahead; stops at the flag.
    local hero = find("hero")
    local x, y = get(hero, "Transform", "x"), get(hero, "Transform", "y")
    local grounded = get(hero, "Mover", "grounded")
    local arrived = x > 52.4 * TILE
    local vy = if grounded then 0 else math.max(get(hero, "Mover", "vy") - GRAVITY * dt, -1200)
    if grounded and not arrived then
        local wall, drop = blocked(hero, x, y, 22, 88, 1)
        local near = false
        for _, other in walkers do
            if other.x > x and other.x - x < 150 and math.abs(other.y - y) < 80 then near = true end
        end
        if wall or drop or near then vy = JUMP end
    end
    set(hero, "Mover", "vx", if arrived then 0 else RUN * math.min(1, 0.4 + t))
    set(hero, "Mover", "vy", vy)
    local clip = if grounded and not arrived then "walk" else ""
    if get(hero, "Clip", "name") ~= clip then
        set(hero, "Clip", "name", clip)
        set(hero, "Clip", "time", 0)
    end
    if arrived then
        set(hero, "Sprite", "frame", "character_green_front")
    elseif not grounded then
        set(hero, "Sprite", "frame", "character_green_jump")
    end
    -- The proof of it: how many steps the hero was inside something solid. It stays 0.
    state.inside = (state.inside or 0) + #physics.overlap(x, y, 36, 76, nil, hero)

    -- The camera keeps the hero a third of the way in; the sky's pictures stay on it and
    -- slide at their own speeds.
    local camera = find("camera")
    local cx = math.max(480, math.min(x + 180, #MAP[1] * TILE - 480))
    cx = math.floor(cx + 0.5)
    set(camera, "Transform", "x", cx)
    for name, rate in { clouds = 0.1, hills = 0.25 } do
        local layer = find(name)
        set(layer, "Transform", "x", cx)
        -- The picture is drawn at half size: two of its pixels to a unit.
        set(layer, "Sprite", "src_x", math.floor(((cx - 480) * rate + t * (if name == "clouds" then 5 else 0)) * 2))
    end
end
