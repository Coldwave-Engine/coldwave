-- After a second the ball's line grows thicker and turns red; after a second and a half
-- the crate's is taken away: an outline is a part like any other, set from a script.
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    if steps == 60 then
        local ball = find("ball")
        set(ball, "Outline", "width", 4)
        set(ball, "Outline", "color", 0xc02020)
    elseif steps == 85 then
        set(find("crate"), "Outline", "width", 0)
    end
end
