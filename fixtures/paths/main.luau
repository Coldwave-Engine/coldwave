-- Four walkers, each with a list of places to go to in turn. A walker asks for a path
-- (`nav.request`), waits for it (`nav.path` is nil until it is found, a step or more
-- later), walks it at a fixed speed, and asks for the next when it arrives or when the
-- path it was given was partial and it has walked that. The paths are kept in `state`,
-- so a snapshot holds them.

local SPEED = 120

-- Where each walker goes, by its name. Ben's second place is inside the closed room.
local PLACES = {
    ada = { { 600, 320 }, { 40, 40 }, { 330, 320 } },
    ben = { { 600, 180 }, { 456, 180 }, { 40, 320 } },
    cy = { { 150, 180 }, { 280, 200 }, { 600, 100 } },
    dot = { { 40, 200 }, { 600, 40 }, { 300, 60 } },
}

state.n = state.n or 0
state.paths = state.paths or {}

-- A path that crosses a collider is the engine's mistake: the game stops on it.
local function check(name, points)
    for at = 2, #points do
        local a, b = points[at - 1], points[at]
        local hit = physics.linecast(a.x, a.y, b.x, b.y)
        if hit and hit.entity ~= find("drifter") then
            error(`{name}'s path crosses a collider between {a.x},{a.y} and {b.x},{b.y}`)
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
    local x, y = get(walker, "Transform", "x"), get(walker, "Transform", "y")
    if path then
        local left = SPEED * dt
        while left > 0 and path.at <= #path.points do
            local to = path.points[path.at]
            local dx, dy = to.x - x, to.y - y
            local far = math.sqrt(dx * dx + dy * dy)
            if far <= left then
                x, y, left = to.x, to.y, left - far
                path.at += 1
            else
                x, y = x + dx / far * left, y + dy / far * left
                left = 0
            end
        end
        set(walker, "Transform", "x", x)
        set(walker, "Transform", "y", y)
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
    -- waits half a second first, for a door to open.
    if not path and get(walker, "Walker", "asked") == 0 and state.n % 30 == 0 then
        local to = PLACES[name][get(walker, "Walker", "goal")]
        set(walker, "Walker", "asked", nav.request(x, y, to[1], to[2]))
    end
end

function step(dt)
    state.n += 1
    if state.n == 300 then
        local walls = find("walls")
        set(walls, "Tilemap", "rows", (string.gsub(get(walls, "Tilemap", "rows"), "D", ".")))
    end
    if state.n == 420 then
        despawn(find("gate"))
    end
    local drifter = find("drifter")
    local dx = get(drifter, "Transform", "x")
    if dx < 440 then
        set(drifter, "Body", "vx", 20)
    elseif dx > 600 then
        set(drifter, "Body", "vx", -20)
    end
    for _, name in { "ada", "ben", "cy", "dot" } do
        walk(find(name), name, dt)
    end
    -- An ask that is cancelled is never answered, and its number is not given again.
    if state.n == 10 then
        state.dropped = nav.request(40, 40, 600, 320)
        assert(nav.cancel(state.dropped) and not nav.cancel(state.dropped))
    end
end
