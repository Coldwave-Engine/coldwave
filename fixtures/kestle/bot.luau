-- Kestle's body: the parts it is made of, the joints between them, and how the script reads
-- and drives those joints. Every part is a body of the physics; every joint a `Joint` of the
-- engine (hinges and sliders with motors). The engine has no joint angle to read and no
-- target angle to drive to, so both are here: an angle is worked out from the two bodies'
-- turns (`angle`), and a joint is held at a target by setting its motor's speed from the
-- error each step (`hold`). The arm's inverse kinematics (`reach`) is closed-form: a turn
-- about the vertical, then two links in their plane, then a wrist that keeps the hand down.

local M = {}

-- Collision layers: the robot's parts meet the floor and the things, never each other.
local FLOOR, ROBOT, THING = 1, 2, 4
M.THING = THING

-- Sizes, in metres, in the shell's own frame (y up, z forward, x to the robot's left: the
-- arm's side).
M.WHEEL_R = 0.11
M.TRACK = 0.28 -- from the middle to a wheel
M.BASE = 0.22 -- from the middle to an axle
local AXLE_Y = -0.02
M.RIDE = M.WHEEL_R - AXLE_Y -- the shell's middle above the floor
M.SHOULDER = { 0.27, 0.095, 0.0 } -- the shoulder's pivot
M.L1, M.L2 = 0.26, 0.22 -- upper arm, forearm
M.GRIP = 0.137 -- from the wrist's pivot down to the middle of the fingers
local MAST = { -0.1, 0.15, -0.17 }
M.HEAD = 0.11 -- the head's middle above the mast's
M.MAST = MAST

-- The joints the script drives, each: the entity with the `Joint`, the one it is joined
-- to, the axis in that one's frame, and how far the motor may turn it (degrees, or metres).
M.JOINTS = {
    yaw = { from = "k_turret", to = "k_chassis", axis = { 0, 1, 0 }, power = 20, fast = 70 },
    shoulder = { from = "k_upper", to = "k_turret", axis = { 0, 0, 1 }, power = 30, fast = 70 },
    elbow = { from = "k_fore", to = "k_upper", axis = { 0, 0, 1 }, power = 16, fast = 90 },
    wrist = { from = "k_knuckle", to = "k_fore", axis = { 0, 0, 1 }, power = 6, fast = 120 },
    roll = { from = "k_hand", to = "k_knuckle", axis = { 1, 0, 0 }, power = 3, fast = 140 },
    pan = { from = "k_neck", to = "k_mast", axis = { 0, 1, 0 }, power = 2, fast = 160 },
    tilt = { from = "k_head", to = "k_neck", axis = { 1, 0, 0 }, power = 2, fast = 140 },
}

