# Bloom through a named target

The supplied `repro-bloom-add` game, kept here unchanged apart from its replay
and shot declarations. `bright` extracts radiance at threshold 1, `blur` softens
it, `add` writes `combined`, and ACES reads `combined` before the interface.

The old `bright` divided by zero at threshold 1; the old `add` also clipped
radiance before tone mapping. The result was a flat grey frame (232,232,232).
Both shaders now preserve finite HDR radiance in float targets.

`frost run --headless --steps 1 --shot fixtures/bloom_add/shots/bloom.png fixtures/bloom_add/game.toml`
records the regression image on a machine with a graphics adapter: `shots/bloom.png`.
