-- A later script sees the same checksum after the earlier script's writes.
function step(dt)
    print(world.checksum())
end
