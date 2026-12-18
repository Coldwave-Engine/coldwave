-- Four walkers, each with a list of places to go to in turn, on three floors. A walker
-- asks for a path (`nav.request`), waits for it (`nav.path` is nil until it is found, a
-- step or more later), walks it at a fixed speed, and asks for the next when it arrives
-- or when the path it was given was partial and it has walked that. The paths are kept
-- in `state`, so a snapshot holds them.

local SPEED = 4
-- A walker's middle is this far over its feet, where a path's points are.
local HALF = 0.9

-- Where each walker goes, by its name: x, the floor's height, z. The second storey (6)
-- cannot be reached until the gate goes.
local PLACES = {
    ada = { { 10, 6, 3 }, { -11, 0, 3 }, { 0, 3, -3 } },
    ben = { { -11, 3, -3 }, { 8, 6, -3 }, { 11, 0, 3 } },
    cy = { { 11, 0, -3 }, { 0, 6, 0 }, { -6, 0, 2 } },
    dot = { { -8, 3, 0 }, { 3, 0, 3 }, { 10, 6, 0 } },
}

state.n = state.n or 0
state.paths = state.paths or {}

-- A path that crosses a collider is the engine's mistake: the game stops on it. Looked
-- for along each piece lifted to the height of a knee, over the steps of the stairs.
local function check(name, points)
    for at = 2, #points do
        local a, b = points[at - 1], points[at]
        local hit = physics.linecast(a.x, a.y + 0.6, a.z, b.x, b.y + 0.6, b.z)
        if hit and hit.entity ~= find("crate") then
            error(`{name}'s path crosses a collider between {a.x},{a.y},{a.z} and {b.x},{b.y},{b.z}`)
        end
    end
end

local function walk(walker, name, dt)
    local asked = get(walker, "Walker", "asked")
    if asked ~= 0 then
        local points, partial = nav.path(asked)
        if points then
            check(name, points)
            state.paths[name] = { at = 2, partial = partial, points = points }
            set(walker, "Walker", "asked", 0)
            set(walker, "Walker", "paths", get(walker, "Walker", "paths") + 1)
            if partial then
                set(walker, "Walker", "partial", get(walker, "Walker", "partial") + 1)
            end
        end
    end
    local path = state.paths[name]
    local x, y, z = get(walker, "Transform", "x"), get(walker, "Transform", "y") - HALF, get(walker, "Transform", "z")
    if path then
        local left = SPEED * dt
        while left > 0 and path.at <= #path.points do
            local to = path.points[path.at]
            local dx, dy, dz = to.x - x, to.y - y, to.z - z
            local far = math.sqrt(dx * dx + dy * dy + dz * dz)
            if far <= left then
                x, y, z, left = to.x, to.y, to.z, left - far
                path.at += 1
            else
                x, y, z = x + dx / far * left, y + dy / far * left, z + dz / far * left
                left = 0
            end
        end
        set(walker, "Transform", "x", x)
        set(walker, "Transform", "y", y + HALF)
        set(walker, "Transform", "z", z)
        set(walker, "Walker", "walked", get(walker, "Walker", "walked") + SPEED * dt - left)
        if path.at > #path.points then
            -- Arrived: on to the next place, unless the path stopped short of this one.
            if not path.partial then
                set(walker, "Walker", "goal", get(walker, "Walker", "goal") % #PLACES[name] + 1)
            end
            state.paths[name] = nil
            path = nil
        end
    end
    -- With no path and none asked for, ask: but a walker whose last path was partial
    -- waits half a second first, for the gate to go.
    if not path and get(walker, "Walker", "asked") == 0 and state.n % 30 == 0 then
        local to = PLACES[name][get(walker, "Walker", "goal")]
        set(walker, "Walker", "asked", nav.request(x, y + HALF, z, to[1], to[2] + HALF, to[3]))
    end
end

function step(dt)
    state.n += 1
    if state.n == 300 then
        despawn(find("gate"))
    end
    for _, name in { "ada", "ben", "cy", "dot" } do
        walk(find(name), name, dt)
    end
    -- An ask that is cancelled is never answered, and its number is not given again.
    if state.n == 10 then
        state.dropped = nav.request(0, 0.9, 0, 10, 0.9, 3)
        assert(nav.cancel(state.dropped) and not nav.cancel(state.dropped))
    end
end
