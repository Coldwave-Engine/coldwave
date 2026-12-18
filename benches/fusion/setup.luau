-- The rows every kernel works on, laid out by a rule and not by chance, so that every
-- route starts from the same world whatever its random source is asked.
function on_scene()
    local count = math.floor(tuning.count)
    for i = 0, count - 1 do
        spawn({
            Body = {
                x = i % 320, y = (i * 7) % 240,
                vx = ((i % 7) - 3) * 20, vy = ((i % 11) - 5) * 12,
                heat = (i % 97) / 97, hp = 50 + i % 50, cell = 0,
            },
        })
    end
end

function step(dt) end
