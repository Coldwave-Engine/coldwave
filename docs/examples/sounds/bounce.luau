-- A ball crosses the frame and back. Each bounce plays the blip at the ball's place
-- (left or right of the camera) with its pitch varied by up to a tenth; the varied pitch
-- comes from the game's seeded random, so a recording sounds the same every time. On a
-- phone the hand feels it too.
state.vx = state.vx or 120

function on_scene(name)
    music.play("sounds/hum.wav", { volume = 0.4 })
end

function step(dt)
    local ball = find("ball")
    local x = get(ball, "Transform", "x") + state.vx * dt
    if x < 8 or x > 312 then
        state.vx = -state.vx
        x = math.clamp(x, 8, 312)
        sound.play("sounds/blip.wav", { volume = 0.8, vary = 0.1, at = ball })
        haptic.play("light")
    end
    set(ball, "Transform", "x", x)
end
