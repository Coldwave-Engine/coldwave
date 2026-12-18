function step()
    set(find("drive"), "Drive", "speed", input.held("left") and -1 or 1)
    if input.held("replace") then
        despawn(find("one"))
        spawn({ Transform = { x = 3, y = 4 }, Mote = { vx = 75 } })
    end
end
