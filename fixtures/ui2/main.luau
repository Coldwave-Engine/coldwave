-- The game's side of the screens: waves that start, damage, coins, and the shop's
-- purchases. The screens read and write the same fields and hear the same events.
function on_scene(name)
    state.clock = 0
    state.scene = name
end

function step(dt)
    state.clock = (state.clock or 0) + 1
    local hero = find("hero")
    if state.scene == "level1.toml" then
        if state.clock == 30 or state.clock == 200 then
            state.wave = (state.wave or 0) + 1
            send("wave_started", nil, state.wave)
        end
        set(hero, "Health", "value", math.max(10, get(hero, "Health", "value") - 0.25))
        if state.clock == 330 then
            scene.load("shop.toml")
        end
    end
    for _, e in ipairs(events("buy")) do
        state.bought = e.value
    end
end
