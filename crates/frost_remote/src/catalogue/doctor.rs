//! The machine the game is made on: `doctor`, the checks of `frost doctor`.

use super::{field, optional, Command, Kind, Trust};

pub(super) const DOCTOR: Command = Command {
    name: "doctor",
    summary: "Use first when anything feels off (a tool fails, a build or export refuses, GPU times are null): checks this frost, the GPU, web, iOS, Android, disk, agents and this game, each ok, FIX with the command that fixes it, warn or skip. Changes nothing.",
    about: "Says whether this machine and this frost are ready to make, play and ship the game served, as `frost doctor GAME.toml --json` does: this frost (version, features, on PATH, templates and players beside it, quarantine, the .NET SDK for C#), the GPU (adapter, backend, timestamp queries for the profiler's GPU time, half-float targets, 4 samples), the web (Emscripten for building players from a checkout, a browser with WebGPU for frost dev --web, found by its installed version, never started), iOS (Xcode, a simulator runtime and simulators, whether a signing identity exists, never which) and Android (SDK, adb, NDK, Java, emulators made, phones connected when adb's server already runs) for a game made for that phone (profile = \"phone\", or its [ios] or [android] table), else each skip, disk (free space where the cook cache is, the cache's folder and size), agents (Claude Code and Codex found) and the game (frost check in one line, its recording and the engine that wrote it, .mcp.json pointing at an absolute frost, its skills current with this frost, C#, export readiness). The checks run at once, each with a time limit; one that does not answer in time is skip with the command to run instead. It reads and asks only: it writes no file, starts no window, no browser and no server (adb is asked only when its server already runs), and reaches no network. The answer is held to 4 KB; why gives one check's long explanation.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("why", Kind::Text, "A check's name, as checks names it (gpu-timing, mcp, recording...): its long explanation in why, and only that check is run.")],
    result: &[
        field("ready", Kind::Scalar, "true when no check says FIX; null when this program carries no doctor."),
        field("fixes", Kind::Integer, "How many checks say FIX."),
        field("took_ms", Kind::Integer, "How long the checks took, all at once."),
        field("frost", Kind::Text, "This frost: its version and revision, with +csharp +dotnet for the download with C#."),
        field("checks", Kind::Records, "One {name, status, said, fix} per check: status \"ok\", \"fix\", \"warn\" or \"skip\"; said what was found; fix the command or link that fixes it (for fix and some warn), else absent. When the answer would pass 4 KB, an ok check's said is left out first."),
        field("parts", Kind::Records, "One {name, here, next} per part a machine can have beyond this program (csharp, dotnet, debugger, ios, android): here whether it is on this machine; next, when it is not, the command or link that gets it (`frost install csharp`). A part that is not here is nothing to fix. Empty with why."),
        field("why", Kind::Text, "With why: the check's long explanation, then what it found. Else null."),
    ],
    run: crate::doctor::doctor,
};
