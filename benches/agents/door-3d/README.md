# door-3d

**Typical because** a pressure plate and a door is the first 3D interaction most tutorials
show. **Start**: Vault, a room with the player walked by its script (Godot:
CharacterBody3D, an Area3D plate, an AnimatableBody3D door). **Check**: `onto` (walk onto
the plate, wait, walk off): the door is at least 2.9 m up within 60 steps of the player first
standing on the plate, never over 3.1, and back within 0.1 m at the end; `around` (walk round
the plate): the door never moves; the player's walk is unchanged. Proven both ways with Coldwave.
