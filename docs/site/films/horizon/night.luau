-- The skater, on a figure of eight round the ice in 24 seconds: across it once and back,
-- near and far twice. `mirror` is the same figure upside down under the ice.
local ROUND = 2 * math.pi / 24

local function place_on(a)
    return 33.2 * math.sin(a), -(65.53 - 18.33 * math.sin(2 * a))
end

local function pose(t)
    local a = t * ROUND
    local x, z = place_on(a)
    local dx, dz = 33.2 * math.cos(a), 36.66 * math.cos(2 * a)
    local ddx, ddz = -33.2 * math.sin(a), -73.32 * math.sin(2 * a)
    local speed = math.sqrt(dx * dx + dz * dz)
    local yaw = math.deg(math.atan2(dx, dz))
    -- Into the turn, as a skater leans, and from foot to foot: sixteen strides a round.
    local turning = (dz * ddx - dx * ddz) / (speed * speed)
    local stride = math.sin(16 * a)
    local roll = -5.9 * turning - 2.5 * stride
    local pitch = 7 + 1.0 * math.cos(32 * a)
    local rise = 0.03 * math.cos(32 * a)
    local qx, qy, qz, qw = quat.turn(yaw, pitch, roll)
    place(find("skater"), x, rise, z, qx, qy, qz, qw)
    local lx, ly, lz = quat.rotate(qx, qy, qz, qw, 0.49, 0.82, 0.59)
    place(find("lantern"), x + lx, rise + ly, z + lz, 0, 0, 0, 1)
    place(find("lantern_mirror"), x + lx, -(rise + ly), z + lz, 0, 0, 0, 1)
    qx, qy, qz, qw = quat.turn(yaw, -pitch, -roll)
    place(find("skater_mirror"), x, -rise, z, qx, qy, qz, qw)
end

function on_scene()
    state.n = 0
    pose(0)
end

function step()
    state.n += 1
    pose(state.n / 60)
end
