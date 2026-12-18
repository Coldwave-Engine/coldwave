# Files saved by Aseprite itself

Another author's art, kept here only to hold the engine's Aseprite importer to Aseprite's
own output. It is not the engine's art and is never shown as such: no game, template or
page uses it. The files are under CC0 1.0 (`LICENSE`, the text from the same repository);
each has a source note beside it (`NAME.from.toml`: where from, the licence, the day
fetched, its SHA-256).

- `lightning.aseprite`, `fishies.aseprite`, `zeusplayeranim.aseprite`,
  `Chicken_Sprite_Sheet.ase`: each with the artist's own export of the same version,
  `NAME.export.png`, its frames side by side (a GIF's frames, scaled down by the whole
  factor it was exported at). `lightning`'s export shows its background layer, as the file
  does. `crates/frost_assets/src/aseprite/real.rs` holds every cooked frame to it, pixel
  for pixel.
- `boyy.aseprite`: groups, and a cel with a z-index on a hidden layer; no export of its
  version, so it is held to cooking, with its frames' count and size.

The engine's reader was written from the format's public description, and its other tests
use files the engine's own writer makes (`crates/frost_assets/src/aseprite/write.rs`). To
see what any Aseprite file cooks to, put it here and run

    cargo test -p frost_assets --lib aseprite::tests::every_real_file_cooks -- --nocapture

which cooks every file here and prints its frames and pages, its clips with their frames,
its slices' pivots and borders, and what the cook said; a file it refuses fails the test,
naming the file and why. Keep a file here only with its licence and source note.
