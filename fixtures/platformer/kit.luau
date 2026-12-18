-- kit.luau: what a small 2D game needs and the engine leaves to scripts.
--
--   local kit = library("kit.luau")
--
-- It is a library, not part of the engine: copy it into a project, list it under
-- `libraries`, and change it. Nothing here keeps anything between steps. What must be
-- remembered (a timer, a key that was down) lives in a table the caller hands in, and
-- that table belongs in the script's `state`, so a rollback or a reload cannot lose it.
--
-- Numbers and easing     clamp, approach, lerp, round, ease.*, tween
-- Timers and keys        tick, pressed, jump
-- Boxes                  overlap
-- Sprites                frame, loop
-- Text                   text_size
-- Tilemaps               map, char, solid, cells, put, write, move
-- Camera                 follow

local kit = {}

-- Numbers and easing ---------------------------------------------------------------

function kit.clamp(value, low, high)
    return math.max(low, math.min(high, value))
end

-- `value` moved toward `target` by at most `by`, never past it.
function kit.approach(value, target, by)
    if value < target then
        return math.min(value + by, target)
    end
    return math.max(value - by, target)
end

function kit.lerp(a, b, t)
    return a + (b - a) * t
end

-- The nearest whole number. Sprites drawn at whole units keep their pixels sharp.
function kit.round(value)
    return math.floor(value + 0.5)
end

-- Easing: each takes 0 to 1 and gives 0 to 1 (out_back goes a little past 1 on its way).
-- They multiply and never call a power or a sine, whose last digits differ between
-- machines: a game that eases what it simulates still replays the same everywhere.
kit.ease = {}

function kit.ease.linear(t)
    return t
end

function kit.ease.in_quad(t)
    return t * t
end

function kit.ease.out_quad(t)
    return 1 - (1 - t) * (1 - t)
end

function kit.ease.in_out(t)
    return t * t * (3 - 2 * t)
end

function kit.ease.out_cubic(t)
    local u = 1 - t
    return 1 - u * u * u
end

function kit.ease.out_back(t)
    local u = t - 1
    return 1 + 2.70158 * u * u * u + 1.70158 * u * u
end

-- The value `t` of the way from `a` to `b`, eased. `t` outside 0 to 1 is held at the end.
function kit.tween(a, b, t, ease)
    return kit.lerp(a, b, (ease or kit.ease.linear)(kit.clamp(t, 0, 1)))
end

-- Timers and keys -------------------------------------------------------------------

-- Counts `store[name]` down by `by` and stops at 0. True on the step it gets there.
-- Start a timer by writing to it: store.name = 0.5.
function kit.tick(store, name, by)
    local left = store[name] or 0
    if left <= 0 then
        return false
    end
    left = math.max(0, left - by)
    store[name] = left
    return left == 0
end

-- True on the step `held` turns true: a press, where input.held is a hold.
function kit.pressed(store, name, held)
    local was = store[name] or false
    store[name] = held
    return held and not was
end

-- True on the step a jump should start, for a jump that forgives: a press up to
-- `buffer` seconds before landing still jumps, and so does one up to `coyote` seconds
-- after walking off a ledge. `pressed` is true on the step the key goes down and `air`
-- is how long the hero has been off the ground: get(hero, "Mover", "air").
function kit.jump(store, pressed, air, dt, coyote, buffer)
    if air == 0 then
        store.jumped = false
    end
    store.jump = if pressed then buffer or 0.1 else math.max(0, (store.jump or 0) - dt)
    if store.jump > 0 and air <= (coyote or 0.1) and not store.jumped then
        store.jump, store.jumped = 0, true
        return true
    end
    return false
end

-- Boxes -----------------------------------------------------------------------------

-- Whether two boxes touch. A box is its centre and half its width and height.
function kit.overlap(ax, ay, ahw, ahh, bx, by, bhw, bhh)
    return math.abs(ax - bx) < ahw + bhw and math.abs(ay - by) < ahh + bhh
end

-- Sprites ---------------------------------------------------------------------------

-- Shows the cell at `column`, `row` of a sheet cut into cells of `width` by `height`
-- pixels (`height` defaults to `width`, `row` to 0).
function kit.frame(entity, column, width, row, height)
    set(entity, "Sprite", "src_x", column * width)
    set(entity, "Sprite", "src_y", (row or 0) * (height or width))
end

-- Which of `frames` frames is showing `time` seconds into a loop played at `rate` a second.
function kit.loop(time, rate, frames)
    return math.floor(time * rate) % frames
end

-- Text -----------------------------------------------------------------------------

-- The width and height in units of `text` drawn by a `Text` of this `size`: a letter is
-- 5 font pixels wide and 8 high, the next starts 6 further on and the next line 10 down.
function kit.text_size(text, size)
    local widest, lines, letters = 0, 1, 0
    for at = 1, #text do
        if string.byte(text, at) == 10 then
            lines += 1
            letters = 0
        else
            letters += 1
            widest = math.max(widest, letters)
        end
    end
    return math.max(0, widest * 6 - 1) * size, (lines * 10 - 2) * size
end

-- Tilemaps ---------------------------------------------------------------------------

