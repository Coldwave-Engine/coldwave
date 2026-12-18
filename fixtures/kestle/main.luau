-- Kestle at work: find the nearest thing still lying about, drive beside it, reach down,
-- squeeze it, carry it to its tray and set it down; then the next. Everything here is
-- read from the world each step and kept in `state`, so a snapshot put back plays on the
-- same. Its manner is motion: the head looks at what is next before the wheels move, it
-- stops and stares when something falls, the mast dips as it settles, a nod after each
-- thing put away, and the lamp on its back says what it is doing.

local bot = library("bot.luau")

-- What there is to tidy: kind (1 crate, 2 can, 3 scrap), where, and its turn about y.
local THINGS = {
    { kind = 1, model = "art/crate.glb", x = -1.0, z = 0.1, yaw = 20 },
    { kind = 2, model = "art/can.glb", x = 0.9, z = 0.35, yaw = 0 },
    { kind = 3, model = "art/pipe.glb", x = -0.25, z = 0.7, yaw = 65 },
    { kind = 1, model = "art/crate.glb", x = 1.55, z = 1.0, yaw = -25 },
    { kind = 2, model = "art/can.glb", x = -1.35, z = 1.2, yaw = 0 },
    { kind = 3, model = "art/gear.glb", x = 0.35, z = 1.2, yaw = 0 },
}

-- Each kind: its collider, mass (by density), the height of its middle lying at rest, the
-- height above the floor the fingers close at (as low as the bar they slide on clears its
-- top: the fingers are 0.09 long), and how its
-- turn matters to the grip (90: a box, closed across a face; 180: a pipe, across its axis;
-- 0: round, any way).
local KINDS = {
    { collider = { w = 0.15, h = 0.15, d = 0.15, friction = 0.7 }, density = 150, rest = 0.075, grip_y = 0.103, sym = 90 },
    { collider = { shape = "cylinder", w = 0.07, h = 0.12, friction = 0.6 }, density = 450, rest = 0.06, grip_y = 0.076, sym = 0 },
    { collider = { shape = "cylinder", w = 0.08, h = 0.14, friction = 0.6 }, density = 900, rest = 0.04, grip_y = 0.05, sym = 180 },
}
local GEAR = { collider = { shape = "cylinder", w = 0.13, h = 0.03, friction = 0.6 }, density = 1500, rest = 0.015, grip_y = 0.048, sym = 0 }

-- The trays, by kind: where the things go, three places along each.
local TRAYS = { { x = -1.2, z = -1.6 }, { x = 0.0, z = -1.6 }, { x = 1.2, z = -1.6 } }
local SLOTS = { -0.2, 0.2, 0.0 }

-- Lamp colours: calm while it looks and drives, warm while it carries, coral when a thing
-- falls, green when the yard is tidy.
local LAMP = { look = 0x9fd8cf, carry = 0xf2b45a, startle = 0xe07a5f, done = 0x9ccc7a }

-- What each phase is called on the readout.
local DOING = {
    wake = "Waking up", look = "Looking for the next thing", approach = "Driving over",
    line_up = "Lining up", pull_in = "Pulling in", settle = "Settling", reach = "Reaching",
    lower = "Reaching down", grip = "Gripping", lift = "Lifting", check = "Got it",
    carry = "Carrying it to its tray", carry_line = "Lining up at the tray", carry_in = "Pulling in at the tray",
    place = "Setting it down", release = "Letting go", judge = "Checking the tray",
    startle = "Something fell", unstick = "Backing off", home = "Going home", dock = "Backing into its dock",
    done = "All tidy",
}

local STOW = { 0.36, 0.16, 0.02 }

local function kind_of(i)
    if THINGS[i].model == "art/gear.glb" then
        return GEAR
    end
    return KINDS[THINGS[i].kind]
end

local function pos(e)
    return get(e, "Transform", "x"), get(e, "Transform", "y"), get(e, "Transform", "z")
