# carry

**Typical because** a moving platform that carries is in every platformer tutorial and is a
common first bug. **Check**: `carry` (the hero placed on the lift, 240 steps idle, the lift
going there and back): the hero stays on it and within 2 units of its x; `jump` and `coins`
unchanged. Godot's start moves the lift, a `StaticBody2D`, by its position, which carries
nothing; its fix is the engine's own body for that, `AnimatableBody2D` (`FAIRNESS.md`: an
advantage of Godot's, said). Proven both ways on both engines.
