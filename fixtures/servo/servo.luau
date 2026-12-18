-- Drives the arm through four poses, each held two seconds, by writing each joint's
-- `target` once; the engine's spring does the rest. Then the slider (below). Each
-- step it reads the joints with `physics.joint` and shows what they say; at the end of
-- each hold it keeps how far each joint is from its target, and the run stops with an
-- error (so its test fails) if a hinge settled more than 0.25 degrees or the slider more
-- than a millimetre from where it was sent.

local HOLD = 120
local POSES = { { 30, 0 }, { 60, -90 }, { -20, 45 }, { 0, 0 } }

local function show(line, under)
    set(find("read"), "Text", "text", line)
    if under then
        set(find("read2"), "Text", "text", under)
    end
end

local function joint_line(name, j)
    return string.format("%-8s %8.2f deg %8.2f deg/s %7.2f N m", name, j.at, j.rate, j.effort)
end

local TOLERANCE = { shoulder = 0.25, elbow = 0.25, slider = 0.001 }

-- Keeps how far a joint was from its target as a hold ended; one still on its way (the
-- slider at the end of its ramp) is kept and not held to the tolerance.
local function keep(name, off, moving)
    state.ends[#state.ends + 1] = { name = name, step = state.step, off = off }
    if not moving and math.abs(off) > TOLERANCE[name] then
        error(string.format("%s settled %.4f from its target at step %d", name, off, state.step))
    end
end

local function arm(step)
    local pose = POSES[step // HOLD + 1]
    local shoulder, elbow = physics.joint(find("upper")), physics.joint(find("fore"))
    if step % HOLD == 0 then
        if step > 0 then
            local was = POSES[step // HOLD]
            keep("shoulder", shoulder.at - was[1])
            keep("elbow", elbow.at - was[2])
        end
        if not pose then
            scene.load("slider.toml")
            return
        end
        set(find("upper"), "Joint", "target", pose[1])
        set(find("fore"), "Joint", "target", pose[2])
    end
    show(joint_line("shoulder", shoulder), joint_line("elbow", elbow))
end

-- The slider: held at 1.5, then its target carried to -1 at 1.25 m/s with `speed` saying
-- so (the drive's feed of how fast its target goes, so it follows without lagging far),
-- then held at -1 with no speed.
local RAMP = -1.25
local function slider(step)
    local carriage = find("carriage")
    local now = physics.joint(carriage)
    local phase = step // HOLD
    if step % HOLD == 0 and step > 0 then
        keep("slider", now.at - (if phase == 1 then 1.5 else -1), phase == 2)
    end
    if phase == 0 then
        set(carriage, "Joint", "target", 1.5)
    elseif phase == 1 then
        set(carriage, "Joint", "target", 1.5 + RAMP * (step - HOLD + 1) / 60)
        set(carriage, "Joint", "speed", RAMP)
    elseif phase == 2 then
        set(carriage, "Joint", "target", -1)
        set(carriage, "Joint", "speed", 0)
    else
        state.done = true
        return
    end
    show(string.format("slider %6.3f m  %6.3f m/s  %7.2f N  limit %d", now.at, now.rate, now.effort, now.limit))
end

function step(dt)
    if state.done then
        return
    end
    state.ends = state.ends or {}
    state.step = (state.step or -1) + 1
    if scene.name() == "arm.toml" then
        arm(state.step)
    else
        state.slid = (state.slid or -1) + 1
        slider(state.slid)
    end
end
