-- Ported by hand from defold-mini/main/hero.script.
-- on_input sets velocity.x from left/right; update moves the hero by its velocity and
-- stops it; a trigger_response from a coin takes the coin and updates the label.

state.coins = state.coins or 0
state.x = state.x or 0
state.y = state.y or 0

function step(dt)
    local hero = find("hero")
    if not hero then
        return
    end
    -- on_input: left, then right (right wins when both are held, as in the script)
    local vx = 0
    if input.held("left") then
        vx = -get(hero, "Hero", "speed")
    end
    if input.held("right") then
        vx = get(hero, "Hero", "speed")
    end
    -- update: go.set_position(p + velocity * dt); a kinematic body moves by Body.vx
    set(hero, "Body", "vx", vx)

    -- on_message trigger_response (enter): count it, go.delete(other), label.set_text
    for _, e in events("sensor_enter") do
        if e.other == hero then
            state.coins += 1
            despawn(e.entity)
            local score = find("score")
            if score then
                set(score, "Text", "text", "Coins: " .. state.coins)
            end
        end
    end
    state.x = get(hero, "Transform", "x")
    state.y = get(hero, "Transform", "y")
end
