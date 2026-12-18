-- Ported by hand from godot-mini/player.gd and godot-mini/coin.gd.
-- player.gd: _physics_process adds gravity, walks on move_left/move_right, jumps on jump
-- from the floor. coin.gd: _on_body_entered gives the player a coin and frees itself.

local GRAVITY = 600 -- player.gd: velocity.y += 600.0 * delta (Godot's y grows down; ours up)

state.coins = state.coins or 0
state.jump_was = state.jump_was or false
state.x = state.x or 0
state.y = state.y or 0
state.top = state.top or 0

function step(dt)
    local player = find("Player")
    if not player then
        return
    end
    -- Input.get_axis("move_left", "move_right") * speed
    local axis = input.get("move_right") - input.get("move_left")
    set(player, "Mover", "vx", axis * get(player, "Player", "speed"))
    local vy = get(player, "Mover", "vy") - GRAVITY * dt
    -- is_on_floor() and Input.is_action_just_pressed("jump")
    local jump = input.held("jump")
    if get(player, "Mover", "grounded") then
        vy = math.max(vy, -GRAVITY * dt)
        if jump and not state.jump_was then
            vy = get(player, "Player", "jump_speed")
        end
    end
    state.jump_was = jump
    set(player, "Mover", "vy", vy)

    -- coin.gd: body_entered -> body.collect(); queue_free()
    for _, e in events("sensor_enter") do
        if e.other == player and has(e.entity, "Coin") then
            state.coins += 1
            despawn(e.entity)
            local score = find("Score")
            if score then
                set(score, "Text", "text", "Coins: " .. state.coins)
            end
        end
    end
    state.x = get(player, "Transform", "x")
    state.y = get(player, "Transform", "y")
    state.top = math.max(state.top, state.y)
end
