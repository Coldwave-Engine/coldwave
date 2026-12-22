# Game file and picture memory

The player reads native files from disk. Web and Android players use
`Session::from_reader_keeping`: the browser serves one fetched file at a time, and
Android opens one asset in the APK. `Source::Reader` retains no bytes. A decoded
picture or sound, or a parsed model, owns its result; the input buffer then drops.
A reset, live reload or graphics-device replacement reads the source again.
The browser's `frost.file` updates its backing file before notifying the engine, so a
subsequent reset reads the saved script too.

`Source::raw` borrows files supplied through `Session::from_files`; disk and host
reads return owned buffers. Cook callbacks and font faces that require ownership
explicitly take it. Cooked models share their input blob with embedded pictures,
without copying it. Empty picture ranges do not keep the blob alive, and the model
kept for posing carries no embedded picture bytes.

Model pictures decode lazily on the first draw, in waves of at most 128 MiB of
estimated RGBA plus mipmaps (one oversized picture goes alone; `stream.memory` where
a game gives one). Each wave uploads before the next is decoded. A successful upload
frees that model picture's CPU RGBA and mipmaps, and settles the device's staging work
before proceeding. A failed load is asked for again at the next draw. With a view ring
(`[stream]`'s view keys) a picture is on the device only from the level a frame reads
it at, within `stream.device`; `stream.read` says what it holds.

The remaining byte owners have consumers:

- The browser's fetched `ArrayBuffer`s back synchronous resets and device recovery,
  and WAV audio decoding after the first user gesture. They stay outside Wasm; the
  engine no longer duplicates the entire download inside its linear memory.
- `Session::from_files` keeps its supplied files because it has no backing reader.
  Resets, protocol inspection and device recovery may read them again. Embedders
  with a backing store can use `from_reader_keeping` instead.
- An embedded model picture awaiting its first draw holds its cooked blob until
  decoded. A headless run that never draws leaves it pending, as before.
- Sprite and atlas pixels serve CPU alpha picking (`frost_render/src/hit.rs`), sky
  pictures serve atmosphere lighting (`atmosphere/rebuild.rs`), and font atlas pages
  serve glyph updates and picking (`faces.rs`). A model sharing one of these named
  pictures preserves its pixels too. Font files remain available to rasterize new
  glyphs; mesh geometry and rigs serve posing, picking and device recovery.
- Long Ogg music retains compressed bytes for streaming; web Ogg clips retain them
  for handing decoded samples to the browser. Decoded audio samples are playback
  data, not a second copy of the source file.

Tests cover borrowed reads, raw-buffer ownership after a host read, model blob
release, hosted reset and picture reload, the browser's actual file and reload
handlers under Node, and CPU pixel retention. The off-screen upload/recovery test
requires a graphics adapter and reports a skip when none is available.

## Measurement, 30 November 2026

Native macOS arm64, the development build, with `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0`. The before executable
and its three samples were kept from the first session, before this change, on
base `a0e8ed4f90fe3d5b1aa2f21c19999fff1bd0fa7e`. The after executable was copied
from this tree's successful fixture run before measuring it.

Each sample starts a fresh process with
`frost run --headless --steps 600 FIXTURE`, waits with Python's
`os.wait4(pid, 0)`, and takes `rusage.ru_maxrss` (bytes on macOS). No window or
frame capture is requested. The table uses the median of three samples.

| Fixture | Before, bytes (MiB) | After, bytes (MiB) | Change |
| --- | ---: | ---: | ---: |
| `fixtures/sky/physical/game.toml` | 23,871,488 (22.766) | 24,444,928 (23.312) | +2.40% |
| `fixtures/crowd/game.toml` | 31,571,968 (30.109) | 31,604,736 (30.141) | +0.10% |

Raw samples, in bytes:

- sky: before [23937024, 23871488, 23822336]; after [24510464, 24412160, 24444928].
- crowd: before [31571968, 31506432, 31948800]; after [31604736, 31539200, 32014336].

Every sample exited successfully after 600 steps. World and run checksums stayed
`757e1b9b339da4fd` / `4380c3faf15d575c` for sky, and
`741e1169111bcec4` / `f6f80edc1b7840d4` for crowd.

These measurements show no peak-RSS reduction. Native headless runs already read
from disk and never upload model pictures, so they do not exercise the host-file
or upload-batch savings. A graphics-enabled or exported-player memory measurement
remains outstanding. There is no held-bytes counter in this change; the ownership
tests check shared-buffer identity and that the last owner releases its bytes.

## Measurement on an Android emulator, 30 November 2026

The open world (a 3D game in C# outside this repository: 771 files in its apk, 311 MB; 365 MB of game files before the apk
compresses them) exported with `frost export android`, the phone cook profile, on an arm64
emulator of API 34, 1080 by 2400, started with no window and `-gpu host`. "Before" is the
player without this change; "after" is this change on the same engine otherwise.

Method: from the start of the process, `VmRSS`, `VmHWM`, `RssAnon` and `VmSwap` of
`/proc/PID/status` every 0.7 seconds for 150 seconds, the game left at its title; PSS from
`dumpsys meminfo` at the end. One run each.

| | Before, 6 GB emulator | After, 6 GB emulator | After, 2 GB emulator |
| --- | ---: | ---: | ---: |
| Peak resident (`VmHWM`) | 2,358 MB, 20 s after start | 1,008 MB, 6 s | 965 MB, 6 s (25 MB swapped) |
| Steady resident | 1,210 MB | 610 MB | 559 MB |
| Steady PSS | 1,133 MB | 520 MB | 521 MB |
| Resident when the game is loaded | 750 MB | 780 MB | as at 6 GB |
| Ended by the system | no | no | no |

Before this change the 2 GB emulator's low-memory killer ended the game 39 seconds after
its start, before a frame was drawn. After it the game plays there at 61 frames a second
(SurfaceFlinger's count over 10 seconds, the Mac's GPU), away and back twice at the same
step. Its world and run checksums at step 256 are those of `frost run`.

Where the old peak came from: the Android player read every file of the apk into memory
when it began (575 MB resident after 3 seconds) and kept them for the session, and the
first frames decoded every model picture at once on top of them (750 MB to 2,341 MB in
eleven seconds). Now a file is read from the apk when it is asked for, and model pictures
are decoded in batches and freed once uploaded: resident memory goes to 950 MB in steps
over the first eight seconds of frames and settles at 540 MB of the program's own.

What these numbers leave out: the textures themselves. An emulator with `-gpu host` keeps
them on the Mac (`dumpsys meminfo` says `Graphics: 0`), so a phone adds its texture
memory to every figure here.

### What holds the rest

The same build run on macOS with no window, drawing a frame every 600 steps, with
`MallocStackLogging=lite`; `malloc_history PID -allBySize` after the third frame, summed
by the engine's call site. It is the desktop cook and C# under its JIT, so it is a guide
to the phone's split and not a measurement of it; its sum without the .NET runtime, about
550 MB, is the emulator's steady figure.

| Live bytes | Held by |
| ---: | --- |
| 181 MB | Pictures of their own (sprites, atlases, the interface) decoded to RGBA and kept after upload: `Texture::from_bytes` under `Painter::picture_from` |
| 132 MB | Mesh data kept beside the device's: the parts (80 MB), a skin's corners (15 MB), cloned primitives and their extras (25 MB), the rest (12 MB) |
| 69 MB | Animation clips, twice: the model kept to be posed (34 MB) and the world's skeleton of it (34 MB) |
| 38 MB | Ground pictures and what a ground is drawn from |
| 34 MB | The lists a frame is drawn from |
| 23 MB | Decoded sounds |
| 47 MB | The graphics library's own |
| 26 MB | Everything else |

The peak above the steady figure (about 340 MB for eight seconds) was not measured by
call site. By the timeline it is the cooked models waiting for their first draw (the open world's
models hold about 147 MB of pictures inside them) and one batch of decoded pictures.

### Next, by size

1. **Pictures of their own, 181 MB.** Their RGBA is kept for alpha picking
   (`frost_render/src/hit.rs`). Free it after upload where nothing picks by alpha, or keep
   one bit a pixel for the pick.
2. **Mesh data, 132 MB.** Posing, picking and device recovery read it. What a model that
   is never posed or picked needs of it is not yet known.
3. **Clips held twice, 69 MB.** A plain duplicate: `Game::build` cloned each rig for the
   world's skeleton. Done in the change after this one: the posed model and the skeleton
   share one rig, which should give back 34 MB on the open world (not measured again on the
   emulator).

## Validation, 30 November 2026

All Cargo commands used one shared target directory and the
three profile settings above, offline, one command at a time. Temporary files and
asset caches stayed in the checkout. Disk was checked throughout, with a guard
that would stop a command below 22 GB. No window was opened.

- `cargo fmt --all`: passed on the final source.
- `cargo clippy -p frost_assets -p frost_platform -p frost_player -p frost_remote -p frost_render --all-targets -- -D warnings`: passed on the final source.
- `cargo test -p frost_assets -p frost_platform -p frost_player -p frost_remote -p frost_render --no-fail-fast -- --nocapture`: all test executables completed; results below.
- `cargo test -p frost_assets -p frost_platform -p frost_player -p frost_remote -p frost_render --doc --no-fail-fast`: passed for all five crates (zero doctest cases).
- `cargo run -p frost_cli -- test fixtures`: 96 recorded games passed. Every game's step count and checksum matches the saved before log. Five C# games were skipped because this build has no `dotnet` feature; captures were skipped because no graphics adapter was available. Fixture files and goldens were unchanged.
- `git diff --check`: passed.
- `scripts/verify fast`: formatting, source lengths, shader catalogue, layering and banned constructs passed.

| Crate | Reported passed | Failed | Ignored |
| --- | ---: | ---: | ---: |
| `frost_assets` | 48 | 0 | 0 |
| `frost_platform` | 37 | 0 | 0 |
| `frost_player` | 3 | 0 | 0 |
| `frost_remote` | 639 | 23 | 11 |
| `frost_render` | 117 | 0 | 2 |

The reported passes include tests that explicitly return early without a graphics
adapter. In particular, the renderer's new upload/recovery test was skipped;
its CPU ownership classification test passed. The Node test of the actual page's
file/reload handlers and all new source ownership/reset/reload tests passed.

The first test build consumed a stale `frost_assets` artifact, and the initial
player/remote doctest passes later found incompatible `frost_platform` artifacts.
Touching the changed source files fixed the test build. A temporary pass-through
`RUSTC_WORKSPACE_WRAPPER` then gave workspace artifacts distinct hashes in the
same required build folder; all five doctest targets and final Clippy passed.
The wrapper changed no compiler flags and was not shipped. This avoids treating
shared-build interference as a source failure.

### Sandbox-only socket failures

The following 18 tests in `frost_remote` failed when opening a TCP or UDP socket,
with `Operation not permitted (os error 1)` / `PermissionDenied`. They were not
changed, filtered out or converted to skips.

| Target | Test |
| --- | --- |
| `lib` | `net::tests::menu::a_replay_of_a_menu_that_hosts_does_nothing_and_still_replays` |
| `lib` | `net::link::tests::a_link_s_reading_thread_ends_with_its_link_and_a_refused_join_leaves_none` |
| `lib` | `net::tests::join::a_fourth_session_joins_three_under_way_and_all_four_hold_one_checksum` |
| `lib` | `net::tests::join::a_seat_s_token_is_random_never_0_and_in_no_world_or_checksum` |
| `lib` | `net::tests::menu::a_menu_is_told_where_it_stands_and_what_was_refused_in_words` |
| `lib` | `net::tests::menu::two_menus_host_and_join_and_both_play_duel_from_its_court_at_step_0` |
| `hands.rs` | `a_planning_hand_reads_and_only_the_editor_lets_it_change_the_game` |
| `hands.rs` | `a_connection_with_the_read_only_token_changes_nothing_under_any_name_until_the_editor_lets_its_hand` |
| `hands.rs` | `every_change_of_two_hands_since_an_ask_is_listed_in_order_and_none_is_lost` |
| `hands.rs` | `two_clients_say_who_they_are_and_blame_names_each_one_s_writes` |
| `protocol.rs` | `an_inbox_hands_tcp_requests_to_the_thread_that_owns_the_game` |
| `protocol.rs` | `a_local_port_serves_one_client_after_another_and_the_game_carries_on` |
| `safety.rs` | `an_inbox_asks_for_the_token_too_and_a_line_past_the_limit_ends_the_connection` |
| `safety.rs` | `a_port_carries_out_nothing_for_a_client_that_does_not_send_the_token_first` |
| `safety.rs` | `the_port_cannot_be_reached_over_the_machine_s_network_address` |
| `tokens.rs` | `one_hand_s_token_never_speaks_for_another_hand` |
| `tokens.rs` | `a_demoted_hand_s_write_is_refused_on_every_connection_and_promoted_it_writes_again` |
| `tokens.rs` | `a_restore_a_reload_and_a_reset_keep_each_hand_s_right` |

### Graphics unavailable

These five `frost_remote` tests failed because no graphics adapter is available:

| Target | Test |
| --- | --- |
| `emission.rs` | `a_flashing_warden_blooms_into_a_halo_and_the_other_stays_as_it_was` |
| `emission.rs` | `a_thing_s_emission_and_its_parents_add_light_of_its_own` |
| `ground.rs` | `frame_at_meets_the_ground_where_its_one_mesh_was` |
| `opacity.rs` | `a_thing_fading_by_its_opacity_shows_what_is_behind_it_though_written_first` |
| `opacity.rs` | `an_opacity_of_1_draws_as_none_and_a_parent_s_opacity_fades_its_children` |

Emission and opacity fail directly on `frame.capture`'s `E0201`. Ground's hit
comparisons pass, but its draw-count comparison receives null counts. The saved
before executable reproduces `E0201` and null draw counts for the ground fixture.
These tests were left unchanged. GPU captures, upload/recovery execution, and
Android/WebAssembly runtime validation remain unverified in this environment.
