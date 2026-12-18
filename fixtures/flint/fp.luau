-- fp.luau: what a first-person game needs and the engine leaves to scripts: looking with
-- the mouse and a stick, walking and jumping a Mover, and a hitscan shot with spread.
--
--   local fp = library("fp.luau")
--
-- It is a library, not part of the engine: change it. It keeps nothing between steps:
-- what must be remembered (the view's turn, the kick of the last shot) is in the table
-- the caller hands in, `view`, which belongs in the script's `state`, so a reload, a seek
-- or a replay finds it as it was. The numbers it reads are the project's [tuning].
--
-- Looking    look, aim, forward, place_eye
-- Walking    walk
-- Shooting   shot, kick

local fp = {}

-- Looking ----------------------------------------------------------------------------

-- Turns the view by this step's input. The mouse is a distance (pixels it moved this
-- step, `look_x`, `look_y`) and the right stick a rate (`turn_x`, `turn_y`, held from -1
-- to 1), so the first is multiplied by degrees a pixel and the second by degrees a second
-- and the step's length. The mouse counts only while the game holds the pointer
-- (`mouse`): a pointer that is free is pointing at the panel or outside the window, not
-- looking. Yaw is degrees about up, 0 facing north (-z) and growing to the left; pitch is
-- degrees up, kept short of straight up and down, where yaw would mean nothing.
function fp.look(view, dt, mouse)
    local yaw, pitch = 0, 0
    if mouse then
        yaw -= input.get("look_x") * tuning.sensitivity
        pitch += input.get("look_y") * tuning.sensitivity
    end
    yaw -= input.get("turn_x") * tuning.stick * dt
    pitch += input.get("turn_y") * tuning.stick * dt * 0.75
    view.yaw = (view.yaw + yaw) % 360
    view.pitch = math.clamp(view.pitch + pitch, -85, 85)
    -- The kick of a shot settles back by a share of itself a step: quick at first, then
    -- gently, so the view comes to rest where it was without a bounce.
    view.kick -= view.kick * math.min(1, tuning.recover * dt)
end

-- Where the eye points: the view's turn with the kick on top, which a shot is aimed by
-- too, so the shot after a quick second one goes a little high, as the crosshair shows.
function fp.aim(view)
    return view.yaw, math.clamp(view.pitch + view.kick, -89, 89)
end

-- The unit vector the eye looks along at a yaw and a pitch, in degrees.
function fp.forward(yaw, pitch)
    local y, p = math.rad(yaw), math.rad(pitch)
    return -math.sin(y) * math.cos(p), math.sin(p), -math.cos(y) * math.cos(p)
end

-- Places the eye (a Camera under the player) at its height, turned to the view.
function fp.place_eye(eye, view, height)
    local yaw, pitch = fp.aim(view)
    local qx, qy, qz, qw = quat.turn(yaw, pitch, 0)
    place(eye, 0, height, 0, qx, qy, qz, qw)
end

-- Walking ----------------------------------------------------------------------------

-- Walks a Mover by `walk_x` and `walk_z`, relative to where the view faces, and jumps it.
-- The engine slides the mover along walls, up ramps and steps; how quickly it gets to
-- speed, how much it steers in the air, gravity and the jump are this function's. The
-- Mover's own `vx` and `vz` after a step are what it really moved by (less against a
-- wall), so speeding up from them never builds speed into a wall. Answers whether it
-- jumped and whether it landed this step.
function fp.walk(mover, view, dt)
    local side, ahead = input.get("walk_x"), input.get("walk_z")
    local length = math.sqrt(side * side + ahead * ahead)
    if length > 1 then
        side, ahead = side / length, ahead / length
    end
    local y = math.rad(view.yaw)
    local fx, fz = -math.sin(y), -math.cos(y)
    local rx, rz = -fz, fx
    local want_x = (fx * ahead + rx * side) * tuning.speed
    local want_z = (fz * ahead + rz * side) * tuning.speed

    local grounded = get(mover, "Mover", "grounded")
    local vx, vy, vz = get(mover, "Mover", "vx"), get(mover, "Mover", "vy"), get(mover, "Mover", "vz")
    -- Towards the speed wanted by at most `accel` (or `air`) a second: the same law
    -- stops you when the keys are let go.
    local most = (if grounded then tuning.accel else tuning.air) * dt
    local dx, dz = want_x - vx, want_z - vz
    local gap = math.sqrt(dx * dx + dz * dz)
    if gap > most then
        dx, dz = dx / gap * most, dz / gap * most
    end
    vx, vz = vx + dx, vz + dz

    local jumped = false
    if grounded then
        vy = -1 -- pressed to the ground, so it follows a ramp down rather than leaving it
        if input.just_pressed("jump") then
            vy, jumped = tuning.jump, true
        end
    else
        vy = math.max(vy - tuning.gravity * dt, -30)
    end
    -- Landed: standing now and not the step before (kept in `view`, as all it keeps).
    local landed = grounded and not view.grounded
    view.grounded = grounded
    set(mover, "Mover", "vx", vx)
    set(mover, "Mover", "vy", vy)
    set(mover, "Mover", "vz", vz)
    return jumped, landed
end

-- Shooting ---------------------------------------------------------------------------

-- How far a shot may stray now, in degrees: more when moving or in the air.
function fp.spread(mover)
    local vx, vz = get(mover, "Mover", "vx"), get(mover, "Mover", "vz")
    local moving = math.min(1, math.sqrt(vx * vx + vz * vz) / tuning.speed)
    if not get(mover, "Mover", "grounded") then
        moving = 1
    end
    return tuning.spread + tuning.moving_spread * moving
end

-- A shot from the eye along the aim, strayed by up to `spread` degrees (evenly over the
-- disc, from the game's seeded random, so a replay shoots the same shots). Answers what
-- it hit, `{ entity, x, y, z, nx, ny, nz, fraction }`, or nil, with the direction it went.
-- `ignore` is the shooter, whose own capsule the ray starts in.
function fp.shot(eye_x, eye_y, eye_z, view, spread, ignore)
    local yaw, pitch = fp.aim(view)
    local turn, far = math.random() * 2 * math.pi, spread * math.sqrt(math.random())
    yaw += math.cos(turn) * far
    pitch += math.sin(turn) * far
    local dx, dy, dz = fp.forward(yaw, pitch)
    return physics.raycast(eye_x, eye_y, eye_z, dx, dy, dz, tuning.range, nil, ignore), dx, dy, dz
end

-- A shot's kick: the view goes up by `recoil` degrees (and a little to one side), and
-- settles back by itself in fp.look.
function fp.kick(view)
    view.kick += tuning.recoil
    view.yaw = (view.yaw + (math.random() - 0.5) * tuning.recoil * 0.3) % 360
end

return fp
