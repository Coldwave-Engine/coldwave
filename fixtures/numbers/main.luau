function step(dt)
    local e = find("sim")
    set(e, "Sim", "time", get(e, "Sim", "time") + 1/60)
    local word = get(e, "Sim", "word")
    set(e, "Sim", "word", bit32.band(bit32.mul(word, 1664525) + 1013904223, 0xffffffff))
end
