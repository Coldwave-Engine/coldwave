state.t = 0
function step(dt)
    state.t += dt
    local x, y, z, w = quat.turn(0, 0, -75 * math.sin(state.t * 2))
    local elbow = find("elbow")
    set(elbow, "Bone", "qz", z)
    set(elbow, "Bone", "qw", w)
    set(elbow, "Bone", "translation", true)
    set(elbow, "Bone", "y", 1 + 0.1 * math.sin(state.t))
    local px, py, pz, qx, qy, qz, qw = bone(find("arm"), "hand")
    place(find("tip"), px, py, pz, qx, qy, qz, qw)
    local sx, sy, depth = screen.project(find("camera"), px, py, pz)
    state.tip = { sx, sy, depth }
end