-- Reads an entity's Tilemap once into a table the other functions take (`tile` is a
-- tile's width, `tall` its height). `solid` is the characters a body cannot enter. Rows
-- are counted from the bottom, columns from the left, both from 0. Read it again after
-- anything else changes the Tilemap.
function kit.map(entity, solid)
    local map = {
        entity = entity,
        tile = get(entity, "Tilemap", "tile"),
        tall = get(entity, "Tilemap", "tile_h"),
        x = get(entity, "Transform", "x"),
        y = get(entity, "Transform", "y"),
        rows = {},
        solid = {},
        width = 0,
    }
    if map.tall == 0 then
        map.tall = map.tile
    end
    local lines = string.split(get(entity, "Tilemap", "rows"), "\n")
    if lines[#lines] == "" then
        table.remove(lines)
    end
    map.height = #lines
    for at, line in lines do
        map.rows[#lines - at] = line
        map.width = math.max(map.width, #line)
    end
    for at = 1, #solid do
        map.solid[string.byte(solid, at)] = true
    end
    return map
end

-- The byte of the tile at a column and row, or nil outside the map.
local function byte_at(map, column, row)
    local line = map.rows[row]
    return line and column >= 0 and string.byte(line, column + 1) or nil
end

-- The character of the tile at a world position, or "" outside the map.
function kit.char(map, x, y)
    local byte = byte_at(map, math.floor((x - map.x) / map.tile), math.floor((y - map.y) / map.tall))
    return byte and string.char(byte) or ""
end

-- Whether the tile at a world position is solid.
function kit.solid(map, x, y)
    local byte = byte_at(map, math.floor((x - map.x) / map.tile), math.floor((y - map.y) / map.tall))
    return byte ~= nil and map.solid[byte] == true
end

-- Every tile whose character is one of `chars`, top row first: { char, column, row, x, y },
-- x and y the world position of the tile's centre. For finding where a level puts its
-- things.
function kit.cells(map, chars)
    local wanted, found = {}, {}
    for at = 1, #chars do
        wanted[string.byte(chars, at)] = true
    end
    for row = map.height - 1, 0, -1 do
        local line = map.rows[row]
        for at = 1, #line do
            if wanted[string.byte(line, at)] then
                table.insert(found, {
                    char = string.sub(line, at, at),
                    column = at - 1,
                    row = row,
                    x = map.x + (at - 0.5) * map.tile,
                    y = map.y + (row + 0.5) * map.tall,
                })
            end
        end
    end
    return found
end

-- Changes the tile at a column and row in the table. `kit.write` puts the table's rows
-- back into the world, where the renderer and everything else read them.
function kit.put(map, column, row, char)
    local line = map.rows[row]
    if line and column >= 0 and column < #line then
        map.rows[row] = string.sub(line, 1, column) .. char .. string.sub(line, column + 2)
    end
end

function kit.write(map)
    local lines = {}
    for row = map.height - 1, 0, -1 do
        table.insert(lines, map.rows[row])
    end
    set(map.entity, "Tilemap", "rows", table.concat(lines, "\n") .. "\n")
end

-- Whether a solid tile lies in the columns and rows given, ends included.
local function blocked(map, first_column, last_column, first_row, last_row)
    for row = first_row, last_row do
        for column = first_column, last_column do
            local byte = byte_at(map, column, row)
            if byte and map.solid[byte] then
                return true
            end
        end
    end
    return false
end

-- Moves a body by (dx, dy) and stops it at solid tiles: sideways first, then up or down.
-- A body is a table with its centre `x`, `y` and half sizes `hw`, `hh`; x and y are
-- changed in place. Returns whether it was stopped sideways, and whether it was stopped
-- up or down. A move is one step's worth, less than a tile, and the body starts clear.
function kit.move(map, body, dx, dy)
    local tile, tall, hit_x, hit_y = map.tile, map.tall, false, false
    -- The tile an edge is in. An edge that only touches a tile's side is not in it.
    local function low(edge, side)
        return math.floor(edge / side)
    end
    local function high(edge, side)
        return math.ceil(edge / side) - 1
    end
    if dx ~= 0 then
        body.x += dx
        local bottom, top = low(body.y - body.hh - map.y, tall), high(body.y + body.hh - map.y, tall)
        if dx > 0 then
            local column = high(body.x + body.hw - map.x, tile)
            if blocked(map, column, column, bottom, top) then
                body.x, hit_x = map.x + column * tile - body.hw, true
            end
        else
            local column = low(body.x - body.hw - map.x, tile)
            if blocked(map, column, column, bottom, top) then
                body.x, hit_x = map.x + (column + 1) * tile + body.hw, true
            end
        end
    end
    if dy ~= 0 then
        body.y += dy
        local left, right = low(body.x - body.hw - map.x, tile), high(body.x + body.hw - map.x, tile)
        if dy > 0 then
            local row = high(body.y + body.hh - map.y, tall)
            if blocked(map, left, right, row, row) then
                body.y, hit_y = map.y + row * tall - body.hh, true
            end
        else
            local row = low(body.y - body.hh - map.y, tall)
            if blocked(map, left, right, row, row) then
                body.y, hit_y = map.y + (row + 1) * tall + body.hh, true
            end
        end
    end
    return hit_x, hit_y
end

-- Camera ----------------------------------------------------------------------------

-- Moves `eye` (a table with x and y) a share of the way to a target each step and keeps
-- it inside `bounds` ({ left, right, bottom, top } of where the eye may be), then puts
-- the camera entity there, on a `grain` of a world unit (1 / zoom keeps pixels sharp).
function kit.follow(camera, eye, x, y, share, bounds, grain)
    eye.x = kit.clamp(eye.x + (x - eye.x) * share, bounds.left, bounds.right)
    eye.y = kit.clamp(eye.y + (y - eye.y) * share, bounds.bottom, bounds.top)
    set(camera, "Transform", "x", kit.round(eye.x / grain) * grain)
    set(camera, "Transform", "y", kit.round(eye.y / grain) * grain)
end

return kit
