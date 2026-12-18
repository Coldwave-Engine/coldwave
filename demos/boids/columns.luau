-- Column variant; main.luau retains the scalar implementation.
-- 24 x 12 toroidal cells, each as wide as the neighbour radius (40).
-- Lists and grid are scratch, rebuilt from the world before any write. The order of
-- cells and each linked list is fixed: C# sums in exactly this order too.
local function wrap(x, width)
    return x - math.floor(x / width) * width
end

function on_scene()
    for i = 1, math.floor(tuning.count) do
        local x, y = math.random() * 960, math.random() * 480
        local vx, vy = (math.random() - 0.5) * 140, (math.random() - 0.5) * 140
        spawn({ Transform = { x = x, y = y }, Boid = { vx = vx, vy = vy },
            Sprite = { image = "art/boid.png", w = 10, h = 6, tint = 0x83e8c1 } })
    end
    set(find("count"), "Text", "text", tostring(math.floor(tuning.count)) .. " BOIDS / GRID 24 x 12 / RADIUS 40")
end

function step(dt)
    if input.held("reset") then scene.load("scene.toml") return end
    local ids, xb, yb, vxb, vyb = each("Boid", {"Transform.x", "Transform.y", "Boid.vx", "Boid.vy"})
    -- Keep neighbour arithmetic in scratch arrays; the buffers hold the next step.
    local xs, ys, vxs, vys, heads, nexts = {}, {}, {}, {}, {}, {}
    for i = 1, #ids do
        local p = (i - 1) * 8
        local x, y = buffer.readf64(xb, p), buffer.readf64(yb, p)
        xs[i], ys[i] = x, y
        vxs[i], vys[i] = buffer.readf64(vxb, p), buffer.readf64(vyb, p)
        local cell = math.floor(y / 40) * 24 + math.floor(x / 40)
        nexts[i], heads[cell] = heads[cell] or 0, i
    end
    local gather = input.held("gather")
    for i = 1, #ids do
        local p = (i - 1) * 8
        local x, y, vx, vy = xs[i], ys[i], vxs[i], vys[i]
        local cx, cy = math.floor(x / 40), math.floor(y / 40)
        local sx, sy, ax, ay, ox, oy, count = 0, 0, 0, 0, 0, 0, 0
        for dy = -1, 1 do
            for dx = -1, 1 do
                local cell = wrap(cy + dy, 12) * 24 + wrap(cx + dx, 24)
                local j = heads[cell] or 0
                while j ~= 0 do
                    if j ~= i then
                        local rx, ry = xs[j] - x, ys[j] - y
                        if rx > 480 then rx -= 960 elseif rx < -480 then rx += 960 end
                        if ry > 240 then ry -= 480 elseif ry < -240 then ry += 480 end
                        local d2 = rx * rx + ry * ry
                        if d2 < 1600 and d2 > 0 then
                            count += 1
                            ax += vxs[j] ay += vys[j]
                            ox += rx oy += ry
                            if d2 < 144 then sx -= rx / d2 sy -= ry / d2 end
                        end
                    end
                    j = nexts[j]
                end
            end
        end
        local fx, fy = sx * 600, sy * 600
        if count > 0 then
            fx += (ax / count - vx) * 0.8 + ox / count * 1.2
            fy += (ay / count - vy) * 0.8 + oy / count * 1.2
        end
        if gather then fx += (480 - x) * 0.3 fy += (240 - y) * 0.3 end
        -- Both languages use double intermediates and round only on component writes.
        vx += math.clamp(fx, -180, 180) * dt
        vy += math.clamp(fy, -180, 180) * dt
        local speed = math.sqrt(vx * vx + vy * vy)
        if speed > 100 then vx = vx / speed * 100 vy = vy / speed * 100 end
        buffer.writef64(xb, p, wrap(x + vx * dt, 960))
        buffer.writef64(yb, p, wrap(y + vy * dt, 480))
        buffer.writef64(vxb, p, vx)
        buffer.writef64(vyb, p, vy)
    end
    set(ids, "Transform", "x", xb)
    set(ids, "Transform", "y", yb)
    set(ids, "Boid", "vx", vxb)
    set(ids, "Boid", "vy", vyb)
end
