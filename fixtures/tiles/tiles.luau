-- Writes the front map as it plays: every 15 steps a fan turns a quarter more (its
-- character in `turns`), and every 40 the lamp is put out or lit again (its character in
-- `rows`, `ρ` lit and `σ` out). A line of `rows` past ASCII is found by its characters
-- with `utf8.offset`, not its bytes.

-- The character at `column` of `line` (from 1 at the left and the top) of `text`, set to `char`.
local function put(text, column, line, char)
	local lines = string.split(text, "\n")
	local row = lines[line]
	local from, to = utf8.offset(row, column), utf8.offset(row, column + 1)
	lines[line] = string.sub(row, 1, from - 1) .. char .. string.sub(row, to)
	return table.concat(lines, "\n")
end

function step(dt)
	state.step = (state.step or 0) + 1
	local front = find("front")
	if state.step % 15 == 0 then
		state.turn = ((state.turn or 1) + 1) % 4
		set(front, "Tilemap", "turns", put(get(front, "Tilemap", "turns"), 6, 3, tostring(state.turn)))
	end
	if state.step % 40 == 0 then
		state.out = not state.out
		set(front, "Tilemap", "rows", put(get(front, "Tilemap", "rows"), 11, 5, if state.out then "σ" else "ρ"))
	end
end
