-- The runner shows its four running poses in turn, five steps each; each coin turns a
-- frame every eight steps.
local poses = { "run_0", "run_1", "run_2", "run_3" }
local turns = { "turn_0", "turn_1", "turn_2", "turn_3" }

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    set(find("runner"), "Sprite", "frame", poses[(steps // 5) % 4 + 1])
    for at, name in { "coin_a", "coin_b", "coin_c" } do
        set(find(name), "Sprite", "frame", turns[(steps // 8 + at - 1) % 4 + 1])
    end
end
