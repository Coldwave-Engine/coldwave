-- At step 60, sixteen figures arrive, each at a moment of its own of the walk.
function step(dt)
    state.steps = (state.steps or 0) + 1
    if state.steps ~= 60 then
        return
    end
    for i = 0, 15 do
        spawn({
            Transform = { x = (i % 4 - 1.5) * 2, z = -(i // 4) * 1.8 },
            Mesh = { file = "art/figure.glb" },
            Pose = { clip = "walk", time = i * 0.137 },
        })
    end
end
