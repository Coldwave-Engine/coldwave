-- Walk right to the door to go to the second level. `state` outlives a scene; things
-- and the entity numbers a script kept do not, so on_scene finds them again.
state.level = state.level or 1

function on_scene(name)
    set(find("title"), "Text", "text", "LEVEL " .. state.level .. ": " .. name)
end

function step(dt)
    local hero = find("hero")
    local x = get(hero, "Transform", "x") + input.get("move_x") * 80 * dt
    set(hero, "Transform", "x", x)
    local door = find("door")
    if door and x > get(door, "Transform", "x") - 8 then
        state.level = 2
        scene.load("level2.toml")
    end
end
