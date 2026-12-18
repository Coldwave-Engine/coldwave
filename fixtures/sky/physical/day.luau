-- Six named views; a held or restored step has the same weather and stellar twinkle.
function step(dt)
    state.frame = (state.frame or 0) + 1
    local hours = { 6, 9, 12, 17.75, 18.75 }
    set(find("sky"), "Sky", "time", hours[math.min(state.frame, 5)])
end
