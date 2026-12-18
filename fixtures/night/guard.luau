-- The guard walks along x, from the left of the crates past them, a metre and a half a
-- second; his lamp is under him, so it goes with him.
function step(dt)
  state.t = (state.t or 0) + dt
  local guard = find("guard")
  set(guard, "Transform", "x", -3.5 + state.t * 1.5)
end
