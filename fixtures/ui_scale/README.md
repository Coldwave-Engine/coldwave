# Interface design units

`game.toml` draws a 720-unit interface in 1280×720 pixels. `tall.toml` uses the
same scene and script in 2560×1440 pixels. Anchor offsets, node sizes, the sliced
panel, ring stroke and dash, pixel text and font text all grow together.
`Wrap.w` wraps the description; `Wrap.ellipsis` truncates the short label.
The script measures a font style and reads the last device's accept bindings.

Capture both with `frost run --headless --steps 2 --shot shots/720.png game.toml`
and `frost run --headless --steps 2 --shot shots/1440.png tall.toml` from this folder.
Kept images require a graphics adapter.
