# keep-state

**Apart from the headline.** A game that keeps part of itself outside its saved state (a
script's variable) cannot be put back to a moment and played on the same: the root of
rollback netcode, replays and save states. Only an engine that can save and put back the
whole game can check it by machine, so this row is Coldwave's alone and never compared.
**Start**: the score counted in a script-local variable. **Check**: `frost test --restore`
passes and the three coins still give 3. Proven both ways.