end

-- The yaw (about y) of a direction a thing's own axis points in the world.
local function axis_yaw(e, ax, ay, az)
    local x, _, z = quat.rotate(get(e, "Transform", "qx"), get(e, "Transform", "qy"), get(e, "Transform", "qz"), get(e, "Transform", "qw"), ax, ay, az)
    return math.deg(math.atan2(x, z))
end

local function side(h)
    return math.cos(math.rad(h)), -math.sin(math.rad(h))
end
local function ahead(h)
    return math.sin(math.rad(h)), math.cos(math.rad(h))
end

-- The film's proof cards: with `--set film=1` the results of the sweep and the replay
-- (sweep/results.toml, written by sweep/sweep.py) are put where ui/proof.tsx reads them.
-- With film at 0, as the recorded run plays, nothing here runs.
local function fill_proof()
    local r = data("sweep/results.toml")
    local p = find("proof")
    set(p, "Proof", "steps", tostring(r.steps))
    set(p, "Proof", "run", r.run)
    for k, s in ipairs(r.sums) do
        set(p, "Proof", "a" .. k, tostring(s[1]))
        set(p, "Proof", "b" .. k, s[2])
    end
    set(p, "Proof", "at", tostring(r.at))
    set(p, "Proof", "snap", r.snapshot)
    set(p, "Proof", "again", r.again)
    for k, v in ipairs(r.variant) do
        local e = find("v" .. k)
        set(e, "Variant", "grip", v.grip)
        set(e, "Variant", "sorted", v.sorted)
        set(e, "Variant", "dropped", v.dropped)
        set(e, "Variant", "seconds", v.seconds)
    end
end

function on_scene(name)
    if tuning.film > 0 then
        fill_proof()
    end
    state.made = bot.make(-2.75, 0.0, 90)
    for i, t in ipairs(THINGS) do
        local k = kind_of(i)
        local c = table.clone(k.collider)
        c.layer = bot.THING
        local qx, qy, qz, qw = quat.turn(t.yaw, 0, 0)
        if t.model == "art/pipe.glb" then
            -- A pipe lies on its side: its axis turned from y to the yaw's direction.
            qx, qy, qz, qw = quat.turn(t.yaw, 90, 0)
        end
        spawn({
            name = "thing" .. i,
            Transform = { x = t.x, y = k.rest + 0.001, z = t.z, qx = qx, qy = qy, qz = qz, qw = qw },
            Mesh = { file = t.model },
            Collider = c,
            Body = { damping = 0.02 },
            Item = { kind = t.kind },
        })
    end
    -- The trays' floors and rims, which the physics holds.
    for _, tr in ipairs(TRAYS) do
        for _, r in ipairs({ { 0, -0.335, 0.9, 0.03 }, { 0, 0.335, 0.9, 0.03 }, { -0.435, 0, 0.03, 0.7 }, { 0.435, 0, 0.03, 0.7 } }) do
            spawn({
                Transform = { x = tr.x + r[1], y = 0.036, z = tr.z + r[2] },
                Collider = { w = r[3], h = 0.06, d = r[4] },
            })
        end
        spawn({ Transform = { x = tr.x, y = 0.006, z = tr.z }, Collider = { w = 0.9, h = 0.012, d = 0.7, friction = 0.7 } })
    end
    state.phase = "wake"
    state.t = 0 -- steps in this phase
    state.step = 0
    state.target = 0
    state.sorted = 0
    state.dropped = 0
    state.filled = { 0, 0, 0 }
    state.hand = { STOW[1], STOW[2] + 0.12, STOW[3] } -- where the fingers are asked to be, in the shell's frame
    state.roll = 0
    state.open = true
    state.v, state.w = 0, 0
    state.look = { 0, 0.5, 3 } -- what the head looks at, in the world
    state.mast = 0.04
    state.lamp = LAMP.look
    state.done_at = 0
    state.plan = {}
end

