# The kit for C# brought from another engine

`frost add kit` writes these files into a game's `kit/` folder and names them under its
`libraries`. What a person reads is `docs/kit.md` (`frost reference kit`). This note is
for whoever changes the kit: the decisions it was built on (7 Dec 2026).

## Design note

1. **Where it lives, how a game gets it.** Outside the engine's API: nothing of it is
   compiled into a game that did not ask. The texts are kept in `frost` (`frost_cli`'s
   `add.rs`) and `frost add kit` copies them into the game, where they are ordinary C#
   libraries (`libraries = ["kit/Mathf.cs", ...]`). A named kit resolved by the engine at
   load was the other way and was not taken: every tool that reads a game's libraries
   (the language server's project, a debugger's breakpoints, errors by file and line,
   `frost export`'s folder, the player's stamps, hot reload) reads files in the game's
   folder, and a copy is the game's own, so an engine upgrade never moves a shipped
   game's numbers through the kit. The cost is that a fix to the kit reaches a game only
   when its author takes the files again. `fixtures/csharp/kit/kit` is such a copy, held
   to these files byte for byte by `frost_cli`'s `tests/csharp/kit.rs`.
2. **Names.** The other engine's own (`Vector3`, `Quaternion`, `Color`, `Mathf`,
   `Random`), in the namespace `Coldwave.Kit`: the survey behind the issue counted the
   vector type 300 to 21,000 times a game, and a rename is the rewrite the kit exists to
   remove. Members keep that engine's lower-case style for the same reason. The
   engine's own `Quat` and `Maths` are untouched.
3. **Determinism.** `float` arithmetic written out (`+ - * /`, `MathF.Sqrt`, `Abs`,
   `Floor`, `Ceiling`, `Round`: what every machine computes alike and CW104 allows), and
   `Maths` for everything else, the `float` as a `double` and rounded back once. Nothing
   calls `System.Math`'s sine or its kin. Promised: the same bits on every target, and
   `Quaternion.Euler` and `Slerp` equal to `(float)` of the engine's `quat` (worked out
   in `double`, operation for operation as `frost_core::space` does; a test holds the
   bits). Not promised: another engine's last digit (`Mathf.Pow(2f, 0.5f)` there is its
   machine's `powf`). `LookRotation` is a basis made into a turn, equal to `Quat.Look`
   within rounding, not to the bit.
4. **Width.** The types are `float`, as the code that uses them expects and as the
   world's fields are. The engine's calls speak `double` tuples: to one is implicit
   (exact), from one is an explicit cast (it rounds).
5. **Kept in `[State]`.** The generator (`Generator.cs`, `Numbers`) keeps a struct whose
   every field is a public number or truth as those numbers: each crosses as a field
   named `Field.inner`, and the world keeps them as a table under `Field` (`lent.rs`'s
   `Keeping`), which is what a Luau script's `state.target = { x, y, z }` is, so a goal,
   a said part and `script.state` name `Target.x` as they name any path. That is engine
   work, the smallest that is sound: nothing new crosses. It is for every game, not only
   the kit's. Not kept: a struct inside a struct, a `List<>` of structs.
6. **The view of a thing.** `ThingView` is a struct of one `Thing`; every member is the
   engine's call when used. No cache, no step of its own, no component lookup by type.
   Two files, because a field named by a literal the game has not is a compile error
   (`z` in 2D). World-space writes under a scaled parent are refused in a sentence
   rather than answered wrong. `SetActive` is `Opacity.alpha` and says so.
7. **Sequences.** A coroutine is the engine's own (`Coroutine.Start`, `Wait.Steps`,
   `Wait.Seconds`; `lib/Coroutine.cs`), kept in the world where it stopped. `Sequence` is
   the other way, three whole numbers in `[State]` and stages counted in the order they
   are called, for a sequence a step writes out each time.
8. **Time.** No static `Time`: a static is not put back with the game, and an exported
   player keeps statics across a reset. `Clock` is kept in `[State]`, and a local named
   `Time` gives the familiar spelling.
9. **Fusion.** `Mathf`, `Clock` and `Sequence` are `[FusionCompile]`. `Vector2/3/4`,
   `Quaternion` and `Color` are not: Fusion has no operator a script declares, no
   property of a struct and makes no struct that is not marked (CW100 on each). That is
   Fusion's to grow, not the kit's to work round with methods nobody ported code calls.

## Coverage

Ranked by what the surveyed games call (member counts over the maintainers' read-only
clones, 3,371 files): the kit has every `Mathf` member used more than 50 times but
`PerlinNoise` (47), every `Vector3` static and member counted but `Slerp` (12),
`RotateTowards` (8) and `SmoothDamp` (1), every `Quaternion` and `Color` member counted
above 10, `Time`'s `deltaTime`, `time`, `frameCount`, `fixedDeltaTime` and the unscaled
pair, and `Random`'s all but `InitState`. Not done: `Vector2Int`, `Vector3Int`,
`ColorUtility`, `Matrix4x4`, `Bounds`, `Rect`, noise.
