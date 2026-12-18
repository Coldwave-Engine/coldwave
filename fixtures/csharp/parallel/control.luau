-- Makes the bodies once; the C# script moves them on threads from the next step on.
function step()
    if state.made then
        return
    end
    state.made = true
    for i = 1, 3000 do
        spawn({ Body = { x = i * 0.37 - 400, vx = i % 17 - 8 } })
    end
end
