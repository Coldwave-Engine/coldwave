-- Makes not-a-number at run time (a constant `0/0` would be folded by the compiler on
-- whatever machine compiles it), both ways round, and keeps it in the world and in `state`.
function step(dt)
	local zero = dt - dt
	local made = zero / zero
	local flipped = -(zero / zero)
	for _, e in each("Odd") do
		set(e, "Odd", "made", made)
		set(e, "Odd", "flipped", flipped)
		set(e, "Odd", "steps", get(e, "Odd", "steps") + 1)
	end
	state.made = made
	state.flipped = flipped
end
