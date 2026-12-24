-- Steps a gun rests after a shot, steps it takes to load, and steps the flash is shown.
local REST, LOAD, LIT = 15, 60, 3

function step()
    for _, one in each("Shooter") do
        local player = get(one, "Shooter", "player")
        local rest = math.max(0, get(one, "Shooter", "rest") - 1)
        local lit = math.max(0, get(one, "Shooter", "lit") - 1)
        if input.just_pressed("fire", player) and rest == 0 then
            local left = get(one, "Shooter", "left") - 1
            rest, lit = if left == 0 then LOAD else REST, LIT
            set(one, "Shooter", "left", if left == 0 then 6 else left)
            set(one, "Shooter", "shots", get(one, "Shooter", "shots") + 1)
            sound.play("shot.wav", { volume = 0.8 })
        end
        set(one, "Shooter", "rest", rest)
        set(one, "Shooter", "lit", lit)

        -- As in a game alone. What is new is `ready`: whether a press would fire now, asked as
        -- above. Who presses then has seen and heard this shot when its step comes.
        local flash = find("flash_" .. player)
        set(flash, "Opacity", "alpha", if lit > 0 then 1 else 0)
        set(flash, "AtOnce", "ready", rest == 0)
    end
end