local function go(phase)
    state.phase = phase
    state.t = 0
end

-- Drives towards a speed and a turn with a gentle limit on how fast either changes, so the
-- shell does not jerk; what the wheels do with it is the physics'.
local function wheels(v, w)
    state.v += math.clamp(v - state.v, -0.02, 0.02)
    state.w += math.clamp(w - state.w, -8, 8)
    bot.drive(state.v, state.w)
end

local function cx()
    local c = find("k_chassis")
    return get(c, "Transform", "x"), get(c, "Transform", "z")
end

-- Drives to a point; true when there.
local function drive_to(tx, tz, fast, near)
    local x, z = cx()
    local dx, dz = tx - x, tz - z
    local dist = math.sqrt(dx * dx + dz * dz)
    if dist < near then
        wheels(0, 0)
        return math.abs(state.v) < 0.01
    end
    -- Steer round what lies in the way: each thing near and ahead pushes the wanted
    -- direction away from it, the nearer the harder; the trays' front rims too.
    local ux, uz = dx / dist, dz / dist
    for i = 1, #THINGS do
        if i ~= state.target or state.phase == "carry" then
            local e = find("thing" .. i)
            local ox, _, oz = pos(e)
            if not get(e, "Item", "sorted") and not (i == state.target and state.phase == "carry") then
                local rx, rz = x - ox, z - oz
                local d = math.sqrt(rx * rx + rz * rz)
                local ahead_of = -(rx * ux + rz * uz)
                if d < 0.85 and ahead_of > -0.1 and d < dist + 0.3 then
                    local push = (0.85 - d) / 0.85 * 1.6
                    ux += rx / d * push
                    uz += rz / d * push
                end
            end
        end
    end
    if z < -0.85 then
        uz += (-0.85 - z) * 8
    end
    local err = bot.wrap(math.deg(math.atan2(ux, uz)) - bot.heading())
    local w = math.clamp(err * 3, -120, 120)
    local v = 0
    if math.abs(err) < 40 then
        v = math.clamp(dist * 1.1, 0.06, fast) * math.cos(math.rad(err))
    end
    wheels(v, w)
    return false
end

-- Turns in place to a heading; true when there.
local function face(h)
    local err = bot.wrap(h - bot.heading())
    if math.abs(err) < 1.5 then
        wheels(0, 0)
        return math.abs(state.w) < 1
    end
    local w = math.clamp(err * 3, -120, 120)
    if math.abs(w) < 12 then
        w = if w > 0 then 12 else -12
    end
    wheels(0, w)
    return false
end

