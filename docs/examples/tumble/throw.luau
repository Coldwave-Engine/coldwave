-- Tumble: one key sends the ball at the tower, and the script counts what fell.

-- region tower
-- The tower: four rows of crates, each a box with a Body, so the physics moves it.
local ROWS = { { -0.85, 0, 0.85 }, { -0.42, 0.42 }, { -0.42, 0.42 }, { 0 } }

function on_scene(name)
    for row, xs in ROWS do
        for _, x in xs do
            spawn({
                Transform = { x = x, y = 0.4 + (row - 1) * 0.8, z = 0, sx = 0.8, sy = 0.8, sz = 0.8 },
                Mesh = { file = "box", tint = 0x9a6a3c, roughness = 0.8 },
                Body = {},
                Collider = { shape = "box", w = 1, h = 1, d = 1 },
                Crate = {},
            })
        end
    end
end
-- endregion

-- region throw
local SPEED = 9 -- metres a second, towards the tower

local function throw()
    if input.held("throw") and not state.thrown then
        state.thrown = true
        set(find("ball"), "Body", "vz", -SPEED)
    end
end
-- endregion

-- region count
-- A crate is down when it is lower than the bottom row stands, or off the tower's spot.
local function count()
    state.down = 0
    for _, crate in each("Crate", "Transform") do
        if get(crate, "Transform", "y") < 0.3 or math.abs(get(crate, "Transform", "z")) > 0.5 then
            state.down += 1
        end
    end
end
-- endregion

-- region step
function step(dt)
    throw()
    count()
end
-- endregion
