-- Plays The Last Lamplighter from the title to morning, so that `frost playtest` can say
-- after a change whether it can still be won. A pilot is a hand on the controller: it reads
-- what main.luau keeps in `state`, holds the game's own inputs, and can change nothing else.
-- What it held is kept as a recording that plays again without it.
--
-- `step` is called before each step of the game. Every input is at rest until it is held,
-- and has to be held anew each time.
--
-- How it plays: the pointer is on the foe that will be here first, led by how that foe
-- moves, and of nine ways to go it takes the one that stays furthest from everything that
-- will be near in the next half second.

local LEFT, RIGHT, BOTTOM, TOP = 18, 302, 18, 154 -- where the lamplighter can stand
-- How far things go in a step, as someone who has played it knows.
local WALK, BOLT, DASH = 66 / 60, 230 / 60, 170 / 60
local SPEED = { m = 26 / 60, w = 42 / 60, r = 22 / 60 }
local REACH = { m = 20, w = 19, r = 22 } -- nearer than this to a foe is too near
local AHEAD = { 4, 8, 12, 16, 20, 26, 32 } -- the steps to come that it looks at

local WAYS = {}
for x = -1, 1 do
    for y = -1, 1 do
        table.insert(WAYS, { x = x, y = y })
    end
end

-- What it knows from the step before. A pilot may keep what it likes in a local: nothing of
-- it is part of the game.
local going = WAYS[1]
local aim_x, aim_y = 0, 0
local before = {} -- each foe as it was, by its entity

local function far(ax, ay, bx, by)
    return math.sqrt((ax - bx) ^ 2 + (ay - by) ^ 2)
end

-- Points at what matters most, and says whether there is anything to shoot at.
local function aim(game)
    local hero, boss = game.hero, game.boss
    local target, soonest = nil, math.huge
    for _, foe in game.foes do
        -- In how many steps it could be here; a ram's run is worth four of its walks.
        local steps = far(foe.x, foe.y, hero.x, hero.y) / SPEED[foe.kind]
        if foe.kind == "r" then
            steps /= 4
        end
        if steps < soonest then
            target, soonest = foe, steps
        end
    end
    if boss and boss.dying == 0 and soonest > 100 then
        target = boss
    end
    if target then
        -- Where it will be when a bolt gets there, on the two axes of the pointer: -1 to 1
        -- across the frame, which shows the yard's 320 by 180. In steps of a two hundredth,
        -- so a pointer that rests holds one value and the recording stays short.
        local was = before[target.e] or target
        local lead = far(target.x, target.y, hero.x, hero.y) / BOLT
        local x, y = target.x + (target.x - was.x) * lead, target.y + (target.y - was.y) * lead
        aim_x = math.clamp(math.round((x / 160 - 1) * 200) / 200, -1, 1)
        aim_y = math.clamp(math.round((y / 90 - 1) * 200) / 200, -1, 1)
    end
    before = {}
    for _, foe in game.foes do
        before[foe.e] = foe
    end
    if boss then
        before[boss.e] = boss
    end
    return target ~= nil
end

-- How bad it is to stand at x, y when `foe` has had `steps` more steps.
local function near_foe(foe, x, y, steps)
    local bad, fx, fy = 0, foe.x, foe.y
    if foe.act == "wind" or foe.act == "dash" then
        -- A ram runs a straight line, and the whole of it is to be kept off.
        local ran = if foe.act == "wind" then math.max(0, steps - foe.left) else math.min(steps, foe.left)
        fx, fy = fx + foe.dx * ran * DASH, fy + foe.dy * ran * DASH
        local px, py = x - foe.x, y - foe.y
        local along, off = px * foe.dx + py * foe.dy, math.abs(px * foe.dy - py * foe.dx)
        if along > 0 and along < 100 and off < 18 then
            bad = (18 - off) * 30
        end
    else
        -- The others come on.
        local gap = math.max(far(x, y, fx, fy), 0.001)
        local come = math.min(gap, SPEED[foe.kind] * steps) / gap
        fx, fy = fx + (x - fx) * come, fy + (y - fy) * come
    end
    local gap = far(x, y, fx, fy)
    return bad + math.max(0, REACH[foe.kind] - gap) * 60, 900 / (gap * gap + 60)
end

-- How bad it is to stand at x, y `steps` from now.
local function danger(game, x, y, steps)
    local soon = if steps <= 12 then 1.6 else 1
    local bad = 0
    for _, foe in game.foes do
        local hit, crowd = near_foe(foe, x, y, steps)
        bad += hit * soon + crowd
    end
    for _, orb in game.orbs do
        bad += math.max(0, 12 - far(x, y, orb.x + orb.vx * steps, orb.y + orb.vy * steps)) * 70 * soon
    end
    local boss = game.boss
    if boss then
        -- Near enough to hit it, and out of its arms.
        local gap = far(x, y, boss.x, boss.y)
        bad += math.max(0, 62 - gap) * 20 + math.abs(gap - 85) * 0.05
    end
    -- Not into a corner, and rather in the middle.
    local edge = math.min(x - LEFT, RIGHT - x, y - BOTTOM, TOP - y)
    return bad + math.max(0, 22 - edge) * 1.6 + far(x, y, 160, if boss then 60 else 90) * 0.015
end

-- The best of the nine ways to go.
local function walk(game)
    local hero = game.hero
    -- The gift nearest to him, and how much he wants it: a heart most, when one is missing.
    local gift, want = nil, 0
    for _, pick in game.picks do
        if not gift or far(pick.x, pick.y, hero.x, hero.y) < far(gift.x, gift.y, hero.x, hero.y) then
            gift, want = pick, if pick.kind == 1 and hero.hp < 5 then 0.72 else 0.32
        end
    end
    local best, least = going, math.huge
    for _, way in WAYS do
        local long = math.max(1, math.sqrt(way.x ^ 2 + way.y ^ 2))
        local dx, dy = way.x / long * WALK, way.y / long * WALK
        local cost = if way == going then -2.5 else 0 -- no dithering
        for _, steps in AHEAD do
            local x = math.clamp(hero.x + dx * steps, LEFT, RIGHT)
            local y = math.clamp(hero.y + dy * steps, BOTTOM, TOP)
            cost += danger(game, x, y, steps)
        end
        if gift then
            cost += far(hero.x + dx * 20, hero.y + dy * 20, gift.x, gift.y) * want
        end
        if cost < least then
            best, least = way, cost
        end
    end
    going = best
end

function step()
    local game = script.state("main.luau")
    if game.mode == "title" then
        -- Pressed, not held: the title is left by a press once it has settled.
        if game.wait > 30 and game.wait % 2 == 0 then
            input.hold("start")
        end
    elseif game.mode == "play" then
        input.hold("fire", aim(game))
        input.hold("aim_x", aim_x)
        input.hold("aim_y", aim_y)
        walk(game)
        input.hold("move_x", going.x)
        input.hold("move_y", going.y)
    end
end