-- Moves the asked-for finger point toward a goal (in the shell's frame) at most `fast`
-- metres a second, in a straight line; true when there.
local function hand_to(gx, gy, gz, fast)
    local h = state.hand
    local dx, dy, dz = gx - h[1], gy - h[2], gz - h[3]
    local d = math.sqrt(dx * dx + dy * dy + dz * dz)
    local most = fast / 60
    if d <= most then
        state.hand = { gx, gy, gz }
        return true
    end
    state.hand = { h[1] + dx * most / d, h[2] + dy * most / d, h[3] + dz * most / d }
    return false
end

-- A world point's place in the shell's frame, for the hand.
local function hand_world(x, y, z)
    return bot.local_of(x, y, z)
end

local function in_tray(i)
    local e = find("thing" .. i)
    local x, y, z = pos(e)
    local tr = TRAYS[THINGS[i].kind]
    return math.abs(x - tr.x) < 0.43 and math.abs(z - tr.z) < 0.33 and y < 0.16
end

-- The next thing: of those not yet sorted and tried fewer than three times, the nearest
-- the trays, so the way back to them never crosses what is still lying about. A thing
-- that fell into its own tray is sorted; one that lies among the trays is out of reach.
local function choose()
    for i = 1, #THINGS do
        local e = find("thing" .. i)
        if not get(e, "Item", "sorted") then
            if in_tray(i) then
                set(e, "Item", "sorted", true)
                state.sorted += 1
                state.filled[THINGS[i].kind] += 1
            elseif get(e, "Transform", "z") < -1.0 then
                set(e, "Item", "tries", 3)
            end
        end
    end
    local best, far = 0, 1e9
    for i = 1, #THINGS do
        local e = find("thing" .. i)
        if not get(e, "Item", "sorted") and get(e, "Item", "tries") < 3 then
            local tx, _, tz = pos(e)
            local d = tz + 0.1 * math.abs(tx)
            if d < far then
                best, far = i, d
            end
        end
    end
    return best
end

-- Where to stand to reach a point with the arm (its side), facing `h`, and a point behind
-- that to come in from.
local function stand(px, pz, h, out)
    local sx, sz = side(h)
    local fx, fz = ahead(h)
    local gx, gz = px - out * sx, pz - out * sz
    return gx, gz, gx - 0.3 * fx, gz - 0.3 * fz
end

-- A heading to come in on whose standing place and the place behind it are clear of the
-- other things and inside the yard: the straight one first, then turned 30, 60 and 90
-- degrees either way.
local function clear_heading(i, px, pz, h0)
    for _, d in ipairs({ 0, 30, -30, 60, -60, 90, -90 }) do
        local h = h0 + d
        local gx, gz, bx, bz = stand(px, pz, h, 0.58)
        local ok = gx > -2.1 and gx < 2.3 and gz > -0.75 and gz < 2.3 and bz > -0.75
        for j = 1, #THINGS do
            if j ~= i and ok then
                local e = find("thing" .. j)
                if not get(e, "Item", "sorted") then
                    local ox, _, oz = pos(e)
                    for _, p in ipairs({ { gx, gz }, { bx, bz } }) do
                        if (p[1] - ox) * (p[1] - ox) + (p[2] - oz) * (p[2] - oz) < 0.6 * 0.6 then
                            ok = false
                        end
                    end
                end
            end
        end
        if ok then
            return h
        end
    end
    return h0
end

local function plan_for(px, pz, h, out)
    local gx, gz, bx, bz = stand(px, pz, h, out)
    state.plan = { gx = gx, gz = gz, bx = bx, bz = bz, h = h }
end

-- The roll that lines the fingers up with the thing held: the closing axis's yaw now, and
-- the nearest yaw that closes across a face (or a pipe's axis).
local function roll_for(i)
    local k = kind_of(i)
    if k.sym == 0 then
        return 0
    end
    local e = find("thing" .. i)
    local want
    if THINGS[i].model == "art/pipe.glb" then
        want = axis_yaw(e, 0, 1, 0) + 90
    else
        want = axis_yaw(e, 0, 0, 1)
    end
    local a, b = find("k_finger_a"), find("k_finger_b")
    local ax, _, az = pos(a)
    local bx, _, bz = pos(b)
    local now = math.deg(math.atan2(bx - ax, bz - az))
    local err = bot.wrap(want - now)
    local half = k.sym / 2
    while err > half do
        err -= k.sym
    end
    while err < -half do
        err += k.sym
    end
    -- A positive roll turns the hand about its own axis, which points down: clockwise seen
    -- from above, so the closing axis's yaw goes down by it.
    return bot.angle("roll", state.made) - err
end

local function held_by_hand(i)
    local e = find("thing" .. i)
    local x, y, z = pos(e)
    local gx, gy, gz = bot.grip_point()
    local k = kind_of(i)
    local dx, dy, dz = x - gx, y - (gy - (k.grip_y - k.rest)), z - gz
    return math.sqrt(dx * dx + dy * dy + dz * dz) < 0.07
end

-- Has anything fallen? A thing not held dropping fast.
local function falling()
    for i = 1, #THINGS do
        local letting_go = state.phase == "release" or state.phase == "judge"
        if i ~= state.target or (state.open and not letting_go) then
            local e = find("thing" .. i)
            if get(e, "Body", "vy") < -0.9 and get(e, "Transform", "y") > 0.05 then
                return i
            end
        end
    end
    return 0
end

local function startle(i)
    state.dropped += 1
    state.seen = i
    go("startle")
end

local PHASES = {}

-- Stuck: driving and not moving for a second. Back off a little, turning, then go on with
-- what it was doing.
local function stuck_check()
    local x, z = cx()
    local s = state.stuck
    if s == nil or state.step - s[3] >= 60 then
        if s ~= nil and math.abs(state.v) > 0.08 and (x - s[1]) * (x - s[1]) + (z - s[2]) * (z - s[2]) < 0.03 * 0.03 then
            state.resume = state.phase
            go("unstick")
        end
        state.stuck = { x, z, state.step }
    end
end

function PHASES.unstick()
    if state.t == 1 and state.target > 0 then
        local e = find("thing" .. state.target)
        set(e, "Item", "tries", get(e, "Item", "tries") + 1)
    end
    wheels(-0.2, 25)
    if state.t > 50 then
        wheels(0, 0)
        state.stuck = nil
        if state.resume == "approach" or state.resume == "pull_in" or state.resume == "line_up" then
            go("look")
        else
            go("carry")
        end
    end
end

-- Waking: the arm unfolds from how it was made to its stowed place, the head looks round.
function PHASES.wake()
    hand_to(STOW[1], STOW[2], STOW[3], 0.25)
    state.look = { 0.1 + 2 * math.sin(state.t / 25), 0.3, 1.5 + 2 * math.cos(state.t / 25) }
    state.mast = if state.t < 40 then 0 else 0.07
    if state.t > 100 then
        go("look")
    end
end

-- Looking for the next thing: the head turns to it first, then a short pause.
function PHASES.look()
    if state.t == 1 then
        state.target = choose()
        if state.target == 0 then
            state.done_at = state.step
            go("home")
            return
        end
    end
    local e = find("thing" .. state.target)
    local x, y, z = pos(e)
    state.look = { x, y, z }
    state.mast = 0.08
    -- Fingers closed while it drives: a narrower sweep when it turns beside things.
    state.open = false
    wheels(0, 0)
    hand_to(STOW[1], STOW[2], STOW[3], 0.3)
    if state.t > 30 then
        local rx, rz = cx()
        plan_for(x, z, clear_heading(state.target, x, z, math.deg(math.atan2(x - rx, z - rz))), 0.58)
        go("approach")
    end
end

-- Driving to the point behind where it will stand, then turning to face along, then in.
function PHASES.approach()
    local p = state.plan
    local e = find("thing" .. state.target)
    state.look = { pos(e) }
    state.mast = 0.05
    hand_to(STOW[1], STOW[2], STOW[3], 0.3)
    if drive_to(p.bx, p.bz, 0.7, 0.08) then
        go("line_up")
    end
    if state.t > 900 then
        set(e, "Item", "tries", get(e, "Item", "tries") + 1)
        go("look")
    end
end

function PHASES.line_up()
    local e = find("thing" .. state.target)
    state.look = { pos(e) }
    if face(state.plan.h) then
        go("pull_in")
    end
end

function PHASES.pull_in()
    local p = state.plan
    local e = find("thing" .. state.target)
    state.look = { pos(e) }
    local x, z = cx()
    local fx, fz = ahead(p.h)
    local along = (p.gx - x) * fx + (p.gz - z) * fz
    local err = bot.wrap(p.h - bot.heading())
    if along < 0.01 or state.t > 300 then
        wheels(0, 0)
        if math.abs(state.v) < 0.005 then
            go("settle")
        end
    else
        wheels(math.clamp(along * 2, 0.05, 0.35), math.clamp(err * 2, -20, 20))
    end
end

-- Stopped: the mast dips and comes back, as if it caught its breath.
function PHASES.settle()
    wheels(0, 0)
    state.mast = if state.t < 12 then 0.02 else 0.07
    if state.t > 24 then
        go("reach")
    end
end

-- Over the thing with the fingers open and lined up, then down to it.
function PHASES.reach()
    local i = state.target
    local e = find("thing" .. i)
    local x, y, z = pos(e)
    local k = kind_of(i)
    local gy = k.grip_y - k.rest
    local lx, ly, lz = hand_world(x, y + gy + 0.12, z)
    state.look = { x, y, z }
    state.open = true
    if not bot.reach(lx, ly, lz) then
        -- Out of reach: stand again from here.
        state.tries_reach = (state.tries_reach or 0) + 1
        set(e, "Item", "tries", get(e, "Item", "tries") + 1)
        go("look")
        return
    end
    state.roll = roll_for(i)
    if hand_to(lx, ly, lz, 0.3) and state.t > 30 then
        go("lower")
    end
end

function PHASES.lower()
    local i = state.target
    local e = find("thing" .. i)
    local x, y, z = pos(e)
    local k = kind_of(i)
    local gy = k.grip_y - k.rest
    local lx, ly, lz = hand_world(x, y + gy, z)
    state.roll = roll_for(i)
    state.mast = 0.04
    if hand_to(lx, ly, lz, 0.15) and state.t > 20 then
        go("grip")
    end
end

-- Squeezing: the fingers close with the grip's force until they stop.
function PHASES.grip()
    state.open = false
    if state.t > 30 then
        go("lift")
    end
end

function PHASES.lift()
    if state.t == 1 then
        -- From where the fingers are, which a thing under them may have stopped short.
        state.hand = { bot.local_of(bot.grip_point()) }
    end
    local h = state.hand
    local up = hand_to(h[1], 0.2, h[3], 0.2)
    state.lamp = LAMP.carry
    if up and state.t > 25 then
        local e = find("thing" .. state.target)
        if held_by_hand(state.target) and get(e, "Transform", "y") > kind_of(state.target).rest + 0.08 then
            go("check")
        else
            local e = find("thing" .. state.target)
            set(e, "Item", "tries", get(e, "Item", "tries") + 1)
            startle(state.target)
        end
    end
end

-- Held: a nod, then off to its tray.
function PHASES.check()
    hand_to(0.48, 0.18, 0.04, 0.25)
    state.mast = 0.08
    local gx, gy, gz = bot.grip_point()
    state.look = { gx, gy, gz }
    if state.t > 30 then
        local kind = THINGS[state.target].kind
        local tr = TRAYS[kind]
        local slot = SLOTS[state.filled[kind] % 3 + 1]
        state.drop = { tr.x + slot, tr.z + 0.12 }
        plan_for(state.drop[1], state.drop[2], 90, 0.66)
        go("carry")
    end
end

function PHASES.carry()
    local p = state.plan
    hand_to(0.48, 0.18, 0.04, 0.25)
    state.look = { state.drop[1], 0.1, state.drop[2] }
    state.mast = 0.06
    if drive_to(p.bx, p.bz, 0.6, 0.08) then
        go("carry_line")
    end
    if state.t > 1200 then
        go("carry_line")
    end
end

function PHASES.carry_line()
    state.look = { state.drop[1], 0.1, state.drop[2] }
    if face(state.plan.h) then
        go("carry_in")
    end
end

function PHASES.carry_in()
    local p = state.plan
    state.look = { state.drop[1], 0.1, state.drop[2] }
    local x, z = cx()
    local fx, fz = ahead(p.h)
    local along = (p.gx - x) * fx + (p.gz - z) * fz
    local err = bot.wrap(p.h - bot.heading())
    if along < 0.01 or state.t > 300 then
        wheels(0, 0)
        if math.abs(state.v) < 0.005 then
            go("place")
        end
    else
        wheels(math.clamp(along * 2, 0.05, 0.3), math.clamp(err * 2, -20, 20))
    end
end

-- Over the tray, down to just above its floor, open, and up again.
function PHASES.place()
    local i = state.target
    local k = kind_of(i)
    local up = k.grip_y + 0.05
    local lx, ly, lz = hand_world(state.drop[1], 0.012 + up, state.drop[2])
    state.look = { state.drop[1], 0.05, state.drop[2] }
    -- A crate or a pipe is turned square to its tray before it is let go.
    if k.sym ~= 0 then
        local e = find("thing" .. i)
        local yaw = if THINGS[i].model == "art/pipe.glb" then axis_yaw(e, 0, 1, 0) else axis_yaw(e, 0, 0, 1)
        local err = bot.wrap(90 - yaw)
        while err > 45 do
            err -= 90
        end
        while err < -45 do
            err += 90
        end
        state.roll = bot.angle("roll", state.made) - err
    end
    if hand_to(lx, ly, lz, 0.2) and state.t > 40 then
        go("release")
    end
end

function PHASES.release()
    state.open = true
    state.lamp = LAMP.look
    if state.t > 30 then
        local h = state.hand
        if hand_to(h[1], 0.2, h[3], 0.25) then
            go("judge")
        end
    end
end

-- Did it land in its tray? A nod if so.
function PHASES.judge()
    local i = state.target
    local e = find("thing" .. i)
    local x, y, z = pos(e)
    local tr = TRAYS[THINGS[i].kind]
    hand_to(STOW[1], STOW[2], STOW[3], 0.3)
    state.look = { x, y, z }
    if state.t == 30 then
        if in_tray(i) then
            set(e, "Item", "sorted", true)
            state.sorted += 1
            state.filled[THINGS[i].kind] += 1
        else
            set(e, "Item", "tries", get(e, "Item", "tries") + 1)
        end
    end
    -- the nod
    if state.t > 30 then
        state.look = { x, y - 0.25 * math.sin(math.min(state.t - 30, 30) / 30 * math.pi), z }
    end
    if state.t > 66 then
        go("look")
    end
end

-- Something fell: stop, open, stare at it, the lamp coral; then carry on.
function PHASES.startle()
    wheels(0, 0)
    state.open = true
    state.lamp = LAMP.startle
    local e = find("thing" .. state.seen)
    state.look = { pos(e) }
    state.mast = if state.t < 10 then 0.0 else 0.1
    if state.t > 70 then
        state.lamp = LAMP.look
        go("look")
    end
end

-- All tidy: home to the dock, then back into it.
function PHASES.home()
    hand_to(STOW[1], STOW[2], STOW[3], 0.3)
    state.lamp = LAMP.done
    state.look = { -2.75, 0.2, 0.0 }
    if state.t < 40 then
        wheels(0, 0)
    elseif drive_to(-1.75, 0.0, 0.5, 0.06) then
        go("dock")
    end
end

function PHASES.dock()
    state.look = { 0.5, 0.3, 0.0 }
    if state.t < 400 and not face(90) then
        return
    end
    local x, _ = cx()
    if x > -2.73 and state.t < 1000 then
        wheels(math.clamp((-2.75 - x) * 1.5, -0.2, -0.04), math.clamp(bot.wrap(90 - bot.heading()) * 2, -15, 15))
    else
        wheels(0, 0)
        if math.abs(state.v) < 0.005 then
            go("done")
        end
    end
end

-- All tidy: park the arm, look up at whoever is watching, a small happy wiggle.
function PHASES.done()
    wheels(0, 0)
    hand_to(STOW[1], STOW[2], STOW[3], 0.3)
    state.lamp = LAMP.done
    state.mast = 0.11
    local x, z = cx()
    state.look = { x + 2.6 + 0.6 * math.sin(math.min(state.t, 120) / 10), 1.4, z + 3.6 }
end

local function head_toward(px, py, pz)
    local m = state.made
    local hx, hy, hz = bot.local_of(px, py, pz)
    local mx, my, mz = bot.MAST[1], bot.MAST[2] + bot.HEAD + state.mast, bot.MAST[3]
    local dx, dy, dz = hx - mx, hy - my, hz - mz
    local pan = math.deg(math.atan2(dx, dz))
    local tilt = math.deg(math.atan2(-dy, math.sqrt(dx * dx + dz * dz)))
    bot.hold("pan", m, math.clamp(pan, -150, 150))
    bot.hold("tilt", m, math.clamp(tilt, -35, 45))
end

local DRIVING = { approach = true, carry = true, pull_in = true, carry_in = true, line_up = true, carry_line = true, unstick = true, home = true, dock = true }

function step(dt)
    state.step += 1
    state.t += 1
    PHASES[state.phase]()
    if DRIVING[state.phase] and state.phase ~= "unstick" then
        stuck_check()
    end
    local fell = falling()
    if fell ~= 0 and state.phase ~= "startle" and state.phase ~= "done" then
        if fell == state.target then
            local e = find("thing" .. fell)
            set(e, "Item", "tries", get(e, "Item", "tries") + 1)
        end
        startle(fell)
    end
    -- The joints follow what was asked: the arm by its inverse kinematics, the head by
    -- where it looks, the mast by its height, the fingers open or squeezing.
    local m = state.made
    local h = state.hand
    local goal = bot.reach(h[1], h[2], h[3])
    if goal then
        state.goal = goal
    end
    goal = state.goal or { yaw = 0, shoulder = 0, elbow = 0, wrist = 0 }
    for _, name in ipairs({ "yaw", "shoulder", "elbow", "wrist" }) do
        bot.hold(name, m, goal[name])
    end
    bot.hold("roll", m, state.roll)
    head_toward(state.look[1], state.look[2], state.look[3])
    bot.mast_hold(bot.MAST[2], state.mast)
    bot.grip(not state.open, tuning.grip)
    if not DRIVING[state.phase] then
        wheels(0, 0)
    end
    -- The lamp, and the readouts.
    local lamp = find("k_lamp")
    set(lamp, "Emission", "color", state.lamp)
    set(find("k_head"), "Tints", "list", "iris = " .. string.format("0x%06x", state.lamp))
    local cell = find("cell")
    -- The film's proof cards, two seconds after it docks: the replay, then the sweep, its
    -- tiles lit one after another.
    if tuning.film > 0 and state.phase == "done" then
        local p = find("proof")
        local t = state.t
        set(p, "Proof", "shown", if t < 120 then 0 elseif t < 480 then 1 else 2)
        set(cell, "Cell", "hud", t < 120)
        for k = 1, 64 do
            set(find("v" .. k), "Variant", "lit", t >= 480 + k * 2)
        end
    end
    set(cell, "Cell", "step", state.step)
    set(cell, "Cell", "sorted", state.sorted)
    set(cell, "Cell", "dropped", state.dropped)
    set(cell, "Cell", "phase", state.phase)
    set(cell, "Cell", "doing", DOING[state.phase] or state.phase)
    set(cell, "Cell", "mood", if state.lamp == LAMP.carry then 1 elseif state.lamp == LAMP.startle then 2 elseif state.lamp == LAMP.done then 3 else 0)
    set(cell, "Cell", "seconds", (if state.done_at > 0 then state.done_at else state.step) / 60)
    set(cell, "Cell", "sum", world.checksum())
    set(cell, "Cell", "yaw", bot.angle("yaw", m))
    set(cell, "Cell", "shoulder", bot.angle("shoulder", m))
    set(cell, "Cell", "elbow", bot.angle("elbow", m))
    set(cell, "Cell", "wrist", bot.angle("wrist", m))
    set(cell, "Cell", "roll", bot.angle("roll", m))
    set(cell, "Cell", "grip", bot.gap())
    set(cell, "Cell", "speed", state.v)
end
