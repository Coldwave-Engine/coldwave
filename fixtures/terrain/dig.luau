-- Digs and fills cells of the maps as the game plays: each change is one character of a
-- map's rows, and the tiles round it are picked again where they are drawn.

-- At a step: the map, the column and the line (from 1 at the left and the top), the character.
local EDITS = {
	[30] = { "meadow", 4, 4, "g" }, -- the block's hole filled
	[60] = { "meadow", 19, 4, "g" }, -- the ring filled
	[90] = { "meadow", 3, 2, "." }, -- a bite out of the block
	[100] = { "lake", 13, 6, "w" }, -- the island in the lake drowned
	[120] = { "lake", 3, 11, "w" }, -- a well dug in the sand
	[140] = { "meadow", 10, 10, "." }, -- the lone grass taken
}

local function put(entity, column, line, char)
	local lines = string.split(get(entity, "Tilemap", "rows"), "\n")
	local text = lines[line]
	lines[line] = string.sub(text, 1, column - 1) .. char .. string.sub(text, column + 1)
	set(entity, "Tilemap", "rows", table.concat(lines, "\n"))
end

function step(dt)
	state.step = (state.step or 0) + 1
	local edit = EDITS[state.step]
	if edit then
		put(find(edit[1]), edit[2], edit[3], edit[4])
	end
end
