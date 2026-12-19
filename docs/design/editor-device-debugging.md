# Debugging a Coldwave game on an Android phone, from Coldwave Studio

Status: plan, 19 Dec 2026. Nothing here is built. The editor's upstream import
(`coldwave-studio`, upstream 2b7fdcc) was read and not changed.

## What a Coldwave game on a phone is

An exported Android game is an apk whose Java is androidx's GameActivity and nothing of
the game's own (`docs/export.md`, "The Java in the apk"). The game is `libfrost_player.so`,
Rust, and its rules are Luau, or C# compiled ahead of time by Fusion to machine code
(`fusion-native`). No game code runs on the Java VM. That decides what each kind of
debugging can do for it.

| Kind | What it would show for a Coldwave game | Verdict |
| --- | --- | --- |
| Logs (logcat) | Everything the player prints: its errors with their codes, the game's `print`, `--measure`'s frame times, the loading lines, a crash's tombstone | Worth it, first |
| JDWP (the Java debugger) | GameActivity's Java: the activity's life cycle, and nothing of the game. Breakpoints in the game's Luau, C# or Rust are not reachable through it | Not for games. Leave it out |
| Native (lldb-server over adb) | The engine's Rust, and Fusion's machine code without its C# lines | For engine work, later. The editor has none of it (below) |
| The engine's protocol and script debugger | Luau breakpoints, the world, `debug.*`, `profile.*`, the same as `frost serve` gives on the Mac | Not reachable on a phone today: a shipped player has no protocol, no server and no `debug` feature |

## What the editor has

Read in the upstream import, unchanged:

- `src/features/engine/features.ts` leaves out `logcat`, `build`, `build-tools`, `jni` and
  `mobile-pairing`, among other things. The header comment gives one reason for the whole
  list: "tools for other kinds of work than making a game". Only `mobile-pairing` has a
  reason of its own: it is left out until it is reviewed. The setting
  `coldwave.features.everyTool` turns them all back on.
- `crates/ide-android` lists devices with `adb devices` and AVDs. It streams logcat as
  `adb -s S logcat -v threadtime -T 200` with no filter on the device, and names each pid
  from `adb shell ps`. The filtering is done in the editor (`src/features/logcat/query.ts`:
  tag, package, pid, level and message; the default is `package:mine`).
- Upstream's Android debugging (`ide-android/src/debug.rs`,
  `src/features/debugger/android.ts`) works for Java and Kotlin only:
  1. `am start -D` starts the app waiting for a debugger.
  2. `adb jdwp` gives the process.
  3. `adb forward tcp:0 jdwp:PID` forwards a port to it.
  4. kotlin-debug-adapter attaches to that port.
  It also needs the app to be debuggable (`dumpsys package` must show `DEBUGGABLE`).
- No native Android debugging was found: there is no lldb-server over adb.
- The engine's own integration (`crates/ide-engine`) runs `frost serve` as a child
  process over standard streams and debugs scripts through the protocol's `debug.*`
  commands. Phones are reached through `frost devices --json` and
  `frost export ios|android --play`. It never uses `adb forward` or `adb reverse`.

## Plan, in order

1. **Logcat on, for a Coldwave game.** Take `logcat` out of `LEFT_OUT`, and nothing else
   of it. The default query for a Coldwave project is `package:mine` with the game's id
   (the project's `id`, which `frost export` prints) and the tag `frost_player`. The
   editor's own `ide-android` already streams it, so no engine change is needed. Two
   additions are worth having:
   - the player's error codes (`E0801`) link to their page in the docs;
   - a `measured the whole recording` block opens as a table. The lines
     `scripts/phone-bench` reads are the same ones.
2. **Frame times from the phone in the editor.** A "Measure on phone" action (a stable
   id, such as `engine.phone.measure`) runs the steps of
   `docs/guide/guides/profiling.md` ("On a phone"): export with `--recording`, set
   `debug.frost.args.ID` to `--measure`, start the game, read logcat until
   `measured to step`. It shows the stages table. The protocol gets the same thing
   through `frost` (editor parity), which is why it belongs in `frost`, not in TypeScript.
3. **Luau debugging on the phone: the engine's protocol over `adb forward`.** This is the
   one change that makes device debugging real for a game. It is an engine decision and
   is not made here:
   - a player built for debugging (a `debug` export, never a store build) opens the
     protocol's `debug.*` on a local port;
   - `adb forward tcp:N tcp:N` (or `localabstract:`) reaches it;
   - `frost dap` joins it with an `attach` request giving that port and the token, as
     it joins `frost dev` on the Mac, and bridges it to the editor's debugger.

   The cost is that the player would carry the `debug` feature and a server. A shipped
   game never has either, and `DISCIPLINE.md` keeps `frost_script/src/debug.rs`
   (`unsafe`) out of shipped games. So this needs the owner's yes: a third kind of build
   beside desktop and store.
4. **C# on the phone.** A C# game on Android runs Fusion's machine code, not .NET, so
   netcoredbg cannot attach to it. Debug a C# game on the Mac (`frost dap` with
   netcoredbg, or `frost serve --fusion` held to .NET), and on the phone with logs and
   the recording: a phone that differs is played back on the Mac to the step.
5. **JDWP: leave it out.** It would reach GameActivity alone. `am start -D` also makes
   the game wait for a Java debugger that has nothing to show. A Rust panic or a crash
   already comes back as the player's lines and a tombstone, which the export's symbols
   read (`docs/export.md`, "Crash symbols").

## What the owner is asked to decide

- Whether a debug build of the player (protocol and `debug` feature, refused by
  `frost store build`) may exist: step 3.
- Whether `logcat` comes back in the editor's default set now (step 1). It is a change to
  the import's list, not to the engine.
