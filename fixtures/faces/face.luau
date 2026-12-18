-- At step 30 the first card's face turns surprised: one number written, the cell below.
function step(dt)
  state.steps = (state.steps or 0) + 1
  if state.steps == 30 then
    set(find("happy"), "Mesh", "v", 0.5)
  end
end