local function add(parts, name, t)
    t.name = name
    parts[#parts + 1] = t
end

-- Makes the robot standing at (sx, sz), turned `yaw` from facing +z. Every part starts
-- turned as the shell is but the wheels (laid on their sides), the forearm (out to the
-- arm's side) and the hand (down).
function M.make(sx, sz, yaw)
    local START = { sx, sz, yaw }
    -- The robot is made standing at (sx, sz) turned `yaw` degrees about y: every part's
    -- place in the shell's frame is turned with it.
    -- A body of the robot at a place in the shell's frame, from its start on the floor.
    local function at(_sx, _sz, x, y, z)
        local qx, qy, qz, qw = quat.turn(START[3], 0, 0)
        local rx, ry, rz = quat.rotate(qx, qy, qz, qw, x, y, z)
        return START[1] + rx, M.RIDE + ry, START[2] + rz
    end

    local function body(name, file, x, y, z, turn, collider, density, joint, tint)
        local t = {
            Transform = { x = x, y = y, z = z },
            Mesh = { file = file, tint = tint or 0xffffff },
            Collider = collider,
            Body = { damping = 0.05 },
            Part = {},
        }
        local tx, ty, tz, tw = 0, 0, 0, 1
        if turn then
            tx, ty, tz, tw = quat.turn(turn[1], turn[2], turn[3])
        end
        local yx, yy, yz, yw = quat.turn(START[3], 0, 0)
        t.Transform.qx, t.Transform.qy, t.Transform.qz, t.Transform.qw = quat.mul(yx, yy, yz, yw, tx, ty, tz, tw)
        collider.density = density
        collider.layer = collider.layer or ROBOT
        collider.mask = collider.mask or (FLOOR + THING)
        if joint then
            t.Joint = joint
        end
        return t
    end

    local parts = {}
    local x, y, z = at(sx, sz, 0, 0, 0)
    add(parts, "k_chassis", body("k_chassis", "art/shell.glb", x, y, z, nil,
        { w = 0.46, h = 0.2, d = 0.64, friction = 0.4 }, 300, nil))
    -- Four wheels on hinges about x, each driven by its motor's speed.
    for _, w in ipairs({ { "fl", -1, 1 }, { "fr", 1, 1 }, { "bl", -1, -1 }, { "br", 1, -1 } }) do
        local wx, wy, wz = at(sx, sz, w[2] * M.TRACK, AXLE_Y, w[3] * M.BASE)
        add(parts, "k_wheel_" .. w[1], body("k_wheel_" .. w[1], "art/wheel.glb", wx, wy, wz, { 0, 0, 90 },
            { shape = "cylinder", w = 0.22, h = 0.08, friction = 1.0 }, 700,
            { to = "k_chassis", axis_x = 1, power = 36 }))
    end
    -- The arm: a turret about y on the right side, then three hinges about the turret's z.
    local S = M.SHOULDER
    x, y, z = at(sx, sz, S[1], S[2] - 0.035, S[3])
    add(parts, "k_turret", body("k_turret", "art/turret.glb", x, y, z, nil,
        { shape = "cylinder", w = 0.1, h = 0.07 }, 800,
        { to = "k_chassis", axis_y = 1, limit = true, min = -120, max = 120, power = M.JOINTS.yaw.power }))
    x, y, z = at(sx, sz, S[1], S[2] + M.L1 / 2, S[3])
    add(parts, "k_upper", body("k_upper", "art/upper.glb", x, y, z, nil,
        { w = 0.066, h = M.L1 + 0.066, d = 0.058 }, 400,
        { to = "k_turret", y = -M.L1 / 2, axis_z = 1, limit = true, min = -110, max = 40, power = M.JOINTS.shoulder.power }))
    x, y, z = at(sx, sz, S[1] + M.L2 / 2, S[2] + M.L1, S[3])
    add(parts, "k_fore", body("k_fore", "art/fore.glb", x, y, z, { 0, 0, -90 },
        { w = 0.056, h = M.L2 + 0.056, d = 0.05 }, 400,
        { to = "k_upper", y = -M.L2 / 2, axis_z = 1, limit = true, min = -80, max = 75, power = M.JOINTS.elbow.power }))
    x, y, z = at(sx, sz, S[1] + M.L2, S[2] + M.L1, S[3])
    add(parts, "k_knuckle", body("k_knuckle", "art/knuckle.glb", x, y, z, { 0, 0, -90 },
        { shape = "sphere", w = 0.045 }, 4000,
        { to = "k_fore", axis_z = 1, limit = true, min = -100, max = 160, power = M.JOINTS.wrist.power }))
    x, y, z = at(sx, sz, S[1] + M.L2, S[2] + M.L1 - 0.05, S[3])
    add(parts, "k_hand", body("k_hand", "art/hand.glb", x, y, z, { 0, 0, 180 },
        { w = 0.05, h = 0.09, d = 0.24 }, 500,
        { to = "k_knuckle", y = -0.05, axis_x = 1, limit = true, min = -100, max = 100, power = M.JOINTS.roll.power }))
    -- Two fingers on sliders along the hand's z: open at 0.11 either side of the middle.
    for _, f in ipairs({ { "a", 1 }, { "b", -1 } }) do
        x, y, z = at(sx, sz, S[1] + M.L2, S[2] + M.L1 - 0.05 - 0.087, S[3] + f[2] * 0.11)
        local lo, hi = 0, 0.096
        if f[2] > 0 then
            lo, hi = -0.096, 0
        end
        add(parts, "k_finger_" .. f[1], body("k_finger_" .. f[1], "art/finger.glb", x, y, z, { 0, 0, 180 },
            { w = 0.04, h = 0.09, d = 0.036, friction = 1.0 }, 1500,
            { kind = "prismatic", to = "k_hand", axis_z = 1, limit = true, min = lo, max = hi, power = 40 }))
    end
    -- The mast, a slider up out of the shell, then the head's pan about y and tilt about x.
    -- They touch nothing (mask 0): the head looks, it does not bump.
    x, y, z = at(sx, sz, MAST[1], MAST[2], MAST[3])
    add(parts, "k_mast", body("k_mast", "art/mast.glb", x, y, z, nil,
        { shape = "cylinder", w = 0.04, h = 0.2, mask = 0 }, 800,
        { kind = "prismatic", to = "k_chassis", axis_y = 1, limit = true, min = -0.01, max = 0.2, power = 80 }))
    x, y, z = at(sx, sz, MAST[1], MAST[2] + 0.025, MAST[3])
    add(parts, "k_neck", body("k_neck", "cylinder", x, y, z, nil,
        { shape = "cylinder", w = 0.05, h = 0.03, mask = 0 }, 6000,
        { to = "k_mast", axis_y = 1, power = M.JOINTS.pan.power }, 0x2a2c30))
    parts[#parts].Transform.sx, parts[#parts].Transform.sy, parts[#parts].Transform.sz = 0.05, 0.03, 0.05
    parts[#parts].Collider.w, parts[#parts].Collider.h = 1, 1
    x, y, z = at(sx, sz, MAST[1], MAST[2] + M.HEAD, MAST[3])
    add(parts, "k_head", body("k_head", "art/head.glb", x, y, z, nil,
        { w = 0.21, h = 0.156, d = 0.2, mask = 0 }, 200,
        { to = "k_neck", y = 0, axis_x = 1, limit = true, min = -40, max = 50, power = M.JOINTS.tilt.power }))
    -- The iris takes the lamp's colour (main.luau sets it).
    parts[#parts].Tints = { list = "iris = 0x9fd8cf" }
    for _, t in ipairs(parts) do
        spawn(t)
    end
    -- What is only drawn: the lamp on the shell and the glint in the lens.
    spawn({
        name = "k_lamp",
        Transform = { x = 0.07, y = 0.108, z = -0.21 },
        Parent = { of = "k_chassis" },
        Mesh = { file = "art/lamp.glb", tint = 0xffffff, cast = false },
        Emission = { color = 0x9fd8cf, strength = 1.5 },
    })
    -- The glint: a small bright bead on the glass, up and to one side of the pupil.
    spawn({
        name = "k_eye",
        Transform = { x = -0.014, y = 0.016, z = 0.0815, sx = 0.009, sy = 0.009, sz = 0.003 },
        Parent = { of = "k_head" },
        Mesh = { file = "sphere", tint = 0xffffff, cast = false },
        Emission = { color = 0xffffff, strength = 2.5 },
    })
    -- What each driven joint was made as: the turn of one body seen from the other.
    local made = {}
    for name, j in pairs(M.JOINTS) do
        made[name] = { M.relative(j.to, j.from) }
    end
    return made
end

-- The turn of `b` seen from `a`: conj(qa) * qb.
function M.relative(a, b)
    local ea, eb = find(a), find(b)
    local ax, ay, az, aw = get(ea, "Transform", "qx"), get(ea, "Transform", "qy"), get(ea, "Transform", "qz"), get(ea, "Transform", "qw")
    local bx, by, bz, bw = get(eb, "Transform", "qx"), get(eb, "Transform", "qy"), get(eb, "Transform", "qz"), get(eb, "Transform", "qw")
    return quat.mul(-ax, -ay, -az, aw, bx, by, bz, bw)
end

local function wrap(a)
    while a > 180 do
        a -= 360
    end
    while a <= -180 do
        a += 360
    end
    return a
end
M.wrap = wrap

-- A hinge's angle in degrees from how it was made, about its axis, as the motor turns it.
function M.angle(name, made)
    local j = M.JOINTS[name]
    local qx, qy, qz, qw = M.relative(j.to, j.from)
    local m = made[name]
    -- now * conj(made): the turn since it was made, in the `to` body's frame.
    local dx, dy, dz, dw = quat.mul(qx, qy, qz, qw, -m[1], -m[2], -m[3], m[4])
    local a = j.axis
    local along = dx * a[1] + dy * a[2] + dz * a[3]
    return wrap(2 * math.deg(math.atan2(along, dw)))
end

-- Holds a hinge at `target` degrees: the motor's speed is the error times a gain, at most
-- the joint's fastest. Its torque is its `power`, so a heavy load is held where it can be.
function M.hold(name, made, target)
    local j = M.JOINTS[name]
    local now = M.angle(name, made)
    local speed = math.clamp(wrap(target - now) * 9, -j.fast, j.fast)
    set(find(j.from), "Joint", "speed", speed)
    return now
end

-- Where a point of the world is in the shell's frame.
function M.local_of(px, py, pz)
    local c = find("k_chassis")
    local cx, cy, cz = get(c, "Transform", "x"), get(c, "Transform", "y"), get(c, "Transform", "z")
    local qx, qy, qz, qw = get(c, "Transform", "qx"), get(c, "Transform", "qy"), get(c, "Transform", "qz"), get(c, "Transform", "qw")
    return quat.rotate(-qx, -qy, -qz, qw, px - cx, py - cy, pz - cz)
end

-- Where a point of the shell's frame is in the world.
function M.world_of(lx, ly, lz)
    local c = find("k_chassis")
    local qx, qy, qz, qw = get(c, "Transform", "qx"), get(c, "Transform", "qy"), get(c, "Transform", "qz"), get(c, "Transform", "qw")
    local x, y, z = quat.rotate(qx, qy, qz, qw, lx, ly, lz)
    return x + get(c, "Transform", "x"), y + get(c, "Transform", "y"), z + get(c, "Transform", "z")
end

-- The shell's heading: 0 facing +z, 90 facing +x.
function M.heading()
    local c = find("k_chassis")
    local qx, qy, qz, qw = get(c, "Transform", "qx"), get(c, "Transform", "qy"), get(c, "Transform", "qz"), get(c, "Transform", "qw")
    local fx, _, fz = quat.rotate(qx, qy, qz, qw, 0, 0, 1)
    return math.deg(math.atan2(fx, fz))
end

-- The inverse kinematics of the arm, closed form. Given the point the middle of the
-- fingers should be at (in the shell's frame), answers the joints' targets from how they
-- were made: the turret's turn, then the shoulder and elbow as two links in the plane it
-- faces (elbow up), then the wrist so the hand points straight down. nil when out of reach.
function M.reach(lx, ly, lz)
    local S = M.SHOULDER
    local dx, dz = lx - S[1], lz - S[3]
    local yaw = math.deg(math.atan2(-dz, dx))
    local r = math.sqrt(dx * dx + dz * dz)
    local h = ly + M.GRIP - S[2]
    local d2 = r * r + h * h
    local d = math.sqrt(d2)
    if d > M.L1 + M.L2 - 0.005 or d < math.abs(M.L1 - M.L2) + 0.02 then
        return nil
    end
    local c2 = (d2 - M.L1 * M.L1 - M.L2 * M.L2) / (2 * M.L1 * M.L2)
    local b2 = math.deg(math.acos(math.clamp(c2, -1, 1)))
    local gamma = math.deg(math.atan2(r, h))
    local b1 = gamma - math.deg(math.atan2(M.L2 * math.sin(math.rad(b2)), M.L1 + M.L2 * math.cos(math.rad(b2))))
    -- Bends toward the outside are turns about -z: each target is minus the bend.
    return {
        yaw = yaw,
        shoulder = -b1,
        elbow = -(b2 - 90),
        wrist = -(90 - b1 - b2),
    }
end

-- The middle of the fingers, in the world.
function M.grip_point()
    local a, b = find("k_finger_a"), find("k_finger_b")
    return (get(a, "Transform", "x") + get(b, "Transform", "x")) / 2,
        (get(a, "Transform", "y") + get(b, "Transform", "y")) / 2,
        (get(a, "Transform", "z") + get(b, "Transform", "z")) / 2
end

-- How far apart the fingers are, middle to middle.
function M.gap()
    local a, b = find("k_finger_a"), find("k_finger_b")
    local dx = get(a, "Transform", "x") - get(b, "Transform", "x")
    local dy = get(a, "Transform", "y") - get(b, "Transform", "y")
    local dz = get(a, "Transform", "z") - get(b, "Transform", "z")
    return math.sqrt(dx * dx + dy * dy + dz * dz)
end

-- Closes the gripper with `force` newtons, or opens it.
function M.grip(close, force)
    local speed = if close then 0.12 else -0.2
    local power = if close then force else 40
    set(find("k_finger_a"), "Joint", "speed", -speed)
    set(find("k_finger_a"), "Joint", "power", power)
    set(find("k_finger_b"), "Joint", "speed", speed)
    set(find("k_finger_b"), "Joint", "power", power)
end

-- Drives: `v` metres a second forward, `w` degrees a second turning about +y (to the
-- robot's left, seen from above). Facing +z, the robot's left is +x: the wheels there
-- slow down to turn it that way. A wheel turning forward turns about +x.
function M.drive(v, w)
    local turn = math.rad(w) * M.TRACK
    local minus_x = math.deg((v + turn) / M.WHEEL_R)
    local plus_x = math.deg((v - turn) / M.WHEEL_R)
    set(find("k_wheel_fl"), "Joint", "speed", minus_x)
    set(find("k_wheel_bl"), "Joint", "speed", minus_x)
    set(find("k_wheel_fr"), "Joint", "speed", plus_x)
    set(find("k_wheel_br"), "Joint", "speed", plus_x)
end

-- The mast's height above how it was made, and holding it at a height.
function M.mast_hold(made_y, target)
    local m = find("k_mast")
    local _, ly = M.local_of(get(m, "Transform", "x"), get(m, "Transform", "y"), get(m, "Transform", "z"))
    local now = ly - made_y
    set(m, "Joint", "speed", math.clamp((target - now) * 6, -0.25, 0.25))
    return now
end

return M
