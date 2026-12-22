-- Walks the hero by the `walk` action, and the camera after it. The nodes over the hero
-- and the post are the interface's to place: nothing here writes them.

function step(dt)
	local hero, camera = find("hero"), find("camera")
	local x = get(hero, "Transform", "x") + input.get("walk") * 150 * dt
	set(hero, "Transform", "x", x)
	set(camera, "Transform", "x", x)
end
