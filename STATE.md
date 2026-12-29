# Coldwave: where things stand

What each crate does today, in detail, for people and agents changing the engine. It is long:
read the part for the crate you touch, not the whole file. `AGENTS.md` points here.

Fifteen crates exist:

- `frost_core`: entities, run-time component schemas, packed columns, queries, change
  detection, events, fixed time, seeded random, input records, snapshots and a checksum.
  Every column of numbers of every part is rows of little-endian bytes in the world's one
  arena (`arena.rs`: one list of bytes, its first byte on a 16-byte boundary, spare room
  zero; a part's columns are one block, `world/store.rs`, which moves to the arena's end
  with twice the rows when it is full, and the arena is packed when more than half is
  left behind), so a column is an offset and a length and is read and written through a
  view (`Rows`, `RowsMut`, `rows.rs`), never a slice of numbers; text is kept beside it,
  and each text column, each schema and the names are one memory with every copy of the world
  until one of the two writes it.
  The checksum and a snapshot's bytes are of the values and are what they were
  (`docs/design/world-arena.md`). For a host whose code takes addresses into one memory
  (`world/memory.rs`): the arena as one buffer with a head below the columns that is the
  host's own (`head`, `memory`, `memory_mut`, `placed`, `lists_into_memory`), a mark on
  the head (`head_mark`, `mark_head`) and `hold_memory`, under which a column that would
  have to move panics instead.
  And `Space` (`space.rs`): a game is 2D, or 3D when its project file says `space = "3d"`,
  which gives its one `Transform` ten fields (`x`, `y`, `z`, a quaternion `qx` to `qw`, a
  scale `sx` to `sz`; right-handed, y up, metres) where a 2D game keeps `{ x, y }` and every
  2D checksum stays as it was; and `quat`, the turns scenes (`turn = { x, y, z }` in
  degrees) and scripts (`quat`, `place`) make, the same bits everywhere (`libm`).
  A schema may name a text field its presets' (`Schema::presets`, `Given`): writing a
  preset's name there writes each field it gives first (`World::set`, the one place every
  writer passes; `E0007` a name that is none), so what a scene or script writes beside it
  changes it. `Emitter.preset` is the one so far (`emitter/presets.rs`: `fire`, `embers`,
  `sparks`, `impact`, `scorch`, `dissolve`, each a layer of an effect on the engine's sheet).
  `fixtures/placed` places 1,000 things a step that way. And the meshes scripts build
  (`built.rs`, `world/meshes.rs`; `mesh.make`, `mesh.rewrite`): kept by name beside
  the scripts' `state`, shared copy-on-write by snapshots, in the checksum by a hash of
  each worked out once a write, and in the world's bytes; `frost_render` draws them as
  models and writes a rewrite over the mesh's own device buffers (`built.rs`,
  `Gfx::rewrite`), and the 3D physics makes "mesh" and "hull" colliders of them, a body
  finding its model by that hash (`sim3d/models.rs`). `fixtures/track` (and its C# twin)
  drives a car on a road a script builds. And `Parent = { of = "name" }`
  (`parent.rs`), in every game, 2D and 3D: what a thing is under, for the Things tree
  (`world.entities` answers each thing's `parent`) and for places (under a thing with a
  `Transform` a Transform is local to it, composed by `World::place`; under a group, a named
  entity with no Transform, it is in the world, so grouping moves nothing). Despawning a
  thing despawns what is under it, and an author's despawn of a UI node the nodes in it (`Node.parent`; `World::despawn_with_nodes`, which a scene that starts does not use, so it frees slots in the order it did). The loader refuses (E0455, `frost_remote/src/parents.rs`)
  a thing under itself, a loop, more than 32 deep, and a `Body` or `Mover` under a thing
  with a Transform; `world.spawn {under}` and `world.move {entity, under, keep}` change it.
  A `Collider` with no `Body` under a placed parent is held by the physics, 2D and 3D, where
  `World::place` puts it, looked at again every step (`Sim::pose`, `Sim::led`). Any
  collider's shape is its written size times its thing's scale in the world, read with it
  and made again when it changes (`read::scale` in `frost_physics`); a round shape scaled
  unevenly, or any scaled by 0, is `E0471` (`read::fits`), which `world.set` refuses
  before it writes (`Physics::scaled`). And `For = { player, except }` (`eyes.rs`), in every
  game: which player a thing, and what is under it by `Parent` or `Node.parent`, is shown to.
  The world holds every player's camera, HUD and marks and the checksum covers them; only
  what draws asks, by `World::eyes(player)`: `Eyes::see` a thing, `Eyes::camera` and `Eyes::one`
  of what a picture has one of (a player's own, else the lowest slot they are shown). A
  world with no `For` is one look. For 2D skeletons: `World::bone` (a bone by its
  name under a thing or the things above it, which clips' keys and skins find bones by) and
  `reach::two_bone` (two-bone IK's sums in the chain's plane, which `frost_anim`'s `Reach`
  uses and a 3D limb can).
- `frost_platform`: the window and its event loop, keys mapped to input actions, and a file
  watch that polls modification times. The only crate that touches `winit`. On the web it
  is the browser side: the canvas, the frame callback, key events, the page
  (`src/web/index.html`) and the link arguments. On iOS the desktop's window code runs
  as it is (a finger is the pointer and fills the finger slots). Android has its own
  window and loop, `src/android_window.rs`, over the `android-activity` crate `winit` is
  built on there and hands on, with no `winit` loop: that one does not pass on an
  activity destroyed, and this one ends the run for it, saves finished, and the next
  activity starts the program again in the same process (`src/life.rs` is what the app
  is told for each thing the system says, tested on any machine). Android also has
  `src/android.rs`: the `android_main` GameActivity's glue calls (written into
  the player by its `android_main!` macro), the apk's assets handed over as the game's files,
  standard output and error sent to the system's log, the arguments from the app's own
  system property (`debug.frost.args.` and its id), and the process ended when the program's `main` returns because the game ended (when
  it returns for a destroyed activity the process is left for the next). Its
  parts that ask nothing of the system are `src/apk.rs`, tested on any machine.
  `haptic` buzzes in the player's hand once, the one door for every target: UIKit's
  feedback generators on an iPhone (`src/ios.rs`, on the main thread alone), the decor
  view's `performHapticFeedback` on Android (`src/android.rs`), the page's `frost.haptic`
  in a browser (`navigator.vibrate`, once the page was touched), nothing on a desktop.
  The pool of threads (`src/workers.rs`) also takes work nobody waits for: `behind` gives a
  `Handed` whose `done()` a frame polls and never waits on (a picture's level decoded for
  a later frame, `frost_remote`'s `parts/arriving.rs`), taken only when nothing else is
  queued, by half the threads at most and never by who waits for other work; where there are no threads (a
  browser) such work runs when its `finish` is called.
  `Line` (`src/line.rs`) carries datagrams to one host, lost ones lost: UDP natively, the
  browser's own WebSocket on the web (`src/web/seam.js`), opened again when it is cut. A
  page of a game that names a relay has its room in its address (`#K7MX2Q`): the player is
  started with `--room CODE`, and `show_room` writes the address (`page.rs`, `ROOM`).
  A game and its page say things to each other by `page_said` and `say_page` (`frost.say`,
  `frost.on`: `page.rs`, `TALK`), and the page's own script is `[web] script`
  (`frost_remote`'s `page_script.rs`: the module and what it imports, copied into `game/`).
- `frost_profile`: timed spans and counters, added up per frame. Any crate times its work
  with `frost_profile::span("name")`; the protocol's `profile.frame` returns the last frame that drew a picture (a read draws none), with its step, and `profile.frame {step}` a step's parts as it was played (`recorded`): the 16 slowest steps of a run keep theirs past the minute. It keeps the
  last 600 frames too: `profile.frames` gives the median and the longest per span over
  a range, which is the number to compare before and after a change (one slow frame
  does not move a median). And it cuts the same numbers by step: `profile.steps` gives what
  each step of the last hour took and names the slowest with where their time went (kept
  for the last minute), whoever stepped the game: a tree from the step through its stages
  and scripts down to each engine call a script made, by the line that made it, and with
  `totals` the same tree added up over a stretch. Each frame also keeps a row: its
  present-to-present time and missed refreshes, the graphics card's time for its work
  (`frost_gfx/src/gfx/timing.rs`: timestamps at each pass's edges where the device has
  them, resolved once the device is done and read a few frames later, never waited for;
  none on WebGL2 or the iOS simulator), and its script work, draw calls and triangles.
  Frames slower than their budget and twice the median are caught as spikes as they end
  (`frost_profile/src/spikes.rs`), each with its frames around it and a cause.
  `profile.summary` says in sentences what bounds the frames and ranks their costs by
  script line or pass; `profile.spikes` lists the spikes with why (`wait_ms` long-polls
  for the next); `profile.watch` sets what a spike is (`frost_remote/src/profiling.rs`).
  Each says `whose` it was, `game`, `collector` or `machine`, null where one frame's numbers
  cannot tell; `frost profile summary` plays the worst again to tell
  (`profiling::play_again`) and lists the machine's last. With no graphics adapter it plays
  the steps without drawing (`Session::draw_and_wait`) and says that drawing was not measured. Luau's collector is the span `collect` (steps and time, no
  bytes), and `profile.steps`' totals, `profile.summary` and `profile.flame` give each Luau
  function the time it took itself (`frost_profile/src/samples.rs`), but not in a page.
  Design and what comes next: `docs/design/profiling.md`.
  A spike whose time went to the view ring's spans (`stream.want`, `stream.turn`,
  `stream.upload`, `stream.swap`) has the cause `loading`, ahead of `game_work`.
- A model's numbers (`src/streams.rs`, VMSH 7): each of a vertex's is a column of differences
  from the vertex before, its bytes apart, for gzip; a place several vertices share is kept
  once, a tangent as it differs from the one `src/tangents.rs` makes of the uvs, and outline
  seams not at all (`hull.rs` works them out as a model is read, in one pass). Nothing is
  rounded and no vertex moves. Versions 2 to 6 are still read. A picture inside that no
  material shows is read, so a damaged one is refused, and left out.
- `frost_assets`: a game's pictures and models read from their files, and the cook, which
  makes each asset into what a player loads and keeps it in a cache under the SHA-256 of
  everything that went into it (`frost cook`). The cache is held to 20 GB (`cache/room.rs`,
  `Cache::make_room`): past it the blobs read longest ago go, by their modified time, which
  `get` and `kept` set again when it is over an hour old; one is of use for a day after it was
  read and for as long again as it had been, and stays whatever the size. Called by
  `frost_remote`'s `cooking::hold_to_its_limit` at the end of a build of a game or a frame
  that cooked, once a program, on a thread the program's end may cut off, and once an hour a
  folder (its file `looked`); staged leftovers a day old go too. A path `kept` gave may be gone
  when it is read: the one reader, a picture's job (`parts/arriving/jobs.rs`), reads its file
  again then. An export's own cooking for the web asks for no look: the next load that cooks
  does. A glTF material that is masked and says
  `"extras": {"coverage": true}` (`AlphaMode::Coverage`, `VMSH`'s mode 3, drawn as a mask)
  has its base colour picture's levels made by `Texture::keep_coverage`: each level's
  alpha times the least 64ths that let through the share level 0 does at the cutoff; a
  packed picture (VTEX format 2) says the cutoff in its header's byte 22 and is read back
  so, and a picture beside the model gets them as it loads (`frost_remote`'s
  `parts/meshes.rs`). Asked for by a model alone, pending the owner's decision on making
  it every masked picture's (`fixtures/glade/woods.toml`). Atlases: many pictures on one. An
  Aseprite file is one too (`src/aseprite/`, the `aseprite` importer, tools only: a safe
  reader from the format's public description, every size bounded; its tags clips
  `STEM/TAG` given to the animator as a game loads, `frost_remote`'s `parts/atlases.rs`;
  `frost export` ships the atlas and writes the clips into the shipped `[clips]`, and a
  player has the `aseprite` feature, `is_atlas` taking the name, only for such a game).
  A ground (`src/ground.rs`, `VGRD` 2) is square, 4 to 4096 samples a side (an odd side
  too: 4081 is 4 km a metre a sample), drawn by `frost_render`'s `grounds.rs` in tiles of
  64 cells at three levels and, over 1024 a side, in wider squares of 2 by 2 tiles and up
  (`Wide`; `grounds/seen.rs` chooses from the widest down by one half-pixel rule; skirts
  close every border; `[lods] ground` says how many pixels, `[lods] shadows` lets the sun's
  maps choose by their own texels), what stands behind its hills left out of the picture by a
  walk outward from the eye over the lowest heights of 8 m blocks (`grounds/hills.rs`), and read whole by `ground.at` and Jolt's height field. It is painted (`src/ground/painted.rs`, `VGRD` 3: up to
  16 layers, each with a colour, normal and surface picture, a painted `mask`, `triplanar`,
  the file's `blend`, `variation` and `wide`: its layers read that many times as wide from
  afar, the count's word's second byte, the draw's fourth number over 32, each layer read
  at both widths only where they mix; `fixtures/meadow/wide.toml`) when its file asks for any of it; its weights are
  worked out as it cooks, and `Painted::atlases` and `codes` are what the device reads.
  `frost_gfx` draws it by twins of the ground's lit pipelines (`painted.rs`,
  `shaders/painted.wgsl`), made only when `Warm::painted`, its layers' atlases bound as a
  material's own pictures for each of its meshes' draws (`Paint::own`, a mesh's own bind
  group natively and `SET_MATERIAL` before its draw in a page, so each painted ground of a
  frame is drawn in its own layers), and as such a material it reads no reflections, which
  a pass binds in that place: whoever names a lit pipeline's kind asks `Lit::of`
  (`graph_lit.rs`), so a game with `ssr` or a flat mirror draws it, and a material's mesh,
  by its own pipeline (`traced.toml`, `lake.toml`); `frost_render::Renderer::set_painted_ground`;
  `fixtures/meadow`. Its `tints` (two factors and the layers they colour, a bit a layer,
  the count's word's bit 16 and three words after `variation`, written only when the file
  says them; a layer's `tinted = false`) reach the device as the ground's draws' emission,
  and `painted_tinted` (`shaders/painted.wgsl`) multiplies the tinted layers' colour by
  one to the other over the field's variation, the grass's with it (`flowers.toml`).
  A scatter (`src/scatter.rs`, importer `scatter`, `VSCT` 1) is a `.scatter.toml`'s kinds
  placed over the ground it names as it cooks: cell by cell from a seeded splitmix hash,
  kept by slope, height and the summed weight of named layers (each drop counted by its
  reason), tilted, sunk and sized, by + - * / and square roots alone (`sin_cos`), so the
  same bytes everywhere. A kind with `places` is placed by a text file instead, a line a
  place (`scatter/places.rs`; put in cell order by the cook; left out of an export, which
  ships the table), and needs no ground. A cooked file with no source beside it plays and
  is refused by `E0595` where an export or `frost check --costs` would cook it
  (`frost_assets::NO_SOURCE`, `frost_cli`'s `models.rs`). A frame goes through a kind's
  cells, not its places: a cell (a ball round its places, grown by its model's reach and by
  how far its material says it moves a point) out of the picture, of every shadow map's view
  (`Sight`) and past the kind's far end is one test; each place of a cell gone through is
  drawn at its model's level by the things' rule (`lods::levels_of`), numbered by place,
  level and part. A swaying kind's places change every frame in a wind (the lean is worked
  out on the processor), so the shadow squares they cast into are drawn again; in still air
  they are kept. `frost_render`'s `scatter.rs` (`Scatter`, `Renderer::set_scatter`, loaded
  by `frost_remote`'s `parts/scatters.rs` before the models, `E0590`) draws each kind's
  places within its far end after every other draw, faded over its band through the screen
  door, numbered from `frost_gfx::MANY` so `run/slots.rs` finds their slots by number
  (a speck's by its place in the frame, whichever emitter's it is);
  drawing data alone (no thing, no collider, the checksum does not move with how many).
  A file called like a level that is not one (`gun-far.glb`, `gun.lod3.glb`) is
  `W0469` (`Painter::never_read`). With `[lods] shadows` (`Renderer::set_shadow_levels`) each of the sun's maps draws a place
  at the level its height as a part of that map's asks for (the same for a place wherever
  the eye is, so no shadow changes level as the eye moves): the picture's draw of another
  level is left out of that map, and a level the picture does not draw is drawn into the
  maps alone, by each draw's passes (`scatter.rs`'s `Mapped`, read by `casting.rs`; the
  sun's cascades past the nearest have bits 19 to 21 of `Batch::visibility`, `cast.rs`),
  only in the cells a map holds. Things with a `Mesh` keep the picture's level in every
  map. `stress/woods` (four kilometres, 125,000 trees) measures it: `shadow.sun` 1.05 to
  0.39 ms of the card a frame, 211,000 draws to 269,000 and the processor's draw 37 to 53 ms
  (the picture's list is no longer every draw, so the device is handed each view's own).
  Its numbers here are of a release `frost bench --draw` at 1080p on an Apple M4 Max at a
  load of 25 to 65, medians of three.
  `fixtures/copse` holds it and a material's `reach`: its two pictures natively and, to the
  lit bound, in both web builds (`tests/web/copse.rs`).
  A model of over 4,096 triangles that a scatter strews, or of which the world holds eight
  things or more at load, is drawn from its far pictures under `[lods] impostor` (0.05) of the
  picture's height (`frost_render`'s `far.rs`: the rule; a kind's own `impostor` comes first;
  things a script spawns later are not counted). The cook (`frost_assets`' `far.rs`,
  `far/bake.rs`; `NAME.vfar`, the model's importer under the profile `+far`) draws it on the
  processor from 8 by 8 ways over the upper half-sphere (`towards`), 64 pixels a frame from
  sixteen samples each: a colour picture whose levels keep its coverage, and a normal picture
  in the model's frame whose normals are as long as the sun they take (`shade`), with the
  second uvs' v; and measures the card its shadow is cast from, how dense it is to the sun and
  how much of it faces away. `frost_remote`'s `parts/far.rs` cooks or reads them once the
  scatters and the models are read, and again when a model is saved; `W0471` says a model none
  can be made of, `W0466` a material that reads the part's own pictures.
  A thing's are one more level of its model (`lods.rs`, `FAR`), a mesh of one place, for a
  thing drawn plainly (`cache.rs`, `plain`). A scatter's kind has a model of its own
  (`FILE#farN`, `scatter/far.rs`): a block of 8 by 8 cells (twice as long a side while a block
  holds under 256 places, split at 65,536) is a mesh of squares, four corners a place, and for
  a kind that casts one of cards, ten, each corner holding its place's middle, up axis, turn
  and size (`frost_gfx`'s `impostor::square`, `card`). `scatter_draws` draws a block in view
  once (`MeshDraw::impostors`), its cards into the sun's maps alone and its squares into the
  picture alone, and passes over a cell whose places are certainly small (`all_past`). The
  device chooses place by place (`shaders/impostor.wgsl`, `impostor_corner`) by the rule the
  processor chooses by, `impostor::Asked`: a hundredth of the size is the least band, so
  nothing is drawn as neither. Within the band both are drawn, each through the other's pixels
  of a door strewn by a hash (`impostor::GRAIN`, `shaders/screen.wgsl`), and a kind's far end
  shrinks its places into their feet. The square shows the three frames round the way it is
  seen, one a pixel by the same hash, the nearest at most of them (their mean is smooth where a
  crown is not), lined up on the model's own axis, and is lit by the picture's normal, by the sky from behind as
  much as it faces away, and, where the sun's maps reach, in its own shade
  (`impostor_shade`); it looks the sun's shadows up its frame's reach towards the sun. All of
  that is in the modules of pipelines of its own, made as a game with far pictures loads
  (`Mode::impostors`, `Twins`, `Warm::impostors`); every other module is the text it was.
  `kept.rs` draws a shadow square holding cards again when the picture's eye changed. A draw that
  moved drops the kept squares of the maps it casts into alone, then or now (`instances.rs`'s
  `passes`, by which each map's draws are selected too): a thing with `Mesh.cast = false`, hair and
  grass none, those cards the sun's and no lamp's.
  `fixtures/copse/far.toml` holds it natively and, to the lit bound, in both web builds;
  `stress/woods/far.toml` measures it. Not built: a far place swaying, casting from a lamp or a
  spot light, or moved by a material's `vertex`.
  A draw with a material has a ball the device culls it by, as any other (`frost_render`'s
  `visibility.rs`): its mesh's, grown by how far the material's `vertex` moves a point
  (`[render.materials] reach`, `MaterialSpec::reach`; nothing for a material with no
  `vertex`); only one whose `vertex` does not say is in every view, as all were.
  A material is on parts too (`MaterialSpec::on`, the models' own materials by name): each mesh
  on the device has its number (`Worn` in `frost_render`'s `meshes/materials.rs`, worked out when
  the models or the materials change), and a thing, a scatter's place and a grown patch take it for
  each part where they name none (`Materials::of`); a model whose parts have several has no far
  pictures unless its kind asks for them (`whole`, `far.rs`). `W0472` is a name no model has. `tests/worn.rs`.
  `stress/woods`' trees lean by a material that says 1 m: the card's frame is 28.6 ms with
  it and 42.8 without (`meshes` 5.6 and 11.8, `taa_seen` 3.1 and 8.7, `shadow.sun` 1.1 and 3.5).
  `fixtures/meadow` scatters 4,986; `frost reference ground`. A kind's `material` and `p`
  (its `thing`) are written last in the table and only when a kind has one (a table with
  none is byte for byte as before); `scatter_draws` gives each draw its material's number,
  `meshes/checks.rs` refuses an undeclared one (`E0437`).
  A kind's `drift` (metres) is cook-time alone: a place is kept only where a smooth noise
  of the kind's own (`ground::painted::noise`) is high, counted in `dropped[3]` otherwise,
  and no byte of the table says it.
  A kind with `grown = true` keeps its rules and no place (`scatter/grown.rs`: `Grown`, with
  `by`, `band`, `near`, `thin`, `blend` and the file's `budget`; a tail of `VSCT` written only
  when a kind is grown), and is grown round the eye (`frost_render`'s `scatter/grown.rs`).
  The ground it grows on is one the world loads (`parts/scatters.rs`, `E0590`), cut into pages of
  17 by 17 samples (height, normal, the ground's average colour, a byte a kind of how much
  stands: `Grown::share`, `Ground::smooth_normal`, `Ground::tone`), coarser the farther a kind is
  seen; a page is worked out once, all that lack at once after a leap and three a frame ahead of a
  walk, and lies in the frame's float picture after its joints (`frost_gfx`'s `cover.rs`: the
  last 512 rows from the end, only rows whose stamp changed written). A patch of a page is a draw:
  a mesh of the kind's model many times over (`MODEL#copies`, with a half, a quarter and an eighth
  of them, a quarter alone for a level another follows; a patch holds what the second level fits,
  so a heavy flower near the eye is no more draws), placed by the posed variant of the pipelines (`grown.wgsl`, in a graph
  made with `Graph::grown`, whose lit corners are `@invariant`; a game that grows nothing has the
  shaders it had), each copy from a
  hash, its rank against its share and distance, so a thinner or farther patch takes a mesh of
  fewer. In a band between two of the model's levels each copy is wholly one or the other, by its
  own hash, never through a screen door. `thin` holds the kinds to `budget` where the ground is
  thickest (its 8 by 8 pieces, 32 by 32 looks each). The processor goes through patches, culled by a ball each (`casting.rs`); a patch
  that casts is in a moving square each frame. `fixtures/sward`.
  Past the kinds' `far` a painted ground of 12 layers or fewer shows them itself
  (`scatter/grown/afar.rs`): a picture over the ground, made on the threads when what grows is, of
  each place's kinds' colours (their corners', their pictures' averages; a picture in blocks has
  none, and counts as the ground's) by how much of the ground each hides, laid where the thirteenth
  to sixteenth layers' weights would be (the glow slot) and mixed in with grain by `painted.wgsl`
  from the first kind's `far` to the last's. A kind with a `near` is no part of it and takes its
  colour.
  Grass (`frost_render`'s `grounds/grass.rs`, `Grass`) grows on a painted ground near the
  eye with no cook: a 4-metre patch model of blades in rank order (a jittered grid, ranks
  shuffled, the first half a second part for far patches) made per ground as the meshes
  go up (`grow_grass`), drawn one instanced patch a draw, numbered beside a scatter's
  (`MANY`, second bit), casting nothing; `frost_gfx`'s `shaders/grass.wgsl` (`stage::GRASS`,
  twins of the lit ground pipelines in `painted.rs`, made when `Warm::grass`) puts each
  blade on the field's height, keeps it by the summed weights of its layers, distance and
  rank, and colours it from the first layer's atlas square. The paint group's pictures are
  seen by the vertex stage for it. `budget` shortens `far`; `Renderer::set_phone` (from
  `frost_platform::PHONE`) a blade of one triangle, less far and fewer.
  `fixtures/meadow/grass.toml` (with a gusting `Wind`).
  Two parts beside a `Grass` (`grounds/flowers.rs`; parts of their own, so no game's
  checksum moved): `Flowers` adds flowers to the patch model after its blades, in rank
  order as they are, a stem of three corners and a head of two squares each (`uv2.y` the
  kind, and a quarter or a half for the head's squares; the colour's bytes the kind's
  colour and height; the normal's `y` its drift), which the vertex shader keeps only
  inside its kind's drifts (a value noise of the kind's own, `grass_noise`) and the
  fragment cuts petals out of (`grass_open`, `grass_cup`; a round fleck when the square
  is under some six pixels); `Blades` is the draw's `look[0]` (`soft` and `through` as
  bytes): softer blade colours with lighter tips, widths that hold a far field's cover,
  blades shortened over the last of `far`, and the sun through a blade. The grass's draw
  says the head's size and the ground's tints in its tile's last three numbers.
  `fixtures/meadow/flowers.toml`.
  The wind is `frost_core::Wind` (`wind.rs`: `of`, `at`, the velocity at a point and time
  from a mean, its gustiness and two rolling waves, and `carried`, its closed-form sum over
  an age), the same formula as `frost_gfx`'s `wind_at` in `shaders/view.wgsl` (a test in
  `frost_render`'s `sky.rs` holds the text to the constants). `frost_render`'s `Wind` (the
  lowest thing's, `sky::wind`) goes into the view block's `wind` vector (`View3::wind`,
  before the clock), which grass leans by (`grass_wind`, on the device); a scatter's place
  of a kind that sways leans by a shear of its rows on the CPU (`scatter::swayed`, so
  `mesh_vertex` is untouched and its shadow leans too), and `specks.rs` draws each speck
  and its trail carried. A scatter kind's `sway` is a tail of `VSCT` written only when a
  kind sways.
  For a view ring (`frost_remote`'s `ring.rs`) a picture beside a model is cooked with every
  level (`profile_with_levels`, a setting of its key: `+levels=colour` averaged in linear
  light, `+levels=data` as data) to VTEX format 1, and `cook_kept` answers where the cache
  keeps it without reading it, so a reader takes one level by a seek (`Texture::head`,
  `Head::level`); `ktx2::level` makes one level of a KTX2 file through the same
  `frost_basis_levels` call (`basis::run`, a count of levels beside the skip).
  A picture is read whatever kind it is by `picture.rs`, in a tool and in a player alike:
  PNG, and JPEG (feature `jpeg`, `jpeg.rs`) and KTX2 (`basis`), which `frost export` asks
  for when `Session::jpeg` and `Session::basis` say the game ships one. A JPEG travels as
  its own file: a lone one, one beside a model, and one inside a model for the web and
  phones (VTEX format 4, its levels made on reading as format 2's are) but where it is
  over 2048 on a side, which is halved and a PNG. The desktop profile keeps levels (format
  1) and says in the header's last byte that the picture was a JPEG.
  A picture beside a model whose material keeps its coverage (`AlphaMode::Coverage`) is
  whole in a view ring, never by level: its levels are made as it is decoded. Of two
  models that share one, the first loaded says whether it does.
  A model is written as text (`src/shape.rs`, cook only; importer `shape`,
  `importers/shape.toml`): `NAME.shape.toml` names parts, each one solid (box, sphere,
  capsule, cylinder, cone, torus, wedge, lathe, extrude, tube) with `at`, `turn`, `round`,
  joined in the order written by `op` (union, cut, intersect) and `blend`, into all before
  it or `in` a named part, copied by `mirror` and `repeat` (line, ring), changed by `taper`,
  `twist`, `bend` and `shell`, painted by `color` (a corner colour, `COLOR_0`) or a
  `[material.NAME]` (a primitive each: color, rough, metal, glow), bound to a `[bone.NAME]`
  (`at`, `parent`, `mirror = "x"` for its twin), with `[socket.NAME]` places
  (`shape/text.rs`, keys `KEYS`, `PART_KEYS`, `SOLIDS`). `shape/field.rs` is the signed
  distance of it all and whose surface a point is on (paint and bone, shared across a
  blend). It is asked of a ball too (`Field::over`: no more than the least in it, or no less
  than the most), by one rule: a solid's own distance (`shape/solid.rs`, each exact, or under
  it where a tube's links overlap) changes by at most a metre over a metre, and what a taper,
  twist or bend (`shape/change.rs`, `Change::undone`) makes steeper widens the ball it is
  asked of, so a place, a block of cells or a part's box is passed over only where nothing
  can be; a `shell` is measured before those changes;
  `shape/contour.rs` meshes it by dual contouring in cells of `detail` metres (blocks of
  four cells passed over when all out or all in, a crossing by bisection, a cell's corner
  where its crossings' planes meet within it, so a hard edge stays one; at most 6,000,000
  cells);
  `shape/thin.rs` thins it to `triangles` by moving corners onto neighbours, cheapest
  first by quadrics, hard edges and the line between two materials or two colours holding
  theirs and no triangle turned from the surface it stands for, and to
  two coarser levels (a half, a quarter) over the same corners; `shape/build.rs` asks the
  field about each corner, in the whole mesh's triangles there (a thinned one cuts under the
  surface), for its normal, colour and up to four bones, and hands
  `model::cook_as` the meshes, materials and rig a glTF file gives it, so welding, seams,
  the rig file (`NAME.rig.toml` beside it) and the `VMSH` bytes are one way. The levels are
  a primitive's chain of index ranges, which `Model::level` hands `frost_remote`'s
  `keep_model` as models of their own (`parts/levels.rs`, `level_name`). 64-bit sums of
  `+ - * /` and square roots, a turn's sine by `scatter::sin_cos`: `shape/tests.rs` pins the
  sums of the fixtures' three and of every solid under every change, run on arm64 by the
  gate and by hand on x86-64 and wasm32 (22 Dec 2026: the same; its doc has the commands).
  A shape's bytes hold its file's name, so its cook key does (`cook_listed`). A name may
  have dots, quoted or not: `[bone.leg.l]` is the bone "leg.l" (`things`).
  `E0610` a line that is wrong (`SHAPE_LINE`), `E0611` a name that is not
  there (`SHAPE_NAMES`), `E0612` no surface, too many cells, a cell over a million from the
  origin (`contour.rs`, `FAR`), over 4,096 solids with every copy counted or 16 parts deep
  by `in` (`SHAPE_MAKES`). A number over 1e30 is refused on its line as an infinite one is.
  `shape::about` says a file's parts, bones, sockets, detail and budget without meshing,
  for `frost cook FILE.shape.toml`, which with `--stills OUT.png` draws it from four sides
  with no game (`frost_remote::stills`, `frost_cli`'s `cook_stills.rs`). Measured on an
  Apple M4 Max, debug profile, loaded machine: the fixtures' lantern 5,000 triangles in
  about 2 s, fox 4,000 in 0.5 s, rover 7,000 in about 4 s (`fixtures/sculpt`, held by
  `frost_remote`'s `tests/sculpt.rs` with its kept pictures and the web tests'
  `web/sculpt.rs`). Not built: pictures on a shape (no UVs are made), a part's own bone
  weights said by hand, more than four bones a corner.
  A model takes a library's clips as it cooks (`src/rig/file.rs`, cook only): `STEM.rig.toml`
  beside a model (`clips`, `rig`, `family`, `hands`, roles; `E0609` for one that is wrong,
  `RIG_REFUSED`) makes `model::cook_as` add every clip of the library the model has none
  of, fitted by `Rig::fit` (`src/rig/fit.rs`: joints paired by `Roles`, `src/rig/roles.rs`,
  guessed from names and the tree for humanoids and quadrupeds; world turns from rest with
  the limbs' rest directions aligned and the facing corrected; hips by the middle of the
  leg tops and the ratio of the ground limbs' lengths; feet, and hands when asked, by
  two-bone IK to the source's goals in that ratio; twist joints by a share of the next
  joint's roll; + - * / and square roots only). It shares `Rig::carry`
  (`src/rig/retarget.rs`) with the load-time `Rig::borrow` of `[poses] from`, whose bytes
  are unchanged. A fitted clip's `Clip::pace` is that ratio, written after the rig in a
  `VMSH` whose rigged word is 2 (`src/rig/cooked.rs`; a model with none is the bytes it
  was), which `frost_core`'s `Skeleton::pace` hands `Gait` and a blend by the ground
  (`World::pace_of`, only in a world with such a model: `bones::Skeletons::paced`). The rig file, a
  shared one and the library are in the model's cook key (`rig_files`), are watched, and
  stay out of an export (`Session::cook_only`). `frost_remote`'s `check.rs` warns of roles
  a library moves that the model lacks (`W0464`); `frost cook FILE` prints both sides'
  roles. `fixtures/rigs`, `frost_remote`'s `tests/rigs.rs` (foot slide, fitted against
  borrowed; a fitted clip in a `Layer` from a joint up over a walk). A `Foot` the body
  leaves `hold` behind while the clips hold it down steps after it (`frost_core`'s
  `feet.rs`: `stepping`, an added field, lifted `off * (1 - off / hold)`, standing again
  within a tenth of `hold`); its test turns a body at 420 degrees a second.
  A hand is held on a point of a thing (`Hand`, `frost_core`'s `hands.rs`): `frost_remote`'s
  `bones_fit.rs` bends every limb of a pose by one function (`bend`, over `reach::two_bone`), the
  legs to where the step put the `Foot`s, then `bones_hands.rs` the arms. A hand's point is worked
  out with the pose, never kept: the world has `held` alone, which the step eases to `weight`. The
  thing it holds is placed by `World::place_under`, off the pose in work where it hangs from the
  same body (such hands go last), and with `Fitted::Feet` where from another, so two bodies that
  hold each other end. `Rig::place_down` and `place_again` place a limb again, not the body.
  A model's shapes (glTF morph targets) are cooked as the corners each moves (`frost_assets`'
  `targets.rs`, `moves.rs`: 16 bits a place over the shape's largest, trimmed), and are part of a
  pose: `Rig.shapes` lie after the nodes in a pose's list of `Local`s, a weight each (a shape is a name and a weight at rest: nodes that rest the same share one), so a fade, a
  `Layer`, a mask and a clip's `weights` channel need nothing of their own; `Rig::posed` gives nodes
  and weights. The device moves a corner before its joints bend it (`frost_gfx`'s `shapes.rs`,
  `skin.wgsl`'s `shaped`): what a shape does lies in the picture of the corners' joints, a body's 12
  weights in the places of the two joints before its first (past 12, `shapes_shown` has the least go
  out before another takes its place), so no picture is bound for them, the frame before's weights are
  there as its joints are, and a level with no shapes counts the same joints. A corner no shape moves pays a compare. A
  face is a clip `face.NAME` the cook makes (`rig/faces.rs`), from the rig file, the VRM file, the
  names of face capture, or a shape alone. A head looks by `Gaze` (`frost_core`'s `gaze.rs`: the
  angles, each step, and the blink from `World::rng`; `bones_gaze.rs`: the neck, head, eyes and lids,
  with every pose, before the limbs). Not built: a coat of `Fur` moved by shapes (its tufts stand as at rest;
  a texel a corner a shape is too much for one), eyes that meet on a near thing, a VRM file's
  `isBinary` and overrides (said by `W0460`), its springs and constraints, shapes of a 2D model.
  Every joint a `Bone`, `Layer`, `Foot`, `Swing`, `Hand`, `Gaze` or `Parent` names is asked for after each step
  (`frost_remote`'s `bones.rs`, `Watch`), and none by a pose: `Skeleton::named` and `turned` say what is
  wrong. One list of checks (`CHECKS`), a function a component, each asked again only where a value it reads, a
  `Mesh.file`, a name or a skeleton changed. As a project loads (`bones::checked`) the first wrong thing is
  `E0574`; a client's edit is refused for what was not wrong before it (`Watch::changed`); while the game runs
  (`Watch::look`) what is wrong is left out, a `Parent.joint` hangs from the thing itself, and
  `Session::warnings` says what is wrong now (`W0474`), so one put right is gone from it.
  A joint a script reads is read off a pose that is kept with the model (`bones_kept.rs`, `Poses`) before
  its limbs are bent, by the versions of the rows it comes from (`World::row_version`); the limbs are
  bent for a joint only where one of them moves it, and the picture's pose is always worked out whole.
  What hangs from a model swings by itself (`Swing`): the sums are `frost_core`'s `swing.rs`
  (a bead a joint and a tip after the last, an implicit spring to the clips' pose, two small
  steps a step; then cloth pairs, bones' lengths, `hold`'s rods for beads and between strands,
  the ground), whose outcome is a turn a joint over any pose. `frost_remote`'s
  `parts/swing.rs` keeps the chains beside the painter, never in the world: stepped once
  after the feet, laid over the pose in `posing.rs` before the skin, shadows and levels.
  Carried and not swung where the net plays a step again, a thing is put more than a metre
  off, or a `Pose`'s clip changes, its own or one it hangs from. A thing something hangs
  from by a joint is posed before the scripts, so a clip a script sets begins a step later:
  every picture, and the swing, reads it begun (`Animation::begun`, `Game::pictured`,
  `World::drawn_begun`, put back to the bit), so a fade starts from the clip before (and one
  that cuts another short from the mix that one showed: `Pose.under`, `frost_core`'s `fades.rs`). A
  snapshot and a keyframe keep how it hangs beside the world (`Kept::swinging`), the net's
  moments do not. Under 64 pixels one small step, under 24 or unseen none (the window
  alone). Declared only in a 3D game whose texts have the word. `fixtures/swing`, `parts/swing_tests.rs`. What a hung thing feels is the
  joint as the clips have it: one on a joint that itself swings does not feel that swing. A joint `hold`
  names and its model has not is its wearer's (`Painter::worn`): the first body up its `Parent`s that has
  it, posed as its clips and hands have it, gives the solver a rod beside the thing's own (`SwingRod`).
- `frost_scene`: TOML scenes, load and save. A scene is cut into runs of things (`cut.rs`), and each run
  is read by the scene reader (`read.rs`: the few forms scenes are written in, straight from the bytes, no
  tree), which gives up on anything it is not sure of before it makes anything, and the general `toml` parser
  then reads that run, so every error is the parser's. `tests/reader.rs` and `frost_remote`'s
  `tests/scene_reader.rs` load texts both ways (`parser_only`) and compare; run them after a `toml` upgrade.
  Both write a part's preset field before the fields beside it, whatever their order
  (`E0109` a name that is no preset); Luau's `spawn` does too.
  The reader is the `reader` feature: every program with the protocol has it, and `frost export` gives it to the
  player of a game that loads 64 KB of scene text or more at once (a scene with what it includes, or every streamed
  cell: `Session::large_scenes`), where it saves more than its 2.4 KB (WebGPU) and 3.2 KB (WebGL2) with gzip cost a download (the empty game's web players with it against without); a smaller
  scene loads in microseconds either way (`tests/shipped.rs`, `tests/web/three.rs`).
- `frost_script`: a sandboxed Luau host. Scripts define `step(dt)`, read and write the world
  and input records, keep a `state` table, and can be reloaded while the game runs. After a
  step `state` is read beside what the world holds of it (`state.rs`, `changed`): a table in
  which nothing changed stays the memory it was in every world kept, and a rollback writes only
  the values that differ into copies of the tables (`turn`), every one of them a new table. A
  script that never ends or allocates without bound is stopped with an error. No JIT. A library is compiled once a
  load and run anew, with globals of its own, for each script that asks for it (`library.rs`). With its `dotnet` feature, C# too: Luau's whole API as calls that write when the step returns (`docs/csharp.md`; a step Fusion compiled asks through each call's site, which keeps up to 16 sets of names with what each resolved to, a field key or a thing found, so a call whose bytes it has seen is answered with no name looked up, and the answers that hold for a whole step, a `World.Find` of a name and an `Input.Get` or `Held` of an action written in the code, are lent with the ring and read in the module with no call: `csharp/calls/sites.rs`, `fusion/emit/engine.rs`, door ABI 9, measured per call in docs/fusion-native.md; natively the step's memory is the world's own arena, so a column it takes is lent as its place there and nothing of it is copied in or out, `fusion_room.rs`, with the door's callback handed the world, `fusion_native.rs`; a set either route writes down is read straight from its record into the change by its key, checked once against the world the step saw, `queue.rs`'s `set_record`, and done by `World::set_at_key`, whose key is checked against its column, `World::key_component`; the parity table is `parity.tsv`, held by `tests/csharp_parity.rs` and printed as the C# side of each call's reference entry and by `frost reference csharp.calls`; a `[State]` struct keeps numbers, truths, things and a `List<>` of numbers or truths, which crosses apart from the numbers: asked for by `KeptList` calls and written back as one record of the write buffer, `csharp/calls/kept.rs`, and kept in the world as a Luau list by `lent.rs`'s `Keeping`; `fixtures/csharp/vigil` is Vigil in C#, the Luau one's world to the bit; `E0482` where there is no C#; a static class marked `[FusionCompile]` is held to what Fusion, the compiler `frost export web` uses, compiles, and `[Fifth]`, its obsolete old name, still marks it until the next release with warning `W0314`, `csharp/renamed.rs`); its `csharp` feature alone loads a script compiled ahead of time (`frost export desktop` of a game in C#, Native AOT, `csharp/ship.rs`; `E0311` names the package an SDK lacks), which is what a player of a game in C# has; on a phone the same library is compiled for the phone and put into the app (`frost export ios` and `android`, `csharp/phone.rs`: an iOS framework, an Android `libvenscripts.so`), which the player opens by the names in `csharp::PHONE`; the phone's runtime is a package fetched once with `--fetch`, of the one version `phone::NATIVE_AOT`. `frost export web` of a game in C# Fusion does not compile whole puts Microsoft's .NET runtime for a browser beside the player (a game it compiles whole, every method of every script, goes to every export as Fusion's code when it asks, `[csharp] fusion = "native"`; the default stays .NET's until Fusion's speed is measured: docs/fusion-native.md, whose eleven kernels `scripts/fusion-bench` measures against C and `benches/fusion/burst` against Unity's Burst; a dictionary that stays in its method has its arrays known as long as its own count of slots through every loop, `fusion/emit/sized.rs`, and machine code's four-row loops are counted down with their rows' addresses summed in 64 bits from the bound read once before them, two vectors a turn where a turn only holds, counts and writes its own rows, `fusion/emit/wide/down.rs`) (`FROST_CSHARP_WEB=0`: Fusion only; `csharp/web.rs`, `dotnet/Web.cs`, `frost_platform`'s `web/csharp.js`; three packages read from a download's `csharp-web/` or the folder `FROST_CSHARP_WEB_PACKAGES` names, fetched only with `--fetch`; its licence and notices in `dotnet/`; `W0316` for files and sockets a page has not; `tests/web_csharp.rs`). On every one of these routes .NET runs with invariant globalization: `frost` starts it so (`csharp/sdk.rs`'s `GLOBALIZATION`), every export's project sets it (`ship.rs`'s `COMMON`), so text with no rule named is compared by code units everywhere; `fixtures/csharp/text` and `tests/csharp_aot.rs` hold `frost run` and a desktop export to one world. A game's C# libraries are compiled with each script and are not it: every route writes their paths into `libraries.txt` for the generator (`Generator.cs`), which takes `Step`, `OnScene` and `OnRestore` from the script's own file alone and refuses a second `Step` there; `compiled.rs` says every error of a compile (`sdk.rs`'s `errors`, in one order, ten at most: `ScriptError::CsharpSeveral`), and an error raised in a library carries the library (`ScriptError::Runtime`'s `library`, from the file `Host.cs` names); `frost_cli`'s `tests/csharp/libraries.rs` holds each. The kit for C# brought from another engine (`docs/kit.md`, `dotnet/kit/` with its design note in `README.md`) is such libraries, not the engine's API: `frost add kit` (`frost_cli`'s `add.rs`, `frost_remote::add_libraries`) writes `Vector2/3/4`, `Quaternion`, `Color`, `Mathf`, `Random`, `Clock`, `Sequence` and `ThingView` into a game's `kit/`; `tests/csharp_kit.rs` holds every member to a value by hand or by `System.Numerics`, `fixtures/csharp/kit` is a game on it whose `kit/` a test holds to the engine's byte for byte; a `[State]` struct keeps a struct of public numbers as a table under the field's name (`Generator.cs`'s `Numbers`, `lent.rs`'s `Keeping`); and a coroutine (a `static` method that returns `IEnumerator` with a `yield`) runs by the engine's `Coroutine` (`lib/Coroutine.cs`), kept in the world where it stopped on every route (`Fusion.Coroutines.cs` reads its slots and where each is live; under .NET `Kept.Dyn` reads the compiler's iterator, in Fusion `fusion/resume.rs` makes it a state machine; `CW108` refuses what neither can keep; `tests/csharp/coroutines.rs`, `tests/fusion_oracle/coroutines.cs`, `fixtures/csharp/coroutines`); loops on threads are the engine's `Parallel` (`lib/Parallel.cs`: chunks cut by the range alone, run on `frost_platform::workers` through the routine `Chunks`, `csharp/threads.rs`; `FROST_SCRIPT_THREADS`, `E0582`, which sets Fusion's machine code's chunks of rows too), each iteration held to writing only its own row or slot and .NET's `Task`, `async`, `Thread` and `Parallel` refused (`CW111`, `Scripts.Threads.cs`), Fusion writing `Parallel.For` as the loop it is (`Fusion.Parallel.cs`); `fixtures/csharp/parallel` plays its run at 1, 2, 4 and 8 threads.
- `frost_gfx`: a graphics device that draws a batch of quads, each a flat colour or a part
  of an image times a colour, into an off-screen target whose pixels can be read back, or
  into a window with vsync. A picture quads draw is a layer of a 2D array texture of its
  size, a shelf (`src/shelf.rs`, `gfx/shelves.rs`, `browser_shelf.h`; never rounded: a
  scaled uv moved texels), its layer the instance's last word, so quads that follow each
  other with pictures of one size are one draw call; short runs of up to eight one-level
  shelves of one set are one draw too, by the quads' twin `mixed_fragment` that reads each
  quad's shelf by the slot in its word's top three bits (`shelf::mix`, `MERGED_MOST` and
  `BIG_PIXELS` say when, from the switch's measured cost against a draw's), never reordered; pictures handed over together share
  a shelf with room for them exactly (no spare layer), and a class whose shelves are full
  gets another twice as large (nothing copied; N pictures arriving one at a time lie on at
  most ceil(log2(N + 1)) shelves: `shelf.rs`); a mesh binds a picture's plain copy, made when first asked
  (WebGL2 has no 2D view of a layer; there a picture in blocks gets it from its bytes). Two backends behind one API, picked by a Cargo feature: `wgpu` (desktops,
  and WebGL2 in a browser) and `webgpu` (the browser's own WebGPU through a small C file,
  with no `wgpu` linked; it has no off-screen targets and says so with `E0206`).
  The engine's own WGSL is carried without its comments, indentation and empty lines
  (`src/shipped.rs`, `shipped!`, worked out as the crate compiles; the files keep theirs), held
  to the same module by naga for every module the engine makes (`shipped_tests.rs`): what a
  device says of the engine's own module quotes a line so stripped, at its line in that text.
  A 3D part with no mask is drawn by a lit module with no `discard` in it (`const MASK`,
  `run/masks.rs`): a card may shade a function that can discard by another road, and an
  Apple card then reads a picture between its levels differently from frame to frame
  (`tests/draw/repeats.rs` and `frost_cli`'s `tests/repeats.rs` draw a tree of
  ribbons again and again). Only a masked part with one sample has the module that
  discards, made when the first masked mesh is put on the device. Nor does a run of whole
  things blend: a card that finds what is hidden before it lights (Apple's) lights only what
  shows, which it cannot under a pipeline that blends or can discard. A run with a thing in
  it that fades (through a screen door, by its opacity, or see-through and writing depth)
  goes by its door twin, which does both (`Mode::blends`, `draws.rs`). A distance pass is drawn
  so too: whole things by a shader that asks no picture and no material (`Mode::bare`), what is
  masked, see-through, fading or painted by a material that discards by the twin that asks. Every such variant of
  the lit pipelines (masked, posed, for what fades, see-through, physical sky, outline,
  many lights) is made as a game loads, by its warm list (`run/warm.rs`, `Gfx::warm`: what its models,
  scenes and scripts say it can draw, `frost_remote`'s `drawn_with`); one a frame draws
  that the list did not name is made then, under a `pipeline.late` span. An outline
  (`outlines.rs`, `shaders/outline.wgsl`) is its thing's hull pushed out by a mitre, drawn
  before the thing and after it, and hidden not by the depth test but by how far ahead
  each surface is (`Graph::outlined`: a `distance` pass, `ao`'s when it has one), so the
  line runs along a thing's foot; it asks no derivative, which backends take differently.
  A game's own effect reads the same distances as `distance`, last in its pass's `read`
  (`measured.rs`, asked by `Graph::compile`, so after every pass the engine adds): the target of
  the `distance` pass the graph has (`ao`'s, `taa`'s or an outline's), else one of its own with a
  depth of its own; its WGSL is given `ahead_at`. See-through things and specks are not in it.
  The camera's lens (`Camera.focus`, `focus_on`, `blur`; `View3::lens`, `Graph::lensed`;
  `focused.rs`, `effects/lens_*.wgsl`) is seven passes after the meshes and before `taa`, from
  their target and those distances: the picture at half and a quarter of its size with each
  pixel's spread beside it, how far what is before the focus reaches (tiles of 16, then of 32
  and their neighbours), up to 64 looks over a disc at half size, and the two pictures put
  together, where a pixel in focus is the one drawn. Before `taa`, because there a pixel's
  colour and distance are of one drawing and `taa` then steadies the edge between sharp and
  blurred; after it hair trembled. A lens that changes makes `taa` count fewer of the frames it
  kept, none at a jump (`focused::settled`): its margin held the lines that were in focus for
  half a second. The passes are not effects a game can name. A game has them whose scenes or
  scripts give a `Camera` a `blur` (`parts/said.rs`), any other from the first picture with one,
  under `pipeline.late`; in a frame with no lens they change nothing; `W0468` is a `blur` with
  nothing in focus. In a street with a cat before it at 1080p, M4 Max, 0.36 ms with the cat in
  focus, 0.56 with the cat a wide blur. Not built: a film's own cameras with a focus; discs of
  a lens's own shape; a see-through thing blurred by its own distance.
  A frame lights up to 144 point and spot lights (`MOST_LIGHTS`; `[render] lights` and a
  tier's `lights` cap it, `Raster::lights`; all of it is the `3d` feature's, so a 2D player is
  the one it was before): `frost_render`'s `lamps.rs` ranks them, the 16
  strongest go in the view's block as ever (they alone cast shadows) and the rest in
  `View3::more`. A game that can have any of those (`Graph::many_lit`, `Raster::many_lights`:
  a scene of it has more than sixteen, or a script gives a thing a lamp, `parts/said.rs`; any
  other from the first picture of a world with more, under `pipeline.late`) has one set of lit
  pipelines (`Mode::many`, `shaders/many.wgsl`), a coat's too: the plain module with a loop after
  the strongest's, in a frame that has more (`view.wind.w`), over the lights of the pixel's cell. A
  second set beside the plain one, made when a world first held seventeen lamps, was 584 pipelines
  for a game with fur, posed models and glass: 0.55 s of one frame in the middle of a fight, 16 s on a
  first start, and it had none for fur. The one set costs the card what the plain one did (within
  0.1 ms at 1080p, M4 Max). The lights are read from a tail of the view's own uniform block (`grid.rs`: 16 by 8 tiles and 32 slices of depth, each a mask of the lights
  whose reach can meet it, made on the CPU in `f64` with room, so a card that rounds a cell
  otherwise still finds every light that reaches the point). No binding, texture or layout is
  added (WebGL2's sixteen textures are the lit pass's whole: `gfx/slots.rs` counts each mesh
  pipeline's as its layout is made and refuses one over, which a test makes them all for;
  the physical sky's data is the first rows of the frame's joints picture, `skin.rs`, so the
  view binds one picture of floats for both; `Sky.air` is that many times the optical depth
  in its table of aerial transmission, `atmosphere/rebuild.rs`, on the processor alone: no
  shader reads it, and at 1 the table is bit for bit what it was; `Sky.cloud_coverage` from 1
  to 2 closes the sky, on the processor alone too (`atmosphere/deck.rs`; the looks `overcast`
  and `storm` start at 2): the light under the closed clouds, most of the way to grey, twice as bright
  overhead as at the horizon, is written where the clear sky's texels are, so the horizon, the
  haze, the fog and the light on things are all read from it; the sun's, the moon's and the
  stars' own light goes out by `SkyData::closed`, the ground gives back `albedo` of it from
  below, and at 2 the sun's shadow map is not drawn. Under a `Sky.picture` the
  sun, the moon and the shadows go the same way (`Params::closed`) and the sky and its light stay as
  painted (`Params::deck` is 0); `Sky.clouds = "soft"` is the
  low clouds' soft form, `weather[0].w` 2 where the slab is 1: twelve columns along the ray
  through the 600 m, read from the sheet's coarse octaves and run straight between, each
  step's climb in six parts that read nothing, the octaves finer than a step read once
  halfway up and none finer than the fragment (`sky_fragment` gives the radians it spans),
  two reads towards the sun a column; `lit/clouds.rs` and `clouds.wgsl` are
  twins, `tests/sky_weather.rs` holds the fragments to the twin, `fixtures/sky/physical/soft.toml`
  the three builds to one picture; measured at 1080p with the sky filling the frame, 4.2 ms
  of the card where the slab takes 2.9, and at its steepest rim 0.205 of what is behind hidden
  from one fragment to the next where the slab hides 0.377; `Sky.land_shadow` is the land's shade past the sun's shadow map (`atmosphere/land.rs`): the
  world's unturned grounds put together at 180 places a side, how high the shade stands at each
  worked out in one sweep from the sun's side into `SkyData::LANDS` (as it is and as it was,
  faded by `blend`), the last slice of a rebuild and all of one for a ground that comes, goes
  or moves; every place the sun is dimmed by clouds dims it by this too (`SkyData::sunlit`,
  `sky_sunlit`); a sky whose target the next pass
  of meshes with depth draws into is drawn by that pass (`Step::within`, `run/sky.rs`), after
  the runs that hide what is behind them and before the first that shows it, where depth is
  still the farthest, so a covered fragment costs none (a
  street of boxes under an overcast sky with soft clouds at 1920x1080, `frost bench --draw`,
  median of three at a load of 46: the card's frame 5.9 ms before and 4.6 after); a frame whose depth `taa`'s
  distance pass already filled with something faded draws it first, everywhere;
  `tests/draw/behind.rs` holds it to the picture of a sky drawn before), such a game's view
  has room for that tail from the start, and the first frame with more makes nothing
  (`shadow_tests/many.rs`, `frost_remote`'s `tests/warmed.rs`); every other game makes the
  pipelines and the buffer it made before. The twin `lit.rs` loops over every light, skipping those out of
  reach, which is the same sum (`frost_remote`'s `tests/light.rs`, 40 lamps); `stress/avenue`
  (200 lamps) measures it (`draw3d_avenue`). Not built: a tier's shadow budget, a light
  baked only.
  A point or spot light lights the fog it stands in where a game asks (`Light.fog`,
  `PointLight::fog`; `fog_light.rs`, `shaders/fog_light.wgsl`, its twin `lit/fog_light.rs`).
  The light is added where a lit pixel, a speck, an outline and the sky have their own fog
  worked out, so a see-through thing has what is before it and what is behind it the rest, and
  no pass reads the frame. In the fog a lamp's light thins by the square of the distance (what
  surfaces are lit by, `(1 - d / range)^2`, over it, times a tenth of the range squared, which
  is as much light in all; the lamp a 64th of its range large): by the surfaces' own law, no
  brighter at the lamp than a metre off, there was no glow, only a stain as wide as the range.
  That is summed along the ray in closed form (a spot's within its cone at six places, by
  angle), and the fog's thickness and what the fog and the air before it let through are taken
  where the sum has its middle: within three hundredths of a slow sum, in ground fog that thins
  by e in 12 m too (the twin's tests). Where no surface is the sky's pass adds it along a ray
  with no end, over the clear
  colour in a game with no Sky (`Graph::fog_lit` puts a pass `fog_sky` before the meshes); a
  flat mirror's own view begins its rays at the mirror, and its reader adds that light
  where it shows nothing. After the lights' tail of the view's block stand each lamp's amount
  and the masks a pixel finds its lamps by (`fog_cells.rs`: 32 columns, 18 rows, 16 slices of
  depth; a lamp is in a mask when its ball, a spot's the ball round its cone, can give a ray
  there light), all within the 16 KB of a block WebGL2 promises. The text is
  in the modules of a game whose scenes or scripts name it (`Raster::fog_lights`;
  `frost_remote`'s `parts/said.rs` looks for it, `W0467` a lamp with no fog to light) or,
  under `pipeline.late`, from the first picture with such a lamp: every other game's modules
  and block are the bytes they were. Measured at 1080p with 40
  lamps of range 5 round reeds, the best of five at a load of 15: the card's frame 3.21 ms
  without and 4.10 with, 40 spots 3.67, six points 3.54 (without the masks 4.55, 4.47 and
  3.6); 0.08 is there before the first lamp, one asked for nothing is 0.03 and its sum as much
  again. Summing at a quarter of the size was weighed and left: reading distances for it costs
  0.3 ms by itself. Not built: a wall between the ray and
  the lamp stopping the light (a lamp in a hut lights the fog outside it). A lamp that casts a
  shadow could look into its own map at four places along the ray, each for a quarter of its
  light (`atlas_map`, `view.faces`): a wall then stops the glow and a window lets a shaft
  through in four soft steps, with no noise. A guess of 0.15 to 0.3 ms at 1080p, not measured,
  and for the sixteen strongest alone, which alone have maps. Nor a cookie in the beam.
  An outline pass (`draw = "outline"`, `Work::Outline`, `run/rings.rs`,
  `effects/outline.wgsl`) is the 2D one: a range of layers' alpha drawn into a
  target padded past the frame, then a ring round it laid over the pass's target in whole
  levels, so it is one picture natively and in both browsers (`tests/draw/outlines.rs`
  holds every pixel to the same arithmetic on the CPU); at strength 0 it draws nothing.
  Screen-space reflections (`[render] ssr`, `Raster::ssr`; `src/ssr.rs`, `shaders/ssr.wgsl`):
  in a graph with `taa`, the lit pipelines of its meshes passes (`Lit::ssr`; never a material
  with pictures of its own) trace each surface's reflection through the picture `taa_keep`
  kept the frame before, against that frame's distances in its alpha, through its camera
  (`View3::before`, `kept` in `moved.w`): even steps across the screen (one a six pixels,
  6 to 32), five halvings, a thickness of 0.1 m, a fiftieth of the distance or the ray's
  step; five reads round the hit as wide as the roughness's cone; faded at the edges, at
  its 100 m reach and from roughness 0.3 to 0.6. Hooked after a flat mirror's reader
  (`mirror::composed`); both share `reflection_shown`, which baked light's glossy part is
  taken down by. Bound with the mirror's target as group 3 (`Command::Reflections`, binding
  1; a white pixel for either not read), on wgpu and in the WebGPU C.
  A `distance` pass before the meshes (ambient occlusion's `ao_seen`, `taa`'s `taa_seen`, an
  outline's, an effect's or the game's own) draws, with one sample, into the meshes' own depth
  with the prepass's bias (`Graph::shared_depth`, asked where the graph compiles; `Mode::fills`,
  `adds` 12 in the WebGPU C), so the lit pass tests it, lights only what shows and makes no
  depth prepass (a masked part is cut a 64th inside its cutoff there, `FILLS`, so no pixel is
  hidden behind a leaf the lit pass then leaves out); with four, into a depth of its own.
  Temporal anti-aliasing (`[render] taa`, `Graph::steadied`; `src/steady.rs`,
  `src/run/steady.rs`, `effects/taa.wgsl`, `effects/taa_keep.wgsl`): a graph with a `taa`
  pass draws its meshes each frame a part of a pixel aside (eight places, Halton 2 and 3,
  counted in frames drawn), and `taa` mixes the frame into what it kept: found again by
  each pixel's motion, which the graph's `distance` pass (ambient occlusion's when the
  graph has one) writes as a second, half-float target of the runner's (`Dest::Beside`,
  `Mode::motion`, `shaders/motion.wgsl`): `mesh_vertex` places each corner again, for a material whose functions
  read the clock (`Mode::clocked`), at the kept frame's clock (`clock()` reads the private `ago` less) and sees it through that
  frame's camera (`View3::before`); the sky by the two cameras alone. Its see-through
  pipelines and specks blend alpha so the target's alpha is what nothing see-through covers
  (`Mode::marks`, `mesh.rs`'s `MARKED`, 16 more on `adds` in the WebGPU C), and `taa`
  takes up to half the new frame there and writes alpha 1; held to the colours
  round the pixel, with a margin only where the surface is the one kept there and stands
  still, no wider than the kept colours round it are apart beyond the frame's (a margin
  of its own held a moved lamp's light and trail, and its reflection on a polished floor,
  a margin above the frame for as long as the view stood still;
  `fixtures/relight/smear.toml`, a room with a circling lamp, and the draw test
  `light_that_changed_and_a_thing_that_moved_on_...`). What it wrote is kept with each
  pixel's distance by `taa_keep`, run by the runner
  into a half-float target of its own after `taa`; a camera that jumps (`steady::cut`)
  keeps nothing. Every effect is bound with a third target for it (binding 4, `three_soft`;
  the first again for any other) and a block of 112 bytes, on wgpu and in the WebGPU C
  alike, so WebGL2 runs the same passes. It keeps into two targets in turn and counts what
  a frame kept only once the next begins, so a browser's frame not shown (a pipeline not
  built yet) keeps nothing; the web test `a_room_with_temporal_anti_aliasing_...` holds
  both web builds to the native picture. A `taa` writing `frame` is refused. A
  thing that moves by itself (a script's, a posed one, an instanced one, one swinging) is
  followed by its own motion (`src/run/moves.rs`, only while `taa` holds a picture): the
  slots (`slots.rs`) note what each written over held in the kept frame, and each part that
  moved or is posed gets a record of four texels (its rows then, its first joint then, or
  that it was not there), put with the kept frame's joints under this frame's in the joints'
  picture (`skin.rs`, `atlas.w` of the view) and named in the bits its instance's word of
  joints has free: 12 for a posed part (4,095 of them), all 31 for another. Only the distance
  pass's modules of a graph with `taa` read it (`stage::MOVED`, `earlier` in
  `motion.wgsl`); a hair of fur moves as the one joint does that moves it most
  (`stage::FUR_MOVED`, `fur_motion.wgsl`). The motion's `w` is below 0 where the thing moved
  by itself, and `taa_keep` keeps those as `-2 - distance` (which `ssr` reads back): `taa` lets a pixel go with a nearer such thing beside it, and drops what
  it kept where the thing just came or was hidden, and where a nearer one has moved on.
  `tests/draw/moved.rs` holds each to the frame drawn at sixteen places of each pixel. A view model is drawn
  last in the distance pass too, after its depth reset (`Mode::reset` with `Mode::motion`,
  `adds` 11 in the WebGPU C), so it is followed as it moves with the eye. Each distance pass
  writes the motion beside its own target, of its own size (`run/steady.rs`). Tests: `steady_tests.rs`, `tests/draw/steady.rs`;
  `stress/street/taa.toml` is the street with it, held by `frost test` to the street's
  checksum.
  One player's picture (`Renderer::show(player)`, player 0 until said): every reader of the
  world here takes `frost_core::Eyes` and passes over what is `For` others, the batch and the
  kept mesh records are made anew when the player changes, and the sky, fog, wind, camera and
  view model are `Eyes::one`'s (`placed.rs`; `show_tests.rs`).
  A picture that is read back (a capture, a shot, `frame.at`, `--picture-at`) is a still
  (`Session::draw_to_read`, `Session::still`): what a frame keeps for the next is not the
  world's (`taa`'s picture and the place it stands aside, which `ssr` is traced in, move
  with the frames drawn; live light with the light of each), so a still keeps nothing of
  the frames before (`Gfx::still`: `taa` forgets, and the frame is the one it starts from,
  in the first of its places, with no reflections on the screen) and starts live light
  from its bake again, traced 32 times round every probe for the world as it is
  (`Renderer::light_anew`, `STILL` in `bake/scene.rs`: the light it settles to, however
  many steps the world has run). It is the world's picture alone: the same for a game
  played to a step, put back to it, drawn at every step on the way or at none, read once
  or twice (`frost_remote`'s `tests/tape.rs`, `a_game_put_back_draws_...` and
  `a_shot_is_the_same_picture_whether_or_not_...`, over `fixtures/relight`'s four
  recordings; `first_frame.rs`'s `a_step_read_again_with_taa_is_the_same_frame`). A player
  holding a step (`--hold`, `?hold=`) shows it as a still too, which the web tests hold
  to the native one. Before, the first picture a process read was `taa`'s first frame and
  each later one was mixed with the one read before it, however many steps back, and live
  light kept what its six rounds had left of the light it was drawn with before. A
  window's frames, `frame.show` and `frost bench --draw` are not stills and trace what
  they did. Measured on an M4 Max, the debug profile, 640 by 360, at a load of 17: a still
  of `fixtures/relight` with live light 215 to 305 ms on the card and 1.2 to 1.4 s on the
  processor (6 rounds, as a frame after a seek: 40 and 205 to 230 ms); with `taa` alone a
  frame's 1 to 4 ms. How many rounds: a round leaves two thirds to five sixths of what is
  left; `wall.toml` is 53 levels of 255 from settled after 6, within one level after 24,
  on 286 of 230,400 pixels after 32; `game.toml` and `dusk.toml` are settled to the byte
  at 32. Settled, `wall.toml`'s near half is black where its bake lit it by up to 112
  levels: the lamp's own ball, which moves and so is left out of the bake, shuts its
  point light in for the live tracer. Not built: a still with `taa`'s eight places drawn
  (steady edges and `ssr` in a shot): measured, such a picture natively and in a browser
  are a level apart on 254 of 230,400 pixels and up to 8 on 7 (the kept picture is half
  floats, mixed eight times), past the lit bound of the web tests, which is the
  maintainers'; a still's rounds each going all the way to what they trace, which would
  halve them.
  The still is drawn again, once the card has finished it, when the frame held
  a pipeline's first draw of a mesh or a picture
  (`Gfx::drew_anew`): on an Apple card such a draw read a
  picture's levels otherwise at surfaces' edges, so a large game's first frame differed from
  every later one (`tests/first_frame.rs`, `frost_cli`'s `tests/repeats.rs`).
  With its `shared` feature (`frost_remote`'s `show`, which `frost` has and a player never
  does) the protocol's `frame.show` copies the frame on the card into three IOSurfaces an
  editor on the same Mac shows as they are, answering the one the call before filled so
  the card is not waited for (`src/shared.rs`; `src/iosurface.rs`, the one file allowed
  `unsafe` and `target_os` for it, 7 Dec 2026; `E0209` elsewhere; docs/editor-frames.md).
  A picture put on the device a part a frame (`gfx/pour.rs`; `browser_pour.rs` on WebGPU,
  where it is kept and made in one call): `Gfx::pouring` makes a texture nothing binds,
  `Gfx::pour` writes as many rows of a level as the frame's allowance has room for (4 MiB
  and 1 ms a frame over every picture, counted again at each submit; span
  `stream.upload`; `all` for a picture a tool takes), `Gfx::poured` gives the `Image` once
  every level is whole, and `Gfx::repaint` makes a mesh's bind group anew with it (span
  `stream.swap`), its buffers and a skinned one's joints untouched; the one before is let go,
  in a browser too (`frost_webgpu_group_free`). No texture half filled is ever bound. Not built: an allowance on the web.
- `frost_render`: draws a world. Entities with `Transform` and a `Rect`, a `Sprite` (a PNG
  picture or a part of one, tinted, flipped), a `Text` (the one built-in pixel font,
  printable ASCII, at a whole-number size) or a `Tilemap` (a grid of characters, each a
  tile of one tileset picture; the map is a text field scripts can read and change)
  become one quad batch, ordered by layer. A map's characters may be any (`src/tilemap.rs`'s
  `Kinds`: ASCII by table, the rest by search; a column is a character, in the renderer,
  the terrain picker (`terrain::squashed`), the 2D shadows and `frost_physics`'s
  `TileCollider`), and its `turns` (an `.added` field, lines like `rows`) mirror and turn
  each tile by quarters (the quad's `uv` and `rotation`, so normal maps follow). Its
  `clips` (`.added`, `"~ = water"`) give a character a clip of `[clips]`, played on the
  step's clock (`Renderer::set_clock`) by the flipbooks specks play (`src/flipbook.rs`,
  in every build, handed over with animation): no world state, and a kept batch is kept
  only at the same clock while a map plays one (`kept.rs`). `E0589` refuses an entry naming
  no clip (`Renderer::missing_tile_clip`, read with the named versions). `fixtures/tiles`
  holds all of it: two layers, 128 kinds, turns, water, a crate on a floor past ASCII. A
  `Skin` (declared last, `of`, `layer`) draws a 2D skin handed over by `Renderer::set_skin`
  (`[skins]`): points weighted to bones, each where its bones' `World::place`s put it, found
  by `World::bone` as a clip's keys find theirs (`src/skin2d.rs`, found again when names,
  parents or `Skin` rows change); each triangle a quad of `frost_gfx`'s
  `ShapeKind::Triangle`, its corners (parts of its box) and their places on the picture two
  rows of `Batch::numbers`, packed into the shapes' buffer (`frost_gfx`'s `triangle.rs`) and
  placed by `quad.wgsl`'s `shape_vertex`: no new pipeline, buffer or browser code, the
  shapes' 92 bytes and instances' 48 as they were. `check_skins` refuses a skin the project
  has not or a bone no thing is (`E0608`). Picking asks a triangle's box. `fixtures/skin2d`,
  the same bytes natively and in both web builds. In a
  game whose frame graph draws no meshes (`Graph::sprites`), a thing's `Material` (declared
  by `frost_remote` only when the graph has materials, `of` and `p0..p7`,
  `material_schema`) draws each quad it makes but a shape's through its material's
  `fragment` (`src/sprites.rs`: each Material row read once a build, a quad naming its row
  in `Batch::numbers`; `frost_gfx`'s `sprite.wgsl` and `gfx/sprite.rs`, `browser_sprite.h`:
  a pipeline of each material beside each of quads, made at load; a run breaks on the
  material, `batch::MATERIAL_BITS`; its numbers and the step's clock in its entry of the
  shapes' buffer, so instances stay 48 bytes; its pictures as group 3, as a mesh's).
  `uv`, `color`, `p`, `clock()` and `texel(dx, dy)`; unlit, not pixel-snapped, plain
  under a Mask. `E0437` an undeclared one, `E0456` one that does not compile (`naga_says`
  in `checked.rs`, which also refuses operators WGSL gives no order between, `strict.rs`: naga takes
  them and a browser draws nothing; `strict/cases.tsv` is held to Chrome by `web/refused.rs`) or has
  a `vertex` or `light`. On meshes a check compiles a material's plain module and one with every
  text that a pass, a thing or a game adds (`checked::forms`), so with every name of ours; a test
  holds the two to all the modules a game with everything makes (`shadow_tests/names.rs`). A name a
  game's file declares at its top that is a word of ours in that module ends in `_ofgame` there
  (`own.rs`, where the text is put before ours: `stage::meshes`, `stage::before`), so it is the
  game's own and ours stays ours; a text that meets none stands as written, and messages say the
  maker's name. In a WebGPU page what the browser refuses all the same (a sample after a
  branch on the pixel, a constant past its type) is said on the console once, at the maker's file
  and line (`browser_module.h`, `whose.rs`), and only modules with a maker's text ask. A WebGL2
  page says it in the same words (`whose::refused_late`). What a refused material is on is drawn
  with the plain one in both, a refused effect's picture goes through as `copy`'s does, and the game
  plays on: the module with the engine's functions (`whose::plain`) stands in for what is refused
  of it, module or pipeline (`Module::drawn` in `gfx/modules.rs`; `draw_plain` in
  `browser_module.h`, `build_again`). What WebGL2 is known to lack (`NOT_IN_WEBGL2` in `strict.rs`,
  a scan of the maker's words) is said and drawn plain from the load on, and is `W0470` in `frost
  check` and `frost export web`. In both players
  a mesh's module is made when a pipeline of it is first built, the others one a frame after the
  first picture (`gfx/modules.rs`, `browser_later.h`). A `Pass` with `on = false` rests a pass that draws
  (`Batch::resting`, `run/rest.rs`: `Work::rests`, meshes, layers and the flat mirror; an effect is
  `E0449`): nothing chosen, culled or drawn, its first write still a clear, to alpha 0 but in the
  frame; no shadows when no lit pass runs; `ao`, `taa` and `distance` go on, and `frame.at` still
  answers as if it ran. A `Pass` gives a game's own effect eight more numbers (`p0..p7`,
  `.added`; `numbers()` in `effect.wgsl`, the block 64 bytes, `Batch::tuned` ten numbers a
  pass). A game's own effect reads pictures of its own (`[render.effects] NAME.pictures`, at
  most 2, `picture_0`/`picture_1`): its row of the frame's table is past the materials'
  (`stage::OWNERS`, `View3::pictures`, `Renderer::set_materials(materials, effects)` in
  frost_render's `meshes/materials.rs`),
  and a material's functions read and write privates the lit module sets (`surface.wgsl`:
  `origin`, flat from the instance's rows; `chance`, whole-number hash with its processor
  twin `lit::chance`; `corner_uv`, `corner_color`, `face_normal`; `lit_normal`, `lit_rough`,
  `lit_metal`, set before `fragment` and read by `lit` after it; `behind`, the distance
  pass's whole surface less the pixel's own, which `parts/graph.rs`'s `reads_behind` turns
  the pass on for), and the part's own five pictures at any uv: a material has 2 pictures
  of its own on every backend because WebGL2's 16 slots are all spoken for (`gfx/slots.rs`).
  `fixtures/glade` (leaves, rock from three sides, water, a fall, cloth),
  bound as group 1 in the material pictures' layout (`stage::Owned::of` gives the group;
  wgpu's `effect_layout_for`, the browser's `effect_pictured_layout` and `SET_MATERIAL`'s
  group word; which pipeline the browser's C is asked for is worked out in the safe
  `browser_recipe.rs`). `fixtures/dissolve` (flash, dissolve, outline, then a grade by `numbers()`
  and its own picture) natively and in both web builds; `tests/swap.rs` takes a saved one in place. With the `terrain` feature a character the
  project's `[terrains]` gives a map's picture is a terrain, its tile picked from the cells
  round it (`src/terrain.rs`: the keys, the rule; `src/picked.rs`: each map's tiles kept
  and picked again only where its text changed; `fixtures/terrain`, W1206 to W1208). A `Camera` entity says which part of the world
  is seen and at what zoom; an entity with `Screen` stays put on the frame. With the
  `fonts` feature a `Text` beside a `Font = { style = "body" }` is written in one of the
  project's text styles (`[fonts]`: a size and a chain of TrueType or OpenType files):
  `src/faces.rs` lays it out and keeps each glyph, drawn once, on 512-pixel pages
  (a style with `field = N` keeps them as distance fields, `src/field.rs`, drawn by
  the shapes' pipeline as `ShapeKind::Field`: sharp at any size, with an `Outline`
  and a `Shadow`'s `blur`, each one more drawing of the whole text);
  `src/ttf.rs` is the one file that calls the C (`src/ttf.c`, which holds stb_truetype,
  vendored in `stb/`). Never give it a font from a player or the network. A field style
  drawn larger than its size is kept that many times finer (`Faces::fit`, to 128 pixels to
  the em; `crisp_tests.rs` holds each glyph to stb_truetype's own picture at the drawn
  size). And how a box looks (`src/boxes.rs`): `Corners`, `Border`, `Halo` and `Gradient`
  make a `Rect`'s quad `ShapeKind::Box` with its `Shadow` before it or `Inset` after, all
  in the shapes' pipeline (`quad.wgsl`, held to the same formulas on the CPU by
  `frost_gfx`'s `tests/draw/boxes.rs`; a gradient in whole levels, exact everywhere), and
  a rounded `Scroll` clips its quads as boxes (`Batch::clips`' radius, `Inherit.clip_r`).
  A `Backdrop` makes a box frosted glass: the game's graph is `Graph::glassed` at the
  lowest layer a scene puts one on (`frost_gfx/src/glass.rs`, `parts/graph.rs`'s
  `glass_layer`), what is under it halved six times and brought up again in whole levels
  (`effects/glass_down.wgsl`, `glass_up.wgsl`), and a glass box reads it as its picture
  (`Device::picture`, `Command::Picture`; `quad.wgsl`'s `frosted`), byte for byte the CPU's
  (`tests/draw/glass.rs`); how far the blur reaches is the `glass_up` passes' strength,
  set each frame from the strongest `Backdrop.blur` (`boxes::glass_strengths`).
  A 3D game's specks (`src/specks.rs`, `shaders/specks.wgsl`) are the speck square, painted
  with a picture, or a game's model, drawn after the meshes in one premultiplied pipeline.
  Their material is the six numbers of a high-end game's effects: `glow` (light times it,
  into an HDR graph's bloom), `core`, `shade` and `erode` to `erode_end`, which read the
  picture as an effect sheet (red its shape, green its hot core, blue the order it
  dissolves in, alpha its dark halo; the plain square makes its own), with `add` how solid
  it is and `fade` or `alphas` how much is left. They ride in the draw's emission and its
  roughness, which no speck reads, so the instance is as it was and a speck that sets none
  is drawn to the bit as before. `lit` (below 0 in the emission's last number) puts the light
  that reaches a speck in place of its own (`shining`): the view's, the sky's from all round,
  the sun's, the moon's and the sixteen strongest lamps', each as a white surface facing it
  has it, with no shadow (not built: a lamp past those, a roof that keeps the sun off). The
  engine's own sheet, `image = "effects"`
  (`src/specks/sheet.rs`), is eight shapes drawn by code (`disc`, `flame`, `spark`,
  `streak`, `ring`, `crack`, `puff`, `burst`), made with its levels when a world first names
  it, the same bytes everywhere, and never asked of the game's files.
  How a speck faces (`Emitter.face`, `src/specks/facing.rs`): the eye; along its flight,
  from where it was `stretch` seconds before (`Speck.from`, worked out in the same closed
  form); or lying on the ground. A lying square is drawn a quarter of the way from the eye
  (more where that is before the lens's near plane), over the same pixels, before every speck, and `speck_fragment`'s `lying` moves its uv by
  where the surface behind each pixel is (the `distance` pass, which `face = "ground"` asks
  for as `depth_fade` does) and leaves out what is far above or below its plane: a decal
  with no decal pass. With an orthographic camera it does not lie right.
  A 3D camera's `Shake` (`frost_core`'s, declared last in a 3D game so no part moves) turns
  its picture by its `x` and `y` in degrees, about its own up and right
  (`meshes/view.rs`' `shaken`), and moves nothing else: its `Transform` and what follows it
  are as they were.
  A speck drawn from an effect sheet covers what is behind it where its light is as bright
  as white, so hot things keep their colour on pale ground and mark themselves for `taa`,
  whose `taa_keep` keeps the distance of a pixel see-through things covered below 0
  (it reads the frame `taa` read as its third target), so the next frame holds nothing of
  what they left past the colours round it: an ember neither fades out under `taa` nor
  leaves a trail (`fixtures/forge`, `fixtures/impact`; `stress/fires`, `stress/impacts`).
  A ribbon (`Ribbon`, `frost_core`'s `ribbon.rs`; declared last in a 3D game whose texts
  name it, `frost_remote`'s `effects`) is a strip through where a thing was: each step after
  the animation `frost_core::ribbons` writes where the thing and its `to` are at the end of
  the component's `points` (a text: a mark and seven numbers' bits an end) with its `time`,
  and lets go the ends older than `life` but one, at most 64. So the strip is world state:
  the checksum, a snapshot and a seek hold it, and no history is kept outside the world.
  `src/specks/ribbons.rs` draws them with the specks: every ribbon of one look (picture,
  `add`, `glow`, `depth_fade`) is one model (`ribbon ...`), made again each frame before the
  meshes go up (`Renderer::make_ribbons`) and written over its own buffers
  (`Renderer::rewrite_model`, what a script's mesh is written over by), a draw a look. A
  strip is a Catmull-Rom curve through its ends, four pieces between two, cut where its age
  is its life; its corners carry its colour and, as the second uv, how much of it is left,
  which `speck_fragment` reads for a draw marked in the screen door's place (`emission.w`,
  which no speck sets). While it is on, its newest end is drawn where the thing is drawn
  (between two steps that is not where it stepped to). Not built: a ribbon in 2D, one
  drawn from the effect sheet (`core`, `erode`), a strip broken by itself where a thing
  jumps (`fixtures/ribbons`).
  Fur (`frost_core::fur`, `frost_render`'s `fur.rs`, `fur/coat.rs`; `fur` feature, `E0615` in
  a player without it): a `Fur` beside a `Mesh` draws its model's coat, declared last and only
  in a 3D game whose texts name it. A coat is made once a model and comb: 12,000 tufts (5,000
  on a phone) rooted evenly by rank, closer where hair is short, each a ribbon of up to eight
  hairs drawn across it, ordered from where hair points to where it comes from so nothing is
  sorted; it is some 70 ms of work, an async function (`coat::grow`) polled by hand until 4 ms
  of a played frame are gone (`Growing::on`, `PIECE`), the nearest thing's first, then those
  `later.toml` names (`grow_ahead`: what the recorded run shows, written by each export); a
  picture read back and a program's first frame grow all theirs whole (`grow_in_pieces`), but for
  a first frame under the splash, which covers what has no coat yet (`cover`);
  its corners carry the joints of the skin they lie over, so hair goes round a bend,
  and how the uv moves over the skin, so each hair is the colour under its own root. Toward
  skin the comb leaves bare it shortens and turns aside (`Skin::bare`). A comb a scene names is
  held as pixels (`whole_images`); one a script names no load foresees, so it may be in the
  device's blocks: a 3D game keeps each such picture's KTX2 file (`Picture::cooked`), and a coat
  decodes its own (`fur::read`), a sky's light has it out of blocks (`out_of_blocks`):
  `frost_remote`'s `tests/combed.rs`, `fixtures/fur/combed.toml`. Three
  levels a look, each a quarter of the tufts of the one before, in four meshes by rank, of
  which only those with a tuft that shows are drawn; a body that fills the picture
  has its coat drawn up to eight times (twice on a phone), each copy's roots moved a little
  over the skin, so the tufts of a close look cost no memory. `shaders/fur.wgsl` (`stage::FUR`,
  twins of the plain and posed lit pipelines in `painted.rs`, made when `Warm::fur`; none for
  a flat mirror's pass) lays, bends, blows and lights them; it blends by how much of a pixel
  hairs cover and writes depth where that is a fifth; less is let go before it is lit (nine in
  ten of a tuft's pixels at playing distance). A `distance` pass (`taa`, `ao`, an effect that
  reads it) draws a coat too, last, by a twin that writes how far ahead those same pixels are
  and no depth, since the lit pass may test that depth and hair would hide hair; a coat goes
  from it between 70 and 50 pixels of its longest hair, 14 and 10 under a camera's lens
  (`far_seen`, `MeshDraw::ahead`), its thin hair first. A thing is drawn with as many tufts
  as are a few pixels wide each, the last fifth of them fading in, and none where its hair is
  under two pixels. Its rim is the
  sky's light from behind through the fine ends at the body's edge (`fur_rim`); hair a few
  pixels long is drawn round that edge alone. Wet, a lock is a narrow streak, dark at its
  root and pale at its tip; short hair stays nearly dry; one tuft in eight is a few guard
  hairs past the rest, brighter at the outline. Wet, a clear drop hangs at the tip of three
  in five of those of the first copy round the edge (some dozens; the ribbon there is as wide
  as the drop), a point in it for each lamp behind. All of that comes in with `near` (how
  many pixels long the coat's hair is, 60 to 105), as finer than a pixel it flickers under
  `taa` when the thing moves. `wet_skin` darkens the body's own draws. A coat writes depth and is
  blended, so a see-through thing is put before it, after it, or, where their boxes cannot be
  told apart, drawn twice, cut between by how far ahead a pixel is (`meshes/order/beside.rs`,
  `stage::CUT` in the `over` twins, the piece in the draw's `outline`): behind the coat's middle,
  then before it. Only a game with fur has `CUT` in them (`Mode::pieces`, `over.rs`): the test took
  7 % of the card's time for 64 clear panes over one another. One cut a thing, for the largest
  coat in the picture; a scatter's places and what writes depth are left whole (`tests/furred.rs`). Not built: a shadow of its own, a
  `Tints` list on fur. `Renderer::hairs` (`fur/stands.rs`, `frame.in {hairs}`) is
  `fur_vertex` over again on the CPU: change the two together, `tests/hairs.rs` draws a coat
  and finds each hair where it says; `Renderer::tufts` sums the draw list for
  `profile.summary`'s `fur`. A material's `vertex` moves no hair in either.
  A placement with an odd number of scales below 0 is a mirror image. `handed`
  (`surface.wgsl`) gives its sign once a corner: which way `front_facing` is read, which way
  a normal picture's second axis goes, and which way round a tuft lies; `Swung::air` has it
  for the flutter. Pipelines are what they were (`raster::mirrored` turns the winding where
  faces are culled). `tests/mirrored.rs` draws scenes and their reflections and compares.
  Decals (`frost_core::decal`, `specks/decals.rs`): a `Decal` on a thing of a 3D game is a
  mark on every surface inside a box about the thing (`w` along its own x and `h` along
  its z on the level, `reach` up and down), declared last and only in a game whose texts
  name it. It is one square drawn with the specks, before them, turned to the eye, as
  large as covers the box and as far ahead as the box's nearest corner: before all in it
  and no nearer, since the way from a nearer square to the surface costs a float's last
  bits, which backends round apart;
  `speck_fragment`'s `decal` finds the surface behind each pixel from the `distance` pass
  (which a game with a decal draws, as one with `depth_fade` does), where in the box it
  is, and paints the mark there: its colour, its picture laid `repeat` times along it and
  moved by `u` (which `frost_core::decals` moves by `scroll` each step, world state), or
  a shape of the effect sheet, read at the level of a level floor there. What the fragment
  needs rides in the draw's own numbers, so decals take no picture slot of the mesh pass
  (WebGL2's sixteen are all taken there) and no pass or pipeline of their own; decals of
  one picture, or plain ones beside them, are one instanced draw. It is unlit: an adding
  or a dark mark keeps the shadow under it, a bright covering one is as bright in shade.
  Not built: a decal that takes the light, one projected other than straight down (on a
  wall its picture is drawn out), one that leaves out the things standing in its box, a
  camera with no perspective (`fixtures/decals`).
  Baked light (`[render.baked]`, `src/bake/`): a 3D game's still meshes traced on the CPU
  (a BVH, one fixed spiral of rays a probe, a pass a bounce, the engine's falloff and cones
  with shadow rays, glowing materials, pictures read through the device's own transcoder)
  into a grid: the light the scene gives back in first-order spherical harmonics, and the
  share of the sky and the everywhere light each probe sees facing each of six ways, which
  scales the realtime sky term and the sky's reflection (`tests/baked.rs`' white furnace;
  `bake/trace.rs`' furnace tests: a sunlit wall's form factor, a room's geometric series,
  a panel's light kept, a street canyon's sky)
  (`frost_gfx::Baked`, `baked.rs`, which is also `shaders/baked.wgsl`'s twin); baked as the
  game loads (`frost_remote`'s `parts/baking.rs`) or taken from the cook's cache under the
  SHA-256 of the settings, the bake's own source (its tests left out) and every triangle,
  surface and light, the
  same bytes on any number of threads; a player reads the `SCENE.baked` `frost export`
  writes for each scene (a scene a script loads is lit by its own). Its lit pipelines are
  `Mode::baked` (`const BAKED`; a 3D texture of half floats the card filters, five reads a
  pixel, bindings 9 and 10 of the view group; up to three denser `boxes`). Its reader is hooked into
  the lit module (`stage::baked`, `OPEN_SKY`) and its bindings are in the view's layout (`baked_view_layout`)
  of a game with the table alone, so a game without it compiles, binds and draws as before; all of it, the reader of a scene's grid and the WebGPU C's (`browser_baked.h`, `FROST_BAKED`) among it, is the `baked` feature of `frost_gfx`, `frost_render`, `frost_remote` and `frost_player`, which `frost export` gives a game with the table alone (`Session::bakes`), so a game without it ships the player it shipped before (a player without it refuses `[render] baked` as a key it does not know); `fixtures/bounce` is its game.
  Reflection probes (`[render.baked] reflections`, `bake/reflect.rs`; `frost_gfx`'s
  `reflection.rs`): up to eight, placed or `"auto"` (one a denser box, then cells of at most
  8 m), each captured by the bake's own tracer (`Tracer::radiance`) after its last bounce
  into an octahedral map 64 texels a side with three rougher levels (a 2 by 2 mean, then
  GGX-weighted from a 16 by 16 source), kept in the grid's VBAK bytes (version 6) and as
  more z-slices of its one texture, with the view's `baked` head (`HEAD` 33: the slab's
  height, the count, and each probe's centre, box and fade), so they take no binding and
  WebGPU, WebGL2 and wgpu read the same texels. The lit module reads them (`stage::probed`,
  `PROBES_READ`, `baked_reflected` in `shaders/baked.wgsl`) after the mirror's and `ssr`'s
  readers, on what `reflection_shown` leaves, box-projected, smallest box first, each fading
  over min(a fifth of its shortest side, 1 m): every lit module with baked light has the
  reader, which with no probe adds nothing; `Baked::reflected` is its twin, which `frame.at` does not run (it names the probes unread).
  Live light (`[render.baked] live`, `bake/live.rs`): `Live` keeps the still meshes' tree
  (`trace::Built`) and traces again `probes` of the grid each world step (`Renderer::set_steps`,
  caught up to six rounds when frames were not drawn, back to the bake when the world goes
  back; for a still from the bake and 32 rounds, `Renderer::light_anew`), in a fixed order scattered by a stride, with the frame's lights, sun and sky and
  the `moving` things' triangles (`trace::Moving`, a second tree made each step), each
  half way to what it found, closed probes filled again; four rows of a reflection probe a
  step. Its grid is written in place (`Baked::set_probes`, `set_reflection`;
  `Device::relight`, a texture of the same size kept and written, on wgpu and in the WebGPU
  C's `frost_webgpu_baked`). Same bytes on any number of threads; never in the world.
  A ray towards a lamp stops where the lamp's drawn shadow begins (`PointLight::shadow_from`,
  a hundredth of its range; `bake`'s `short_of`), so a bulb round it shuts in none of its
  bounced light, on both tracers (`a_lamp_inside_its_bulb_keeps_its_bounced_light`).
  Light round the eye (`bake/round.rs`, a world with a `Ground` or a `Scatter` and no box
  written; `frost_remote`'s `parts/outdoors.rs`): four grids of 32 by 16 by 32 probes that go
  with the eye, 1, 4, 16 and 64 times `spacing` apart, on a lattice of the world, so a probe keeps
  its light as the eye goes; one that begins borrows the next wider grid's (`Mode::Borrow`) and is
  traced first. The ground is a field of heights with its layers' colours (`bake/land.rs`), a tree
  its leaves over the field's cells, any other model at most 384 triangles in one tree of places
  (`bake/stands.rs`); `relight_land.wgsl` is their twin on the card. `frost export` writes the
  models as light meets them beside the scene. `fixtures/sward` measured with it: 0.31 ms of the
  card in the middle, 0.72 at the 99th percentile. Not run: a browser, an export.
  `fixtures/relight` (a room with a door that opens and a lamp that circles it) is its game.
  On a device with compute (`Gfx::relights`: wgpu but WebGL2, and the WebGPU C) the probes
  are traced on the card instead (`Renderer::solid_on` asks before the frame and hands the
  steps after): `bake/card.rs` lays the bake's trees (`Bvh::put`, the glow tree's `put`),
  triangles, surfaces and closed-probe levels into words once, each moving thing's shape
  tree once by its mesh, and each frame's light and things (`Instance`: rows both ways,
  surface) and each step's probes; `frost_gfx::Relit` carries them; `gfx/relight.rs` and
  `browser_relight.h` run `relight.wgsl`, the twin of the tracer (`trace`: a probe a
  workgroup of 64; `settle`: hysteresis, the four fill levels, `textureStore` into the
  grid's texture), the grid kept in a storage buffer and put back when the light starts
  again. The reflection probes' rows are still traced on the processor (lit by the bake's
  grid) and handed over as texture slices (`Baked::reflection_slice`). Tests: `bake/live.rs`'s
  `the_card_traces_the_grid_the_processor_does` (a lamp, a glowing panel, a wall, a scaled
  glowing shade: within 1e-3 of the brightest), its reflection hand-over and recapture;
  `frost_cli`'s `web/live.rs`. `render.reflections` (`commands/render.rs`) asks `Live::recapture`:
  every reflection probe whole in the next frame drawn. `frame.at` is answered from the grid
  the card traced for the frame held, read back once (`Session::live_light`,
  `relight::traced`). Per-probe visibility
  (`[render.baked] visibility = true`, `frost_gfx`'s `visibility.rs`): the bake traces each
  probe's map of faces once of the still meshes (`Tracer::faces`: nine rays through each texel
  of an 8 by 8 octahedral map, the plane of the face most of them meet and the share that go
  on past it; a closed probe's a face a millimetre off every way; `bake/seen.rs`), kept in
  `Grid::faces` and after the reflection probes' slices of the texture (a tile of 10 by 10
  texels a probe, the map with the texels across its fold round it, so a way's four texels
  stand side by side; `Baked::head`'s layout vector names the depth), in VBAK version 8 (a
  bake without is version 6, its bytes unchanged; another version is refused, `E0484`, with
  what to run). The eight probes are weighed by how far past those faces the point lies and
  by DDGI's backface term in `Grid::mixed`, `baked.wgsl`'s `baked_seen` and `relight.wgsl`'s
  `mixed` (scene word `FACES`). Tests: `visibility.rs`, `baked.rs`'s bytes and layout,
  `bake/live.rs`'s leak (a 5 cm wall's dark side, and the floor and ceiling at its foot and
  head, which get at most 0.93 of the lit side's light without and 0.00 with) and the card's grid with it, `frost_remote`'s
  `tests/light.rs` (device against twin) and `tests/baked.rs`
  (`fixtures/relight/wall.toml`), `frost_cli`'s `web/live.rs`. `FROST_LIVE_ON_PROCESSOR=1`
  has native wgpu trace live light on the processor, as WebGL2 does, for that web test
  alone. Not built: reflection rows on the card; what a probe sees is not traced again
  as things move.
  `again.rs`: a renderer takes over what the one of the game before had made of the same files
  (`Renderer::take_over`): the pictures on the device, the meshes of each model the two
  share (a model is an `Arc<Parts>`, the same when it is the very one) with their balls and
  boxes, the coats grown, the effect sheet, and the physical sky where it is the same one.
  A model added after the others leaves their balls and boxes as they were worked out.
  `wants.rs`: a model's picture that comes by level (`set_streamed_picture`: a name and a
  size, no bytes; white until `swap_picture` gives it what is on the device) is among each
  frame's wants while a view ring asks (`want_within`): for each such picture the texels of
  its level 0 a pixel covers at its nearest use (the least any of
  the part's triangles stretches its uvs along any line, a hundredth of its surface left
  out, worked out once, times the picture's shorter side, times the metres a pixel at the
  draw's ball's nearest point and as far off the picture's middle as it reaches, over the
  draw's scale), its largest
  size on the screen and its nearest distance, from the frame's draws alone (span
  `stream.want`), so `wants_of` gives them with no device. Every draw within the reach
  counts, in view or not (a played frame goes
  through a quarter of them, `TURNS`; a tool's picture through all), and from where the eye will be (`Asked::ahead`). `repaint` paints
  the parts of a swapped picture again a few a frame and lets the old one go after the
  last; one handed over anew (`set_model_picture`) has the parts painted with it alone painted
  again, at the next draw (`paint_anew`). Not built: wants for a ground's layers, a scatter's kinds apart from their models'
  pictures, or the specks' sheet; a lower rank for what is out of view.
- `frost_physics`: 2D physics on Box2D (C source in `crates/frost_physics/box2d`, built by
  `build.rs`; `shim.c` is the only code that includes its headers and `ffi.rs` the only
  `unsafe`). It keeps one Box2D world equal to five components (`Body`, `Collider`,
  `TileCollider`, `Mover`, `Joint`), steps it before the scripts, writes places and velocities
  back into the world (so the checksum covers them), sends `contact_enter`, `contact_exit`, `sensor_enter` and `sensor_exit` events
  between two entities in slot order, and answers `physics.linecast`, `physics.raycast`, `physics.cast` and `physics.overlap`
  through `frost_core::Queries`. Box2D steps on one thread unless the program asks for more
  (`frost_physics::set_workers`; `FROST_PHYSICS_WORKERS=N` for every verb of `frost`, `E0524`
  for a number not 1 to 16): its parts of a step then run on threads every world of the
  program shares, behind Box2D's own task hooks (`enqueueTask`, `finishTask`), and the
  results are the same bits on any number (every fixture and stress game holds its
  checksums and its snapshots at 1, 2, 4 and 8; `tests/workers.rs`). An exported player
  and a web build never ask, so they stay on one thread until the maintainers choose
  otherwise. A feature of the player (`physics`), left out by
  `frost export` for a game with no collider. A `Joint` names its two ends (`from`, `to`), so an entity can be
  nothing but a joint; one whose end is despawned is removed with a warning (`W1112`,
  in `Session::warnings`). `fixtures/physics` is its game, `fixtures/ballast` the template that starts from it
  (Ballast, the sixth: three rooms, each a scene on `common.toml`, drawn and scored
  like the other templates by `art/make.py` and `sounds/make.py`. A mover; a crate on a
  sensor that is a switch; a kinematic lift that carries and crushes; a seesaw; a cart
  on two wheel joints; one-way gratings; a drawbridge held by a chain whose joints are
  entities, let go by despawning one; darts that are `bullet` bodies; a platform that
  carries sideways. 1973 recorded steps played by `tools/bot.py`), and
  `fixtures/machines` its joints; a shot with `overlay = "physics"`, like
  `frame.capture` with the same, has the colliders, joints and contacts drawn over it.
  Navigation is here too (`src/nav.rs`, `nav/flat.rs`, `sim/nav.rs`; the asks and answers
  are a state of the world, `frost_core::nav`): a script's `nav.request` is answered in
  the physics stage of a later step from a grid of cells baked in 32 by 32 tiles from
  what stands still (`Sim::standing`; `Sim::stood` says when to look again), each search
  whole in one step and counted in cells looked at against `[navigation] budget`, never
  timed and on no thread, so an answer's step is the same on every machine;
  `fixtures/paths` is its game and `crates/frost_remote/tests/nav.rs` holds the rule.
  In 3D, with the `nav3d` feature (`nav/deep.rs`, `sim3d/nav.rs`; Recast and Detour 1.6.0,
  C++ source in `crates/frost_physics/recast`, `recast.cpp` the only code that includes
  their headers and `recast.rs` the third `unsafe` file, allowed on 6 Dec 2026, DISCIPLINE):
  the same asks are answered by the same rule, counted in polygons, on a mesh baked from
  the triangles of what stands still (`Sim::standing`; the triangles and which of them
  are walked are made in Rust), every tile a collider reaches baked before the first
  answer and the mesh put together again from all its tiles in the order of their places
  after any changed, so it is a function of the colliders alone, never of what was baked
  when. A 3D game has it when its project file has `[navigation]` (`Queries::paths3d`;
  `frost export` adds `nav3d` to that game's player and no other); `fixtures/paths3d` is
  its game. The `mesh` example bakes a level and asks 320 paths and prints one line of
  sums, which an x86-64 build and the web build must print too: Recast is built with
  `-ffp-contract=off`, with our stable sort in place of `qsort` and with the C
  library's sine and cosine named out of reach (`build.rs`, `recast.cpp`).
  With its `3d` feature it has 3D physics too, on Jolt (C++ source in
  `crates/frost_physics/jolt`, built by `build.rs` with Jolt's cross-platform determinism
  on; `jolt.cpp` is the only code that includes its headers and `jolt.rs` the other
  `unsafe` file): `Physics3d` keeps one Jolt space equal to `Body` and `Collider` in 3D
  (boxes, spheres, capsules, cylinders), placed and turned by the one `Transform`, which
  in 3D has `x`, `y`, `z`, a quaternion `qx` to `qw` and a scale `sx` to `sz` (a
  collider's size is multiplied by it; physics never writes it), and writes them back each step.
  It sends the four events of 2D physics (a pair of bodies that both sleep still touches),
  and a snapshot holds Jolt's saved state beside its bodies, which putting back makes
  first, so it goes back into the same game, a later moment of it or another loaded from
  the same files. A 3D game (`space = "3d"`) with a `[physics]` table has it (a unit is a
  metre and gravity has three sides); `physics3d` is the feature of `frost_remote` and
  `frost_player` that has it, and `frost export` gives a 3D game that in place of `physics`.
  `physics.read` answers each 3D shape with its size, middle and turn. `fixtures/space`
  is its game: 160 things of four shapes tumble into a pit, a lift and a sensor, drawn
  from the side, one checksum and one picture natively and in both web builds. Its
  `fall` example drops 640 boxes into a pit and prints the run's checksum, which the web
  build run by Node must print too. A script asks `physics.linecast(x1, y1, z1, x2, y2, z2)`
  (Jolt's own ray; of two met at once the lower body number, since a snapshot does not
  keep Jolt's order of finding them). Not yet in 3D: joints, the mover, the other script
  questions and pushes (each refused with a sentence), contacts and joints in
  `physics.read`. The overlay in 3D is each collider as lines (`Physics3d::wires`,
  `sim3d/wires.rs`: a ground by its heights, a mesh and a hull by their model's
  triangles) drawn through the picture's matrix (`overlay::draw3d`); `fixtures/quarry`
  and `fixtures/ground` keep a shot of it. Its joints and contacts are not drawn.
- `frost_audio`: plays what a game asks to be heard. It reads WAV files and, with its `ogg`
  feature (stb_vorbis, vendored in `crates/frost_audio/stb`), Ogg Vorbis files (and says what
  is wrong with one that cannot be played), and has two outputs behind one API, picked by a
  Cargo feature: the machine's sound device on a desktop, and the browser's own audio on
  the web, where the engine tells the page what to play. The device is opened once, when
  the game's sounds are first known; sounds or a limit that change later (a sound saved
  in `frost dev`, a project reloaded) are handed to the playing mixer (`mixer/handoff.rs`),
  so the music, the loops and every sound whose clip did not change go on. Both do the same few things and
  the script API offers nothing else: play a sound at a volume and a pitch, loop one
  music track, stop it, hold it and let it go on, fade the music's own volume, set the
  volume of the sounds played once (`sound.effects`) and a master volume, sum the whole mix
  to one channel (`sound.mono`: both sides eased to their mean after the master gain,
  before the cut at full scale; on the page a splitter, four gains and a merger made when
  first asked); and effect loops
  with a handle (`sound.loop`: set, stop, 32 at once, kept beside a snapshot at their
  sample), which with `times` end by themselves (`times = 1` is the sound that can be cut
  off; `LoopState::advance` ends it for the session at the mixer's moment).
  At most 4 voices of one sound and 32 in all are heard; one more eases out the
  quietest, the oldest on a tie, by the same rule in the mixer (`add` in `mixer.rs`)
  and on the page. A played sound has a place left to right (`pan`, -1 to 1): the left
  is heard at min(1, 1 - pan) and the right at min(1, 1 + pan), so the middle is the
  sound as recorded; the page does it with a splitter and two gains, because the
  browser's own panner has another law. `frost_script` works the pan out when the sound
  is asked for, from `at = entity` or `x`, the camera and the frame's width, which
  the host is told (`set_frame_width`); the request carries only the pan.
  The page mixes with Web Audio nodes and is held to the mixer by tests. The first mixer
  feature those nodes cannot match sample for sample (a limiter, a filter) reopens the
  question of the page playing the mixer's own samples through an AudioWorklet.
  It is reopened and decided, with measurements: the page is to play the mixer's
  own samples. Until that module is built (it needs a file with `unsafe`, the maintainers' to
  allow), the limiter and a loop's low-pass (`sound.loop`'s `cutoff`, `mixer/loops.rs`'s
  `Low`, its tangent from `frost_core::low_pass` so every machine makes one filter) are
  the mixer's alone: a desktop, a phone and `--wav` have them, a page plays without.
  The mixer (`mixer.rs`, the `mixer` feature) names no device and builds for
  `wasm32-unknown-unknown`: with a tape and the WAV reader it is 55,773 bytes there,
  23,659 gzipped, built as the `ship` profile builds.
- `frost_ui`: the game's interface, stepped before the scripts. An entity with a `Node` is
  a box in a tree (`Anchor`, `Stack`, `Grid` place it), and a `Button`, `Slider`, `Choice`
  or `Toggle` on it is used with the actions the project names under `[ui]`: directions
  move the focus, accept uses it, back goes back, the pointer hovers, clicks and drags;
  a `Bar` shows a number. A use sends the event the node names, which scripts read in
  the same step, and a pointer press that began on a node is not the scripts' to read.
  `Anchor.to` (`.added`) places a node on the point a thing of the world is seen at
  (`frost_core::seen`: the 2D camera as drawn, or `screen_project` in 3D; hidden behind
  the camera or gone), looked at again each step (`src/seen.rs`): only nodes whose point
  moved are placed again (`fixtures/labels`). A node `For` a player is placed through that
  player's camera, one for several through player 0's: the same place on every machine. On a
  window that shows more than a networked game's frame (`Session::beyond`) the nodes are laid
  out a second time, in that window, by the same code (`src/boxes.rs`, `src/wide.rs`; only when
  the frame's boxes changed), drawn there by numbers the drawing alone is lent (`frost_core`'s
  `world/elsewhere.rs`: no write unless they changed), and the pointer is taken back to the
  same share of a node's box in the frame (`Ui::taken_back`; a press keeps its node;
  `frost_remote/src/play/aim.rs`). A view keeps the frame's length. Each
  player's input drives the nodes `For` them (`focus::Whose`), with a focus kept of their own in
  the world (`frost_ui`, `frost_ui.1`…), player 0's all others too, and a press the interface
  takes is taken from that player's input alone. `depth` (hidden by what stands in front) is
  not built.
  It writes `Transform`, `Rect`, `Sprite` and `Text` by name, and what a node takes from
  the nodes it is in (hidden, faded, grown) into `Inherit`, a component of its own that
  the renderer multiplies in by name and that a node is given when it needs one: a node's own `Opacity` and `Scale` are the author's. A node with a `Scroll` is a view (`src/scroll.rs`): it moves what it
  places by its `x` and `y`, kept to how far that reaches, and gives each node in it its
  views' clip in `Inherit`, by which the renderer leaves out what is out of sight
  (`frost_render/src/clip.rs`) and draws the rest inside a scissor (`Batch::clips`). It keeps the
  focus in the world's state (`frost_ui`), so a recording replays a menu. Its components
  are declared only in a game with a `[ui]` table or a `Node` in a scene. The physics'
  likewise: only in a game with a `[physics]` table or a scene that gives an entity one
  (`physical` in `frost_remote/src/parts.rs`; scripts are not read to decide it, so a game
  whose scripts alone make colliders writes the table), and `Font` only with `[fonts]` or a `Font` in a scene.
  `Clip` and `Tween` are in every game. `ui.tree`
  reads the laid-out tree over the protocol and `ui.focus` moves the focus, as a script's
  `ui.focus(entity)` does by leaving the node in the world's state (`ui.focus`). The focus
  rules (grids, stacks, what is remembered) are `src/focus.rs`. It knows no renderer: whoever
  steps it hands it a `Measure`, which says how big a text is drawn (`frost_remote` gives the
  renderer's `measure`), so a node with a `Text` and a stack with no size fit what they
  hold. `E13xx`. `Stack.stretch` (CSS's `align-items: stretch`) and `pad_left` to
  `pad_bottom` are `.added`, and `Look` (a control's own colours by state, in place of
  `[ui.theme]`) is declared only in a game whose scene names one (`Ui::declare_look`), so
  no game without them moves. UI 2 (docs/guide/guides/ui2.md): a scene's
  `include` of `ui/NAME.tsx` is a screen in Preact TSX with Tailwind classes, compiled as
  the game loads by `frost_remote/src/tsx/` (the `tsx` feature, the tools' alone: a
  hand-written reader of the subset, no dependency) into `.frost/ui/NAME.toml` (the nodes)
  and `.frost/ui/screens.form`, their logic in the engine's form, which `frost_ui::screens`
  runs with no script machine, in a game in any language (hooks kept in the world under
  the screens' name `.frost/ui/screens.luau`, kept for the checksums of recorded runs;
  handlers; timeouts on the step clock; of a component, only the statements whose reads
  changed run again, `screens/memo.rs`). `src/screens.rs` (the `screens` feature, which `frost
  export` gives a player only for a game with screens, and which asks for no Luau) loads
  it; it runs after the game's scripts and what it sends outlives its step. A saved screen
  remakes the nodes that changed and swaps the form (`Session::screen_changed`).
  `E0492`-`E0497`; `fixtures/ui2`; numbers as JavaScript makes them, held to node's answers
  by `frost_remote`'s `tests/screens_numbers.rs`.
- `frost_anim`: animation, stepped after the scripts. A `Clip` component plays a clip the
  project declares under `[clips]` (equal frames on a picture, or an atlas's frames by
  name, which `frost_remote` makes into names once the atlas loads, `E0453`; a rate; an
  order, forward, reverse or ping-pong; events sent as frames come up) by writing the
  `Sprite`'s part or its `frame`; a `Tween` entity, which a script
  makes with `tween(...)`, takes one number field of an entity to a value over a time
  with one of nine easings. It knows no other subsystem: it reads and writes components
  by name. Everything it keeps is in the world, so the checksum covers it. A sprite's clip
  may be chosen by the project's `[acts]` instead of a script: `Acts` beside the `Clip`
  plays a state graph (`frost_core::act`, the one a 3D `Pose` plays; states name clips,
  transitions test fields, events and `done`), stepped before the clips; `game.info`'s
  `acts` gives the graphs (`fixtures/acts2d`, `tests/anim.rs`). 2D bones are things under
  things (`Parent`, each a `Transform` and a `Rotation`), and a clip of `keys` (`src/keys.rs`;
  `[clips] NAME.keys`, read by `frost_remote`'s `project/clips.rs`) moves their number
  fields from key to key in a straight line, one frame as long as its last key, its bones
  found as `PLAYER/BONE` or `BONE` (`E1005` a missing one, at load), chosen by a script or
  by `[acts]` as a sprite's clip is (`fixtures/bones2d`, the same bytes natively and in both
  web builds). A bone is found from the player by `World::bone` (the player's or a thing
  above it's name, a slash, the bone's; else the bone's), which a 2D skin finds its bones
  by too (`frost_render`'s `skin2d.rs`). A key's values are `Value`s: numbers run in a
  straight line, whole numbers and texts hold each key until the next (`Keys::held`), so a
  slot's picture (`Sprite.frame`, `Skin.of`) and draw order (`Sprite.layer`, `Order.at`)
  are keys too (`fixtures/slots2d`, the same bytes natively and in both web builds).
  `Reach` (`src/reach.rs`, `target`, `bend`, `weight`) is two-bone IK on the end of an arm:
  stepped after the clips and before the tweens, it turns the two bones above it so the end
  lands on its target (`frost_core::reach::two_bone`, the law of cosines in the chain's
  plane, `libm`'s `atan2` and `acos`, for a 3D limb to use too), mixed by `weight` the
  shorter way round; the bones' lengths are their children's places; `E1006` an arm or a
  target that is not there (`fixtures/reach2d`, the same bytes natively and in both web
  builds). Not built yet: a Spine importer.
- `frost_remote`: a session (one game loaded from files or from texts in memory, stepping),
  the real-time loop that plays one from the keyboard (`Play`), and the protocol that
  serves it: the command catalogue, JSON-RPC over standard streams or a local TCP port, and
  the MCP adapter. And multiplayer by rollback (`src/net/`, `docs/multiplayer.md`; the input so far is `runs.rs`, whose blocks every kept moment shares): `Rollback`
  plays ahead on predicted input and puts the world back when a real input differs (a step's
  checksum is taken once, as it is confirmed, and in a shipped window only where it is compared; `examples/replayed.rs` times a step played again, and `net/tests/seen.rs` counts what a shooter is shown wrong of one fight, by the line, the cost of a step and `delay`, with no clock); the
  `net.` commands play it with peers over the standard library's UDP, inputs only, the
  worlds' checksums compared and a difference named by part, thing and value; a `[net]`
  table; `E0540`-`E0549` and `E0565`-`E0570`; `fixtures/duel` (2 and 4 players, and `lobby.toml`, Duel with a menu of its own that
  hosts and joins by `net.host()` and `net.join()`, requests the program does after the step: `src/net/menu.rs`). Which player a program shows (`For`, `frost_core`'s `eyes.rs`) is the session's (`src/session/eyes.rs`: `Session::show_player`, outside the world): player 0 alone, the peer's own from the match's start, a late joiner's from the join, player 0 again after `net.leave`; that player's held input is what is bound to them, or with nothing bound player 0's bindings, `Session::held_by`, and the pointer there is held as the game asks for that player (`Play::capture_wanted`); a touch slot's `while_shown` node is asked of the player shown; whether a person plays a player (`input.person`) is part of a step's input (`frost_core`'s `Marks`, beside the values in `InputFrame` and in every run of the history; a network step nobody played has the bits `net::rollback::AWAY` in every action), written to a recording only where the bindings do not say it, and `fixtures/duel/bots.toml` plays its empty seats by it; `--player N` of `frost run`, `dev` and `film` and a shot's `player` show another's; `fixtures/eyes` (two players, each a camera and a HUD, a shot of each) and `src/net/tests/eyes.rs` (equal checksums, different frames). The `relay` feature (no player has it) adds `frost relay` (`src/net/relay/server.rs`): one UDP socket and, when `FROST_RELAY_WEB` names it, one TCP port for browsers (`relay/web.rs`: WebSocket with the framing of `src/web_socket.rs`, a message a datagram, `GET /` a health check, TLS a proxy's), one thread, rooms by a 6-character code, every input passed on as it comes, checksums compared, its socket read through `quinn-udp`, every packet sealed after the netcode standard (X25519, ChaCha20-Poly1305, BLAKE3), connect tokens (`token.rs`, version 2: the player's lasting `user` and the item numbers they own, for one room or any, under HMAC-SHA256; `frost relay token`, signed with a token key `frost relay --token-key` writes alone for a game's server; one that is brought is checked on an open relay too), a fresh relay value in each connection's keys, nothing counted for an address before its cookie, a room's input width said when it is made, 1 to 32 actions (`E0588` past it, by the client before it asks and by the relay), one refusal for every join an open relay refuses, a key only from a file of mode 600 and never printed, settings from the environment or one `.env` file (`E0583` to `E0585`, `E0588`; docs/design/net-relay.md, steps 2 and 3; docs/guide/guides/relay.md). A session plays through it as peer to peer: `Transport` (`src/net/transport.rs`) is what carries one datagram, a UDP socket or a seat in a relay's room (`src/net/relay/seated.rs`), under the one `Link` with its reading thread and test conditions; the `relayed` feature is that seat (`relay/ask.rs`, `client.rs`, `seated.rs`: polled from the frame, no thread), which `frost` and a player of a game that names a relay (`[net] relay`, `relay_key`, `Session::relayed`) have, a browser's too; the menu's `net.host()` makes a room, `net.join(CODE)` takes a seat, `net.join()` any of the game's (`net/menu.rs`), and `frost dev`, `frost run --headless` and a player take `--host` or `--join CODE` (`Session::net_meet`), the first two another relay by `--relay ADDRESS --relay-key KEY --token HEX`. An export writes `made_from` (the source's hash) at the top of the project it ships, so a page, a phone and `frost` on the source are one game. The relay rules every seat's input of every step and keeps the time (`relay/clock.rs`: what came in time, else what the seat held last once `[net] late_ms` has passed, else nobody), so a session in a room (of up to 16 players, `relay::SEATS`; `relay/seat.rs`, `Net::tick_seated`) waits for nobody, plays its own input as a guess and plays again from where the relay ruled another, and fallen behind what is ruled gives its next input past it at once; where playing takes over 6 ms a step it keeps up to 6 of its inputs' steps given ahead instead of playing them ahead (`relay/afford.rs`, by the measured time of `Rollback::take_spent`, told as `net.delay`). Motion no step took for 250 ms, or made before a session is given its first input, is let go (`play/motion.rs`, `Play::let_motion_go`). A pointer's motion (`project::motions`, told the relay as `Asked::motions`) is never repeated: `clock.rs` rules it 0 where it came too late, `Rollback::input_for` predicts 0, and `Rollback::owed` keeps what this player made and was not ruled, for the next `guess`. A press is owed the same way once it is up again (`Rollback::owe`), and one down and up while no step was given an input is kept for the next (`Play::unread`). How early inputs come is judged only once they are as far ahead as they should be (`AtRelay::judge`, `look_again`); the tests are `relay/clicks.rs`. What is given and not yet played turns the picture's camera at once where it has a `MouseLook` (`frost_core`'s `mouse_look.rs`, declared in a 3D game that names it; `src/looked.rs`, `World::drawn_at` in `Session::present`): lent to the drawing and put back, never in a step or a kept picture. A press given ahead is shown and heard so too where a thing has an `AtOnce` (`frost_core`'s `at_once.rs`, declared in a game that names it; `src/net/at_once.rs`, once a turn): its `Opacity` is lent (`World::drawn_faded`), and `Rollback::early` lets the script's own flash and sound go by at the press's step, which moves on with a press that is owed. A seat nobody has is taken while the game runs, by the ruled inputs from step 1 while the relay holds them (512 steps), else by a moment another player's machine sends through the relay (`relay/moment.rs`; a giver whose pointers are as wide first, since Box2D's image is laid out by them). A web page and its game talk (the feature `page`, which a player has only for a game that names it, `Session::talks`): what the page says is `[input] activity` (`src/page.rs`; `input.page` over the protocol), which a relay gives the step of the player's next input that counts, sent with that input to every seat (`relay/words.rs`; a connect token as who the player is and what they own), and what `page.say` said is kept with each step a rollback may play again and handed over once it is certain (`Session::take_page`). Not built through a relay: naming the part and value of a world that differs (the relay names the step and the player only). `crates/frost_cli/tests/relay.rs` plays Duel between two `frost` processes through `frost relay`. Project parsing and loading live here once, for every program. Cargo
  features (`protocol`, `script`, `render`, `anim`, `fonts`, `audio` with `device` or `webaudio`, `wgpu`,
  `webgpu`) decide what is linked. A step runs its stages in one declared order
  (`src/schedule.rs`): input, interface, physics, scripts, animation, layout (the interface
  again, reading no input, so a menu a script showed is laid out and has its focus in that
  step), events.
  A game loaded again while it plays (a room is entered, a page is reset) from files that
  cannot have changed (`Source::unchanging`: an export's) takes its models, their rigs, what
  colliders are made of them, its pictures, its Luau texts' compiled code (`Bytecode`,
  `frost_script`'s `host/bytecode.rs`) and the ledger's places from the game before as it loads, and what is on the graphics device once that one is let go (`parts/arriving/again.rs`, `Session::replace`); a game on
  a disk is read again whole, as its files may differ.
  The view ring (`ring.rs`, `parts/arriving.rs`; `[stream]`'s `reach`, `keep`, `ahead`,
  `memory`, `device`, `first`, read by `project/stream.rs`, which no longer needs a grid
  for them): every model picture named is in a ledger, one entry a picture with the finest
  level it has, the one on its way and the one decided. `Painter::pictures_turn` runs
  before each frame, in place of the loader that read every picture whole at the first
  draw (`pictures_due`, gone). With no view key everything is whole, read at the first draw
  a wave at a time (128 MiB decoded at most, one picture alone in a browser) and handed to
  the renderer as before, bit for bit. With one, a picture's floor (levels of 128 pixels
  and smaller) is waited for, a live frame decides from the last wants (what is there
  stays while something within `keep` times the reach is painted with it, and 120 turns
  longer, until something twice as important needs its room; the budget's levels the
  largest on the screen first, ties by name), begins at most four
  loads behind the workers' other work (`workers::behind`: never run by a step that waits for
  its own; one level a job where a source's levels are apart; the pool is
  made as large as the machine's processors less one, seven at most, when the first load
  is handed over: with no thread in it a load would run only when waited for) and pours
  what is done, and says what the ledger holds as the profiler's levels
  `stream.device_bytes` and `stream.pending`; a picture a tool takes (`Session::draw`, so `--shot`, a test's shots and
  `frame.capture`) decides from its own wants with nothing kept and waits for every load,
  so it is the same whatever came before (`tests/finer.rs` on `fixtures/finer`: three
  histories, one picture; `parts/arriving/tests.rs`: nine reaches and budgets by four
  orders of arrival, one run and one picture each), and so does a step a player holds
  (`Session::still`), deciding again while a picture read for the first time was not as
  large as was thought (blocks). `draw_as_played` (`frost
  bench --draw`, `frost profile`) is live, so those measure the ring. A picture beside a
  model is cooked through the cache with its levels (`cooking::picture_levels`) and read a
  level by a seek; with no cache it is read, decoded and halved at each load, by a worker
  (`Source::read_behind`; from a host in a page's own turn). Always whole: a picture a
  sprite or a sky reads too, one beside its model whose levels keep its coverage, one of
  128 pixels or less, and one cooked as a PNG or kept as a JPEG (inside its model, the web's and phones'
  profile), which alone is outside the budget (`Entry::packed`), so an export plays with
  the `device` the desktop plays with. `E0597` a `device` smaller than the floors, `W0465`
  a floor over a sixteenth of a budget, `stream.read`'s `view`, `stream.await` (`E0598`
  when it is not settled in time). Not in the ledger yet: a ground's layers' pictures, the
  specks' sheet, sprites' pictures, models, sounds; `later.toml` is as it was and is not
  routed through it. A promotion holds the old picture and the new together until the new
  is drawn with, over `device` by the old one's bytes for that long when nothing else is
  on its way.
  `src/film/` is the films of a recorded run (docs/film.md): `track.rs` reads a camera file
  (cameras by keys, follow, orbit or the game's own; cuts at a rate or held; letterbox,
  fades, the sound's volume) with every error at its line and column (`E0596`, from
  `KEYS`); `plan.rs` plays the run once, keeps each named thing's place at each step and
  lays the cuts out as frames and the moments of each (`E0591` where file and run do not
  fit); `camera.rs` makes a camera's eye or 2D view at any moment from those places;
  `pixels.rs` averages a frame's moments in linear light and encodes RGB for ffmpeg; `Held`
  holds the filmed run to the recording's checksums (`E0593`). A moment is drawn by
  `session/screen/moments.rs` (`Session::film_picture`: the world between two steps, as a
  window draws it, from an `Eye` shifted by a part of a pixel, `Eye::shift`, or a 2D view)
  and never written to the world. A film's frames follow one another as a window's do,
  each with what the one before kept (`taa`'s picture, which `ssr` is traced in; live
  light a step on), so none is a still; one that held a pipeline's first draw is drawn
  again as the same frame (`Gfx::draw_again`). `film.check` and `film.still` are its
  protocol commands (`serve.rs`); `film.still`'s pictures and `--still`'s are stills
  (`Session::still` before each).
- `frost_player`: the program a game ships as. `frost_player GAME.toml` plays a project in a
  window; built for the web it is the module the exported page loads. One Cargo feature per
  subsystem (`script`, `render`, `audio`, `anim`, `fonts`, `pads`), so a game without scripts ships no Luau,
  one without sounds no sound output and one with no scripts, clips or tweens no animation (any script may call `tween`, so scripts bring it). A 2D game's player has no `3d` (meshes, lights, shadows, skins, the sky, ambient occlusion and their shaders: what `frost_gfx::Three`'s guards leave out), which `frost export` gives a game with `space = "3d"`, a `[render]` pass of meshes, their distance, a sky or ambient occlusion, or a cap on its lights (`[render] lights`, a tier's: a key only a `3d` player knows); without it such a game is refused as it loads (`E0605`). Specks likewise (`specks`): `Emitter` and `Burst` are declared, in their old place after `Spin`, only in a game whose project file, scenes (with includes and streamed cells) or scripts (Luau or C#) name one (`parts/animation.rs`'s `speckled`), so a game that names neither ships no speck code (`frost_core`'s `emitter/none.rs` stands in) and no speck shader (`shaders/specks.wgsl`), and a player without it refuses one that does (`E0607`); a name a script builds as it runs is not seen and is refused as any undeclared component is. It never links
  `png`, `serde_json`, the protocol or the CLI (a test checks). On Android the same
  `main.rs` is built as a library (`src/lib.rs`, a `cdylib` built by `cargo rustc`), which
  is empty on every other system. `--measure` plays the recording in real time and prints
  what the frames took on the device (`measure.rs`), and at its end each stage's median,
  99th percentile and worst (`  stage NAME ...`, `frost_profile::Spread::p99_ns`), the lines
  `scripts/phone-bench` reads back from a phone's log; `--timings` shows the frame times
  over the game in a build that has the `timings` part (`E0801` in one without), kept
  through a reset (`Session::timings_kept`). docs/guide/guides/phone-performance.md.
- `frost_cli`: the `frost` binary, with `frost budgets`, `frost run --headless`, `frost dev`,
  `frost export web`, `frost serve`, `frost mcp` and `frost protocol`. It reads arguments and writes files, and
  `dev.rs` puts the window and the session together; it holds no gameplay and no protocol
  code. `parts.rs` is the table of parts (`csharp`, ours, fetched from this version's
  release, held to its sha256 and unpacked under `~/.coldwave/parts`; `dotnet`, `debugger`,
  `ffmpeg`, `ios`, `android`, others', found and named): `frost install`, `frost remove`, the list
  after `frost doctor`'s checks, and the handing of every command to the part `csharp`'s
  `frost` by one built without `dotnet`. `update.rs` is `frost update [--check | --undo]`:
  the newest release named by `releases/latest.txt` where the installer reads it
  (`https://coldwave.sh`, or `COLDWAVE_FROM`), the download and each part installed fetched,
  held to their sha256 and unpacked by `parts.rs`'s same `unpacked` (each part held to the
  download's own source number) beside this frost's folder, switched in only when whole, the
  old folder kept once as `FOLDER.before` for `--undo`; `E0581` a frost no download put there
  (a checkout's build, a part's own frost), `E0586` a fetch, a sum or a source that differs or a
  move that fails, with nothing changed, `E0587` nothing to undo. Then the new CHANGES.md's
  entries since this revision (`changes::added`). `update_tests.rs` updates from a folder.
  `film.rs` is `frost film` (docs/film.md): the plan of `frost_remote::film`, each moment
  drawn and summed as the run is played forward once, each frame piped raw to an ffmpeg
  found on PATH (`film/encode.rs`: `E0592` with none, `E0594` when it fails), the cuts
  joined and the game's taped sound laid under them, and `film.txt` the record of how it was
  made. `tests/film.rs` films Flint and Pong.
  `recordings.rs` is `frost test GAME.toml --recordings DIR [--write]`: every `.toml` under DIR
  a recording's own file with the `replay` and `checkpoints` it comes to
  (`frost_remote::recording_replay`), each played on a fresh load of the game by `test.rs`'s
  own `play` (up to six at once, `each_in_order`), one line for all, and the first that fails
  played again beside the game as accepted or committed on that recording (`differs::playing`)
  to name its step, value and line; `tests/recordings.rs`.

`frost dev GAME.toml [--port N] [--exit-after SECONDS]` plays the game in a window: sixty
fixed steps a second, drawn every display refresh, with the keys the project binds under
`[input.keys]` (the fixture: A and D run, Space jumps; a binding may name a player, so
two people share one keyboard, as in `fixtures/pong/`). The pointer's buttons are keys
(`MouseLeft`, `MouseRight`, `MouseMiddle`; a finger on a touch screen is `MouseLeft`) and
its place goes to the two actions the project names as `pointer = { x, y }` under
`[input]`, each -1 to 1 across the frame (`fixtures/pointer/`). A gamepad is bound the
same way: sixteen buttons that are keys (`PadA` to `PadRight`) and four stick directions
that are axes by their names (`PadLeftX`), read from the pad with the player's number.
In a browser the page reads pads; on a desktop `gilrs` does, behind `frost_platform`'s `pads`
feature, which `frost` has and an exported player gets only when the game binds a pad. A pad
keeps its player while it is plugged in; one taken out moves nobody. It serves the protocol on
127.0.0.1 beside the window (the port is printed; any number of clients), so an agent can
read, drive and capture the game while a person plays. It watches the game's files: a
saved script is swapped in at once, keeping the world and the script's `state`, and the
time from save to screen is printed and kept (`script.reloads`); a script that does not
compile is refused and the old code keeps running; a script that fails while running
pauses time until a save fixes it; a changed picture is shown as it is now without a
restart, and what is only drawn or heard is taken in place, the game going on at its step
with its world and checksum untouched (`Changed::Swapped`, `crates/frost_remote/src/parts/swap.rs`):
a material's or an effect's WGSL (compiled with no device first: one that does not is
refused at its file and line in naga's words, `E0456`, and the last good one is drawn), a
model and the files it names beside itself (not a rigged one or a ground: their bones and
shapes are the world's), a sound (not an Ogg file that becomes streamed or no longer is),
and a project file that changes only its `[render]`, `bloom`, `ao`, `background`, `replay`
or `shots`. A changed scene, font (it lays the interface out, which is in the world) or any
other change of the project file restarts the game from its files. `frost serve` and
`frost mcp` take a save in the same way before the next command (`Session::take_in`,
`Server::taking_in`), each listed in `game.info`'s `taken_in`: the game's own text at once, its
assets (what it read as bytes: pictures, sounds, fonts, models) once a watcher on a thread of
its own has seen the save settle (within about two rests and a look: below), or at once for a command that names
that asset (`assets.cooked`, `assets.from`, `assets.picture`), at any size of game
(`src/watching.rs`, `tests/watched.rs`); a refused file is tried
again once saved again, the game and the watch over its other files as they were
(`crates/frost_remote/tests/take_in.rs`, `tests/swap.rs`). A save that says only what a client
told the game already (`world.set`, `tuning.set`, `script.reload`) loads nothing; the session
works that out from its own record, never from a client's word (`src/held.rs`, `tests/held.rs`). At a terminal
it prints a two-line mark, the game's name, frame and players, `ready in N ms` with the
protocol's address, and a line per reload (`crates/frost_cli/src/face.rs`), in colour unless
`NO_COLOR` is set. Into a pipe or a file it prints plain sentences, and the lines programs
read are fixed: the first line is `listening on 127.0.0.1:PORT token TOKEN` (`serving URL`
with `--web`), the second is `process PID` (not with `--web`; `debug.state` answers the same
number as `process`, for a debugger of the machine to attach to the engine), and reloads
are `reloaded NAME at step N: ...`.
`--exit-after` closes the window by itself, for scripts and tests. Window tests
run only with `FROST_WINDOW_TESTS=1`, because a build machine has no display.
A save is reported one look after it is first seen, once the file's time and size have
stayed the same for two looks, by `frost_platform::Watcher` on a thread of its own under
`frost dev`, `--web` and `frost serve` alike: it rests 10 ms after a look, or nine times the
look's own time when that is longer, so its thread works a tenth of the time at most (a few
files: within some 25 ms; 10,000, whose look takes some 10 ms: about 200 ms). Most
programs empty a file and then write it, and a look in between would load a script of no
lines (`crates/frost_platform/src/files.rs`).
A window that is hidden, covered by another or minimised is given no frames by the
system. That changes nothing but the picture: the game steps, the protocol answers and a
reload is done when a step has run the new code (`ms_to_step` in `script.reloads`), which
is when it is printed, with a note that the window is showing no frames. Only
`ms_to_screen` waits for a picture, so a client or a test waits on `ms_to_step`.

What a game asks of the display is two numbers and a tier (`frost_core::Display`, `docs/display.md`): the most pictures a second
(`[window] fps`, 0 or left out for the display's own; `frame.fps` in Luau, `Frame.Fps` in C#) and how large a 3D scene is
drawn (`[render] scale`, 0.5 to 1; `frame.scale`, `Frame.Scale`), with `[window] vsync = false` for pictures shown as
drawn. Neither is the world's: the script hosts keep what was asked (`ScriptHost::displayed`), `Game::step` takes it
after each step (`Game::show`) to the presenter's `Pace` (`crates/frost_remote/src/pace.rs`: the next picture's moment,
kept from when the last was due, so 30 on a 60 Hz display is every second refresh) and to the painter
(`Drawing::set_scale`, `crates/frost_remote/src/parts/graph.rs`), and a snapshot keeps it only so a script reads back
what it read. A read answers what was asked, never what a screen did, which is why a script may read it in a step. A
scaled scene is the game's graph through `Graph::scaled` (`crates/frost_gfx/src/scaled.rs`): what wrote `frame` before a
last pass of layers writes `frame.scaled`, the `resample` effect brings it up, and `Gfx::set_scale` makes every
frame-sized target that much smaller; a 2D game's graph has nothing to scale, and at scale 1 the graph is the game's own,
so no picture moves. To or from 1 is another graph (its pipelines made once); any other scale compiles nothing. Under
a cap the loop comes back when the next picture is due, a step's time at most (`App::turn`, `Session::turn`, `Pace::wait`):
the platform's own sixtieth for a turn that drew nothing is too coarse for a 120 Hz display, where it put a picture refreshes late. `game.info` and `profile.summary` answer
`display`, `frost profile` and `frost doctor` name it. A phone is told the project file's rate, 60 when it asks none
(Android's `ask_frame_rate`, an iPhone export's `CADisableMinimumFrameDurationOnPhone` past 60), and the cap
paces under it. An Android player tells the system a rate a script asks too, as it changes (`App::fps`). A quality tier (`[tiers.NAME]`, `crates/frost_remote/src/project/tiers.rs`; `frame.tier`, `Frame.Tier`) is a name for keys the file has without it (`fps`, `scale`, `msaa`, `bloom`, `ao`, `shadows`, `cascades`, `lights`, the last three `[render]`'s, which `Renderer::set_lighting` takes): `Display::tier` is its place among them by name, a script's ask sets the cap and scale with it, and `Game::show` has the painter draw through the graph of `Project::tiered` (`Painter::draw_as`, its pipelines made once at the switch); `frost profile --tier` measures in one and `display.tier` names it; `fixtures/tiers` is its game. `[tiers] adapt = ["medium", "low"]` lets a live player step down through them by itself (`frost_player`'s `budget.rs`: one ladder with the pixel budget, its pixels first, then the tiers in that order, up in reverse after the same wait and probe; `frost_remote/src/adapt.rs`: `Game::adapted`, drawn over what was asked and never the world's, a snapshot's or a script's; a tier the game asks ends it for good), only in a player with the `adapt` part, which `frost export` gives a game that writes the key; recordings, held steps, driven pages and pictures never adapt (`fixtures/tiers/adapt.toml`; tests: `frost_player`'s `budget/adapt_tests.rs`, `frost_remote`'s `tests/adapt.rs`). Not built: Fusion's three calls, a rate told to an iPhone when a script asks another, a tier's cap on cooked pictures. Tests: `crates/frost_remote/tests/display.rs`, `src/play/clock.rs` (a held clock), `crates/frost_gfx/tests/draw/scaled.rs`,
`crates/frost_cli/tests/web/display.rs`. On a touch screen the pointer is the first finger down, but with fingers held on
finger slots a finger no slot takes is the pointer (`Play::point`, `play/touch.rs`), its press lifted for a step as it
passes over, so a button answers a third finger; a finger that lands on a shown `Button` no slot takes, written or made, in a game with a `pointer` (with none, a written slot keeps it). What the system says to a running game is input at a step (`crates/frost_remote/src/activity.rs`, `Said`; `[input] activity`): the window away and back, and a phone turned, whose new safe insets the player hands over as it sees them (`Session::turn_safe`, `crates/frost_player/src/insets.rs`) so the game goes on with `frame.safe()`, the interface's anchors and `events("reshaped")` right from its next step; `frost run --safe L,R,T,B@STEP` makes one. A phone's warning that memory is low is the same kind of thing: `frost_platform::App::low_memory` (Android's `LowMemory`, an iPhone's `memory_warning`) reaches `Session::low_memory`, which gives back at once the scripts' garbage (`ScriptHost::collect`), every glyph page but the first (`Faces::forget`) and the pool of poses, answers how much (`Freed`, which the player prints), and queues `events("memory")`. And a gamepad that comes or goes: a `frost_platform::Pad` says whether one is `there` (a web page says so in bit 16 of its buttons), `Play::input` says each change of a bound player's seat once (`Session::pad_said`), and scripts read `events("pad_came")` and `events("pad_gone")` with the player's number.

`frost export desktop GAME.toml --out DIR` writes a game for the system it runs on: the
player, named after the game's folder, and the game's files in `game/` beside it, sealed in
one file, `game/game.pack` (`crates/frost_assets/src/pack.rs`: each file's SHA-256 and one
over the list, text deflated; every export target does this, `[export] files = "loose"` or
`--files loose` writes the files as they are, the project file as `game/game.toml`, and the
pack holds those same bytes). A player started with no arguments plays that game, so
it starts from a double click. It reads a pack through `Source::Pack`
(`Session::from_pack_keeping`), the one loader every game has, after checking it whole: one
changed by a byte is `E0803`. `frost pack list FILE` names what a pack holds and its sizes (a page's too, gzipped or in pieces: `Pack::open`),
never its contents; nothing extracts one. `frost dev`, `frost run`, `frost serve`, `frost
test` and the editor read the game's own files, never a pack; `frost test --exported` plays
the pack. `crates/frost_cli/tests/shipped/sealed.rs` holds every template's packed player to
`frost run`'s checksum, loose to the pack's bytes, and a changed byte refused. No installer, no signing. Played live, every exported player
first shows "Made with Coldwave" for 2.2 seconds (`[window] splash`, `frost_render/src/splash.rs`
and `splash/horizon.rs` draw it: a hairline opens, the ring is drawn round it in one stroke, the name comes in, a cold light rises behind the line; at most 87 quads and about 4 screens of fill a frame. `frost_remote/src/splash.rs` times it; `tools/splash/` makes its clip, with a sound the player does not play), the game loaded but not stepped under it,
so its step 0 and checksums are those of a game with none; `docs/export.md`, Made with Coldwave. Every exported player, native
or web, is built with the `ship` profile in `Cargo.toml` (size first, fat LTO,
stripped; `ship-abort`, the same with panics aborting, for a player with no Luau), with this machine's folders written short in the file names its panics and C's asserts keep (`home`, `cargo/registry/…`, `rust/library/…`: `export/build.rs`'s `remapped`, for Rust and for the C the build scripts compile; the checkout's own crates are named from it, `crates/…`), so no export carries the name of whoever built it (`tests/nameless/mod.rs` holds the shipped and web tests' exports to it, `scripts/nameless.py` the release's and the site's), each kind in its own folders under `target/players/`, and a built player is
kept under a key of everything it was built from (`crates/frost_cli/src/export/key.rs`:
the `cargo` command, the compilers, and every file of the crates in that player's graph),
so exporting again with those unchanged builds and links nothing, whatever was exported
between. What the empty game weighs on each target is `frost budgets`' to measure, against
`budgets.toml`; `docs/site/facts.json` keeps the latest numbers.

`frost export ios GAME.toml --out DIR [--device]` writes `NAME.app` for the iPhone simulator
(`--device`: an iPhone, unsigned; with `--play`, or `frost play NAME.app`, signed with the person's development identity and profile and played there, `export/iphone.rs`) and `frost export android` an apk for arm64 Android 8.0
and later, androidx's GameActivity (its Java fetched once with `--fetch`, pinned by `export/game_activity.lock`, `E0556`), signed with a debug key the export makes in
`target/players/`. The apk targets Android 16 (API 36) and its libraries are linked for
16 KB memory pages, which the export reads back and refuses otherwise (`export/pages.rs`,
E0553); Android's Back is the key named `Back`, the game's when its project binds it and
the system's when not, and the manifest's `enableOnBackInvokedCallback` follows that
(`docs/export.md`, What Google Play asks, and Back). Both build the player from the checkout with the `ship` profile, or take a download's
(`players/ios-sim`, `ios`, `android` and their `3d` twins, built by `scripts/release_phones.py`), and
print the app's id; `docs/export.md` is the whole of it, with the commands a person runs
for a real phone and a store. `frost devices` (`devices.rs`) lists phones, emulators and
simulators and pairs a phone over Wi-Fi; `--play` (`export/play.rs`, and `frost play
GAME.apk`) prefers a phone, `--device` picks one, and at a terminal it follows the game's log. A game in C# has its scripts compiled by Native AOT into a shared library
the export puts into the app; the player is the one every game has (`docs/csharp.md`, On a phone). `FROST_IOS_TESTS=1` and `FROST_ANDROID_TESTS=1 cargo test -p
frost_cli --test mobile` hold `fixtures/2d`, `fixtures/wheels` and `fixtures/blocks` (its pictures
in blocks, made into the device's own, judged on the screen within a few levels) to `frost run`'s
checksum in a simulator the test makes and in a running emulator, and the Android one taps
`fixtures/fingers`' slots, holds the run's checksum and the player's own picture
(`--picture-at`) of `fixtures/2d` and Embers, ends a game and starts it again, changes a
setting under it, sends Embers away and back thirteen times, and (a second test,
`tests/mobile/destroyed.rs`) destroys the activity under `fixtures/saves` and Embers, by
the developer option that keeps none and by a setting the manifest does not name, and
requires the save whole and the game started again (`docs/export.md`, Tests). A phone's adapter may offer less than wgpu's default limits
(the simulator's Metal: 15 values between shader stages): `frost_gfx` asks for no more than
the adapter has.

The web target is `wasm32-unknown-emscripten`, and nothing else: it is the one web target
that builds Luau. `frost export web GAME.toml --out DIR` writes the folder a static host
serves: `index.html`, the game's files under `game/`, and two builds of the player, `gpu/`
(WebGPU, 0.47 MB with gzip for the 2D fixture) and `gl/` (WebGL2, 1.20 MB). The page asks
the browser for a WebGPU device and loads the build that fits. The command prints what
each kind of browser downloads, raw and with gzip. It builds the players from the engine's
source, so it needs a checkout, the Emscripten SDK on `PATH` (7.0.1 is the version the engine is tested with;
`E0509` without it) and `rustup target add wasm32-unknown-emscripten`. `frost dev GAME.toml
--web` serves that page on 127.0.0.1 and sends each saved script to the open tabs over a
WebSocket at `/dev`, as the protocol's `script.reload` message; a script that does not
compile is stopped at the server, and a saved scene or project file makes the tabs load
the game again (a changed picture too). `frost play DIR` serves a folder the export wrote as
it is, with the same server and no reload, so the export itself is what plays. The canvas keeps the shape of the project's frame
(`[window] size`), as large as fits the window, with the page's colour around it. The page starts on what the first scene draws and plays (`Session::first_need`: at step 0, and in the recorded run until the first scene ends): the project's lone pictures (PNG, JPEG or KTX2, a picture the export cooked into blocks too; no 2D normal map) and its sounds that it does not need and that are over `SMALL` (32,000 bytes deflated, a round trip's worth on Lighthouse's mobile profile) are sealed apart from the others in packs of 5 MB (`later.1.pack` on; every pack for a page is gzipped whole and cut at 24 MB, `write_for_a_page` in `export/files.rs`; `pour`, `unpacked` and `unseal` in `web/index.html` read them as they come), each named with its SHA-256 and its head (a picture's size; a sound's rate, channels, length and kind) in `game/later.toml` (`frost_remote`'s `later.rs`, `Session::later_files`; `frost_cli`'s `copy_web`), and fetched by the page while the game plays (`frost.later`, `frost.fetched`), once the player's last byte is here (`parts` in `web/index.html`; the first files, the player and its script are asked for at once; `frost_cli`'s `tests/page/loading.mjs`), and handed over as a saved file is (`frost.file`). A host's game (a `Source::Reader`, or a `Source::Pack` with the page as its `host`, which takes a file beside it only by that SHA-256) keeps one not here by its head: a clear picture of its size (`Painter::on_its_way`), a sound with no samples (`frost_audio::Clip::on_its_way`), each said once when first named; it arrives as `Changed::Redrawn` or `Changed::Swapped`, never in the world (`docs/design/web-loading.md`; `tests/later.rs`). A picture inside a model over `SMALL` is taken out of it into a file of its own (`cat.glb.0.vtex`), its level of 64 pixels left in its place (`pictures_out`), and a level of detail waits whole but for its clips, which nothing plays (`clips_out`, `Head::Level`, `Painter::level_here`): `Due::Small` in `parts/arriving.rs` draws the small one, the ledger's `here` bounds it, `Painter::picture_here` takes the file in and `sharpen` shows it a level finer every six turns (`frost_gfx`'s `Gfx::from_level`); its JPEG is read by the browser and put on the card with its levels made there where the player is WebGPU's (`pictured` in `web/index.html`, `Gfx::read_by_page`, `browser_page.h`); shapes always come first, since physics reads every listed model (`export/tests.rs` holds the world the same at any arrival). Atlases and streamed music are phase 2. While the player downloads, the page shows a
loader: the game's first picture (`still.jpg`, drawn by the export: `still.rs`, and `jpeg.rs`, a baseline
JPEG writer in the tools alone), its title and a one-pixel line of the bytes that have arrived; with no still, the
engine's mark, the line and the size of the download. The project's `[web]`
table restyles it (`title`, `background`, `accent`), removes it (`loader = "none"`,
after which nothing of the engine's is shown) or puts the game's own piece of HTML there
(`loader = "web/loading.html"`, `frost_remote`'s `loading.rs`, `E0615`). `web/index.html` sets each WebGL2 picture of 32-bit floats to `NEAREST` as it is made, which wgpu 30 does not (black on a phone: AGENTS.md, Pitfalls). `progress` in `web/index.html` says how far the page is to
the engine's loader and a game's own alike (`--loaded`, `data-stage`, `data-size`, the event `loading`). A game that cannot start (a file that did not arrive, no WebGPU or
WebGL2, the program ended by an error: `seam_stopped`) says so over the page, with a button to try again. What the page does around its game (the pointer's lock on the press that asks, the page's pause that stops the step clock and its panel, Esc, focus, keys that never scroll the page, the corner's controls, fullscreen, sound, pads, touch) is `crates/frost_platform/src/web/controls.js`, from `[web] pause` and `[web] controls`; the table is `docs/web-page.md`'s "Around the game", `fixtures/look` its game and `crates/frost_cli/tests/web/around.rs` its rows in Chrome. A site's own script reads and drives the game through the page's `frost` object
(`frost.checksum()`, `frost.drive(on)`, `frost.advance(n)`, `frost.replay(n)`, `frost.reset()`, `frost.seek(step)`, after `frost.ready`; `docs/web-page.md`), each a C export of the player that reaches the
program as `frost_platform::Ask` (`App::asked`) between two frames; what the engine calls in the page are imported functions (`crates/frost_platform/src/web/seam.js`), never a script evaluated from text,
so no page needs `'unsafe-eval'` (`crates/frost_cli/tests/web/driven.rs` holds both, under such a policy). The player's exports are `player_…`, with the names from before (`frost_…`, `crates/frost_platform/src/web/old.rs`) beside them;
`frost export web --player-name NAME` builds the player with the `neutral` feature (no old export, lines that start `player: `, source paths written `engine/…`) and names its files and the page's object, so that nothing a browser is sent holds the engine's names (the same test says what remains). Page options, for tests: `?backend=gl|gpu`, `?size=WxH`, `?hold=N`,
`?report=/path` (all described at the top of the page's script), and for a game with
sounds `?gesture=1` (the page makes the first key press itself and waits for the sounds
to be decoded; see `crates/frost_platform/src/web/audio.js`, which a page for a game with
no sounds does not carry) and `?tape=STEPS` (the page posts what its audio makes of the
requests so far, each at the step given for it).

`frost run --headless --steps N [--shot [STEP=]FILE.png]... [--frames DIR [--from N] [--to M]
[--every K]] [--overlay physics] [--input FILE.toml] [--reload STEP=FILE.luau] [--sounds] [--wav FILE.wav] [--state] [--record FILE.jsonl] GAME.toml` loads a game, runs N fixed steps at 60 Hz with no window on the project's
recorded input (every player's), prints the step count and two numbers named apart (`world checksum`, the world after the last step, which is what the protocol's `checksum` field is; `run checksum`, every world from the start to there, which is what a project's `replay` holds), and can
write the last frame, the frame after any step (`--shot 600=boss.png`, as often as wanted; step 0
is the game before its first step) or a range of frames (`--frames out --from 300 --to 900
--every 2`, for a video) as PNG files. `--input run.toml` plays another recording in place of
the project's: a file holding the `recording = [...]` text that `input.history` returns, and
nothing else, or with the `replay` and `checkpoints` that recording comes to beside it, which
`frost test GAME.toml --recordings DIR` holds the game to. A project can keep its recording in such a file too (`recording = "run.toml"`
under `[input]`): it is read when the game is first stepped on its recording and by `frost
check`; a window, a web page and an exported player play live input and never read it, and
`frost export` does not copy it. The checksum covers entities,
components, each script's `state`, the random source and a scene a script asked for that
the next step starts. **Adding a field to a component the engine declares** (a new
`Sprite` or `Collider` field) moves every recorded game's checksum unless it is marked:
declare it with `.added("name")` on its `Schema` (`crates/frost_core/src/schema.rs`), and the
checksum leaves it out while every row holds its default (the old checksum, byte for byte;
set and put back is as never set) and hashes it after a tag of its own name once any row
holds something else, so recorded runs made on an older engine stay valid. Only a field
whose default does exactly what the engine did before it existed may be marked: a field
whose default changes behaviour moves the game, and its checksum must move too. Tests:
`crates/frost_core/tests/world.rs`. Warnings, such as a script with
no `step` function (`W0308`), are printed on standard error and do not fail the run; so is
a script's `print`. Pictures need a graphics adapter (error `E0201` without one);
the checksum does not. The lines printed are `steps: N`, `world checksum: X` and `run
checksum: Y`, in that order, each a name, a colon and a value: read a line by its name, not
by its place, since options add lines after them. `--state` adds a last line, `state: {"main.luau":{...}}`: what each script keeps in
`state`, as JSON, the same as the protocol's `script.state` (a game that keeps its score
or mode there is checked with one command). `--reload` swaps in new code for the script with that file name just
before the given step, keeping the world and the script's state. `--record` writes the session
record (`crates/frost_remote/src/record.rs`): JSON lines in the run format of a game
bench of ours, with each step's changed input, sent events, sound requests and reloads, and a `sync`
with the checksum every 60 steps, all on the game's clock, so the same run writes the same bytes.
It is written out only: recorded input stays in the project file's `recording`.
`--wav` writes what the run would sound like: the mixer that feeds a sound device
(`crates/frost_audio/src/mixer.rs`), run with no device (`tape.rs`), into a WAV file of
16-bit stereo at 48,000 moments a second. A step is 800 moments, and what step N asks
for is heard from the first of its own: moment 800 × (N - 1). The same run writes the
same bytes, so the file is a golden for sound (a test pins `fixtures/music`'s) and the
one way to listen to a recording. It also prints `peak: `, the largest sample as the
mixer summed it, where 1 is all a machine can play. Unless the game asks for one the mixer
has no limiter: over 1 it cuts the sample off, which crackles. With `[sound] limit = 0.8`
(`mixer/limit.rs`) the sum is held under that by a limiter that looks 5 ms ahead, so
it is heard 5 ms late and `peak` is what the limiter left; `fixtures/limiter` is its game
(`crates/frost_remote/tests/limit.rs`). No game of the engine's own may go over: the test of `frost test` on `fixtures/` fails on a `W0438`, every template's recorded game must peak under 0.95 (`tests/new.rs`), and `frost bench --sound` prints the peak. So `frost test` listens to each game's replay the
same way and warns (`W0438`, it does not fail) of one that goes over, with how many
moments, the first step and the peak; `frost run --wav` warns the same. A real device differs in two ways: it runs at its
own rate, and it takes requests when it next asks for samples, a few milliseconds
after the step.

`frost sim GAME.toml --worlds N [--steps S] [--seed-from K] [--threads T] [--checksum step|every N|end|off] [--profile] [--json] [--speed]`
plays N worlds of one game at once in one program, each a whole game of its own (world, Luau machine, physics) from
seed K + i (the project's seed when K is left out, so world 0 is the game `frost run` plays and world i the game
`game.reset {seed}` makes), all on the project's recording, with no window, sound or picture
(`crates/frost_remote/src/sim.rs`, whose top says the whole of it; `crates/frost_cli/src/sim.rs`; the protocol's
`sim.start`, `sim.step`, `sim.read` and `sim.drop`). A Luau machine may not leave the thread that made it, so the worlds
are not handed to the worker pool: a batch has lanes, threads of its own, each loading a run of neighbouring worlds and
stepping only them, nothing shared that a world writes and nothing locked in the step; `frost sim` puts every world's
physics on one thread (`set_workers(1)`) and a lane measures nothing for the profiler unless `--profile`
(`frost_profile::silence`). What a world sums is `--checksum`: `end` (the default: its world as the steps end), `step`
(the run checksum `frost run` prints; a third of a small game's step), `every N`, or `off`. A game in C# is refused
(`E0485`), a batch out of range or more worlds of a game with 2D physics than Box2D has room for (16,384 in `frost`,
whose `workers` feature sets `B2_MAX_WORLDS`; 128 in a player) is `E0484`, and `sim.*` with no batch is `E0487`.
`crates/frost_cli/tests/sim.rs` holds each world to its seed played alone at 1, 2, 4 and 8 threads; after a change to the
batch, a session's load or what a world holds, run `cargo test --release -p frost_cli --test sim -- --ignored` (1,024
worlds; minutes). The numbers are `docs/simulate.md`.

`frost serve GAME.toml` makes the running game a server: JSON-RPC 2.0, one object per line,
on standard input and output, or with `--port N` on a TCP socket bound to 127.0.0.1 (port
0 picks a free one and prints it; one client at a time). `frost mcp GAME.toml` serves the
same commands to an AI agent as MCP tools over standard input and output (MCP revision
2026-07-28, and the `initialize` handshake of older clients). `frost mcp --join
127.0.0.1:PORT --token-file PATH [--who NAME]` loads no game: it serves the same tools,
with the same answers and refusals, for a session that runs already (an editor's
`frost serve --port 0 --stdio`, or `frost dev`), so the agent and the person act on one game.
The token is read from a file so that it is never on a command line. `frost serve GAME.toml --join-file PATH` (the port and standard streams both, port 0 unless `--port` says) writes PATH whole and for its user alone (mode 0600) before it says it listens: `{address, token, game, engine, pid}`, and removes it when the session ends; `frost mcp --join-file PATH [--who NAME] [--tag TAG] [--mode plan|ask|trial|free]` reads it, waiting up to ten seconds for it to be written, so an agent's arguments are the same at every start of the game and an editor's approval of them holds. A file whose session is gone is refused in a sentence (`E0521`). Every connection
may say who it is (`session.hello`; for MCP the client's `initialize`, or `--who`), and
each write then names that hand: blame answers `{kind: "client", trust, hand, who,
agent}`, and `session.hands` lists who is connected, what each last changed (with the
first changed line of a script's new code), what each last ran to the end of the
recording and whether that run is the one the project records (`last_run`), the
editor's own `tag` and `mode` for each, and who last moved the game's step (`clock`). A hand in mode
`plan` (`session.hello {mode}`, `frost mcp --mode plan`) reads and does not change the game: each of its commands
that is not read-only is refused (`E0447`) before anything is done, naming what was tried in the sentence and in `data` (`{command, tried: {step, entity, path, ...}}`, the parameters it was given), and it stays planning under any name its
connection says next and under its name on a new connection, until the editor (the session's standard streams)
changes it with `session.mode {hand, mode}` (`E0448` from anyone else); `session.writes` names each change's mode.
A port has two tokens: `frost serve --join-file PATH --read-join-file PLANS` writes PLANS with the read-only one (as its
`token`, with `read_only: true`; PATH has both, the second as `read_token`). A connection that sends it is planning
under any name and mode it says, refused `E0447` on every change, until the editor's `session.mode` lets the hand it
says it is; it never changes the mode of a hand it names. The editor gives an agent that plans PLANS, so an agent
that opens its own connection is held as well (`Listener::read_token`, `crates/frost_remote/src/server.rs`).
A name is only said, so the right to change the game is held per hand by a token of its own: the editor's
`session.token {tag, mode?}` (its standard streams only, `E0448` from anyone else) makes the tag's hand and writes
`PATH.handN` beside the session's join file (0600, removed with the session; `{address, token, game, engine, pid,
read_only: false, tag, hand}`), which `frost mcp --join-file` takes as it takes the session's. A connection that sends
that token is that hand before it says anything and under any name, tag or mode it says, and no name joins such a
hand; `session.mode {hand, mode: "plan"}` then holds every connection that came by it, open or made later, to reads
(`E0447`, the same sentence and `data.tried`), and another mode lets them write. It is the session's state, not the
game's: a restore, a reload and a reset leave it. A hand's token sent to a session that never gave it is `E0458` at
the port. The session's own token stays with the editor (`Came`, `Hands::enter`, `crates/frost_remote/src/hands.rs`;
`tests/tokens.rs`). `graph.uses {kind, name, part?}` finds every place the game's text names a part, field, thing, event, input action, tuning key or clip (`kind: "clip"`: who plays it, where the name is written out), and `script.complete {file, source?, line, column}` offers the names of this game that fit at a place in a script; both read the text with `frost_script::syntax`, a lexer of Luau and a scanner of the calls to the engine's functions held to Luau's own compiler on every script the engine has (`tests/syntax.rs`), say `read: "text"` (a call through another name, `local f = get`, is not seen) and count columns in UTF-16 code units. `session.writes {hand?, since?}` lists every change of the hands since the ask before, oldest first (the latest 4,096 are kept). Two agents joined at once are two hands of one game:
requests are carried out one at a time in the order they arrive, so the later of two
`game.seek`s wins, whoever sent it, and `clock` says whose it was. When the session
ends, a joined server says so on standard error (`E0522`) and exits. A served game moves only
when `game.step` is called, with the input `input.set` holds. A step that fails (a script's error) is
counted and leaves the world as it got that far: `game.info` says `failed_step` and `whole: false` until the game
moves or is put back (`game.seek {step: failed_step - 1}` is the last good world; a snapshot keeps the failure). Its error's `data` says the `column` too and, for a nil indexed or called or given to an operator (arithmetic, a comparison, `..`, `#`: `how` and `op` say which, and Luau's message which side), `nil`: the name as written and, for a field of `state`, since which step and the line that last wrote it, `last_written: {file, line, step}` (`frost_script::fault` and `fault/operand.rs` read the line, `crates/frost_remote/src/nil.rs` plays the game's input again, and runs the step it went in a line at a time with the script debugger); `debug.state` says `column` and `nil` of a stop, `debug.stack` each frame's `column` (which `frost dap` sends). Where a clock runs the game
(`frost dev`, a browser tab) `game.time` sets its rate: `{"rate":0}` pauses, `0.25` is slow
motion, `1` plays, and `game.step` steps a paused game. `frost dev --web` takes those two
requests as lines on its standard input and passes them to its tabs. Sound is never
slowed or paused: what is playing plays on, and a paused game asks for nothing new. `game.seek {"step":N}` puts the game at step N of the project's recording, which is how
an editor scrubs a recorded game and shows a change before and after on the same input: forwards it runs on
from where it stands, backwards (or after anything but the recording moved the game) it loads the files again
and replays from step 0. Measured on Cinder, M-series Mac, release build: about 8,000 steps a second, so step
3,000 from cold is about 0.4 s and one more second of game time 7 ms; the debug build (our crates at opt-level 1) does about 7,500 steps a
second. A seek that goes back does not pay that again: while a seek plays the recording the session keeps the game
every 300 steps (a snapshot each, about 40 KB for Ballast and 140 KB for Plumb; 64 MiB at most, then every 600), and
a later seek back puts the nearest one before the step back and plays on (`crates/frost_remote/src/keyframes.rs`). A
drag of the scrub bar over Plumb's act 3 (23,872 steps), 30 seeks from its end to step 0: 36.4 s before, under 1 s
now, a seek 20 ms where it was 1.2 s; Ballast's 2,009 steps: 1,030 ms to 130. It loads the files as before whenever that could make another game: a file of the game changed (a
text by its contents, a picture by size and time), or a `script.reload`, `tuning.set` or `blame.on` came since the
load, or a debugger is attached. The first keyframe used after a load is proven on the spot (put back, played to the
next known moment, checksums compared); a game that keeps state in a `local` fails that, gets warning `W0445` once,
and has its seeks loaded from step 0 for the rest of the session, which is right. Put back, a seek keeps the
session's snapshots, `events.since` starts at the keyframe (`from` says so) and `log.since` has the lines up to it.
`game.seek` answers `keyframes`: `{every, kept, bytes, most_bytes}`, what is kept now and what it holds.
`world.series {entity, component, field, from?, to?, buckets?}` reads a field's value at every step of a stretch of
the recording, or the least, most and last of N stretches, by playing it again aside from a proven keyframe (or from
step 0 in a game loaded for it) and changing nothing of the game: a timeline's lane of a value over time. With
`run: "tests/jump.toml"` (another project file of the game with a `replay`) it and `events.since` read that run instead,
played aside from step 0 on its own recording, and `against: "accepted"` reads it (or the game) as accepted; both
answers echo `run` (`crates/frost_remote/src/accepted.rs`, `witness`). The gate
holds a seek back through each keyframe of every fixture's first 700 steps to the game a load makes; the same over
the whole recording of every fixture and stress game is a test the gate leaves out for its time: after a change to
seeking, snapshots or what a snapshot holds, run `cargo test --release -p frost_remote --test keyframes -- --ignored`
(about 20 s).
`game.restore` answers `edits_after` (the steps of a client's changes made after the snapshot, which stepping on does
not make again; `input.history` lists the game's own as `edits`) and `code_changed` (scripts reloaded since, which run
as they are now): an editor that scrubs says which of the person's changes the run on screen does not hold, and takes a
snapshot after each change it makes. `changes` says each command that made them (step, what, hand, who, name; no line:
none writes a file), and `game.restore {"id":N,"again":true}` brings them into the moment put back as one undo step:
each command is made again there, as its hand, an entity it made named by its new id after; one refused refuses them
all and leaves the game as it was (`crates/frost_remote/src/edits.rs`).
`game.snapshot` keeps the game as it stands in the server's memory, `game.restore {"id":N}` puts it back and
`game.forget` lets go of it, for a tool that tries many inputs from one moment (`crates/frost_remote/src/snapshot.rs`):
the world, Box2D's own memory (its image of itself, which `frost_physics` asks it for), the clock and the input are put
back, so the game goes on bit for bit as it did, in that game or in another loaded from the same files (the physics
makes the body handles it keeps beside Box2D's image the new world's and checks each before Box2D is asked anything of
it; `cargo test --release -p frost_remote --lib -- --ignored` holds every fixture and stress game to it, about 15 s).
A script's own variables are not: a `local` outside its functions
keeps, after a restore, the value it had in the future the game came back from (nothing is run again and nothing is set
back to its value at load), and the game then goes on wrong with no error. `frost test --restore GAME.toml` finds it: at
each checkpoint of the recording it takes a snapshot, plays to the next, puts it back and plays again, and a step whose
world checksum differs fails the game with the step and the cure (move it into `state`, or empty a cache in `on_restore()`, which the host calls before a script next runs after a put back). Every fixture passes it.
Plain `frost test` does this for one stretch, from the checkpoint nearest the middle of the run to the next, so a game
that cannot be put back fails its test; a variable that first changes after that stretch is found by `--restore` only.
The same input played twice does not see a cache keyed by what a wrong guess made (`cache[id]` in a `local`), since the
right value is in it already: so `--restore` then loads the game again and plays each stretch first on other input
(`Session::step_astray`: every action of every player pressed or moved in turn, by the step's number) and then, put
back, on the recording; plain `frost test` does so for its one stretch when the project has a `[net]` table. A failure
of either names the first value that differs from the game played from its start (`crates/frost_cli/src/restore.rs`).
Found by it and open: `fixtures/csharp/fusion`'s `control.luau` line 4 despawns `one` when it may be gone, so other
input stops it at step 18 (`E0302`); the fixture has no `[net]`, and its recording never comes there.
A game with `seek`s only is not at risk: `game.seek` loads the game again unless only its recording moved it so far,
in which case it plays on from where it is; it forgets every snapshot only when it loads.
`game.try {"from":N,"inputs":[{"steps":30,"move":1}],"until":GOAL,"read":[{"command":"world.get","params":{"entity":"hero"}}],"keep":true}`
is one branch of a search in one call; `game.step {"steps":600,"until":GOAL}` stops at the same kind of goal, which is
`{"scene":NAME}`, `{"event":NAME}`, `{"field":"Component.field","op":">","value":1,"entity":NAME}` or
`{"state":"key","op":">=","value":2}` (`crates/frost_remote/src/goal.rs`). `events.since {"step":N}` returns the events of
every step after N, where `events.read` has only the last step's; each has a number `n`, and `{"after":MADE}` with the
`made` of the last answer returns each event once, the cursor `log.since` has for lines.
A client may write several requests before it reads a reply, while those not yet answered stay under 4 KB in all;
past that it must read as it writes, or both ends stop with full pipes (the rule and its measurements are in the
protocol reference, `crates/frost_remote/src/lib.rs`).
The engine's **revision** is how many entries CHANGES.md has (an entry is only added, at the top, when a game may
behave differently). `frost test --write` writes the version and the revision into the project file as
`replay = { steps = 600, checksum = "...", engine = "0.0.1 r27" }`: a checksum that no longer holds then says whether
the engine changed under the game, and `frost changes 27` prints the entries added since. Two branches that each add an entry
both call themselves the next revision until they are merged: whoever merges keeps the entries in the order they
landed, newest first, and `frost test --write` restamps a replay that still holds. `frost --version` prints
`frost 0.0.1 r27 (commit 0123456789ab, source N)`: the commit too, with `+` after it when the build was of changes not committed. In a checkout that is the commit the engine's source was last changed on top of: `cargo` builds `frost` again when a file the engine is built from changes (`crates/frost_cli/build.rs` watches exactly the files the source number folds, so no test), not when a commit is made of the files as they are, which cost every push a build of `frost` and its fifty test programs; the source number tells two builds apart, and a build to be given away (`FROST_RELEASE`) names the very commit it is of.
`[tuning]` in the project file holds the numbers a game is tuned by (`jump = { value = 280, min = 100, max = 500 }`);
a script reads `tuning.jump`, and `tuning.set {"name":"jump","value":300}` or `frost run --set tuning.jump=300` sets one
without touching a file. An entry is a number, or a table with `value` and any of `min`, `max` (a set outside them
is `E0435`) and `step` (how far apart the values worth trying are); `game.info` lists them. It stays set through a reset
and a seek, which load the game with it in place, so one recording plays once per value and a script that reads a value
as it loads (`local JUMP = tuning.jump`) reads the one set; set while the game runs, such a `local` keeps its old copy.
A name the project does not have is an error in a script, not `nil`, and a script cannot write one. The values are not
in the checksum; `input.history` answers every one set, with its step (`crates/frost_remote/src/tuning.rs`).
`frame.capture` takes an optional `width` and `height` and returns the frame shrunk to fit inside them, in its
own shape and never larger; with `fill: true` they are the picture's size exactly and the game's camera fills it with
no bars (the frame in the middle as large as fits, its interface laid out in it, the world drawn on beside it, in 3D
the meshes held to the camera's field of view within the frame; `Renderer::fill_target`; a game with a `[net]` table that
fills is shown so in every window, its frame `[window] size` on all: `Session::takes_shape`), the answer's `game_rect`
saying where the frame stands, as `frame.view {fill}` does drawing nothing (960 by 540: 5.8 ms; fitted to 480 by 270: 4.2 ms, release build). With `fast: true` it
trades size for time: the same pixels in a PNG a tenth to a fifth larger, written 25 to 35 times faster (a 2D game at
1434 by 660: 98 ms to 2.7; the Paeth filter, `crates/frost_remote/src/picture.rs`). With `times: true` the answer adds `took: {draw, read, encode, text}` in ms, the capture's own clocks. For live pictures only; a picture kept is never fast. With
`view: {left, bottom, right, top}` it draws that rectangle of a 2D world instead of the camera's, at the frame's pixels to
a unit (the longer side at most 4096), for an editor that sees more than the camera: the batch is made as ever, in the
frame's units, and only the rectangle drawn (and the tiles made for it) follow the view, so a `Screen` thing stays on
the camera's rectangle at its scale (`Renderer::render_seeing`, `crates/frost_render/src/seeing.rs`); the answer's `view_size` is the size it was drawn at. `frame.at`, `frame.in` and
`blame.pixel` take the same `view` and count that picture's pixels; the game and its checksum are untouched; a 3D game
is not drawn from a view (`E0449`) but from an `eye`: `frame.capture`, `frame.at`, `frame.in` and `frame.view` take `eye: {at, turn, fov?, near?, far?, ortho?}` and draw, pick and measure a 3D game from there in place of its camera, for that answer only (`through_eye` in `crates/frost_remote/src/commands/frame.rs` sets `Renderer::look_from` and takes it back; the layers are left out; nothing of the game changes; an eye in a 2D game is `E0449`). With an eye, the command's `width` and `height` are the picture's size, exactly (`Painter::look_from` makes the frame that size for the answer, and `Session::draw` draws into a target of it), fov is held from bottom to top, `ortho` is a lens with no perspective (`flat_lens` in `crates/frost_render/src/meshes.rs`; `Seen::flat` in `commands/solid.rs` picks and measures through it), the capture's `view` is null, and an eye with a graph `target` is refused in words. `frame.at` in a 3D game answers `drawn`, what is drawn at the pixel: of every thing with a `Mesh`, the triangle the ray through the pixel's middle meets first, as drawn (its matrix and its pose's shapes, `Solid::model`), whatever colliders the game has (`solid::drawn` in `commands/solid.rs`, `Painter::met_drawn`), with part, mesh, primitive, triangle and material; its `hits` are still every collider and model box the ray meets, which can be in front of what is drawn. `drawn` also says how the pixel is lit: `light`, each light's share of its brightness with the frame's words for why, and `color`, from `frost_gfx::lit` (`crates/frost_gfx/src/lit.rs`), `mesh.wgsl`'s `lit()` line for line in `f32` with its haze (`lit::haze`, `hazed_pixel`: the Sky's haze an entry of `light` whose share is how far into the horizon; and the Sky's ground fog, `Sky = { fog, fog_height }`, `lit::ground_fog`, `fog.wgsl`'s `ground_fog`: a fog thinning by e each `fog_height` up, its integral along the ray in closed form, met past `haze`, riding in the sky vectors' spare `w`s; an entry `ground_fog` of `light`, or under a physical sky a part of `aerial`, which says so), the sun's shadow map read where the pass reads it (`Gfx::shadow_map`: a depth map is copied out whole, 16 MB, so `Session::shadow_texels` keeps the copy while the step, the world's checksum, the edits, the map's matrix and a pose asked are the same: a held frame is copied once however many pixels are asked, `tests/shadow_held.rs`; 0.45 ms median a `frame.at` in stress/office, 8.3 ms the first) and the surface from the part's corners, the tint and the look (pictures and a material's functions are not read: `unread` names them); `crates/frost_remote/tests/light.rs` holds the twin's pixel to the device's within one level on a grid lit by every kind of light, so a change to the WGSL the twin does not follow fails there (and on a hazed grid); what the twin does not follow yet it names in `unread`, never a colour it did not work out. `blame.pixel` names that thing among its hits, with who made it and who placed it (`tests/pixel3d.rs`, which holds it against the device's picture; 0.34 ms in stress/office). A `frame.at` hit of kind `Mesh` says the `part` of the model the ray meets (`Painter::part_met` in `crates/frost_remote/src/parts/meshes.rs`: the nearest triangle, with the mesh, primitive and material names `keep_model` kept from the file). `render.passes` gives each pass's `draw_calls` in the last picture drawn (`Runner::drawn` in `crates/frost_gfx/src/run.rs`) and `cpu_ms`, the milliseconds the engine took on the CPU to record it and hand it to the device (`Runner::took`: a measurement, in no checksum or picture; the GPU's own time is not said). A 3D game's `frame.capture` and `frame.view` answer `view_projection`, the 16 numbers (column-major, world to clip) its meshes were drawn with (`Renderer::view_projection`, kept by each draw in `crates/frost_render/src/meshes.rs`); a 2D game's do not. A 3D game's `Sky = { time, turn }` gives the meshes' sun and the sky's light from its time of day (`crates/frost_render/src/sky.rs`, on the CPU in `f64` through `quat`) and is drawn by a pass `draw = "sky"` (`Work::Sky`, `crates/frost_gfx/src/sky.wgsl`, one triangle bound to the meshes' view block, which gained the sky's vectors at its end), first in the implicit graph of a game whose scene names a Sky; `fixtures/sky` is its day. For an editor of posed things, `frame.capture`, `frame.at` and `frame.in` take `pose: {entity, clip, time?}`, a thing drawn at that clip and time for the one answer with nothing of the world read or written for it (`Painter::ask_pose`, `with_pose` in `commands/frame.rs`); `frame.capture {overlay: "skeleton"}` draws the bones of every posed thing over the full frame before it is shrunk, as the pose drawn places them (`Painter::draw_skeletons` in `crates/frost_remote/src/parts/posing.rs`; refused in a game with no rigged model); `assets.cooked` says a model's `clips` and `bones`, and `game.info` the project's `poses`. `frame.capture {step}` draws the picture a `game.seek` to that step would show, without seeking: the run a seek winds through (the game loaded from its files, stepped on its recording, at rest past its end; not input held live), played aside from the keyframe at or before it (`Session::aside_from_keyframe`, this game put back after) or on a game loaded aside from the same files and drawn on this session's device (`Session::at_recorded_step` in `session/screen.rs`); refused past the furthest of the steps played, the recording and the replay. `frame.capture {from, inputs?, steps?}` draws what `game.try` of those inputs from snapshot `from` then a capture would, byte for byte, without moving the game (`search::capture_from`, `Session::aside_from_snapshot` in `snapshot.rs`: stepped by `Game::step` alone, so no save is written to the place and no sound is heard); refused when the game had a client's change at a step inside the stretch, naming it, or a script swapped since the snapshot. Both are tested in `crates/frost_remote/tests/recorded.rs`; step 600 costs about 10 to 30 ms. `input.history` returns the
session's input as a project file's `recording`, which `frost run` replays to the same
checksum; `script.state` reads what scripts keep. `frost protocol` lists the
commands and `frost protocol NAME` describes one. Whoever connects may run every command,
including `script.reload`; nothing listens beyond this machine. Two commands write the
project's files: `project.add` (trusted class; `frost add scene|script NAME` on the command
line) writes a new scene or script from the engine's stub and names it in the project file,
editing that file in place (`crates/frost_remote/src/add.rs`; `E0446` when the name is taken,
not a plain path, or outside the project; `from: SCENE` (`--from`) starts a scene as a copy of one
the project file names, byte for byte, and `empty: true` (`--empty`) writes a script with nothing
in it; over the protocol it is one change of the session's journal, answered as `change`, which
one `project.undo` takes back), and `project.remove` (`frost remove`) takes that
back while the file is still the stub and nothing else names it (`E0446` otherwise). `project.refs {file}` reads
every place that names a file of the game, changing nothing: the project file's lists, the saved tests beside it, the
scenes' fields, the files of values (`data`), and a script's `library`, `data`, `scene.load`, `sound.play` and
`music.play` with a literal string and any other plain string that is the file's path (`frost_script::syntax::texts`),
however the name is spelled (`./art/hero.png`; another case of its letters on a disk that takes both for one file);
one whose argument is made as the script runs is listed with `followed: false`, never guessed
(`crates/frost_remote/src/refs.rs`, `frost_script::syntax::files_named`). `project.remove {file}` removes any file of the
game: out of every list of the project file that names it and moved into `.frost/removed/N/`, as one change of the
session's journal that `project.undo` takes back (`rename::removed`), answering `{file, project, unlisted, wrote,
maybe, change, kept}`; refused (`E0446`, nothing changed) while anything `project.refs` lists still names it once the
lists do not. `unlist: true` takes it out of the project file's other keys and lists too (`taken_out` in `refs.rs`:
a key's own line, a list's item; never `scene`, and never to a project file that no longer parses), and
`maybe: true` removes it although only places with `followed: false` remain (`why: "made"` in `project.refs`),
which the answer lists. `project.rename {from, to, dry?, force?}` moves one
file (not a folder) and writes its new name over the old at each of those places, between its own quotes and in the
spelling it had, with an atlas's `sheet` and the file's source note and terms; it answers `{from, to, rewrote: [{file,
line, was, now}], left, moved, change, dry, reloaded, problem}` and is one change: `project.undo` puts every file
back byte for byte and `project.redo` makes it again, each refused (`E0470`) when a file is no longer as the change
left it. The session keeps its latest 64 changes in memory (there is no step of the game in this: `change` is the
number, since `step` is the game's everywhere else) and loads the game again from its files after each, as
`game.reset` does. Refused with nothing changed: `E0463` the name is taken, `E0464` no such file or a folder, `E0465`
a path outside the game or not plain, `E0466` another ending, `E0467` a place that names the file and cannot be
written over (a name a script makes as it runs, a string with an escape, an atlas's pattern, a model's `uri`, a line
of C#; `force: true` renames and answers them as `left`), `E0468` the project file itself or a saved test into another
folder, `E0469` a game with no files; a planning hand `E0447`, a dry run too. A game served by a bare file name (`frost serve game.toml`) has the empty path for its folder, read as the folder the program runs in (`refs::listed`). A renamed scene leaves a recorded
checksum as it was. A renamed script keeps its runs (`runs`, `rename/runs.rs`): its `state` is under its file's name,
which the checksum covers (leaving it out would move 37 of the engine's 53 recorded runs), so each run that plays it
is summed once as is and with the new name (`World::checksum_renamed`) and, when it held, rewritten in the change with
the game as accepted; renamed by hand, `frost test` says "the script was renamed from main.luau" naming both files
(`Differs::Moved`). A renamed picture keeps its runs too, summed with the texts the rename writes over read as now (`World::checksum_retexted`), unless a place was `left`; every shot stays
the same (`crates/frost_remote/src/rename.rs`, `tests/rename.rs`, `crates/frost_cli/tests/rename.rs`). Changesets a user
accepts or rejects are not built yet.

Each agent can play its own copy of the game in the same engine (`crates/frost_remote/src/copies.rs`). `copy.make {name?,
for?, mode?, at?, about?}`, from the session's owner only (its standard streams or its own token; `E0474` otherwise),
copies every file of the game into `.frost/copies/NAME/` beside the project file (a dot folder, so the game's own listing
leaves it out) and loads that folder as a game of its own on a thread of its own (`copies/live.rs`), from the person's game
as it stands (its moment put in as `game.restore` puts one back) or at step `at` of the recording; with `for: TAG` the
tag's hand gets a token and a join file as `session.token` gives one, in mode `trial` unless `mode` says. The router
(`copies::way`, called by `Server` where a request is taken in) sends every command of a connection that came by that
token to the copy, with no new parameter; the owner names one with `copy: NAME` on any command, taken off before the
command sees it; `copy.*`, `session.*` and `change.test` stay the session's. A file saved in the copy's folder is taken in
at the copy's next command (`Source::changed`): a script swapped keeping its state, a picture shown, anything else the
copy loaded again. `copy.list` answers each copy's hand, step, checksum, base, the files its folder changed from what was
copied (`{path, line, added, removed}`), its last `change.test` (`says`, `test`), the last file it took in
(`last_change`), its last run to the end of the recording (`last_run`) and `idle_s`; `change.test {copy}` plays the copy's
changes alone (written afresh to its own `.frost/changes/`) over the served game, and `with: [{copy}]` another's under
them. `copy.drop` stops it and removes its folder; its hand is refused from then on (`E0473`), never let into the
person's game. `E0473` no such copy (naming the copies there are), `E0474` a hand in a copy naming another or anyone but
the owner naming or making one, `E0475` the debugger in a copy, `E0476` a copy that cannot be made (a game handed to the
program, a name taken or its folder there from before, a copy that does not load). A copy has no save place and no
sound; when the session ends its game stops and its folder stays. Nothing a copy does moves the person's game or a byte
of its files (`crates/frost_cli/tests/copies.rs`, which also holds four fixtures' copies to the game's checksum at every
step with one physics worker and four). `copy.list` never waits for a copy's thread: a copy busy with a long command is
listed as it last stood, with `busy: true`. A file a copy took away is taken away in its test (`Folders::gone`; `hands`
lists it `gone: true`). The session's join files (its own and each hand's, tokens) are never copied into a copy.

`change.prove {says, edits?, expect?, folder?, copy?, before?, with?, against?}` (`crates/frost_remote/src/prove.rs`, MCP `change_prove`) is a change and its proof in one ask: `edits` (`{path, find, replace}`, `find` there once, or `{path, text}`) are written into `.frost/prove/edits` and played as `change.test`'s `folder`, the game's files untouched; the test's verdict is followed by both games played to the end of the change's recording beside each other (skipped for a change that passes saying nothing), which gives `differs_all` (each part they differ in that was not said, `{part, first}`, a component narrowed to its named things, at most 12), `outcome` (how the two runs end where they differ: the fields of the project's own components on things paired by name or alone in having it, the plain values at the top of each script's `state`, the scene; at most 12) and `expect` (`{field|state, op?, value}` held on the change's run where it ends); `passes` is the test's and every expect's, `line` leads with the ending, and `next` is up to three `{tool, args, why}`. A test against a commit is not played to its end (`why_no_outcome`). `crates/frost_cli/tests/prove.rs`. An MCP client is listed the core of the loop first (`frost_remote::CORE`, 11 tools, 11 KB of descriptions where every tool's were 86 KB: what `game.try` and `change.prove` each do in one call is not listed beside them; each parameter's hint cut to its first sentence, the whole being `reference_read {name: "protocol.COMMAND"}`'s); `tools.more {group}` (a command name's part before its dot, or `all`) answers the group's tools, and over MCP its connection is listed them from then on and told so (`notifications/tools/list_changed`, after the reply; `initialize` says `listChanged`), kept per connection in `Hands::opened`, and by `frost mcp --join` itself; `frost mcp --tools all` lists every tool from the start; any tool can be called listed or not (`crates/frost_remote/src/tools.rs`). Every core answer, asked as an agent first asks it, is at most 4 KB of text on Cinder (`crates/frost_cli/tests/budget.rs`; the reference is held by budgets.toml, `profile.steps` by the profiler's own summary). The answers of the loop end with the ask to make next: `change.test`, `game.check`, `game.try`, `input.history`, `copy.make`, `copy.land`, `blame.value` and `blame.input` add `next`, up to three `{tool, args, why}` (`tool` the MCP tool with `args` ready to send, or null for a step outside the protocol), worked out from the command's parameters and answer in one place (`crates/frost_remote/src/next.rs`, applied in `catalogue::call`, the field declared as `next::NEXT`); a `game.try` whose `until` was not reached adds `at_end`, where the goal's field or key stood (`Goal::now`). `game.playtest {steps?, goals?, budget?}` says whether the game can still be won (`crates/frost_remote/src/playtest.rs` and the files under it; `frost playtest`, `crates/frost_cli/src/playtest.rs`): a game loaded aside is played from its start by the pilot the project's `[playtest]` names (`project/playtest.rs`), or by its recording when it names none, until the table's `win` or `lose` holds (goals of `goal.rs`, the reader of `until` too; a step that does both is lost), nothing of its `progress` changed for `stuck` steps, its `steps` are played or one fails: `won`, `lost`, `stuck`, `out_of_steps`, `failed` (`playtest/verdict.rs`). A pilot is a Luau script in a machine of its own (`crates/frost_script/src/host/pilot.rs`), lent the world before each step: it has the calls that read, `input.hold` and `script.state`, its own `math.random`, and a refusal in the place of every other call, so nothing of it is the world's (`crates/frost_script/tests/pilot.rs` makes every call it has and holds the world's checksum), and `input.held` answers what it held itself, whatever the interface took of it. The answer is at most 4,096 bytes of text and a picture: the step, why in a sentence, where each read of `progress` stood and since when, the last five values that changed (`playtest/changed.rs`: the project's own components, the top of each script's `state`, the scene; what changes step after step is a motion and left out), the pilot's last prints, `next`, and what is kept in `.frost/playtest/`: the still, and what was held as a recording with its `replay`, which plays again with no pilot to the same checksum. `items` has what else the play met (`playtest/found.rs`): failed steps with file and line, sound over full scale (`W0438`) or silent, actions no binding reaches, and goals neither the play nor a search of `game.try`s (nothing held, then each action held) reaches, each with its step and one `next`; things that left the frame are not in it, as nothing the engine answers follows them. Refused, by `frost check` too: a table that names what the game has not, `E0613` a `win` or `lose` that holds before the first step, `E0614` a pilot that cannot play or fails, which is never told as the game's. A project with no `[playtest]` gets a play of its recording, its `items` and no outcome. An export cuts the table and leaves the pilot (`shipped.rs`). Held on the shooter by `crates/frost_cli/tests/playtest.rs`: won and played again, and two copies broken as an edit breaks one, stuck at the boss and lost.

A copy lands (`crates/frost_remote/src/copies/land.rs`). A `change.test {copy}` of a copy's changes alone tests them as its landing does (what passes is accepted into the copy's `.frost/changes`, its saved tests played too), and a `copy.land` of the same change, said the same, on the landing the copy is based on, with nothing landed under it, reuses that passing answer (`test.reused: true`) and writes what it accepted instead of playing it again (`copies/proved.rs`; keyed by the says, the landing, the parts landed and the hash of each file the copy changed or took away; Cinder's landing went from 5.3 s to 30 ms). A game served by a bare file name (`frost mcp game.toml`, as `.mcp.json` starts it) has the empty path for its folder: `source::listed` reads it as the folder the program runs in, as `refs::listed` did (it was read as none, and `copy.make` refused `E0476`). `copy.land {copy?, says?}` merges what the copy changed since its
base onto the game's files as they are now: a `.toml` (a scene, a project file) by thing, part and field (`copies/fields.rs`:
a thing is a top table by its name, its parts its keys and its own tables, a part's fields an inline table's keys; other
things, parts and fields all taken; things and parts added or taken away as a set, one added after the one it follows and
after any the game added there; the order of things a list by name; a value over lines, a tilemap's `rows`, by lines; the
run `replay`/`checkpoints` the game's, written again by the landing; every byte and comment neither side changed kept),
any other text, or a `.toml` it cannot read so (`[[...]]`, a thing's tables apart), line by line (`copies/merge.rs`: a
three-way merge by the longest run of lines both keep, every line's bytes and ending kept); the same field changed on both
sides in two ways (or lines, or touching lines, of another text) is refused naming the file, the thing, part and field,
the base's value and each side's, and the landing that changed it (`E0477`, `data.clashes`), nothing written. A part a
change says may be one thing's (`mark_3.Rect.color`, `crates/frost_remote/src/sum.rs`): the test holds every other thing's
field, and it overlaps no other thing's part, so two changes to two things of one scene each land with no rebase
(`crates/frost_cli/tests/party.rs`: fifty hands on one scene, each landing on the one before). A part may be a whole thing
(`added_7`: that it is there, its name, every part), and a test of a change compares the two games with things paired by
name, not slot (`frost_remote::same_paired`): the named by name, the others in the order of their slots (by their slot when
the change says `entities`), so a thing added to a scene, which moves every thing made after it to another slot, says
only itself; a number a script keeps stays a number (never guessed to be a thing: a test must not pass a real difference),
so a game that keeps a thing's number in `state` is held by an add that moves that thing, naming where it is kept, unless
the script declares it: `keeps_things({ "bits.*.e" })` at a Luau script's top level, or a C# `Thing` field of `[State]`,
both read by `Scripts::kinds` (`script.state`'s `kinds`); such a number is held to the same thing by name, declared in
either game (a change that adds a thing and the declaration together lands: `sum::things`). A key below the top of a
script's state is a part of its own (`state:main.luau:hero.e`): held or left out alone. The rule for
agents: keep a thing's data on the thing (a part of it, found with `each`), or declare its kept number. `frost check` plays
the run and says the line to add for a kept number that looks like a thing's (`W0312`, advice) and warns of a declared path
that holds no thing (`W0313`, `crates/frost_remote/src/kept.rs`); the templates declare theirs. The engine's own kept menu
focus is read as things where `frost_ui::kept_things` says. `world.checksum {paired}` is that
checksum of one world. The merged files are put in
the copy's own `.frost/landing/` and played over the game beside it on the recording by `change.test`'s own test, held to
`says` (or what the copy's last test said). When a landing since the copy's base said a part this one says too
(`Transform.x@362` and `Transform.x` overlap), a third game plays the copy alone, its whole folder, and that part must be
in the merged game what it is there from its step on (`Sides::alone` in `frost_cli/src/says.rs`); if not the landing is
held: "Not landed: on top of landing 1 (Ana, s.toml:6), at step 362 gate.Transform.x is 700.0 and was 1000.0 with the
change alone ... copy.rebase puts this copy on landing 1". A change that passes is written as one change of the session's
journal (`rename::landed`; a change's files are now bytes, made or taken away too, and `project.undo` takes it back byte
for byte, folders it made with it), with the recorded run it now comes to written into the project file and each shot it
changed as said into `shots/` (`frost test` passes after), and the game is loaded again. The owner
lands any copy (`by: "the person"`); a copy's hand its own, in mode `free` only (`by: "itself"`), and otherwise gets
`waits: "the person"` with the test, nothing written. Each landing and each one held is an entry of the session's log,
`copy.landed {after?}` (`{n, landing, copy, who, about, files, says, first, verdict, line, by, at, tests, change,
undone}`); `copy.list` adds `landing`, each copy's `base.landing`, `behind` (landings of other copies since its base) and
`tests`; `change.test`'s `on.landing` is the landing number, 0 before any. After its own landing a copy's base is its
folder (nothing left to land); other copies take a landing in only at their own `copy.rebase`,
which merges the game's files onto the copy's folder the same way (`E0477` on a clash) and puts its base on the game and
the last landing; its game takes the files in at its next command. `E0478`: nothing to land, or a file that could not be
written. `crates/frost_cli/tests/landing.rs` holds it. Measured in a release build at a load of 12.7 (`landing_and_rebasing_are_within_three_times_their_budget`, ignored, run by hand): `copy.land` on Ballast, its whole 2,009-step recording tested, 680 ms with the pipe (budget 1 s); `copy.rebase` 8.2 ms (budget 25 ms).

What a party does is a stream (`crates/frost_remote/src/copies/events.rs`): `copy.events {after?}` answers each copy made,
working (its folder saved since last seen: the files, things and fields it changed, `fields::touched`), asked, tested,
landed, held, refused (with its clashes), queued, rebased, parked, given and dropped, with who, numbered; the last 10,000,
in memory: served again, the stream starts again from 0 with a later `started`, and a client lists afresh; an ask looks at folders for at most 20 ms and the next goes on from there. `copy.list {summary}` answers counts
by state, behind, last test and group (a tag up to `/`, else `about`'s first word) from memory, `{group, after, limit}`
pages the rows (`next`; 100 when no `limit` is asked, and `copy.events` 500, its `limit` up to 500), and each row's `files` are read again only when its folder or base changed. Measured with 200
Ballast copies at a load of 27: summary 0.1 ms, a page of 50 10 ms, the whole list 41 ms (443 ms the first time, which
reads every copy), `copy.events` 21 ms; before, the whole list took 0.7 to 1.7 s. Landings queue (`crates/frost_remote/src/copies/queue.rs`). `copy.queue {copy?, says?}` puts a landing at the end of the
queue in the order asked (`E0550`: a hand not free, or a copy queued twice); `copy.flush {max?}` (the owner's) lands it:
from its head, a batch is the longest run of landings, up to 64 (a chosen number: each flush answers its `runs` and `held`, so a real party's failure rate can set it), that merge with the game and each other and whose said
parts overlap no other member's, merged in queue order and tested once (the union of what they say, the saved tests once);
passing, a journal change and a landing per member, each with its own lines, in queue order (`project.undo` takes back the last); failing, cut in two and each half tried on the game as
it is then, down to the one that fails, which is held (at most 1 + 2 log2 K runs). A landing that another since its base said
a part of is played alone too, so it lands by itself as `copy.land` lands it. `crates/frost_cli/tests/party.rs` holds it.

`project.undo {landing: N}` takes back one landing whose writes are still in this session's latest 64 journal changes
(`copies/undo.rs`): its inverse is merged onto the current game by the same field/line rules as a landing, tested
against the original landing's `says`, and written with its new replay sums and changed shots as a new journal change.
Later independent changes stay; a clash, failed test, unknown/expired/already-undone landing or both `landing` and
`change` is `E0470`, with no project files written. A game with shots needs a graphics adapter. Ordinary undo/redo of
the new change takes back/makes again the inverse; `copy.landed` and `copy.diff` report the original landing's state,
kept on its log entry (`Entry::undone`, set by every undo and redo) so it stays right after the journal lets the change go.
A shot the landing added leaves with its project entry, and `.frost/undo-landing` is removed when the request ends.
`copy.events` adds `undone` for the selective undo. The headless example and tests are `docs/party.md` and
`crates/frost_cli/tests/unlanding.rs`. Plain undo retains its latest-first order.

A first `copy.list` now compares a parked copy's in-memory file hashes before reading its record or any saved text:
only files that differ fetch their old text, including old records with inline text (`keep::changed`). Its row cache
still invalidates on folder/base changes. Tests count the shared-text reads without timing a busy machine.

A copy is cheap: its files are copied with `std::fs::copy`, which clones on APFS (and reflinks where Linux can), blocks
shared until one side writes, never a link, so a write to a copy's file is to that file alone (`party.rs` writes every file
of one in place and holds the game and another copy byte for byte); its record keeps its base's texts by hash, each once in
`.frost/copies/.texts` for every copy that has it, taken away when no record names it (`files::sweep` at `copy.drop`).
Measured on an APFS volume of its own (df), 200 copies of Ballast: 20.8 KB a copy (3.2 KB of record), against 766 KB (a
100 KB record) before; making one 24 ms against 18 at a load of 31.

Who holds what (`crates/frost_remote/src/copies/claims.rs`): `copy.claim {copy?, things?, files?, about?, release?}` adds to
a copy's light claim, seen by everyone (`copy.list`'s `claims`, the summary's count, `copy.events`' `claimed`); a landing
that touches a thing or file another copy claims lands as ever and answers `claimed` (whose it was); nothing waits on one,
so a party cannot deadlock; a claim ends when its copy lands what it claimed, is dropped, or releases it. In memory:
served again, every claim is gone while the copies stay, and a client that sees `copy.events`' `started` change claims again.

Copies made from one moment of the game share one parked moment (`copies::born`, an `Arc` kept while the game stands
there): a copy that has not moved since it was made (no change taken in, no run, no test: its `n` 0, its step and checksum
its base's) parks with it; one that moved parks with its own; the moment goes when the last copy holding it wakes, lands
or is dropped; `copy.list`'s `shared` says how many share it. Measured (a `party-test` build, load 47 to 36, Ballast with 200
marks): 1,024 kept copies 126 MB resident, malloc 65.9 MB allocated, against 337 MB and 261.5 MB with a moment each; a
parked copy about 11 KB.

`copy.diff {copy? | landing?, context?}` (`crates/frost_remote/src/copies/diff.rs`) answers what a copy changed against its
base, or what a landing wrote against the files just before it, line by line (hunks of `+`, `-`, ` `), bounded to 400 lines
and 400 characters a line (`cut`, `truncated`); a file that is not text gives its sizes. A landing keeps its writes' texts
by hash in `.frost/copies/.texts` (`texts` in the landing log, swept with the copies' bases), so its diff is answered after
the game is served again; the texts of the most recent 256 landings are kept (a chosen number, about 7 MB of Ballast's;
older ones are let go as each lands, `diff::prune`, their entries staying), and one whose texts are gone is refused (`E0551`). Each `copy.landed` entry's files carry `added`
and `removed`, and each entry the `stages` its test answered. Measured on Ballast: about 27 KB of texts a landing (the
first 54 KB: before and after), and about 1.2 KB of log entry, 0.5 KB of it the stages.

A together copy (`crates/frost_remote/src/copies/together.rs`): `copy.make {name?, of: [copies]}` makes the game as it stands
with each named copy's changes merged on top as `copy.land` merges them (two that changed one field two ways: `E0477`),
played on its own files to where the game stands, read with `copy: NAME`; it has no hand, is never landed, rebased, queued
or given (`E0552`), is parked like any copy, keeps no record and goes with the session; when one of its copies changes it
goes: each request looks (`together::sweep`), and a request for it is refused naming that copy (`E0552`).

The Stage (`crates/frost_remote/src/copies/stage.rs`, `docs/design/stage.md`): one copy of the reserved name `stage`, of no hand,
made at the first ask, that shows every copy's changes at once. Any hand, one in a copy too, names `copy: "stage"` on a command
that reads or plays; a `Trusted` one, `copy.land`, `rebase`, `queue` and `give` of it are `E0615`. The router first looks at every
folder (`stage/look.rs`, a `stat` a file, in the game's own session, so a landing is never seen half done) and hands what moved
to the Stage's thread (`Ask::Show`), so the person's game waits for nothing more. There each file a copy changed becomes edits
of the smallest pieces that changed (`stage/pieces.rs`: thing, part, field, a name in a list; a script's function,
`stage/functions.rs`; else the file), each `{hand, n, clock, first, seen, at, to}` in a slot of its hand and place that only a
greater `n` replaces (`stage/edits.rs`), so order, lateness and doubles do not matter. A file of the Stage is a pure function of
the game's file and the edits standing in it (`stage/view.rs`): different pieces are all there, one field is the later
(clock, hand)'s, a text of several lines is merged by lines (`merge::weave`), a thing taken away stays away unless another copy
has an edit in it. The clock counts looks. What is new is taken in by the running game where it stands (`stage/world.rs`), a
file of a copy at a time: all at once when the game loads with it and plays 60 steps aside, else by halves (a thing or a part
added or taken away is so in the running world too, `held.rs`' `writes` and `Copies::goes_on`, a model it draws loaded then,
`Painter::more_models`; the game is played again from its start only when that fails); what is refused
waits with its reason, and is tried again when something else joined. `copy.stage {after?, limit?}` answers `n`, `edits`
(10,000 kept, 500 an answer), `next`, `waits`, `under`, `step` and `checksum`. It is parked like any copy, keeps no record and
goes with the session; a left-over folder of it is not listed and is made afresh. Held by `stage/tests.rs` (400 edits of ten
hands in 1,000 shuffled orders come to one result; every fixture's files with no edits, byte for byte), `stage/world_tests.rs`
and `crates/frost_cli/tests/stage.rs`, whose ignored test times a save.

A copy that follows the Stage (`copy.make {follow: true}`, `stage/follow.rs`; `follows` in `copy.list`): before each command that
reaches it, and as its hand asks `copy.events`, the router has the Stage look, then has its folder show what the Stage shows of
what its game has taken in (`world.rs`' `Told`, which that thread tells the session), in the things the hand made too, and its
game goes on from its step (`Ask::Take`). One that waits on the Stage never comes. What the hand itself did is its own, kept
beside the folder where that shows another's word (`Follow::over`); `Copy::work()` (`files::Work`) is the one way to read it, so
`copy.list`, `copy.diff`, `change.test`, `copy.land`, `copy.queue` and the Stage all see the hand's changes alone. Its base is
the game with others' changes but at the hand's own places. A change of another copy's thing that has not landed is `E0477`
until that one lands. Every version of each file given or saved is kept as steps (`stage/versions.rs`; on disk in
`.frost/copies/NAME.steps`, which only grows), and a save is held to the version it can have been made from: a place that is as
it was before another's change is an old text, kept as the other has it, given back, and told (`copy.events`, `kept`); the same
save after that event was read is the hand's word. A hand whose own word went under another's later one is told too (`over`).
Each event stands once a place. A file is given with nothing lost that is saved at that moment: the one there is put aside
(`.frost/given`), the new one takes a free name, and the one aside is looked at again (`swap`, `settle`). A file just emptied
is taken for one being written, and one saved that cannot be read waits with its reason and lands nothing (`E0478`). Held by
`stage/follow_tests.rs` and `tests/stage.rs`. `demos/stage/five.py` shows the Stage in a page, with five scripted hands who
build one camp at once; a name shows for some seconds after a change of its thing, all of them under the pointer.

A copy is kept (`crates/frost_remote/src/copies/keep.rs`). It is parked when it has been idle ten minutes (looked at as each
request is taken in, `keep::park_idle`), when a seventeenth would be live (the one idle longest that is not busy, named by
`copy.make`'s `parked`), or at `copy.park {copy?}`: its thread hands back one moment of its game (`Ask::Park`) and ends,
and the copy keeps its folder, its base with its texts let go (`Base::slim`, read back from its record when wanted) and
what it knows of itself with a hash of each text (`Own::slim`): about 40 KB for Ballast at step 400 (`copy.list`'s `held`).
The next command that reaches it wakes it (`keep::wake`, called by the router): its game loaded from its folder and the
moment put back, as making one does, so it goes on as it would have; a file saved while it was parked is its
`last_change`. 256 copies are kept at most, live and parked: another `copy.make` is refused naming the one idle longest
(`E0479`; so is a seventeenth live copy when each of the sixteen is busy). `copy.give {copy, to, mode?}` (the owner's)
gives a copy to the hand of a tag, made with a join file as `copy.make {for}` makes one (mode `trial` unless said); the
hand it had is in no game from then on, every command it sends refused (`E0480`, naming who has the copy), and a hand in
another copy is not given one, nor made one by `copy.make {for}` (`E0480`). `copy.drop` does not wait for a copy busy with a long command: the copy is gone
from the list at once (`busy: true`), and its thread removes its folder when that command ends (`Seen::dropped`).

What is kept on disk: each copy's record beside its folder, `.frost/copies/NAME.json` (its base, every file's hash and every
text whole; what it is about; its last test; where it last stood), written as it is made, tested, landed, rebased,
parked, given and when the session ends; and the landing log, `.frost/landings.json`, written after each entry. A game
served again (`keep::look`, the first request of a session) finds every folder of `.frost/copies`: a copy with a record is
listed parked, its base and behind as they were, and wakes at the step it stood at, played on the recording (it kept no
moment: `moment: false`); the log goes on numbering its landings, an entry of an earlier session with `change` and
`undone` null (the journal `project.undo` uses is the session's). A folder with no record (an older engine's, another
program's) is listed with `base`, `files` and `behind` null and is never reused, woken, landed, rebased or given (`E0481`),
and never removed but by `copy.drop`. A copy found again has no hand: tokens go with the session, and `copy.give` gives it
one. No record, log or copy folder holds a token: a join file (any file that is a JSON object with an `address` and a
`token`, `files::joins`, the session's or one an earlier session left) is never copied into a copy, landed or rebased
(`crates/frost_cli/tests/keeping.rs` sweeps a copy's whole folder for every token after make, land, rebase, park, wake and
give). A copy busy with a command is not parked (`E0481`).

`change.test {copy | folder, with}` now adds `differs.comparison` for a first differing component field:
`{window: 5, from, to, alone, together, extra_steps}`. The five samples are step N and up to four before it
(`from = max(0, N - 4)`, `to = N`), each `{step, present, value, writer}`. Each run also gives its value,
present and writer at N, and `error`; `alone` follows `hands`, with each folder or copy and who. Each alone is
its own change on its own recording, never a prefix of `with`; a `with` alone uses
`before` when supplied, otherwise the served game, and the final hand uses the served game plus `folder`; its own test's verdict
still decides whether it passes. `was` stays the reference. Writers are blame's structured writers, null
when unknown or absent. `present: false` is an absent thing/part/field; `present: null` with an error and no
samples means that standalone could not load or reach N, or its own replay ends earlier. Passing tests retain no field snapshots and enable no writer tracking. On a field failure,
each returned run is loaded once more, one at a time, with blame on, sampling only the reported field
at the last five steps (`frost_cli/src/change_values.rs`, `Session::change_value`). `extra_steps` counts all attempted comparison steps, at most
`(hands + 1) * to`. Storage is at most five samples and one final value/writer per returned run, plus
one replay session with its usual bounded writer history per field. Nothing is cached between requests.
No comparison is added for a
non-field difference, a passing test or a test without `with`. See `docs/party.md` and `tests/change_values.rs`.

`change.test {copy}` of a copy behind a landing that changed a file the copy changed too starts its line with "this copy
is behind landing N", the landings, their copies and the files, and `copy.rebase` (`copies::behind_on`; the answer's
`behind {base, landings, files}`; a warning when it passes): the test plays the copy's own files, which lack what landed.
`copy.land` merges the copy's changes onto the game as it is, so a landing is not misread so.

A part said by a test of a copy (`change.test {copy}`, `copy.land`) covers no value of a part said by another copy's landing
since the copy's base (one it was made or rebased without), from the step it first differed in that landing's test on (`copies::landed_parts`, `Folders::landed`, `says.rs`,
`written_over`, after the stage that plays the copy alone): where both differ, the test fails naming the value, the landing, its copy and its part, unless the
change says it writes over it, `PART@STEP!` (the session's feel lane over the Queen's hint). A queued landing it could
fire on is one `under` sends to land by itself as `copy.land` (the same landings and parts), so `copy.flush` holds it too.

Where a test of a change finds no value a command shows differing outside the parts said, it asks every part
(`frost_remote::parts_of`) and names what differs as a whole (`says.rs`, `unseen`): each thing made or taken away with its
parts that differ and the line that made it (blame on, `Session::maker_of`), and what to say (`queen_bar@3552`, or its
parts); the random source with how many more times the change drew it (`frost_core::Rng::apart` of the two sources'
states) and the first line that drew otherwise (the world keeps who draws while tracking: `World::drawing`,
`Session::drawn_at`), and `random@STEP`. A difference of a thing with no name, with `entities` said, adds that `entities`
pairs such things by slot. A bare name said from a later step (`extra@40`) is a thing the change makes then.

`change.test {folder | copy}` and `copy.land` add the stage `put_back` (`frost_cli/src/says.rs`, `put_back`): once the rest
passes, the changed game is put back to the moment kept on the way at the first step a said part differs at (else the
first checkpoint, 256), 60 steps played, the moment put back and the 60 played again, each step's world held to the same checksum
("steps 362 to 422 played twice, put back at step 362 between: the same"); where it is not, the game as served is put
back at the same step too, and only when it holds there does the test fail (a script that keeps part of the game in a
`local`). `frost test --says` against a commit has no such stage. A landing accepts every saved test's run too: each other project file beside the game that records a run and is a test of it (`test_of`, or none)
is held to what the copy said on its own recording (the stage `tests`, the test's `saved`; `over.rs`, `saved_tests`) and
its new run written in the same change; one whose run did not hold before is left, one that moves unsaid holds it. Measured in a release build at a load of 13.6
(`parking_and_waking_are_within_three_times_their_budget`, ignored, run by hand): `copy.park` of Ballast at step 400
0.60 ms in the engine, waking it by a command 5.3 ms beyond the command itself (budget 25 ms each, as making one); a
parked Ballast copy holds 41,757 bytes beyond its folder (budget 100 KB); `copy.land` with the put-back stage 429 ms. Not built yet: copies of
a game too large to copy whole, `copy.read`/`copy.write`, one graphics device for all copies, the worst step's time in a
test, and a step budget (the design's step 5).

To learn why a value is what it is, ask: `blame.on`, then `blame.value {entity, component,
field, history}` names the scene line, the script line and function, the system or the
client that wrote it, in which steps, and what it was before (`old_step`: when that was written) (one run for a writer's writes in a row, a script's
each step among them, but a client's every write is a run of its own, so a person's edit and its undo are two; a
write numbered with the step the game stands at, also when blame came on mid-game); `blame.value {step}` answers so at any step of the recording, blame on or off, leaving the game where it was (from the keyframe before the step, else a game loaded aside: `crates/frost_remote/src/blame.rs`); `blame.entity` names who
made an entity, `blame.gone {name}` who let the last thing of a name go and in which step (what a
`find(name)` that gave nil was asking about; for a thing that went with its scene, the scenes and the line or client
that loaded the next one, and `said` in words: "hero went with room1 at step 250, when main.luau:14 loaded room2"), and `blame.pixel {x, y}` names every entity drawn at a pixel of the frame, the
one in front first, with who made it and who placed it; `blame.input {step?}`, with no blame on, says where each input
that changed at a step went (an action and its keys, the interface's node and the events it sent, a captured pointer, a key
bound to nothing, a paused clock: `crates/frost_remote/src/went.rs`). `frame.at {x, y}` answers what is drawn
there with no blame on (entity, kind, tile, node, layer, alpha, coverage, fills, box, and
`turned`, a turned thing's box along its own sides with its angle), `frame.in {x, y, w, h}`
what is drawn inside a box: what an editor picks with, and `frame.view` the part of the
world the frame shows. In a 3D game `frame.at` also answers each thing the ray through the
pixel meets (by its collider as `physics.read` gives it, else the box around its mesh's
model; nearest first, with `point`, `distance` and `projected`), and `frame.in` each thing
whose projected box touches the box asked (`crates/frost_remote/src/commands/solid.rs`, on
`Renderer::solids`); `blame.pixel` does not yet. It costs a game nothing unless it is on (about 8% of a step on Cinder
when it is) and never changes a checksum.

To learn where a file of the game came from, ask `assets.from {path}`: its source note (a
`.from.toml` file beside it, `art/slime.png.from.toml`, which the editor writes when a
person keeps a service's result or says where a brought file came from), the file's
SHA-256 now, and `changed` when it is no longer the file the note recorded as it came.
`assets.sources` lists every file the game loads with how it was made and its licence.
`assets.cooked {path}` says what the cook makes of one of them, through the program's
cache: a picture's `{width, height, levels, srgb}`, an atlas's `frames` (`{name, x, y, w,
h, page, rotated, trim, pivot}`) and `pages`, a model's `parts` (`{mesh, part, vertices, triangles, left_out,
material}`), and the cache `key`; every field always, null where it does not apply. A file
the cook refuses is an answer with `problem` (its code first), not a failed command. `assets.picture {path, width, height, yaw, pitch, distance?, clip?, time?, skeleton?}` (or `views: ["front", "side", "top", "three-quarter", "back"]` in place of yaw and pitch: one picture each, side by side in one PNG, each with its bones' pixels in that PNG, the model on a pale ground with its shadow; a `.shape.toml` is a model here) draws one model file alone for an asset viewer, in a world and on a device of its own (`crates/frost_remote/src/studio.rs`), so the game is untouched: framed to its box at rest, a fixed plain light, at a moment of a glTF clip (`frost_assets::rig`: nodes moved, a skin bent on the CPU; the cook keeps `JOINTS_0` and `WEIGHTS_0`, model importer 4), its bones over it; a picture or an atlas as itself. `fixtures/arm` is its model, `tests/picture.rs` keeps `pictures/wave.png`. A game plays a model's clips by `Pose` (`frost_core::pose` steps it in every 3D build; the cook keeps the rig in the model, VMSH 4; `Painter::pose_things` poses each thing on the CPU into a model of its own, `Renderer::set_posed` and `reshape_model`): `fixtures/arm` is a recorded game of it. `fixtures/figure` is the engine's person (`art/make.py`; a copy anywhere under `fixtures/` is held to it by `new.rs`), with a `Gait` (`frost_core::pose`, idle, walk or run by ground speed) and a clip's events (the project's `[poses]`); a blend with `phase_by` goes round by the ground covered over its mix of strides (`[poses]` `speed`, `Blend::stride` and `Blend::rounds` in `frost_core::blend`, `Pose.stride`), so feet keep to the ground at any mix, two or four; a clip with `[poses]` `root` is root motion: its joint's way over the ground is taken out of the clip as the game loads (`Rig::take_travel`, `frost_assets/src/rig/travel.rs`, before a clip is made to go round) and the thing is carried as far each step (`Skeleton::travelled`, `World::travelled`; `carried` and `carry` in `frost_core::pose`: a `Mover`'s `vx`, `vz`, else its `Transform`); a `Foot` thing (`frost_core::feet`, after the poses and the physics' carry: the foot put on the ground under where the clips put it, by a ray down or the grounds, planted while the clips hold it on the ground and still, all of it in the world) bends that leg there as the pose's last stage (`bones_fit.rs`, `fit`: the body lowered at the joint above every leg, two-bone reach by `frost_core::reach::two_bone`, the 2D skeleton's sums, the foot turned to the ground), read unfitted by the step (`Skeleton::joint_unfitted`); `fixtures/feet` (a person and a dog over slopes, `art/make.py`) measures how far standing feet slide, by `tests/feet.rs`: 15.5 and 28.7 cm a metre by time, 12.4 and 26.5 by the ground, 2.5 and 3.3 with `Foot`; `Painter::pose_things` (`parts/posing.rs`) poses once a clip and step (4 steps under 64 pixels tall), only what the picture or the sun's shadow map sees, into a pool of posed models written in place (`Gfx::reshape`); `stress/figures` and `stress/office` measure it, `bench.rs` holds the office's counted work.
`frost export` writes `credits.txt` beside the game from the notes, and `frost check` and `frost
export` warn with `W1410` of a file a service made or a person brought with neither a
licence in its note nor the service's terms saved (`NAME.EXT.terms.txt`), and `frost check`
with `W1411` of a note whose file is gone; nothing is refused for a note or its lack.
Every export also carries `licences.txt`: the engine's own licence and NOTICE, then the libraries in its
player with their licences' texts, and what the toolchain compiled in for its target (the Rust standard
library; Emscripten's runtime, musl and libc++ on the web; the NDK's libc++ on Android; .NET's runtime
with C# compiled ahead of time), those texts kept in `scripts/licences/` and built into `frost`
(`crates/frost_cli/src/export/licences.rs`): the crates named by `cargo tree` for the player's features and target
when it is built from a checkout, read from `players/KIND/licences.txt` and `licences/` of a download,
which `scripts/release` writes by the same rule; `scripts/licences/libraries.txt` is the one table both
read for what `cargo` does not name (Luau, and the sources kept under `crates/`, each by the feature
that compiles it: a new one needs a line there).
The notes stay out of an exported game unless the project says `[export] credits = "full"`. The engine reads notes and never
writes one, and has no service, account or key (`crates/frost_remote/src/sources.rs`).

The protocol's reference is the top of `crates/frost_remote/src/lib.rs`. Its surface is
`protocol.snap`: one line per command, compared with the catalogue by a test. Commands are
declared once, each in the file of its family under `crates/frost_remote/src/catalogue/`, and
ordered by the one list in `catalogue.rs`; after changing one, run `cargo run
-q -p frost_cli -- protocol > protocol.snap` and commit the file with the change.

`GAME.toml` is a project file: the scene, more scenes a script starts with
`scene.load("level2.toml")` (`scenes`; loading the scene the game is in restarts it,
scripts keep their `state`; `E0423` for a name that is no scene of the game), the Luau scripts, the libraries they share
(`libraries`; a script takes one in with `library("lib/kit.luau")`), the seed, the game's
components, the pictures only scripts name (`images`), the sounds (`sounds`), the frame size, background colour
and picture filter (`[window]`), the web page's loader (`[web]`), the input actions, the
number of players and optionally a recorded input for each. The format is described once, in
`crates/frost_remote/reference.md`, which `frost reference project` describes. A bare scene file is accepted too and runs with no
scripts. `fixtures/2d/` is the example: `game.toml`, `demo.toml` (scene) and `demo.luau`
(rules). `fixtures/pong/` is the Phase 0 gate game: two players, and a recorded match
that `frost run --headless --steps 2124` plays to a 5 to 1 win, with the score drawn as
text. `fixtures/sprites/` has pictures, parts of them, flips, tints and text, and is the
second fixture of the web parity test. `fixtures/arena/` is Vigil, the second template: a one-screen arcade game
of five waves, with a recorded game of 3,732 steps that is a test. `fixtures/breaker/` is Breaker, the fourth
template, first written by an outside agent from the docs alone: a brick breaker whose three levels are three scenes
that include one shared scene, with bricks as tiles that are not square, a shadowed banner and a recorded game of
7,236 steps kept in `run.toml`. `fixtures/shooter/` is The Last Lamplighter, the fifth, written the same way: a top-down shooter
aimed with the pointer, four waves and a boss in three scenes, 4,098 recorded steps. Both keep the bot that played the recording
(`tools/bot.py`, over `frost serve`; `FROST` names the program), so a changed game can be played again. `fixtures/embers/` is Embers, the seventh and the first in 3D, made from nothing with `frost` and the docs alone: a hero steered round a lit arena of the engine's scaled one-metre boxes on Jolt over a ground with two rises (`art/arena.ground.toml`), eight sensors to gather, two movers that chase, the camera the engine's `Follow`, 2,653 recorded steps by its own `tools/bot.py`; what making it found is its commits' and CHANGES.md's. `fixtures/flint/` is Flint, the eighth and the first in first person: a target range in a walled yard of scaled cubes (`yard.wgsl` shades the stone), the eye a `Camera` under the player's `Mover`, the mouse's motion held by `input.capture` (`MouseDeltaX`/`Y`, the right stick beside it), a pistol drawn at half size under the eye so it never reaches a wall (no pass of its own for a held thing yet), hitscan by `physics.raycast`, three waves of targets that rise from the floor, `fp.luau` the kit and `[tuning]` the feel, 1,380 recorded steps by its own `tools/bot.py`. `fixtures/menu/` is the fixture for the interface: two menus walked through by a recording.
`fixtures/debug/` is the script debugger's fixture: the protocol's `debug.` commands (`frost protocol debug.attach`; the
reference is the debugger section at the top of `crates/frost_remote/src/lib.rs`) stop its script part way through a step, and
`crates/frost_remote/tests/debug.rs` names the lines of `walk.luau` it stops on, so a line added there moves them.
The debugger is the `debug` feature of `frost_script` and `frost_remote`, which `frost_player` has no feature for:
`crates/frost_cli/tests/shipped.rs` exports that fixture and looks in the player for the debugger's texts.
`fixtures/music/` is the fixture for Ogg Vorbis sounds (one streamed, one decoded whole) and for
music control (hold, go on, fade, fade out), compared in a browser request for request and sample for sample: what the page is handed is the decoder's own samples, and what the page's audio makes of the run (`?tape`, an `OfflineAudioContext` through the page's own code) is held to what `frost run --wav` writes, to 0.01 everywhere and 0.001 around the hold. `fixtures/fonts/` is the fixture for text styles: DejaVu Sans, and `Block.ttf`, a
font of one square that `make.py` there writes, as the second of a chain. `fixtures/anim/` is the animation fixture: clips with events, tweens that end and one that
goes on, and a script that only counts what it hears. `fixtures/scenes/` loads a second scene from its
script and has see-through, hidden and script-named entities; it is the fourth. `fixtures/platformer/` is Cinder, the first
template: a finished small platformer (a scrolling tilemap level written as text, a
camera, a title and an end screen, sounds and music) made only with what a game's author
has. Its `kit.luau` is the library of helpers to copy into a new game (move and collide
against a tilemap, overlap, timers, key presses, easing, sprite frames, camera follow);
its pictures and sounds are written by `art/make.py` and `sounds/make.py`; and `frost run
--headless --steps 3509` replays a recorded game from the title to the win, which is a
test and the third fixture of the web parity test. It starts a new game with `scene.load` and hides what is not showing with `Opacity`. A sprite's picture is a PNG or a JPEG file named by its path
from the project file; it is loaded with the game when the scene names it or the project
lists it under `images` (`E0401` missing, `E0409` not a PNG the engine reads, `E0534` a JPEG the cook cannot read, `E0420` a
sprite that names a picture that was not loaded). In a 3D game a `Mesh` names a `.glb` or `.gltf` model the same way, cooked when the game loads (`E0436` one the cook cannot read, `E0537` a buffer view packed with `EXT_meshopt_compression` that does not unpack). A sound is a WAV or Ogg Vorbis file the project
lists under `sounds`, and a script plays it by that path: `sound.play("sfx/hit.wav",
{ volume = 0.8, pitch = 1.2, vary = 0.1 })` (`vary` draws the pitch around `pitch` from the game's random source, and the request carries the pitch drawn), `music.play(name)`, `music.stop()`, `sound.volume(0.5)`, `sound.effects(0.5)`
(`E0901` not a WAV file, `E0902` a kind of WAV the engine does not play, `E0903` to `E0905` the same for an Ogg file, `E0430` `sound.play` of an Ogg file over ten seconds, which only `music.play` can play, `E0421` a script
asked for a sound that was not loaded, `E0422` the program was built without sound).
A play, a loop and a haptic may be one player's (`player`, `SoundRequest::heard_by`): every program asks for
all of them, so requests are the same everywhere but for pan and volume, and `Heard::play` gives
the output and the tape those of the player the session shows; `Heard::turn` stops and starts loops
when that player changes. `at` is placed against that player's camera (`set_ear` of both hosts,
`rules.rs` `placed_in`), which no script is told (`tests/eyes.rs`).
A haptic is one more request of that list (`haptic.play("medium")`, `frost_core::Haptic`,
six kinds), counted at a headless run's end (`haptics: 14 (light 9, medium 4, success 1)`,
`Session::haptics_made`) and handed to the system by `Session::hear`, the strongest of a
step that is the shown player's alone (Android and a browser drop one buzz for the next), only with a window open and in
a step of the game's own, not one a seek plays again (`haptics_felt`, which `frost dev` prints from). `haptic.on(false)` is one switch for the scripts of both
languages, put back by a snapshot as what a game asks of the display is.
`fixtures/haptics` asks for all six, under buttons to try on a phone.
**Sound is output only.** It is never in the world or the checksum, and a game must not
depend on it. A run with no window plays nothing and opens no device, and still writes
down every request with its step: `Session::sound_requests`, the protocol's
`audio.requests`, and `frost run --sounds` print them, which is how a test or an agent
checks sound; `frost run --wav` writes the sound itself. A window opens the output; a machine with no sound device gets one line on
standard error and the same game. In a browser nothing can sound until the person has
pressed a key, clicked or touched: the page opens the browser's audio as it loads (which
holds it some 70 ms) and unlocks it on the first of those, sounds
asked for before it are dropped, and the music asked for last starts then. Pong
(`fixtures/pong/sounds/`, made by `make.py` there) has four. The built-in components
(`Transform`, `Rect`, `Sprite`, `Text`, `Tilemap`, `Camera`, `Screen`, `Opacity` (see-through, and how an entity is hidden): fields, axes, colour, order) are described at the top of
`crates/frost_render/src/lib.rs`. A project may name its drawing layers (`[layers]`: `actors = 3`; `crates/frost_remote/src/project/layers.rs`): the names are kept on the `layer` field's schema of `Rect`, `Sprite`, `Text`, `Tilemap`, `Shape` and `Emitter` (`frost_core::Field::names`, set once the components are declared), a scene may write `layer = "actors"` for the number (`E0108` for a name the game has not; one number has one name, `E0408`), the world holds the number alone, so no checksum, snapshot or script knows a name, and `game.info`'s `layers` and each field's `names` in `world.components` list them, as `frost schema` does. A field can be marked as a colour: `Rect.color`,
`Text.color` and `Sprite.tint` are, and a project marks its own by writing the default
as `{ color = 0xRRGGBB }`. It stays a whole number everywhere; `world.components` reports
`"role": "color"` for it (null for other fields) so an editor can show a colour. A text field can be
marked as the name of an entity (`Schema::entity` in the engine: `Node.parent`, the four focus
neighbours, `Slider.fill` and `label`, `Choice.label`, `Toggle.mark`, `Bar.fill`, `Joint.from` and
`to`; `{ entity = "" }` in a project): `world.components` reports `"role": "entity"`, and `frost check`
warns (`W0436`) about a scene where such a field holds a name no entity of that scene has. In the scene
a game starts in, the warning waits while the interface or the physics refuses the scene, which is
their error to say. A number field may
say the range it is meant to stay in (`{ value, min, max, step }` in a project; `Opacity.alpha` and
`Rotation.angle` do): `world.components` reports it as `range`, nothing enforces it, and `frost check`
warns (`W0427`) about a scene value outside it, as it does (`W0428`) about a word that is none of a
field's `words` (`Mesh.blend`, `Light.kind`: `Schema::words`), with the nearest and the set.
`world.components` also says where a project's component is declared (`declared`: file and line). The
keys a project binds, and every key name the engine knows with the code a browser
reports for it (`KeyboardEvent.code`), are read with `input.keys`: the keys `A` to `Z`,
`0` to `9`, `Space`, `Enter`, `Tab`, `Escape`, `Left`, `Right`, `Up`, `Down`, the
pointer's three buttons, a gamepad's sixteen and its four stick directions; its `pointer` is the project's pointer actions. The script API is listed at the top of `crates/frost_script/src/lib.rs`.

The commands below are built unless their row says what is not.

`frost check GAME.toml` lists what is wrong with a game: the project
file, the scene, each script (it is compiled and its top level run, then `on_scene` is called for the scene the game starts in, in a game that is thrown away, as a load does; then, when it loaded, the game's first second is played on its recording and a step that fails is an error), each
picture, the key names, and the warnings. One problem a line as `FILE:LINE: MESSAGE`,
then a count; exit status 1 when the game would not load. The same list is the
protocol's `game.check`, which checks the files as they are now and leaves the running
game alone. A file is written with `/` between its parts on every system
(`frost_platform::slashed` is the one place a path becomes text, on Windows without the `\\?\`
that `canonicalize` puts before it; a test refuses any other):
the command line names it by its path as given, so a terminal can open it, and the
protocol (`game.check`, the `file` of an error) by its path from the project file's
folder, so a client sees one name for a file wherever the game was started. There is one implementation: the loader itself, told to note an error and
go on (`crates/frost_remote/src/check.rs`). A project file and a scene file are each read
up to their first mistake, and what fails only after the first second is not seen.

The loop while editing is `scripts/verify quick [PATH...]`: it builds the workspace's tests and runs those of the crates the files are in (the uncommitted ones when none is named; `scripts/affected quick` says which), with a time for each step. One line changed in `frost_core` → 65 s to the verdict, in `frost_render` 39 s, in `frost_script` 40 s (the tests without C#; the push runs those with it), in `frost_cli` 79 s (9 Dec 2026, loads 55 to 102; `scripts/verify changed`, which adds the fast checks, clippy and the tests of all that is built from the change, took 379, 195, 174 and 108 s). The tests of what is built from the change and those that export a player are left to the push, which says so.
The gate is `scripts/verify` (no hosted CI runs; `git config core.hooksPath .githooks` makes
`pre-commit` run `scripts/verify fast` and `pre-push` run `scripts/verify push`; `scripts/verify` with no word runs everything). When a file of a crate changed, `fast` and `changed` lint the smallest player
that draws (`narrow`: features `wgpu,render`; 1 s after an edit, 25 s in an empty build folder at a load of 14), so what compiles
only with every feature on is not committed. It prints one line a check
with its time. With cargo-nextest installed its `tests` check is `cargo nextest run --profile gate` in the groups of
`.config/nextest.toml` (three web exports with Chrome at once and three desktop ones, `frost export` building a web export's two players at once and up to three players of a kind at once, each in a build folder of its own with its lock (`target/players/KIND`, `KIND.1`, `KIND.2`: a player is linked whole on one thread, and a gate's players of a kind had taken turns at one folder); the phone tests one at a time; at most ten GPU devices),
the web tests among them, and the doctests a check of their own; `scripts/test-list` proves nextest and `cargo test`
see the same tests (`same-tests`, run when a gate file or a crate's `Cargo.toml` changed or a file under `crates/` was added or taken away: both runners list the same binaries' tests, so only which binaries cargo makes can tell them apart), and `FROST_TESTS=cargo` runs the old way.
The tests and the doctests run beside `csharp`, `exported`, `games`, `budgets` and `site` (the site built and checked as its deploy builds it, `scripts/site --check --public-source`, so a page over its tokens or a fact the pages lack fails the gate, not a deploy), which build `frost` in a folder of their own, `target/beside` (`reference` and `limits` too): a build of `frost` puts the program where the tests run it from (`CARGO_BIN_EXE_frost`), anew even when nothing was compiled, and one of other features puts another program there, so in one folder a check run beside the tests would change the program under them. `same-tests`, `perf` and the web tests when nextest does not run them follow the tests.
Before it builds, a run takes away the object files in `target/debug/deps` that no program or library of their compile names (`tidy`): on macOS a debug build keeps them for its line tables and an incremental compile names them anew each time, so the main checkout's folder had grown to 1,053,152 files, which every rustc lists (an empty crate compiled in 15.6 s against it at a load of 40, 0.45 s against an empty folder). A push runs what the pushed change can reach (`scripts/affected`, whose top says the rules): a branch is checked against the commit it left
`origin/main` at, and a check, or within `tests` a test binary, is left out, saying `SKIPPED ... AFFECTED ONLY` and `TESTS LEFT OUT`, only when no file changed since then reaches it:
a changed crate reaches every crate cargo builds from it (and `frost_cli` reads `frost_player`, which `frost export` builds); a file under `crates/P/tests` reaches its own test binary
(`tests/B.rs`, `tests/B/`), or all of P's for a file they share; any other file reaches whoever names it in code, a game folder (`fixtures`, `demos`, `stress`) as one thing;
`Cargo.toml`, `Cargo.lock`, the toolchain, `.cargo`, `.config`, `.githooks` and the gate's own programs (`scripts/verify`, `scripts/affected`, `scripts/test-list`) reach everything, and so does a path no rule knows; any other file in `scripts` (the site's builder, the release's, the benchmarks) reaches whoever names it and the stage that runs it (`STAGE_READS`). Since `frost_cli` is built from every crate, a change to any crate's code still runs all of
`frost_cli`'s tests, the web tests among them: what a push saves is for documents, tests and the crates nothing else is built from. `scripts/affected plan --files PATH...` says what a file reaches before it is changed.
`scripts/affected check` (the gate's `selection` check, in `fast` too) is the proof: every tracked file has a rule, the graph is cargo's own resolution, and every path the crates' code names, found by a plain search, selects whoever names it; it fails on a new top-level folder, a crate that reads another's files unlisted (`READS`), or new code that walks `crates/` (`CRATES_WALKERS`).
It cannot see a path a test takes out of a document or a data file it reads, or a walk from the checkout's top that names no folder (`frost budgets` is one, and has a rule of its own).
A push of main runs everything. Either way a check is not run again for a tree it is on record as passed for (`passed ... BEFORE`): a run that passes writes the tree hash of what it checked with the checks that passed
and those it left out against which tree, in `target/gate/passed.jsonl` of the main checkout (its worktrees share it; `FROST_GATE_RECORD` names another file), so a landing of a tree that passed its branch's push, on a main this machine landed, takes seconds; and a check counts for a tree when it counts for another of the record's latest 200 lines from which no differing file reaches it, so a branch picked onto a later main (a landing's train) runs only what the files main gained reach. And by test binary: a run that reads the record (push, land, changed) puts on it each test binary that ran whole and passed, with the tools and the environment it ran in, and a later run leaves out, in capitals, one passed on a tree from which no differing file reaches it, when no crate's `Cargo.toml` differs and the tools and the environment (but a session's and the runner's own variables, `NOISE` in `scripts/affected`) are the same: so the gate does not run again what a builder's `scripts/verify changed` passed on the same inputs.
`FROST_CHANGED_FROM=REV` (a landing passes the main it lands on) checks any run against REV by the same rules. Its `player` check lints the player without the protocol, smallest (a graphics backend alone, with no renderer; then with one, without and with `3d`) and fullest (a 2D game's with 2D physics and no `3d`, and a 3D game's with `3d` and 3D physics),
with warnings denied: a field only a command reads is dead code there and wants `#[cfg(feature = "protocol")]`. Its `targets` check lints the same way every player built for another machine: the release's web players (read from `scripts/release`'s `PLAYERS` and KTX2 list) and `frost_gfx` with `webgpu` alone, and the iPhone's 2D and 3D players; `android` lints Android's two; and `csharp-lint` lints `frost_cli`'s every test target with `dotnet` and builds the docs of what only such a build has. These, `docs`, `reference`, `limits` (`frost budgets` with no sizes) and `texts` (the few tests that only read what ships) run before `tests`, all of them, and a failure among them ends the run there with `STOPPED BEFORE THE TESTS`. A target with no SDK or Rust target here is said `NOT LINTED`. Its `csharp` check runs the C# script tests (and `tests/csharp_api.rs`, the API against Luau's) with the `dotnet` feature on when the .NET SDK is on PATH, and says `skipped` when it is not (measured on a busy machine: 67 s when `frost_script` has to be built again with the feature, 18 to 35 s when nothing has). Its tests run in lanes at once, each a `cargo test` of one build: one for each binary of a minute or more (the two that play every fixture, the two that export a player with C# compiled ahead of time, Fusion's oracle) and one for the rest; with three lanes the stage's tests took 146 to 199 s on a built tree at loads of 90 to 300, with these 93 to 114 s. What `dotnet` makes of a game (its scripts compiled ahead of time for a desktop, a phone or a page; Fusion's trees and its machine code) is kept under a key of everything it is made from (`crates/frost_script/src/csharp/kept.rs`), made from memory (a tool's file is read once for a program), and how long each part of a Fusion compile takes is a span of `frost_profile` (`compile.walk`, `compile.emit`, `compile.c`, `compile.dotnet` and their parts; docs/fusion-native.md), so a game whose scripts and the engine's C# did not change is not compiled again: `csharp_aot` took 212 s and then 58 s, `fusion_native` 327 s and then 57 s. Our crates build at opt-level 1 (`Cargo.toml`, which has the measurements): the tests that play every fixture took a tenth of the time they took at 0, and a rebuild less. It runs on macOS on Apple silicon; Linux (Ubuntu 24.04 on arm64, the whole suite) and
x86-64 (every fixture's checksum, under Rosetta) were tested by hand, Windows never, and
no gate stage runs on any of them. By hand, verify with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo run -q -p frost_cli -- budgets` and, for anything
visible, `cargo run -q -p frost_cli -- run --headless --steps 360 --shot shot.png
fixtures/2d/game.toml`, then look at the picture. Tests that draw skip themselves, and say
`SKIPPED`, on a machine with no graphics adapter. A project lists the frames it is judged by
under `shots` (a name, a step and, where players see their own, a `player`), their pictures are kept in `shots/` beside it, and
`frost check --shots GAME.toml` takes them again on the recorded input and lists what
changed, the most changed first, with a frame that is all one colour or blown out said
so. One test does this for every fixture, with the machine's own adapter, and allows a
channel to be off by one; the web test allows nothing. The pictures are golden files: `frost test --write` takes a shot's first picture when none is kept (and says `took shots/NAME.png`), and holds a kept one that changed: it is left, the frame now is written beside it as `shots/NAME.new.png`, the line says `HELD:` and names the flag, exit status 1 (an agent's `--write` once replaced one silently); `frost test --write --accept-shots` writes over it, writing beside it `shots/NAME.diff.png` (the new frame in grey, what changed in magenta) and saying `ACCEPTED: ... accepted the changed picture of shots/NAME.png (step N; what changed: shots/NAME.diff.png)`: passing `--write` is the author's act of accepting them, to be looked at before they are committed. `frost check --shots --write-shots` writes every picture. For anything on the web, run
`FROST_WEB_TESTS=1 cargo test -p frost_cli --test web` with the Emscripten SDK on `PATH` and
Chrome installed: it exports the fixture, runs both builds in headless Chrome (no window
opens), and requires the native checksum and the native picture, pixel for pixel, from
each (`fixtures/spot` holds spot lights so, `fixtures/shade` a sun's shadows: `Light.kind = "spot"` with `inner` and `outer`, and `shadows = true` on a sun, which draws a 2048 map first through `Device::shadow_pipeline` and a pass with no colour, `Dest::Nothing`; a game that asks for neither draws the same bytes as before, `crates/frost_remote/tests/shadows.rs`). A lit 3D fixture is held instead to the lit bound (`lit_pictures_three_ways`: the
same checksum and draw list, at most one level on at most 0.01% of pixels), because each
GPU's compiler rounds the lit pass's floating-point sum its own way; every other fixture
stays exact, and the bound is never widened without the maintainers. The engine's bloom is exact by construction, not by measurement: between 8-bit targets `bright`, `blur` and `add` read whole pixels, sum whole levels in `i32` with fixed weights and round once (`crates/frost_gfx/src/bloom.rs` is the same arithmetic on the CPU and says why each step is one number on every GPU; `crates/frost_gfx/tests/draw/bloom.rs` holds the machine's device to it byte for byte, and the web tests of Vigil, `fixtures/sparks` and Breaker with `[render] bloom` hold the native picture and both browsers to it, `crates/frost_cli/tests/web/bloom.rs`). An effect that sums floats or reads between pixels (`one_soft`, `two_soft`) is not: a GPU may round it a level apart. A lit fixture with `[render] msaa = 4` has one more rule, for WebGL2 alone
(`crates/frost_cli/tests/web/bound.rs`, which says why and holds the numbers): a pixel the resolve mixed (the native picture with four samples differs there from
the native picture with one, both taken by the test) may be one level off, on at most a quarter of such pixels, because WebGL2 can only resolve with
`blitFramebuffer`, which rounds its own way; everywhere else, and for WebGPU everywhere, the lit bound holds as it was. The web test also saves a script under `frost dev --web` and waits for the tab to swap it in.
`fixtures/haptics` is played in a page that keeps what `navigator.vibrate` is asked: nothing before a touch, each kind after one.
A known follow-up, not a bound: under ANGLE (WebGL2) a physical sun's penumbra is one level off along shadow edges more often than the lit bound allows (measured at `fixtures/sky/physical` step 2: 46 pixels of 230,400 against 23; WebGPU 1), so the physical skies' web test runs `fixtures/sky/physical/web-*.toml`, the same skies with no sun shadows (`web.luau`), while the native fixtures keep theirs; `crates/frost_cli/tests/web/space.rs` has the numbers and what was tried.
A triangle edge that falls exactly on a pixel's centre is drawn to one side natively and the other by the browser's GL, so a geometry on exact pixel centres can differ between players by one pixel of any amount, past the bound (Embers' won shot did, at a wall's top):
that is the scene's to fix, not the bound's: nudge what makes the edge (a height, a camera's place) by a hundredth, write the run again, and the pixel falls clear.
`--test web_node` builds the physics crate's own examples for the web and runs them in
Node: Box2D put back from a snapshot, Jolt's boxes, and a navigation mesh with its paths
(`mesh`; with `FROST_X64_TESTS=1` also built for x86-64 and run under Rosetta) must print
what a native build prints.
`frost budgets --web DIR` measures the web download budget from an export of
`fixtures/empty`, and `frost budgets --native DIR` the native size budget from a desktop
export of it. For anything in the window, run
`FROST_WINDOW_TESTS=1 cargo test -p frost_cli --test dev` on a machine with a display, or
drive `frost dev` over its port and capture frames with `frame.capture`.

A game keeps data between runs with `save.get`, `save.set`, `save.delete` and `save.slots`:
named slots, each one table, stored as TOML (`frost_remote/src/saves.rs`; the writer of TOML
is `saves/text.rs`, since the `toml` crate is built to parse only). Saves are input, like a
key press: they are not in the world or the checksum. A session starts from the saves its
recording declares (`saves` beside `recording`) or from none, and writes nowhere, unless it
was loaded with a place (`Session::load_keeping`, `frost_platform::SavePlace`): `frost dev`
gives `saves/` beside the project, `frost run --saves DIR` a folder, the exported player the
system's folder for a person's data under the project's `id` (written to macOS, Windows
and Linux conventions; only macOS has been run), and the web page `localStorage` under
`frost.save.ID.SLOT`. A slot is written whole or not at all (a temporary file, then a
rename), once after the step that changed it, by a thread the place owns.
The codes are `E0450` (a save refused), `E0451` (a kept save left unread; said, not fatal),
`W0452` (an export of a saving game with no `id`) and `E0604` (a write failed).
`fixtures/saves/` is the fixture, Cinder keeps its best time this way, and `save.list` and
`save.set` are the protocol's view.

Error codes are stable and grouped by crate: `E00xx` `frost_core`, `E01xx` `frost_scene`,
`E02xx` `frost_gfx`, `E03xx` `frost_script`, `E04xx` `frost_remote`, `E05xx` `frost_cli`, `E06xx`
`frost_platform`, `E08xx` `frost_player`, `E09xx` `frost_audio`, `E10xx` `frost_anim`, `E11xx` `frost_physics` (and `E0471`, a scale a collider cannot take, which it finds for `frost_remote`), `E12xx` `frost_render` (text styles), `E13xx` `frost_ui`. `frost_profile` raises no errors; `E07xx` is kept for
it. A code that starts with `W` is a warning: the game loaded, and something is probably
a mistake (`W0308`; warnings share their crate's numbers). `frost check` alone gives `W0309`: a
`local` declared outside a script's functions that a function writes, with the line of the
write; a snapshot does not hold it (`frost test --restore` proves the same by running), so it
belongs in `state`. Each crate's `error.rs` is the
list (and `project.rs` for E0402 to E0405 and E0408); for the
CLI, `run.rs` (E0500, E0529, E0534, E0535, E0553 and E0556 for `frost export ios` and `android`, E0501, E0503, E0508, E0509 to E0513, E0517 and E0518 for `frost export`,
and E0514, E0515 and E0519 for `frost new`, E0516 for `frost dev --web`, E0520 for `frost play`,
E0521 and E0522 for `frost mcp --join`, E0523 for `frost test --says`, E0524 for `FROST_PHYSICS_WORKERS`, E0582 for `FROST_SCRIPT_THREADS`); for the
player, `main.rs` (E0801, E0802, E0803). E0502 and E0504 to E0507 were the CLI's file and project errors
before they moved to `frost_remote` as E0401 to E0405; those numbers are retired and are not
used again.
