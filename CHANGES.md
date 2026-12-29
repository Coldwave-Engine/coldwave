# Changes an author notices

One line or two for each change that makes a game written for an older Coldwave behave
or read differently: what changed, and what to write to have the old behaviour where
there is a way. Newest first. A change here usually moves a recorded game's checksum:
play the game, see that it is still right, and write the new checksum in the project
file (`frost test` prints it).

## 0.5.5

What is new since 0.5.4, in short:

- A `Scatter` grows ground cover round the player: write `grown = true`, paint where it should
  stand, and one kind fades into the next. Nobody places a plant.
- Faces and eyes: a model's shapes are drawn (glTF morph targets), a face is a clip
  (`Pose = { clip = "face.smile" }`), from a VRM file too, and `Gaze` gives a character eyes
  that look and blink.
- Movement has no jumps: a clip set in the middle of a fade goes on from what was shown, a body
  is drawn between two steps, and a model changes its level of detail in a quarter of a second.
- A joint or a thing that goes missing while a game plays no longer stops it.
- More C# becomes machine code under Fusion: queries (`Where`, `Select`), property patterns, and
  every question a step asks the engine but five.
- A material can be on one part of a model: a tree's leaves without its bark. A `Ground` costs
  fewer triangles, and `Sky.land_shadow` lays a valley in its mountain's shade.
- `frost reference NAME` answers for every component, field, project key and effect.
- Fixed: a `foreach` under Fusion went on over the new list when its body gave the list's name
  another, and a C# game could wait for ever for the compiler's server.

By hand, when you come from 0.5.4:

- A 3D game with a component of its own called `Gaze`: rename it. The name is the
  engine's now, and `frost check` names the line (`E0528`).
- Kept pictures: look at those that differ and accept them again. They can where a picture has a
  `Ground`, a physical sky or a `Sky.picture`, things between two levels of detail, cut-out
  leaves, an edge that `msaa` smooths over a bright material, `Fur.thick` under 1, or a model
  with more than four joints to a corner. No checksum moves by any of these.
- A recorded run: play it, see that it is right and write it again with `frost test --write`, if a
  clip was set while another was still fading, a 3D slider joint runs along a turned axis, Luau
  asks `vector.angle`, or C# gives `CopySign` a not-a-number. Tried on six recorded games that
  0.5.4 plays, three in Luau and three in C#: five come to the same checksum, and the sixth
  sets a clip in the middle of a fade.
- A joint that is missing while the game plays is the warning `W0474` now, no longer the error
  `E0574`: read the warnings where you waited for the stop.

Entries:

- **A shipped C# game's static fields may hold objects that hold one another as deep as they like.** A
  list of thousands of nodes, each holding the next, a ring or a deep tree was refused under Fusion past
  500; `frost run`, on .NET, played it. Memory is Fusion's only limit now: 4 GiB for what is written down,
  2 GiB in a page. Nothing to change, and what was kept before is kept the same. Still open: when they
  hold more than there is memory for, a snapshot taken then is not refused, and holds the error's words in
  the place of the script's state; the next step stops with those words. And .NET itself still ends the
  program ("Stack overflow") for a chain somewhere between 20,000 and 50,000 deep.
- **Two versions of a C# game no longer compile each other's scripts away.** What a script compiles to is
  kept for each text it has, so two branches, two copies and two versions of `frost` that share a cache
  each find theirs, nobody waits while another game compiles, and a reset compiles nothing again. A
  compile that takes more than two seconds is said, once, and so is a compiler's server that ends as soon as
  it starts: every script was slow then, and nothing said why. After the update each script is compiled once
  more.
- **A C# game no longer waits for ever for the compiler's server.** Everybody on a machine shares one. A game
  whose server ends in the middle of a compile has the next one compile it, and one that stands still (no
  processor time and no memory read back for ten seconds) is ended, named in one line and followed by a new
  one. Ending `frost` with Ctrl-C, and saving a script just after the game began, no longer end the server for
  the others: both did, whenever they came in the middle of a compile.
- **Any name a C# script gives is a name under Fusion.** A step's columns called `area` kept a whole
  game on .NET ("the trees cast a number's bits"), and so did `bits`, `addr` and `as` in some places. A
  coroutine whose own parameter or local was called `state` went wrong with nothing said, and a type
  called `str` or `i32` was refused.
- **Nothing stays half faded between two levels of detail.** Within `[lods] band` of a size both levels
  were drawn through a screen door for as long as the eye stood there, so edges were dotted. A thing is
  whole at one level now, goes to the other in a quarter of a second once its size is past the size by the
  band, and back only as far past it the other way. At `Mesh.far` and `[lods] far` it goes out in as short a
  time, not over the last tenth before; a scatter's kind thins out place by place over its `far`. A shot
  and a `frame.capture` have each thing whole at the level its size asks for: no checksum moves, and a
  picture kept of things in a band differs.
- **A model's shapes are drawn: glTF morph targets, by name.** Its clips that weigh them play, and they
  are in the shadows, the depth and the motion (not yet in a coat of `Fur`). The 12 that weigh most are
  drawn at once, and one that takes another's place does so with no jump. A far level may have none. A model whose
  targets had a weight at rest is now drawn with it, each node with its own (`W0460` said it was not).
  Shapes, their clips and second joints that do not read, more than 1,024 shapes, more than the device
  has room for, and a far level's that are not its model's are left out with `W0460`: the model loads.
- **A face is a clip: `Pose = { clip = "face.smile" }`.** Known by its shapes' names, by a VRM file's
  expressions or by the model's rig file (`[faces.smile]`, with joints too, so a model with no
  shapes has faces), layered and faded as every clip is (`frost reference poses`, `fixtures/smiles`).
  `frost check` says a clip or a face a model has not, and the nearest it has (`W0473`), and faces a
  scene lays together that weigh more than the 12 (`W0475`).
- **A head and eyes that look, and blink: `Gaze = { to = "player" }` in 3D.** `Gaze = {}` alone already
  lives. `Gaze` is the engine's now in a 3D game whose texts have the word: a game's own `Gaze` must be
  renamed (`E0528`). No other game changes.
- **A clip set in the middle of a fade begins from what was shown.** It began from the clip alone that
  the old fade was going to, so the body jumped. `Pose.under` holds what the cut fade still shows, for
  as long as the new one runs. A checksum moves only in a game that cuts a fade short: taken while the
  new fade runs, or where a script, a `Parent.joint` or a clip's root read the body meanwhile.
- **A body is drawn between two steps as smoothly as the place it stands at.** At 120 or 144 pictures a
  second and in a film, clips, faces, eyes, `Bone`, `Hand`, `Foot`, `Layer` and a `Light`'s numbers moved
  at the step's rate while the thing itself went on between; they go on between now, and a clip that
  starts, a lamp put out or a thing hung on another is still a cut. No checksum moves, and no picture of a step.
- **A model's corner keeps its eight strongest joints.** A glTF with `JOINTS_1` lost all but the first
  four, and its corners were drawn toward the model's middle; weights that do not sum to one are made to.
  A model with four a corner is as it was; one with more looks right, and takes 32 bytes more a corner.
- **A joint or a thing that goes missing while a game plays no longer stops it.** A `Bone`, `Layer`,
  `Foot`, `Hand`, `Gaze`, `Swing` or `Parent.joint` that names what is not there is left out until it is
  there (a thing held at a joint hangs from the other thing itself), and the game's warnings say it for as
  long as it is so (`W0474`: `game.info`, and `frost run` and `frost test` at their end). It stopped with
  `E0574`, which a project that loads with such a fault, `frost check`, a script that asks where such a
  joint is (`bone(thing, "joint")`) and a client that makes a thing or a part so (`world.spawn`,
  `world.insert`, `world.set`) are still told. A `Mesh.file` that names no model still stops it (`E0438`).
- **`Swing.hold` finds the joints of who wears it.** Hair or a cape that is a model of its own, hung with
  `Parent`, may name a joint of the body: `hold = "head 0.1, chest 0.2"` keeps it out of the shoulders.
  A joint neither it nor what it hangs from has is `E0574`, as before; hung from nothing, `frost check`
  warns (`W0474`).
- **`frost reference NAME` answers for every component, field, project key and effect**: `Fur`,
  `Fur.wet`, `Sky.air`, `ao`, `relay`. It said `E0501` for what stands in prose and in no table.
- **A game plays the same natively and in a page where a `Wind` has gusts, a 3D slider joint runs along
  a turned axis, or Luau asks `vector.angle`.** Each asked the machine's own C library, whose last digit
  differs from a browser's. A checksum moves by the last digit where a game used one of the last two.
- **`Fur.thick` under 1 gives less hair, not none.** A hair finer than a pixel was not drawn at all, so
  0.5 was nearly bald; now 0.25 covers about a quarter of what 1 does. At 1 and above every picture is
  as it was.
- **At an edge `msaa` smooths, a material is told of no colour above 1 or below 0.** `color` and
  `corner_color` were carried on past the triangle there, so one pixel could flare through `bloom`; a
  `clamp` a material had for it can go. Grass blades and ribbons are held the same way. No checksum moves.
- **A speck lying on the ground (`Emitter.face = "ground"`) is whole however near the camera is.** Within
  four times the camera's `near` it was cut away. No checksum moves.
- **A `Ground` costs fewer triangles.** The tiles behind its hills are left out of the picture, and their
  shadows stay. A camera that looked along x drew nearly every tile in full, one that looked down some of
  them too coarse: each is now within half a pixel, whichever way the camera looks, so a kept picture of a
  rough ground can move by less than that. `[lods] ground = 1` lets it be a whole pixel, and with
  `[lods] shadows = true` the sun's maps draw it by their own pixels. No checksum moves.
- **A kept picture with cut-out leaves can move at their edges.** Of a model with a masked material, in a
  graph with `ao`, `taa` or `ssr`: look at the picture and accept it again.
- **No pale stripe stands in a physical sky.** Due east, south, west and north an upright stripe two
  degrees wide was up to four steps of 255 brighter than the sky beside it. A kept picture with
  `model = "physical"` or a `look` can move by as much. No checksum moves.
- **A sky's picture gives the light of all of it.** The light of a `Sky.picture` was read off single pixels
  of it, so a dark sky with a moon gave up to a fifth more light, or a tenth less, as it was `turn`ed by a
  degree. Now each part of the light is the mean of the pixels it stands for. A kept picture lit by one
  can move by a few steps of 255, a mirror in it by more: look at it and accept it again. No checksum moves.
- **`Sky.land_shadow` is new.** With `true` a world's grounds shade the land past the sun's shadow map: a
  valley lies in its mountain's shade at evening. Off, as it is left, every picture is as it was.
- **`[render] baked` lights open land.** A game with a `Ground` or a `Scatter` and no box written
  (`from`, `to`, `boxes`) was refused with `E0484`; its bounced light is now worked out round the eye
  as the game goes, on the ground, on what is strewn and on what moves. Of a world laid in several
  grounds it sees the largest alone. With a box written it is as it was. No checksum moves.
- **A scatter grows ground cover round the eye.** A kind with `grown = true` has no places: the
  graphics card grows it near the eye from the ground's layers and a grey picture (`by`, `band`), as
  dense as a meadow is, one kind fading into the next (`near`, `far`), shorter where it thins
  (`thin`), its colour taken from the ground under it (`blend`), within a file's `budget` of
  triangles; past the last of it the ground itself shows its colour, flowers and all. A placed kind
  takes `by` and `band` too. New; a scatter without them is as it was (`frost reference ground`).
- **A material can be on a part of a model.** `[render.materials] leaves = { light = "leaves.wgsl",
  on = ["Leaf"] }` draws each part whose own material is called that in the model's file, of a `Mesh`
  or a `Scatter`, wherever that names no `material`: a tree's leaves without its bark, with no model
  cut in two. New; a game that writes no `on` is as it was (`frost reference render`, Materials).
- **What lies far off hides what is behind it in WebGL2 too.** A page rounded a far corner's depth, so
  past some kilometres (how many hung on the lens's `near`) the ground showed through what lay on it.
  Nothing to write. In a browser without `EXT_clip_control` it is as it was.
- **A `foreach` in Fusion goes on over what it began with** when its body gives the list's or the span's
  name another one (`foreach (int x in xs) { xs = other; }`), as C#'s does. It went on over the new one,
  so a game could count wrong with nothing said, or stop at "a list changed". The same of a list, an
  array or a text whose own index or argument gives its name another (`xs[(xs = other)[0]]`,
  `xs.Add((xs = other).Count)`). Under .NET, which `frost run` uses, it was always right.
- **Queries in C# (`System.Linq`) compile under Fusion.** `Where` and `Select` over an array, a list
  or a string, with `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`,
  `ToArray`, `ToList` or a `foreach` at the end, are one loop: no enumerator and no delegate. A
  query kept in a name or handed on is still refused (docs/guide/guides/fusion.md, "Queries").
- **`foreach (Foe foe in foes)` and `Foe foe = foes[i]` load only the numbers the method uses** under
  Fusion. Counting structs of 12 numbers by one of them took 43 instructions an item and takes 10.
- **More of a C# game compiles with Fusion.** `MathF.CopySign`, `Round` by a rule or to places,
  `FusedMultiplyAdd` and the rest of `Math` whose answer every machine agrees on; patterns of any
  value (`Row(me) is >= 0 and int c`, `{ Weight: > 3 and var w }`, a tuple's items) in `is` and
  `switch`; a `ref struct` of a step's parts made with its own constructor, with structs, things and
  texts beside the parts; `Sound.Loop` and what it gives; numbers laid out by `000`, `#,##0` and `N0`,
  and a hole as wide as it says (`{score,8:N0}`); parts and ends of texts, lists and arrays
  (`name[(dot + 1)..]`, `xs[^1]`). One of these used to keep a whole game on .NET. A text cut past its
  end stops the step on the game's own line, where Fusion named a line of the engine's.
- **`Math.CopySign` of a not-a-number is one answer on every machine** (it has no sign). It was the
  processor's own under .NET. A C# game that copied such a sign may move a recorded checksum.
- **A C# game's static fields are written out for the world only when something asks.** Under Fusion
  they were written out after every step that changed one. Now a checksum, a snapshot, a save, a seek
  or the protocol has them written when it reads them, and a game nobody asks never pays for it.
  Nothing to change, and no checksum moves. Static fields that cannot be written out (more of them than
  there is memory for) no longer stop the step that made them so: the next step after something
  asked stops, and its error names the step that left them.
- **Fusion compiles every question a step asks the engine but five.** Rays, casts and overlaps, a mass,
  a joint, a car's wheels, pushes, the ground, tags, paths, a text's size, the frame's rate, scale and
  tier, the world's checksum, and meshes a script builds; a `Step(float dt)` that is lent nothing;
  properties with a `set` of their own (`view.position += step`); `new Vec3(x, y, z)` and record structs
  of a script's own. A method the game never runs no longer keeps it on .NET. Still .NET's:
  `Events.Read`, `Net.Host`, `Net.Join`, `Net.State` and `World.GetText`.
- **`frost test --exported` holds a game that ships as Fusion's machine code.** It plays the export's own
  library, again after a reset and after seeks, against the game `frost` plays, and its line names the
  scripts that ran so. It used to refuse such a game as "compiled now".

## 0.5.4

What is new since 0.5.3, in short:

- A heavy model that stands in a game many times is drawn from pictures of it where it is small
  on the screen: a forest to the horizon with no art and no key.
- `Fur` grows a coat on a model, `Swing` moves hair, ears, tails and capes after the body, `Hand`
  holds on to a thing, and a camera has a lens (`focus`, `focus_on`, `blur`).
- `[net] relay` makes a link a room for up to sixteen players, joined at any time. The own shot
  and the own view answer the hand at once, and `For` shows a thing to one player alone.
- A page shows the game while it loads, starts before its models' large pictures are here, may
  have a loading page of its own (`[web] loader`) and talks with the game (`page.say`).
- The Stage: where agents work in copies of a game, everybody's changes on one live world.
- C# compiles sooner and runs faster under Fusion, and starts at once in an agent's sandbox.
  A small game in C# alone downloads 0.1 to 0.2 MB less in a browser than with 0.5.3.
- Fixed: a 3D game was black where WebGL2 cannot blend 32-bit floats, as on many phones, and the
  first frame with more than sixteen lights ended a page.
- The engine's now, so a game's own component of the name must be renamed: `Fur`, `Swing`,
  `Hand`, `MouseLook` and `AtOnce` in a 3D game, `For` in every game. `page` is a global.

Entries:

- **A C# script may take and keep as much as it likes.** The names of the parts a script's `Step`
  takes, of the fields it writes and of those its `[State]` keeps were cut at 4,096 letters in all,
  so a very large script stopped with a `NullReferenceException`, or read and wrote memory that was
  not its own. Nothing to change.
- **The relay is in the download.** `frost relay` runs a relay for games played over the internet
  and in browsers; until now it was only in a `frost` built from source with a feature. Nothing to
  change. A build with `--no-default-features` leaves it out.
- **`frost check` names what is wrong with an atlas a clip shows.** With `order = "pingpong"` it
  stopped with an error of its own instead.
- **A name your shader declares is yours.** A material or an effect that declared a name of the
  engine's own shaders (`struct Lamps`, `fn noise`) was refused, so a new name of ours could stop a
  game that had been drawn until then. Declare any: your file reads its own by that name, the engine
  its own, and a name you do not declare is still the engine's (`thing`, `clock()`). `frost check` and
  `frost export web` now compile a material in every form a frame draws it in, under many lamps and
  far off too, and refuse at its line a binding of the shader's own or an `override` with no value
  (`E0456`): they said `no problems` of a game that its first frame refused.
- **What casts no shadow costs a still light none.** The shadow map of a lamp, a spot or the sun is
  kept while nothing in it moves, but a thing with `cast = false` that moved had it drawn again every
  frame, as did hair, a scatter's kind that casts none and sways, and ground as it came into view. Now
  only what casts into a map does. A still lamp over a floor and a crate with one such ball going by
  had one square of its six drawn again a frame, and now none (`profile.frame`'s
  `shadow_squares_drawn` and `shadow_squares_kept`). No picture and no checksum changes.
- **A 3D picture costs the card less where pixels are its cost.** What the distance pass of `ao` or
  `taa` finds hidden is not lit, and whole things are drawn without the test and the blend only fading
  or see-through ones need. A street at 1920x1080 with `ao` on an M4 Max: 3.9 to 2.9 ms of the card,
  with `msaa = 4` 5.3 to 2.9. A forest, whose cost is its triangles, is as it was. A sun with
  `cascades` is read once and not twice, but where one map fades into the next. A pixel here and
  there at an outline or an edge may differ: look at a kept picture that does and accept it again. No
  checksum changes.
- **`ssr` mirrors what stands behind a see-through thing.** Under mist, a glow, smoke or a flame a
  polished floor or water showed the sky, or nothing, where it now shows the screen (since 0.5.2, in
  a game with `[render] ssr`). No checksum moves; a kept picture of such a game may.
- **A page's own stylesheet is one under `frost play` and `frost dev --web`.** They sent a `.css`, a
  `.mjs`, a `.json` and an `.svg` beside the page as plain text, so a browser left its style out;
  most web hosts send them as what they are.
- **A game in C# compiles faster under Fusion.** More of the work is done on every core at once, and
  the C that joins a game to the engine is compiled again only when it changed, as a script's
  already was; it was compiled with every change. The code made is the same to the byte. And after
  an engine update no kept piece compiled with the older engine's headers is taken, which could
  have happened.
- **A C# loop written with `Vector128` counts less under Fusion.** `for (; i + 4 <= body.Rows; i += 4)`
  does up to four of its turns for one count and one jump: a sum over two columns costs 0.58 of what
  it did. The results are the same bits.
- **Sines and cosines in a C# loop over rows cost less than half under Fusion.** `Maths.Sin` and
  `Maths.Cos`, and `Math`'s, of a row's number. The results are the same to the last bit.
- **C# dictionaries and sets are quicker under Fusion.** A key finds its place with no division
  and seldom shares it with another: a loop of look-ups takes 0.8 of the time it did. A dictionary
  or a set holds 12 bytes more for each place it has. The order of entries and every checksum stay.
- **C# loops over rows cost less under Fusion.** One that only adds whole numbers up does eight
  times four rows a turn, and one that reads and writes its rows moves eight at once.
- **A C# dictionary costs a third less under Fusion.** A value set right after its key was looked up
  (`d.TryGetValue(key, out int had); d[key] = had + 1;`, or in the `if` of a `ContainsKey`) no longer
  looks the key up again. The results, the order of entries and every checksum stay.
- **C# starts at once in an agent's sandbox.** With its sockets closed the compiler's server can be
  neither reached nor started, and each script waited some twenty seconds for it, one after another.
  `frost` now compiles without it there, several scripts at once. And a `frost` that waits over two
  seconds for a script another one is compiling says which, once, on standard error.
- **A forest is a forest to the horizon, with no art and no key.** A model of over 4,096 triangles
  that a `Scatter` strews, or that eight things or more are drawn with, or one of over 512 with a
  million at its last level in all its places, is drawn where it is under 0.05 of the picture's
  height from pictures the cook makes of it from 64 sides: one square, lit by the scene's sun and
  sky, in its fog and its shadows, casting its own. Model and picture change places by pixels strewn
  among the leaves, so there are no rows of dots, and a kind's `far` shrinks its trees into the
  ground. `[lods] impostor = 0.05` is the size for every model, 0 none; a scatter's kind has an
  `impostor` of its own. Look at a kept picture of a game with such models and accept it again, or
  write `impostor = 0`; no checksum changes. A model that glows or is see-through in part, or whose
  material has a `vertex` or reads its part's own pictures, `uv`, `uv2.x` or a colour's alpha, has
  none unless its kind says `impostor`; `frost check` then says what is lost (`W0466`), and of a
  model no pictures can be made of (`W0471`).
- **A painted overcast sky can close its sun.** `cloud_coverage` over 1 now closes the sun, the moon
  and their shadows under a `Sky` with a `picture` too, evenly up to 2, where none is left; the
  picture and the light it gives stay. It did nothing there before, nor did `look = "overcast"` or
  `"storm"`, which are a coverage of 2: write `cloud_coverage = 1` to keep the sun. `frost check` says
  of one from 0 to 1 beside a `picture` that it does nothing (`W0458`).
- **A game's scripts can be measured with no graphics card.** `frost profile` and `frost profile
  summary` stopped with `E0201` where there is none, as in an agent's sandbox. They now play the steps
  without drawing, name what the scripts cost, and say that drawing was not measured: `verdict` is then
  `unknown`, or `over` when the steps alone break the budget, and `bound` is null.
- **The seventeenth lamp no longer stops the game.** The first time a world held more than sixteen
  point and spot lights at once, four guns fired together, the game stood still while a second set
  of its pipelines was made: half a second, and many seconds on a first start. They are now made
  once, as the game loads. And a coat of fur is lit by every lamp, where those past the sixteenth
  strongest had left it out: look at a kept picture with `Fur` among more lamps than that.
- **`profile.summary` and `frost profile` say how much hair is drawn.** `fur` has the tufts a picture
  of the world draws now and the five things with the most; the protocol's needs no graphics card.
  New; nothing else changes.
- **A comb a script names is read as it was painted.** A `Fur.comb` of 256 by 256 pixels or more
  that no scene file names was held in the graphics card's blocks and read as if those were its
  pixels, so hair grew over eyes and every which way. A coat, and a `Sky`'s light from a picture a
  script sets, are now read from the picture itself. A coat combed so looks different, as painted:
  look at a kept picture with one. A `[pictures] plain` written against it can go. No checksum changes.
- **`frame.in` with `hairs: true` says where each hair is.** The points a hair of `Fur` goes through
  in the world, how broad it is and how much it covers, bent, blown and wet as it is drawn at that
  step, with no graphics card. New; nothing else changes.
- **A scale below 0 draws a mirror image.** A thing with an odd number of scales below 0 (`sz = -1`
  for a reflection) had its two-sided parts lit from behind, its normal pictures upside down one way
  and its fur combed and lit the wrong way round. It is now lit, combed and blown as its mirror image.
  Look at a kept picture with such a thing in it and accept it again; no checksum changes.
- **Fur behind glass, plastic or water looks like fur.** Seen through a clear thing it was dark and
  dotted: the clear thing took the ambient occlusion of the hairs behind it, and hair hid the far side
  of a clear thing round it. With `ao`, every see-through surface now takes the occlusion found on
  itself alone, so one before a creased or crowded place is a little lighter there. No checksum changes.
- **A model's parts keep their own look.** Where a model has files for its levels (`NAME.lod1.glb`),
  each part was drawn with its first part's colour and blend: glass that came second was whole, a
  strap after glass was see-through. Each now has its own. No checksum changes.
- **A coat of fur is one picture each time it is drawn.** One world with a cat in it was some
  hundreds of pixels another on every drawing, so a kept picture of it could not hold. A coat's
  hairs change by a level or a few here and there: look at a kept picture with `Fur` in it and
  accept it again. No checksum changes.
- **A slow frame says whose time it was.** `profile.spikes` and `frost profile summary` say `game`,
  `collector` (Luau's garbage) or `machine`; the command plays the slow step again to tell, so a busy
  machine is not taken for the game. Luau's collector is a span of its own, `collect`, no longer part
  of the function it ran in, and `profile.summary` and `profile.steps`' totals say what each Luau
  function took itself, without what it called. Nothing to write.
- **A click online is one click, however short.** A key, a button or a tap that was down and up
  again while a machine caught up, or whose steps came too late to count, was lost in a room of a
  relay. It is now pressed with the next input that counts. No recorded checksum changes.
- **What a player presses in a room counts sooner.** As a room with several players began, a machine
  gave its inputs up to 42 steps ahead (0.7 s felt) and came back by one step in two seconds. It now
  gives them as far ahead as the line asks, at most 7 steps in the same room, and is back in two
  seconds. Nothing to write.
- **Players with windows of other shapes play one game.** A game with a `[net]` table that fills its
  screen (`[window] fit = "fill"`, the web and phone profiles') took each player's own frame, and two
  windows of other shapes parted as soon as a script or an anchored node read it. Its frame is now
  `[window] size` on every machine, its menu too, with `frame.safe()` 0, and the world is drawn on
  round it with no bars. Anchored nodes and touch controls are drawn at each screen's own edges and
  pressed there; what a script places by hand from `screen.project` or `frame.size()` stays in the
  frame, so give it an `Anchor`. A game without `[net]` fills as before. No recorded checksum changes.
- **The sky stands where the frame does on a phone.** In a 3D game kept inside a phone's safe area the
  sky was drawn as if the frame were in the screen's middle, a little off beside the notch.
- **`frost test` finds what a wrong guess leaves behind.** For a game with a `[net]` table it
  now also plays one stretch on other input, puts the game back and plays the recording: a cache in
  a `local` keyed by a thing's number (`cache[id]`), filled on the guess, survived that, two players'
  worlds parted, and nothing said so before they did. Such a game fails, with the first value that
  differs; keep the value in `state` or empty the cache in `on_restore()`. `frost test --restore`
  asks it of every game, at each checkpoint. No checksum changes.
- **A material or an effect a browser refuses no longer ends the page.** What the material is on, a
  mesh or a sprite, is drawn with the plain material, an effect is left out of the picture, and the
  game plays on; the page's console says the file once, with the line where one is known. WebGL2 has
  not all that WGSL has (`countOneBits`, `textureGather`, `ldexp`), and a page was ended by such a
  shader when it was first drawn, minutes into play maybe. `frost check` and `frost export web` now
  warn of the common ones at your line (`W0470`). Nothing to write.
- **The first press in a page holds nothing.** The browser's sound is opened as the page loads; the
  first key, click or touch did it before, and the frame waited 70 ms for it. It still makes no sound
  until then. Nothing to write.
- **A 3D page is there sooner.** A page made every shader its game could need before its first
  picture; it makes those the picture draws with, and the others one a frame while the game plays. A
  coat of fur grows under the "Made with Coldwave" splash, and one not whole when it ends is not drawn
  until it is, as in play. A large 3D game with a splash showed it after 2.0 s (WebGPU, 3.4 before)
  and 2.5 s (WebGL2, 4.3 to 4.6). Nothing to write; no picture and
  no checksum moves.
- **The cook cache has a limit.** `FROST_CACHE`, or the system's folder for caches, kept every
  picture and model ever cooked. Over 20 GB it now lets go of what was used longest ago, but of
  nothing used within a day, nor of what lay unused for less long than it had been in use: a game
  larger than that is not cooked again as long as you work on it. `frost doctor` says the size and
  the limit. Nothing to write; the folder may still be emptied by hand at any time.
- **A page plays smoothly while the rest of it arrives.** A frame takes what was fetched in for a few
  milliseconds, one model at most; a lighter model (`cat.lod1.glb`) is drawn once its pictures are
  on the card, which go there one a frame; and a picture that arrives has only what is painted with
  it painted again. A WebGL2 page also shows its first picture sooner (a large 3D game 2.8 s, 3.45
  before) for 93 kB more. A WebGPU page gives the card's memory of a picture back that it had kept.
  Nothing to write; no picture and no checksum moves.
- **The export's line counts what a page fetches.** `frost export web` into a folder an earlier
  export was made in (loose files there, packs now) added what lay there to the first download.
  Only the line was wrong: no page fetched them. They are left where they are, so give the folder
  to a host only when it was new, or empty it first.
- **A coat of fur no longer holds a frame.** A game that is played grows it a few milliseconds a
  frame, the nearest thing's first; an export grows those its recorded run shows before they are
  seen (`frost export --verbose` says how many), so play every furred thing once in it. One the
  run never shows is bare for the first frames it is seen. A picture that is read back
  (`--shot`, a kept picture) waits for its coats as before, and no coat is another. A `comb`
  picture saved while the game runs is now combed by at once.
- **Entering a room keeps what the game has loaded.** An exported 3D game that enters a room or is
  reset reads no model, decodes no picture, compiles no script and puts nothing on the graphics card
  twice: what the menu had is there in the first frame. Nothing to write; no picture and no checksum
  moves.
- **A game with many scripts loads faster.** A library is compiled once for all the scripts that
  take it in, where each `library(...)` compiled it again. Each still gets a table of its own.
- **`frost check --costs` says what a page waits for.** Under the largest files it now says how
  much of the game must arrive before the first picture and the five files that are the most of
  that; the rest comes while the game plays. `--json` has it as `first`, for the game and for
  each file.
- **A page says what a browser refuses to draw.** WebGPU drops a wrong frame in silence; the
  console now names the reason, each once and five at most, and says when the browser takes the
  graphics device away.
- **`taa` and `bright` read only numbers.** A colour that is not a number, or without end, counts
  as 0 or as 60000, so one such pixel cannot stay from frame to frame or fill the glow. A game's
  own effect can read the same way with `one_finite(px)`. No picture made of numbers changes.
- **A page stays lit when more than sixteen lights come on.** In a 3D game whose sun casts a
  shadow, the first frame with more than sixteen lights turned a WebGPU page black for as long as
  it played, and elsewhere left the sun's shadow where it was. Nothing to write; no checksum changes.
- **A frame that shows a second pass of meshes alone no longer stops the program.** With
  `[render] ssr` it did, at the first thing drawn, when no pass read the first one's target: such a
  pass is now drawn without reflections. Nothing else changes.
- **A page's light models travel without their clips.** `cat.lod1.glb` beside `cat.glb` had the
  whole of its animations again, which nothing plays: a pose plays the near model's. A game with
  seven rigged animals of two levels each sends 2.2 MB less with gzip. Export again; no picture
  and no checksum moves. A light model a `Mesh` names itself keeps its clips.
- **A 3D game is no longer black where WebGL2 cannot blend 32-bit floats**, as on many
  iPhones and Android phones whose browser has no WebGPU. A scene under a physical sky was
  black there, a rigged model was not drawn, and a 2D light with shadows gave no light, and
  nothing said so. Export the game again; nothing else to do.
- **`taa` follows what moves by itself.** A thing a script moves, a posed mesh, an instanced or
  swinging one and fur are found again where they were a frame before, so they are smoothed as
  still things are and leave no ghosts; what one uncovers shows the new frame at once. Pictures
  of a moving thing in a game with `[render] taa` change, no checksum does; there is nothing to
  write, and a game without `taa` is as it was.
- **A pass can rest: `Pass.on`.** `Pass = { of = "mirrored", on = false }` on a thing, set by a
  script when it likes, and the flat mirror (or a pass of `[render]` that draws meshes or layers)
  draws nothing until it is `true` again; what reads its target finds it cleared. A game whose
  scene has a `Pass` that names a drawing pass and gives it no numbers is no longer warned of it
  (`W0457`). Left out, `on` is `true` and every picture and checksum is as it was.
- **A shader a browser would refuse is refused as the game loads** (`E0456`, at its file and line),
  where it drew natively and left a grey page: operators WGSL gives no order between (`a * b ^ c`,
  `p && q || r`, `a >> 1u + b`, `a < b == c`). Put the brackets the message names; the picture is
  the same. What a WebGPU browser refuses beside that is now said on the page's console, at the
  game's own file and line.
- **A camera has a lens: `Camera.focus`, `focus_on` and `blur`.** In 3D `focus = 3, blur = 0.01`
  keeps what is 3 metres ahead sharp and blurs what is nearer or farther; `focus_on = "hero"`
  follows a thing by its name. `blur` is a share of the picture's height, so it looks the same at
  every size. Left out they are 0: every game keeps its pipelines, pictures and checksums. A
  `blur` with nothing in focus is `W0468`.
- **A web page shows the game while it loads.** `frost export web` draws the game's first
  picture small and soft (`still.jpg`, under 60 KB) and the page shows it under the title and
  a hairline until the real one stands. `[web] loader = "none"` shows nothing, as before.
- **A loading page of your own.** `[web] loader = "web/loading.html"` puts your HTML there,
  told how far the page is in CSS (`--loaded`) or by an event (`frost reference export`;
  `docs/examples/lanterns` has one).
- **`frost check` says when a model's level is never read** (`W0469`): `gun-far.glb` or
  `gun.lod3.glb` beside `gun.glb`. A model's levels are `gun.lod1.glb` and `gun.lod2.glb`.
- **`frost export` names the ten heaviest files**, with what pictures each model holds, and
  what would make them smaller; so does `frost check --costs`.
- **A link is a room.** `[net] relay = "wss://HOST"` and `relay_key` name the project's own
  relay, and the same game then plays in browsers, on desktops and on phones in one room:
  `net.host()` makes it, `net.state().room` is its code, `net.join("K7MX2Q")` takes a seat,
  `net.join()` finds one, and a page's address `.../#K7MX2Q` is `net.state().invited`. Such a
  project needs an `id`. A game that names no relay is as it was, and its page ships none of
  this (`frost reference project`, docs/guide/guides/relay.md).
- **Whoever opens the link is in, at any time.** With a relay a seat nobody has can be taken
  while the game runs (`begin_with = 1`: the game begins at once, its bots in the other
  seats), and is free again when its person leaves (`fixtures/duel/bots.toml`). A desktop
  program that names no room is put only in one at most four seconds old.
- **A mouse turns as far as the hand went, however late the net is.** When a player's input came
  too late, a relay's room took the step before it again: right for a key, twice the way for a
  mouse. Motion (`MouseDeltaX`, `MouseWheel` and the like) now counts as none there, and what was
  lost is added to that player's next input. Nothing to write. The relay must be of the same version.
- **The way to a button is no look.** What the mouse moved while a room was joined, the others were
  waited for or a scene loaded came with the first step after, so a round could begin with the eyes
  on the floor. Motion now waits a quarter of a second for its step at most, and none made before a
  player's first step in a room counts; offline games too. A drag, with a button of the mouse down,
  waits however long the frame is.
- **A picture that turns with the hand over the net.** `MouseLook` on a camera says how the
  script turns it by its player's look, and the picture shows a look at once, while its input
  still waits for its step (`docs/multiplayer.md`; `fixtures/mouselook`). It is a name of the
  engine's now: a component of your own called so needs another.
- **The own shot is seen and heard with the press.** Over the net a shot waits for its step.
  `AtOnce` on its flash says which press shows it and whether one would fire now, and the player
  sees the flash and hears the sound at once, one time (`docs/multiplayer.md`; `fixtures/atonce`).
  The shot, the world and what others see stay as they are. A name of the engine's now, too.
- **A mouse turns as far in a game played over the net as in one played alone.** On a screen
  faster than 60 frames a second part of the pointer's way was lost with every step. Nothing to
  write.
- **Asking for many joints of one thing costs little more than asking for one.** `bone(thing, name)`
  worked out the thing's whole pose at every call. What does not change between two calls (the
  clips, the layers, the `Bone`s) is now kept until one of them is written, and the arms are bent
  only for a joint they move. The same places to the last bit. Nothing to write.
- **A room of many players costs a machine less.** Playing on ahead of the others' inputs keeps
  fewer moments of the game (up to eight a frame with eight players, now two to four), a shipped
  game's window sums the world only where checksums are compared, and what a scene names is
  looked for in the newest step alone. A fight of eight in a page: 41 ms a frame before, 29 now. No
  checksum changes.
- **A copy of a game is half the work**: a snapshot, a copy an agent plays, a moment kept for a
  rollback. Names, text and what the parts are is one memory with the game's until one of the
  two writes it (0.41 ms before in a 3D game of 700 things in a page, 0.19 now).
- **A machine too slow for a game through a relay stays in time.** Far from the relay a frame may
  play eight steps again. Where that takes over a third of a frame, the player's own input is given
  up to six steps further ahead, by itself, and that ends seconds after the others stand still
  (`docs/multiplayer.md`; `net.delay` in `frost.timings()`). No key, no checksum changes.
- **With a relay nobody waits for a slow player.** An input that comes `[net] late_ms` (100)
  after the others' counts as what that player held last, for them too; after two seconds of
  that the seat is nobody's until they are back (`input.person`). Peer to peer waits as before.
- **A room lives through a hole in the line of whoever was ahead.** The others were then behind
  what the relay had already ruled late, and its sum went under nothing: a built `frost relay`
  ruled nobody late in that room again, a debug one closed the room (`E0549`).
- **Your keys go on counting when somebody comes in.** A player who fell a tenth of a second
  behind a newcomer had every input ruled late for up to a second and a half; now it is a step
  or none as a rule, and under a quarter of a second in the worst of 736 joins
  (docs/multiplayer.md).
- **Sixteen players in a relay's room**, where it was eight: `[input] players = 16` with
  `[net] relay`. A 3D game of 24 runners stays at 60 frames a second in a page, 5 ms a frame,
  and takes 60 MB an hour of its line (docs/multiplayer.md, "More than eight";
  `fixtures/sixteen`). Peers without a relay stay at eight (`E0544` says so).
- **A player far away keeps up in a room with many actions a step.** The relay sent older steps
  again before new ones, and where they filled its datagram nothing new came.
- **More than 32 actions with `[net] relay` is refused as the game loads** (`E0588`), so by
  `frost check` and an export, and a refusal of `net.host()` or `net.join()` is printed in
  whole, once, in the terminal or the page's console.
- **What a late joiner recorded begins where they came in**: `input.history` has nobody's
  input before it. A match of ten minutes was megabytes to join by it, and refused (`E0568`).
- **`frost relay` takes browsers.** `FROST_RELAY_WEB` opens a WebSocket port beside the UDP one,
  off until it is named; TLS ends at a proxy in front of it.
- **A relay's connect token says what a player owns.** Version 2: `user`, item numbers, one
  room or any, under HMAC-SHA256 (docs/guide/guides/relay.md has the bytes and three tokens
  to hold a signer to). One of version 1 is refused (`E0585`): write the token key again with
  `frost relay --token-key` and sign with it. `frost relay token` takes `--own 1,7` and no
  `--create`. An open relay checks a token too when one is brought.
- **What one player sends can close one room at most.** Should `frost relay` fail on a
  datagram, that room's players are told (`E0549`), the log names the room, and every other
  room plays on.
- **A game and the web page it runs in can talk.** `page.say("won", { score = 3 })` is heard by
  `frost.on("won", ...)` in the page's script, and `frost.say("colour", { hue: 3 })` by
  `events("page")`: recorded input, the same step on every machine through a relay. A connect
  token said so (`frost.say("token", HEX)`) tells every seat what its player owns. `page` is a
  global now: a script's own global of that name hides it. A game that uses neither ships none
  of it (docs/web-page.md, `fixtures/page`).
- **The page has a script of the game's own: `[web] script = "page.js"`.** A module every export
  copies, with what it imports from the project, and links once after the engine's; a file that
  is not there is refused at its line (`E0616`). Nothing is written into `index.html` by hand.
- **A tap in the game buys, and the player comes back to the same room with it on.** `frost add
  shop` writes the page's side, `shop/game.js`, and names it in the project file
  (`shop/README.md`, "A shop in the game itself"); `node shop/local.mjs FOLDER` plays an exported
  game with its shop on this computer, with pretend money (`PORT`; `TOKEN_KEY`, the key the relay
  reads passes with).
- **Players of a network game need one engine version.** The wire is version 5, and the check
  that two machines play one game counts the engine's version with the game's files: a 0.5.3
  program is refused (`E0570`, or `E0541` for other files) by one of this version, and the
  other way round. An exported project says what it was made from in a line of its own,
  `made_from`, which `frost export` writes and nobody else does.
- **Each player looks through a camera of their own.** In a game for several players
  `For = { player = 1 }` on a camera, a HUD, a light or any other thing shows it, and what is
  under it, to player 1 alone, and `For = { except = 1 }` to everyone else. Every machine still
  holds and steps all of them, so the checksums agree; a program with peers shows the player
  it plays, and one alone player 0 (`--player N` for another; `player` in the protocol's
  `frame.` commands). `For` is the engine's in every
  game: a game's own component of that name must be renamed. A game that names no `For` draws
  as it did, and no checksum moves (`frost reference For`). A player's keys and pointer use the
  buttons `For` them, with a focus of their own.
- **Everyone online plays with player 0's keys.** Over a network a player the project binds
  nothing to (no key, pointer or finger) has player 0's bindings at their own machine, where
  they had none. A player with bindings of their own keeps them. The mouse at each machine is
  held when the game asks for the player it plays (`input.capture(p, true)`), and
  `input.captured(p)`, which read false online, says of every player whether theirs is held.
- **A game's own bot plays a seat nobody has.** `input.person(player)` (`Input.Person` in C#)
  is false for an online seat no one has taken, or whose person went, and true the step
  somebody sits there; every machine reads the same, so each plays the same bot. Alone it is
  true for player 0 and each player the project binds a key, a finger or the pointer to. A
  recording writes `player = { .., person = .. }` only where that was not so
  (`fixtures/duel/bots.toml`).
- **A script knows when a step is sure.** `net.window()` (`Net.Window()` in C#) is the
  project's `[net] window`: after that many steps nothing is taken back, so what must be said
  once on a screen (a shout, a banner) is said then. The networking guide shows how.
- **A page never pauses a game played with others.** Its window left, or its tab opened
  behind, the page lets the keys go and says "Click to play"; the first key after coming back
  is the game's, where the pause's panel took them all. A key held as a match begins counts.
- **A long match over a network costs what a short one does.** Every step of one kept a copy
  of all the input so far: with a mouse that looks, 540 µs a step ten minutes in, and as much
  again for each step played again. Now it is under 25 µs at the start and ten minutes in.
- **A sound or a buzz for one player.** `sound.play("hit.wav", { player = 1 })`, `sound.loop`
  and `haptic.play` with `player` are heard or felt by that player alone (`player: 1` in C#),
  and a sound played `at` a thing is heard from the camera of the player the program shows
  (`frost reference sound`).
- **An animal has fur: `Fur` beside a `Mesh`.** Thousands of fine strands on a model of a 3D
  game, a `.glb` or a `.shape.toml`: bent by its joints, coloured by its own picture, combed
  by a picture (`comb`) or away from the nose, laid flat and dark by `wet`, which a script
  writes as rain falls (`frost reference hair`, `fixtures/fur`). `Fur` is the engine's now, in
  a 3D game whose texts name it: a game's own `Fur` must be renamed. No other game changes.
- **A page plays as fast from a host that compresses nothing**, and needs fewer files. Its packs
  are gzipped by the export and under 24 MB each (a larger one lies in pieces, `game.2.pack`),
  what it fetches while the game plays is in packs too (`later.1.pack` on), and the player lies
  gzipped beside itself (a host that refuses the `.gz` sends the plain one, and the console
  says so). That game for many players is 19 files where it was 82, and from such a host its first
  picture stands after 5.5 s where it took 17.6 (20 Mbit/s, 40 ms). `game/art/far.png` and its like
  are no files of the folder any more: `--files loose` writes them. **A page now needs Firefox
  113** where it needed 100 (Chrome and Safari as before). Export again.
- **A JPEG travels as the JPEG it is.** An export wrote a sprite's or a model's JPEG as the
  PNG of its pixels, five to nine times as large, because a player read PNG only. It now ships
  the file, and the player reads it with the reader the tools have, to the same pixels, level
  for level: no picture and no checksum moves. Inside a model for the web and phones too (a
  desktop export keeps such a picture ready to draw, as before), but for one over 2048 pixels
  on a side, which is halved there and is still a PNG. `fixtures/viewmodel`, a pistol with
  three JPEGs, is a page of 3.5 MB where it was 7.4, and its first picture stands after
  1.9 s where it took 3.5 (20 Mbit/s, 40 ms). The reader is 43 KB of a page with gzip, and
  only a game that ships a JPEG has it. With `[pictures] models = "small"` blocks are shipped
  where they pass, and what does not pass them is now the JPEG. Nothing to write; export
  again.
- **A page fetches its player beside the game's files**, not after them, and the files that
  can wait only once the player is here. The first picture stands some 0.1 s sooner
  (20 Mbit/s, 40 ms: a 0.7 MB page after 0.46 s where it took 0.54, one of 6.7 MB after 3.33 s
  where it took 3.43). A game of 80 MB gains nothing that can be measured: its own files fill
  the line either way. Nothing to write; export again.
- **A hand holds on to a thing: `Hand` in 3D.** `Hand = { of = "cook", joint = "hand_l", to = "tray",
  x = 0.2 }`, a thing a hand, bends the whole arm so the hand lies on that point of the tray, in the
  same step however late a script places it; `weight = 0` lets go, eased. It takes the place of a
  script that works out a `Bone` for a wrist, which pulls the skin between the two apart
  (`frost reference Hand`, `fixtures/hands`). `Hand` is the engine's now in a 3D game whose texts
  name it: a game's own `Hand` must be renamed (`E0528`). No other game changes.
- **A 2D game may have a `Layer` of its own**; a thing with one was refused (`E0574`).
- **Hair, ears, tails, capes and bellies swing by themselves: `Swing` beside a posed `Mesh`.**
  One line names the joints where chains begin (`Swing = { joints = "ear.l, ear.r" }`), and what
  hangs from them lags behind the body, swings past, settles, lifts in a fall and blows in the
  scene's `Wind`; `cloth` makes chains one sheet, `hold` keeps them out of the body
  (`frost reference Swing`, `fixtures/swing`). It is the picture's alone: no checksum moves and
  no script reads it. `Swing` is the engine's now in a 3D game whose texts name it: a game's
  own `Swing` must be renamed (`E0528`). No other game changes.
- **A 3D game's page starts before its models' pictures are here.** Each picture inside a model
  over 32 KB with gzip is a file of its own now (`art/cat.glb.0.vtex`): the model is drawn at once
  with it at 64 pixels, and sharpens a level at a time as the file arrives, while the game
  plays. So do levels of detail (`cat.lod1.glb`): the finer model is drawn until they are here.
  A game for many players starts on 16.4 MB of its 49, after 10 s where it took 23 to 29
  (20 Mbit/s, 40 ms); one of 6.7 MB after 1.6 s where it took 3.7. The world is the same step
  for step whatever arrives when, no recording moves, and a held step (`?hold=N`) is the same picture
  as before. Shapes still come first. Nothing to write; export again.
- Fixed, in the picture alone: a `fade` a script asked for on a thing that something hangs
  from by a joint (a hat, a tool) showed the new clip whole for one picture and then the old
  one fading. The fade is drawn from the step it is asked in, and in a window evenly between
  two steps. No checksum moves; what a script reads of the pose is as it was.
- **The browser reads a model's JPEG** that arrives while the game plays, off the page's own
  thread, where the player draws with WebGPU: 8 of 1,154 frames over 50 ms where 18 of 1,082 were.
  Its colours are ours to within a few levels in 255; a browser that turns them by the file's
  profile is found out, and the engine reads the file as before. Nothing to write.
- **A page loads a game that fills its screen once**, in the screen's shape, where it loaded
  it in the project's frame and then again: scripts run their top once, models are read once.
- **A 3D model's shape is a little over half the download it was**, every bit of it the same:
  each number is kept beside its neighbours', a place that several corners share once, and
  tangents and outline seams are worked out as the model is read. The 50 models of that game are
  6.8 MB with gzip where they were 12.4. A picture inside a model that no material shows is left
  out. No recording and no picture moves; the first load cooks every model again.

- **`frost run --frames` shows a game with `taa` as a player sees it.** Frames of steps in a
  row now each keep what the one before left (`taa`'s picture, live light); before, every one
  was a still, with edges `taa` had not smoothed. A `--shot`, and frames with `--every 2` or
  more, are stills as before. No checksum and no kept picture changes.
- **The Stage: every copy's changes on one live world at once.** Where agents work in copies
  of the game (`copy.make`), any of them, and you, may name `copy: "stage"` on a command that
  reads or plays: each copy's saves are on it at the next ask, merged by field and by function,
  and its game goes on from where it stood. `copy.stage` says who changed what, what waits and
  why, and where two copies changed one place. Nothing lands by it: `copy.land` is as it was.
  See `docs/party.md`. The name "stage" is taken: `copy.make {name: "stage"}` is refused (`E0476`),
  and a copy of that name made before is to be landed or dropped first. No checksum moves.
- **A copy that follows the Stage.** `copy.make {follow: true}` makes a copy whose folder and
  running game show what the Stage shows: the other copies' changes come in before each command
  sent to it, in the things its hand made too, and of one field the later change shows. Its test
  and its landing hold its own changes alone. A file saved whole from a text read long before
  takes nothing of the others' back: what it would have is kept, and `copy.events` says so
  (`kept`; `over` when another's later change went over this copy's), and how to insist. A copy
  made without `follow` is as it was.

## 0.5.3

A patch of 0.5.2. Every recording 0.5.2 made plays to the same checksum, but one of a game
with a `Foot` the body left behind in a turn, which now steps (below). What is new, in short:

- `frost playtest` (`game_playtest` for an agent) plays the game with its own pilot and
  answers won, lost or stuck, and where (`frost reference playtest`).
- A model written as text: `NAME.shape.toml`, cooked to the model a `.glb` becomes
  (`frost reference shapes`).
- `haptic.play` buzzes in the player's hand, in six kinds, on an iPhone, on Android and in
  Chrome there; and a guide to game feel.
- A model plays a library's clips, fitted to its own body as it is cooked, and a foot the
  body leaves behind steps after it.
- `Decal` marks the ground and `Ribbon` follows a blade or a bolt. A material reads where
  its thing stands, and a scatter's kind is drawn with one.
- Outdoors: flowers in drifts, soft blades, a painted ground tinted in patches and read
  wide from afar, soft clouds, the air of a larger world, leaves that keep their cover.
- A big world's pictures come by level: with a view key in `[stream]`, each is on the
  device only as fine as the frame reads it. A mesh with a material is left out of the
  views it is out of, and `[lods] shadows` draws a scatter in a shadow map by its size there.
- Fixed: beside a flat mirror or `ssr`, a mesh whose material has pictures of its own was
  not drawn, and a painted ground was drawn in the wrong colours.
- Fixed: `frost update` removed whatever stood where it keeps the frost it replaces
  (`.coldwave.before`), a folder of your own too, and lost a part kept on another disk. It
  now changes nothing and says so, and leaves the old part where it is.
- The engine's now in a 3D game, so a game's own component of the name must be renamed:
  `Flowers`, `Blades`, `Decal`, `Ribbon` (each below).

Entries:

- **`frost dev` warms the C# compiler again.** Since 0.5.0 the compiles that ready it for the
  first save of a C# game failed ("warming the C# compiler with ... failed, so the first
  saves may be slower" on standard error), for they were not of a library the engine's shows
  its insides to. They are now. Nothing to write; no checksum moves.
- **`frost check` names a word a field does not know.** A field with a fixed set of words
  (`Mesh.blend`, `Light.kind`, `Shape.kind`, `Stack.dir`, `Tween.ease` and the others) took
  any other in silence and drew or did something else: `Mesh.blend = "alpha"` was solid. The
  check now warns (`W0428`), with the nearest word and the whole set; a game that loads still
  loads, and no checksum moves. `W1212`, which said it of a 2D light's `kind` alone, is gone.
- **A game buzzes in the player's hand: `haptic.play("medium")`** (`Haptic.Play` in C#),
  with six kinds: `"light"`, `"medium"`, `"heavy"`, `"success"`, `"warning"`, `"error"`.
  An iPhone app plays the system's own feedback of each name and an Android app its nearest,
  and neither where the person turned haptics off. On a page Chrome on Android vibrates for a
  short time of the engine's own; what the phone's settings do to that has not been shown, so
  offer `haptic.on(false)` there, the switch for a settings screen. Of several in one step the
  strongest is felt. A computer has nothing to buzz with: `frost dev` prints a line for each.
  Output as sound is: no checksum moves, and no existing game changes; a game that adds a call
  and records its scripts' `work` writes it again with `frost test --write`. A headless run
  counts them (`haptics: 14 (light 9, medium 4, success 1)`), and `audio.requests` lists them
  among the sounds. Shown so far: all six asked of an iPhone simulator (iOS 27.2), which
  returns from each and cannot buzz, of the Android emulator, whose system lists each
  vibration, and of Chrome on a computer, once its page was touched. No hand has felt them on
  a real phone yet: `fixtures/haptics` has all six under buttons, and its project file the
  command that plays it on an iPhone and on an Android phone. `frost reference haptic.play`.
- **A guide to game feel** (`docs/guide/guides/game-feel.md`): a shake, a held step, a
  squash, sparks, a sound that climbs and a buzz, in one function of a small game
  (`docs/examples/keep-up`). Every call but the buzz was there before.
- **Whether a game can still be won, in one ask: `[playtest]` and `frost playtest`.** The
  project file says what winning, losing and getting on are, and names a pilot: a Luau
  script, for a game in C# too, that reads the game from beside it and holds its inputs.
  `frost playtest` (`game.playtest`, MCP's `game_playtest`) has it play the game from its
  start and answers won, lost, stuck, out of steps or failed, at which step, with what
  changed last and a picture. What the pilot held is kept as a recording that plays again
  with no pilot, to the same checksum. `frost check` holds the table and the pilot to the
  game (`E0613`, `E0614`), and an export has neither. The `shooter` template has both. No
  checksum moves. `frost reference playtest`.
- **`game.playtest` answers with the step the play ended at as `step`**, which was `played`.
  `step` had been where the game served stands: read `game.info`'s for that. The error of a
  step that failed is in its item's `said` (`message` is gone), one ask takes at most 8
  `goals`, and a game with a `[playtest]` is played by it, to its first failed step.
- **A goal may name a thing of a later scene** (`until` of `game.step` and `game.try`,
  `goals` of `game.playtest`): `{field = "Foe.hp", op = "<=", value = 0, entity = "boss"}`
  is taken from the first scene on, and is looked at once the boss is there. It was refused with
  `E0414`, as a name no scene has still is.
- **An effect of yours can read how far away a surface is.** Name `distance` last in the pass's
  `read` (`["scene", "distance"]`) and `ahead_at(under_two(at))` is the metres to the surface at
  a pixel. With `ao`, `taa` or an `Outline` the engine draws those distances already; else it
  draws the meshes once more for it. See-through things and specks are not in them. A game with
  a target of its own named `distance` reads its own, and an effect with a function of its own
  named `ahead_at` keeps it.
- **Specks can be lit: `Emitter.lit`.** In 3D a speck shines by itself, so rain or smoke was as
  bright in the dark as under a lamp. With `lit = 1` it shows the light that reaches it, from
  the sky, the sun and the view's 16 strongest lamps, with no shadows. Left out it is 0: every
  speck, picture and checksum is as before.
- **Lamps light the fog: `Light.fog`.** A point or a spot light with `fog = 1` lights the fog
  it stands in, the Sky's (`Sky.fog`) or a `Fog`'s: a glow round a street lamp, a beam under a
  spot, as much light as fog that thick really sends on (3: three times it). It is worked out
  along each pixel's ray, with no noise and nothing to settle, before surfaces, see-through
  things, specks and the sky: one picture in a still, a film and both browsers. It ends at the
  surface seen and at no other wall, so a lamp in a hut lights the fog outside its walls:
  keep its `range` to the room. `frost check` says of a lamp with no fog to light (`W0467`),
  and `frame.at` each lamp's share of a pixel (`fog_light`). Left out it is 0, none: a game
  that does not ask keeps its pipelines, its pictures and its checksums.
- **No light under a thin wall's foot with `[render.baked] visibility`.** Where a floor or a
  ceiling met a wall thinner than `spacing`, a strip of the lit side's light up to ten
  centimetres wide showed on the dark side. A probe now keeps the face it sees each way, not
  how far off it is on average, and the dark side is dark up to the wall. The grid that ships
  takes 512 bytes a probe for it, 256 before: a house of 12 by 6 by 10 metres is 1,792 probes
  at a `spacing` of 0.75 (0.9 MB) and 5,760 at 0.5 (2.9 MB). Such a game bakes again by
  itself at its next load and is drawn a little differently: look at its shots and accept
  them. A `SCENE.baked` exported before is refused (`E0484`): run `frost export` again. No
  checksum moves, and a game without `visibility` keeps its look and its bytes.
- **An overcast sky is overcast: the looks `overcast` and `storm` are closed, and
  `Sky.cloud_coverage` goes to 2.** Over 1 the low clouds close over the whole sky, and at 2 no
  sun, moon, star or shadow is left: a grey sky, brightest overhead, and things in its light
  alone, from below only by what the ground gives back (`albedo`). The horizon, the haze and
  the fog are the same grey, so land fades into the sky with no seam. `cloud_density` says how
  dark the day is, and an evening dims slowly enough to see a street by. The two looks drew a
  dark blue sky with the sun shining through; they now start at a coverage of 2, `overcast`
  with a `cloud_density` of 0.5 (it was 1.6) and `storm` of 1.5 (3.5). For the sky they had,
  write `cloud_coverage = 1, cloud_density = 1.6` beside `overcast`, and `cloud_coverage = 0.95,
  cloud_density = 3.5` beside `storm`. A number over 1 was held at 1 before: a game that wrote
  one keeps its sky by writing 1. No checksum moves.
- **A lamp inside its bulb keeps its bounced light.** What stands nearer a point or spot
  light than a hundredth of its range (6 cm of 6 m), where its drawn shadow begins, shades
  none of the light it bounces, in a bake and in live light, on the card and on the
  processor. Before, only what was within 4 mm was left out, so a glass ball round a lamp
  let its light onto the walls and kept in all that came back off them. A game with
  `[render.baked]` whose lamps have something drawn round them is lit brighter, and is
  baked again at its next load: look at its shots and accept them. To keep such a lamp's
  bounced light in, stand the shade farther off than that. No checksum moves. And with
  live light `frame.at` answers from the light the picture shows, not from the bake it
  started at.
- **A model written as text: `NAME.shape.toml`.** Named parts of solids (box, sphere,
  capsule, cylinder, cone, torus, wedge, lathe, extrude, tube), each placed, turned and
  rounded, joined by union, smooth blend, cut or intersect, mirrored, repeated in a line or
  a ring, tapered, twisted, bent or hollowed, painted by colour or material, bound to named
  bones with sockets. The engine cooks it to the model a `.glb` becomes: `Mesh`, `Pose`,
  `Bone`, `Parent.joint`, colliders, rig files, levels of detail, film and export take it
  as they take any model. `frost cook FILE.shape.toml --stills OUT.png` says what it became
  and draws it from four sides with no game; `assets.picture` takes `views` for the same in
  a served game (its `yaw` and `pitch` are now left out when `views` is given, and its
  answer has `triangles` and `views`, each with its own `view` and `bones`). `E0610`,
  `E0611`, `E0612` for a shape that is wrong. No existing game changes: no checksum or
  picture moves. A script's mesh may no longer be called a name ending `.shape.toml`.
  `frost reference shapes`.
- **A mesh drawn with a material is left out of the views it is out of.** It was drawn
  into the picture and every shadow map wherever it stood, because a material's `vertex`
  may move it. One whose material has no `vertex` is now left out as any other mesh is
  (nothing to write, the same picture); for one with a `vertex`, `[render.materials]`
  takes `reach`, the metres that function moves a point at most, and its meshes (a
  scatter's too) are then left out of what they are that far out of (`stress/woods`,
  125,000 trees that lean in the wind: 42.8 to 28.6 ms of the card a frame at 1080p;
  `frost bench --draw`, release `frost`, an Apple M4 Max at a load of 25 to 65, medians of
  three). Too small a `reach` cuts a mesh off at the picture's edge: give the most the
  function can add (`frost reference project`).
- **`[lods] shadows = true`: a shadow map draws a scatter's models by their size in it.**
  Each of the sun's shadow maps then draws a scatter's place at the level its height as a
  part of that map's asks for, by `[lods] sizes`, where it drew the picture's level: a
  tree beside the eye is its lowest level in a far cascade. Fewer triangles are cast (in
  `stress/woods` the card's time in the sun's maps fell from 1.05 to 0.39 ms a frame) for
  more draws on the processor (211,000 to 269,000 there, 37 to 53 ms; measured as above):
  for a game the card bounds. A shadow's edge is that level's, so a shot may differ. Left
  out, nothing changes, and no checksum moves either way (`frost reference project`).
- **A model's pictures can come by level: `[stream]` has a view ring.** With any of
  `reach`, `keep`, `ahead`, `memory`, `device` or `first` in `[stream]`, a picture a model
  is painted with is on the graphics device only as fine as the frame reads it and as
  `device` has room for (its levels of 128 pixels and smaller always), and finer levels
  arrive behind the frames of a played game. A picture beside a model (`uri` in a glTF) is
  then cooked with every level, which it did not have: far surfaces no longer shimmer, and
  a shot of such a game is another picture than without the keys. Always whole: a picture a
  sprite or a sky reads too, one whose levels keep a cut-out's cover, and in a web or phone
  export a PNG or JPEG inside its model, which `device` is not charged for. No checksum
  moves, and a game with none of the keys draws what it drew. `[stream]` no longer needs
  `folder`, `cells` and `size` when it gives only view keys. `E0597`, `E0598`, `W0465`;
  `stream.read` has `view`, `stream.await` is new, `profile.spikes` has the cause
  `loading` (`frost reference project`).
- **A foot the body leaves behind steps after it** (Animation, `Foot`). A held foot the
  body left `hold` behind while the clips still held it down was let go and held again at
  once where it lagged, so in a turn on the spot it was dragged along the ground. It now
  steps: lifted (a quarter of `hold` at most), it comes back to where the clips put it and
  stands again there. For feet to stand in a fast turn at all, give them a `still` over the
  speed the turn carries them at (3.7 for 420 degrees a second, half a metre out). No
  recorded fixture moves; a game whose feet were left behind sees them step. `Foot.stepping`
  is new, written by the engine.
- **A model plays a library's clips, fitted to its own body as it is cooked.**
  `art/guard.rig.toml` beside `art/guard.glb` with `clips = "library.glb"` gives the model
  every clip of the library it has none of: joints paired by role (guessed from Mixamo,
  Unreal, Rigify, VRM and KayKit names and the tree, or said in the file), other rest
  poses and proportions allowed, humanoids and quadrupeds, the feet placed by the legs'
  lengths and `Gait` and blends pacing such clips by them. `E0609` for a rig file that is
  wrong, `W0464` for roles the model lacks. No game without a rig file changes: no
  checksum or picture moves, and every model is cooked once more (the `model` importer is
  15). `frost reference animation`.
- **Flowers in the grass, soft blades, a tinted ground.** `Flowers = { colors = "0xd8362a
  0xf4f1e4", drifts = "9 14", density = 12 }` beside a `Grass` grows kinds of flowers among
  its blades, each in drifts of its own; `Blades = { soft = 0.7, through = 0.5 }` lights
  the blades softly, holds a far field's cover and sinks its far edge into the ground; a
  painted ground's `tints = [[r, g, b], [r, g, b]]` colours it and its grass in patches
  (`frost reference ground`; `fixtures/meadow/flowers.toml`). A scatter's kind takes
  `drift = 20` to stand in drifts. None asked for: every picture, cooked file and checksum
  as before. `Flowers` and `Blades` are declared in every 3D game: a game's own component
  named `Flowers` or `Blades` must be renamed.
- **A masked material may keep its leaves' cover with distance.** A glTF material with
  `"alphaMode": "MASK"` and `"extras": {"coverage": true}` has its picture's smaller levels
  made to let through the share level 0 does, inside the model or beside it (`frost
  reference render`; `fixtures/glade/woods.toml`). Asked for model by model: a model that
  does not say it cooks to the bytes it always did.
- **A decal marks the ground.** `Decal` on a thing of a 3D game lays a mark on whatever is
  under it, slope, step or rock: a box `w` by `h` about the thing, `reach` up and down, in
  its `color` or painted with `image` (laid `repeat` times along it and run along by
  `scroll`: arrows down a path) or a shape of the engine's effect sheet (`image =
  "effects"`, `frame = "ring"`), with `alpha`, `add`, `glow` and `soft`. It is drawn after
  the lit world in its own colour: a glowing or a dark mark keeps the shadow under it, a
  bright covering one does not take the shade. `Decal` is the engine's now, in a 3D game
  whose texts name it: a game's own `Decal` must be renamed. No other game changes.
- **A ribbon follows a blade or a bolt.** `Ribbon` on a thing of a 3D game leaves a strip
  through where the thing was over its last `life` seconds: with `to = "tip"` between it
  and that thing (a blade's grip and tip, each a thing under a joint or anywhere), without
  it `width` wide, facing the camera. Its colour runs from `color` to `color_end`, it fades
  by `fade` and narrows by `taper` toward its tail, `glow` above 1 blooms, `add` 0 covers,
  `image` paints it (u along its age) and `depth_fade` fades it before a surface. Where it
  was is kept in the world, a step an end, so a seek, a rollback and a still draw the same
  strip; `on = false` stops it taking ends. `Ribbon` is the engine's now, in a 3D game
  whose texts name it: a game's own `Ribbon` must be renamed. No other game changes.
- **A painted ground, and a mesh whose material has pictures of its own, are drawn right
  in a game with `[render] mirror` or `ssr`.** The ground was drawn in its weights read for
  pictures (red and green squares, or the whole frame blown out white); its grass and such
  a mesh were not drawn at all. They are drawn as in a game with neither, in the mirror
  too, and show no reflection themselves. No checksum moves.
- **A painted ground's `wide = 8` reads its layers eight times as wide from afar.** A far
  hillside is no longer one tile over and over: each layer's pictures are mixed into
  themselves `wide` times as wide (2 to 64) from where a pixel holds more than one of a
  picture's own, and again from there. No `wide`: every picture and cooked ground as before.
- **`Sky.clouds = "soft"` draws the physical sky's low clouds soft-edged and lit with
  depth.** Their rims thin out into the air, the sun lights their tops and sides and
  shades their bases, and a cloud low in the sky is seen from its side. Default `""`: the
  slab as it was, every picture and checksum as before.
- **`Sky.air` scales the physical sky's aerial perspective to a world's size.** `air = 8`
  is eight times the air between the eye and a thing: far land fades into the sky's colour.
  Default 1: every picture and checksum as before.
- **A material reads where its thing stands, and a scatter's kind is drawn with one.** A
  scatter's kind takes `material = "leaves"` and `p = [a, b, c, d]` (its `thing`). A
  material's functions read `origin`, `chance(at)`, `corner_uv`, `corner_color`,
  `face_normal`, the part's own pictures (`base_picture`, `normal_picture`, ...) and
  `behind(world)`, and `fragment` may write `lit_normal`, `lit_rough`, `lit_metal`
  (`frost reference render`; `fixtures/glade`). A game's own WGSL that declares one of
  those names, or `pixel`, itself no longer compiles (`E0456`): rename it. `uv2` is now set
  in `vertex` too. No picture and no checksum moves.

## 0.5.2

A patch of 0.5.1. Every recording 0.5.1 made plays to the same checksum. What is new, in short:

- Open land in 3D: a painted ground of up to 16 layers and 4096 samples a side, scatter,
  grass, one wind and ground fog (`frost reference ground`).
- Light in 3D, each off unless a game asks: `taa`, `ssr`, reflection probes, live light,
  and baked light that does not leak through thin walls.
- Animation: feet that stand on the ground, root motion and blends by the ground covered;
  in 2D, skeletons moved by clips of keys, skins, two-bone reach and `[acts]`.
- 2D drawing: a material on a sprite, a game's own effect with pictures and numbers of its
  own, tile clips and turns, and large pictures held in blocks.
- `frost film` films a recorded run from cameras outside the game.
- A C# step Fusion compiled runs over the world's own memory and asks the engine less. A
  game exported with Fusion before is exported again (below).
- A web page starts on its first scene's files and fetches the rest while the game plays.
- The engine's now, so a game's own component of the name must be renamed: `Reach`,
  `Skin`, `Foot`, `Wind`, `Grass`, `Scatter`, and `Shake` in a 3D game (each below).

Entries:

- **A C# step Fusion compiled is lent the world's columns where they are**: nothing is
  copied into the step's memory or back (the benchmark's kernels of 100,000 rows: 7 to
  37% less time a step on ten of eleven, one 4% more; Vigil, which lends one small part,
  the same). A game exported before plays as it is. The same worlds and checksums. For a
  program that uses `frost_core`: a column is a view (`Rows`, `RowsMut`: `at`, `set`,
  `iter`, `to_vec`), not a slice.
- **A C# step's `World.Set`s cost less on every route**: each set a step writes down is
  read and done with fewer checks made twice (Vigil, as played: about 440 instructions a
  set to 375; its step 185,900 to 180,400 as Fusion's machine code, 206,600 to 200,100
  under .NET). The same checks, errors, worlds and checksums.
- **A C# step Fusion compiled asks the engine less, and each call costs the host less.** A
  `World.Find` of a name written in the code and an `Input.Get` or `Input.Held` of an action
  written in the code are read where the step runs, from what the host lent for the step,
  with no call; a call whose names the step made (a field from a list of names, a `Find` of
  a name a method was handed) is answered from what its place in the code resolved before,
  with nothing decoded and no name looked up; a `Sound.Play` at no thing and no place copies
  no column back. Vigil, as played: 209,700 instructions a step to 185,900, where .NET ahead
  of time takes 204,200 (a `World.Set` of a field name made at run time is done by its key
  on every route now, which takes .NET's from 208,700). A game exported before is exported
  again (its library's ABI is 9). The same worlds and checksums.
- **A scatter's kinds are drawn by their models' levels of detail, a cell at a time.** A
  kind whose model has `NAME.lod1` and `NAME.lod2` beside it is drawn at the level each
  place's size in the picture asks for, as a thing with a `Mesh` is (`[lods] sizes`,
  `band`): to keep every place at its model, take the level files away from beside it. A cell of places out of the picture and of every shadow's
  view is no longer handed to the device; a flat mirror therefore shows only the places
  the picture or a shadow holds. No checksum moves.
- **A scatter's places can be written.** A kind with `places = "pines.places"` stands
  where that text file says, a line a place (`x y z`, then its turn, then its size); a
  scatter of such kinds needs no `ground`. Seeded kinds are placed as before. A game that
  holds only a cooked file (`NAME.vsct` and no `NAME`) still plays, and `frost export` and
  `frost check --costs` now refuse it with `E0595` where they stopped with a panic.
- **A ground may be 4096 samples a side, and its side may be odd.** 4 km of land a metre a
  sample is one `.ground.toml` (heights of 4081 by 4081). Far land is drawn in wider
  squares (2 by 2 tiles and up), near land as before; a ground of up to 1024 a side is
  drawn exactly as it was. A heights picture of an odd side was refused (`E0490`) and
  now loads.
- **Two painted grounds in one scene are each drawn in their own layers.** The second was
  drawn in the first's pictures, with nothing said. A game with one painted ground, or
  none, is drawn as before.
- **`frost film` films a recorded run from cameras outside the game.** A camera file
  (`--cameras shots.toml`) moves cameras by keys, behind or round a thing, or as the game's
  own; cuts may slow the run or hold it still while the camera moves; each frame averages
  eight moments (motion blur), the game's sound is laid under, and ffmpeg on PATH writes
  the MP4. The game is untouched: nothing to change in a game, and a run whose checksum is
  not its recording's is refused (`E0593`). docs/film.md. The site's films are drawn by it
  now, and `docs/site/films.toml`'s `orbit` and `chase` (which no entry used) are gone.
- **A picture read back is a still: the world's picture alone.** A shot, a capture,
  `frame.at`, `frost run --shot`, a player's `--picture-at` and a held step (`--hold`,
  `?hold=`) keep nothing of the frames drawn before: with `taa` the picture is the frame
  it starts from (the first of its places, no `ssr` reflections), and live light
  (`[render.baked] live`) starts from its bake and goes 32 times round every probe for
  the world as it is, the light it settles to (a few tenths of a second a picture on the
  card, over a second on the processor). A game put back to a step, played on to it, or
  drawn on the way or not, draws the same picture there; before, the first picture a
  process read was `taa`'s first frame and each later one was mixed with the one read
  before it, and live light showed what its last six rounds had come to. A kept shot of a
  game with live light, and one after the first of a game with `taa`, changes: look at it
  and accept it (`frost test --write --accept-shots`). Other games' pictures, every
  checksum and a window's frames are as they were.
- **A hand reaches for a target: two-bone IK.** `Reach = { target = "ball" }` on the end
  of an arm (a hand under the lower bone, under the upper) turns the two bones each step,
  after the clips, so the hand lands on the target or points at it from out of
  reach; `bend` chooses the elbow's side and `weight` fades it over the clips' pose. An arm
  missing a bone or a target no thing is stops the load (`E1006`). `Reach` is the engine's
  now: a game's own `Reach` must be renamed. The sums are `frost_core::reach::two_bone`,
  for a 3D limb to use too.
- **A clip swaps a skeleton's pictures and their order.** A key's `to` may be texts:
  `{ bone = "hand", field = "Sprite.frame", at = [0, 1], to = ["open", "fist"] }` swaps a
  slot's picture at its times. Keys of a whole number (`Sprite.layer`, `Order.at`) now hold
  each key until the next, as Spine's draw order does, where they ran in a straight line,
  rounded; keys of a number are as they were. Keys of text for a number field, or of numbers
  for a text field, stop the load (`E1003`).
- **A 2D skin bends a picture with its bones.** `Skin = { of = "arm" }` draws the project's
  `[skins.arm]`: an `image`, `points` on it (each a place `at` in pixels and the `bones` that
  move it, with its place in each bone's units and a `weight`) and `triangles` between them.
  Each point is drawn where its bones put it, weighted, so a picture bends smoothly about a
  joint as clips of keys turn the bones. A skin the project has not, or a bone no thing is,
  stops the load (`E0608`). `Skin` is the engine's now: a game's own `Skin` must be renamed.
  A clip's key now also finds its bone under a thing the player is under.
- **A clip can move a 2D skeleton.** Bones are things under things (`Parent`), each with a
  `Transform` and a `Rotation`; a clip of `keys` moves their number fields from key to key:
  `[clips] sway = { keys = [{ bone = "arm", field = "Rotation.angle", at = [0, 0.5, 1], to =
  [-10, 10, -10] }] }`. `Clip = { name = "sway" }` on the skeleton's top thing plays it, and
  `[acts]` chooses it as it chooses a sprite's clip. A bone is the thing named `PLAYER/BONE`,
  or else `BONE`, so one clip moves every skeleton with those bones; a missing one stops the
  load (`E1005`). A clip of frames is as it was. `E1003`'s words now name a clip's key too.
- **A game's own effect reads pictures of its own.** `[render.effects] grade = { file =
  "grade.wgsl", pictures = ["art/lut.png"] }` (at most 2): the effect reads them as
  `picture_0` and `picture_1` through `picture_sampler`, as a material reads its own, and
  they are loaded with what draws them. They are bound as the effect's group 1, beside its
  targets and numbers, so its layout leaves no group empty on any backend. An effect with
  none, and the engine's own, are as they were.
- **A `Pass` gives a game's own effect eight more numbers.** `Pass = { of = "grade", p0..p7 }`
  (`.added` fields): the effect reads them by `numbers()`, two `vec4<f32>`, beside its
  threshold and strength. An effect's block is 64 bytes where it was 32. `frost check` no
  longer warns (`W0457`) of a `Pass` given to a game's own effect, which may read any of
  them. A game with no such numbers is as it was; no checksum changes.
- **A 2D thing can be drawn through a material.** In a game whose frame graph draws no
  meshes, `Material = { of = "flash", p0..p7 }` on a thing draws its sprite, rectangle,
  letters or tiles through that material's `fragment`: `[render.materials] flash = {
  fragment = "flash.wgsl" }`, `fn fragment(uv, color, p) -> vec4<f32>`, with `clock()`,
  `texel(dx, dy)` and up to two pictures of its own (`frost reference drawing`). Such a
  game's material with a `vertex` or a `light`, or no `fragment`, is refused (`E0456`). A
  game with no materials is as it was; no checksum changes.
- **A node can stand on a thing of the world.** `Anchor = { to = "hero", y = 0, dy = 6 }`
  places a node on the point where the camera shows the hero (2D or 3D), each step, and
  hides it while the hero is not seen. A game with no `to` is as it was; no checksum
  changes.
- **A tile can play a clip.** `Tilemap.clips = "~ = water"` draws every `~` of the map as
  the clip `water` of `[clips]` shows it on the game's clock (the step drawn), all in step;
  a clip with no `image` plays cells of the map's picture. An entry that names no clip of
  the game, or is not written as one, stops the game with `E0589`, as does a clip of atlas
  frames one of which the atlas keeps turned or trimmed (a tile draws a frame whole over its
  cell). A map with no clips is as it was; no checksum changes.
- **A tilemap reads a character a cell, past ASCII too, and turns its tiles.** A legend may
  name as many kinds as its picture has cells (`é`, `水`), each one column of `rows` and of
  a `TileCollider`, where before such a character was read as two to four. `Tilemap.turns`
  (lines like `rows`) turns a tile by quarters (`1` to `3`) or mirrors it (`4`, and `5` to
  `7` mirrored and turned). Tilemaps have a reference page of their own, `frost reference
  tilemaps`. A map of ASCII is as it was; no checksum changes.
- **A 2D sprite's clip can be chosen by a state graph in the project file.** `Acts = {
  name = "hero" }` beside a sprite's `Clip` plays `[acts.hero]`, the acts a 3D `Pose`
  plays: each state the clip of `[clips]` it names, left when a transition's conditions
  hold (a field, `on EVENT`, or `done`, its clip played to its end once). `game.info` gives
  every graph as `acts`. A game with no `[acts]` is as it was; no checksum changes.
- **A map finds its terrain set however it spells the picture's path.** A `Tilemap` whose
  `image` is `./art/meadow.png` (or `art\meadow.png`, `art/x/../meadow.png`) draws the
  terrains `[terrains]` gives `art/meadow.png`, and `frost check` checks it by that set;
  before, only the exact spelling did, and such a map drew its terrain characters as
  nothing. No checksum changes.
- **A sound saved again while the game plays no longer stops the music.** The sound
  device is opened once; new sounds or a new `[sound] limit` are handed to the mixer as it
  plays, so only what plays the changed sound stops, with no click. Nothing to change.
- **A new "Made with Coldwave" splash, 2.2 seconds where it was 1.5.** A hairline opens
  across the dark, the ring is drawn round it in one stroke, the name comes in wide, and
  a cold light rises behind the line before it fades into the game. A press still skips
  it after 0.3 seconds. No checksum moves: the game is not stepped under it, as before.
  `[window] splash = false` still starts with the game's own first frame.
- **Ground fog: `Sky = { fog = 0.01, fog_height = 30 }`** (3D rendering, "The sky"). Fog
  thick at y = 0 and thinning by e each `fog_height` up, met only past the Sky's `haze`
  start: low ground and far valleys fill with the horizon's colour (the physical sky's air)
  while heights and what is near the eye stay clear, the depth an open world reads by. Under
  the painted sky and the physical one; the ray's integral in closed form, no pass, no target.
  `frame.at` says how much of a pixel it takes. Default `fog = 0`: no checksum or picture moves.
- **`taa` lets go of light that changed.** In a still view a moving lamp, its light and
  its reflection on a polished floor (`ssr`) left a trail, and the room grew lighter where
  the lamp had been: what `taa` kept was held a margin above the frame. That margin is now
  no wider than what the kept picture shows round a pixel beyond the frame (a line thinner
  than a pixel the frame missed), so changed light is followed. Pictures with `taa` move
  where light changes; no checksum moves, nothing to change in a game.
- **Emitter presets: `Emitter = { preset = "fire" }`** (Animation, "Effects by name"):
  `fire`, `embers`, `sparks`, `impact`, `scorch` and `dissolve`, drawn from the engine's
  effect sheet, each changed by what is written beside it. New; no checksum moves.
- **Under `taa`, what see-through things covered is not held into the next frame** past
  the colours round it, so a moving spark, smoke or water leaves no trail; nothing to
  write. A speck drawn from an effect sheet now covers what is behind it where its light is
  as bright as white.
- **`Shake` in a 3D game** turns the camera's picture by up to `most` degrees (3D
  rendering, "A 3D game"). New there; a 3D game's own part named `Shake` must be renamed.
- **A 3D speck's `face`: `"eye"`, `"velocity"` (with `stretch`) or `"ground"`** (Animation,
  "Which way a 3D speck faces"). New; empty faces the camera as before, so nothing moves.
- **A 3D speck's light: `glow`, `core`, `shade`, `erode`, `erode_end` on `Emitter`**
  (Animation, "How a 3D speck's light is made"). New, each holding its old look by
  default: no checksum moves and no speck is drawn otherwise. `image = "effects"` now names
  the engine's effect sheet (eight shapes it draws itself); a game's own picture of that
  bare name, with no folder or ending, must be renamed.
- **Feet that stand on the ground: `Foot`** (Animation, 3D). A thing a foot,
  `Foot = { of = "knight", joint = "foot_l" }`, puts that foot on the ground under where
  the clips put it (colliders, grounds, else the floor), holds it where it touched down
  while the clips keep it there and still, bends the leg to it by two-bone reach and lowers
  the body for the lowest foot: in the picture, shadows, `bone` and `Parent.joint`. New and
  opt-in; no checksum moves in a game with none. A game's own component named `Foot`
  must be renamed (`E0528` names it).
- **Root motion: `[poses]` `root`** (Animation). `lunge = { seconds = 0.9, loop = false,
  root = "Hips" }` draws the clip in place and carries the thing as far as that joint went
  over the ground, turned and sized as the thing is; a `Mover` gets it as `vx` and `vz`,
  over what its script wrote that step. New and opt-in; no checksum moves without it.
- **A blend can go round by the ground covered: `[poses]` `phase_by`** (Animation). A
  clip says the `speed` its feet stand still at (`walk = { seconds = 1.0, speed = 1.4 }`);
  a blend with `phase_by = "Gait.speed"` advances its time by the metres that field says
  the thing went over its clips' strides weighted, written to `Pose.stride`, so feet keep
  to the ground at any mix. New and opt-in: a blend without it goes by time as before, no
  checksum moves. A `Gait` playing such a blend leaves its `Pose.speed` at 1.
- **One wind.** `Wind = { turn, strength, gusts }` (the lowest thing's) bends grass, sways a
  scatter's kinds by their new `sway` (0, none, to 4) and carries specks, by one formula on
  the CPU and the device (`frost_core::Wind`, there for bones and cloth to come); drawing
  alone, no checksum moves (`frost reference ground`, `Wind`). A scatter table that sways
  nothing cooks to the bytes it did. `Wind` is declared in every 3D game: a game's own
  component named `Wind` must be renamed.
- **Grass on a painted ground.** `Grass = { layers = "0", density = 60, tall = 0.45, far =
  40 }` beside a painted `Ground` grows blades near the eye where its layers weigh, fewer
  and wider with distance and gone by `far`, at most `budget` blades (`frost reference
  ground`, `Grass`; `fixtures/meadow/grass.toml`). Drawing alone: no blade is a thing, none
  moves a checksum or casts a shadow. `Grass` is declared in every 3D game: a game's own
  component named `Grass` must be renamed.
- **Scatter: rocks, bushes, trees and flowers over a ground as data.** `Scatter = { file =
  "art/meadow.scatter.toml" }` names a table of kinds (a model, its density, its slope,
  height and ground-layer rules, sink, tilt, size and turn ranges, tint, far band, shadow)
  that the cook places over the ground it names, cell by cell from a seed, the same on every
  machine, and `frost export` ships cooked (`NAME.vsct`). Its places are drawn with the
  instanced runs and the device's culling, fading through the screen door over each kind's
  band: drawing data alone, no thing, no collider and no checksum moves however many
  (`frost reference ground`, `Scatter`; `fixtures/meadow`, 4,986 places). `E0590`: a scatter
  the cook cannot place. `Scatter` is declared in every 3D game: a game's own component
  named `Scatter` must be renamed.
- **A painted ground: up to 16 layers, painted masks, normals, triplanar cliffs.** A
  `.ground.toml` with more than four layers, a layer's `mask`, `normal`, `surface` or
  `triplanar`, or the file's `blend` or `variation` is cooked as a painted ground (`VGRD` 3)
  and drawn in its painted layers (`frost reference 3d`, `Ground`; `fixtures/meadow`). A
  ground file that names none of it cooks to the bytes it did, and draws and plays as before.
  Nothing to change in a game.
- **A picture read again at one step is the same picture in a game with `taa`**: a capture,
  `frame.at` or a shot read twice at a step is that frame drawn again, where the second was
  drawn a part of a pixel aside and mixed with the first. A game's run and checksums are
  unchanged; a game with `taa` read at each step as before draws as before.
- **Baked light without leaks through thin walls: `[render.baked] visibility = true`** (3D
  rendering, "Visibility: no light through thin walls"): each probe keeps how far it sees
  every way, and a point weighs the eight probes round it by whether they can see it, so the
  far side of a 5 cm wall is given 0.003 of the lit side's light instead of 0.89. In the lit
  pass, the processor's twin and both of live light's tracers, the same on the desktop, in
  WebGPU and WebGL2. 256 bytes a probe more in the grid, 800 in the texture, and about
  0.55 ms more of the card's lit pass at 1080p. Off unless a game asks; a game without it keeps its look and its baked bytes (version 6).
  A sealed room with it is no longer lit through its walls by the probes outside.
- **Live light is traced on the card where the device has compute** (3D rendering, "Live
  light"): on the desktop and in WebGPU the probes of `[render.baked] live` are traced by a
  compute shader, about 0.35 ms of the card a frame and 0.2 ms of the processor at 64 to 256
  probes a step, where the processor took 0.8 to 1.9 ms; WebGL2 traces them on the processor
  as before. The grid is the same; a reflection probe on that path is lit by the bake's grid
  rather than the live one. `render.reflections` (protocol, MCP) traces every reflection probe
  again in the next frame drawn. No checksum moves.
- **Live light: `[render.baked] live = { probes = 64, rays = 128 }`** (3D rendering,
  "Live light"): the baked grid kept up as the game plays, so a lamp moved or a door
  opened changes the room's bounced light over a few rounds. New, and off unless a game
  asks; no checksum moves.
- **Reflection probes: `[render.baked] reflections = [{ at, from, to }]` or `"auto"`**
  (3D rendering, "Reflection probes"): smooth surfaces reflect the room, box-projected,
  where `ssr` finds nothing and in place of the sky's reflection. A game with baked light
  bakes again once (the grid's bytes are version 6); export again so a player reads the
  new `SCENE.baked`. No checksum moves.
- **A web page starts on its first scene's files and fetches the rest while the game
  plays** (docs/design/web-loading.md). `frost export web` puts the pictures and sounds
  over 32 KB that the first scene does not draw or play (at step 0, and in the recorded run
  until that scene ends) beside the pack, named in `game/later.toml`; until
  one arrives it is drawn or heard as nothing, and the page's console says so once. No
  checksum changes: the world reads of such a file only its name, its size and whether it
  is a long Ogg, which are known from the start. To have a file from the first frame, name
  it in the first scene or play it in `on_scene`. `frost dev --web` serves every file first,
  as before.
- **WebGL2: baked light beside a material's own pictures, or beside a flat mirror, draws.**
  Such a game stopped in a browser without WebGPU (seventeen pictures for sixteen slots);
  the physical sky's data now shares the joints' picture. Nothing to change in a game.
  A frame poses at most 283,989 joints, with a sky or without (`frost_gfx::MOST_JOINTS`);
  more stop the game with that said, where they were cut short and bent things wrongly.
- **Screen-space reflections: `[render] ssr = {}`** beside `taa` (3D rendering,
  "Reflections on the screen"). New, and off unless a game asks; no game draws otherwise.
  A flat mirror's pass command now carries `taa`'s kept picture too.
- **Temporal anti-aliasing: `[render] taa = { strength = 1 }`** (3D rendering, "Steady
  edges"). New, and off unless a game asks; no game draws otherwise. Every effect is now
  bound with a third target and a larger uniform block (`three_soft`, `reproject`,
  `steady` in `effect.wgsl`), which a game's own effect may ignore. A game's own pass
  named `taa`, or a target named `taa_steady`, `taa_scene`, `taa_distance` or
  `taa_depth`, must be renamed in a game that turns it on. A picture read back that is
  drawn again (`Gfx::draw_again`) is the same frame. In a game with it, a material's
  `vertex` runs twice a corner in the pass that draws each surface's distance, at the
  step's clock and at the frame before's (`clock()` reads each in turn), so what it moves
  by the clock is followed; it must give the same place for the same clock. Its meshes
  pass leaves in alpha what nothing see-through covers, which `taa` reads, and `taa`'s
  picture is whole (alpha 1). No checksum changes.
- **A 2D game's large pictures are held in blocks unless it says otherwise**.
  `[pictures] sprites` left out now cooks every sprite's and tilemap's picture of 256 by
  256 pixels or more, and every atlas, into the device's blocks where they hold it
  faithfully (40 dB with `filter = "linear"`, 8 levels with "nearest"): a quarter of the
  graphics memory (a 154-picture 2D game: 227 MB to 63 MB). Those pictures move by a few
  levels; no checksum moves. A smaller picture keeps its pixels, so a game of small
  pictures draws and ships as before. So do a picture a lit game draws with its normal
  map and that normal map, a light's cookie or a sky, and one a `Repeat` in any of the
  game's scenes runs past a side of that is no multiple of 4 (`kept_as_pixels` says why:
  `normal`, `whole`, `repeat`). An atlas's page in blocks keeps its size. A sprite's
  `.ktx2` picture is held as its blocks, but as a cookie or a sky; it was made into RGBA
  unless the game asked for blocks. A web export of a game with a picture in blocks
  carries the KTX2 reader (about 133 KB with gzip), and its page fetches a large one the
  first scene does not draw while the game plays, as its KTX2 file, as any picture. For
  the pictures as they were: `sprites = "plain"` under `[pictures]`; for every picture in
  blocks, `sprites = "blocks"`.

## 0.5.1

A patch of 0.5.0. Every recording 0.5.0 made plays to the same checksum. What is new, in short:

- A relay for online play that you host, in the engine's source: `frost relay`, built with
  `--features relay` (no download has it yet). Every packet sealed, connect tokens, a key
  from a file, one lean `.env` (`docs/multiplayer.md`, "A game through a relay").
- Fewer packets between players and far fewer rollbacks. The wire changed, so both
  sides of a game need 0.5.1: a 0.5.0 peer is refused in words (`E0570`, below).
- `frost update` brings a download and its parts to the newest release, whole or not at
  all, and `frost update --undo` puts the last one back.
- `frost test GAME.toml --recordings DIR` holds a folder of recordings to the game as it is now.
- A phone's frame times without exporting again (below), and `scripts/phone-bench`.

Entries:

- **A game's agent files are lighter, and `frost test --write` says what it accepted.**
  `frost new` and `frost skills --here` give a game one skill, `frost-core`, in place of
  one a reference page: a harness lists every skill in every request. Each other page is
  `frost reference PAGE`; `frost skills add NAME` installs one, and `--here` keeps it (a
  game that has them keeps them). Its `AGENTS.md` is shorter. `frost mcp` lists ten tools
  first, not nineteen: `game_step`, `game_seek`, `input_set`, `world_series`,
  `change_test`, `blame_value`, `copy_make`, `copy_land` and `profile_steps` are opened by
  `tools_more {group}` and can be called as before. A `--write` that changes a run now
  names the first value that differs and the line that wrote it, as a failing test does.
  No checksum changes.

- **A proof keeps its pictures out of the game: `.frost/prove/shots/`.** `frost prove` and
  `change.prove` wrote the frame now and what changed of a shot that changed beside the kept
  picture (`shots/NAME.new.png`, `shots/NAME.diff.png`), into the game's own files, where a copy's
  landing or a commit took them along. They are now in the proof's own folder, and `frost review`
  reads them there. `frost test --write` still holds a changed picture beside the kept one;
  such a picture in a copy (`shots/NAME.new.png`, `NAME.diff.png`) is never its change: never
  listed in `copy.list`'s files, landed or rebased.
- **A copy keeps whom it was made for across a restart.** Its record keeps the tag of
  `copy.make {for}` (or `copy.give {to}`) and the name its hand said it goes by: served again,
  `copy.list` lists it by them (`for`, `who`) with no hand, and `session.token` for that tag
  gives the hand its copy again. Before, that tag was given a hand in the person's game. A tag
  ever given a copy is kept too (`.frost/copies/.tags.json`): once its copy is dropped or given
  to another, `session.token` refuses it (`E0473`) instead of giving it the game, and its
  answer says the world the token acts on (`copy`, null for the game); `copy` in the ask holds
  the tag to that copy in the same ask.
- **Multiplayer between two versions of the engine is refused in words: `E0570`**
  (Multiplayer's "What is refused, and why"). What peers send each other is smaller and
  is version 2 of its wire, which a program from before 19 Dec 2026 does not read: a host
  now tells such a joiner so, and a joiner answered by a newer host stops with the same
  refusal. A newer joiner asking an older host is not answered, as any stranger is not
  (`E0549`). Every player needs the same version; no game's checksum or recording changes.
- **A phone's frame times without exporting again: `--timings` at its start, and by stage
  at a measured run's end** (Profiling, "On a phone"). A player built with the timings (`frost
  export --timings`, and the players a download carries) shows them when started with
  `--timings` (`xcrun simctl launch ... --timings`, `frost play NAME.app -- --timings`,
  Android's `debug.frost.args.ID`); one without says so (`E0801`). They are drawn at the
  bottom in the middle, no longer in the top-right corner, where they covered a game's own
  lines (Cinder's clock, Embers' lives). `--measure` ends with a
  line a stage (`  stage scripts 0.81 ms median, 1.20 p99, 3.02 worst`) after the whole
  run's lines, which are as before. `scripts/phone-bench GAME.toml` measures on every
  phone plugged in and writes one report.

## 0.5.0: the first public version

Coldwave is source available from this version, under the Coldwave License. Every entry
below is in 0.5.0; a recording names the revision of the engine that made it, and `frost
changes REVISION` prints what changed since. What 0.5.0 is, in short (`frost help`, `frost new --list`, `frost reference`):

- `frost`, one program that makes, plays, checks, tests, profiles, debugs and exports a
  game, with 9 templates and 131 protocol commands, served to agents by `frost mcp`.
- 2D and 3D games in Luau or C#, with Box2D and Jolt physics, navigation, interface, sound,
  animation and multiplayer by rollback, replayed to the same checksum at every step.
- Exports to the web (WebGPU and WebGL2, tested in Chrome to the desktop's checksums), to
  the desktop, to an iPhone (your own phone with your development signing, or the
  simulator) and to Android (an arm64 apk); both are played on real phones.
- Proven on macOS on Apple silicon, where every test of the engine runs and where the
  release is built. Linux builds from source and is tested on Ubuntu 24.04; Windows builds
  from source and is unproven. Store builds for iPhone and Android are signed with your own
  keys; none has been through store review yet.

Entries:

- **`frost new --agent claude|codex|cursor`, and a game's AGENTS.md names all three** (Using
  frost with Claude Code, Codex or Cursor). A game is set up for the harness named: Codex
  gets `.agents/skills` and `.codex/config.toml`, Cursor `.cursor/skills` and
  `.cursor/mcp.json`; Claude Code, the default, what it had. `frost skills --here` writes
  a game's `AGENTS.md` again with its last paragraph saying so (an edited one is kept).
- **Normal maps in a 2D game: a picture's `NAME_n.png` beside it** (Lights in 2D, the how-to's
  Normal maps). In a game with 2D lights a picture with a normal map of its size beside it
  (`art/stones.png` and `art/stones_n.png`; red right, green up, blue out, 128 flat) is lit
  through it, by each light's `height`: every sprite, part, mirror, turn and tilemap drawn
  from it, the same picture on every GPU and in both browsers. A lit game whose pictures have
  no such file beside them draws as before; one that had a file so named that is no normal
  map renames it. `frost check` warns of a normal map of another size than its picture
  (W1217) and of one an atlas would need (W1218): both are drawn flat.
- **An Aseprite file is drawn as Aseprite draws it**: a partly clear pixel over another is
  rounded as Aseprite's own exports are (one level darker or lighter in some pixels than
  before); a cel's z-index orders it among the frame's cels where it was refused; a frame
  of duration 0 lasts the file's speed; a group's blend mode and opacity are read only
  where the file says they are kept. Cooked again at once (importer version 2).
- **`World.Get` and text sets from a C# step Fusion compiled cost less**: a `World.Get` of a
  number with its names written in the code is read by the key its place resolved, as .NET reads
  it (about 660 instructions a call to 290), and a set of a text the step made is written down by
  the step itself (2,170 to 1,530; a text that changes, 3,680 to 2,180). A game exported before
  is exported again (its library's ABI is 8). The same worlds and checksums.
- **Text in C# costs less**: a whole number appended to a `StringBuilder` in a step Fusion
  compiled writes its digits straight in (the text kernel 71,000 instructions a step to 46,000,
  below .NET's 50,000), and a text a step sets is read once into its string on every route.
  The same texts, worlds and checksums.
- **`World.Get` from a C# step Fusion compiled costs the host less**: it copies back only the
  part it reads, and none when the step is not lent it (a step lent 1,000 rows paid for all of
  them each call: about 3,960 instructions a call, now about 720). Nothing a game sees moves:
  the same worlds and checksums.
- **3D specks fade where they meet a surface: `Emitter.depth_fade`** (`frost reference
  animation`). In a 3D game a speck with `depth_fade = 0.5` fades out over the last half unit
  before the surface behind it, so smoke and dust meet a floor or a wall with no hard line.
  Such a game's graph draws how far ahead each surface is (a `distance` pass, as an outline
  or ambient occlusion has), which its specks read; a game with no `depth_fade` draws as
  before. And 3D specks are cheaper: plain specks are drawn in the run of the painted ones
  beside them, so a fire's smoke and sparks are one instanced draw (3,402 draw calls a frame
  for 10,000 specks in `stress/specks` became 12), and their work on the processor fell by
  more than half. No recorded checksum or picture moves. `Emitter` and `Burst` are now
  declared only in a game whose project file, scenes or scripts name one, so a game with no
  specks ships a smaller player: a script that builds either name as it runs (`"Emit" ..
  "ter"`) is refused as any undeclared component is (`E0302`); write the name out. A
  player without specks refuses a game that has them (`E0607`): export it again. The engine's
  `speck` square is a model only in a 3D game with specks.
- **A flat mirror** (`frost reference project`, `[render] mirror`; the 3D rendering guide):
  `mirror = { y = 0, materials = ["floor"] }` reflects what stands above the plane at height
  `y` in the parts painted with those materials that lie in it facing up. A game without the
  key draws, binds and plays as before.
- **Baked light** (`frost reference project`, `[render] baked`; the 3D rendering guide,
  Baked light): `baked = { spacing = 0.5 }` bounces the sun's, the lamps', the sky's and
  glowing materials' light round a 3D game's still meshes, baked as the game loads into a
  grid of probes kept in the cook's cache: what the scene gives back, added, and how much
  of the ambient light and a physical sky's light a surface sees past what stands round
  it, which they are drawn times. In the open, and past the grid, the light is as with no
  bake. A game without the table draws as before.
  No run moves: the bake changes pictures, never the world.
- **A physical sky's fog is the clear air's light** (`frost reference render`, the physical
  sky): what a far surface is mixed towards is the air between the eye and it (the sky's
  tables, the twilight's and the night's glow), dimmed by the clouds' mean shade round the eye,
  no longer the clouds, stars and discs behind it. Far hills under a cloud deck move by a few
  levels (up to some tens at dusk and night); no recorded run moves.
- **Shadows in a 2D game: `Light.shadows = true` and `Occluder`** (Lights in 2D, the how-to's
  Shadows). A light with `shadows` is stopped by every thing with an `Occluder = { shape }`:
  its `Collider`, its picture's alpha, its `Rect`, or a `Tilemap`'s `TileCollider` tiles.
  Shadows are worked out in whole numbers, the same picture on every GPU and in both
  browsers. A game with no `Occluder` draws and plays as before. `Occluder` is now a part of
  a 2D game with lights whose scene gives a thing one: such a game that declared an
  `Occluder` of its own gives it another name. `frost check` warns of more shadowed lights
  or occluder edges than a picture casts with (W1215) and of an `Occluder` with nothing to
  take its shape from (W1216).
- **Lights in a 2D game: a `Light` lights the layers it names** (Lights in 2D in `frost
  reference drawing`; the how-to is docs/guide/guides/lights2d.md). A point, a spot (its cone
  along its thing's turn) or an ambient light, its `from` and `to` the layers it lights
  (every layer when left out). A lit layer shows its pictures times the light that reaches
  each pixel, so where no light reaches it is black: begin with an ambient light (`frost
  check` says so, W1211). A layer no light names is drawn as before, and so is every game
  with no `Light`: no recorded checksum or picture moves. `Light` is now a part of a 2D game
  whose scene gives a thing one: a 2D game that declared a `Light` of its own gives it
  another name.
  `frost check` also names a light that lights no layer the scene draws on (W1210), a kind
  a 2D game has not (W1212), a scene with more lights than a picture draws with (W1213) and
  a thing under a `Mask` on a lit layer, which the mask draws unlit (W1214). Text on a lit
  layer is lit like any picture there; an interface belongs on an unlit layer or `Screen`.
- **Every light in view lights the scene, not only the 16 strongest** (up to 144 point and
  spot lights a frame; `[render] lights = N` and `lights` in a `[tiers.NAME]` cap them, 1 to
  144). Past the 16 strongest each pixel adds only the lights that reach it, so a street of
  two hundred lamps lights the whole street; only the 16 strongest cast shadows. A game with
  16 or fewer in view draws the same pictures as before, and none of the engine's games has
  more. A game that had more and was lit by 16 is now lit by all of them: write
  `[render] lights = 16` for the old picture.
- **A build can show its own frame times** (`frost export --timings`, or `[export] timings =
  true`; docs/export.md, What a game's frames take on a phone). Its window's top-right corner
  says the time from picture to picture and a frame's step time (now, median and most of the
  last two seconds), the steps and draw calls of the latest frame, and one line naming how the
  game's C# runs, the graphics interface and the engine the build was made with. Nothing of it
  is in the world, a checksum, a recording or a picture the engine takes, so no game moves. A
  build without it carries none of its code: the players are the same to the byte. With it, a
  frame keeps its row for the profiler and no more (no script line is timed for it); the
  export prints a line saying the build is one to measure with, not to ship.
- **A shadow map's squares are kept while nothing in their light's reach moves, and a tier
  can cap a sun's cascades** (`[render] cascades = N`, 1 to 4, and `cascades` in a
  `[tiers.NAME]`). The sun's map or each of its cascades, the spot's map and each face of the
  atlas is drawn again only when its light moved or something that casts into it moved,
  came or went, was posed otherwise or bent by its material otherwise; else it is kept from
  the frame before (`profile.frame`'s `shadow_squares_drawn` and `shadow_squares_kept`). No
  picture moves: a kept square is what drawing it again would draw.
- **Text in a C# step costs half what it did in Fusion's machine code, and Vigil's step is
  now level with .NET**: the text benchmark (64 lines a step built with a `StringBuilder`)
  went from 146,000 to 72,000 instructions a step of its own (.NET 52,000 ahead of time,
  about 54,000 the route `frost` plays), and Vigil from 216,000 to 199,000 a step (.NET
  199,000 ahead of time, 195,000 the route `frost` plays) (release builds, `frost run`, an
  Apple M4 Max, medians of three). A builder takes a text's characters at once and
  `ToString()` copies them once; `b.Append("row " + i)` appends each piece and makes no
  joined text; a call of the engine given a text the step made (a HUD's
  `$"SCORE {score}"`) reads that text again only when it changed, and resolves its names
  once; `World.Get` reads by the field it resolved. And a loop four rows at a time keeps
  its floats in vector registers on arm64 (the sprite scene: 0.3 instructions a sprite
  less). The same characters and the same bits as .NET; no recorded checksum moves.
- **An Aseprite file is an atlas, and its tags are clips with nothing written**: name
  `art/hero.aseprite` (or `.ase`) as a sprite's `image` and play `Clip = { name =
  "hero/walk" }`. Frames are named by number from 0; each plays for its own duration in
  whole steps; tags keep their direction and repeat count; slices give pivots, and their
  nine-slice borders are printed by `frost cook` and given by `assets.cooked` (docs/atlases.md,
  Aseprite files). A saved file is drawn again at once. `E0558` names the file and the frame
  of one the cook refuses (another blend mode than normal, a tilemap layer); `E0559` a tag
  whose clip is named as another clip is. No game that names no Aseprite file changes.
- **A C# step that walks linked lists kept in arrays runs ahead of .NET in Fusion's machine
  code**: the Boids demo at 1,024 boids went from 7.54 M to 5.37 M instructions a step,
  where .NET takes 6.96 M ahead of time (as exported) and 6.23 M (the route `frost` plays)
  (release builds, `frost bench` of steps 100 to 360, an Apple M4 Max, interleaved medians of
  three). Three changes: a walk's numbers (480, 1600, ...) stay in floating-point registers on
  arm64 where they were moved from whole-number ones on every turn; an element whose index is
  already proved inside is read with one scaled load; and an index taken from an array whose
  every element is -1 or below the rows (`heads[cell]`, `nexts[j]`, filled with
  `Array.Fill(heads, -1)`) is not compared again inside `while (j != -1)`. The same bits as
  .NET, the same stops on the same lines; no recorded checksum moves. And a tape of a step's
  calls (`FROST_FUSION_TAPE`) now says where each call's loan is: a tape made before is
  refused by `replay.c` in words, made again by running the game.
- **Terrains: a map can name what a cell is, and the engine picks the tile from the cells
  round it** (`[terrains]` in the project file; Terrains under Tilemaps in `frost reference
  drawing`; the how-to is docs/guide/guides/terrains.md). A tileset picture's set says,
  in characters laid out as the picture, which cell serves each arrangement of a terrain's
  neighbours: a 47-tile set by sides and corners, a 16-tile set by sides, or a 16-tile
  corner set drawn on the points between cells. Write `g` in `rows` and the grass's edges
  and corners are drawn. Past a map's edge its edge cells go on, so ground that reaches the
  edge has no rim; leave a row of empty cells for one. `frost check` names an arrangement a
  map has that no key draws (W1206), a legend character that is also a terrain (W1207;
  the legend's tile is drawn, as before) and a corner set on cells of an odd size (W1208).
  A project file with a `[terrains]` table was refused before (E0404), so no game moves:
  no recorded checksum and no picture of a map with no set changes. A game with no set
  ships none of it: the empty game's players are the same size to the byte. A game with
  one gets it from `frost export`: 24 KB more for a browser, 10 KB with gzip (WebGPU; 12
  KB for WebGL2). A map's tiles are picked when it is first drawn and kept, and a frame
  draws a terrain tile for about 25 instructions more than a legend's tile.
- **A game in C# with many scripts starts in about half the work under `frost dev`, `frost
  run`, `frost serve`, `frost test` and the editor**: the engine's own C# (its library and
  the kept walk) is compiled once and shared by every script of a game, where each script
  had its own copy. The .NET runtime now compiles half the methods (10,604, was 21,235) into
  a third of the machine code (5.7 MB, was 14.6 MB). A first step of a 300-script game takes
  54 G instructions, was 110 G. `frost dev` was ready in 11 s, was 34 s, and a saved script
  was swapped in 120 to 145 ms, was 220 to 640 ms (debug `frost` on an Apple silicon Mac at
  loads of 26 to 52; the game is benches/bigcs/make.py's 300 scripts). Nothing a game does
  changes: each script still has its own coroutines, jobs and static fields, and a library's
  static field is still one per script. No recorded checksum moves, and exports and Fusion's
  machine code are the same bytes. One more refusal: a job started inside a `Parallel` loop
  is refused (CW111), as a coroutine started there already was. A job that awaited nothing
  used to compile there and ran on the loop's threads. Start it before the loop or after.
- **A C# loop that finds another part's row for each of its own now runs four rows at a time
  in Fusion's machine code and on the page**: `int row = transform.Row(critter.Slot(i))` (or
  `.Thing(i)`), then that part's columns read and written at `row`. The sprite scene's C#
  step at 20,000 critters went from 73.0 to 37.5 instructions a sprite; .NET runs the same
  step in 53.7 (the route `frost` plays) and 65.3 (ahead of time, as exported) (release
  builds, `frost bench` of 330 steps less 90, an Apple M4 Max, medians of three). An `if`
  branch that no row of four takes is skipped, and a whole number divided by a number
  written that is not 0 goes four rows at a time too. The results are the same bits as
  .NET's, and where .NET stops the step Fusion stops it on the same line and row. `frost
  fusion inspect` says such a loop is "four rows at a time, looking up `transform`'s
  rows". No recorded checksum moves.
- **What is drawn in a box of the frame is found in work that grows with what is drawn,
  and where a few things are drawn costs the same in a world of any size** (`frame.in`).
  At 100,000 things in view, the editor's ask (the whole frame, `limit` 2,000) took 32.5 s
  at a load of 41 and now takes 89 ms at a load of 44. A whole frame's 100,000 hits took
  74.4 G instructions and now take 4.65 G; with `limit` 500, 72.0 G and now 0.11 G. Each
  quad looked for its thing's hit among the hits found so far, which grew with the square
  of the things drawn; now it finds it at once. `frame.in {entities}` answers only the
  things named, by name or id: where a picked thing is drawn, in 0.15 M instructions at
  1,000 things and at 100,000 (0.03 ms at a load of 44). Without a `limit`, `frame.in` now
  answers at most 10,000 hits and says in `more` how many it left out. A frame with fewer
  hits is answered as before, byte for byte. Measured with release `frost serve`, warm, on
  an Apple M4 Max. No recorded checksum moves.
- **A big scene loads twice as fast, read by the engine's own reader**: the common forms in
  a scene (a thing's header, one-line tables, plain numbers and texts) are read directly
  from the text. Anything else goes to the general TOML parser, so every error reads as
  before. A scene of 1,000,000 things now loads in 1.2 s and 24.0 G instructions. Before
  this change it took 2.7 s and 48.6 G, which is where the entry below left it (release
  `frost serve` loading the scene and answering one count, an Apple M4 Max at a load of 7).
  An export gives the reader only to the player of a game that loads 64 KB of scene text or
  more at once: a scene with what it includes, or every streamed cell. That player is
  2.4 KB (WebGPU) and 3.2 KB (WebGL2) larger to download with gzip (the empty game's web
  players with the reader against without, as an export builds them). A smaller game's
  player has no reader. No recorded checksum moves.
- **A running server notices a saved picture, sound, font or model by watching its file,
  so commands stay fast in a game with many files** (`frost serve`, `frost mcp`): before,
  every command looked at every file of the game. With 10,000 pictures a `world.revision`
  cost 130 M instructions, and now costs 0.2 M (release `frost serve`, a game of 10,000
  pictures, an Apple M4 Max). A file read as bytes (a picture, a sound, a font, a model) is
  now watched on a thread of its own. It is taken in at the first command after its save
  has settled: within about 25 ms for a few files, about 200 ms for 10,000. A command that
  names the file (`assets.cooked`, `assets.from`, `assets.picture`) takes it in at once.
  The game's own text (its project file, scenes and scripts) is still looked at before
  every command. The watch takes about 9% of a core (release `frost serve` left idle for
  8 s with a game of 10,000 pictures, an Apple M4 Max). `frost dev --web` watches the same
  way. No recorded checksum moves.
- **A big game loads in one reading of its scenes**: a scene of 1,000,000 things now loads
  in 2.7 s, where it took 11.1 to 11.6 s. It takes 48.6 G instructions, where it took 158 to
  161 G, and a peak of 0.65 GB of memory, where it took 7.8 GB (release `frost serve`
  loading the scene and answering one count, an Apple M4 Max at a load of 14 to 18).
  Before, a scene was read several times to load it: three of them only to find its
  `include`, and once more for the first list of its things. Its text is now cut into its
  things once, and each group of things is read once. An error in a scene is said as
  before. No recorded checksum moves.
- **An export of a game in C# that did not change takes about a second**: an export keeps
  what loading the game's C# told it (its warnings, and Fusion's reading of each script), and
  the next export of the same files, the same `frost`, SDK and environment loads none of its
  scripts under .NET and says that the game is unchanged since its last export. A game of 300
  scripts: 9.7 s of CPU to 0.8 s (debug `frost`, `benches/bigcs/make.py`, loads of 47 to 49);
  50 scripts: 2.0 to 0.5 s. Any change to a file the game loads (and a new file in a folder it
  lists) loads it as before. To load it for real anyway, remove the folder
  `frost-csharp/loads` of the cache. What is exported is the same bytes. No recorded checksum
  moves.
- **A game's C# under Fusion keeps as much in static fields as it needs, up to 1 GiB**: the
  persistent heap that what static fields hold is made in begins at 4 MiB, as before, and is
  made larger between steps as it fills. A step that asks for more than is left runs again
  from where it began once the heap is large enough, so the game goes on from the step .NET
  plays; before, it stopped the game (E0302, "the persistent heap of 4 MiB is full") with
  what it had written so far kept, and no game could hold more than about 5.3 MiB, nor a
  list or an array of more than 8 MiB. Past 1 GiB (256 MiB in a web page, whose player has
  2 GiB of memory at most) a step is refused in words. In a step that
  may run again, what the script prints shows when the step ends. A desktop or phone export
  made before is refused by the new player ("export it again"). No recorded checksum moves.
- **A big scene is read by the engine's own reader, twice as fast**: the few forms scenes
  are written in (a thing's header, one-line tables, plain numbers and texts) are read
  straight from the text, and anything else still goes to the general TOML parser, so every
  error is said as before. A scene of 1,000,000 things took 48.6 G instructions and 2.7 s to
  load, and takes 24.0 G and 1.2 s (release `frost serve`, the load and one count, an Apple
  M4 Max at a load of 7). An export gives the reader to the player of a game that loads
  64 KB of scene text or more at once (a scene with what it includes, or every streamed
  cell): 2.4 KB (WebGPU) and 3.2 KB (WebGL2) more to download with gzip. A smaller game's
  player has none: its scene loads in milliseconds either way. No recorded checksum moves.
- **A served game takes in a saved picture by watching for it, at any size of game**
  (`frost serve`, `frost mcp`): the game's own text (its project file, scenes and scripts)
  is still looked at before every command. A file read as bytes (a picture, a sound, a font,
  a model) is now watched on a thread of its own, and taken in at the first command after
  its save has settled: within about 25 ms for a few files, about 200 ms for 10,000. A
  command that names the file (`assets.cooked`, `assets.from`, `assets.picture`) takes it in
  at once. Before, every command looked at every file: with 10,000 pictures a
  `world.revision` cost 130 M instructions, and costs 0.2 M (release `frost`); the watch
  takes about 9% of a core then. `frost dev --web` watches the same way. No recorded
  checksum moves.
- **A big game loads in one reading of its scenes**: a scene was read several times to load
  it (three of them only to find its `include`), and once more for the first list of its
  things. Its text is now cut into its things once, and each run of them is read once. A
  scene of 1,000,000 things loaded in 11.1 to 11.6 s, with 158 to 161 G instructions and a
  peak of 7.8 GB of memory; it loads in 2.7 s, with 48.6 G and 0.65 GB (release
  `frost serve`, the load and one count, an Apple M4 Max at a load of 14 to 18). An error in
  a scene is said as before. No recorded checksum moves.
- **Pictures of one size are one draw call, and up to eight sizes drawn together are one
  too** (the 2D guide's "What it costs"): sprites that follow each other with pictures of
  one size are one draw call, whichever picture each shows (the sprites demo's `pages` scene
  of 20,000 sprites: 20,001 draws to 2). This is because each picture is a layer of a
  texture of its exact size on the device. Short stretches that mix up to 8 picture sizes
  are one draw call too (a test frame of 866 such stretches: 866 draws to 1, and 5.51 M
  instructions a frame to 1.07 M; release `frost`, an Apple M4 Max). A ninth size, a picture
  with mipmaps, a stretch of more than 16 sprites of one size, or a sprite over 4,096 pixels
  on the screen still starts a new draw call. Pictures loaded together share a texture with
  room for exactly them. Pictures of one size that arrive one at a time take a few more
  textures, each twice the last, up to 64 KiB of spare room. `frost bench --draw` counts the
  draw calls, and how many of them a new picture size started. No recorded checksum or kept
  picture moves. Natively, the engine's draw tests read each picture's colour back exactly,
  and each fixture and demo that keeps pictures is held to them, within one level in any
  colour channel (`frost test`). In Chrome, two test scenes (two sizes, and nine sizes,
  taken in turn) draw on WebGPU and WebGL2 the very picture they draw natively.
- **Listing a world's things stays fast at any size of world** (`world.entities`,
  `world.query`, `world.revision`; the list an editor or an agent reads): the whole list of
  100,000 things with their parts took 34 to 47 s, and takes under 1 s. A page of 50 things
  took 0.2 s at that size, and takes under a millisecond, at 1,000 things as at 100,000
  (release `frost`, an Apple M4 Max at a load of 74 to 115). Where each thing is written in
  the scene's text is now worked out once, not at every call. A count is answered without
  making the list. `assets.sources` hashes only the files whose note says how they came.
  Every answer is the same bytes as before. No recorded checksum moves.
- **An exported C# game that Fusion compiles plays from its sealed pack**: such a game,
  exported with its files sealed in `game/game.pack` (the default), stopped as it loaded,
  with `E0309`. This hit an export for the web, and an export for a desktop or a phone as
  Fusion's machine code. The cause: what ships in place of each script was written beside
  the pack, not into it, and the player reads only the pack. It is now written into the
  pack, or among the loose files with `--files loose`. Export such a game again. A phone
  export takes the same path; the test that plays such a game in the iPhone simulator and
  the Android emulator has not been run since this fix. No recorded checksum moves.
- **C# coroutines that are waiting cost almost nothing a step, and recorded checksums of
  games with coroutines move once**: a waiting coroutine is now kept by the step it is due,
  not counted down every step. It is neither written nor looked at while it waits.
  (`Coroutine` keeps how many passes have ended, `passes`, and its waits in a heap by the
  pass each is due in, as jobs do.) When each coroutine wakes, and in what order, is as
  before. What the world keeps of a game with coroutines is other numbers, so its recorded
  checksums move once (`fixtures/csharp/coroutines`). Under .NET, what static fields and
  coroutines keep is no longer read value by value through reflection. Each type is looked
  at once, and a step that changed nothing kept is not read at all. With 10,000 coroutines
  waiting, a step under .NET cost 66.3 to 68.9 M instructions, and costs 0.09 to 0.78 M, by
  how busy the machine was (release `frost`, an Apple M4 Max at a load of 6 to 30, steps
  100 to 300, as played). With 10,000 jobs waiting it cost 123 M, and costs 0.49 to 1.03 M
  (the same build, machine, load and steps). As Fusion's machine code, 10,000 coroutines
  waiting cost 538 to 557 k instructions a step (the same build, machine and steps; not
  measured before this change). Record such a game's run again: `frost test --write`
  writes the new checksum. A world saved by this engine before these changes (a snapshot,
  a moment) is put back as it was, under .NET and as Fusion's machine code; Fusion refuses
  one saved by another build of the game, and says why. A game with no coroutine does not
  move.
- **`Order`, `Mask` and pixel-perfect drawing, new things a 2D game may ask for; nothing
  else moves.** `Order = { at, group }` places a thing within its layer before height and
  slot order, and with `group = true` sorts the things under it as one; `Mask = {}` shows
  the things under it only where its own sprite's alpha is half or more (`frost reference
  drawing`).
  `[window] pixel = true` draws the world at the frame's own pixels, fitted by whole
  numbers with bars of the background (the 2D guide's "Pixel-perfect, and a window to look
  through"). Without them
  every game draws as it did: no recorded checksum or kept picture moves. `Order` and
  `Mask` are now the engine's: a game that declared a component of either name renames
  its own (`E0528` names it).
- **C# `async` and `await`, as jobs**: a `static async Job` method waits across
  steps (`await Wait.Seconds(s)`, `Wait.Steps(n)`, another `Job`, `Job.All`, `Job.Any`), kept in
  the world as a coroutine is (`frost reference csharp-flow`). `CW111`'s sentence for `async` now
  names the job; `async void`, .NET's `Task` and `ConfigureAwait` stay refused. A script that
  declared a type named `Job`, `JobBuilder`, `Awaits` or `Awaiting` in the namespace `Coldwave`
  meets the engine's: give it another name. No recorded checksum moves.
- **Fusion's machine code asks the engine with fewer reads**: a call whose texts are
  written in the code (`World.Set(e, "Transform", "x", x)`) has its texts read and its
  field found once, not at every call (Vigil, release `frost`, steps 200 to 1200: 353,783
  instructions a step down to 234,875); and such a `World.Set` of a number or a truth is
  written down by the machine code itself and handed over with the step's other changes, as
  .NET's library does, with no call of the engine (Vigil, release, steps 200 to 1200: 77.3
  engine calls a step to 25.0, 232,249 instructions a step to 212,848).
  Fusion's door speaks ABI 6: export a game with Fusion's machine code again to play it
  with this engine's player. No recorded game moves.
- **A 3D game put back goes on as it went, in any space** (`game.restore`, `game.try`,
  a moment sent to a late joiner, a copy woken, `frost test`'s restore stretch): a hinge,
  slider or weld made again from a snapshot holds its bodies to the very turn it was first
  made at, where Jolt worked that turn out again in other last bits when the bodies had
  been turned (fixtures/kestle's arm; a joint a script made mid-run, put back into a fresh
  game); and a joint's motor is put back with the strength a script last gave it
  (`power`), where it had the strength it was made with. No recorded checksum moves; a
  game that was put back now plays on as it first did.
- **A screen's `Number()` of a prefixed text, and `String()` of the least number, are
  JavaScript's** (UI 2): after `0x`, `0o` or `0b` only digits of that base are read, so
  `Number("0x 42")` (and `"0x+f"`, `"0o-1"`, `"0x0x9"`) is 0 by the screens' rule for a
  text that is no number, where it was 1065; a prefixed number past 2^53 is rounded as
  JavaScript rounds it; `String(5e-324)` is `5e-324`, where it was `4.9e-324`. A screen that
  showed such a text shows JavaScript's answer now; no recorded checksum moves.
- **The engine runs a game's screens (UI 2), not Luau**: what a screen shows and does, every
  recorded checksum and every picture are as they were, in a game in any language. A
  game with screens whose project records `work` sees `frost test` fail with "This game has
  screens: the engine runs them now, where Luau ran them when `work` was written, so its
  scripts do less": its screens' script no longer counts as its scripts' work. Run
  `frost test --write GAME.toml` to write the new work.
- **Screens in Preact TSX with Tailwind classes (UI 2)** (`docs/guide/guides/ui2.md`;
  `frost reference ui`, `looks`, `text`): a scene's `include = ["ui/NAME.tsx"]` is a screen,
  compiled as the game loads into interface nodes and one script, `.frost/ui/screens.luau`,
  which `frost export` ships in `screens/` (never the TSX). Hooks keep their state in the
  world, so a replay, a snapshot and a seek hold a screen as they hold the game; the look
  classes lower onto `Corners`, `Border`, `Halo`, `Gradient`, `Backdrop`, `Rect.alpha` and
  `Look`'s states. Scripts gain `ui.focused()`, the node with the focus; a picture can be cut
  to its box (`Sprite.cover`) and add its light (`Blend.add`, as before). A game with screens
  gets the default `ui_x`, `ui_y`, `ui_accept`, `ui_back`, `ui_prev` and `ui_next` actions
  where its `[ui]` names none, its screens' script runs after the others with what it sends
  heard after the step, and it is laid out after its first `on_scene`, so step 0 shows what
  the screens show. A game's own action of one of those names keeps its keys and drives the
  screens; a file of its own at `.frost/ui/screens.luau` must move. A game with no `ui/*.tsx` file is untouched
  and no recorded checksum moves. Not yet: components shared between files, ids for rows of
  a list made by `map`, a function passed as a prop, a box with an edge and no colour, Tab,
  text entry, the engine's own components in `frost/components`, and C# screens.
- **A loop that asks a sine or a cosine goes four rows at a time** (`frost fusion inspect`;
  docs/fusion-native.md, "Maths in the module"): a loop over a part's rows that asks
  `Maths.Sin`, `Maths.Cos`, `Math.Sin` or `Math.Cos` of a `double` or a `float`, and is
  otherwise of the shape, goes four rows at a time in Fusion's module, every row the bits it
  had. The inspector says "four rows at a time" where it said "one row at a time: it reads a
  number's bits". No recorded checksum moves.
- **The web page pauses, and does what good players do around a game** (`docs/web-page.md`,
  "Around the game"; `[web] pause` and `[web] controls`): Esc while the game holds the
  pointer, the window left after the first press, and P or Esc (when the game binds
  neither) stop the step clock and show a panel with Resume, which takes the pointer back;
  a press that only takes the pointer back is no longer also a press of the game (no stray
  shot); Space, the arrows, PageUp/Down, Home, End and the wheel no longer scroll a page
  around the game while it plays; Tab is the game's only while it holds the pointer; F, M
  and a double-click (in a game with no pointer button) are fullscreen and sound when the
  game binds none of them; a corner mark opens pause, restart, sound and fullscreen. No
  step runs while the page pauses, so no run moves. A game with a pause of its own writes
  `[web] pause = "game"` and hears the pointer go as before; `[web] controls = "none"`
  hides the mark. On a touch screen a game that looks with the mouse's motion gets a look
  surface on the right half (`look = true` in a finger slot): a finger dragged there is the
  mouse moving, and the right half's other buttons are a row above it.
- **A first-person rig is drawn over the world by `ViewModel = { fov = 55 }`** (`frost reference 3d`):
  on the rig's root, it and what is under it are drawn last in the meshes pass with a field
  of view of their own, tested against their own depth alone, so they never reach into a wall; no
  shadow cast, no fog or ambient occlusion. `ViewModel` is declared in every 3D game: a
  game's own component named `ViewModel` must be renamed. No run moves.
- **Frosted glass, see-through sheets and light behind the interface** (`frost reference drawing`,
  the UI guide's "Glass"): `Backdrop = { blur, saturate }`, declared in every game, makes a box
  glass: what is drawn under the lowest layer a scene puts one on is blurred once a frame and
  shows under the box's fill. A game's own component named `Backdrop` must be renamed. A
  rectangle's fill has an alpha of its own that fades nothing else (`Rect.alpha`); a gradient
  can run round a point (`radial`, `x`, `y`, `r`); a border can carry a line of light along
  its top (`light`). A game with none of them draws the same bytes; no recorded checksum moves.
- **C# runs loops on threads with the engine's `Parallel`, and refuses .NET's other ways**
  (`frost reference csharp-flow`): `Parallel.For` and `Parallel.ForEach` run each iteration on the
  engine's pool, the same bits on any number of threads, when it writes only its own row
  (`CW111` otherwise). `Task`, `async`, `await`, `Thread`, `ThreadPool`, .NET's `Parallel` and
  PLINQ, which ran on .NET's threads in an order of their own, are now `CW111`: use
  `Parallel.For` within a step and a coroutine across steps, so `W0316` now warns a game for
  the web only of files and sockets. No recorded run moves.
- **Boxes look designed, and small text drawn large stays whole** (`frost reference drawing`,
  the UI guide's "How a box looks"): four components, declared in every game, give a
  rectangle (or a picture in one piece) rounded `Corners`, a `Border` inside its edge, a
  `Halo` (a soft shadow, a glow, an inset shadow, a focus ring) and a `Gradient`; a scroll
  view with `Corners` cuts what it shows at its rounded corners. A game's own component
  named `Corners`, `Border`, `Halo` or `Gradient` must be renamed. A text style with `field`
  drawn larger than its size (by `[ui] fit`, a camera, a large window) keeps its fields as
  many times finer and sets its kerned letters on those finer pixels, where they were set
  on the style's own: its glyphs no longer break and its letters are evenly spaced. A style
  drawn at its own size draws the same pixels as before. No recorded checksum moves.
- **A compiled C# loop runs on several threads** (`frost reference export`, C# as machine
  code): on a desktop or a phone, a loop Fusion does four rows at a time whose rows are
  each their own runs in fixed chunks of 4,096 rows on the machine's cores (at most 8),
  to the same bits on any number; a page runs them on its one thread.
  `FROST_SCRIPT_THREADS=N` (1 to 8) says how many for `frost`'s verbs, as for `Parallel`
  (`E0582` otherwise). Fusion's door speaks ABI 5: export a game with Fusion's machine code again
  to play it with this engine's player. No recorded game moves.
- **A new template, Flint**: `frost new mygame --template flint` makes a first-person target
  range in 3D (mouse look with the pointer held, a pistol, three waves of targets, a
  walkway up a ramp). No game of yours changes.
- **A look is drawn at its newest step while the game holds the pointer**
  (docs/display.md, "Smooth motion"): a live picture is drawn between the last two steps,
  and that put a camera turned by the mouse up to a step behind it (10.4 ms on average,
  16.7 at worst, at 60 and 120 Hz). While `input.capture` holds a pointer, each thing with
  a `Camera`, and what it is under, is drawn turned as its newest step left it; its place
  is still drawn between. Only the live picture changes: no step, checksum, recording or
  shot moves. A game that wants its camera turned between while it holds the pointer has
  no switch for it yet.
- **A page holds the pointer on the press that asked for it** (`frost reference input`,
  `input.captured`): a game that calls `input.capture(0, true)` in the step after a click
  or a key (a START button, a click to resume) now has the browser's pointer lock at once,
  while that press still counts as the person's (`navigator.userActivation`); before, the
  page waited for another press, so a player clicked twice and the second click was also
  a shot. A browser that refuses still locks at the next press, as before. Desktops and
  recordings are unchanged: no run moves. A page of your own keeps the old behaviour by
  leaving its `capture` function as it was.
- **C# coroutines run, and the world keeps where each stopped** (`frost reference csharp-flow`,
  Coroutines): a `static` method that returns `IEnumerator` with `yield return` in it,
  started with `Coroutine.Start(Open(door))`, goes on after `Step` each step its wait is
  over (`yield return null`, `Wait.Steps(n)`, `Wait.Seconds(s)`), on .NET, in a page and as
  Fusion's machine code alike; a snapshot, a seek and a save put it back. `CW108` now
  refuses only what no world can keep, with what to write. `Coroutine` and `Wait` are the
  engine's names: a script's own class of either name is `CW102`. No run moves.
- **Ambient occlusion is worked out at half the frame's size each way** (`[render] ao`,
  `frost reference render`): `ao` and `ao_rough` are a quarter of the frame's pixels, and the
  lit pass brings the occlusion back to each of its pixels by how far ahead its surface
  is, so a thing's shade stays off what is behind it. A quarter of the cost, which was
  most of a large frame's. Pictures with ambient occlusion move by a level or two; no
  recorded run moves.
- **A desktop game draws its 3D scene with at most 2560 by 1440 pixels too** (`docs/display.md`,
  "The pixel budget"): a shipped game's window maximised or full screen on a large screen
  draws its scene smaller and brings it to the window, with the interface and text at
  every pixel, and fewer pixels while the graphics card is behind, as a page does. A
  window of 1280 by 720 points on a two-pixel screen is within it and draws as before; so
  do a held game, a phone, and the windows of `frost dev` and `frost run`. No run moves.
- **A game in C# has unit tests: xUnit and `dotnet test`** (`frost reference csharp`,
  "Testing your C#"): `frost add tests` writes an xUnit project into `tests/`, whose tests
  load the game headless, hold its inputs, step it and assert, and with `fusion: true` hold
  every `[FusionCompile]` class to .NET at every step. `frost test` runs them beside the
  recorded run and says both on the game's line; a game with no `tests/` is tested as
  before. `frost serve --fusion` serves a game with its marked classes as Fusion's machine
  code. No run moves.
- **A saved C# script reaches a `frost dev --web` tab as it plays** (docs/guide/guides/csharp.md,
  While you work): it is compiled for the page's .NET and swapped in with the world and its
  `[State]` kept, where the page used to be exported again and loaded afresh. The page
  `frost dev --web` serves runs every class on .NET, `[FusionCompile]` ones too, untrimmed;
  `frost export web` is as it was. Under `frost dev`, `frost serve` and the editor,
  `script.reloads`' `ms_to_step` and `ms_to_screen` now count the C# compile (they started
  after it), `ms_compile` says it apart, and `state` names each `[State]` field a save let go,
  started again or converted; the reload line says both. No recorded run moves.
- **An export seals the game in one file, `game/game.pack`** (`docs/export.md`, "One sealed
  file"; `frost reference export`): every target writes the game's files, the same bytes, into
  one pack beside the player in place of `game.toml`, the scenes and the scripts as files, and the
  player refuses a pack changed by a byte (`E0803`). A tool or a page that read an exported
  game's files (`game/game.toml`, `game/main.luau`) finds `game/game.pack` instead: write
  `[export] files = "loose"` in the project file, or export with `--files loose`, to have the
  files as before, byte for byte. `frost dev`, `frost run` and the editor read the game's own
  files as before. No recorded run moves.
- **A live picture is drawn between the last two steps** (`docs/display.md`, "Smooth
  motion"): where things are, their turns, the lens, poses, specks and a material's
  `clock()` are drawn as far between the step before and the step the game is at as real
  time has gone into the next, and a frame's time is the display's (the browser's frame
  time on a page), so motion is even at 60, 120 and 144 Hz. A live picture shows the game
  up to one step (17 ms) behind it. Held, driven and read-back pictures are the step
  itself; no step, checksum or run moves. In a page a scene drawn under the pixel budget
  is at 1, 0.75 or 0.5 each way, never a scale between.
- **A scene saved by hand keeps the game running** (`frost reference core`; the editor's
  Code page): under `frost dev`, `frost serve` and in the editor, a scene saved with other
  values in its things' fields has them written into the running game, as a client's
  `world.apply` writes them, and the game goes on from its step with its scripts' state;
  a comment or a layout change loads nothing. A thing added, removed or renamed, or a part
  added or removed, starts the game again from its files, as every scene save did before.
  An exported game, and a page under `frost dev --web`, start again as before. No
  recorded run moves.
- **A 3D game in a page draws its scene with at most 2560 by 1440 pixels** (`docs/display.md`,
  "The pixel budget"): on a large screen at two pixels a point the canvas has
  twelve million, and the scene is now drawn smaller and brought to the canvas, as
  `[render] scale` does, with the interface and text at every pixel; fewer, down to 1280 by
  720, while the graphics card is behind the display. `frame.scale()` reads what the game
  asked; a canvas of 1280 by 720 or fewer, a held page and a driven one draw as before. No
  run moves.
- **A model plays another model's clips** (`frost reference animation`, `[poses]` `from`,
  `[rigs]`): `strike = { seconds = 1.5, from = "art/library.glb" }` gives every model with
  no clip `strike` that file's, bound once as the game loads by joint names or by the
  names `[rigs]` maps, each joint turned as the clip's turns from its rest and the hips'
  move scaled by their height. A model's own clip of that name wins. No recorded
  checksum moves.
- **3D specks take pictures, sheets, spin and trails** (`frost reference animation`,
  Emitter): `image`, `frame` and `clip` paint a 3D speck's square as they do a 2D one,
  `turn`, `spin` and `trail` work in 3D, and a sheet of `cells_across` by `cells_down`
  cells (in an `image`, or a `model`'s picture whose uvs cover its first cell) plays once
  over a speck's life. All default to what was: no run moves.
- **A page shows a 3D game's first picture without waiting for every pipeline**
  (`docs/web-page.md`, "When the game is seen"): a pipeline is built when a frame first
  draws with it (with WebGPU the rest are built after the first picture, beside the page),
  and a frame with one not built yet is not shown. The loader stays until the first
  picture, and a live game's clock (and the splash's) starts with the first picture shown,
  on every platform, not when the window opened: a game is not played behind an empty
  screen. The player's line is now `N of M pipelines built for it`. No recorded checksum
  moves.
- **A model's second uvs are kept, and a material reads them** (`frost reference render`,
  A material's own pictures): a glTF primitive's `TEXCOORD_1` was dropped and said by
  `frost check` (W0460); it is now cooked with the model (the model importer's version is
  13, so a game's models are cooked again once) and a material reads it as `uv2`. W0460
  now names a third uv set, not a second. Nothing is drawn differently. The same change
  gives a material two pictures of its own (`pictures = [...]`), eight more
  numbers (`Material.p8` to `p15`, read by `more()`) and the step's clock (`clock()`);
  no recorded checksum moves.
- **`frost doctor` looks at a phone's tools only when they are wanted** (`frost help
  doctor`): on a machine with no Android SDK it said three things to fix and exited 1.
  Android's checks (SDK, adb, NDK, Java, emulators, phones) and iOS's (Xcode, simulators,
  signing) are now `skip`, with how to have them, unless `--android` or `--ios` asks for
  them or the game named, or the one in the folder it runs in, is made for that phone
  (`profile = "phone"`, or an `[android]` or `[ios]` table). It exits 0 when every check
  run is ready. No run moves.
- **A 3D game's physics runs on threads in a page too** (`docs/web-page.md`, "Threads";
  `frost reference project`, `[physics] threads`): a web export of a game that asks for
  threads has a threaded player beside the plain one (`gpu-threads/`, `gl-threads/`), and a
  page its host serves cross-origin isolated plays on it, to the same checksums; any other
  page plays the plain player as before and says why in the console. `frost dev --web` and
  `frost play` now send the two headers that isolate a page. A game that asks for no
  threads is exported as before. No recorded checksum moves.
- **A 2D camera frames like a camera operator** (`frost reference 3d`, Follow; `drawing`,
  Shake). A 2D `Follow` gains a dead zone (`dead_w`, `dead_h`), a soft zone (`soft_w`,
  `soft_h`), `speed_y` for up and down, look-ahead (`ahead`), a frame held `within` a
  thing's box or polygon collider, and a `tag` whose things it frames with `fit` easing
  the zoom. All default to what was: no run moves. `Shake` (trauma, seeded) is declared
  in every 2D game: a game that declares its own `Shake` must rename it.
- **Particles 2: specks from shapes, along curves, pushed, pictured and trailed**
  (`frost reference animation`, Emitter). New `Emitter` fields: `rate` lets specks go by
  itself; `shape` (`circle`, `ring`, `box`, `line`, sized by `w` and `h`); `sizes`,
  `colors`, `alphas` and `speeds` curves over a speck's life; `drag`, `radial` and
  `vortex`; and in 2D `image`, `frame` or a project `clip` to draw each speck as a
  picture, `turn` and `spin`, and a `trail`. All default to what was, so no run moves. A
  game may now have 16,384 specks alive at once, not 4,096: an `emit` that was refused
  with `E0560` between the two now lets them go. A shape or curve that cannot be read is
  `E0563`.
- **A web game asks for a browser of the last few years first** (`docs/web-page.md`, "Which
  browser"): the web players' physics, Box2D and Jolt, is now compiled with WebAssembly's
  128-bit SIMD, and a heavy 3D game's physics step takes about a sixth less in a page. A page
  asks the browser before it fetches the game, and one older than Safari 16.4 (iOS 16.4),
  Chrome or Edge 96 or Firefox 100 sees "This game could not start" with those versions,
  where it had a page that broke as the player compiled (Safari 15.4 to 16.3 played a game
  without SIMD; the rest already needed those versions). No recorded checksum moves.
- **`Acts` and `Layer` are declared in every 3D game: characters that act** (`frost
  reference animation`). `Acts = { name = "knight" }` plays the states of the project's
  `[acts.knight]` (clips or blends, transitions with a fade on conditions of the thing's
  fields and events), and a thing with a `Pose` and a `Layer` lays its pose over another's
  joints from one down, or adds a clip's change. A `[poses]` entry with `clips` is a blend
  by one number or two, which `Pose.x` and `Pose.y` (new) place. A game that declared its
  own component of either name must rename it. A `Gait` beside `Acts` measures and leaves
  the pose to them. No recorded checksum moves.
- **A script error can end on the game's own card** (`frost reference project`,
  `fatal`): an exported game whose script failed in a step stood paused at the error, with
  nothing a game could show or do. A project that names a scene `fatal = "fatal.toml"`
  now has it shown in place of its own when that happens, on desktops, phones and the
  web, a `Text` whose `source` is `"error"` saying the error; a tap, a click, a key or a
  pad's button starts the game again from its first scene, with the person's saves.
  `frost run`, `frost test` and `frost dev` stop at the error as before. A game that names
  no card plays as before. No run moves.
- **A written finger slot over a button keeps its finger in a game with no pointer**
  (`frost reference input`). Since r463 a slot written in `[input] fingers` left a finger
  that lands on a shown `Button` to the pointer; in a game with no `[input] pointer` that
  finger then reached nothing, so a tap on such a button did nothing. Now the slot keeps
  it there, as before r463. A game with a pointer is as it was. The templates with a menu
  or a START (Embers, Ballast) now declare `[input] pointer` and `[ui] press`, so a click
  or a tap on their buttons uses them. No recorded checksum moves.
- **A model loses nothing silently, and two glTF misreads are fixed** (`frost
  check`, W0460): what a glTF file holds and the engine does not draw (morph targets, a
  second colour set, eight joints a corner, lines and points, material extensions, other
  scenes, GPU instancing, as well as second uvs, cameras and lights) is each said by model
  and by material, with what the game will look like for it. A masked material whose
  cutoff is 0 now cuts nothing, as glTF says (it cut the pixels of alpha 0), and a
  model's material named `unlit` is lit (it was drawn as the engine's own unlit speck).
  `frost run --shot F.png --beside REF.png` writes the frame beside a reference picture.
- **A tuning value says what it changes, and every picture says which were set** (`frost
  reference project`): `about = "..."` beside a `[tuning]` entry is its one line,
  listed by `frost check --tuning`; `frost test` and `frost bench` take `--set NAME=VALUE`
  as `frost run` does (and `tuning.` before the name may be left out); a picture of a game
  tuned otherwise than its project says carries those values in its PNG text `frost set`,
  and `frost run --compare NAME=VALUE` writes each shot beside the same shot with that
  value set and their difference. A picture of the project as written is the same bytes
  as ever. No run moves.
- **Fusion's code stops at the same depth of calls on every route**: a compiled method
  that called itself past 500 deep stopped as machine code at wasm2c's own count but ran
  on in a browser, as deep as the page's engine allowed. Now every route stops the step
  past 500 nested calls, on the line that called, with "Fusion stopped: its calls nested
  deeper than 500". Fusion's door speaks ABI 4: export a game with Fusion's machine code
  again to play it with this engine's player. No recorded game moves.
- **3D specks can be round, soft or a game's model, and fade into haze** (`frost
  reference animation`, Emitter): `Emitter.soft` (0 to 1) makes a speck round, its rim
  faded over that part of the way in, and `Emitter.model` draws each speck as a game's
  model, its +z to the eye and its picture read, unlit. Specks now fade into haze or the
  air as a surface there does: the light one adds to nothing, what one covers to the haze.
  A game with no haze, or whose specks are nearer than its `haze`, draws as before.
- **A 3D mover rides what is moved under it after the physics** (`frost reference
  physics`): a mover standing on a collider under a `Parent` with no `Body` (a beast's
  back, a deck, a collider on a joint), or on anything a script or a clip moved after the
  physics, was left behind and slid off, since such a collider is put in place with no
  speed. Now it is carried with that spot in the same step, after the scripts and the
  animation and before `Follow`, and turned with it about up; a `Gait` on it or under it
  sees only its own walk. A mover on a body moved by its own speed is carried as before.
  A run moves only where a mover stood on such a thing.
- **A script is told when a gamepad comes or goes** (`frost reference scripts`,
  `events("pad_came")`): a pad unplugged in the middle of a game left its player standing
  and the game none the wiser. Now `events("pad_gone")` and `events("pad_came")` say it,
  with the player's number as `value`, natively and in a browser; a pad that is there as
  the game starts comes at its first step. They are input, recorded under `[input]
  activity` (`{ step = 40, event = "pad_gone", player = 0 }`), so a run replays them and
  `frost run` says one from a recording. A game that does not listen plays as before; a
  run recorded live with a pad plugged in has the entry and old recordings are as they
  were. No run moves.
- **A phone's warning that memory is low is heard** (`frost reference scripts`,
  `events("memory")`): Android's was only logged and an iPhone's never heard, so a game
  that kept too much was ended by the system without a word. Now the player lets go at
  once of what the engine can make again (the scripts' garbage, every glyph page but the
  first, the pool of poses, and the pixels of every picture on the graphics device,
  which draws from its own copy and has each read again from its file if it is ever
  new), says how much (`memory is low; let go of N KB`), and a
  script reads `events("memory")` at its next step to drop caches of its own. The event
  is input, recorded under `[input] activity`. A game that does not listen plays as
  before, and every picture is the same picture. No run moves.
- **A phone turned while a game plays gives it the new safe insets** (`frost
  reference scripts`, `events("reshaped")`): a game under a phone's notch and home bar
  (`[window] safe = "under"`, the phone profile's) took its insets once, as it started, so
  a phone on its side turned over left the HUD under the cutout. Now the player hands the
  game the new insets at its next step and the game goes on: `frame.safe()` (C#:
  `Frame.Safe`) answers them, the interface's anchors and the made touch controls move
  clear, and a script reads `events("reshaped")` to place again what it placed itself. A
  game that reads `frame.safe()` once and keeps the answer should read it again on that
  event. The turn is input: `[input] activity` records it with its insets, and `frost run
  --safe L,R,T,B@STEP` makes one. A run with no turn is as it was. No run moves.
- **A text in one of the game's styles reads markup, and a style has a slant, a spacing
  and a line** (`frost reference drawing`, Text):
  `<color=ffcc00>`, `<size=1.5>`, `<style=italic>`, `<icon=coin.png>` and `</>` in a
  `Text` beside a `Font` are marks, never letters; `<<>` writes a `<` before what would
  be one. A text that held one of these forms as letters now draws it as a mark: write
  `<<>` in place of its `<`. `[fonts] italic = { ..., slant = 0.2, spacing = 0.1,
  line = 1.5 }` leans, spaces and leads a style. Any other text draws as it did.

- **A text style can be kept as distance fields, and such a text has an outline and a glow**
  (`frost reference drawing`, Text): `[fonts] title = { files = [...],
  size = 40, field = 8 }` keeps the style's glyphs as fields reaching 8 pixels, sharp at
  any `Text.size`, Scale and zoom; beside its Text, `Outline = { color = 0x000000,
  width = 3 }` draws the letters' edge moved out, and Shadow has `blur` (with `x = 0,
  y = 0` a glow). A style with no `field` is the pixels it was. `Outline` is now the
  engine's own component in a 2D game too (it was in 3D): a 2D game that declared its own
  `Outline` under `[components]` must rename it (`E0528`).
- **A node can be a scroll view** (`frost reference ui`, Views):
  `Scroll = {}` on a node with a size moves the nodes it places by its `y` (or `x`), kept
  to how far they reach, and draws and presses them only inside its box; the focus moved
  out of sight brings its node back into it. `Scroll` is now the engine's component: a
  game that declared a component of that name under `[components]` renames its own
  (E0528). The interface's Inherit has four more fields, the clip, which change no
  recorded checksum.

- **A game sums its whole mix to one channel** (`frost reference sound.mono`):
  `sound.mono(true)` in Luau, `Sound.Mono(true)` in C#, for a "Mono audio" switch in a
  game's settings: after the mix and the master volume, both sides are the mean of left
  and right, music, loops and panned sounds included, eased over a few milliseconds so the
  switch makes no click; `sound.mono(false)` is the mix as it was. On a desktop, a phone,
  a web page and in `frost run --wav`. Output only: in no world, checksum or snapshot's
  world; a game put back sounds as it did then. `audio.requests` and `--sounds` list the
  request as `mono`. A game that never asks is heard as before, sample for sample. No run
  moves.
- **A label can show the frame rate measured** (`Text.source = "fps"`): a Settings
  row such as Show FPS had nothing to show, since a script reads only the rate it asked
  for (`frame.fps`). A `Text` whose `source` is `"fps"` shows the pictures the screen
  showed over the last second, written by the engine as it draws, never into the world:
  no script reads it and a recorded run replays the same on a fast machine and a slow
  one. A picture taken off-screen (`frost run --shot`, `frame.capture`) shows the rate
  the game asks for. No run moves.
- **3D specks can be smoke** (`frost reference animation`,
  Emitter): `Emitter.add` is honoured in 3D as in 2D, so `add = 0` makes specks that cover
  what is behind them (smoke, dust, mist) where they only added their light before; once
  one covers, every speck is drawn farthest first. A new `Emitter.fade` (0 to 1) thins a
  speck away over its life, in 2D and 3D. An emitter that leaves `add` at 1 and `fade` at
  0 draws as before; a 3D emitter that set `add` below 1, which did nothing, now covers.
  A `Mesh` drawn as the engine's `speck` is now faded by its `Opacity`. No run moves.
- **Fusion compiles .NET's own vectors written by hand** (fusion-native.md, "Vectors
  written by hand"): a `[FusionCompile]` method that writes `Vector128<float>`, `<int>`,
  `<uint>` or `Vector4` now runs as Fusion's machine code and on the web where it ran under
  .NET before, each operation one vector instruction and the same bits as .NET's. `Dot`,
  `Length` and `Sum` of floats, and floats seen as bits, are still refused by name. No run
  moves.
- **A material may say what each light gives its surface** (`frost
  reference render`, Materials that light themselves): `[render.materials] toon = { light =
  "toon.wgsl" }` names one WGSL function, `fn light(n, seen, towards, radiance, reach,
  base, p) -> vec3<f32>`, called for the sun, each light near and the moon in place of the
  engine's own: a cel look bands a light with how much of it gets past what casts shadows
  (`reach`), so a cast shadow has a band's edge. Ambient light, `Emission`, haze, fog and
  outlines stay the engine's. A material may now name `light` alone; one that names none of
  the three is refused in new words. A material with no `light`, and every game with no
  material, draws as before. No run moves.
- **The first picture a process draws is the picture every later one is**:
  a picture that is read back (`frame.capture`, the shots of `frost test`, `frost check
  --shots` and `frost run --shot`, a player's `--picture-at`) is drawn again, once the
  graphics card has finished it, when it holds a pipeline's first draw of a mesh or a
  picture. On an Apple card such a first draw read the levels of its pictures otherwise
  at the edges of surfaces: the first frame of a large 3D game was up to 24 levels apart
  there from every frame after it, and from other first frames, so a game's first shot
  failed now and then. A held shot taken as such a first frame may now differ from what
  is drawn: look at the new picture and accept it (`frost test --write --accept-shots`).
  No run moves.
- **A picture of any size goes into blocks** (`frost reference optimize`, Graphics
  memory): in a game with `[pictures] sprites = "blocks"`, a sprite's or tilemap's picture
  whose sides are not multiples of 4 pixels was kept as its pixels; now it is cooked into
  blocks like the others, where they are faithful to it, a quarter of the graphics memory.
  Its last blocks run past it, so a sprite with a `Repeat` whose part runs past such a
  side is refused (`E0557`): name that picture in `plain`, or give it sides that are
  multiples of 4. Pictures no longer need padding by hand. A game that does not ask for
  blocks draws as before. No run moves.
- **A limiter on the mix, and a low-pass a script moves on a loop**
  (`frost reference sound.loop`, `frost reference project`): `[sound] limit = 0.8` holds the
  sum of everything heard under that part of full scale, turning it down smoothly where
  it was cut off at 1 (`W0438`); the sum is then heard 5 ms later. `sound.loop(name,
  { cutoff = 380 })` and `h:set{ cutoff = 2000 }` (C#: `Sound.Loop(..., cutoff: 380)`,
  `loop.Set(cutoff: 2000)`) put a low-pass on a loop, in Hz, eased between steps; 0 takes it
  away. On a desktop, a phone and in `frost run --wav`; a browser's page has neither yet and
  plays such a game without them. A game that asks for neither sounds as before, sample
  for sample. No run moves.
- **An outline keeps its whole width in a picture of any size** (`frost reference
  render`, Outlines): `Outline.width` is in units of the frame (`[window] size`), the same
  share of the picture on any screen, and so it was pushed out; but what hides the line
  counted that width in pixels of the picture, so in a window or a `--size` larger than
  the frame the line along a thing's foot and before a slope went thin or missing, and at
  a `[render] scale` under 1 a post before a thing hid less of its line than it should.
  Now both count units of the frame. A game never needs the picture's size. At the frame's
  own size every picture is the same, byte for byte. No run moves.
- **A node of the interface turns, with what is in it** (`frost reference ui`,
  Turning): `Node = { turn = -1.5 }` draws a card turned about its middle, in degrees
  anticlockwise, and every node in it with it, its `Rect`, `Sprite` and `Text`; a turn in
  a turned node adds to it, and the pointer presses each node where it is drawn. In a 2D
  game and a 3D one. `ui.tree` answers each node's `turn`. Left out, every interface is
  laid out, drawn and pressed as before. No run moves.
- **An Android phone is told the rate a script asks as the game runs**: `frame.fps(30)`
  (a battery saver) now also tells the system 30, where only `[window] fps` was told, so
  the screen itself slows down; asking 0 tells it 60 again. An iPhone is told only the
  project file's rate, as before. No run moves.
- **Fusion writes more of a game's loops four rows at a time, and says which**
  (docs/fusion-native.md, "Four rows at a time", "The inspector"): a loop over a part's rows
  or over an array or a list may now hold `if`s, small methods with several `return`s,
  `Math.Min`, `Max`, `Floor`, `Ceiling`, `Round`, sums kept between rows, the counter as a
  number and any start and end, and still be SIMD, with the bits .NET gives.
  `frost fusion inspect GAME.toml` lists each loop of the game's scripts as four rows at a
  time, or one with the first thing in the way. There is no switch for fast maths. Nothing
  to write; no run moves.
- **A pass rings what a range of layers draws** (`frost reference render`, the
  frame graph): `{ name = "rings", draw = "outline", from = 10, to = 19 }`, put before the
  pass that draws those layers, lays an ink line inside a white rim round every shape they
  draw, as wide at any zoom, for a 2D game's High contrast. `ink`, `rim` and `widths` are
  the author's; a shape fainter than `threshold` gets none. A `Pass`'s `strength` turns it
  down or off, and off the frame is the one with no outline, byte for byte. No run moves.
- **A game in C# that Fusion compiles whole can ship Fusion's code, with no .NET**
  (docs/fusion-native.md): "whole" is every method of every script and of its libraries,
  marked `[FusionCompile]` or not, and such a game ships Fusion's code on desktop, iOS,
  Android and the web when its project says `[csharp] fusion = "native"`. The default is
  unchanged (.NET's; on the web a game whose every script is marked is Fusion's module, as
  before): Fusion's library of the open world measured larger than .NET's, and its speed
  is not measured yet. `frost check` and `frost export` say each script's way and
  why. A Fusion script's `OnRestore` is called after a put back, as under .NET. The step's
  arena is 8 MiB and the persistent heap 4 MiB (were 4 and 1). No run moves.
- **A model or picture refused for how it was packed names public tools**: a
  Draco-packed model, a KTX2 picture too large or broken, and a model's KTX2-only texture
  say to pack again with gltfpack (or glTF Transform for Draco). The codes are the same.
  No run moves.
- **An outline runs along a thing's foot, as wide down its edges as at the top**
  (`frost reference render`, Outlines). Where a thing stands on the floor its line runs along
  the foot, and a box's edges keep their width down to the floor; a face seen aslant is
  lined as its edge is. A game whose scenes or scripts name `Outline` draws how far ahead
  every surface is each frame, shared with `ao`. Its pictures move; no run does.
- **An export's `licences.txt` lists what the compilers build in**: the Rust
  standard library in every player; Emscripten's runtime, musl and LLVM's libc++ in a web
  export; the NDK's libc++ in an Android one; and .NET's runtime, with its third-party
  notices, where a game's C# is compiled ahead of time for a desktop or a phone. Each with
  its project's own licence text, kept in `scripts/licences/` and built into `frost`.
  Nothing to write; no run moves.
- **Coldwave is licensed under the Coldwave License** (`LICENSE`, `NOTICE`;
  coldwave.sh/license), where it was MIT or Apache-2.0: free for any game, commercial
  included, and not to be sold as a game engine. An exported game's `licences.txt` now
  starts with the engine's licence and NOTICE (texts 1 and 2), since the game ships the
  player; the libraries' texts are numbered after them. The splash stays a game's choice:
  `[window] splash = false`. No run moves.
- **A number's bits read the same on every machine** (docs/fusion-native.md, "Reading
  the bits"). `BitConverter`'s reading of a `float`'s, a `double`'s or a `Half`'s bits (its
  `...Bits` methods, `GetBytes`, `TryWriteBytes`) gives the engine's one not-a-number for any
  not-a-number, on every route, where it gave the processor's own sign and payload, which
  differ between Arm and x86. Every other value reads its own bits, as before. Fusion
  compiles these calls where it refused them. Taking one as a delegate is refused (CW110):
  call it, in a lambda if needed. A game that read a not-a-number's bits reads other bits,
  and its run may move; no recorded run of the engine's moves.
- **A packed skinned model with no `Pose` stands at its rest**. A packer that
  quantizes a skinned mesh (gltfpack, among others) puts the undoing of it in the skin, so the
  cook now places a skinned mesh where its skin binds it, not where its node is: such a
  model never posed was drawn, culled, picked and collided with at the wrong size and
  place, and now is the model, as it is when posed. An unpacked model cooks to the same
  bytes. No run moves.
- **Fusion calls a script's `OnScene`** (docs/fusion-native.md, "As a scene starts").
  A game Fusion compiles runs its script's `OnScene` as each scene starts, on every route,
  where an `OnScene` of a marked class was compiled and never called before; one in a class
  not marked, in a script Fusion compiles, is refused with its reason. A part may be handed
  twice in one call (in a bundle and alone), `var a = f.Part;` names a bundle's part, and
  `Scene.Name()` is Fusion's. No run moves.
- **Outlines** (`frost reference render`). `Outline = { color = 0x000000, width = 2 }` on
  a 3D thing, or on a thing it is under, draws a line round it `width` pixels of the frame
  wide, near or far: its hull, pushed out along smoothed normals the cook now bakes into
  every model (the model importer's version 11, VMSH 6: models are cooked again once). The
  engine owns the name `Outline` in a 3D game: a game that declared its own must rename it
  (`E0528`). A game with no `Outline` draws the same picture and no run moves. A mesh a
  script builds is smoothed for its outline as a model is. A game whose scenes or scripts
  name `Outline` makes the line's pipelines as it loads, not the first time one is drawn.
- **Fusion keeps .NET's write buffer** (docs/fusion-native.md, "The write buffer").
  In a step Fusion compiled, a change the engine refuses (`World.Set` of names written in
  the code, `Spawn`, `Send`, `Timer`, `Place` and the rest .NET's library writes down) is
  refused where .NET refuses it: at the next `World.Placed`, `Bone`, `Screen.Project` or
  `Ray`, where `catch (EngineError)` takes it, or when the step ends, naming the change's
  line, with the changes asked after it dropped. It stopped the step on the line that asked
  before. `catch (EngineError)` is compiled around anything; a virtual method may take a
  value by `ref` and give one by `out`; `foreach` goes over `a.Concat(b)`. No run moves.
- **A script builds meshes, and a collider is made from one** (`frost reference
  render`, Meshes a script builds). `mesh.make(name, { points, triangles, normals?, uvs?,
  colors? })` (C#: `Mesh.Make`) keeps a mesh in the world, drawn by a `Mesh` whose `file`
  is `name` and collided with by a `Collider` of shape "mesh" or "hull" beside it;
  `mesh.rewrite(name, points, normals?)` (C#: `Mesh.Rewrite`) moves its corners, every
  step if wanted, with no new buffer on the device. A mesh is world state: the checksum
  covers it, so a game that builds one has a checksum of its own, and a game that builds
  none keeps the one it had. A `Mesh.file` with no `.glb` or `.gltf` that is no shape now
  names a script's mesh: such a name in a scene is no longer read as a file (E0401) but is
  E0438 while no script built it. `mesh` is a new global: a script's own `mesh` hides it.
  No run moves.
- **A 3D collider can be made from a model, and a cast or an overlap can be a ball or a
  capsule** (`frost reference physics`). `Collider.shape = "mesh"` is the triangles
  of the thing's own `Mesh` model (level geometry: static or kinematic) and `"hull"` the
  convex hull of its corners (a prop, any body); `physics.cast("sphere", ...)`,
  `physics.cast("capsule", ...)` and the same for `physics.overlap` (C#: `CastSphere`,
  `CastCapsule`, `OverlapSphere`, `OverlapCapsule`) ask with a ball or an upright capsule.
  A game whose `Collider.shape` was "mesh" or "hull" was refused (E1102) and now loads; a
  model the project lists under `models`, or a mesh or hull collider draws, now restarts
  the game when saved under `frost dev` where it was swapped in place. No run moves.
- **Atlas v2, and clips of an atlas's frames** (docs/atlases.md). An
  `.atlas.toml` may say `trim = true`, `rotate = true` and `page = N`, and is then packed
  tightly; a frame keeps its first size, so a sprite on it is sized and placed as before and
  nothing jumps. Frames that do not fit the largest page now go on another page, where
  `E0530` refused them (it now refuses only a frame larger than a page). `[pivots]` gives
  frames the point that stands on `Transform`. A `[clips]` entry may play an atlas's
  `frames` by name (a pattern, a range or a list), and every clip may say `order =
  "reverse"` or `"pingpong"`. An atlas that asks for none of it cooks to the same bytes as
  before and no run or shot moves.
- **A 2D game's pictures can be cooked into blocks** (`frost reference optimize`,
  Graphics memory). `[pictures] sprites = "blocks"` cooks every sprite's and tilemap's
  picture and every atlas into a KTX2 file of blocks, which the player makes into the
  device's own as the game loads (ASTC, BC7, ETC2): a quarter of the graphics memory.
  `frost run` and the editor draw the same blocks, so shots show what ships. A picture
  blocks would change visibly keeps its pixels (pixel art, with `filter = "nearest"`), as do
  one whose sides are not multiples of 4 and one `plain` names. Left out, nothing changes;
  `frost check --costs` now counts a sprite's picture as one blocks could hold. No run moves.
- **A landscape game on an iPhone gets the safe area at its sides**. The window is
  now made in the phone's scene, so its insets follow the scene's orientation: a game on
  its side is told the island's and the other side's insets, not the top and bottom of a
  phone held upright. A game that placed its interface by the old, wrong numbers moves.
- **`frost` compiles a C# script with the symbols the .NET SDK defines for a shipped build**
  (docs/csharp.md). `NET`, `NET11_0`, `NETCOREAPP`, `NET5_0_OR_GREATER` up to
  `NET11_0_OR_GREATER` (for the .NET in use), `NETCOREAPP1_0_OR_GREATER` up to
  `NETCOREAPP3_1_OR_GREATER`, `TRACE` and `RELEASE` are defined under `frost` as in every
  export (desktop, phone, web, Fusion's walk), where `frost` defined only `FROST_JIT` and
  Fusion nothing; `DEBUG` is defined nowhere, a debugger's compile too. A game whose C# has
  code under `#if` on one of them now runs that code under `frost` as its exported game
  always did, so its recorded checksum may move: play it, see that it is right, and
  `frost test --write`. To keep the old behaviour, take the `#if` away with the code it
  held. The editor's project for a language server says the same.

- **A finger that lands on a shown button is the button's, under a written finger slot
  too** (`frost reference input`). A slot written in `[input] fingers` no longer
  takes a finger that comes down on a shown interface `Button` (not `off`): that finger
  is the pointer's alone, as the engine's own slots have left a finger on a shown node
  since r457, so its slot's actions stay 0 for it. A finger on a panel with no `Button`
  is still the slot's. No recorded checksum moves.
- **Android's Back pauses a game that binds its own pause keys** (docs/export.md,
  Back). A game that binds keys to `pause` or `menu` (else `[ui] back`'s action, else
  `back` or `cancel`) and binds `Back` to nothing has `Back` added to that action, so one
  swipe from a phone's edge pauses it where the system ended the run; its apk now says
  `enableOnBackInvokedCallback="false"`. A game that binds Back keeps its own; to leave
  Back to the system, bind `Back` to an action the game does not read. No run moves.
- **A phone shows a game at 60 pictures a second unless it asks for more**: an
  Android player tells the system the rate the game wants (Android 11 and later), 60 when
  `[window] fps` is left out or 0, where a 120 Hz phone chose for itself; an iPhone export
  lets a ProMotion screen go past 60 only for a game whose `[window] fps` asks more. Write
  `[window] fps = 120` for the old pace on such a screen. Steps stay 60; no run moves.
- **An iPhone can show a layered icon, and Android's icon a chosen backdrop**:
  `[ios] icon = "art/AppIcon.icon"` names an icon made with Icon Composer, which the iPhone
  shows in place of `[export] icon` in each of its looks (Android still shows the PNG), and
  `[export] icon_background = 0xRRGGBB` is the colour behind Android's adaptive icon, where
  it was always the picture's edge colour. Nothing to write; no run moves.
- **A game in C# on the web is compiled ahead of time, and its download is smaller**
  (`frost reference export`, docs/web-page.md). `frost export web` compiles the scripts
  ahead of time when .NET's tools for WebAssembly are on the machine (`--fetch` gets them
  once), and interprets them otherwise, saying in one sentence how to get the tools;
  `FROST_CSHARP_AOT=0` or `[csharp] web = "interpreted"` keeps the interpreter. With the
  tools the runtime is linked for the one game: no time zones (a script that reads the
  machine's time zone is refused, `CW105`: `TimeZoneInfo.Local`, `ToLocalTime`, a
  `DateTime`'s `ToUniversalTime`), no code made as it runs, and no SIMD code in the
  framework (`[csharp] web = "simd"` keeps it). Vigil's whole download with gzip goes
  from 3.87 / 4.75 MB (WebGPU / WebGL2) to 3.26 / 4.04 MB, as fast as before (the WebGL2
  player leaves out 0.5 MB of `wasm-bindgen`'s notes no browser reads). `frost export web
  --compressed` writes each file beside itself as `.br` and `.gz` for a static host that
  serves them: 2.51 / 3.10 MB with Brotli. A game whose static fields hold a struct of its
  own (`fixtures/csharp/tables`) now plays in a page as `frost run` plays it: the trimming
  had taken the struct's fields, compiled or interpreted.

- **`frost test --exported` holds what ships to the game `frost` plays, and a C# static
  field the game before leaves is warned of**. `frost test --exported [web]
  GAME.toml` exports a game that has a `replay` for the desktop with its recording (C#
  compiled ahead of time), plays the exported game to the recorded run, starts it again
  and plays it again, and puts it at a middle step, at step 0 and at the end; a world
  that is not the one `frost` has at that step fails the game with the step and the first
  value that differs. `web` plays the exported page the same way in headless Chrome, in
  both players, and says `NOT PLAYED` (exit status 1) without Chrome or the Emscripten
  SDK. `frost store check` names it as the step before an upload. New warning, never an
  error: `W0317` on the line of a C# script's static field that a method writes and
  nothing puts back where a game loaded again starts (`OnRestore` or a method it calls
  assigns or clears it; `OnScene` assigns it; a `Step` assigns or clears it first). Such
  a game played right under `frost` and another game after a reset in an exported
  player. And what it found: the static fields of a `[FusionCompile]` class, which the
  world keeps, were kept otherwise by a desktop or phone export (C# compiled ahead of
  time) when they held a struct, a tuple or a class with type parameters, or a dictionary
  made again, so its world was not `frost`'s from the first step
  (`fixtures/csharp/statics` and `tables`), and a game loaded again in the same player
  found them as the game before left them (`churn`). They are now `frost`'s on every route. No recorded checksum
  moves; such an exported game now comes to its own.
- **A frame cap and a render scale a game sets while it runs, and a button that answers
  any finger** (docs/display.md; `frost reference frame.fps`, `frame.scale`). `[window]
  fps` takes 0 (as many pictures as the display shows, as when left out) and a script
  changes it: `frame.fps(30)`, `Frame.Fps(30)`. `[window] vsync = false` shows pictures as
  they are drawn. `[render] scale = 0.75`, `frame.scale(0.75)` and `Frame.Scale(0.75f)`
  draw a 3D game's scene at that much of the frame each way (0.5 to 1) with its interface
  at the frame's own pixels; a 2D game is drawn as ever. Steps stay sixty a second and no
  checksum holds either; at the defaults every game draws and plays as it did. A cap now
  keeps time from when each picture was due, so 30 on a 60 Hz display is every second
  refresh where a late refresh could make it every third. `resample` is a new built-in
  effect: a game's own effect of that name must be renamed (the project file says so).
  On a touch screen, a finger that presses
  while the fingers before it hold finger slots (two thumbs on two sticks) is now the
  pointer, so an interface button answers it; the pointer's press is lifted for one step
  as it passes to that finger and back.
- **C# brought from another engine has a kit, and a coroutine is refused**
  (`frost reference kit`). `frost add kit` writes `Vector2`/`3`/`4`, `Quaternion`, `Color`,
  `Mathf`, a seeded `Random`, a `Clock`, step-counted `Sequence`s and `ThingView` (a thing
  with `position`, `rotation`, `localScale`) into a game's `kit/` as libraries of its own,
  the same numbers on every machine. A `[State]` struct keeps a struct of public numbers
  and truths, as a table under the field's name. New refusal, in every C# script: a method that
  returns `IEnumerator` and has a `yield` (`CW108`), since no snapshot, restore or
  rollback holds a coroutine's place; write a `Sequence`, or `World.Timer` and
  `Events.Read`. An iterator of a type (`IEnumerable<int>`) is left alone.
- **One recording draws one picture on Apple's cards, where a model of many small
  triangles did not** (`frost reference 3d`). A 3D part was drawn by a fragment function
  that can discard a pixel (a masked part's cut), whether or not it had a mask; on an Apple
  card such a function reads a picture between two of its levels differently from one
  frame to the next where small triangles meet, so two runs of one recording differed in
  a few hundred pixels of a tree of leaves, the checksum the same. A part with no mask is
  now drawn by a function that cannot discard, and repeats. On those cards its pixels at
  such edges are the right level now and may differ from a shot kept before: look, and
  `frost test --write --accept-shots` if it is right. No game's world moves. A masked part
  (`alphaMode` `MASK`) with one sample still differs there; with `[render] msaa = 4` it
  repeats.
- **`frost test --write` says what to write for a project's first recording**
  (`frost reference core`). With no `replay` in the project it said only that there was
  no recorded run, and a `replay` with its steps and no checksum did not load, saying
  `--write` writes the checksum. Each now has the line to write, sixteen zeros for the
  checksum (`replay = { steps = 600, checksum = "0000000000000000" }`), which `--write`
  plays and writes the real checksum over. Nothing loads that did not.
- **A C# library may have a `Step` of its own, and every error of a compile is said**
  (docs/csharp.md). A `public static` method named `Step`, `OnScene` or `OnRestore` in a
  file under `libraries` was taken for the script's; only the script's own file has them
  now, and a second `Step` in a script's file is an error on its line (`CW001`). A
  compile that finds several errors says each with its file and line, the same list
  every run (`frost check` one line each, ten at most), where it said one, and not always
  the same one. An error raised inside a library while the game runs names the library
  and its line, where it named the script with the library's line.
- **A game in C# loaded again by a program that keeps its code has `OnRestore` called
  first** (docs/csharp.md, "Static fields"). Scripts compiled ahead of time are loaded
  once: in a web page's .NET, in an exported game's library. A game loaded again there
  (a page's `frost.reset()` or a `frost.seek` back, a phone's game started again when its
  screen's insets arrive) found its scripts' static fields as the game before left them
  and replayed to another world, where `frost` starts each load with them as written.
  Now each such script's `OnRestore()` is called before anything else of it in
  the game loaded again, as after a put back: a script that empties its caches there
  plays the same game. A script whose `OnRestore` does more than empty caches, or that
  keeps in a static field what is not a cache, still differs there: keep it in `[State]`.
- **In a web page, a recording is played in the frame it was made in** (docs/web-page.md,
  "What to know"). `frost.seek(step)`, and `frost.replay(n)` asked of a game at step 0,
  load a game that fills its window (`[window] fit = "fill"`) in its recording's frame
  and with its insets (`[window] size` and none, unless the recording says others), and
  it stays there, drawn as large as fits, until `frost.reset()` gives it the page's
  frame again. Before, they kept the page's frame, and the same recording came to another
  world for every `?size=`. A page that wants the recorded input played in the
  page's own frame steps the game first: `frost.reset(); frost.advance(1)`, then
  `frost.replay(n)`. A game that does not fill, and a live game, are as they were.
- **Fusion refuses `IndexOf` of a string from a place, which it answered wrongly**
  (docs/fusion-native.md, "Text compared by culture"). In a `[FusionCompile]` class,
  `s.IndexOf(what, 4)` was read as `s.IndexOf(what, StringComparison.Ordinal)`, whose
  number is 4, and searched from the start; any other place was refused. Now every place
  is refused with its reason, as any call Fusion has not. To have it compiled:
  `s.Substring(from).IndexOf(what)`, and add `from` where it is found. A recorded run of
  a game that wrote exactly a 4 there moves; none of the engine's did.
- **Fusion has `LastIndexOf` of a `char`, `FindLastIndex` of a list and a list made of
  another** (docs/fusion-native.md, "The library"): `s.LastIndexOf('_')`,
  `list.FindLastIndex(test)` and `new List<T>(other)` of a list or an array of its own
  type, each .NET's result and its stop for what is null. Before, each was refused.
  The open world compiles 789 of its 832 methods, where it compiled 788.
- **Fusion compiles a `ref` to a row of a column a method chose or was handed**
  (docs/fusion-native.md, "A `ref` to a place"). A static method that gives back a `ref`
  and only chooses (`if`s over its number parameters, `return ref` of a row of a column)
  is compiled, read, written with `=` and kept in a `ref` local. A row of a column or a
  static field may be handed by `ref` to a method that, with all it can come to call,
  never names that column or field, calls nothing chosen while the step runs and, for a
  column, never asks the engine; what the method wrote before it stopped is kept, as under
  .NET. A virtual method may be handed a bundle. Before, each was refused. Still refused,
  each saying why: a method that gives back a `ref` and does more, `+=` on what it gives,
  an element or an object's field by `ref`, a virtual method with a value by `ref` or an
  `out`. No recorded game's checksum moved; the open world compiles 788 of its 832 methods,
  where it compiled 769.
- **Fusion keeps a set of whole numbers in a static field, and has a set of strings**
  (docs/fusion-native.md, "Static fields" and "The library"). A `HashSet<int>` or a
  `HashSet<long>` in a static field of a `[FusionCompile]` class is in the world as a
  dictionary is, slot by slot from .NET and from Fusion, so a `foreach` goes over it in
  the same order after the game is put back to another moment. A `HashSet<string>` is
  compiled where it is a local, a parameter or a field of an object: `new`, `Add`,
  `Contains`, `Remove`, `Clear`, `Count` and `foreach`, in .NET's order, a string that is
  null an item like any other. Before, both were refused. Still refused: a set of strings
  in a static field, a set of anything else, a set made from a collection. No recorded
  game's checksum moved; the open world compiles 769 of its 832 methods, where it compiled 758.
- **Fusion compiles text compared with no rule named** (docs/fusion-native.md, "Text
  compared by culture"). In a `[FusionCompile]` class, `StartsWith`, `EndsWith`, `IndexOf`
  and `LastIndexOf` of a string with no `StringComparison`, a string's `CompareTo`,
  `string.Compare(a, b)`, `Sort()` of a list or an array of strings and a
  `SortedSet<string>` made with no comparer compile, and each gives what .NET gives on
  every route: the code units' own answer (a soft hyphen is a character
  like any other, capitals are before small letters), `CompareTo`'s and `Compare`'s very
  number, and a stop on the line for a text that is null where .NET throws. Held to .NET
  on 87 million cases. Before, each was refused. Still refused: a `StringComparison`
  other than `Ordinal`, `ToUpper()` and `ToLower()` (write `ToUpperInvariant`, which is
  what .NET does here), `BinarySearch` of strings. No recorded game's checksum moved;
  The open world compiles 758 of its 832 methods, where it compiled 699.
- **C# for the web compiled ahead of time asks for no workload, and a script cannot switch
  off the rules that keep a game the same everywhere** (docs/web-page.md, "Compiled ahead of
  time"). With `FROST_CSHARP_AOT=1`, `frost export web GAME.toml --out DIR --fetch`
  fetches .NET's tools for WebAssembly itself, once, from nuget.org into frost's cache
  (389 MB, 1.5 GB kept), where the export stopped and named `dotnet workload install
  wasm-tools`; an installed workload is used as before. Without the variable the page runs
  a game's C# interpreted, as it did, and the export's line for the runtime now ends with
  which it was. Every game in C# of the engine's and the open world come to `frost run`'s checksums
  compiled ahead of time, on WebGPU and WebGL2. `frost doctor`'s `dotnet` line says whether
  the tools are on the machine and where. A script that wrote `#pragma warning disable
  CW101` (or any of `CW101` to `CW106`) or a `[SuppressMessage]` naming one compiled, and
  its game could then differ from one route to the next (`(byte)300.7` is 255 on a desktop
  and 44 in a browser): the error is now said as if the `#pragma` were not there, and the
  attribute is an error itself (`CW107`). To do for such a script: take the line away and
  write the cast as the error says, `(byte)(int)x` or `(byte)Math.Clamp((int)x, 0, 255)`.
  No recorded game's checksum moved.
- **A game's C# treats text by one rule on every route: `frost run`, `test` and `dev` now
  start .NET with invariant globalization, as every export always compiled it** (issue
  513; docs/csharp.md). Before, `frost` ran C# under the invariant culture with the
  system's Unicode library, and an exported game (desktop, phone, browser) without it, so
  the same script could give two worlds: `("\u00ADPad").StartsWith("Pad")` was true in
  `frost run` and false exported. What changes is what `frost` does, to what the exported
  game already did, where no `StringComparison` is named: `StartsWith`, `EndsWith`,
  `IndexOf`, `LastIndexOf`, `CompareTo`, `string.Compare`, `Sort()` and `OrderBy` of
  strings and a `SortedSet<string>` with no comparer compare code units (capitals before
  small letters, accented letters after `z`, a soft hyphen a character like any other, `e`
  and an accent not equal to `é`); `ToUpper`, `ToLower` and their `Invariant` twins use
  .NET's own table (the long s, U+017F, keeps its shape where its capital was `S`);
  `Normalize()` leaves text as it is; `new CultureInfo("tr-TR")` throws. Numbers and
  dates are written and read as before. There is no way to have a culture's rules back,
  under `frost` or in a shipped game: sort and compare with a rule of the game's own
  where the order shown to a player matters. A game that set
  `DOTNET_SYSTEM_GLOBALIZATION_INVARIANT=0` in its environment is refused in a sentence
  (`E0310`), since .NET would obey it under `frost` and no export does. Fusion's
  `ToUpperInvariant` and `ToLowerInvariant` follow: 59 code points change their case as
  .NET's own table has it (U+017F, and letters new in Unicode 16 that it does not know).
  A recorded run that moves compared or cased such text; no recorded game of the engine's
  moved.
- **Fusion compiles a game's data-table loaders** (docs/fusion-native.md, "Data tables":
  the loaders are compiled, nothing is baked at export). A `[FusionCompile]`
  class may call `Data.Get` and read the `Table` it gives with `Has`, `GetNumber`,
  `GetString`, `GetBool`, `Count` and `foreach` over its `Paths`, hold one in a struct of
  the script's (a row of a file), and keep what it read, the rows and the table itself in
  static fields, where the world keeps them as it keeps any; and it may use
  a `SortedSet<string>` made with `StringComparer.Ordinal` (`Add`, `Contains`, `Count`,
  `foreach`). The same loader runs under .NET and under Fusion, over the same call of the
  engine, and reads the same values: a number to the bit, text to the code unit, the
  paths in the same order; a `DataError` a loader throws stops the step on its line with
  its words, or is caught, as under .NET. Refused, each with its reason: `new Table()`,
  `Set` and `Remove` (a table is read in Fusion; `Save` is not Fusion's), `Number`,
  `Text` and `Truth` (the names before `GetNumber`, `GetString` and `GetBool`), a sorted
  set in a static field, with no comparer or of anything but strings. Before, each of these was refused. No recorded game's
  checksum moved; the open world compiles 699 of its 832 methods, where it compiled 641.
- **Fusion is held to .NET in twelve more places** (docs/fusion-native.md, "Held to what
  C# says, again"). A `[FusionCompile]` class that compiled may now give
  another result, which is .NET's: a `catch` or a `finally` sees what a method wrote
  through a `ref`, an `out` or its own struct before it threw (it saw the value from
  before the call); `a[i] = (i = 1)`, `(i, a[i]) = (1, 42)` and their kin find the place
  before the value is worked out; `(xs[i] += (i = 1))` as a value is what was stored;
  `pts[F()].X += 5` calls `F()` once; `s.Equals(t)` on a string that is none stops the
  step; `Find` gives what is at the place after the method it asked; a method that throws
  inside `RemoveAll` no longer stops a `foreach` over the list. And it now refuses, each
  with its reason, what it compiled to another result: a method handed to `Find`,
  `FindIndex`, `Exists`, `RemoveAll` or `Sort` that may add to or take from a list of the
  same items (change the list after the call has answered); an `in` argument that is a
  local a lambda writes, or a field of the struct a changing method is called on (hand it
  by value); `throw new X()` of a class with a static constructor; and, in a `try` that
  catches `EngineError`, a `using` whose `Dispose`, or an object whose field's own value,
  asks the engine for a change. No recorded game's checksum moved; the open world compiles the
  641 methods it did.
- **Fusion takes text back from the engine, and writes a `float` with `0.00` as .NET
  does** (docs/fusion-native.md, "Reach"): a `[FusionCompile]` class may call
  `World.GetString`, `Input.Keys`, `Events.Count`, `Events.At`, `Ui.Focus` and
  `Physics.Pause`, and write `x.ToString("0.#")`, a culture named when it is
  `CultureInfo.InvariantCulture`, `char.ToUpperInvariant`, `double.IsInfinity` and its
  kin, `text += more`, a `params` array, `(T)MemberwiseClone()` in a sealed class, and
  patterns that name what they matched (`is int n`, `is (double x, double z)`, `is {
  Length: > 0 } some`, a `var` arm), `(a[i] += x)` as a value and `xs[^1]`. One thing such
  a class already compiled changes: a `float` written with `0.00`, `0.0` and their kin was
  cut at fifteen significant digits before the last place, as a `double` is, where .NET
  cuts a `float` at seven (`2.675f` as `0.00` was `2.67` and is `2.68`, as under .NET).
  Cast it to a `double` first for the old text. A tuple of `float`s taken apart into
  `double`s (`(w, h) = Frame.Size()`) made a module no browser took, and is widened now.
  Under .NET too: `Events.At` of an event whose text is over 256 characters read another
  event (or stopped the step), and reads its own. And `k > 5 && a[F()]++ > 0` in such a
  class called `F()` before `k > 5` and when the `&&` stopped, where .NET does neither; it
  is called at its turn now. No recorded game's checksum moved.
- **Fusion collects what static fields let go of** (docs/fusion-native.md, "The
  collector"): in a `[FusionCompile]` class, a static field given a new string, list,
  array or object every step filled the module's persistent heap of 1 MiB, and the step
  stopped with `Fusion stopped: the persistent heap of 1 MiB is full` (a game that joined
  one string a step into a static field, after some nine minutes). The module now lets go
  between steps of what its static fields no longer reach, so such a game goes on as it
  does under .NET. A step still stops with that sentence when what the static fields hold
  and what the step makes do not fit in the heap together, or when one step alone makes
  more than half of it. No recorded game's checksum moved.
- **A C# script's `[ThreadStatic]` field is an error on its line, CW106** (in any script,
  marked `[FusionCompile]` or not): .NET 11 loses what a thread keeps for a script's code,
  which can be unloaded, and its collector then crashes (docs/fusion-native.md, "Static
  fields"). Take the mark off: one thread runs a script, so a plain `static` field keeps
  the same. No recorded game had one.
- **Fusion refuses `catch (EngineError)` around `World.Placed`, `World.Bone`,
  `Screen.Project` and `Screen.Ray`** (docs/fusion-native.md, "Exceptions"): CW100 with the
  reason, in a `[FusionCompile]` class. Before it answers one of these, .NET's library
  hands the engine what the step asked it to change so far, and a refusal of one of those
  changes is thrown inside the `try` and caught; Fusion had stopped the step on the line
  that asked for the change. It compiled, with that gap, only since
  `try` came to Fusion (below). Take the read out of the `try`, or leave the class unmarked.
- **Fusion's library takes a lambda, and a sort throws what .NET's throws**
  (docs/fusion-native.md, "The library", "Exceptions"): in a `[FusionCompile]` class a
  lambda or a delegate kept in a name handed to `Sort`, `RemoveAll`, `FindIndex`, `Find`
  or `Exists` was CW100 and now compiles. Where the method a `Sort` or `BinarySearch`
  compares by throws, the step stops on the line of the sort saying `InvalidOperationException:
  Failed to compare two elements in the array.`, as under .NET, and no `catch` of the
  script's takes it: it stopped on the comparing method's line with its words, and a
  `catch` around the sort took it where .NET's does not. A text that is `null` handed to
  the engine inside a `try` that catches `EngineError` stops the step, as under .NET: the
  clause took it. `d[key] = value` of a `Dictionary` used as a value (`return found[name] =
  thing;`) compiles to what .NET does: the walk took it and no module could be made. A
  `HashSet` in a static field stays CW100, with a reason of its own. No recorded game
  moves; nothing to write.
- **The static fields of a `[FusionCompile]` class are in the world**
  (docs/fusion-native.md, "Static fields"). After every step, what the static fields of a
  script's marked classes hold is kept in the world by value, under `static fields` of the
  script's state, by .NET and by Fusion alike: the checksum covers it, and a snapshot put
  back, a seek, a rollback and `frost test`'s put-back bring it back. A game in C# with a
  static field in a marked class has another checksum than before (its state has one more
  key): play it, see that it is right, and write the new one. A game that worked around
  the old rule by emptying such a field in `OnRestore()` still runs: the field is put back
  after `OnRestore()`, before the next step. A static field may now hold a `Dictionary`
  (kept with the slots its removed keys left, so it is gone over in .NET's order after a
  put-back) and an object of a class above or below another or with an interface. A step
  that throws leaves the marked classes' static fields as they were before it, under .NET
  as under Fusion. Static fields of a class that is not marked are as they were: outside
  the world. Refused from now on, each with its reason, where Fusion gave another result
  than .NET: a static field given the value of a `static readonly` number declared
  after it, a class whose beginning calls into a class that reads it back, a write of a
  part of another class's static struct as a class begins, and a struct's method that
  changes the struct called on a static field or an object's field (take it into a local,
  call, and put it back).
- **Fusion has `throw` with a message, `try`, `catch`, `finally` and `using`**
  (docs/fusion-native.md, "Exceptions"): in a `[FusionCompile]` class these were CW100. A
  `throw new X(message)` nothing catches stops the step on its line, and an exported
  desktop or phone game now says what .NET says of it, the class's name and the message
  (`DataError: no item is named ...`), where it said only that the script stopped. A
  `catch` is of one of the script's own exception classes or of `EngineError`; a `finally`
  runs before the step stops. Still CW100, each with its reason: `catch` of `Exception` or
  another of .NET's classes, `when`, reading the caught exception, `throw e;`, an
  exception class that keeps something or whose constructor does more than hand its
  message on, and `catch (EngineError)` around what asks the engine to change something.
  **And functions inside methods, lambdas and delegates** ("Functions inside methods,
  and delegates"), which were CW100 too: a local function, a lambda, and any of them or a
  method given as a `Func`, an `Action` or another delegate, kept in a name, a list or an
  object and called later. Still CW100: a delegate in a static field, a `virtual` method
  as a delegate, two delegates compared or joined with `+=`.
  A game that had none of these plays as before; no recorded game moves.
- **Fusion has .NET's library for lists, sets and strings** (docs/fusion-native.md, "The
  library"): in a `[FusionCompile]` class these were errors, CW100, and now compile, each
  to what .NET gives: `Sort()` of a list or an array of numbers or of a struct with
  `IComparable<T>`, and `Sort(Method)` by a static method named in the call (.NET's own
  sort, so equal items land where .NET puts them); a list's `Insert`, `RemoveRange`,
  `Reverse`, `ToArray`, `AddRange` of a list or an array, `LastIndexOf`, `BinarySearch`,
  and `RemoveAll`, `FindIndex`, `Find` and `Exists` by a method named in the call;
  `Array.Reverse`, `Fill`, `BinarySearch` and `Empty`; `HashSet<int>` and `HashSet<long>`;
  a `Dictionary` keyed by a `Thing` or a tuple; `ToUpperInvariant`, `ToLowerInvariant`,
  `Split`, `Trim`, `TrimStart`, `TrimEnd`, `Replace`, `string.Join`,
  `string.CompareOrdinal`; `Math.Clamp` and `Math.Sign`, which stop the step where .NET
  throws. Still CW100, with the reason: a lambda handed to `Sort` or `RemoveAll` (until
  Fusion has delegates), `Sort()` of strings (`Sort(string.CompareOrdinal)` compiles), a
  set of strings, `ToUpper()`. A game exported with Fusion whose C# sorts lists .NET's
  sort in its `licences.txt`. No recorded game moves; nothing to write.
- **Fusion takes more of C#** (docs/fusion-native.md, "More of the language"): in a
  `[FusionCompile]` class, text made while the step runs and handed to the engine
  (`World.Find("torch_" + k)`, `World.Set(board, "Text", "text", $"SCORE {n}")`,
  `World.Print`, `Sound.Play` and their kin) was an error, CW100, and now compiles. One
  call's texts may be 384 characters together: longer, the step stops on its line with a
  sentence that says so, where .NET takes any length. Also newly compiled: a parameter
  taken by `in`, handed a copy where that is the same; `a?.b` and `a?[i]` as a value;
  `x is T name` of a `T?`; `a = b` as a value; `IndexOf` and `Contains` of a list and
  `Array.IndexOf` of whole numbers and strings; `foreach` over a string; `double.IsNaN`;
  `throw new X(...)` given values; `Quat`'s calls and `Ground.At`; and the remainder of two
  `double`s, which was taken and then failed the export. Still CW100, with the reason:
  a component of `World.Spawn` after the first made at run time; an element, an object's
  field or a static field that is written handed by `in`, and one local handed to one
  call by `in` and by `ref`. No recorded game moves; nothing to write.
- **Fusion is held to .NET in 21 places it was not** (docs/fusion-native.md, "Held to what
  C# says"): a `[FusionCompile]` class now gives what .NET gives where two types share a
  name across namespaces or capitals, a call goes through a constraint to an object of a
  class below, `is` tests a generic class, a `byte` or a `byte` `enum` wraps, a call's
  values run before its null check, its `ref`s and its `out`s, a `case` stands beside
  `default`, `case double.NaN` is met, and a `for`'s end moves while it runs. Newly CW100,
  each with its reason: generic maths inside `checked`, `Maths` given its values by name
  out of order, a `foreach` over a dictionary's keys or values named with another type,
  `null` where the engine reads a text, and two methods of one class whose names differ
  only by capitals. A game that had none of these plays as before; no recorded game moves.
- **Fusion keeps static fields**: a `[FusionCompile]` class with a static field
  that was not a constant was an error, CW100. It now compiles: numbers, truths and
  structs, and arrays, `List<T>`, strings and objects of the script's plain classes, which
  are made in a persistent heap of 1 MiB that is never emptied (docs/fusion-native.md,
  "Static fields"). Still CW100, with the reason: a `Dictionary`, a `System.Random` or an
  object of a class above another in a static field; a class that asks the engine, writes
  another class's static field or reads what one holds as it begins. Static fields are
  still outside the world under .NET and Fusion alike: a game put back to an earlier
  moment keeps what they held (keep in `[State]` what a rewind must restore). No recorded
  game moves; nothing to write.
- **Fusion's code asks the engine, and a game may be mixed**: a `[FusionCompile]` class
  that called `World.Find`, `World.Set`, `Input.Get`, `Sound.Play`, `Maths.Sin` and their
  kin, or wrote a `switch` statement, was an error, CW100. It now compiles, with texts
  written in the code (docs/fusion-native.md, "Calls into the engine"); text built at run
  time handed to the engine and calls that give text back are still CW100. A game with
  marked and unmarked scripts, exported to a desktop with `FROST_FUSION_NATIVE=1` or
  `[csharp] fusion = "native"`, was .NET's whole and is now mixed: the marked scripts as
  Fusion's machine code beside the others in .NET's library, the same worlds step for step
  (`FROST_FUSION_NATIVE=0` for .NET's whole). Fusion's door speaks ABI 3: export a game
  with Fusion's machine code again to play it with this engine's player. No recorded game
  moves.
- **Fusion compiles the script's own generics and `Dictionary`**: generic methods,
  structs and classes are made once for each list of types they are used with (a call
  through an interface constraint, and .NET's generic maths on numbers, included), and a
  `Dictionary` of `int`, `long` or `string` keys lives in the step's arena and goes over its
  entries in .NET's order. Every script now has the engine's `Coldwave.FusedDictionary`
  beside it (a script's own class of that name must be renamed). No checksum moves; nothing
  to write.
- **Fusion takes a `ref struct` of parts' columns**: a `[FusionCompile]` class that made
  one (`new Tick { T = transform, Dt = dt }`) or took one by `ref` was an error, CW100. It
  now compiles: the bundle is its parts and its numbers, each by name. Still CW100, with
  the reason: a method that writes a number of a bundle it was handed, and a bundle not
  made with `new` and braces in the method that uses it. A `ref` local may point at a row
  of a column, and a `static readonly` number given a constant is that constant. No
  recorded game moves.
- **Navigation in 3D**: a 3D game (`space = "3d"`) whose project file has a
  `[navigation]` table finds paths: `nav.request(x1, y1, z1, x2, y2, z2)`, and `nav.path`
  gives points `{ x, y, z }` (in C# `Nav.Request` with six numbers, and `NavPath.Z` beside
  `Points`), answered by 2D's rule, at the same step on every machine. They are found on
  a mesh baked by Recast from the colliders that never move and searched by Detour;
  `[navigation]` gains `height`, `climb` and `slope` for a 3D game, whose `cell` and
  `radius` now start at 0.2 and 0.3 (they were 0.25 and nothing read them). `frost
  export` builds it into the player of a 3D game with the table and of no other. A 3D
  game without the table is refused as before, in a new sentence that says to add it.
  No recorded game moves; a 2D game's `[navigation]` is as it was.
- **An Android app backs up the game's saves alone**: the apk names what is backed
  up and moved to a new phone, the saves folder and nothing else, where Android backed up
  every file of the app (the player's pictures too). `[export] backup = false` backs up
  nothing of the game; an iPhone backs its saves up whatever it says. `game.info` answers
  `saves`, where a phone keeps them. Nothing to write for a game that saves; no run moves.
- **A press shorter than a frame counts in live play**: a key, a click or a tap
  pressed and let go between two frames, or in frames that ran no step, was never seen by
  a step, so a quick tap on a phone was lost about half the time. Such a press is now held
  until a step has read it, once. Recorded runs and their checksums do not move; nothing to
  write.
- **An iOS game keeps its saves in `Library/Application Support/ID/saves`**, in the
  app's own folder. It wrote them under `.local/share`, which a real iPhone refuses
  (`E0604`, "Operation not permitted"), so no save was kept on a phone. Saves an earlier
  build kept there (on a simulator) are moved once, on the first start. Nothing to write;
  no game's run moves.
- **The engine's bloom counts in whole levels, the same bytes on every GPU**:
  between 8-bit targets (`[render] bloom`, and a game's own passes of `bright`, `blur` and
  `add` whose targets are all `rgba8`) the three effects read whole pixels, sum levels (0
  to 255) in whole numbers with fixed weights and round once. They summed floats, and
  `add` read the glow between pixels, which each GPU rounds its own way: WebGPU drew
  Breaker one level off the native picture in up to 593 pixels, and Vigil in 30 on one
  chip. It is the same bloom worked out exactly, so a bloomed picture moves by one level
  where the old device had rounded (in the engine's games up to 1.7% of a frame's
  pixels) and by two in a few pixels: look at a game's shots and take them again
  (`frost test --write --accept-shots`). No checksum moves. `add`'s strength is held to
  -64 to 64 there. A graph with a float target (`rgba16f`) draws as before. For the old
  arithmetic, write the passes yourself with effects of your own (`effects = { glow = {
  file = "glow.wgsl", reads = 2 } }`): the old `add` was `one(under_one(at)).rgb +
  two_soft(at / size).rgb * strength`, and an effect that sums floats or reads between
  pixels may differ by a level from one device to the next.
- **A game can name its drawing layers**: `[layers]` in the project file
  (`backdrop = 0`, `actors = 3`) gives layers names, and a scene may then write
  `layer = "actors"` where it wrote `layer = 3`. The world holds the number either way, so
  a game given names keeps its checksum and its pictures, and scripts and `world.set`
  still write the number. `game.info` lists them as `layers`, and `world.components` as
  each `layer` field's `names`. A name no layer has is `E0108`; nothing to write for a
  game with no `[layers]`.
- **A failed step names the nil an operator was given, and the line that last wrote it**:
  arithmetic, a comparison, `..` or `#` on a nil said only Luau's words. The
  message now ends with the name (`attempt to perform arithmetic (mul) on number and nil:
  `state.speed` is nil.`), and a failed `game.step`'s `data.nil` has it as it has an
  indexed or called nil, with `how` (`arithmetic`, `compare`, `concatenate`, `length`), the
  new `op`, and for a field of `state` the new `last_written: {file, line, step}`. A
  program that matched such a message whole matches its start now. No game's run moves.
- **`project.add` starts a scene as a copy of one, or a script empty, and is one change to
  undo**: `project.add {kind: "scene", name, from: "room1"}` (`frost add scene NAME
  --from room1`) writes the new scene as that scene's file byte for byte, and `{kind:
  "script", name, empty: true}` (`--empty`) a script with nothing in it. Over the protocol
  every add now answers `change` and is in the session's journal, so `project.undo` after
  an add takes the add back where it took back the change before it: undo once more for
  that one. `project.remove {kind, name}` still takes back a stub, and an empty script.
- **Navigation in 2D**: `nav.request(x1, y1, x2, y2)` asks for a path round the
  colliders that never move and gives a number; `nav.path(id)` gives the path, a list of
  points, and whether it is partial, at a later step (nil until then); `nav.cancel(id)`
  forgets one. Paths are found on a grid baked from the static colliders and solid tiles
  in tiles of 32 by 32 cells, baked again where one changes, and `[navigation]` in the
  project file sets `cell`, `radius` and `budget`. A step's searches are counted in
  cells looked at, never timed, so the same game has the same paths at the same steps on
  every machine, in a replay and after a snapshot; the asks and answers waiting are in
  the checksum. `fixtures/paths` is its game. No recorded game moves: one that never
  asks keeps nothing. A game's own script global named `nav` is now the engine's: rename it.
- **A game exported with Xcode 27 starts on iOS 27**: iOS 27 refused it at launch,
  back to the home screen with nothing drawn, because the app had not adopted the scene
  life cycle. `frost export ios` now writes `UIApplicationSceneManifest` (one scene, one
  configuration) into `Info.plist`, the player's `winit` is 0.30.13 with one commit that
  puts its window in that scene (`DEPS.md`; a build now fetches it from git), and the
  window asks for no status bar itself. Nothing to write; export the game again. No
  checksum moves.
- **A C# script keeps lists of numbers and truths**: a `[State]`
  struct may hold a `List<bool>`, `List<int>`, `List<uint>`, `List<float>` or
  `List<double>` beside its plain fields. The world keeps each as a Luau script's list
  (keys 1 to n), so the checksum, a snapshot, a seek, a replay and `script.state` cover it
  with nothing else changed. In a step it is never null: none kept is an empty list.
  Other lists, arrays, dictionaries and objects are still refused (`E0309`), and Fusion
  refuses a class whose state holds a list. A script compiled ahead of time by an older
  engine is compiled again (the calls count 81). No recorded game moves.
- **A sound that can be stopped: `sound.loop` takes `times`**: a sound played
  once had no handle, so a charge-up or a spoken line could not be cut off.
  `sound.loop("charge.wav", { times = 1 })` (C#: `Sound.Loop("charge.wav", times: 1)`) is
  heard once, the same samples `sound.play` gives, and ends by itself; its handle sets its
  volume, pitch and pan on the way and `:stop()` cuts it off. `times = 3` is three times
  through. A snapshot puts it back where it was, with the times it had left, and one that
  had ended stays ended. Without `times` a loop is as before; no recorded game moves.
- **Despawning a UI node despawns the nodes in it**: `despawn` of a card left its
  buttons and labels (`Node.parent = "card"`), and the next step stopped with `E1301`. The
  nodes in a node now go with it, and the nodes in those, in the same call, by a script
  (Luau and C#) or `world.despawn`, as what is under a `Parent` always did. A game that
  despawned the inner nodes itself plays as before; a `despawn` of one already gone
  answers false. No recorded game of the engine's moves.
- **C# work is counted**: a C# game's summary said "0 script work" and its
  slow steps were blamed on the machine. A C# script's engine calls and queued writes in a
  step are now its work, `csharp_work` and `csharp_work NAME`, and a frame's
  `script_work` adds them, so a spike says whether the game did more. `frost test`'s
  recorded work is Luau's alone, as before: no recorded work or checksum moves.
- **The profiler keeps 3,600 frames, and how many is a setting**: it kept
  600, five seconds at 120 frames a second, too few for a p99 of a minute's run. Now 3,600
  (half a minute at 120), `FROST_PROFILE_FRAMES=N` keeps another number (60 to 216,000),
  and `profile.summary` and `profile.frames` say `kept`. A page's `frost.profile(true,
  kept)` takes the same. Spikes are still found against the last 600 frames' medians.
- **`frost bench --draw` prints a window's kind of frame beside its own**:
  `frame` waits each frame out, the processor's work and the card's one after the
  other, which no window does (Night City 27.7 ms against a window's 14.4 to 17.4).
  `frame.overlapped`, the larger of the processor's part and the card's, is the new row
  beside it, where the device has timestamps. `frame` and `--check` are as they were.
- **`frost profile --target phone|web` says it measured this machine**: the
  verdict read "OVER phone 60 by 149.8 ms" for this Mac's frames held to a phone's budget.
  It now reads "OVER the phone budget by ... measured on this machine, not on a phone:
  only the budget is a phone's", and the JSON has `measured_on` and `target_measured`.
- **A window can be measured**: `frost dev --size WxH --fullscreen --uncapped
  --replay` opens the window at a size in points, over the whole screen, without vsync, and
  playing the recorded input, so its numbers are of the game `frost bench` plays. The window
  says what it got as it opens (`window 960x540 points, 1920x1080 pixels (2 pixels a
  point)`, and when the screen gave less than was asked); `game.info` and
  `profile.summary` have `window`. Nothing to write.
- **A game that holds the display is no longer called CPU-bound**: a 2D game in C# and
  Bunnymark held 120 frames a second with under a millisecond of work and
  `profile.summary` said "CPU-bound". A frame that presents, whose processor and graphics
  card each work under four fifths of it, is now `vsync`, whatever the display's rate.
- **A page can tell when the game is seen**: `frost.ready` is kept when the program
  starts, seconds before a game that loads much in its first frame shows anything.
  `frost.shown` is kept when the graphics card has finished the game's first picture, and
  `frost.times` holds both moments; the native player prints `first picture at step 0
  after 1.84 s`. Nothing to write.
- **GPU time by pass is right on Apple's GPUs**: every pass after the largest
  read the largest's time (Night City's tone map 8.95 ms beside its meshes' 8.96), because
  Apple's GPUs begin a pass during the one before it. A pass's time is now what it added
  after the passes before it ended; they add up to no more than the frame. `profile.summary`
  says `gpu_overlapped` and `profile.frame`'s `gpu` says `overlapped`. No checksum moves.
- **Fusion writes text as .NET writes it**: strings in the step's arena, literals,
  `+`, `$"..."`, `==`, `Substring`, `Contains` and the rest, and numbers written to the
  character as .NET writes them under the invariant culture (`ToString()`, `F<n>`, `0.00`,
  `D<n>`, `x<n>`); values handed by `ref`; `x++` as a value; `==` of `Thing`s;
  `Math.Abs(int)`. A string compare by culture, an `enum` as text and other formats are
  refused with the reason. No checksum moves; nothing to write.
- **Fusion compiles a step that makes arrays, lists, spans and objects**: `new T[n]`,
  `List<T>`, `Span<T>` and `stackalloc`, a `[FusionCompile]` class's objects, a struct whose
  methods change it (`[FusionCompile]` may now mark a struct), `ref` locals, `foreach`,
  `Array.Copy`/`Clear` and a seeded `System.Random` (.NET's own numbers). All of it comes
  from the step's arena, 4 MiB, emptied when the next step begins; a step that asks for more
  stops on its line with its own sentence, and what the step made may not be kept past it
  (each such method says why). A game whose C# makes nothing is as it was; a desktop's
  Fusion door speaks ABI 2: export a Fusion game again to play it with this engine's
  player. No checksum moves; nothing to write.
- **A C# game still on `using Ven;` is told the way out**: since r335 the
  engine's namespace is `Coldwave` and `Ven` is not read. A game that still writes
  `using Ven;` has a `[State]` that binds to nothing, and CW001 said "make it a struct
  marked `[State]`" of a struct that is marked. It now says to write `using Coldwave;` in
  the file that declares the struct. A game that compiled before compiles the same; no
  checksum moves.
- **World.Placed, World.Bone, Screen.Ray and Screen.Project in C# no longer copy the
  world**: a read in a step that had queued writes copied the whole world
  to do them first, about 350 µs a read in the open world. Now it reads the world as it is,
  with the queued writes of the places and poses it reads laid over it, and copies only
  when a queued change could change what it reads otherwise (a `Despawn`, a `Parent` or
  `Camera` it reads, and so on). The open world's C# step 1.19 ms to 0.17, its worst 1% 2.1 ms
  to 0.7. The answers and every checksum are the same.
- **A game's first picture waits less for its shaders**: the pipelines a game is
  drawn with are built on up to four threads beside the game, where they were built one
  after another on the thread that draws and answers `frost serve`, and a shader text is
  parsed once however many pipelines are built of it. A new command, `game.warm`, opens
  the device, begins them and answers `{ready, of}`: how many the device was asked for and
  how many are built, for a progress bar to poll. `frost serve` begins them itself once
  its first request is answered; a picture asked for sooner waits for the rest, as does
  one that needs ways of drawing the graph alone does not name (a physical sky,
  see-through things), so `of` can grow at the first picture. `game.info` says nothing of
  them: its answer stays the same however far the threads are. In a page they are built as before, one by one. A shipped
  player also unpacks a game's pictures faster. No picture or checksum moves; nothing to
  write.
- **A large game plays faster through the door**: three things a client that
  plays a game over the protocol may ask, each left out by default so nothing answers
  differently. `game.step {checksum: false}` answers `checksum: null` and does not work
  it out (in Night City's 87,000 things the checksum took 12 ms where the step takes 5).
  `frame.capture {behind: true}` draws the frame and answers the picture of the capture
  before, which another thread read back and wrote while the game stepped: no wait for
  the card or the PNG (a capture 25 ms to 12); `step`, `behind` and `late` say which
  picture it is, and a capture without it, sent when play stops, shows the game as it
  stands. `frame.capture {unless: id}` answers `id` and `same`, and `png: null` for the
  picture the client already holds. No pixel, game or checksum changes.
- **The things of a large world a page at a time, by id, and a revision to tell when
  the list moved**: `world.entities` may be asked `limit` (a page, in slot
  order, and `next`), `after` (the page after that id), `ids` (only those things, and
  `gone` for those not living) and `parts` (each thing's component names); with any of
  them it also answers `revision`. `world.revision` answers that alone, and the count:
  another whenever a thing is made or let go, gains or loses a part, or is named, never
  for a value written. Night City's whole list is 10 MB and 200 to 300 ms; a page of 500
  is 1 ms. Every command that takes an entity finds one by its id at its slot instead of
  writing out every id to compare (`world.get` in Night City 4 ms to under 1).
- **frame.in and frame.at answer a 3D game of many things at once**: each looked
  for whether a mesh's thing was already listed through every thing listed before it,
  80,000 times in Night City. Now a set: frame.at 4.5 s to 35 ms, frame.in of a small box
  2.1 s to 33 ms, of the whole frame 2.3 s to 0.3 s, the same answers. And two things it
  may be asked: `frame.in {ids: true}` answers `ids`, each thing's id once, and no hit
  records (the whole frame 9.3 MB to 0.4 MB); `frame.in {limit: n}` the first n hits and
  `more`, how many were left out.
- **A game played past the end of its recording at the door no longer reads its whole
  world after every step**: the hand's `last_run` (`session.hands`) kept the
  world's checksum after each `game.step` past the recording's end, worked out again
  beside the one the step answered. It now takes the step's own, and a step asked
  `checksum: false` leaves it null (except at the recording's last step, which a run is
  held to the project by). Night City past step 900: a step 17 ms to 4.7.
- **Keeping who wrote what costs a large game far less**: with `blame.on`, a
  write finds the record it changes by three indices, not two map searches, and a script's
  call is placed with one question a frame of its stack. Night City at the door: a step
  6.1 ms with blame off, 7.4 with it on (13.7 before). Why?'s answers are the same; and
  it keeps 250 MB in Night City where it kept 400 (about 270 bytes a field written: the
  records are in pages of 256 things made when one is written, and a field's history
  has room for one run, not four).
- **A game's model pictures no longer fill the heap in a browser**. A browser never
  takes back memory a page's WebAssembly grew into. The WebGL2 player kept its own copy
  of every picture written to the graphics device until the browser said the work was
  done, which WebGL2 never says before the page's script returns: a game's pictures all
  go up before its first frame, so every copy was held at once. The open world's heap reached
  the 2 GiB a page may have (2,048 MB; 989 MB now). Each copy is now let go as its
  picture is on the device. Both web players also decode model pictures one at a time
  instead of 128 MB of them together, which one thread did no sooner (WebGPU: 970 MB to
  772 MB). No picture and no checksum changes.
- **A game with KTX2 pictures exports from a download, and may choose its plain ones**.
  The players with the KTX2 reader are a download of their own, beside each
  release (`coldwave-VERSION-SYSTEM-players-ktx2.tar.gz`, 15 MB), so the first download is
  no larger: `frost export` of a game that shows a KTX2 picture names it and stops
  (`E0554`): unpack it beside `frost`, or set `FROST_KTX2_PLAYERS_FROM` to the folder or
  address that holds it and `frost export ... --fetch` gets it once into frost's cache,
  checked against the sum the release was packed with, where every later export finds it. `--slim` and a checkout are no longer needed for such a game; from a
  checkout nothing changes, and any other game is exported as before. New in the
  project file: `[pictures] use = "plain"` (left out: `"ktx2"`, as before) shows the PNG or
  JPEG a model's texture also names, exports no `.ktx2` and no reader; `plain = [files]`
  and `ktx2 = [files]` say it for one model or one sprite's picture. A KTX2 picture with no
  plain one where plain is asked is `E0539`. `frost export` and `frost check --costs` end
  with one `pictures:` line (how many are held in blocks, the graphics memory with and
  without), `frost check --costs --json` has it as `pictures`, and the protocol as
  `assets.pictures`. `E0537` and `E0538` now say how to make the file again. No checksum moves.
- **A page reads what its frames take**: `await frost.frames(n, steps)` draws `n`
  frames at once, each after `steps` recorded steps, and answers a frame's work on the
  processor and each of the engine's spans (`step`, `render.frame`, `gpu.submit` and the
  rest, as `frost bench` names them), as an object and as a table (`.text`);
  `frost.profile(true)` and `frost.timings()` do the same for the frames the browser asks
  for, with the frames a second. Nothing is timed or kept until a page asks
  (docs/web-page.md). `frost.replay(n, false)` and `frost.advance(n, false)` answer
  `{ step }` without the world's checksum, which in a large world took longer than the
  step. No checksum moves; nothing to write.
- **Android: the apk is one Google Play takes, and Back is a key**. The apk
  targets Android 16 (API 36) and its libraries are linked for 16 KB memory pages, the
  player and a C# game's alike, whatever the NDK; the export reads each library and
  refuses to pack one that is not (`E0553`), and prints `android: target API 36, libraries
  aligned to 16 KB`. It needs Android 16's platform in the SDK (`platforms;android-36`;
  `E0535` and `frost doctor` say so). The manifest says the app is a game, so a tablet
  does not stand a landscape game upright. A key named `Back` is Android's Back: bind it
  (`pause = ["Escape", "Back"]`) and the game is handed it and stays; an action named
  `pause`, `menu`, `back` or `cancel` with no keys of its own gets it by name. A game that
  binds none leaves Back to the system as before, which leaves the game (its activity is
  finished, its saves first); on Android 13 and later the system may now show its
  back-to-home animation as it does (`docs/export.md`, Back). No recorded game's
  checksum changes.
- **Fusion native copies only what a step takes**: an exported game's Fusion
  machine code is handed copies of only the columns its step uses, and only those it may
  also write come back (its description has a new `uses` line; an older description is
  copied whole, as before). The sandbox is unchanged and the run is the same to the last
  bit. Through exported games, 600 steps over 100,000 things: 32.4 ms against NativeAOT's
  54.6 on a cheap step, 291.6 against 504.6 on a heavy one. Fusion's compiler also no
  longer takes a counted loop's word that its body leaves the counter alone: it checks,
  and compares every index of a loop that writes its counter. Reading the world's columns
  in place was measured and not taken: the code stays sealed in its buffer
  (docs/fusion-native.md).
- **A game whose C# is all `[FusionCompile]` exports to a desktop and a phone with no .NET**
  (Fusion native), when asked: with `FROST_FUSION_NATIVE=1` or `[csharp] fusion =
  "native"` in game.toml, `frost export desktop`, `ios` and `android` compile such a
  game's C# to machine code (Fusion's module, wasm2c, the target's C compiler) into
  `game/csharp/fusion.dylib`, a framework or `libvenfusion.so`, and say so in one line;
  the exported game has descriptions in place of its `.cs` files. Not asked, .NET compiles
  it as before and the line says how to ask: a cheap step over very many things is twice
  as slow this way today (its columns are copied in and out; 55 ms against .NET's 24 for
  600 steps over 100,000 rows), so native becomes the default only once columns are read
  in place. It needs wasm2c 1.0.42 (in the download with C#, or `FROST_WASM2C`) and a C
  compiler; without them one line says why and .NET compiles the game. The run is the
  same to the last bit. docs/fusion-native.md has the numbers.
- **A not-a-number a C# step leaves in a column is one value**: after a compiled
  step, every not-a-number in a `float` or `double` column the script may write, and in
  what the script keeps, is the quiet one with no sign and no payload, under .NET, on the
  web and as machine code alike; a column the script only reads is left as it was. Arm
  and x86 make different not-a-numbers from the same C#, so until now the bytes differed
  between them, under .NET too. Checksums and compares already read them alike, and no
  recorded checksum moves. What reads the raw bits afterwards (Luau's `buffer` and
  `string.pack`, a moment as bytes) now sees one value where it saw the processor's.
  It costs about 7 microseconds a step for each 100,000-row float column written.
- **An exported game carries `licences.txt`**: the libraries built into its player
  (the Rust crates, Luau, Box2D or Jolt, stb), each with its licence, and those licences'
  texts, each once. Beside the game on a desktop and on the web, where the page does not
  load it and no browser downloads it; inside the `.app` for iOS; `assets/licences.txt` in
  an apk. The list is the player's own, so a game with fewer parts lists fewer. It is
  180 to 235 KB as written (14 to 18 KB with gzip) and adds nothing to what a browser
  downloads. A game with a KTX2 picture has Basis Universal's and Zstandard's texts in it,
  no longer in two files of their own. Not in it: the Rust standard library, the C and C++ runtime, and .NET's
  runtime in C# compiled ahead of time. No checksum moves; nothing to write.
- **KTX2 pictures are read** (Basis Universal's ETC1S and UASTC): inside a model
  (`KHR_texture_basisu`), beside one, or as a sprite's `.ktx2`. A model's are held in the
  device's own blocks (ASTC, BC7 or ETC2) with the file's own smaller levels: a quarter of
  the memory. A sprite's and a sky's are held as RGBA. A texture that names both a KTX2
  and another picture now shows the KTX2. One that cannot be read is `E0538`. A game with
  none ships no reader for them; a player that came with a download has none either, so
  export such a game with `--slim`. A sky or a model drawn from one may differ a little by
  device, as its blocks do.
- **Models packed by gltfpack, glTF Transform and other packers are read**: a `.glb` or `.gltf` with
  `EXT_meshopt_compression` and `KHR_mesh_quantization` was refused (`E0436`) and is now
  unpacked when it is cooked. A packed buffer view that is damaged is `E0537`. The cooked
  model is as large as before, so an exported game is too. A file that needs Draco is
  still refused, and now says how to pack it (with meshopt compression). The `model`
  importer is version 10, so every model is cooked again once.
  No recorded game's checksum should change.
- **C#: a true or false written through a column's span is read back in the same step**.
  `World.GetBool` (and `World.Get`) of a `bool` field a step is lent gave what the
  field was before the step, until the step returned; now it gives what the step's span wrote,
  as it always did for a number, on the desktop, compiled ahead of time and on the web. A
  script that read such a field back in the step it wrote it goes another way: play the game
  and keep its new checksum. No game of the engine's did.
- **`frost serve` loads nothing for a save of what it was already told**. A value set
  with `world.set` and then written in the scene it is in, or with `tuning.set` and then in
  `[tuning]`, keeps the step, the world and the snapshots (`game.info`'s `taken_in` says
  `swapped`); one difference more in that save, and it is taken in as before. A script saved
  and also handed over with `script.reload` is loaded once. Nothing to write.
- **A landing tested before another copy was tested on top of it writes the run again.**
  After `change.test {copy: b, with: [{copy: a}]}`, `copy.land` of `a` reused its test and
  left `replay` as it was, so the game's own test failed after it. If a game's test fails
  since such a landing, look at its run and keep it (`frost test --write`).
- **A game in C# exports to the web with no switch.** `frost export web` and `frost dev --web`
  of a game in C# put .NET's runtime beside the player and run any C# in the page, where
  `FROST_CSHARP_WEB=1` was needed. A game whose every script has a `[FusionCompile]` class
  still exports as a module with no .NET, and `FROST_CSHARP_WEB=0` holds every game to that.
  The download with C# carries what the export reads (`csharp-web/`, and the players
  `gpucs`, `glcs`, `gpu3dcs`, `gl3dcs`), so with the .NET SDK nothing is built or fetched;
  from a checkout, `FROST_CSHARP_WEB_PACKAGES` names the packages' folder or `--fetch` gets
  them once from nuget.org (about 30 MB; `E0311` names them otherwise). `FROST_CSHARP_AOT=1`
  stays asked for: it needs .NET's `wasm-tools` workload, and the export says the command.
  The export's `licences.txt` lists .NET's runtime, which it carries in `dotnet/`, with
  its licence and notices.
  `frost dev --web` publishes a saved C# script again and reloads the tab. `W0316` is said by
  every export for the web, and by `frost check` only with `FROST_CSHARP_WEB=1`. To do for a
  game in C# that is not marked: nothing, but its page now needs Safari 18.4, Chrome or Edge
  137, or Firefox 131 (docs/web-page.md).
- **C# on the web: less copying, ahead of time with `FROST_CSHARP_AOT=1`, and a page that says
  which browser it needs.** A `World.Get` in a step copies back the one column it names, not all
  of them (the open world's C# a third faster, interpreted); with `FROST_CSHARP_AOT=1` the scripts are
  compiled ahead of time (2.4 times faster with both, 0.6 to 1 MB more to download with gzip).
  The page asks for Safari 18.4, Chrome or Edge 137 or Firefox 131 and says so in an older one.
  A name from before (W0314) is asked of the engine once for a line; a `float` turned into
  an `nint` or `nuint` is now `CW101`. No checksum moves.
- **C# beside the web player, behind `FROST_CSHARP_WEB=1`**: `frost export web` of a game in
  C# can run any C# in a page with .NET's runtime for the browser beside the player (about
  1.78 MB more with gzip), where only `[FusionCompile]` Steps exported. Off unless the
  variable is set: Fusion stays the default, and a game in Luau exports the page it did.
  `W0316` warns, with the switch on, of a script that names files, threads or sockets.
- **An exported game no longer writes "Running slow" over its picture**. `frost dev`
  and `frost dev --web` do, and a player started with `--tell-slow`. The steps are the same.
- **A material that calls `fwidth`, `dpdx` or `dpdy` draws with WebGPU in a browser**:
  the page was black. A material's `fragment` is now asked for every pixel of a `distance`
  pass, not only a see-through thing's, so a `discard` in it leaves no distance there either.
- **A web export draws on screens of more than 2,048 pixels a side with WebGL2**: a
  laptop at two pixels a point and most phones got a black page. The loader is restyled and
  says the download in MB, and a game that cannot start says so on the page, with a button
  to try again, where the page stayed empty. Nothing to write.
- **Large 3D scenes are drawn with less of one processor core.** A scene's draws are put
  together once instead of copied from pass to pass, and the passes over tens of thousands
  of them are shared among up to four threads (never on the web, and not in a game of a
  few thousand things). Pictures and checksums are unchanged; no project edit is needed.

- **Moving 3D scenes reuse surface and LOD data.** Transform edits keep unchanged
  materials, tints and emission; parent placement and draw-array transfers do less
  repeated work. Physical sky reflections reuse exact quadrature and large native
  rebuilds use persistent workers. Pictures, checksums and live sky timing are unchanged;
  no project edit is needed.

- **Sparse 3D edits reuse more drawing data.** Mesh rows and parent places follow
  write journals; camera-only changes keep opaque ordering. Native compute combines
  scattered instance edits into one upload and retains per-view culling inputs.
  No project change is needed; draw order, depth bias and world checksums are unchanged.

- **Browser loop pitch changes keep their sample position.** Changes take effect at
  the requested time instead of drifting to audio block boundaries. No project edit
  is needed; recorded checksums are unchanged.
- **Scene-owned sound loops and music crossfades.** `sound.loop(name, options)` returns
  a handle with `:set{...}` and `:stop()`; C# has `Sound.Loop`, `SoundLoop.Set` and
  `SoundLoop.Stop`. Keep handles in script state. Restores recover running loops at
  their sample position. `music.play` accepts `crossfade` seconds (`Music.Play` too);
  omit it for the previous behavior. Existing recorded checksums are unchanged.
- **3D drawing keeps the earlier shapes and pixel order.** Built-in curved shapes again
  use their original tessellation, without automatic shape LODs. Opaque meshes keep
  material/mesh/slot order and additions keep depth order, preserving coplanar winners
  and rounded colours. Parent links, LOD decisions and draw permutations are cached;
  profiling names geometry, parents, LODs, order, bounds, slots and culling. Skinned
  meshes with no proven animated bound stay visible in every camera and shadow pass.
  No project change is needed; world checksums are unchanged.

- **Dense 3D scenes draw without a missing-bind-group error.** The depth prepass
  now binds every group its mesh pipeline requires, including for posed figures.
  Scenes without bounds to cull or slots to gather avoid unnecessary compute passes.
  No project change is needed; world checksums are unchanged.

- **3D frustum selection runs on the GPU where compute is available.** Metal and
  WebGPU compact visible instances in draw order and supply indirect draw counts;
  WebGL2 keeps CPU selection. Dense opaque browser scenes also use the native
  depth prepass. No project change is needed; world checksums are unchanged.

- **Curved engine shapes use fewer triangles and screen-size levels.** Spheres,
  capsules and cylinders use 16 sides up close, 12 and 8 farther away, with the existing
  `[lods] sizes` and screen-door transitions. Their sizes and physics are unchanged;
  silhouettes and shadows can differ. Use an imported model to retain a particular
  tessellation. Box and plane meshes are unchanged. World checksums do not move.
- **The short proof and performance loop is available at the terminal.** `frost profile`
  prints a verdict, three costs and levers; `frost optimize try` gives the protocol's
  accepted/trade/rejected verdict for HEAD or a copy. `frost prove` reports the working
  tree against an accepted run or commit; `--says` gates it. `frost review` accepts
  pending shot pixels, and `frost land` accepts and commits (or lands a copy). Existing
  `profile summary`, `profile ab` and `test` remain available. Short answers keep whole
  evidence within 4 KB; oversized indivisible answers are refused. Proof pages continue
  with `--after`. Results end stdout; plain `next:` hints use stderr. No world checksum changes.

- **Skills can be browsed and installed individually.** `frost skills --list --json`,
  `search`, `add` and `remove` share the existing edit-preserving installation rules;
  manifests now record the engine revision and still read older records. `--index DIR`
  publishes the bundled files; `skills.search` and `skills.get` read them over MCP.
  No world checksum changes.

- **New games keep their first git commit.** `frost new` commits the template, profile
  and agent guides, so an edit can be proved immediately. Git needs no global identity.
  E0523 names the command for keeping a baseline in an existing game. With `--no-git`,
  inside an existing repository, or without Git, a new game keeps its baseline in
  `.frost/accepted`, which change tests use too.

- **Phone export errors name the missing phone player**, with the checkout command to
  build it. A download with desktop and web players no longer claims their folder is missing.

- **A change test names unexpected parts across the recording**, with their first
  step and known writer. Default protocol answers page whole unexpected parts within 4 KB,
  earliest first, count the rest and give the next call. `says` covers the page; review
  all pages before accepting. `differs` still gives the first difference.

- **Port skills select the source engine.** `frost skills --port` detects the project's
  marker and installs that guide; `--engine` chooses explicitly and `--all` installs
  all four as before. A hint names what to ask the agent.

- **Successful CLI checks name a next command.** Check, test, bench, doctor, export and
  skills print `next:` on standard error; the result stays last on standard output.
  JSON answers carry hints as data. `frost play` serves the exported
  folder on the LAN too and prints its URL and a terminal QR (`--no-qr` omits the QR).

- **Empty profile answers name the call to make next**, to step the game or draw a frame
  before asking for its costs.

- **Live reloads name their step and kept state on one terminal line.** Errors show a
  fix in the window above the game until replaced, and successful reload notices clear
  after five seconds. Piped reload lines keep their existing format. No checksum or
  captured picture changes.

- **An exported game's `pcall` catches an engine call's error, as `frost run` does.** A
  shipped player ended the program instead (`pcall(function() return tuning.missing end)`).
  Nothing to write; a workaround that avoided the error can go.
- **3D physics accepts up to 65,536 bodies and uses the CLI's worker override.**
  `FROST_PHYSICS_WORKERS=N` now selects N total Jolt threads too, overriding
  `[physics] threads`. Contact callbacks no longer serialize workers. Larger contact
  buffers keep dense piles from silently losing collisions; exhaustion now stops with
  E1117. Runs that previously lost contacts can change checksums because those contacts
  are now solved; there is no supported way to keep the missing collisions.
- **A slow player returns to input and drawing after at most four fixed steps.** Native
  and web players discard excess wall time and show "Running slow" until they recover,
  instead of trying fifteen catch-up steps per frame. Simulation slows under sustained
  load; each step and its checksum are unchanged. Recorded and explicitly driven steps
  are unchanged. Reduce the game's work to keep real-time speed.
- **3D mesh instances keep unchanged data between frames.** Transform, tint and
  material-number edits update their instance ranges; parented places are kept until
  their inputs change. Far fades share draw runs with unfaded instances. Additive
  meshes are grouped within spans containing only addition; alpha-over surfaces keep
  their depth order. Reordered additions can differ in the last rounded colour bits
  where they overlap. No project change is needed and world checksums do not move.
- **C# play and benchmarks use Release optimisation, and writes reuse a step buffer.**
  Literal field writes, spawns, events, timers, emitters, placement, focus and scene loads
  are drained in their original order, including writes before an exception. The debugger
  rebuilds scripts in Debug mode for precise stopping locations; `frost doctor` names both
  modes. Re-export C# games to rebuild native script libraries. Recorded checksums stay the same.

- **C# literal fields resolve when the script starts.** `World.Get`, `GetBool`, `Has`
  and `Set` with literal component and field names check those names before gameplay,
  including calls in a branch not taken. A misspelling reports its original line and
  column. Computed names keep their runtime lookup. Numeric reads and presence tests
  use ABI v2's typed entries; writes keep their deferred ordering. Export C# games
  again to rebuild their native script libraries. No recorded checksum moves.
- **A still physical or pictured sky keeps its lighting cache.** Live skies no longer
  rebuild on a timer: the sun must move 0.3 degrees, the eye cross a 20-metre altitude
  band, or the atmosphere change. Unchanged captures reuse settled lighting; moving
  weather still settles exactly. Recorded checksums and settled pictures are unchanged.

- **An exported game starts with "Made with Coldwave"**: the engine's mark for 1.5
  seconds, skipped by a tap or a key, fading into the game's first frame, on a desktop,
  a phone and the web. Its first step waits for it, so a recorded game's checksum does
  not move, and `frost dev`, `frost run` and `frost test` never show it. `[window] splash
  = false` starts with the game; `frost run --splash SECONDS` draws it over a picture.

- **A tap presses an interface button again in a game that writes `[input] fingers`.**
  Since the made touch controls, a finger held by any slot stopped being the pointer with
  "MouseLeft", so on a phone a tap on a menu under a written slot's region only moved the
  focus there when the finger lifted. Only a made control keeps its finger from the
  pointer now; a written slot's first finger is also the pointer, as the reference says.
  No recorded checksum moves.
- **`frost doctor` looks at everything a game is made, played and shipped with.**
  Beside what it said before (on PATH, `templates/`, `players/`, quarantine, .NET): this
  frost's version and features, the GPU (adapter, timestamp queries, so a null GPU time
  is explained, half-float targets, 4 samples), Emscripten and a browser with WebGPU,
  Xcode, simulators and whether a signing identity exists, the Android SDK, adb, NDK,
  Java, emulators and phones, free disk and the cook cache, Claude Code and Codex; and
  with `frost doctor GAME.toml`, whether the game loads, its recording and the engine
  that wrote it, its `.mcp.json` (an absolute `frost`), its skills, C# and where it
  exports to. Lines are `ok`, `FIX` (with its fix), `warn` or `skip`, all checked at once
  in under two seconds; `--json` (4 KB at most, also the protocol's and MCP's new
  `doctor`) and `--why NAME`. It still changes nothing. No checksum moves.

- **A script reload is part of a recorded run.** `input.history`'s `recording` now has
  `reloads = [{ step, script, source }]` for each script reloaded since the game loaded
  (a saved file taken in, or `script.reload`), and a recording that has them swaps the
  same code in before the same step when it is played (`frost run`, `frost test`, a
  copy's test), so a run made while editing replays to the same checksum. A recording
  with no `reloads` (every one before this) plays exactly as before: every fixture's
  recorded run holds. `reloads` is a new key of a recording file and of `[input]`; an
  older engine refuses a recording that has one (`E0404`). No checksum moves.
- **`frost dev --web` hands a saved file to the open tab instead of loading the page
  again.** A picture, model, sound, shader or scene is fetched by the tab and given to its
  engine, which takes it in as `frost dev` does (redrawn, swapped in place with the game
  going on, or the game restarted in the tab); only a project file that restarts the game
  still reloads the page. The tab is sent `files.changed` where it was sent `game.reset`.
- **What is only drawn or heard is taken in place, the game going on.** Under `frost
  dev`, `frost serve` and `frost mcp`, a saved material or effect WGSL, model (or a file
  it names beside itself), sound, or a project file that changes only its `[render]`,
  `bloom`, `ao`, `background`, `replay` or `shots` no longer restarts the game: it is
  taken in at the step the game stands at, its world, script `state` and checksum
  untouched (`game.info`'s `taken_in` says `swapped`). A shader that does not compile is
  refused at its file and line and the last good one stays drawn. `frost test --write`
  no longer restarts a served game. A scene, a font, a rigged model, a ground and any
  other project change still restart it. No checksum moves.
- **A material's WGSL that does not compile is refused when the game loads.** As an
  effect's already was: `E0456` at the material's own file and line, in naga's words
  (`material \`sea\`: sea.wgsl line 4: expected expression, found ";"`), from a load, a
  run and `frost check`. Before, such a game loaded, `frost check` said "no problems", and
  the first frame drawn failed with `E0208` and a bare "Validation Error". Fix the line.
  No checksum moves.
- **`frost serve` and `frost mcp` take in a saved file before the next command.** As
  `frost dev` and a copy already did: a script is swapped keeping the world and its
  `state`, a picture is shown as it is now, any other file of the game loads it again
  (step 0), and a file that does not load is refused with the game running on. Before,
  the served game ran on the files it was loaded from until a client sent `game.reset`
  or `script.reload`. `game.info` lists what was taken in (`taken_in`). An editor or
  agent that sent `game.reset` after each save can stop; one that relied on a save
  changing nothing until it asked now sees the change at its next command. No
  checksum moves.
- **`frost test --write` keeps a kept picture that changed.** It still writes the run's
  checksum and takes a shot's first picture, but a kept `shots/NAME.png` that changed is
  left as it is: the frame now is written beside it as `shots/NAME.new.png`, what changed
  as `shots/NAME.diff.png`, and the game's line says `HELD:`, exit status 1. A kept picture
  is the game maker's to replace: `frost test --write --accept-shots` writes over it as
  `--write` did before. No checksum moves.

- **The engine's own state is kept under its own name.** What the interface keeps (the focus,
  the input of the step before) is `frost_ui` and what streaming keeps is `frost_stream`, and
  a game in C# compiled for the web exports `frost_count`, `frost_fresh`, `frost_step` and
  `frost_stopped`. The checksum covers the names a world keeps its state under, so the
  recorded checksum of a game with a menu or with streamed cells moves, and nothing else of
  it: write it again with `frost test --write` (the run is the same step for step, but for
  that name). A moment from a peer on an engine from before is read under the new names.
- **`frost test` holds a recorded run to its scripts' work.** `frost test --write` now
  writes a `work` list beside `checkpoints`: the scripts' loop turns and calls up to each
  checkpoint, the same on every machine. A run whose every checksum holds but whose work
  differs fails, at the first step that differs from the game as accepted (or committed)
  and the lines whose work changed. **Existing recordings are not held to it until they
  are written again**: a project file with no `work` passes as before, so no test breaks
  on upgrade; run `frost test --write` to start holding one. A game with no script work
  writes none. Also new: `profile.flame` (the scripts' work and the steps' time as trees,
  with a diff against another stretch), from the scripts' stacks sampled every 1,024
  units of work while a profile is kept. And `profile.ab` (two versions of a game, a copy or
  a folder of changes, played on the same recorded steps: the same world or where they
  part, the scripts' work exactly, the time as pairs), `optimize.levers` and
  `optimize.try` (the engine's verdict on a change made in a copy: accepted, trade or
  rejected), with the reference page and skill `optimize` (`frost skills`). No checksum
  moves.

- **The profiler measures the graphics card and catches spikes.** Where the device has
  timestamps (Metal on Apple GPUs, Vulkan, Direct3D 12; not WebGL2 or the iOS simulator),
  each render pass's time on the card comes back a few frames late: `profile.frame` has
  `gpu`, `profile.frames` `gpu`, `present`, `missed` and `passes`, `render.passes`
  `gpu_ms`. New commands (and MCP tools): `profile.summary` (why frames are slow, in
  sentences), `profile.spikes` (slow frames and their causes; `wait_ms` long-polls) and
  `profile.watch`; and `frost profile summary GAME.toml`. Counted every frame:
  `triangles`, `triangles.shadow`, `lights.used`, `lights.left_out`, and the levels
  `gpu.texture_bytes`, `gpu.buffer_bytes`, `gpu.target_bytes`. `frost bench --draw` now
  waits for the card after each frame, so its `frame` row is a frame's whole cost and
  reads higher than before (it was the program's side alone); the new `gpu.wait` row is
  the wait. No checksum moves.

- **Vendetta is now Coldwave.** The command `ven` is `frost`, the engine's crates are
  `frost_*` (`ven_core` is `frost_core`), the environment variables `VEN_*` are `FROST_*`
  (`VEN_CACHE` is `FROST_CACHE`), the C# namespace `Ven` is `Coldwave` and the analyzer ids
  `VEN1xx` are `CW1xx`, the folder a game keeps beside it `.ven/` is `.frost/`, and the
  C# web compiler Fifth is Fusion (the Cargo feature `fifth` is `fusion`). The web player's
  files are `frost_player.*`, its page object `frost` and its saves' keys `frost.save.`; the
  default mobile id is `dev.coldwave.GAME`; the cache is `Caches/coldwave`. No old name
  is read any more: a game in C# writes `using Coldwave;`, a shell sets `FROST_CACHE`. A
  recorded game's checksum does not move. `[Fifth]` still marks a class until the next
  release (W0314). The entries below use the names of their day.

- **Play on your own phone**: `ven devices` lists the Android phones (USB and Wi-Fi),
  emulators and booted iOS simulators by name, how each is connected and whether it is
  ready, and says how to connect a phone; `ven devices --pair` pairs one over Wi-Fi.
  `ven export android --play` now plays on a connected phone before an emulator
  (`--device NAME|SERIAL` picks one, `--reinstall` replaces a copy signed with another key)
  and, at a terminal, shows the game's own lines until it ends or Ctrl-C: a script that ran
  `--play` at a terminal and expected it to return at once gets it back when the game ends.
  `ven play GAME.apk` plays an apk written before. Errors on a phone are `E0536`. No
  checksum moves.

- **Scripts can read the completed world checksum**: `world.checksum()` in Luau and
  `World.Checksum()` in C# return the same 16-digit hex string as the protocol and
  `ven run`: step N-1 while step N runs; at step 0, the loaded world before any step.
  The value stays fixed through the step. Reading it changes no state or checksum;
  existing recordings need no changes. It is worked out only for a game whose code names
  it; one read by a name put together while the game runs is refused.

- **Window activity is input**: Luau `events("away")` / `events("back")` (C#
  `Events.Read`) report lost focus, hidden windows and phone backgrounding, then return.
  Recordings keep their steps in `[input] activity`. They change no pause or audio
  policy; existing games can ignore them. OS-suspended transitions reach the next step.

- **A frame cap**: `[window] fps = 30` caps presented frames (1..=240), including on phones.
  Simulation stays at 60 steps per second and recorded checksums stay the same. Leave
  `fps` out for the existing display-paced presentation.

- **A web page can read and drive the game it shows**: the exported page's `ven` object
  has `ven.checksum()` (the world checksum `ven run` prints, after any step),
  `ven.drive(true)` (the page drives the clock: no step runs by itself),
  `ven.advance(n)` and `ven.replay(n)` (`n` steps now, on the keys held or on the
  recorded input, answering `{ step, checksum }`), `ven.reset()` and `ven.seek(step)`,
  and `ven.ready`, a promise kept when the game runs (`docs/web-page.md`). The web
  player no longer evaluates script from text (`emscripten_run_script` is gone from the
  page seam), so a page's Content-Security-Policy needs no `'unsafe-eval'` for any game.
  The player's exports are named `player_…` (`player_key`, `player_checksum`); the old
  names (`ven_key` and the rest) are exported beside them, and a page of your own that
  calls them plays on. `ven export web --player-name NAME` builds a player whose files,
  page object, save keys, printed lines and exports carry none of the engine's names
  (saves kept under `ven.save.` are not read by it). Two error messages say "the
  engine" and "the download" where they named the engine (`E0419`, `E0482`). A page
  that calls none of it plays as before. No game changes.
  and `ven.ready`, a promise kept when the game runs (`docs/web-page.md`; the player
  exports `ven_checksum`, `ven_drive`, `ven_step_now`, `ven_step_recorded`, `ven_reset`
  and `ven_seek`). The web player no longer evaluates script from text
  (`emscripten_run_script` is gone from the page seam), so a page's
  Content-Security-Policy needs no `'unsafe-eval'` for any game. A page that calls none
  of it plays as before. No game changes.

- **`ven new` says less**: it names the game it made and the three commands to run
  next; the agents' guides it writes beside the game are named one a line only with
  `--verbose`. The new game's `id` is made from its folder's name.
- **`ven run` no longer prints `view projection`**: the sixteen numbers a 3D game's
  last picture was drawn with are printed only with `VEN_VIEW_PROJECTION=1` set (the
  web test compares them with the page's); `frame.capture` still answers them.
- **A phone game's frame is the whole screen**: with `profile = "phone"` the frame runs
  under the notch, island and home bar (`[window] safe = "under"`), so a filling game shows
  no bars there; `frame.safe()` (C#: `Frame.Safe`) says how far in they reach, anchored UI
  keeps clear of them unless `Anchor.bleed = true`, and they are input written as
  `[input] safe` (`ven run --safe`). Write `safe = "inside"` for the old place. A desktop,
  a test and every recorded game have no insets, so no checksum moves. `frame.background`
  (C#: `Frame.Background`) sets the colour behind everything. A game's own `Anchor` field
  named `bleed` would be the engine's now.

- **Touch controls are made from a game's actions** when its project writes no `[input]
  fingers`: a stick for its axes, thumb buttons, a PAUSE corner button kept clear of the
  HUD; other menu actions only with `[input.touch] NAME = "corner"` (`ven check
  --explain-touch` lists them). A desktop or browser draws them only once a finger touches;
  a finger on one is no longer also the pointer with "MouseLeft" (a finger on a shown
  interface node still is). `fingers = []` has none, as before. **`profile = "phone"`**
  (and "web", "handheld"; "desktop" is the old behaviour) fills in `fit`, `orientation` and
  a phone's icon where the file leaves them out; `orientation = "any"` is new. No recorded
  game's checksum moves: the controls are input, as keys are.
- **A model's clips are in memory once**: a game with rigged models held each model's
  nodes, skins and clips twice, once to pose its picture and once for the joints its world
  reads; both now share one (34 MB of the open world's memory). No checksum moves.

- **Players release file bytes as they load assets**: web and Android read one file at a
  time from their host, and model pictures upload in bounded decode batches before the
  next batch is decoded. Uploaded model pixels and mipmaps are freed; sprite picking,
  sky lighting and font pages keep their CPU pixels. Reloads and replay checksums are
  unchanged. No project changes are needed.

- **A pictured sky is seen at its own size**: what is seen of `Sky.picture` was read from
  the 64 texels a side its light is worked out from, so any picture was a smear. It is now
  kept in a square `[render.sky] size` texels a side: 512 when left out (eight times finer
  each way), from 64 to 1024, and no more than half the picture's width. `size = 64` is the
  old picture. The sky's light (ambient, reflections) is worked out from the same 64 as
  before, so things are lit as they were. Memory: the sky's atlas on the graphics device
  goes from 1.5 MB to 5.8 MB at 512 (19.9 MB at 1024) while a pictured sky is shown; a sky
  with no picture takes what it did. A shot with a pictured sky in it changes: look at it
  and keep it. No game's checksum changes. `fixtures/skypicture` shows both.

- **Text keeps its strokes in a picture of another size**: the letters of the engine's own
  font are put on whole pixels of the picture they are drawn into. In a picture half the
  size its interface is designed for (`[ui] fit = 540` in a window 270 high, a small
  capture) a text of size 2 lost strokes and drew others twice, because every pixel's
  middle fell on the line between two font pixels; it is now drawn whole. A letter
  already on whole pixels is not moved, so a frame at its own size is the same picture.
  Below one picture pixel to a font pixel (size 1 at half size) strokes still cannot all
  be held. No game's checksum changes. `fixtures/halftext` shows it.

- **A thing scaled unevenly is lit as its surface lies**: a mesh's normals were turned by
  its placement as its corners are, which leans them the wrong way where the scale is not
  the same every way (a sphere with `sy = 3` was lit as if still round). They are now
  turned by the placement's inverse transpose there: alone, in a run of instances, bent by
  joints, and on a ground. A thing scaled alike every way is drawn to the bit as before. A
  shot of an unevenly scaled lit thing changes: look at it and keep it (`ven test --write`).
  `light.at` reads the same normal. No game's checksum changes.

- **A see-through mesh writes no depth**: a thing drawn see-through (a model's blended
  material, or `Mesh.blend` `"blend"`, `"add"` or `"premultiplied"`) is still tested against
  depth, so what is whole and nearer hides it, and no longer writes it: two beams or panes
  that cross are each seen through the other, where the one drawn first used to cut a hard
  notch into the other. A thing blended over
  what is behind it is drawn far side first, then near side, so a closed one is not seen
  inside out. `Mesh.depth = "write"` on a thing has the old behaviour. A thing faded by `Opacity` alone
  writes depth as before. A shot of see-through things that overlap changes: look at it
  and keep it (`ven test --write`). No game's checksum changes. `fixtures/beams` shows all
  three.

- **`Mesh.blend = "add"` and `"premultiplied"`**: a mesh's light can be added to what is
  behind it (`"add"`, as a 2D thing's `Blend` adds: a light beam, a flame; it fades into
  haze, casts no shadow and leaves no ambient occlusion), or drawn over it with a colour
  already times its alpha (`"premultiplied"`). In a graph with a 16-bit float target and
  `aces`, added light adds up above white before the tone curve. `"blend"`, `"opaque"` and
  `""` are as they were; a `Mesh.blend` of `"add"` or `"premultiplied"` was read as `""`
  before. No game's checksum changes.

- **A material's `fragment` alpha is a see-through thing's cover**: what a `[render.materials]`
  fragment function returns as alpha is how much of a blended thing (`Mesh.blend = "blend"`,
  or a model's blended material) covers what is behind it, pixel by pixel: a pane that
  clears by its angle, a beam that fades along itself. It was ignored (only `.rgb` was
  read). A fragment that returned 1 for a blended thing now draws it whole there: return
  `color.a` to keep the paint's own alpha. A thing that is not see-through draws as it did.

- **`ven export ios|android ... --play`** installs the app it wrote and starts it: on the
  device `adb` has (the SDK's first emulator is started with no window when none is, its
  process id and how to stop it printed), or in the booted iPhone simulator (the newest
  iPhone Xcode has is booted with no window when none is). A game with `[window] fit = "fill"` now takes the
  screen's shape on Android as it did on iOS: it kept its project's shape there, with bars.

- **C# on phones**: `ven export ios` and `ven export android` of a game in C# (a `ven`
  with C#) compile its scripts ahead of time with Native AOT into a shared library in the app (an
  iOS framework, an Android `libvenscripts.so`) that the player opens, where they were
  exported with no scripts to run (the player stopped with `E0309`). The phone's .NET runtime package is fetched once with `--fetch`
  (`E0311` names it). Nothing changes for a Luau game, the desktop or the web.

- **Names as people guess them first.** New: `input.just_pressed("jump")` and
  `input.just_released` (C# `Input.JustPressed`, `JustReleased`), `timer(2, "spawn", entity?,
  { loop = true })` (`World.Timer`), `play(entity, "run", { fade = 0.2 })` (`World.Play`),
  `tagged("enemy")` (`World.Tagged`), `physics.raycast(x, y, dx, dy, distance)`
  (`Physics.Raycast`), `require` as Luau's name for `library`, C#
  `foreach (Event e in Events.Read("contact_enter"))`, `Thing ==`, `!=` and `IsNone`, and
  `scene.load("level2")` for `level2.toml`. Renamed, the old names still working for one
  release with a warning that names the new one (`W0314`): `input.get(player, "action")`
  and `input.held(...)` to `input.get("action", player?)` (C# `Input.Get(action, player)`),
  `physics.ray` to `physics.linecast` (`Physics.Linecast`), the physics' events `contact`
  and `contact_end` to `contact_enter` and `contact_exit` (an old name is read as the new),
  C# `World.GetText` to `GetString` and `Table.Number`, `Text`, `Truth` to `GetNumber`,
  `GetString`, `GetBool`. `W0315` names a function another engine calls (`update`,
  `start`, `onCollisionEnter`) that this one never does; `W0308` says when the missing
  `step` is spelled `update`. An error on a line with a name from another engine
  (`input.getAxis`, `timer.after`, `Instantiate`, `Debug.Log`) says this engine's call and
  a line that works. A recorded game's checksum does not move: write the new names.

- **A 2D camera takes `Follow`**: `Follow = { of = "hero" }` on a 2D thing eases it to the
  named thing (`speed`, and `x`, `y` to stand off it), as 3D's does, with no script. `Follow`
  is declared in every game now: a 2D game that declares its own `Follow` must rename it
  (E0528). Games with no follower keep their checksums.
- **`ven test --write` takes a recording that is longer than `replay.steps` whole**: recorded on
  past the run the project file names, the run written is the recording's length (`steps = 3737`
  for a run recorded 5 steps longer), and the line says the recording went on. Before, it wrote
  the checksum of the old length and kept that length.

- **A part said no longer covers a value another copy landed**: `change.test {copy}` and
  `copy.land` fail where a part the change says differs inside a part said by another copy's landing
  since the copy's base, from the step that landing first changed it, naming the landing and its copy. A change
  that means to write over it says so with `!`: `help.Text@91!`.

- **`change.test {copy}` says first when the copy is behind**: a copy whose base is older than a
  landing that changed a file it changed too is told "this copy is behind landing N ...:
  copy.rebase it first" before what the test found, which reads as taking the landing away; the
  answer has `behind {base, landings, files}`, and a passing test of such a copy warns.

- **A change test that finds no value differing names what does**: in place of "no value a command
  shows differs: the random source stands elsewhere, or entities were made in another order",
  `change.test`, `copy.land` and `ven test --says` say each thing made or taken away whose parts
  were not said, with the line that made it and what to say (`queen_bar@3552`, or its parts), and
  for the random source how many more times the change drew it, the line that drew first, and
  `random@STEP`. `math.random` and `sound.play { vary }` keep who drew while blame is on. A thing
  said from a later step (`extra@40`) may be one the game does not have yet. No game's checksum
  changes.

- **A change that adds a thing can declare the thing numbers its script keeps in the same change**:
  `keeps_things` counts when either the game or the change has it, so adding `[zz_one]` to a
  scene together with `keeps_things({ "hero.e" })` passes `change.test` and lands; before, the
  test printed the same advice again until the declaration had landed by itself. A key below the
  top of a script's state is a part of its own: `state:main.luau:hero.e` holds or leaves out that
  value alone (before, it covered nothing). No game's checksum changes.

- **Large protocol answers are bounded, and `input.set` takes a map**: `profile.steps {}`
  lists the last two seconds (120 steps, about 10 KB) in place of the last minute (155
  KB on Breaker); a minute is `{from}`, any length `{buckets}`. `frame.at` leaves out of
  `light` the point and spot lights that give the pixel nothing because they are off,
  not drawn or out of reach, and counts them in `lights_left_out` ({off, not_drawn,
  out_of_reach}): 2.8 KB to 1.8 KB on Embers. `input.set {actions: {move_x: 1, jump: 1}}`
  holds several at once, as game.try's inputs write them, and its answer has `actions`
  (null for one); `player` may be left out (0). A parameter a command does not have
  says what it most likely meant. No game changes.
- **`ven reference words`**: one name for each thing (entity, which the editor calls a
  thing; component, which `world.checksum` calls a part; recording, run, replay, test,
  accept; a game's player and an export's player), a page of the reference, a skill
  and `reference.read {name: "words"}`. No game changes.
- **Shipped text names no path of the engine's source**: the skills, a game's and the
  download's AGENTS.md, the README and `csharp.md` named `crates/...`, `docs/...`,
  `fixtures/...`, Rust test files and `cargo` commands, which a download does not have;
  they now say what those held, or point at a `ven reference` page. A test holds every
  shipped file to it. No game changes.
- **`ven test --write` accepts, and says so**: a game it wrote for says `ACCEPTED:`
  (exit status 0), and a shot whose kept picture changed is written over, with
  `shots/NAME.diff.png` beside it (the new frame in grey, what changed in magenta) and
  the line naming both. It said `FAILED` with exit status 1 and left the pictures to
  `ven check --shots --write-shots`, which still writes every picture. Look at the
  `.diff.png` pictures before committing; they are not read by anything. No game
  changes.
- **The download's root has a toolchain AGENTS.md**: it was a game's (naming
  `.claude/skills` and `.mcp.json`, which are not there); it now says the folder is the
  toolchain, to run `./ven new NAME` and work inside the game, whose own `AGENTS.md`
  is as before. A game's `AGENTS.md` says what `ven reference --all` is in plain words.
  No game changes.
- **`ven doctor`**: says whether this machine and this `ven` are ready (on PATH,
  `templates/` and `players/` beside it, the macOS quarantine mark, the .NET SDK for
  C#), each that is not with the line that fixes it. No game changes.
- **`ven help` is short**: `ven`, `ven help` and `ven --help` print the commands a game
  is made with (new, dev, check, test, run, export, reference, mcp/serve) in under 25
  lines, not 360 lines that opened with the maintainers' `budgets`. Every command is
  `ven help --all` (or `ven --help --all`); `ven help COMMAND` is as it was.
- **`ven --version` says the build's features, and E0519 says what to do about a moved
  `ven`**: the line ends in ` +csharp +dotnet` for the download with C# (` +nodevices`
  for one with no sound device), and is as it was for the plain build. E0519 (no
  templates beside `ven`) says a `ven` copied out of its folder finds neither
  `templates/` nor `players/`, and gives the link (`ln -s`) and PATH lines that fix it.
  No game changes.
- **A new game's `.mcp.json` names `ven` by its absolute path**: `"command"` was the bare
  `"ven"`, which a harness could not start when `ven` was not on its PATH (a download
  run as `./ven`), and it said nothing. `ven skills --here` writes it again after `ven`
  or the game moves, unless it was edited. No game changes.
- **`ven reference --search` is never silently empty**: a word matches by its stem
  (`colliding` finds `Collider`), another engine's name finds what it is here
  (`Destroy` finds `despawn`), entries with only some of the words follow a line that
  says so, and a search that matches nothing says so and names the closest topics. The
  protocol's `reference.search` is the same. No game changes.
- **A script's runtime error names what was nil**: `attempt to call a nil value` goes on
  `: \`sound.paly\` is not a function (it is nil). Did you mean \`sound.play\`?`; a name
  another engine has says what it is here (`Destroy`: `despawn`, `audio.play`:
  `sound.play`, `Update`: `step`, with its reference page); `attempt to index nil with
  'foo'` goes on `: \`undefinedthing\` is an undefined global.` or `: \`enemy\` is nil.`; a
  value of the wrong kind is said in Luau's words (`\`set\` was given nil as argument 1,
  where it takes a number or a table`), not Rust's (`Either<f64, Table>`). `ven run`
  adds a line `main.luau:16:13: step 1 failed here.` with the command that shows the
  game just before it. Luau's own words still start each message. No game changes.
- **An unknown name says what it most likely meant, first**: a component, field, key,
  project key, sound, picture, model, template, protocol command or `ven` command one or
  two letters off (case not counted, two letters swapped counted as one) now reads
  `... Did you mean "Transform"?` before the list of names, from one helper
  (`ven_core::meant`). A scene's unknown component names every line that uses it
  (`So does line 5.`). `ven check` prints the place once: `scene.toml:10: E0103: ...`,
  not `scene.toml:10: scene.toml: E0103 line 10: ...`; the protocol's message is as it
  was. A field error from a script lists the component's fields. No game changes.
- **`ven check` plays the game's first second**: a game that loads is played for 60
  steps on its recording (at rest when the recording is in a file of its own), and the
  first step that fails is an error, ending `(found by `ven check`, which plays the
  game's first second: it failed in step N.)`. A misspelt component, field, function,
  global or sound in `step` no longer passes the check and dies in the first run. The
  protocol's `game.check` says the same. No game changes.
- **`ven serve --progress` tells a game's load as it goes**: before the protocol starts,
  one JSON line on standard output per file loaded,
  `{"event":"game.starting","phase":"scene"|"scripts"|"pictures"|"models","done":N,"total":M,"file":"..."}`,
  then `{"event":"game.started"}`; on a terminal, one line on standard error written over
  in place. Without the flag the output is as it was. No game changes.
- **A phone's game is cooked for a phone**: `ven export ios` and `ven export android` cooked
  a game's models as for a desktop; they now cook them as for the web (the `phone` profile:
  a picture inside a `.glb` packed, and no longer than 2,048 pixels a side). An app with
  such models is smaller, and a picture larger than that is drawn from its smaller copy.
  No checksum moves: pictures are no input of a game's.

- **`ven run --size WxH` draws the pictures that size and no longer changes the game**: a
  run's shots and frames are W by H, the frame filling them (a video at 1920x1080), and the
  game plays in its own frame, the one its recording was made in, so its checksums are the
  same at any size. Before, `--size` gave the game another frame, which the game sees (its
  interface anchored to the frame's edges, a 3D camera's sides, a 2D game's world,
  `frame.size()`), so Embers at 1920x1080 came to another run checksum than its recording's.
  To run a game at another shape as `--size` did, write `--frame WxH`; W0456 says when that
  replays a recording in another frame than its own, and to use `--size` for bigger
  pictures of the same run. No game's checksum changes.

- **The C# web compiler is called Fusion, and its attribute is `[FusionCompile]`**, as Unity's
  Burst has `[BurstCompile]`: mark every C# Step class `[FusionCompile]` for `ven export web`.
  `[Fifth]` still marks a class the same way until the next release, and `ven check`, `ven run`
  and `ven export web` warn `W0314` on its line ("`[Fifth]` is now `[FusionCompile]`; the old
  name works until the next release"): write `[FusionCompile]` in its place. A script's own
  type may not be named `FusionCompileAttribute` (`VEN102`). Messages that said Fifth say
  Fusion. No game's checksum changes.

- **A file named through `..` inside the game exports and loads**: a model whose picture is
  `../textures/t.png` from its own folder was refused by `ven export` (`E0511`, outside the
  project's folder) although it is inside, and a page could not find such a file among
  those handed to it (`E0401`). Both now resolve the `..`; a path that leaves the game's
  folder is refused as before.

- **`ven schema [--kind scene|project|ground] [GAME.toml]` prints a scene's, a project file's
  or a ground file's JSON Schema**, made from the engine's own component schemas, the reader's own key lists
  and the reference's words, with the game's components, comments and actions: an editor
  with Taplo or Even Better TOML completes and checks a file that begins
  `#:schema ./scene.schema.json`. `world.components` says each text field's `words` (a 3D
  collider's `"box"`, `"sphere"`, `"capsule"`, `"cylinder"`, `"ground"`). No game changes.

- **JPEG pictures are read**: a sprite's `.jpg` or `.jpeg`, a picture a `.gltf` names
  and one inside a `.glb` now draw (baseline or progressive, 8 bits a channel; EXIF
  orientation is not applied). A model refused for its JPEG pictures now loads: no
  conversion to PNG is needed. A tool reads the JPEG when it loads or exports the game;
  `ven export` ships a sprite's or a model's neighbouring JPEG as the PNG of its pixels
  under its own name, so no player grows and a JPEG saves no download. One that cannot
  be read (12 bits, lossless, arithmetic coding, cut short) is `E0534`, naming the
  file. Games with no JPEG keep their checksums and pictures.
- **The rest of the keyboard has names**: `[input.keys]` can bind "PageUp", "PageDown",
  "Home", "End", "Insert", "Delete", "Backspace", "F1" to "F12", "ShiftLeft" and the other
  modifiers by side, "CapsLock", punctuation ("BracketLeft", "Semicolon", "Backquote" and
  the rest) and the number pad ("Numpad0" to "NumpadEnter"), named as a browser's `code`
  names the key's place on any layout. `E0602` now says what a name probably meant
  ("Shift": "ShiftLeft"). A key the system or browser keeps (F5, Ctrl+W, Cmd+Q, Alt+F4)
  may never reach a game.

- **The mouse's wheel, its motion and a captured pointer**: `"MouseWheel"`, `"MouseWheelX"`
  (notches) and `"MouseDeltaX"`, `"MouseDeltaY"` (the frame's pixels this step) bind in
  `[input.keys]` like a stick, recorded and replayed as any action and not held to -1 to
  1. `input.capture(player, on)` / C# `Input.Capture` hides and holds the pointer (a
  browser's pointer lock, at the next press); `input.captured(player)` / `Input.Captured`
  says whether it was granted, recorded as `captured = true` in a stretch's `player` table.
  The ask is world state: a game that asks moves its checksum, one that never asks keeps it.
  A game with its own action named `MouseWheel` and the like is not affected; a project
  that bound those names as keys was refused before. The protocol adds `input.capture`.

- **`ven projects DIR --deep [N]` finds the games in the folders under a folder**: a
  repository whose game is a folder down (`mygame/mygame.toml`) listed nothing. With
  `--deep` (3 folders down unless a number says) each file is named from the folder asked
  about and has its `folder`, `replay` and `main`, true for the one file of each folder
  that is its game. Without `--deep` the listing is as it was. No game changes.

- **Every web player has a megabyte of stack**: a 2D player's web build had Emscripten's
  64 kB and could run out in WebGL2 (a page that never drew). It now has what a 3D one
  has, set in one place; the page starts with 960 kB more memory (about 18.4 MB in
  WebGL2), and the download is the same. Nothing to write for the old behaviour.

- Physical cumulus now has depth, self-shadowing and eroded edges. Moonlit ground is
  brighter and warm twilight lasts longer in sky lighting and reflections, including
  under ACES. Physical-sky pictures change; simulation and legacy skies do not.
  There is no switch for the previous physical-cloud shading. The sun stays HDR for
  the existing bloom pass.

- Physical skies shade clouds per pixel, with clearer desert weather, moonlit nights
  and a half-degree sun and moon. Live atmosphere/reflection rebuilds use fixed work
  per step and cross-fade; captures settle the same sky regardless of frame history.
  Legacy skies keep their pictures. `fixtures/sky/physical/showcase.toml` adds a 1080p view.

- Sky can opt into a physical atmosphere with `model = "physical"`, a named `look`
  (`clear`, `desert`, `alpine`, `overcast`, `storm`), or an equirectangular PNG `picture`.
  It adds atmosphere tables, stars, moon phase, two cloud sheets, cloud shadows, SH sky
  light, rough sky reflections and aerial perspective on all base backends. Existing
  skies with those three fields empty retain their picture and recorded checksums.
  See `ven reference 3d` and `fixtures/sky/physical`.

- **Point lights and more spots cast shadows**: a drawn point or spot with `shadows =
  true` besides the one spot with its own map now casts into a 2048² shadow atlas (a point
  six 512² faces, a spot 1024²; two points and a spot at most, those giving the view most
  light first, fading as they near the best left out). Checksums do not move; a picture
  with a point light that said `shadows = true` (which did nothing) or a second shadowing
  spot now has their shadows: set `shadows = false` for the old picture.
- **A thing's own far cut**: `Mesh.far` (metres; 0, as before, the project's `[lods] far`)
  cuts one thing at its own distance, faded out like the project's. Checksums do not move
  while it is 0.
- **Levels of detail and a far cut**: a model `x.glb` with `x.lod1.glb` or `x.lod2.glb`
  beside it is drawn at the level its size in the picture asks for (`[lods] sizes`), and
  nothing past `[lods] far` metres is drawn; both fade through a screen door (over `[lods]
  band` of each size either way, 0.10 unless said), so nothing
  pops and a picture never depends on the pictures before it. The levels are the game's
  files (an export takes them). Picture only: checksums, `bone` and what a thing holds are
  as they were. A game with no level files and no `[lods] far` draws as before, to the
  byte. A level whose skin is not its model's is refused (E0491); `ven check` warns of one
  painted otherwise (W0462). `frame.at` says the `lod` drawn at the pixel; `ven bench`
  counts `lod0` to `lod2` and `far_culled`.
- **One material of a model can be tinted**: `Tints = { list = "wax_seal = 0xff3020, #2 =
  0x2050ff" }` beside a `Mesh` multiplies the parts of each named material (by its name in
  the file, or `#` and its place) by a colour, over `Mesh.tint` and the thing's Tint; the
  rest are as they were. `E0483` refuses text that is not tints or names a material the
  model has not. A new component: checksums do not move, and things tinted otherwise are
  still drawn together. A game's own component named `Tints` must be renamed.
- **A streamed game's checksum moves once**: a cell's thing saved as it leaves no longer
  keeps a field the engine added later while it holds its default (`Mesh.roughness`,
  `metallic`, `blend` among them), as the world's checksum never counted one. So from now
  on a field the engine adds moves no streamed game's run; this once, a game with
  `[stream]` whose things go dormant has a new checksum: play it, see that it is right,
  and `ven test --write`. A row saved by an older engine, with every field, still comes in
  as it was.
- **A cycle a little off goes round, and `[poses]` says so over the model**: a clip goes
  round when each joint ends within a millimetre, two degrees and a thousandth of its size
  of where it began (model importer 8; it was a ten-thousandth of each), so a bought idle
  whose hips end 0.1 mm off loops now, with no tick where it starts again: the cook bends
  each channel of a clip that goes round so its last key is its first, the miss spread
  over the clip (a risen's idle's left hand jumped about 2 cm each cycle). A clip the
  project's `[poses]` names goes round or holds its end as its `loop` says (left out:
  true), whatever the model: `[poses] Idle = { seconds = 2.5 }` has it go round, and only
  another length is refused (E0486). `ven check` says (W0461) which joint and how far of a
  clip a `Pose` plays that nearly goes round and holds its end. Models are cooked again;
  no fixture's model, picture or checksum changes.
- **The lights that light the view are drawn, up to sixteen**: each frame a picture lights
  the 16 point and spot lights (was the first 8 by slot) that give what the eye sees the
  most light: brightness, and nearness to the eye for the range; a light that is off (no
  energy, a `night` lamp by day) or reaches nothing in view takes no place, and ties go
  to the lower entity. With more than 16, the last drawn dim toward the best left out, so
  none pops. Checksums do not move; a picture with more than eight such lights, or with
  off or unseen ones among its first eight, now lights the ones it left dark. There is no
  switch for the old rule: to keep a light out, turn its `energy` to 0.
- **A clip that goes round goes round for its joints too**: `bone`, `World.Bone` and what a
  `Parent.joint` holds read a `Pose` at the moment of its clip the picture shows, round and
  round for a clip that ends where it began. Before, they held the clip's last key once
  `Pose.time` passed its length, so a held sword and a script's foot stopped after one
  cycle while the figure ran on. A game that reads a joint past a looping clip's length
  moves; no fixture does.
- **Posed models are bent on the graphics device**: a `Pose` works out its model's joints
  on the CPU, once a pose, and the vertex stage bends the model's own meshes by them (four
  joints a corner) in the picture and in every shadow map, natively, in WebGL2 and in
  WebGPU; every thing on one model is one instanced draw a part. A posed mesh is drawn by
  pipelines of its own, made as a game with a rigged model loads, so an unposed mesh is the same
  picture as before to the byte; a posed one is within one level but at a rare edge pixel
  (fixtures/figure's clips shot, taken again: one pixel by 3). A thing holding another
  at a joint (`Parent.joint`) shares its pose with every thing at the same moment; one with
  a `Bone` of its own keeps its own. Checksums are unchanged.
- **Ambient occlusion**: `[render] ao = { radius = 1.0, strength = 1.0 }` darkens the
  ambient light (and the sky a metal mirrors) in corners and where things touch; sun, lamps,
  shadows, emission and layers are untouched. Off unless written, so existing games,
  checksums and pictures are unchanged. It works with the engine's passes, a `bloom`, or a
  game's own (float light and `aces` included), natively and in both web builds. A game's
  own effect named `ao` or `ao_blur` must be renamed (they are now the engine's), and one
  that writes `ao` must not name a target or pass `ao`, `ao_distance`, `ao_depth`,
  `ao_rough`, `ao_seen`, `ao_occlude` or `ao_soften`. `frame.at` names it unread.
- **Bloom between passes and interface design units**: `add` keeps radiance above one
  in float targets, so a later `aces` can tone-map it. An 8-bit target still clamps as
  before; use one to retain that clamp. Float `bright` keeps unnormalized radiance,
  including at threshold 1; 8-bit `bright` requires a threshold below 1. Graphs reject
  nonfinite effect parameters. Graphs with unequal colour/depth target sizes
  or `read` on a drawing pass are refused when loading. `[ui] fit = H` gives screen
  interfaces a design height, including text in 3D; omit it for the old pixel units.
  Luau `ui.measure` / C# `Ui.Measure` measure text and styles, and `Wrap.ellipsis`
  truncates to `Wrap.w` (false keeps wrapping and old checksums). `input.keys` /
  `Input.Keys` return the current device's binding labels. Recordings keep device
  hints in `player = { id = 0, device = "pad" }`; old recordings use keyboard labels.

- **Smoother 3D edges**: `[render] msaa = 4` uses four samples for sky and meshes,
  with alpha-to-coverage on MASK materials. It resolves into the colour target's own
  format before effects or UI; float targets stay float. Default `1` keeps the old path.
- **Model back faces**: `[render] cull = true` honours glTF `doubleSided`, including
  mirrored instances. Default `false` preserves existing pictures pending GPU review.
- **Model samplers**: `[render] samplers = true` honours each texture slot's wrap and
  min/mag/mip filters, with up to 8x anisotropy for fully linear mipmapped sampling.
  Default `false` keeps the previous shared repeat/trilinear sampler. Cooked models
  now keep samplers (VMSH 5); older cooked models still read.
- **Unread model data is reported**: embedded JPEG and damaged PNG pictures fail by
  name instead of drawing white. Convert them to PNG and update/re-embed them; changing
  the container to `.glb` does not convert pictures. `ven check` and `ven cook` report
  unsupported material extensions, texture transforms/UV sets, lights and cameras as
  W0460. No JPEG decoder is added; there is no switch for the old silent loss.
- **Streamed scene cells**: `[stream]` declares deterministic residency before physics,
  entry budgets, dormant changes, world-owned migrants, `cell.enter`/`cell.leave`, Luau
  `stream.loaded`/`stream.hold`, C# `Scene.Loaded`/`Scene.Hold`, and protocol `stream.read`.
  Games without `[stream]` retain their checksums. Cell text/assets load eagerly; live
  entity and body residency is bounded. See `ven reference project`.

- **A frame that fills the screen**: `[window] fit = "fill"` gives the frame the shape of
  the screen's safe part, its height kept and its width grown (a tall frame: its width
  kept); left out, or `"letterbox"`, the frame keeps its size as before. `frame.size()`
  says the frame the game runs in. The frame is part of a run's input: a run at another
  shape than `[window] size` writes `frame = [W, H]` at the head of its recording
  (`[input] frame`), and `ven run`, `ven test` and the players' test flags replay it in
  that frame; a recording with no frame replays at `[window] size`. `fixtures/fill`
  holds one game at two shapes; Embers fills, and `fixtures/embers/phone.toml` holds a
  run at an iPhone's shape (1060 by 540) to its own checksum.
- **Phones**: `ven export ios` writes an app for the iPhone simulator (`--device`: an
  iPhone, unsigned) and `ven export android` an apk for arm64 Android 8.0 and later,
  signed with a debug key; `docs/export.md` says what a real phone and a store need. A
  game plays on them as it is: the same checksum as `ven run`, a finger as the pointer
  and in the finger slots. The graphics device asks for no more than the adapter offers
  (a phone's may offer less than wgpu's defaults), which changes nothing where the
  adapter has them. Android exports of games with `[net]` request Internet permission
  so their multiplayer menus can host and join. No game behaves differently. A player
  held at a step (`--hold N`) prints the run's checksum on a line after the world's.
  On Android a game whose activity the system destroys (the developer option that keeps
  no activities; a setting no manifest names) ends with its saves finished and starts
  again from them with the next activity: what a game must keep, it saves.
- **Luau queries can carry numeric columns**: `each("Bunny", {"Transform.x", "Bunny.vx"})`
  returns IDs and copied f64 buffers; `set(ids, component, field, buffer)` writes one back.
  Writes follow list order with scalar conversions and lifetime checks. A bad entry stops
  there, keeping earlier writes. Existing scripts and checksums are unchanged.

- **Scripts reach model joints**: `Bone` overrides local rotation and optional translation;
  `bone` / `World.Bone` reads the world pose, and `Parent.joint` attaches a tool.
  `screen.project` / `screen.ray` (`Screen.Project` / `Screen.Ray`) convert world and pointer
  coordinates. Overrides and attachments opt their model clips into stepping before scripts,
  with exact posing for pictures and shadows; other games keep their checksums and timing.
  A game's own component named `Bone` must be renamed (E0528). Spatial C# reads now include
  queued writes; read before writing to retain the previous pose.

- **Fifth C# ships to the web**: `ven export web` compiles marked Step classes to
  one module beside the player, with no .NET in the browser. Both web backends use
  the same column/state door; desktop runs keep .NET. Unmarked C# still refuses web
  export and names `[Fifth]` as the route. See `docs/csharp.md` and
  `demos/bunnymark-fifth`; existing Luau and desktop games keep their behaviour.
- **Agent harness files ship with games**: `ven new` installs reference skills in
  `.claude/skills`, a stdio MCP registration and short `AGENTS.md`. Existing games use
  `ven skills --here`; edited files are preserved using the previous installation's
  bytes. `ven skills --out DIR` installs skills alone. MCP tool descriptions are now
  short selection hints; full contracts remain in `ven reference protocol.COMMAND`.
  Gameplay and recorded checksums are unchanged. See `docs/agent-harnesses.md`.
- **The reference opens small**: `ven reference` now prints the game-making core and
  page index. Fetch a page or call by name, or use `--search words`; `--all` keeps the
  previous whole output. `reference.read` and `reference.search` serve the same text
  inside the editor. New games and releases include short game-making instructions.
  The core plus index is limited to 3,000 tokens and each page to 7,000;
  `ven budgets` fails naming any page over its limit. The whole output has no total limit.
  Gameplay and recorded checksums are unchanged.
- **Fifth trees can be compiled without .NET**: the engine now holds its WebAssembly
  emitter and its replay checks. This first compiler piece takes trees and returns bytes;
  web export is not wired to it yet, and existing games keep their behaviour.
- **A together test costs what a plain one does, and six smaller fixes**: `change.test`
  with `with` no longer reads every field of both games at every step (Breaker's 7,236
  steps: 194 s, now 1.2 s, what a test without `with` takes). `differs.comparison` is made
  only after a field differs, by playing each run again to that step, so `extra_steps`
  now counts every column: at most (hands + 1) times the step. With `before`, a
  change of `with` alone is played over `before`, not over the served game, where it
  showed the together value. `project.undo {landing}` removes a shot the landing
  added, leaves no `.ven/undo-landing` behind, and `undone` stays true after the
  journal's 64 changes. `ven export` of a game in C# names packages restored as
  download dependencies too, and of two versions with the same numbers takes the
  release over a pre-release (`rc.10` over `rc.2`). `ven run --record` writes an input
  that goes from 0 to -0. A peer's input that is NaN or an infinity is refused
  (`E0547`): send finite numbers. No recorded checksum moves.
- **Playable engine demos**: `demos/` adds Bunnymark, grid-based boids in Luau and C#,
  and a Jolt box pyramid, with small recorded runs and reproducible benchmark tools.
  Existing games and their checksums are unchanged.
- **Opt-in HDR presentation**: an `aces` frame-graph effect makes float mesh/sky
  passes retain linear light above 1, including emission, fog and blending. The effect
  applies exposure (`strength`, default 1), the ACES fitted curve, then sRGB encoding.
  Draw layers after it to leave UI/text unchanged; `fixtures/torch/tonemap.toml` shows how.
  Without `aces`, existing pixels, targets and pass counts stay unchanged. WebGL2 now
  accepts half-float targets when renderable, filterable and blendable; unsupported
  devices refuse the graph (E0208). `frame.at` names the presentation unread.
  A game's own effect named `aces` must be renamed. This adds no visible beam.
- **Custom fields can hold doubles and unsigned words**: declare `{ f64 = 0.0 }`
  or `{ u32 = 0 }` in `[components]`. Luau, C# columns and `[State]` (`uint`),
  scenes, snapshots and inspection preserve their precision. Float equality and
  checksums treat all NaNs alike, as before. Existing declarations and recorded
  checksums are unchanged; no migration is needed.
- **Fog without a Sky**: in 3D, `Fog = { color = 0x183040, density = 0.058 }` on
  the lowest entity fades lit meshes and ground by `1 - exp(-(density * distance)^2)`.
  Defaults are black and density 0 (off); a Sky keeps its existing haze and ignores Fog.
  No Fog keeps the old pixels and checksums. A game's own `Fog` component must be renamed.
  `frame.at` explains fog colour and share; this adds no visible torch beam.
- **A torch can project a picture**: the shadow-winning spot's `Light.cookie` names a PNG
  as other pictures do, multiplying its light by linear RGB and alpha across the cone.
  The default `""` keeps previous checksums and pixels, with no cookie sampling or pass.
  Other lights ignore it. `frame.at` explicitly names its unsampled cookie.
- **One spot can cast shadows**: `Light = { kind = "spot", shadows = true }` uses a
  1024² perspective map with soft edges, including posed meshes and ground, beside the
  sun's map. Among the first eight point/spot lights, the lowest entity spot requesting
  shadows with `0 < outer < 90` wins. Set `shadows = false` for the old appearance and
  no extra pass. `frame.at` names its unread shadow map; its colour is then partial.
- **Embers takes place in a ruined foundry**: both language versions add staggered
  outer piers, broken walls, distant towers, bronze ground inlays and three warm lamps.
  Five ember spill lights leave room for the lamps within the eight-light limit; all
  eight stones and the warden eyes keep their emission. Pickup sparks are larger,
  live longer and number 32. Only dressing and effects change the recorded worlds;
  keep the older arena scene and script together to keep the older appearance.
- **Together tests show each change alone**: `change.test` with `with` adds
  `differs.comparison` for a differing component field: each change's own value,
  last writer and up to five observed steps beside the combined run. `was` remains
  the test reference. Missing values and unplayable standalone runs are explicit;
  `extra_steps` reports standalone work needed. Gameplay and checksums are unchanged.
- **3D light shares follow materials**: `frame.at` now includes roughness and metal
  overrides, sky reflection, emission and tint inherited from parents. For transparency,
  `color` is the premultiplied surface contribution and `cover` its coverage; `unread`
  names the unseen destination and other unsampled inputs. Ordinary opaque materials
  keep their answers. Rendering and recorded checksums are unchanged.
- **Rollback corrects an input whose zero has the other sign.** A late `-0` used to
  leave a prediction of `+0` in place (and conversely), so a script that distinguishes
  them could disagree with a peer that had the input on time. Corrections now compare
  the input's bits. Input history and its recording text preserve `-0.0` too, so a
  recorded network game replays with the same signs. Finite nonzero inputs are unchanged.
- **A C# desktop export reports only the package versions its restore used**, even
  when its cache holds other versions from earlier exports. An unused version fetched
  from nuget.org no longer makes an export from the SDK's own packages say it fetched.
  The SDK's newest package version is compared as numbers: `11.0.10` follows `11.0.9`.
  Nothing changes in a game's run.
- **Undo one landing**: `project.undo {landing}` reverses a landing still in this session's
  journal, merging around later independent edits and testing the inverse before writing it.
  A clash or an unsaid change is refused (`E0470`); replay sums and changed shots are written
  for the resulting game. The inverse is a new change, undone/redone by ordinary
  `project.undo`/`project.redo`. A game with shots needs a graphics adapter. Without
  `landing`, undo behaves as before. `copy.list` reads saved base texts only for changed files.
- **Embers shows the new rendering and sound tools**: the Luau and C# games give embers
  and warden eyes `Emission`, fade waking wardens with `Opacity`, add short foot specks,
  metal wall caps and dusk haze, and place pickup sounds in the arena with an explicit
  distance range. Collection sparks are smaller and bloom is gentler. Their replay
  checksums change for the visual components and bursts; the recording, rules and
  gameplay state stay the same. Existing games are unaffected; to keep an older Embers
  look, keep its scene, models, script and render/sound settings together.
- **Joining a game under way, and coming back**: `net.run {begin_with}` and `[net]
  begin_with` begin a game before every seat is taken; a `net.join` to it takes an open seat
  by a moment of the game sent as bytes, and `net.join {token}` (a menu's `net.join()`,
  which a shipped player gives the token it kept) takes back the seat its player left
  (`E0568`, `E0569`). `net.status` has `token`, `open` and `join`. No game plays or sums
  differently.
- **A game's own menu hosts and joins**: scripts have `net.host(address?)`,
  `net.join(address?)`, `net.cancel()`, `net.state()` and `net.player()` (C#: `Net`), and
  `[net]` takes `start` (the scene every peer starts in at step 0 once everyone is in)
  and `address`. A script that defined a global `net` of its own now hides the engine's.
  Duel's recording moved into `fixtures/duel/run.toml`; no checksum moved.
- **Particles**: an `Emitter` part and `emit(thing, n)` (C#'s `World.Emit`) let a thing's
  specks go as one `Burst`, drawn from a seed and its age and in no world: squares in 2D,
  unlit squares that face the camera in 3D. Both `Emitter` and `Burst` are declared in every
  game: a game's own component of either name must be renamed (`E0528`). A game with
  neither is as it was.
- **A bloom in one line**: `[render] bloom = { threshold, strength }` (0.85 and 1.5 when
  left out) adds a bloom to the graph the engine makes, in 2D and 3D; a game with its own
  `passes` is refused the line in words. No game that has no such line behaves
  differently.
- **Sound in 3D**: in a 3D game `sound.play(name, { at = thing })` (C#'s `Sound.Play(at:)`)
  is heard from where the thing is against the camera that sees: panned by the camera's
  own right and quieter with distance, whole within 2 metres and nothing past 30, which
  `[sound] near, far` and a play's own `near` and `far` change. It was panned by the
  thing's world x against the camera's x and never faded. A 2D game, and a play with `x`
  or no place, is heard as it was.
- **A 3D thing's light of its own**: `Emission = { color, strength }` beside a `Mesh` adds its
  colour times its strength to what lights it, with its parents', and a graph that blooms
  spreads a strong one into a halo. `Emission` is declared in every 3D game: a 3D game's
  own component of that name must be renamed (`E0528`). No game that has none draws
  differently.
- **A game's component named as one of the engine's is told so**: a project's
  `[components]` that declares a name the engine owns is refused with `E0528` (was
  `E0001`), which names it, the revision that took it and says to rename the game's own.
- **A 3D thing takes its `Tint`**, as a 2D one does: `Tint = { color }` beside a `Mesh` (and
  on every thing it is under, by `Parent`) multiplies its colour, with `Mesh.tint`, which
  stays. A 3D game that gave a Mesh thing a `Tint` other than white sees it tinted where it
  was not; no other game draws differently.
- **A 3D thing fades by its `Opacity`**, as a 2D one does: `Opacity = { alpha = 0.5 }` beside
  a `Mesh` (and on every thing it is under, by `Parent`) covers what is behind it by that
  much, drawn after every whole thing as a see-through model is; at 0 it is not drawn. Its
  shadow stays whole. A 3D game that gave a Mesh thing an `Opacity` below 1 sees it fade
  where it was drawn whole; no other game draws differently.
- **A metal under a sky mirrors it**: in a game with a `Sky`, a metal surface adds the
  sky's colours the way it reflects (blurred as it is rougher), times its own colour. A
  game with no Sky, or whose models have no metal, draws as it did.
- **Tags**: every game has a `Tags = { list = "pushable, heavy" }` part, the words a thing
  is known by, and `world.query {tag}` finds the things whose list holds a word; a script
  reads them as any part (`get(e, "Tags", "list")`, `each`). A game that declared a
  component of its own named `Tags` must rename it. No other game behaves differently,
  every checksum the same.
- **The game's own picture at another shape**: `frame.capture {fill: true, width,
  height}` draws the frame from the game's camera into exactly that size with no bars,
  the world going on beside the frame, and says where the frame is (`game_rect`);
  `frame.view {fill}` says the same. No game behaves differently.
- **A thing's say over its model's look, told to the editor**: `Mesh` gains `roughness`
  and `metallic` (below 0, the default: the model's own) and `blend` (`""`, the default:
  as the model says; `"blend"`; `"opaque"`), each out of the checksum while at its
  default, so every recorded game holds. `assets.cooked` keeps each part's `material` (its
  name) and adds `paint`, what that material is. No game behaves differently.
- **A model's material drawn as glTF says**: a material whose `alphaMode` is `BLEND` is
  see-through by its alpha and drawn after everything that is not, the farthest first
  (it was drawn opaque); a `doubleSided` one lights its back faces as its front ones
  (they were lit as facing away); an occlusion picture of its own darkens what it covers
  (only one packed with metal and roughness did); and the base colour picture's
  `KHR_texture_transform` moves, turns and scales every picture of its material (it was
  left out). The model importer (6) keeps the transform (VMSH 4), so every model is cooked
  again once. A game with such a model draws differently; its checksum does not move. No
  way to have the old pictures: remove the field from the model.
- **A shipped game plays over a network**: `ven export desktop` gives a game with a
  `[net]` table a player with the `net` feature, which takes `--host [IP:PORT]` and
  `--join IP:PORT` (`--for SECONDS` with no window); a game without one is exported as
  before, with no network code. A peer the others dropped for silence ends with E0549
  ("the others played on without you from step N"). `net.condition` takes
  `cut_after_ms` and `cut_for_ms`.
- **Multiplayer, live**: `ven dev GAME.toml --host` and `--join IP:PORT` play a game
  with other windows at 60 steps a second; `ven run --headless --host|--join --seconds S`
  plays with no window. `net.desync` takes `entity`, `component` and `field`;
  `net.status`'s `desync` names who last wrote the value on each side (`written_here`,
  `written_there`) and `net.status` has `words`. `fixtures/duel`'s `Match` has `travel`,
  so its checksums moved. No other game plays or sums differently.
- **Together copies**: `copy.make {of: [copies]}` makes a copy that shows those copies' changes merged on the game,
  never landed; it goes when one of them changes. The landing log keeps the texts of its most recent 256 landings.
- **`copy.diff`**: what a copy changed, or a landing wrote, line by line, bounded. The landing log keeps each landing's
  texts and stages, and each file's lines added and removed; an older log's entries are answered without them
  (`copy.diff` of such a landing is `E0551`).
- **Shared moments**: copies made from one moment of the game park with one moment between them until each moves;
  `copy.list` answers `shared`. Nothing a copy does changes.
- **Pages**: `copy.list` answers at most 100 copies unless `limit` says (`next` names where to go on), and
  `copy.events` at most 500 events (`limit`, `next`). A tool that read every copy in one answer asks again after `next`.
- **`copy.claim`**: a copy may claim scene things and files, advisory: everyone sees it, nothing is refused for it, a
  landing on a claimed thing says whose it was (`claimed`).
- **Cheap copies**: a copy's files are clones where the disk can (APFS), and its record keeps its base's texts once,
  shared by every copy, in `.ven/copies/.texts`: 20.8 KB a copy of Ballast against 766 KB. A record an older engine
  wrote (texts in it) is still read; one written now is not read by an older engine.
- **How a 3D pixel is lit**: `frame.at`'s `drawn` says each light's share of the pixel's light and why
  (`in shadow`, `faces away`, `out of its reach`, how far, and how far into a Sky's haze), worked out by
  the lit pass's twin on the CPU.
  No game behaves differently.
- **W0459**: `ven check` and `ven export web` say of a ground over 512 samples a side how much memory its mesh takes (about 80 MB at 1024). A warning only.
- **A ground is drawn in tiles**: 64 by 64 cells each, only those in view, each with every corner, every second or every fourth (the fewest that move it under half a pixel), 8 bytes a corner: a ground of 1024 samples a side holds about 12 MB on the device where it held 80 MB. `render.passes` counts a draw a tile. No world value, checksum or picture of a fixture moves.
- **A ground is drawn in tiles**: 64 by 64 cells each, only those in view, each with every corner, every second or every fourth (the fewest that move it under half a pixel), 8 bytes a corner: a ground of 1024 samples a side holds about 12 MB on the device where it held 80 MB. `render.passes` counts a draw a tile. No world value or checksum moves; a ground's picture may differ by one level in up to about one pixel in a thousand from its one mesh's (each corner's normal is kept in two 16-bit numbers, and its x, z and uv are worked out on the device), so the ground fixtures' kept shots were taken again: ground climb 114 and end 114, evening late_morning 106 and afternoon 189, fields 168, lamps day 141 and night 57 pixels of 230,400, each by one level. Every other fixture's shot is as it was.
- **W0459**: `ven check` and `ven export web` say of a ground over 512 samples a side how much memory its tiles take (about 12 MB at 1024). A warning only.
- **Night lamps**: `Light = { ..., night = true }` shines only as the Sky's sun goes down, of the picture alone (its `energy` stays as written). Off by default: no game behaves differently.
- **What a 3D pixel draws**: `frame.at` answers `drawn`, the thing whose triangle is drawn at the
  pixel (posed shapes too) with its part, triangle and material, whatever colliders are in front;
  `blame.pixel` names it in a 3D game, where it named nothing. No game behaves differently.
- **Pictures for an editor of posed things**: `frame.capture` draws a thing at a clip and time for one
  picture (`pose`), the bones of every posed thing (`overlay = "skeleton"`), the picture a seek to a
  step would show (`step`) and the one a `game.try` from a snapshot would show (`from`, `inputs`,
  `steps`), none moving the game; `assets.cooked` says a model's clips and bones and `game.info` the
  project's `poses`. Posing reads a column at a time (1,600 figures: 1.4 to 0.95 ms a picture). No
  game behaves differently and no checksum or shot moves.
- **Haze**: `Sky = { ..., haze = 20, haze_far = 80 }` fades the meshes into the sky's horizon colour from 20 to 80 units from the eye. Off by default: no game that says nothing draws differently.
- **`copy.list` for hundreds**: `{summary: true}` answers counts and groups with no rows; `{group, after, limit}` pages
  the rows and answers `next`. A list asked with none of them is as it was.
- **`copy.events`**: what a party did, in order: each copy made, working (with the things and fields it changed),
  asked to land, tested, landed, held, refused, queued, rebased, parked, given, dropped. Nothing changes for a game.
- **The landing queue**: `copy.queue` and `copy.flush` land many copies' changes in batches, each tested once, in the
  order asked; a batch that fails is halved down to the landing that fails. `copy.list` answers `queued`. `copy.land`
  is as it was.
- **`keeps_things`**: a Luau script may say at its top level which numbers it keeps in `state` are things,
  `keeps_things({ "bits.*.e" })`; a landing then holds them to the same things when an add moves them, as a C#
  `Thing` field already is. `ven check` plays the game's run and warns of a kept number that looks like a thing's and
  is not declared (`W0312`, with the line to add) and of a declared path that holds no thing (`W0313`). The templates
  declare theirs. The line keeps nothing: no checksum moves. A game with a global of its own named `keeps_things` must
  rename it.
- **A test of a change pairs things by name**: `ven test --says`, `change.test` and a landing compare the two games
  with each named thing matched by its name and the others by their order (or by slot when the change says
  `entities`); a change that only moved things to other slots (a thing added to a scene) no longer differs where it
  did not say, unless a script keeps a moved thing's number in `state`, which is compared as a number. A part may be a whole thing, `added_7`.
  `world.checksum` takes `paired`. No game plays differently and no recorded checksum moves.
- **A landing merges a scene by thing, part and field**: `copy.land` and `copy.rebase` merge a `.toml` file's
  things, parts and fields, so two copies that changed other fields of one thing (on one line, or lines that touch)
  both land where they were refused (`E0477`) before; the same field changed two ways is still refused, now naming
  the thing, part, field and both values (`data.clashes`). A part said may be one thing's, `ball.Transform.x`
  (`world.checksum`, `change.test`, `ven test --says`): nothing a game does changes, and no checksum moves.
- **The Sky's sun casts shadows**: `Sky = { ..., shadows = true, reach = 30 }` casts the sun's shadows as a sun `Light` with `shadows` does, moving with the time of day; a sun Light's shadows beside a Sky are not cast (its light was not used already). A ground casts and receives them as any mesh. No game that says nothing behaves differently.
- **Ground layers and questions**: a ground's `.ground.toml` may give up to four picture `layers`, by slope and height, and `ground.at` says their weights; scripts ask `ground.at(x, z)` (Luau) and `Ground.At(x, z)` (C#), the protocol's answer; an export ships a ground only as its cooked `.vgrd`, not its heights picture.
- **A person, a gait and a clip's events**: `fixtures/figure/art/figure.gltf` is a person of
  eleven joints with seven clips (idle, walk, run, sit, type, carry, wave) for a game to
  copy. `Gait = {}` beside a `Pose` plays idle, walk or run as fast as the thing goes over
  the ground, with no script. A project's `[poses]` names what a model's clip sends as it
  plays (`walk = { seconds = 1.0, events = [{ at = 0.25, name = "step" }] }`), read with
  `events("step")`. Posed things are cheap by the hundred: one pose a clip and step (every
  4 steps for a thing drawn under 64 pixels tall), worked out only for what the picture or
  the sun's shadow map sees. `Gait` is declared in every 3D game: one of a game's own of
  that name must be renamed. No recorded game moves.
- **A model plays its clips in a game**: a 3D thing with a `Mesh` and `Pose = { clip = "walk" }`
  plays the model's glTF clip (its nodes moved, its skin bent), with `speed` and a `fade`
  between clips, posed on the CPU the same bits in a browser and shadowed like any mesh.
  `Pose` is declared in every 3D game: a 3D game that declared a component of its own named
  `Pose` must rename it. The model importer (5) keeps a model's nodes, skins and clips in
  it (VMSH 3, a model with neither is written as before), so such a model is cooked again
  once. A clip's turns between keys are mixed and made one long (nlerp) where
  `assets.picture` turned them along the arc, which a picture between keys may show.
- **Multiplayer by rollback** (`docs/multiplayer.md`): a project file may have a `[net]`
  table (`delay`, `window`, `sync_every`), and the protocol has `net.host`, `net.join`,
  `net.run`, `net.condition`, `net.status`, `net.desync` and `net.leave`. A project file
  with a `[net]` table is refused by an older `ven`. No game plays or sums differently.
- **C# refuses the machine's clock and unseeded chance** as a script compiles (`VEN105`):
  `DateTime.Now` and its kin, `Environment.TickCount`, `Stopwatch`, `new Random()` with no
  seed, `Random.Shared`, `Guid.NewGuid()`. A script that read them did not replay; count
  steps or add up `dt`, and draw from `World.Random`.
- **A game in C# ships to the desktop**: `ven export desktop` of a game in C# compiles each
  script ahead of time (Native AOT) into `game/csharp/`, and the player runs it with no .NET;
  `--fetch` lets the one package that needs be fetched when the SDK has it not (`E0311`).
  Vendetta's second download, `-csharp`, has a `ven` with C# and desktop players that run it.
  A web export of a game in C# is refused, desktop only (`E0482`). No Luau game behaves
- **Shapes with no file**: `Mesh = { file = "box" }` (`sphere`, `plane`, `capsule`,
  `cylinder`) draws one of the engine's own one-metre shapes, sized by the thing's scale.
  Such a name was refused when the game loaded, so no game that loaded behaves differently.
- **A new game's first Accept takes its shots**: `ven test --write` takes each shot that
  has no picture kept yet and says so (`took shots/title.png (step 30), its first
  picture`), where it failed on them; a kept picture is never written over by it, and
  one that changed still fails for `ven check --shots --write-shots`. No game behaves
  differently.
- **What making a 3D game found**: a model's material with a glow colour and no glow
  picture (glTF's `emissiveFactor` alone) glows by that colour, as glTF says, where it
  was drawn with no glow at all. No checksum moves; such a model's picture does. A 3D
  game has `Follow`: `Follow = { of = "hero" }` on a camera keeps it behind the thing and
  looking at it, in front of walls, with no script (`back`, `up`, `aim`, `speed`, `walls`).
  No game that has none behaves differently.
- **Ground**: a 3D game has a `Ground = { file, color }` part, a height field read from a
  `.ground.toml` and a 16-bit grey PNG, cooked, drawn and asked with `ground.at`. A game
  with none is as it was. A 3D game that declared a component of its own named `Ground`
  must rename it.
- **Spot lights, a sun's shadows and a model's picture**: `Light = { kind = "spot", inner,
  outer }` lights a cone along its turn's -z (whole within `inner` degrees, out by `outer`;
  one of the eight lights a pass has, with the point lights). A sun with `shadows = true`
  casts shadows within `range` of the point `range` ahead of the Camera. `assets.picture`
  draws one model file alone, at a moment of one of its glTF clips, for an asset viewer;
  the model importer (4) keeps a skinned mesh's `JOINTS_0` and `WEIGHTS_0`, so such a model
  is cooked again once. `inner`, `outer` and `shadows` are left out of the checksum at their
  defaults: no recorded game moves and every game that asks for neither draws as before.
- **C# has the rest of Luau's API**: `Physics` (every question and push of Luau's
  `physics`, 2D and 3D), `Save`, `Data` (both as `Ven.Table`), C# libraries (a `.cs` file
  under `libraries`) and `OnRestore()`; `docs/csharp.md`'s table has no row left without C#.
  `fixtures/csharp/` holds Vigil, the car and the 3D questions in C#, each the Luau
  fixture's world at every step. A push takes a `Vec2` or `Vec3` (`Physics.Impulse(crate,
  new Vec2(40, 120))`). `ven dap` debugs a game in C# through the person's own netcoredbg.
  No Luau game behaves differently.
- **C# scripts have Luau's API** (in a `ven` built with `--features dotnet`, which no
  release is): `World`, `Input`, `Events`, `Sound`, `Music`, `Scene`, `Frame`, `Tuning`,
  `Quat`, `Ui` and `OnScene` (`docs/csharp.md`). What a C# call changes is done when the
  script's step returns, in the order asked. A C# script's errors say their column, blame
  names its lines. A game in C# is refused in a sentence where there is no C# and by `ven
  export` (`E0482`); `ven test` passes over it in a `ven` without C#. No Luau game behaves
  differently.
- **A sky and the time of day**: a 3D game has a `Sky = { time, turn }` part, from whose
  time in hours the engine works out the sun's way, colour and strength, the sky's light
  and the sky's colours, drawn by a new kind of pass, `draw = "sky"`; a 3D game with no
  `[render]` whose scene gives a thing a `Sky` draws `sky`, `meshes`, `layers`. A game
  with no Sky draws and plays as it did, every checksum the same. A 3D game that declared
  a component of its own named `Sky` must rename it.
- **Copies' loose ends**: `copy.make {for}` for a tag whose hand works in another copy
  is refused (`E0480`, naming that copy) and makes nothing, as `copy.give` refuses it;
  it moved the hand into the new copy and left the other without one. `copy.land`
  holds each saved test of the game to what the copy said, on its own recording, and
  writes the run it now comes to in the same change, as it does the game's own: a saved
  test that held before a landing holds after it, where it failed until `ven test
  --write` was run on it; one that moves where the copy did not say holds the landing.
  `ven test --unaccept` after the game's first Accept takes the copy away with the
  folders that Accept made (it refused: nothing was kept from before), so Accept and its
  undo leave the game's folder as it was to the byte. `debug.stack` says each frame's
  `column` (the stop's for the innermost, the line's first code for the others), and `ven
  dap` sends it in its stack frames, where it sent 1. No game behaves differently.
- **Truths the editor asked for**: `blame.value {step}` answers who wrote a value as it
  stood at any step of the recording, blame on or off, and leaves the game where it was;
  every run of writes says `old_step`. A script's error says its `column` in `data`, and
  for a nil it indexed or called `nil` (`{name, how, key, also, since}`, `since` for a
  field of `state`); `debug.state` says `column` and `nil` of a stop. `render.passes`
  says each pass's `cpu_ms`, a measurement. `project.rename`, `project.refs` and the
  other `project.*` commands work for a game served by a bare file name (`ven serve
  game.toml`), which `E0464` refused. A picture renamed through `project.rename` keeps
  its recorded runs as a script does (`runs`), where it moved them. No game behaves
  differently.
- **A renamed script keeps its recorded runs**: `project.rename` of a script writes what
  each recorded run that held comes to under the new name (the game's and its saved
  tests', only the digits of each sum) and carries the game as accepted, in the same
  change `project.undo` takes back; the answer lists them as `runs`. A script renamed by
  hand still fails `ven test`, which now says it was renamed, naming both files, where it
  said the old name's `state` was not there. No game behaves differently.
- **Copies are kept**: a copy idle ten minutes, made room for when a seventeenth would be
  live, or asked with `copy.park` is parked (its game let go, one moment kept) and woken
  by the next command that reaches it; at most 256 are kept (`E0479`). `copy.give` gives
  a copy to another hand, and the one it had is refused (`E0480`). Copies' bases and the
  landing log are kept on disk (`.ven/copies/NAME.json`, `.ven/landings.json`), so a game
  served again finds its copies, parked, and numbers its landings on; a folder there with
  no record is listed and never reused (`E0481`). `copy.list` adds `held` and `moment`
  and lists parked copies; `copy.drop` no longer waits for a busy copy and answers
  `busy`; `copy.make` answers `parked`. A file that is a join file (an `address` and a
  `token`) is never copied into a copy. `change.test {folder | copy}` and `copy.land` add
  the stage `put_back`, which fails a change whose game, put back at a step, plays on
  another way (a `local` that keeps part of the game). No game behaves differently.
- **A copy lands**: `copy.land` merges a copy's changes onto the game line by line, tests
  them on the recording and writes them as one change `project.undo` takes back, with the
  run and the shots it changed accepted in the project file and `shots/`; `copy.rebase`
  puts a copy on what has landed; `copy.landed` is the log. New codes `E0477` (lines
  changed on both sides) and `E0478`. `change.test`'s `on.landing` and `copy.make`'s
  `base.landing` are now numbers (0 before any landing), not null; `copy.list` adds
  `landing`, `behind`, `busy` and `tests`, and no longer waits for a busy copy. A copy no
  longer gets the session's join files. No game behaves differently.
- **Copies of the game, one per agent**: `copy.make`, `copy.list` and `copy.drop` make,
  list and drop a copy of the game in `.ven/copies/NAME/` beside the project file, played
  in the same engine on a thread of its own; a hand made for it (`copy.make {for}`) acts
  in it with every command, and the session's owner names one with `copy: NAME` on any
  command. `change.test {copy}` and `with: [{copy}]` test a copy's changes. New codes
  `E0473` to `E0476`. With `before` alone, `change.test` now lists the game's own changed
  lines in `hands`. No game behaves differently.
- **`change.test` tests a folder of changed files with no repository**: `change.test
  {says, folder}` plays the folder's files over the served game's beside the game's own,
  on its recording, and holds the run to what it said as `ven test --says` does; `with:
  [{folder}]` plays other changes under it on both sides (two that pass alone, together),
  and `before: {folder}` holds the files on disk to a whole game kept in another folder.
  Its answer adds `stages`, `steps`, `on`, `hands` and `ms`; with a folder `says` may be
  empty, and a folder it cannot test is refused (`E0472`). Without `folder` and `before`
  it is as it was. No game behaves differently.
- **`project.remove {file}` has two ways through, and is undone**: `maybe: true` removes a
  file although places that only may name it remain (a script's call whose name is made
  as it runs; the answer lists them as `maybe`), and `unlist: true` takes its name out of
  the project file's other keys and lists in the same change (`recording = "run.toml"`),
  refused in words for the start scene and where the game would not load. A file's remove
  is now a change `project.undo` takes back and `project.redo` makes again: the file is
  moved into `.ven/removed/N/` beside the game (answered as `kept`) and no longer
  deleted outright; delete that folder to let it go. `project.refs` gives each place
  `why`: `"made"` for one not followed, else null. No game changes.
- **A `Collider` is as large as its thing's scale makes it**: its shape is its written
  size times the thing's scale in the world (`Scale` in 2D; `sx`, `sy`, `sz` in 3D; its
  own times its parents'), at the load and whenever the scale changes, for bodies,
  sensors, movers, tilemaps and a car's body, and in `physics.read`, the overlay and a
  pick. It was the written size whatever the scale, so a crate drawn double collided at
  its old size. A circle, sphere or capsule scaled unevenly (a cylinder: unevenly along x
  and z), and any collider scaled by 0, is refused (`E0471`) at the load, at the next
  step and at a `world.set`; below 0 mirrors. A changed scale makes the body again
  (`contact_end`, then `contact`), its mass following its size. To keep the old size,
  divide `w`, `h`, `d` (or a polygon's `points`) by the scale, or put the `Collider` on a
  thing that is not scaled and what is drawn on a thing under it; do the second for a
  picture whose scale a script or a tween changes. A recorded game with a scaled collider
  moves its checksum; none of the engine's did.
- **An eye's picture is the size asked, and an eye can have no perspective**: with `eye`,
  `frame.capture`'s `width` and `height` are the picture's size, exactly (1 to 4096 each,
  the frame's where left out), where before they shrank the frame's own shape to fit; its
  `view_projection` has that shape, with fov held from bottom to top; and `frame.at`,
  `frame.in` and `frame.view` take the same `width` and `height` with an eye (refused
  without one). `eye.ortho`, in place of `fov`, is a picture with no perspective, that many
  world units from bottom to top. An eye's capture now says `view: null`, and an eye with
  `target` is refused in words. Without an eye every answer is as it was.
- **A 3D pick says the part of the model, and a pass says its draws**: a `frame.at` hit of
  kind `Mesh` has `part`, `{index, mesh, primitive, material, point, distance}` for the
  first triangle the ray meets, or null where it is in the model's box and meets none (and
  null for a `Collider`); `render.passes` gives each pass `draw_calls`, the draws it made in
  the last picture drawn, null before one. Both are new keys; no game changes.
- **A 3D game is looked at from an `eye`**: `frame.capture`, `frame.at`, `frame.in` and
  `frame.view` take `eye: {at: [x, y, z], turn: [x, y, z, w], fov?, near?, far?}` and draw,
  pick and measure the game from there in place of its `Camera`, for that answer only; the
  answer's `view_projection` is the eye's. What the layers draw (a HUD) is left out of such
  a picture and its hits. Nothing of the game changes and no checksum moves. `E0449` now
  says both refusals: a `view` in a 3D game, and an `eye` in a 2D one. `blame.pixel` takes
  no eye.
- **`graph.uses {kind: "clip", name}` says who plays a clip**: the `[clips]` key that
  declares it, each scene thing whose `Clip` starts with it, and each script line that sets
  a `Clip`'s `name` to it or spawns a thing with it, the name written out. A name that
  comes through a variable is not found. No game changes.
- **A `Collider` with no `Body` under a parent is held where its parents put it**: in 2D
  and in 3D the physics held such a collider at its own `Transform` read as a place in the
  world, away from where it is drawn. It now stands where `Parent` puts it, turned with its
  parents, and goes with them each step; its size is still not scaled. A game that relied
  on the old place puts the thing under a group (an entity with no `Transform`) or under
  nothing. A `Body` or `Mover` under a placed parent is refused as before (`E0455`). A
  recorded game with such a collider may move its checksum; none of the engine's did.
- **`frame.at` and `frame.in` answer for a 3D game's things**: `frame.at {x, y}` now also
  lists each thing the ray through the pixel meets, the nearest first, by its `Collider`
  (box, sphere, capsule, cylinder) or else the box around its `Mesh`'s model, with
  `projected: true`, the `point` met and its `distance`; `frame.in` each thing whose box,
  as the camera projects it, touches the box asked. A 3D game's answers were only what its
  layers draw, and those hits are as they were, in front. A 2D game's answers are the
  same bytes, and no checksum moves. `blame.pixel` is as it was.
- **`project.rename` renames a file of the game with every name of it, and `project.refs` lists more**:
  `project.rename {from, to}` moves one file and writes the new name over the old in the
  project file, the saved tests, the scenes, the files of values and the scripts, each where
  it stands and in the spelling it had, as one change `project.undo` takes back byte for byte
  and `project.redo` makes again (`E0463` to `E0470` say why not, with what to do). No game
  changes until it is asked. `project.refs` now also lists a plain string in a script or in
  a `data` file that is the file's path, and a name spelled another way (`./art/hero.png`), so
  `project.remove {file}` refuses a file such a string names; a `data(...)` whose argument is
  made as the script runs now counts only against a `.toml` file. A planning hand's refusal
  (`E0447`) says `from` and `to` among what was tried. No checksum moves.
- **A 3D game has a car: `Vehicle`**: on an entity with a `Collider` and a dynamic `Body`
  it makes the body a car on four wheels, with springs, an engine and gears. A script
  drives it by writing `Vehicle.forward`, `right`, `brake` and `handbrake`, and reads
  `speed`, `revs`, `gear` and `touching`; `physics.wheels(car)` and `physics.read`'s
  `vehicles` say where its wheels are. A `Vehicle` in a 2D game, on a body that is not
  dynamic, without a `Collider` or made of what no car is stops the load, with what to do
  (`E0459` to `E0462`). A 3D game with physics that declares a component of its own named
  `Vehicle` no longer loads: give it another name. A 3D game without one, and every 2D
  game, is as it was, and no checksum moves.
- **`ven test` says a game with no recorded run apart: it has not passed**: a project
  with no `replay` was `ok: nothing to replay` and counted in `all passed`. Its line now
  starts `no recorded run:`, and the last line counts it apart (`tested 2 games: 1 passes,
  1 has no recorded run`); `all passed` is said only when every game has a run and held to
  it. The exit status is as it was, 0 unless one failed. `--json` adds `state` to each run
  (`"passed"`, `"failed"`, `"no_replay"`) and the counts `passed` and `no_replay` beside
  `failed`; a run's `passed` is still false only for a failure, so read `state`. A script
  that looked for `all passed` or `: ok:` sees such a game no longer match. No game changes.
- **A hand has a token of its own, and the engine holds it to the editor's mode**: the
  editor's `session.token {tag, mode?}` answers `{tag, hand, mode, file}` and writes a join
  file for that hand alone beside the session's (`PATH.handN`), which `ven mcp --join-file`
  takes. Whoever joins by it is that hand under any name, and `session.mode {hand, mode:
  "plan"}` refuses its writes (`E0447`) on every connection that came by its token, open
  or made later, until another mode lets it. A hand's token of another session is `E0458`.
  Nothing changes for a client of the session's own token or the read-only one, except
  that a name a connection says never joins a hand that has a token. No game changes.
- **`audio.requests` says the music playing now, and a restore puts the requests back**:
  `music: {name, since, paused}` or null, however long ago the music started. A game put
  back with `game.restore` has the requests (and `made`) it had at the snapshot, without
  those of the future it came back from, and the music then playing starts again, at the
  volumes (`sound.volume`, `sound.effects`, `music.volume`) set by then. No game changes.
- **A 3D game's `frame.capture` and `frame.view` answer `view_projection`**: the 16 numbers
  (column-major, world to clip) the picture's meshes were drawn with, so an editor puts a
  point of the world on the picture: after the divide, x and y from -1 to 1 span the whole
  picture, y up, depth reversed. `ven run --shot` and a held web player print it too. A 2D
  game answers no such key. No checksum or picture changes.
- **`project.remove {file}` removes any file of the game**: it leaves the project file's lists
  and is deleted, refused while anything else names it. `{kind, name}` still takes back a
  `project.add`. No game changes.
- **A step drawn again tells one picture**: `profile.steps` and `profile.frame` with `step`
  give a step's `draw_calls`, `quads`, `instance_bytes` and the renderer's other counters,
  and the time of its picture's spans (`render.build`, `gpu.submit` and the rest), as the
  last picture drawn of it took them, where they added every picture (a paused game
  captured three times said 10, 20, then 30 draw calls, and three pictures' time; now 10
  and one picture's time each time). `totals` adds one picture a step. The slowest steps
  and each script's share were never touched by it (the step's own time, the scripts'
  time). No game changes.
- **A load that cooked again says why**: `game.info` has `cooked`, `{fresh, cached, ms,
  why}`, with `why` one of `importers`, `files`, `first`, `off`; `ven` prints one line on
  stderr when a load, or the first frame, cooked something now and took over half a second. The cook's cache
  keeps an `importers` file beside its blobs; a tool that lists the cache folder finds it.

- **`project.refs {file}` lists every place that names a file of the game**: what an editor
  asks before it renames or removes one; a script's call whose file is made as it runs is
  listed as one that cannot be followed. No game changes.
- **A game writes its own full-frame effects in WGSL**: `[render] effects = { lines = {
  file = "lines.wgsl" } }`, run by a pass as `bright` or `panini` are, with the pass's
  `threshold` and `strength` (set each frame through `Pass`; an effect has no clock), at
  most 8, reading 1 or 2 targets. One that does not compile is refused at its own file and
  line when the game loads (`E0456`), with no device, so a check and an export for the
  browser refuse it too. The engine's five effects are now plain WGSL files written the same
  way, so a game can start from any of them, and each draws the same pixels as before. No
  checksum or picture changes; fixtures/scan is new.
- **The engine's sentences say "repository", not "git"**: `ven test`'s line and `reason`
  name "the game as committed (the repository's last commit …)" and "the folder is not a
  repository"; flags and docs that name the tool keep it. No game changes.
- **A thing under a parent takes its Opacity, and a new `Tint` part, from the things
  above it**: a whole rig fades or flashes with one write on its root. **What it does to a
  game:** one with `Opacity` on a thing that others are under now draws those others faded
  too (a parent at 0.5 over a child at 0.5 is drawn at 0.25); no checksum changes. The
  interface's `Inherit` is as it was. `Tint = { color }` is new. Known visible change:
  A 2D port's nine recordings keep their checksums, and of 3,750 frames compared 15 differ,
  in two cases (an entering robot's glow and hit-flash now fade in with it; Bolt's white
  flash now blinks with him), both what the original's own code does.
- **A saved test says which game it tests**: a top-level `test_of = "game.toml"`, which
  `ven test --write` writes, `ven test --json` and `ven projects` report and `ven check`
  holds to a project file beside it (`E0445`). Left out: game.toml. No game changes.
- **A run that draws nothing decodes no model picture**: a model's pictures are read and
  decoded when something is first drawn, not at load, so `ven test`, `ven bench` and a
  headless game load faster and smaller. A picture's header is still checked at load (a
  missing file, another format or impossible sizes are errors there and in `ven check`, as
  before); a picture whose body is damaged is now an error at the first frame, naming it.

- **A person's edits are told one by one**: in blame, each write a client makes is a run of
  its own (an edit and its undo are two), and a write made right after `blame.on` mid-game
  has the step the game stands at, not 0. No game changes.
- **An Accept can be undone**: `ven test --write` keeps the copy it replaces
  (`.ven/accepted/NAME.before`, one level), and `ven test --unaccept RUN.toml` puts it back
  once the run's project file is as it was. No game changes.
- **`ven check` warns of a `Pass` that gives its numbers to a pass that reads neither**
  (`W0457`): one on `copy`, `blur`, or a pass that draws changes nothing.
- **A model's pictures go to the device with every level, and their pixels are let go**:
  a picture a model is drawn with is uploaded with its smaller levels (so it does not
  shimmer drawn small), one at a time, and its decoded pixels are dropped once it is on the
  device; on a new device the model is read again from its file. A new picture no longer
  puts every other one on the device again. No checksum or picture changes.
- **`ven run --size` says when it replays a recording in another frame**: a recording holds
  the pointer as a share of the frame and is made in the project's frame, so a game whose
  scripts read `frame.size()` (to fit its camera) plays it as another game at another
  size. W0456 says so, with both sizes; leave `--size` out to replay it as it was made.
  A window of another size changes nothing: it shows the project's frame with bars.
- **`ven projects [DIR] [--json]` lists a folder's project files**: each with its space and
  how many scenes it lists, in the order `ven test` walks them. No game changes.
- **E0447 writes a text it names in quotes**: `world.set with entity "platform", path
  "a, b.luau" is refused`, each value as JSON writes it, so the sentence can be taken apart
  whatever a name holds. No game changes.
- **An exported game takes its own picture**: `ven_player --picture-at N --out FILE.png`
  plays the game's recording N steps, draws that step off-screen (no window ever opens),
  writes it as a PNG and prints how long the program took to its first frame ("started in
  0.21 s"). It is pixel-equal to what `ven run --shot` draws at that step on the same
  machine (the same pixels, not the same file).
  A player is 49,840 bytes larger for it.
- **A wide 3D view can be bent by the Panini projection, and a pass's numbers set each
  frame**: the effect `panini` bends what a pass reads by the Panini projection of distance
  `strength` (0 none, 1 cylindrical), the middle kept and the edges of a wide view pulled
  in, filling the frame. `Pass = { of, threshold, strength }` on one thing gives a pass
  its numbers this frame, so a script can turn a bloom up or the bend with speed; `E0449`
  (new): it names a pass the graph has not, or two give one. **What it does to a game:**
  `Pass` is declared in every game; no checksum or picture changes.
- **`game.info`, `game.check` and `ven check --json` answer `csharp`**: one field more for
  every client, null for a game with no C# script (and for every game of an engine built
  without C#, which is every released one). For a game with one it is `{solution, dotnet,
  compiler}`: the file a C# language server is started on, which the engine now writes
  itself whenever the game is loaded or checked, and the .NET and the compiler the engine
  uses. No game changes.
- **Who let a thing go is kept**: `blame.gone {name}` says which step the last thing of a
  name was despawned in and by what (a script's line, a client), or the scene change it went
  with and the line that loaded the next scene. No game changes.
- **`ven test --json`, `ven check --json` and `ven check --costs --json` say how long they
  took**: each answer carries `took_ms`, the engine's own time for the run in whole
  milliseconds. It is the one field that differs from run to run: a program that compares
  two answers leaves it out.
- **3D models are lit as their materials say**: in linear light, each part by its metal
  and roughness (a shine from the sun and the lamps), its normal picture, its occlusion,
  its glow, and a masked material's cutoff. A material's `fragment` function is handed and
  returns its colour in linear light. **What it does to a game:** every lit 3D picture
  changes (brighter falloff, shine on smooth and metal surfaces); no checksum changes.
  A glTF material that does not say its metal is metal, as glTF says.
- **A model's pictures download small on the web**: for the web and phone profiles (and
  `ven export web`) a picture inside a model is cooked packed, its level 0 as a PNG file
  (VTEX format 2), and its levels are made again when it is read, by the same function,
  byte for byte. The Spin Top hull cooks to 15.4 MB for the web where it was 69.8 MB;
  loading it takes about 0.2 s more natively for the picture it draws. The desktop
  profile is as before. Nothing a game draws changed.
- **A failed step says so**: `game.info` gives `failed_step` (the step a script's error
  stopped part way, null when the last step finished) and `whole`. No game changes.
- **`frame.capture {times: true}` says what the picture took**: `took: {draw, read,
  encode, text}` in milliseconds, the engine's share of a picture's way to a client.
  Without it the answer is as before. No game changes.
- **`ven` builds headless**: `cargo build -p ven_cli --no-default-features` leaves out the
  machine's sound device and gamepads, and with them the only system libraries `ven`
  needed on Linux (ALSA's and udev's headers). It still tests, runs, exports and serves, and
  `ven run --wav` and `ven test`'s loudness check still hear the game: they use the
  software mixer, which ven_remote's new `tape` feature gives without a device. A default
  build is as it was.
- **Every not-a-number is one value to the world**: the checksum, the test of whether a
  column is all one value, and every compare of kept data and of field values read any
  not-a-number as the quiet one with no sign (`ven_core::bits`). Machines disagree on which
  one `0/0` makes (positive on Arm, negative on x86, either in WebAssembly), `-(0/0)` flips
  it anywhere, and a save writes every one as `nan`: a world that held one could come to
  another checksum on another machine, or after a save and a load. A recorded game whose
  world held a not-a-number with a sign comes to a new checksum: `ven test --write`.
- **A planning hand's refusal says what was tried**: `E0447` names the command's own
  parameters (`game.seek with step 240 is refused: ...`), and its `data` carries them as
  `{command, tried}`. No game changes.
- **A model's pictures are held once**: a cooked model read from its blob keeps each
  picture inside it in place, not copied out, and decodes one only when it is drawn
  (`Model::picture`). Loading the Spin Top hull (three 4096² pictures) from a warm cache
  holds 483 MB where it held 751 MB. Nothing a game draws changed.
- **A picture the web draws smaller is said**: `ven check` and `ven export web` warn
  (`W0455`) of each picture inside a model longer than 2048 on a side, with its size and
  the size the web cooks it to. The game's checksums are the same in a browser; its frames
  are not, and `ven test` compares shots natively only. Nothing a game draws changed.
- **`profile.frame` tells the last frame that drew a picture, and a step as it was
  played**: a request that only reads (`game.info`) no longer becomes the frame told; the
  answer names the `step` drawn. `profile.frame {step}` gives that step's spans and
  counters as `profile.steps` does, `recorded: true` when they are as it was played; the
  16 slowest steps of a run keep theirs past the minute, so `profile.steps`' `worst` has
  them too. No game changes.
- **What `--write` wrote is named, with the hash of its bytes**: each `ven test --json` run
  gives `wrote: [{path, sha256}]`, and `ven check --json --shots [--write-shots]` gives
  `shots` and `wrote`; `--json` now goes with `--shots`. No game changes.
- **A model's pictures have their levels, and 2048 a side on the web**: `ven cook` makes
  each picture inside a `.glb` a texture with every level (VTEX 2), and for `--profile
  web` (and `ven export --web`) halves one longer than 2048 on a side first. A 2D
  picture is cooked as before, one level, the same pixels for every profile. A model's
  triangle that has one vertex twice once its corners are welded has no area and is left
  out, and counted: `ven cook` says how many for each part (VMSH 2 keeps the count). A
  model with a part that loses every triangle so is refused (`E0527`). Cached pictures
  and models cook again once. Nothing a game draws changed.
- **`frame.capture {fast: true}` writes the picture quickly rather than small**: the same
  pixels in a PNG a tenth to a fifth larger (twice as large at first: it now uses the
  Paeth filter), for a client that shows frames live, with or
  without `view` or `target`. Without it, every capture is the same bytes as before; saved
  pictures and `ven check --shots` never use it. No game changes.
- **The editor can see more of the world than the camera**: `frame.capture {view: {left,
  bottom, right, top}}` draws that rectangle of a 2D world, the interface on the camera's
  rectangle at its scale; `frame.at`, `frame.in` and `blame.pixel` take the same `view`.
  A 3D game's view is `E0449` for now. Without `view`, nothing changes. No game changes.
- **`ven test --json` gains `dotnet`** in each run: `{accepted, here}`, the major version
  of .NET a game with C# was accepted on and the one it runs on here when they are two;
  null otherwise, and always for a game with no C#. No game changes.
- **Scripts run faster: the step budget's counter is the engine's own**: Luau counts every
  loop turn and call for the step budget through a callback of the engine's instead of
  the binding's general one. Measured on an Apple M-series Mac, built like release, ns a
  turn: a trivial loop turn 12.3 to 10.0, an empty loop 6.5 to 4.3, a call to a small
  function 28.1 to 21.3, arithmetic 11.6 to 9.5 (327 to 274 machine instructions a loop
  turn). The count, where a script is stopped and that `pcall` cannot hide it are as they
  were: no checksum and no `script_work` moves. And a correction: a loop turn never cost
  83 ns; that figure divided each step's walk of `state` by the loop's turns (see `state`
  in the reference: keep a big table that never changes in a `local`).
- **Another run of the game is read beside the one played**: `world.series` and
  `events.since` take `run` (a project file of the game with a `replay`, as `ven test`
  lists them), with or without `against: "accepted"`, and echo it. No game changes.
- **A failing test that names no step says where, why, and whether to accept**: `ven test
  --json` gives each run `stretch` (the checkpoints its run first differs between),
  `reason` (one plain sentence) and `accept_sound`. No game changes.
- **A model's surfaces show its pictures**: each part of a 3D model is drawn with its
  material's base colour picture, inside the model or beside it, as the file paints it
  (sampled smoothly and repeated past its edges). Nothing that names no picture changes:
  its parts draw white under their colours, as before.
- **`script.state` says which kept numbers are a thing**: its answer gains `kinds`, a
  script's name with `{key: "thing"}` for each key of its state whose number is a thing of
  the game (a C# script's `Thing` field; -1 is no thing). `states` is as it was, and a game
  of Luau scripts answers `kinds: {}`: a client that held the whole answer to its exact
  bytes meets one more field. No game changes.
- **`ven dev` says which process it is**: into a pipe it prints a second line, `process
  PID`, after the line that says where it listens, and `debug.state` answers the same
  number as `process`: what a debugger of the machine attaches to. The first line is
  unchanged, token last; a program that reads every line `ven dev` prints meets one more.
  No game changes.
- **Atlases: frames by name**: a `.atlas.toml` file puts many pictures on one, packed
  from the PNG files its `pictures` patterns match (`*` in one folder's file names) or
  cut from one `sheet` by a `grid`, and `Sprite.frame` (new) names the frame a sprite
  shows: `Sprite = { image = "art/hero.atlas.toml", frame = "run_0" }`. Sprites of one
  atlas share one picture, so a layer of them is one draw call. A frame draws exactly its
  picture's pixels (`filter = "nearest"`; one step in a few pixels with `"linear"`). An
  unknown frame stops the game with `E0531` and the nearest names; frames that do not
  fit 4096 by 4096 are `E0530`; a pattern that matches nothing is `E0532`; `ven check`
  prints what each pattern matched. `ven export` ships each atlas cooked
  (`NAME.atlas.toml.vatl`) and not the pictures packed in it. With a `frame`, `src_*`
  cut a part of the frame, stopped at its edge; a sprite with a `frame` and a `Repeat` is
  refused (`E0533`). `Sprite.frame` is marked `Schema::added`, so **no recorded game's
  checksum moved**. `assets.cooked {path}` (new, the protocol and MCP) says what the cook
  makes of a file: a picture's size, an atlas's frames, a model's parts.
- **Two fingers on a touch screen: `[input] fingers`**: up to 4 finger slots, each a
  `region` of the frame (in the pointer's -1 to 1 units) and three actions, its place (`x`,
  `y`) and its `press`. A finger takes the first free slot whose region it comes down in and
  keeps it until it lifts; a finger over the bars is at the frame's edge. Slots are
  actions, so recordings, tests and `input.set` play them. A new key: no checksum moves,
  and the first finger is still the pointer with `"MouseLeft"`. An exported page's loader
  lets touches and clicks through to the game as it fades (it took them for 300 ms).
- **Each thing a material draws has four numbers of its own**: `Mesh = { ..., p0, p1,
  p2, p3 }`, which its material's functions read as `thing` (a heat, a flash, a hole's
  size), set by a script per thing. **What it does to a game:** a 3D game with a Mesh
  changes its run checksum (four more numbers a Mesh); no picture changes.
- **A save is on the disk when the player is quit**: Cmd-Q on macOS ends the process
  without unwinding, so a save still being written could be lost; the player and `ven dev`
  now finish it first. No game changes.
- **What `ven test --write` accepts keeps the recording it was played on**: a game
  whose recording is a file of its own (`recording = "run.toml"`, a saved test's
  `tests/NAME.run`), and a model's buffers and pictures, are kept in
  `.ven/accepted/NAME` beside the rest, so a later failure names the first step that
  differs with no git. A copy an older `ven` kept without its recording says so and how to
  keep it again (`ven test --write` once), instead of `E0401` from inside it.
- **A project lists the models only its scripts name**: `models = ["kit/drum.glb"]`,
  beside `images`, loads each as the scenes' meshes are. A Mesh naming a model that was not
  loaded is `E0438` (new) and `ven check` says `E0439` (new) of a script whose text names
  one, in a tool and in an exported player alike. A changed
  picture in a game with models is redrawn again rather than restarting the game.
- **A 3D game's materials bend and paint what they draw**: `[render.materials]` names
  each material's WGSL functions (`vertex`, which moves a point already in the world;
  `fragment`, a surface's colour before it is lit), and `Mesh.material` draws a mesh with
  one. Its eight numbers are `Material = { of, p0..p7 }` on one thing, written by a
  script: a shader has no clock. `E0437` (new): a thing names a material not declared,
  or two give one its numbers. **What it does to a game:** a 3D game's run checksum
  changes, as `Mesh` holds `material` and `Material` is declared; no picture changes.
- **A hand carries its mode, and a planning hand changes nothing**: `session.hello {mode}`
  (`ven mcp --join --mode plan|ask|trial|free`) and the editor's `session.mode {hand, mode}`;
  in `plan` every command that is not read-only is refused (`E0447`), and only the editor
  lifts it (`E0448`). No game changes.
- **A port has a read-only token**: `ven serve --join-file PATH --read-join-file PLANS`
  writes PLANS with it (`read_only: true`). An agent that joins by it changes nothing
  (`E0447`) under any name or mode until the editor's `session.mode` lets its hand, so an
  agent that opens its own connection is held too. The first token and its answer are as
  they were. No game changes.
  lifts it (`E0448`). It holds an agent that acts through `ven mcp --join`; one that opens
  its own connection to the port under a new name is not yet held. No game changes.
- **An exported web page opened with `?mute` plays no sound at all**: it opens no audio,
  keeps no samples, and nothing a script asks for turns it on; the game plays the same
  to the same checksum. Open the page again without it to hear it. Nothing else changed.
- **A restore can bring the changes made since into the moment it puts back**:
  `game.restore` answers `changes` (each command that made `edits_after`: step, what, hand,
  who, name), and `game.restore {id, again: true}` makes them again there, all or none
  (a refusal keeps its own code and leaves the game as it was). No game changes.
- **An exported game draws its models**: `ven export` (desktop and web) ships each model a
  scene's `Mesh` names as the model cooked from it, `NAME.vmsh` beside where the model was
  (`art/crate.gltf.vmsh`), and not the `.glb` or `.gltf`, which a player cannot read; the
  player, and any program given a game with no model file, draws that. A game with no
  Mesh exports as before.
- **`change.test {says, against?}`** is `ven test --says` over the protocol and as an MCP
  tool: the same answer (`passes`, `said`, `differs`, `shots`) with the line and the
  warnings, for an editor's landing line and an agent's report without a shell. A
  program that cannot run it (a browser's) says so (`E0452`). Nothing else changed.
- **The accepted run beside the one now: where a difference ends, and its events**:
  `ven test --json`'s `differs` gains `until`, the last step of the recording at which
  the run still differs from the game it is told against (null when it differs to the
  end), and `events.since {against: "accepted", to?}` reads the accepted game's events,
  played aside from its kept files. Nothing else changed.
- **`events.since` lists each event once**: an event sent early in a step was in the
  log again for every stage after the one that sent it (four times for a script's
  `send`). A client that counted events counts fewer. Nothing in a world changed.
- **A 3D game's `Mesh` draws the model it names**: `Mesh = { file }` names a `.glb` or
  `.gltf`, cooked when the game loads and kept in the cache (`E0436`, new: one the cook
  cannot read). An exported game draws no model yet. No game that has no Mesh changes.
- **`ven cook` cooks glTF models, and `ven cook FILE` cooks one asset alone**: a `.glb`,
  or a `.gltf` with its buffers inside it or beside it (each one's hash is in the key),
  becomes a model (`VMSH` 1, `crates/ven_assets/src/mesh.rs`, agreed with the 3D
  renderer): every mesh the default scene draws, placed by its nodes' transforms (a mirror
  keeps faces counter-clockwise), welded, with flat normals and Lengyel tangents made where
  the file has none, `COLOR_0` and an application's own `_` attributes kept as streams,
  the bounding box and sphere, the materials, and the pictures they name (one beside the
  model by its path; a PNG inside it cooked as a texture). One level, the whole mesh.
  `ven cook FILE.png|FILE.glb|FILE.gltf` says what it became; a file its importer cannot
  read is `E0526` (new). `ven_remote::cooked_model` gives a loader the model for a path.
  No game draws a model yet; nothing else changed.
- **`graph.uses` and `script.complete` answer from the game's text**: every place a
  part, field, thing, event, input action or tuning key is named (scripts, libraries,
  scenes, the project file), and the names that fit where a script is being written.
  Both read the text, say so (`read: "text"`), and count columns in UTF-16 code units (`columns: "utf16"`).
  Nothing else changed.
- **A 3D game draws its meshes, lit, as its Camera sees them**: in a project with
  `space = "3d"`, `Camera` has `fov`, `near` and `far` beside `zoom`, and
  `Mesh` and `Light` exist; the frame graph's implicit passes are the meshes, tested
  against a 32-bit reversed depth target, then every layer over them. A `[render]` pass
  may draw meshes (`draw = "meshes"`, `depth = "..."`, a target of format "depth").
  Meshes are handed to the renderer by name (see the entry above for models). **What it does to a game:** a 3D game's run checksum changes, as its
  Camera holds three more numbers (its pictures do not: `zoom` stays, and the layers
  are seen through it as before); `ven test --write` writes the new one. No 2D game
  changes.
- **An agent joins with arguments that never change**: `ven serve GAME.toml --join-file
  PATH` writes where it listens and its token to PATH (mode 0600) and removes it on exit,
  and `ven mcp --join-file PATH` reads it, so the agent's command line is the same at
  every start of the game. A file left by a session that is gone is refused (`E0521`).
- **`ven test --json`** prints one line for the whole test: each run's `passed`,
  `steps`, `against`, the first difference (`step`, `thing`, `part`, `field`, `now`,
  `was`, `more`, `written`) and the line it prints. Nothing else changed.
- **`Repeat` makes a sprite's picture repeat past its edge**: with it, a part (`src_x`,
  `src_w`, and down) that runs past the picture shows the picture again instead of
  stretching its last pixels: scroll a belt by moving `src_x`. A new component: no
  checksum moves. The whole picture repeats, not a frame of it.
- **`Shape` draws rings, discs and lines**: `Shape = { kind = "ring" | "disc" | "line", w,
  h, width, from, to, dash, color, layer }`, in the rectangle `w` by `h` (an ellipse when
  they differ), cut from `from` to `to` degrees into an arc or a wedge, dashed, its edges
  smooth; `Rotation`, `Scale`, `Opacity` and `Blend` apply as to a `Rect`, and it sorts
  with everything else by layer. A new component: no checksum moves. `frame.at` names
  it `"Shape"` where it draws, and not in a ring's hole.
- **A scaled `Tilemap` draws all of itself**: a map with `Scale` was cut to the part of
  the view its unscaled grid covered (an 8 by 8 map at 0.5 showed one row), and
  `frame.at` named the tile of the unscaled grid. Both now go by the scaled grid. No
  checksum moves; a picture of a scaled map shows the tiles that were missing.
- **The frame says how it was drawn**: `render.passes` lists the frame graph as it runs
  (passes kept and dropped, targets and the textures they share, pipelines);
  `frame.capture { target }` returns a target between passes; `frame.at`, `frame.in`
  and `blame.pixel` name each hit's `pass` and `material`, `blame.pixel` adds the
  `passes` the pixel came through, and `frame.view` the passes' names. Nothing else
  changed.
- **A project may declare its frame graph in `[render]`**: targets between passes, passes
  that draw a range of layers, and the built-in effects `copy`, `bright`, `blur` and
  `add` (a glow, say: `fixtures/ballast/glow.toml`). A project without the table is drawn
  as before, by one pass of every layer into the frame: no checksum and no picture moved.
  A graph that cannot run is refused when the project is read, with the line of its pass.
- **A game's pictures are read through the cook's cache**: `ven run`, `ven dev`, `ven test`,
  `ven serve` and the rest keep each picture's texture the first time it loads and read it
  from the cache after, in `VEN_CACHE` or the system's folder for caches. The pixels,
  frames and checksums are the same; `VEN_CACHE=off` decodes at every load as before. An
  exported game is not changed. Under `cargo` (tests, `cargo run`, `scripts/verify`) the
  cache is `target/ven-cache` (`.cargo/config.toml`), never the system's folder.
- **`ven cook GAME.toml` cooks a game's pictures into a cache**: each PNG the game loads
  becomes a texture kept under the SHA-256 of the file, the importer and its version and
  the profile (`--profile desktop|web`), in `--cache DIR`, `VEN_CACHE` or the system's
  folder for caches (`E0525`, new, when there is none). A second cook of unchanged files
  cooks nothing; `--check` cooks again in an empty cache and requires the same bytes.
  The game itself still reads its files as written. Nothing else changed.
- **`session.writes {hand?, since?}` lists every change of the hands**: oldest first,
  each `{n, hand, what, name, line, step, at_ms}` as `session.hands` says a last
  change, with `next` to ask from next time; the latest 4,096 are kept, and `missed`
  says about how many an ask from before them lost. Nothing else changed.
- **Blame says the text of the line that wrote**: a script writer in `blame.value`,
  `blame.entity` and `blame.pixel`, and each of its callers, has `text`: the line as the
  code read when it ran (a reload since does not change it), trimmed, at most 200 bytes;
  null for code older than the newest 32 versions of its file.
  The function's name is read from that code too. Nothing else changed.
- **`game.seek` says where it played from and what that cost, and where the keyframes
  are**: it answers `from`, `started` ("here", "keyframe" or "load"), `replayed` and
  `ms`, and `keyframes.steps` lists the keyframes' steps. `world.series` buckets give
  `min_step`, `max_step` and `last_step` beside their values. Nothing else changed.
- **Every command answers `--help`**: `ven COMMAND --help`, `ven COMMAND -h` and `ven
  help COMMAND` print what the command takes and exit 0 (they were refused with E0501 by
  most commands), and exit 2 for one that is not built, so a tool can ask an engine
  whether it has a command. Nothing else changed.
- **The checksum covers a scene asked for and not started yet** (a `scene.load` in
  `on_scene` waits for the end of the next step): two games of equal checksums go on
  the same way. A game with nothing pending has the checksum it had; no fixture's or
  stress game's recorded checksum moved.
- **A game put back before a scene that `on_scene` asked for goes to it.** A
  `scene.load` asked for in `on_scene` waits for the end of the next step, and a
  snapshot taken before that step now holds that it was asked for: `game.restore`,
  `game.try` and `ven test --restore` went on in the old scene (and blamed a `local`).
  No checksum changed.
- **A failed `ven test` names the files that changed since the game it is told against**:
  the one sentence now reads "... That is the first step that differs from the game as
  accepted (by `ven test --write`); changed since then: go.luau, speed.toml. If the change
  is meant, ...": from the accepted game's manifest (a file gone is named "(gone)"), or
  from git when told against the game as committed. Five names at most, then how many
  more. `.ven/` is not a file of the game. Nothing else changed.
- **`project.remove` and `ven remove scene|script NAME` take back a `project.add`**: the
  name leaves `scenes` or `scripts` (its line, when the list was only it), every other
  comment and line as written, and the file is deleted, only while it is still exactly
  the engine's stub and no scene, script or library names it; otherwise `E0446`
  ("nothing was removed: ..."), with nothing changed. An add and its remove leave the
  folder byte for byte as it was: an editor's undo of "add". Nothing else changed.
- **`world.series {against: "accepted"}` reads the accepted game**: the values of the
  game as `ven test --write` last kept it, played from those files on the recorded
  input, for a timeline's accepted lane beside the one now; the answer says `against`.
  Nothing else changed.
- **`ven test --write` keeps the game as accepted, and a failing test is told against
  it**: `.ven/accepted/NAME/` beside the project file holds every file the game loaded
  (its text files whole, pictures and sounds by hash). A failure then says the first
  step, the value and the line that differ from what was accepted, with or without git,
  before it falls back to git HEAD and then to the checkpoints; `--against DIR` reads
  what someone kept elsewhere. The line of a `--write` ends ", kept as accepted in ...".
  A folder `.ven/` beside a game is new: it is yours to commit or not, and committed, a
  teammate without the history gets the same answer.
- **A step says how much work its scripts did, as a count**: `profile.steps` and
  `profile.frame` count `script_work`, the calls and loop turns the Luau machine made, and
  `script_work NAME` for each script: the same on every machine and every run, unlike a
  time. Not in any checksum; a game that keeps no profile counts nothing. Nothing else
  changed.
- **`world.apply {writes: [...]}` makes several writes as one**: `spawn`, `insert`, `set`,
  `remove` and `despawn`, each with its own command's parameters, in order and all or
  none. A refused write puts the world back to before the first, checksum and all; its
  error keeps the write's code and names it (`writes[2]`). `"$N"` names the entity of an
  earlier write, so a thing spawned can be given a part in the same call. One answer,
  one entry in `session.hands`. Nothing else changed.
- **Data files: `data = ["levels/one.toml"]` and `data(name)`**: a TOML file the project
  lists is read when the game loads and handed to a script as a new plain table each
  call (tables, lists from 1, text, numbers, true and false), by its path or from the
  calling file's folder with `./` and `../`. A date or an integer past 2^53 is `E0408`
  with its line. A changed data file starts the game again, as a library does. A game
  that lists none is as before; no checksum changed.
- **`library("./name.luau")` and `library("../name.luau")` are from the folder of the
  file that calls `library`**: a set of libraries that take each other in works from a
  project in any folder that lists them (`libraries = ["../shared/kit.luau", ...]`). A
  name without `./` or `../` is found as before, by the path the project file writes.
- **Physics can step on more than one thread**: `VEN_PHYSICS_WORKERS=N` (1 to 16) makes
  every game `ven` plays step Box2D on N threads. The results are the same bits on any
  number, so no checksum moves; left out it is one thread, as before, and an exported
  player and a web page always use one. A number outside 1 to 16 is refused (`E0524`).
- **A script may define `on_restore()`**, called once before it next runs after the game
  was put back to another moment (`game.restore`, `game.try`, a seek, a rollback) or a
  failed reload put `state` back: the place to empty what a `local` caches. `ven check`
  no longer warns (W0309) of a `local` that `on_restore` empties. A script without it
  runs as before.
- **`project.add` and `ven add scene|script NAME` add a scene or a script to a game**:
  the file is written from the engine's stub and named in the project file's `scenes` or
  `scripts`, the project file edited in place with its comments kept. `E0446` (new) when
  the name is taken, is not a plain path, or is outside the project. It is the one
  command that writes a project's files, in the trusted class. Nothing a game does
  changed.
- **A number kept in `state` that is not finite reads as `"Infinity"`, `"-Infinity"` or
  `"NaN"`** in `script.state`, `save.list` and `ven run --state`, where all three were
  `null`. Nothing a game does changed.
- **`ven run --set` loads the game once**, with the values in place, where it loaded it,
  set the values and loaded it again: the top of each script runs once (one `print`
  where there were two), and what a script saves as it loads is saved once. The run
  itself, and its checksum, are as before.
- **`bit32.mul(a, b)` and `math.roundeven(x)`**, for code ported from C, C# or
  JavaScript: the product of two 32-bit words wrapped as C wraps it (where `a * b`
  passes 2^53 and drops low bits), and rounding with halves to the even whole number
  (`math.round` takes them away from zero). Nothing a game does changed.
- **`session.hands` says what each hand last ran, and where its code changed**:
  `last_run {to_step, checksum, matches_replay, n}` for a run to the end of the
  recording (`matches_replay` true or false only where nothing but the recording moved
  the game, else null), `line` on a script.reload's `last_change`, and `tag`, the
  editor's own name for a hand's task (`session.hello {tag}`, `ven mcp --join --tag`
  or `VEN_HAND_TAG`). A joined `ven mcp` that sees its session end exits with status
  2, as every error of `ven` does. Nothing else changed.
- **`ven test --says PART[@STEP]... [--against REV] [--json]`** holds a change to what
  it said: the game on disk may differ from the game at REV (HEAD) only in the parts
  said, as `world.checksum` names them, each from its step on, and a changed shot only
  where a said part differs. Without a repository, a change or a `replay` it says so
  (`E0523`). Nothing else changed.
- **An agent can act on the game the editor shows**: `ven mcp --join 127.0.0.1:PORT
  --token-file PATH [--who NAME]` serves the same MCP tools for a session that runs
  already (`ven serve --port 0 --stdio`, `ven dev`) in place of a game of its own. It
  says `E0521` when it cannot join and `E0522`, and exits, when the session ends.
- **A connection says who it is, and blame names it**: `session.hello {who, kind,
  model?}` makes the connection a hand (an MCP client's `initialize` does it by
  itself), and `session.hands` lists them with what each last did and who moved the
  game's step last (`clock`). Blame answers a client writer with `hand`, `who` and
  `agent` beside `trust`: hand 0, "a client", for a connection that never said. No
  checksum moves.
- **`[export] credits = "full"` ships the source notes with the game**: each
  `.from.toml` note and `.terms.txt` file goes beside its file under `game/`, as well as
  `credits.txt`. Left out, or `"file"`, only `credits.txt` is written, as before. They
  are no part of what the web page downloads. `[export]` is a new table of the project
  file; any other value of `credits` is `E0408`, with its line.
- **Source notes: `assets.from`, `assets.sources`, `credits.txt` and `W1410`.** A file of
  the game can have a note beside it, `NAME.EXT.from.toml`, saying which service made it,
  with which words and under which licence, and the service's terms as
  `NAME.EXT.terms.txt`; the editor writes them, the engine only reads them.
  `assets.from {path}` answers the note, the file's SHA-256 (`sha256:…`) and `changed`
  when the file is no longer what the note's `came` recorded; `assets.sources` lists every
  file the game loads and the `unlicensed` ones. `ven export` writes `credits.txt` beside
  the game when any file has a note, and warns `W1410` (new) of a file a service made or
  a person brought with neither a licence named nor terms saved, as `ven check` and
  `game.check` do; they also warn `W1411` (new) of a note whose file is gone. The
  notes are not copied into the exported game. Nothing changed for a game with no notes.
- **`ven check --costs` and `ven export` say what a game's files cost a download**: the
  bytes as exported and with gzip, by kind (pictures, sounds, fonts, scripts, scenes),
  the five largest, and where a saving is known, one line: a picture `ven` would write
  smaller with the same pixels (exact), or a WAV sound of ten seconds or more as Ogg
  Vorbis for `music.play` (an estimate, with the web player's decoder counted). Nothing is
  re-encoded. `ven check --costs --json` adds the object as `costs` to the line it prints:
  `{bytes, gzip, kinds, files, largest}`. Nothing else changed.
- **Pictures `ven` writes are smaller, with the same pixels.** A frame of at most 256
  colours (`ven run --shot` and `--frames`, `ven check --shots --write-shots`,
  `frame.capture`) is written as a palette PNG (colour type 3, with `tRNS` when a colour
  is see-through) instead of eight bits a channel: the fixtures' 61 shots went from
  648,555 bytes to 466,920, and those kept in `fixtures/*/shots` were written again from
  their own pixels. A frame of more colours is the same file as before. A tool that
  reads these files with a PNG library that does not expand palettes must ask it to
  (the `png` crate: `Transformations::EXPAND | Transformations::ALPHA`); browsers,
  image viewers and `ven check --shots` read both.
- **`profile.steps {totals: true}` adds up a stretch of the game**: every span of the
  steps whose spans are kept, each place in the tree once, ms and count summed, with the
  first and last step added and how many. Nothing else changed.
- **`profile.steps` says where a step's time went, down to the line of a script**: each
  span of a step's record has `parent`, the index of the span it ran inside, and `at`,
  where in a script it is. Inside `script NAME` are its `step()` and `on_scene()`, and
  inside those each engine call they made whose cost depends on the world (`find`,
  `each`, `spawn`, `despawn`, `events`, `tween`, `library`, `physics.ray`,
  `physics.cast`, `physics.overlap` and `save`'s), added together per line that called
  it. `profile.frame` and `profile.frames` add the places of one name together, so they
  list `step()` and those calls by name too. Timing a call costs a tool about 55 ns (a
  game made to call `tween` 2,000 times a step steps about 5 % slower under `ven dev`,
  `ven serve`, `ven run` and `ven bench`); an exported game times nothing. No checksum
  changed.
- **`game.restore` says what it does not undo**: `edits_after`, the steps of a client's
  changes made after the snapshot (a write to the world, `scene.load`, `saves.set`,
  `debug.evaluate`), which playing on with the same input does not make again, and
  `code_changed`, the scripts reloaded since, which run as they are now. `input.history`
  lists the changes on the game's line of time as `edits`. Nothing a game does changed.
- **`world.series` reads a field's value over a stretch of the recording**: `{entity,
  component, field, from?, to?, buckets?}` answers `values`, one `{step, value}` a step
  (at most 3,600), or with `buckets: N` the `{from, to, min, max, last}` of N stretches,
  and `played_from`. It plays the stretch again aside and changes nothing of the game.
- **`game.seek` goes back by keyframes.** A seek to a step behind the game used to load
  the files and play from step 0; it now puts back a moment the session kept on an
  earlier seek (one every 300 steps) and plays on from there, where that makes the same
  game, and loads as before where it might not (a changed file, a `script.reload`,
  `tuning.set` or `blame.on` since the load, a debugger attached). What a client sees
  differently: the session's snapshots survive such a seek (a load forgot them),
  `events.since` starts at the keyframe and not at step 0 (`from` says where), and a
  game that keeps state in a script's `local` gets warning `W0445` once and is loaded
  as before. `game.seek` answers `keyframes`: `{every, kept, bytes, most_bytes}`.
- **`ven play DIR` plays a folder `ven export web` wrote**: it serves the folder as it
  is on 127.0.0.1 and prints `serving http://127.0.0.1:PORT/`, with the media types and
  refusals of `ven dev --web`, and no protocol, no reload and nothing written. A folder
  without the page, both players and `game/` is refused (`E0520`, new). Nothing else
  changed.
- **`ven new --list` names the templates for a program**: one a line, the name, a tab
  and the `about` line of its `template.toml`, in the order of their names. A downloaded
  `ven` with no templates beside it says where they belong in one sentence (`E0519`,
  where it said `E0515` with "no templates were found", and no longer looks in a
  `templates` folder of the current folder), and `--list` then prints nothing and exits
  with status 2. `ven new --help` says the same.
- **`frame.capture` says which part of the world its picture shows**: `view`,
  `{left, bottom, right, top}` in world units, as `frame.view` gives it. Nothing else
  changed.
- **`world.insert` and `world.remove` put a component on an entity of the running game
  and take one off, and the entity keeps its id**: what an editor's "Add a part" and
  "Remove" send. An insert is held to what `world.spawn` is held to. A remove takes the
  tweens of the component's fields with it, and is refused with the code that says why
  when something else needs the component: a joint that holds the entity by its
  `Collider` (`E1111`), a `TileCollider` beside its `Tilemap` (`E1107`), a node in it
  (`E1301`). A script then sees the entity as any that lacks the component: `has` is
  false and `get` of it stops the step with `E0003`. Neither writes a file.
- **Each of the engine's components says what it is, in a sentence**: `world.components`
  gives it as the component's `about`, where it was null, and `ven reference --types` as
  the comment above its type. It is a row of its own above the component's fields in
  each crate's reference table, with the field cell empty, as `Screen`'s was; the page
  `ven reference` prints leaves those rows off, but for `Screen`'s, to stay within its
  budget. Nothing a game does changed.
- **A `Tween` that would stop every step is refused before the first**: one whose
  `component` or `field` is empty (`E1004`, new), whose field holds no number (`E1003`)
  or whose easing is not one (`E1002`). A scene file with one fails to load and
  `ven check` says which, and `world.spawn` makes no entity; before, the game loaded
  and stopped at a step. A tween a script makes with `tween()` is as it was.
- **`profile.steps` keeps an hour of step times, and a replay hides nothing played.**
  Each step is kept by its number: where its time went for the last minute, its time
  for the last hour (an older step is told with `spans: null`). A step the engine plays
  again to reach another (`game.seek`, `blame.on`) no longer writes over the same step
  as it was played, though it gives an older step's spans back, and a `game.try` from a
  kept moment keeps nothing. `steps` rows say `replayed`, a list is of the last minute
  unless `from` says otherwise, a `to` past the game's step tells the steps still kept
  there, and `kept` is now a record of what is held (`{spans, steps, bytes,
  bytes_per_span, bytes_per_hour}`), where it was a number.
  `buckets: N` cuts a range of any length into N stretches with the slowest step of each.
- **A turned thing's hit has its outline, and `frame.view` says what the frame shows.**
  A hit of `frame.at`, `frame.in` and `blame.pixel` has `turned` beside `box`:
  `{x, y, w, h, angle}`, the box along the thing's own sides in the frame's pixels and
  its turn in degrees, or null for what is not turned. `frame.view` answers the frame's
  size and the part of the world it shows, `{left, bottom, right, top}` in world units,
  as the camera looks. Nothing else changed.
- **`Mover.step` is new**: the highest ledge a mover walks up onto, 0 when left out, so
  a game that does not write it plays as before; the checksum of a game with a mover
  moves once, the field being new in each. The numbers on softness and swing moved
  from the scripting reference to `docs/physics.md`.
- **`Collider.surface` is new**: a belt's speed. A game that does not write it plays as
  before; the checksum of a game with colliders moves once, the field being new in each.
- **A game has the physics' components only when it has the physics, and `Font` only
  with a `[fonts]` table or a `Font` in a scene.** A game has the physics when its project file has a
  `[physics]` table or one of its scenes gives an entity a `Body`, `Collider`,
  `TileCollider`, `Mover` or `Joint`. Scripts are not read to decide it: **a game whose
  scripts make colliders in scenes that have none must add `[physics]`** (an empty
  table will do) to `game.toml`; without it the script's first use stops with the
  unknown-component error, which says so. No recorded game's checksum moves and none
  of the fixtures or templates needed the table. `world.components` lists fewer for a
  game without them, and a client naming one there is refused (E0415) with the same
  advice. `ven export` links the physics by the same rule.
- **A field can say that its text names an entity, and `ven check` warns when it names
  none (`W0436`).** A game marks its own in the project file as `{ entity = "" }`; the
  engine's are marked: `Node.parent`, `Node.up`, `Node.down`, `Node.left`, `Node.right`,
  `Slider.fill`, `Slider.label`, `Choice.label`, `Toggle.mark`, `Bar.fill`, `Joint.from`
  and `Joint.to`. `world.components` reports `"role": "entity"` for such a field. The
  warning is new for games that already had a focus neighbour that is not there, or, in
  a scene the game does not start in, a parent, a part or a joined body that is not
  there. It reads the scene as its files say: an entity a script spawns later is not
  seen. No value and no checksum changed.
- **`profile.steps` says what each step took**: the time of each of the last 3,600
  steps, and the slowest of a range with where their time went (each stage, each
  script, the picture drawn of the step). It is kept in `ven dev`, `ven serve` and
  `ven mcp` whether or not anybody asks, at about a tenth of a microsecond a step; an
  exported game keeps nothing. No checksum and no frame changes.
- **A hit of `frame.at`, `frame.in` and `blame.pixel` has its `box`**: `{x, y, w, h}`
  in the frame's pixels, around everything the entity draws with that component, so a
  tool can outline a sprite drawn at its picture's own size. Nothing else changed.
- **A failing shot in `ven test` says where the game changed.** When the run holds and a
  picture does not, and the folder has changes git has not committed, the line leads
  with the first step and value that differ from the committed game, as a failed
  checksum does; when the world is the same at every step it says so and names the
  files that changed.
- **`ven check` warns of a script variable a snapshot does not hold (`W0309`)**: a
  `local` declared outside a script's or a library's functions that a function writes,
  or writes a field of, with the line of the first write. Such a game goes wrong after
  `game.restore` and `game.try`, which `ven test --restore` finds by running it; move
  the variable into `state`. The game loads and runs as before. The platformer and
  the brick breaker templates kept their tilemap that way; they now read it once a
  step into `state.land` and take it out when the step ends, on the same checksums.
- **A failing `ven test` says the step, the value and the line.** When the game's folder
  is in a git repository and has changes that are not committed, the failure is:
  "FAILED: at step 131 ball.Transform.x is 131.5 and was 131.0; last written by script
  go.luau:5 in step. That is the first step that differs from the game as committed (git
  HEAD a1b2c3d)." The two checksums are not printed then.
  The committed files are played in memory beside those on disk; nothing is stored, and
  a game that passes is not played twice. Without git, or with nothing changed since the
  commit, the message is the one it was.
- **`ven test` fails a game that cannot be put back to a snapshot.** It plays one
  stretch of the recording twice (from the checkpoint nearest the middle to the next,
  put back from a snapshot in between) and both times have to come to the same worlds.
  A game that kept part of what it is in a script's own variable (a `local` outside its
  functions) passed before and fails now, with the step and what to do: move it into
  `state`. `ven test --restore` does the same at every checkpoint.
- **`frame.at` and `frame.in` say what is drawn at a pixel and inside a box of the
  frame**, the one in front first, with no blame on and no picture taken: what an
  editor asks to pick the thing under the pointer. `blame.pixel` answers the same
  hits with who made and placed each, so its hits have four fields more (`tile`,
  `node`, `coverage`, `fills`); nothing it answered is gone.
- **A node with a `Text` and no `w` or `h` has the size of its words**, where before
  it was a point. One anchored by its middle is where it was; one anchored by an edge
  (`Anchor = { y = 1, dy = -14 }`) now has that edge of its words there, not their
  middle: move `dx` and `dy` by half the text's size. In a stack it takes its room,
  and a press on it is the interface's (`Node = { pointer = false }` lets it through).
- **A `Stack` or `Grid` with no `w` or `h` is as big as what is shown in it**: before,
  it was a point and its nodes hung from that. Write the size for the old layout.
- **`Anchor.stretch_x` and `stretch_y` are read in a stack and a grid**: a node
  stretched across its stack fills it, those stretched along it share what is left,
  and one in a grid fills its cell. Before, both were ignored there.
- **A fill node with an `Anchor.dx` keeps that much clear at both ends** of its slider
  or bar: before, only at its left, and a full bar ran past the right end by `dx`.
- **A tween of the `Transform` of a node the interface places is an error** (`E1306`):
  before, it did nothing. Tween `Anchor.dx` or `dy`, `Scale` or `Opacity`.
- **The pointer uses a button, a choice or a toggle when it lets go on it**, not when
  it presses: sliding off first cancels. A recording made with the pointer sends its
  events as many steps later as the press was held, and one that pressed here and let
  go there no longer uses anything. Keys and a gamepad are as they were.
- **The focus is remembered.** A screen that is hidden and shown again has the focus
  where it was left, and when a modal node closes the focus is back on the node that
  had it; before, both went to `[ui] start`. A modal node still opens on `start`.
  For the old behaviour call `ui.focus(find("play"))` when showing the screen.
- **A direction no longer jumps to a far node.** The focus goes only to a node that
  is level with the one it is on, or no further to the side than ahead; with none it
  stays, unless it is in a stack that runs that way, which still goes round. In a
  `Grid` it keeps to the row or the column. Where a menu relied on a far jump, name
  the neighbour: `Node = { down = "back" }`.
- **A menu a script shows is laid out and has its focus in that same step**, not the
  next: the interface runs again at the end of every step. `ui.tree` never reports
  `focus: null` for a menu that is up, and every recorded game with a menu that opens
  has a new checksum. `Node` has five new fields (`locked`, `up`, `down`, `left`,
  `right`), so every game with a node has one too.
- **`ven test --restore` finds a game that cannot be put back to a snapshot.** It plays
  the recording and, at each checkpoint, takes a snapshot, plays on, puts it back and
  plays the same steps again; a game that goes another way the second time keeps
  something in a script's own variable (a `local` outside its functions), which a
  snapshot does not hold, and the line says to move it into `state`. Nothing changes
  for a game that never asks for `game.restore` or `game.try`.
- **`ven test --write` writes which engine wrote a `replay`** (`engine = "0.0.1 r27"`:
  the version, and the revision, which is how many entries this file has), also into
  a replay that still holds and names an older engine or none. `ven test` says, when a
  checksum no longer holds, whether the engine is the one that wrote it, and
  `ven changes 27` prints the entries added since revision 27. `ven --version` prints
  the revision after the version (`ven 0.0.1 r27 (commit 0123456789ab, source N)`). A project file with no
  `engine` is read as before.
- **`blame.on` no longer plays the game again while snapshots are kept**, since that
  would forget them: its answer then has `whole: false` and `since` the step it was
  turned on at. `game.forget` first, for an answer that is whole.
- **`tuning` is a name scripts are given**: the numbers of the project file's new
  `[tuning]` table, read as `tuning.jump`. A script that kept a global of its own
  called `tuning` still reads its own; one that only looked whether `tuning` was there
  now finds it. `local tuning = ...` is untouched.
- **`game.step` answers `reached`, and `game.info` answers `scene`.** Two more fields
  in two protocol answers; a client that refuses fields it does not know must learn
  them. Nothing changes in a game.
- **`ven export` from a checkout keeps the players it has built**, by their parts: two
  games that use different parts of the engine, exported in turn, no longer compile it
  each time. The eight sets used last are kept for each kind of player, about 10 MB a
  set for all three, under `target/players/kept/`. Its first line says `is kept from an
  earlier build` where it said `is built already`.
- **A `ven` with a `players` folder beside it exports without building.** `ven export`
  copies the players that came with it (every part of the engine in each) and needs no
  checkout, no Rust and no Emscripten SDK; `--slim` builds a player with only what the
  game uses, as before. Players of another source than `ven` are refused (`E0517`), and
  one that lacks a part the game uses is `E0518`. A `ven` built by `cargo` has no such
  folder and exports as it did. `ven --version` also prints the commit and the source
  number.
  `ven new` reads its templates from a `templates` folder beside `ven` in the same way,
  and from the checkout when there is none.
- **`ven check` warns of a game's name written only under `[web]`, or twice
  (`W0439`).** `title` at the top of the project file names the window, the exported
  program, the browser tab and now the loader too; the `[web]` one is only needed for
  a page named otherwise. The game loads and plays as before.
- **A save keeps a table with gaps, or with numbers beside names**, as it is
  (`{ [3] = 41.5 }` is written `3 = 41.5`); such a table was refused. A list at the top
  of a slot is kept too. An error of `save.set` names the slot and
  the lines that called. `ven serve` and `ven mcp` take `--saves DIR`. A save that could
  not be read or written is a warning in `log.since`, and a browser that gives a page
  no storage has the player say that saves last for the visit only.
- **A save that cannot be written is told of once** (`E0604`), not once a write: a game
  that saves in every step no longer fills the log when a disk or a browser refuses.
  The next failure is told of after a write has worked again.
- **The Cinder template remembers its best time** in the slot `best` and shows it on
  the title and the end screen. A game started from the old template is not changed.
- **`save` is a name the engine gives scripts**: `save.get`, `save.set`, `save.delete`
  and `save.slots` keep tables between runs. A script that had a global of its own
  called `save` now writes over the engine's; give it another name. `id` at the top of
  a project file and `saves` under `[input]` are new keys, and the text `input.history`
  returns starts with a `saves` line when the session started from saves.
- **`ven serve --port N --stdio` serves standard streams and the port at once**, so a
  program that runs the engine on its streams can let a debugger join the same game;
  the address is printed on standard error. `game.info` answers one field more,
  `stopped`: null, or where a debugger holds a script. `game.step` answers the same
  field, so a client knows why fewer steps ran than it asked for. A debugger's values
  say which entity a number is the handle of (`entity`, `entity_name`), and its
  answers carry a `note` while scripts have no local names; `debug.evaluate` on such
  scripts fails with `E0444`, which says why, where it failed with `E0302`.
- **A script can be debugged from an editor**: `ven dap` is a debug adapter (the Debug
  Adapter Protocol on standard streams) for any editor with a DAP client: breakpoints
  in the game's .luau files, steps, the stack, locals, tables, a console, and what the
  scripts print. It starts the game with or without a window, or joins a running
  `ven dev` (`ven dap --help`).
- **A script can be debugged over the protocol**: the `debug.` commands of `ven dev`,
  `ven serve` and `ven mcp` set breakpoints, stop a script part way through a step,
  step it, and show its stack, its locals and what a line of Luau gives there
  (`ven protocol debug.attach`; `fixtures/debug` is a game to try it on). An exported
  game has no debugger. Nothing changes for a game nobody debugs: a debugger that is
  attached and stops nothing leaves every checksum and frame as it was. `log.since` reads what
  scripts printed and the game's warnings, each `print` with its file and line, for a
  client that does not read standard error. `script.reload`
  answers one field more, `queued`, which is false unless a debugger holds a script
  stopped.
- **`ven export` refuses a checkout that is not the source `ven` was built from**
  (`E0517`, naming the commit of each): the player it would build is another engine
  than the one `ven run` and `ven test` are, and could come to another checksum. Build
  `ven` again, or pass `--any-engine` to export all the same. A project may give its
  name as `title = "..."`: the window, the browser tab and the exported program are
  named by it (before: by the folder, which is still what a project without one gets).
  A project with `libraries` and no `scripts` exports a player that can load it.
- **`ven test` warns of a recorded game whose sound goes over full scale (`W0438`).**
  It is cut off there, which crackles. The game passes as before; play fewer sounds at
  once or turn them down. `ven run --wav` warns the same and prints the run's `peak`.
- **A played sound says where it is heard from.** `audio.requests` and a session's
  record give each `play` a `pan` (0 is the middle, which every sound was), and
  `ven run --sounds` ends a line with it when it is not 0. Nothing to write.
- **At most 4 of one sound are heard at once, and 32 in all.** One more takes the
  place of the quietest of them (the oldest of those as quiet), which is eased out; past
  32 it was the new sound that was dropped. A pile of one sound in one step is quieter
  than it was and no longer sums past full scale. Nothing to write.
- **`ven check` warns of a sound over three minutes in a project with a `[web]`
  table (`W0437`).** A browser holds it decoded, 21 MB a minute of stereo. The game
  loads and plays as before.
- **In a browser, held music is stopped and started again where it stood.** It was
  played at no speed, which not every browser does alike. Like a desktop, the page now
  eases a hold, a let-go, a replaced track and `sound.volume` over a few milliseconds
  where it cut them. Nothing to write.
- **`music.stop(seconds)` fades the music out and then stops it.** `music.stop()`
  stops at once, as before. A tool that reads requests sees the time on every stop:
  `ven run --sounds` prints `stop 0` where it printed `stop`, and `audio.requests` and
  a session record give a stop its `seconds`.
- **A sound never moves a checksum, with one exception.** Playing, stopping, fading
  and panning are output only and are no part of the world. `vary` on `sound.play` is
  the exception: it draws the pitch from the game's random source, so adding or
  removing it changes what `math.random` gives afterwards, and the checksum with it.
- **`ven run` prints two checksums, named apart**: `world checksum:` (the world after
  the last step; the line was `checksum:`) and `run checksum:` (every world from the
  start, the number a project's `replay` holds). A tool that read the `checksum:` line
  reads `world checksum:` now. `ven test` says which of the two a line is about. The
  protocol's `checksum` field is unchanged: it is the world's.
- **`ven check` and `game.check` call `on_scene` for the scene a game starts in**, in a
  game of their own that is thrown away, and report a failure as an error with its
  line: a game that cannot start no longer checks as "no problems". A check still
  runs no step. An `on_scene` that is slow or prints is now slow and prints in a check.
- **`ven test FOLDER` tests every project file with a `replay`**, not only those named
  `game.toml`: a second recording of a game kept beside it (`game-pad.toml`) is found.
  `ven reference --types GAME.toml` no longer needs the scripts to load, and `ven
  changes` prints this file.
- **A bare scene names its pictures from its own folder**, not from the folder `ven`
  was started in, and a `Font` that asks for a text style the game does not have is
  found by `ven check` and as the game loads (`E0429`), not at the first step. A scene
  that was run from its own folder is unchanged.
- **An exported game with scripts always has animation.** Before, `ven export` looked
  for the text `tween(` in the scripts, and a tween started under another name or from
  a library the search missed failed in the exported game only. `ven export desktop`
  lists a font file two styles share once.
- **`on_scene` is called for the scene a game starts in**, as the game is loaded and
  before its first step (since the change "Small fixes from the second outside game,
  first part"). A script written before that, which fills `state` in a first-step
  branch of `step` and reads it in `on_scene`, stops at load with `E0302`. Fill `state`
  at the top of the script or in `on_scene` itself. Games made from the platformer, arena or breaker
  template before then are of this kind.
- **The interface no longer writes `Opacity`.** What hides a node, and what a panel's
  `Opacity` and `Scale` do to the nodes in it, is written to a component of its own,
  `Inherit`, which the renderer multiplies in. A node needs no `Opacity = {}` to be
  hidden (`E1303` is retired; the lines can go), a node that was hidden in the scene
  with an `alpha` of its own comes back at that alpha and not at 1, and a panel that
  fades or grows takes its children with it. A script that read `Opacity.alpha` to
  learn whether a node is hidden reads `Node.shown`. Every recorded game that hides a
  node has a new checksum.
- **An empty `Bar` or `Slider` hides its `fill` node** (`Node.shown`): before, the fill
  kept its last width. **A stick pushed both ways moves the focus or the slider, the
  way it is pushed further**: before, left and right always won. **The theme's
  `pressed` colour no longer stays on a button** whose use opened a modal node.
- **The Ballast template has a pause menu** (Escape, P or Start): Resume, Restart room,
  Quit to title, made of `ven_ui` nodes in `common.toml` and held still by
  `physics.pause`. Its title has a band behind the name and its end screen three lines.
  A game started from the old template is not changed.
- **`has(entity, "Component")` says whether an entity has a component**, and false for
  an entity that is gone, so a script need not keep its own sets to avoid `E0003`. The
  protocol has `world.spawn` and `world.despawn` for the running game (no file is
  written), and `game.info` reports the `[window]` `background` and `filter`. Nothing
  changes for a game or a client that uses none of them.
- **A polygon that is not convex is an error (`E1103`).** Before, its convex hull was
  used without a word. Write the hull's corners to get the old shape, or make the dent
  from convex pieces. A joint between two colliders with no moving body is still made,
  and warned of (`W1114`) by `ven check`, `ven run` and `game.status`.
- **`ven run` and `ven test` print what only running the game finds**: `W1112`, a
  joint removed because one end was despawned. `ven run` prints it on standard error
  after the checksum, `ven test` under the game's line; neither fails for it.
- **`substeps` above 4 stiffens contacts and joints.** Before, 8 and 16 gave what 4
  gives. A game at the default 4, or fewer, is unchanged; one that set more runs
  differently (stiffer), and has no setting to go back but `substeps = 4`.
- **`Mover.crushed` is true in every step of a crush**, with or without a script: from
  the first squeeze until the kinematic body is out of the mover. Before, it was true
  for a step or two and false while the body went on through. A script that counted
  the steps it read true counts more.
- **`physics.pause(true)` holds the simulation** while scripts and the interface run;
  `physics.read` says `paused`. Nothing changes for a game that does not call it.
- **A wheel with `spring = 0` is on a rigid axle**, as the reference said. Before, the
  axle slid freely along its line and the body sank onto its wheels. For an axle that
  slides freely between two ends: `limit = true` with `min` and `max`.
- **A sensor no longer reports static colliders.** A `Collider` with `sensor = true`
  sent `sensor_enter` for the floor or the tilemap it rests on, in its first step. Now
  only dynamic and kinematic bodies and movers are reported. For the old behaviour:
  `senses = "all"` on that collider. Every `Collider` has the new field, so every
  recorded game with a collider has a new checksum.
- **`physics.ray`, `physics.cast` and `physics.overlap` take an entity to ignore** after
  the mask. Nothing changes for a call that does not give one.
- **A mover has weight.** `Mover.mass` is 1 by default: standing on a dynamic body it
  presses on it as a body of its size and a density of 1 would, so a seesaw tips and a
  rope bridge sags under the character. For the old behaviour: `mass = 0`.
- **A dynamic body that moves carries the mover on it**, as a kinematic one does: a
  character on a rolling cart goes with the cart. There is no switch for it.
- **A body rests on a mover's head.** A dynamic body that lands on a mover which cannot
  give way (it stands on something, or has a wall behind it) is stopped by the mover
  and lies on it; before, it pushed the mover into the floor. A mover is never taken
  through a static collider. `Mover.crushed` no longer comes from dynamic bodies.
- **A standing mover's feet are exactly on its ground.** It used to rest up to a third
  of a unit inside or above it. A character is drawn that much higher or lower, and
  meets a ramp or a crate a fraction of a unit differently.
- **A mover is carried from the step it lands in**, and round with a kinematic body
  that turns, not only along with one that slides.
- **`ven new` leaves tool leftovers behind**: names that start with a dot,
  `__pycache__`, `stills`, `Thumbs.db`, and files ending in `.pyc`, `.pyo`, `~`, `.swp`,
  `.tmp` or `.orig` are not copied out of a template.
