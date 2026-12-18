state.step = 0
state.away = {}
state.back = {}

function step(dt)
    state.step += 1
    for _, event in events("away") do
        table.insert(state.away, state.step)
    end
    for _, event in events("back") do
        table.insert(state.back, state.step)
    end
end
