-- The shoulder swings the blade through 150 degrees in 10 steps, once every 60, and the
-- ribbon is on only while it swings. The bolts fly across and back, the smoker weaving
-- near the floor.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local at = (n - 1) % 60
    local swing = math.clamp((at - 12) / 10, 0, 1)
    local eased = swing * swing * (3 - 2 * swing)
    local qx, qy, qz, qw = quat.turn(0, 0, 75 - 150 * eased)
    local shoulder = find("shoulder")
    set(shoulder, "Transform", "qx", qx)
    set(shoulder, "Transform", "qy", qy)
    set(shoulder, "Transform", "qz", qz)
    set(shoulder, "Transform", "qw", qw)
    set(find("grip"), "Ribbon", "on", at >= 12 and at <= 22)

    -- A bolt put back where it set off takes no end that step: its tail is not swept
    -- across the room, and the next is a strip of its own.
    local t = n / 60
    local function fly(name, from, far, rate, y, wave)
        local thing = find(name)
        local now, before = (t * rate) % 1, ((n - 1) / 60 * rate) % 1
        set(thing, "Transform", "x", from + far * now)
        set(thing, "Transform", "y", y + 0.25 * math.sin(t * wave))
        set(thing, "Ribbon", "on", now >= before)
    end
    fly("bolt", -4, 8, 0.9, 2.2, 9)
    fly("smoker", 4, -5, 0.6, 0.45, 7)
end
