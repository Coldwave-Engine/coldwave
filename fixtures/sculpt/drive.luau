-- The fox stands, ambles, then trots on the spot; the rover rolls forward, its wheels
-- turned by as much as the ground it covers (a wheel's radius is 0.24 m).
local WHEELS = { "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr" }
local RADIUS, SPEED = 0.24, 0.6

function step(dt)
    state.t = (state.t or 0) + dt
    local fox = find("fox")
    local clip = if state.t < 0.5 then "stand" elseif state.t < 2.5 then "amble" else "trot"
    if get(fox, "Pose", "clip") ~= clip then
        set(fox, "Pose", "clip", clip)
        set(fox, "Pose", "fade", 0.2)
    end

    local rover = find("rover")
    local gone = SPEED * state.t
    set(rover, "Transform", "x", -1.4 + gone)
    local half = gone / RADIUS / 2
    for _, name in WHEELS do
        local wheel = find(name)
        set(wheel, "Bone", "qx", math.sin(half))
        set(wheel, "Bone", "qw", math.cos(half))
    end
end
