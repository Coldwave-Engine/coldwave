# fall-through

**Typical because** tunnelling through a thin one-way platform at speed is a classic bug,
reported as a symptom. **Start**: Coldwave: the one-way rule catches feet only within 8
units below the top, so a fall faster than that a step can pass. Godot: the shelf's one-way edge
has a margin of 0.1 (`one_way_collision_margin`, 1 by default), so a fast fall sometimes
passes it (from 180, 260, 300, 380 and 420 it does; from 140, 160, 200, 220, 240, 280 and 340 it
lands; Coldwave's passes from 420 and 500). **Check**:
`drop_high` (from y 420) and `drop_low` (from 200) end on the shelf; `through` (a jump from
under it) still ends on top of it; `jump` and `coins` unchanged. Proven both ways with
Coldwave and with Godot (the start: `drop_high ends at y 56.0`; Godot's reference: the margin
back to its default).
