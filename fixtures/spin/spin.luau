-- Moves the pinwheel's hub along; sets the needle's angle once, at step 40. Every other
-- turn is its Spin's.
state.n = state.n or 0

function step(dt)
    state.n += 1
    local wheel = find("wheel")
    set(wheel, "Transform", "x", get(wheel, "Transform", "x") + 0.5)
    if state.n == 40 then
        set(find("needle"), "Rotation", "angle", 0)
    end
end
