-- Counts what the clips say: every footfall of the runner, and the greeter's one wave.
-- It moves nothing.
function step(dt)
    local heard = find("ears")
    set(heard, "Heard", "steps", get(heard, "Heard", "steps") + 1)
    for _ in events("footfall") do
        set(heard, "Heard", "footfalls", get(heard, "Heard", "footfalls") + 1)
    end
    for _ in events("waved") do
        set(heard, "Heard", "waved", get(heard, "Heard", "waved") + 1)
    end
end
