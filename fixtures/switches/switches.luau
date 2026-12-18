-- Each switch read where it acts: the box's turn (what the game does) and the sun's
-- colour (how it looks). Both are values of the world, so both are in its checksum.
function step(dt)
    set(find("box"), "Spin", "rate", 45 * (1 + tuning.fast_spin))
    set(find("sun"), "Light", "color", if tuning.warm_light == 1 then 0xffb060 else 0xffffff)
end
