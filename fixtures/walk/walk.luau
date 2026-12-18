-- The hero walks by the arrow keys (left and right; up and down go away and towards the
-- viewer), jumps with space and crouches with C. The ghost walks to and fro, the lift
-- goes up and down, and what falls into the pit is put back at the start. `Tally` keeps
-- what the walk met.

local SPEED, JUMP, GRAVITY = 3, 5, 9.81

local function fall(mover, dt)
    if get(mover, "Mover", "grounded") then
        return 0
    end
    return math.max(get(mover, "Mover", "vy") - GRAVITY * dt, -20)
end

local function under_roof(mover)
    local x = get(mover, "Transform", "x")
    return x > 19.7 and x < 24.3
end

function step(dt)
    state.n = (state.n or 0) + 1
    local hero, ghost, lift, tally = find("hero"), find("ghost"), find("lift"), find("tally")

    -- Crouching takes the capsule from 1.8 to 1.0 about its middle, so its feet are kept
    -- on the ground by lowering its middle as much; standing back up does the opposite,
    -- and is refused by the engine where there is no room.
    local crouch = input.held("crouch")
    local tall = get(hero, "Collider", "h")
    -- Read as a 32-bit number, 1.8 is a hair under 1.8: compare with the middle.
    if crouch and tall > 1.4 then
        set(hero, "Collider", "h", 1.0)
        set(hero, "Transform", "y", get(hero, "Transform", "y") - 0.4)
    elseif not crouch and tall < 1.4 and not under_roof(hero) then
        set(hero, "Collider", "h", 1.8)
        set(hero, "Transform", "y", get(hero, "Transform", "y") + 0.4)
    end

    local vy = fall(hero, dt)
    if get(hero, "Mover", "grounded") and input.held("jump") then
        vy = JUMP
    end
    set(hero, "Mover", "vx", input.get("move_x") * SPEED)
    set(hero, "Mover", "vz", input.get("move_z") * SPEED)
    set(hero, "Mover", "vy", vy)

    -- The ghost turns round at either end of its walk.
    local gx = get(ghost, "Transform", "x")
    local way = state.way or -1
    if gx < 13.8 then way = 1 elseif gx > 15.6 then way = -1 end
    state.way = way
    set(ghost, "Mover", "vx", way * 1.5)
    set(ghost, "Mover", "vy", fall(ghost, dt))

    -- The lift: up for two seconds, still for one, down for two, still for one.
    local phase = state.n % 360
    set(lift, "Body", "vy", if phase < 120 then 1 elseif phase < 180 then 0 elseif phase < 300 then -1 else 0)

    -- What falls into the pit is put back at the start: a teleport.
    if get(hero, "Transform", "y") < -6 then
        set(hero, "Transform", "x", 0)
        set(hero, "Transform", "y", 0.9)
        set(hero, "Transform", "z", 0)
        set(hero, "Mover", "vy", 0)
        set(tally, "Tally", "respawns", get(tally, "Tally", "respawns") + 1)
    end

    -- What the walk met.
    local x, y = get(hero, "Transform", "x"), get(hero, "Transform", "y")
    if physics.ground(hero) == lift then
        set(tally, "Tally", "ridden", math.max(get(tally, "Tally", "ridden"), y))
    end
    if under_roof(hero) then
        set(tally, "Tally", "under_roof", get(tally, "Tally", "under_roof") + 1)
    end
    if math.abs(x - gx) < 0.3 then
        set(tally, "Tally", "passed", get(tally, "Tally", "passed") + 1)
    end
    set(tally, "Tally", "furthest", math.max(get(tally, "Tally", "furthest"), x))
    set(tally, "Tally", "leftmost", math.min(get(tally, "Tally", "leftmost"), x))
    set(find("camera"), "Transform", "x", x + 6)
end
