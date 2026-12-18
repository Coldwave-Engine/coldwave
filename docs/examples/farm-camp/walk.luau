-- A library for things that walk. Every walker is a thing with a capsule `Collider` and a
-- `Mover`, the engine's character: the script says the speed it wants each step, and the
-- physics moves it, slides it along whatever is solid and stands it on the ground; the
-- way to where it is going comes from the engine's navigation. Its
-- model is a thing under it (feet at the capsule's foot), which is turned to face the
-- way it goes. Two movers pass through each other, so `apart` keeps them a body apart.
-- The same file is in each of the farm's examples.

local walk = {}

local GRAVITY = 20
-- The proof shapes and whose they are: drawn only, so not kept in `state`.
local marks = {}

-- Sets what a mover wants this step: `vx`, `vz` across the ground, and falling when it
-- does not stand on something. `body`, when given, is turned towards the way it goes.
function walk.go(mover, body, vx, vz, dt)
    local vy = 0
    if not get(mover, "Mover", "grounded") then
        vy = math.max(get(mover, "Mover", "vy") - GRAVITY * dt, -20)
    end
    set(mover, "Mover", "vx", vx)
    set(mover, "Mover", "vy", vy)
    set(mover, "Mover", "vz", vz)
    if body and vx * vx + vz * vz > 0.01 then
        local x, y, z = get(body, "Transform", "x"), get(body, "Transform", "y"), get(body, "Transform", "z")
        local qx, qy, qz, qw = get(body, "Transform", "qx"), get(body, "Transform", "qy"), get(body, "Transform", "qz"), get(body, "Transform", "qw")
        local tx, ty, tz, tw = quat.look(vx, 0, vz)
        qx, qy, qz, qw = quat.slerp(qx, qy, qz, qw, tx, ty, tz, tw, math.min(1, dt * 5))
        place(body, x, y, z, qx, qy, qz, qw)
    end
end

-- Heads a mover for a place at a speed. Returns how far it still is.
function walk.towards(mover, body, tx, tz, speed, dt)
    local dx, dz = tx - get(mover, "Transform", "x"), tz - get(mover, "Transform", "z")
    local far = math.sqrt(dx * dx + dz * dz)
    if far > 0.05 then
        walk.go(mover, body, dx / far * speed, dz / far * speed, dt)
    else
        walk.go(mover, body, 0, 0, dt)
    end
    return far
end

-- Walks a mover round a list of places `{ x, z, wait? }`, by its `Walker`: which place
-- it is going to, its speed, a wait at each place, and the path it follows there. The way
-- to each place is asked of the engine's navigation (`nav.request`), which finds it round
-- everything solid that stands still; the answer comes a step or more later (`nav.path`),
-- and its points are kept in `paths`, a table of the script's `state` (a library has
-- none of its own), under the walker's `id`, so a snapshot holds them.
function walk.round(mover, body, places, dt, paths)
    local wait = get(mover, "Walker", "wait")
    if wait > 0 then
        set(mover, "Walker", "wait", wait - dt)
        walk.go(mover, body, 0, 0, dt)
        return
    end
    local key = tostring(get(mover, "Walker", "id"))
    local path = paths[key]
    if not path then
        local asked = get(mover, "Walker", "asked")
        if asked == 0 then
            local to = places[get(mover, "Walker", "to")]
            local x, y, z = get(mover, "Transform", "x"), get(mover, "Transform", "y"), get(mover, "Transform", "z")
            set(mover, "Walker", "asked", nav.request(x, y, z, to[1], y, to[2]))
        else
            local points = nav.path(asked)
            if points then
                set(mover, "Walker", "asked", 0)
                paths[key] = { at = 2, points = points }
            end
        end
        walk.go(mover, body, 0, 0, dt)
        return
    end
    local point = path.points[path.at]
    if not point or walk.towards(mover, body, point.x, point.z, get(mover, "Walker", "speed"), dt) < 0.3 then
        path.at += 1
        if path.at > #path.points then
            local to = places[get(mover, "Walker", "to")]
            paths[key] = nil
            set(mover, "Walker", "to", get(mover, "Walker", "to") % #places + 1)
            set(mover, "Walker", "wait", to[3] or 0.5)
        end
    end
end

-- Keeps movers apart: each pair nearer than their two half widths is pushed apart, a
-- little more the nearer they are. Call it after every mover has said what it wants.
function walk.apart(movers)
    for i = 1, #movers do
        local a = movers[i]
        local ax, az, ar = get(a, "Transform", "x"), get(a, "Transform", "z"), get(a, "Collider", "w") * get(a, "Transform", "sx") / 2
        for j = i + 1, #movers do
            local b = movers[j]
            local dx, dz = get(b, "Transform", "x") - ax, get(b, "Transform", "z") - az
            local room = ar + get(b, "Collider", "w") * get(b, "Transform", "sx") / 2 + 0.1
            local far = math.sqrt(dx * dx + dz * dz)
            if far < room and far > 0.001 then
                local push = (room - far) / room * 2.5
                local px, pz = dx / far * push, dz / far * push
                set(a, "Mover", "vx", get(a, "Mover", "vx") - px)
                set(a, "Mover", "vz", get(a, "Mover", "vz") - pz)
                set(b, "Mover", "vx", get(b, "Mover", "vx") + px)
                set(b, "Mover", "vz", get(b, "Mover", "vz") + pz)
            end
        end
    end
end

-- How many solid things a mover is inside of, by a capsule a little smaller than its
-- own asked of the physics (`physics.overlap`), not counting the `ground` it stands on:
-- 0 for a walker that went through nothing. A game counts it up for its proof.
function walk.inside(mover, ground)
    local x, y, z = get(mover, "Transform", "x"), get(mover, "Transform", "y"), get(mover, "Transform", "z")
    local scale = get(mover, "Transform", "sx")
    local w, h = get(mover, "Collider", "w") * scale * 0.9, get(mover, "Collider", "h") * scale * 0.8
    local inside = 0
    for _, thing in physics.overlap("capsule", x, y, z, w, h, nil, mover) do
        if thing ~= ground then inside += 1 end
    end
    return inside
end

-- For a proof picture (`tuning.proof` 1 or 2): every box, cylinder, capsule and ball
-- collider drawn as a see-through shape of its own size, the movers' in another colour.
-- Colliders made from a model (mesh, hull) and the ground are their own drawn shape.
function walk.show()
    local shapes = { box = "box", cylinder = "cylinder", capsule = "capsule", sphere = "sphere" }
    local shown = {}
    for _, thing in each("Collider") do
        local shape = shapes[get(thing, "Collider", "shape")]
        if shape and get(thing, "Transform", "sx") < 30 then
            table.insert(shown, thing)
        end
    end
    for _, thing in shown do
        local shape = get(thing, "Collider", "shape")
        local w, h, d = get(thing, "Collider", "w"), get(thing, "Collider", "h"), get(thing, "Collider", "d")
        local sx, sy, sz = get(thing, "Transform", "sx"), get(thing, "Transform", "sy"), get(thing, "Transform", "sz")
        if shape ~= "box" then d = w end
        if shape == "capsule" then h = h / 2 end
        if shape == "sphere" then h = w end
        local mover = has(thing, "Mover")
        local mark = spawn({
            Transform = { sx = w * sx, sy = h * sy, sz = d * sz },
            Mesh = { file = shape, tint = if mover then 0x30e0ff else 0xff40c0, blend = "blend", roughness = 1 },
            Opacity = { alpha = 0.45 },
            Emission = { color = if mover then 0x30e0ff else 0xff40c0, strength = 0.6 },
        })
        table.insert(marks, { mark = mark, of = thing })
    end
end

-- Each step of a proof run: the shapes follow their things.
function walk.follow()
    for _, pair in marks do
        place(pair.mark, get(pair.of, "Transform", "x"), get(pair.of, "Transform", "y"), get(pair.of, "Transform", "z"),
            get(pair.of, "Transform", "qx"), get(pair.of, "Transform", "qy"), get(pair.of, "Transform", "qz"), get(pair.of, "Transform", "qw"))
    end
end

-- For a proof picture of feet: the camera low and side-on beside a thing, `away` metres
-- from it, looking at its ankles. `foot` is how far its soles are under its place.
function walk.feet(camera, thing, foot, away)
    local x, y, z = get(thing, "Transform", "x"), get(thing, "Transform", "y") - foot, get(thing, "Transform", "z")
    local cx, cy, cz = x + away * 0.8, y + 0.5, z + away * 0.6
    local under = ground.at(cx, cz)
    if under then cy = math.max(cy, under.height + 0.4) end
    local qx, qy, qz, qw = quat.look(cx - x, cy - (y + 0.35), cz - z)
    place(camera, cx, cy, cz, qx, qy, qz, qw)
end

return walk
