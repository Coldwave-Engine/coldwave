-- Holding the right button turns the camera round the tower by the mouse's motion, with
-- the pointer captured; the wheel brings it nearer or takes it back. Where it stands is
-- `state`, so a held or rolled-back world has the same view.

local TARGET_Y = 1.2

local function aim()
    local yaw, pitch = math.rad(state.yaw), math.rad(state.pitch)
    local x = state.distance * math.sin(yaw) * math.cos(pitch)
    local y = state.distance * math.sin(pitch)
    local z = state.distance * math.cos(yaw) * math.cos(pitch)
    -- A camera looks along -z: its back towards the way from the tower to it.
    local qx, qy, qz, qw = quat.look(x, y, z)
    place(find("camera"), x, TARGET_Y + y, z, qx, qy, qz, qw)
end

function on_scene(name)
    state.yaw = state.yaw or 30
    state.pitch = state.pitch or 20
    state.distance = state.distance or 9
    aim()
end

function step(dt)
    local holding = input.held("hold")
    input.capture(0, holding)
    state.captured = input.captured(0)
    if holding then
        state.yaw = state.yaw - input.get("turn") * 0.25
        state.pitch = math.clamp(state.pitch + input.get("tilt") * 0.25, 5, 80)
    end
    state.distance = math.clamp(state.distance - input.get("zoom"), 3, 20)
    aim()
    -- Said when it changes: what a browser test holds the page's play to.
    local view = string.format("orbit %.2f %.2f %.2f", state.yaw, state.pitch, state.distance)
    if view ~= state.said then
        print(view)
        state.said = view
    end
end
