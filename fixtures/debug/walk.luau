-- The walker's rules. The line numbers here are the debugger tests' own: a test names
-- the lines it stops on, so a line added above them moves them.
local tally = library("tally.luau")

-- An upvalue of `advance`: the way the walker sets out. Which way it goes now is in `state`.
local heading = 1

local function advance(walker)
    local speed = get(walker, "Walker", "speed")
    local x = get(walker, "Transform", "x") + heading * state.way * speed
    if x > 150 or x < 10 then
        state.way = -state.way
        x = math.clamp(x, 10, 150)
        set(walker, "Walker", "turns", tally.count(state.seen, "turns"))
    end
    set(walker, "Transform", "x", x)
    return x
end

function on_scene(name)
    state.seen, state.way = { turns = 0, steps = 0 }, 1
end

function step(dt)
    local walker = find("walker")
    local x = advance(walker)
    local far = tally.most(state.seen, "far", math.abs(x - 80))
    set(walker, "Walker", "far", far)
    tally.count(state.seen, "steps")
end
