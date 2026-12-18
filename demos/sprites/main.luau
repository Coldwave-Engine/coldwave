-- The reference scene: `tuning.count` critters bounce about the frame. Each is drawn from
-- one page (`tuning.pages = 1`) or from one of four taken round in turn (4), the same
-- pixels either way; half see-through (`see = 1`); on `layers` layers taken round in turn;
-- ordered by height in each (`ysort = 1`); standing still (`still = 1`); or moved by the
-- engine's own tweens, to and fro, with no script after they are made (`tween = 1`). The motion is
-- worked out a column at a time: one call reads each column and one writes it back, for all
-- of them, whatever their number (`scalar.luau` makes the same moves with a call a field).

local SIZE = 32

local function spawned(k)
    -- Critter K's cell of the 32, the same on the sheet and on the four pages.
    local page, cell = k % 4, (k // 4) % 8
    local sprite = { w = SIZE, h = SIZE, src_w = 16, src_h = 16, layer = k % math.floor(tuning.layers) }
    if tuning.pages == 4 then
        sprite.image = "art/page" .. (page + 1) .. ".png"
        sprite.src_x, sprite.src_y = 16 * (cell % 4), 16 * (cell // 4)
    else
        sprite.image = "art/sheet.png"
        sprite.src_x, sprite.src_y = 16 * cell, 16 * page
    end
    local made = {
        Transform = { x = 16 + math.random() * 928, y = 16 + math.random() * 508 },
        Sprite = sprite,
        Critter = { vx = (math.random() - 0.5) * 500, vy = (math.random() - 0.5) * 500 },
    }
    if tuning.see == 1 then made.Opacity = { alpha = 0.5 } end
    if tuning.ysort == 1 then made.YSort = { foot = -SIZE / 2 } end
    local critter = spawn(made)
    if tuning.tween == 1 then
        tween(critter, "Transform", "x", 16 + math.random() * 928, 0.5 + math.random() * 2, { loop = "pingpong" })
        tween(critter, "Transform", "y", 16 + math.random() * 508, 0.5 + math.random() * 2, { loop = "pingpong", ease = "out_quad" })
    end
end

-- At most this many are made in a step, the first of them as the scene loads: a step's
-- script has a budget of calls (E0305), and a scene of many is made over a few steps.
local MADE = 20000

local function make()
    local upto = math.min(math.floor(tuning.count), state.made + MADE)
    for k = state.made, upto - 1 do spawned(k) end
    state.made = upto
end

function on_scene()
    state.made = 0
    make()
end

function step(dt)
    if state.made < tuning.count then make() return end
    if tuning.still == 1 or tuning.tween == 1 then return end
    local ids, xs, ys, vxs, vys = each("Critter", {"Transform.x", "Transform.y", "Critter.vx", "Critter.vy"})
    for i = 1, #ids do
        local p = (i - 1) * 8
        local vx, vy = buffer.readf64(vxs, p), buffer.readf64(vys, p) - 980 * dt
        local x = buffer.readf64(xs, p) + vx * dt
        local y = buffer.readf64(ys, p) + vy * dt
        if x < 16 then x = 16 vx = math.abs(vx) end
        if x > 944 then x = 944 vx = -math.abs(vx) end
        if y < 16 then
            y = 16
            vy = math.abs(vy) * 0.85
            if math.random() > 0.5 then vy += math.random() * 360 end
        end
        if y > 524 then y = 524 vy = -math.abs(vy) end
        buffer.writef64(xs, p, x)
        buffer.writef64(ys, p, y)
        buffer.writef64(vxs, p, vx)
        buffer.writef64(vys, p, vy)
    end
    set(ids, "Transform", "x", xs)
    set(ids, "Transform", "y", ys)
    set(ids, "Critter", "vx", vxs)
    set(ids, "Critter", "vy", vys)
end
