-- The camera: a small director that picks a shot from what the robot is doing and moves
-- the camera there with a soft lag. Close on the hand while it reaches and grips, over its
-- shoulder at the tray, a low three-quarter view while it drives, and the whole yard when
-- it wakes and when it is done. It reads the world and keeps its own place in `state`, so
-- every run films the same.

local bot = library("bot.luau")

-- Shots by phase. A shot is held at least MIN steps before another may cut in.
local SHOT = {
    wake = "wide", done = "home", home = "wide", dock = "home",
    reach = "hand", lower = "hand", grip = "hand", lift = "hand", check = "hand",
    carry_in = "tray", place = "tray", release = "tray", judge = "tray",
}
local MIN = 100

local function robot()
    local c = find("k_chassis")
    return get(c, "Transform", "x"), get(c, "Transform", "y"), get(c, "Transform", "z")
end

-- A point in the shell's frame, in the world, without the shell's pitch and roll: the
-- camera follows where the robot faces, not how it rocks.
local function beside(lx, ly, lz)
    local x, _, z = robot()
    local h = math.rad(bot.heading())
    local s, c = math.sin(h), math.cos(h)
    return x + lx * c + lz * s, ly, z - lx * s + lz * c
end

local DRIVE = { { 1.0, 0.58, 1.75 }, { -1.0, 0.58, 1.75 }, { 1.7, 0.85, -0.5 }, { -1.7, 0.85, -0.5 }, { 0.0, 1.5, 2.2 } }

local function inside(x, z)
    return x >= -2.25 and x <= 3.2 and z >= -1.5 and z <= 4.5
end

local function goal(shot)
    if shot == "wide" then
        return 2.0, 1.75, 3.55, -0.45, 0.0, -0.2
    elseif shot == "home" then
        -- At its dock, face on, with the tidy trays behind it.
        local x, _, z = robot()
        return x + 1.55, 0.62, z + 1.2, x + 0.2, 0.28, z - 0.35
    elseif shot == "hand" then
        local gx, gy, gz = bot.grip_point()
        local x, y, z = beside(1.35, 0.55, 1.05)
        if not inside(x, z) then
            x, y, z = beside(1.35, 0.55, -1.05)
            state.side = "back"
        end
        local mx, _, mz = beside(0.25, 0, 0.0)
        return x, y, z, (gx + mx) / 2, gy - 0.04, (gz + mz) / 2
    elseif shot == "tray" then
        local x, _, z = robot()
        return x + 1.25, 0.75, z + 1.05, x + 0.05, 0.12, z - 0.45
    end
    -- Driving: low, ahead and to the arm's side, looking a little ahead of the robot; from
    -- another side when that would be outside the yard or in the shelves, and higher up
    -- when every side is.
    local x, y, z
    for k, at in ipairs(DRIVE) do
        x, y, z = beside(at[1], at[2], at[3])
        if inside(x, z) then
            state.side = "drive" .. k
            break
        end
    end
    local tx, _, tz = beside(0.12, 0, 0.3)
    return x, y, z, tx, 0.2, tz
end

-- Inside the yard and clear of its walls, the shelves and the corner plant.
local function clamp_in(x, y, z)
    return math.clamp(x, -2.25, 3.2), math.max(y, 0.25), math.clamp(z, -1.5, 4.5)
end

function step(dt)
    local phase = get(find("cell"), "Cell", "phase")
    local want = SHOT[phase] or "drive"
    state.held = (state.held or 0) + 1
    local cut = false
    if state.shot == nil then
        state.shot, cut = want, true
    elseif want ~= state.shot and state.held >= MIN then
        state.shot, cut, state.held = want, true, 0
    end
    local was = state.side
    state.side = "near"
    local x, y, z, tx, ty, tz = goal(state.shot)
    x, y, z = clamp_in(x, y, z)
    -- Going round to the robot's other side is a cut, never a swing through it; and a
    -- camera that the lag has brought too close cuts back to where it should be.
    if was ~= nil and was ~= state.side then
        cut = true
    end
    if state.at ~= nil then
        local a = state.at
        local rx, _, rz = robot()
        local dx, dz = a[1] - rx, a[3] - rz
        if dx * dx + dz * dz < 1.2 * 1.2 then
            cut = true
        end
    end
    if cut or state.at == nil then
        state.at = { x, y, z }
        state.aim = { tx, ty, tz }
    else
        local a, m = state.at, state.aim
        local k = if state.shot == "wide" then 0.02 else 0.045
        state.at = { a[1] + (x - a[1]) * k, a[2] + (y - a[2]) * k, a[3] + (z - a[3]) * k }
        state.aim = { m[1] + (tx - m[1]) * 0.08, m[2] + (ty - m[2]) * 0.08, m[3] + (tz - m[3]) * 0.08 }
    end
    local a, m = state.at, state.aim
    local cam = find("camera")
    local qx, qy, qz, qw = quat.look(a[1] - m[1], a[2] - m[2], a[3] - m[3])
    place(cam, a[1], a[2], a[3], qx, qy, qz, qw)
end
