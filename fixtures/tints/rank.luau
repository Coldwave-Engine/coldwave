-- The ranked figure's `slate` follows its rank: common, then rare at step 30, then epic
-- at step 60. Writing the text is all it takes; nothing else of the figure changes.
local RANKS = { "slate = 0x9a9a9a", "slate = 0x3060ff", "slate = 0xa040e0" }

function step(dt)
  local rank = 1
  if state.steps and state.steps >= 60 then
    rank = 3
  elseif state.steps and state.steps >= 30 then
    rank = 2
  end
  state.steps = (state.steps or 0) + 1
  set(find("ranked"), "Tints", "list", RANKS[rank])
end
