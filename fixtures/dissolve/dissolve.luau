-- Writes the materials' numbers each step: the hit flash is on for six steps of every
-- fifty, the creature dissolves from step 20 and the bar from step 40, each over 64 steps;
-- and the grade's: red and green dim to half by step 32 and come back by step 64.
-- Every number written is a whole multiple of 1/64, so no device rounds a comparison
-- with the noise another way.
function step(dt)
	state.step = (state.step or 0) + 1
	local n = state.step
	local hit = n % 50 >= 30 and n % 50 < 36
	set(find("struck"), "Material", "p0", if hit then 1 else 0)
	set(find("fading"), "Material", "p0", math.clamp((n - 20) / 64, 0, 1))
	set(find("bar"), "Material", "p0", math.clamp((n - 40) / 64, 0, 1))
	local dim = 1 - math.min(n % 64, 64 - n % 64) / 64
	set(find("dusk"), "Pass", "p0", dim)
	set(find("dusk"), "Pass", "p1", dim)
end
