//! The checks of the machine: this frost, the GPU, the web, iOS, Android, the disk and
//! agents. Each reads files and asks programs that only answer; none starts a window,
//! a browser or a server.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use frost_platform::slashed;

use super::{fix, ok, skip, warn, Check, Env, Line, Of, Phone};

/// This frost in a few words: its version and revision, and its features.
pub(crate) fn short_version() -> String {
    format!("{}{}", crate::changes::engine(), crate::built_with())
}

/// The players folder beside this frost, when it came with one.
pub(crate) fn shipped(env: &Env) -> Option<crate::players::Shipped> {
    crate::players::Shipped::read(&env.program.parent()?.join("players"))
}

/// The browsers' players came with this frost (both kinds a web export copies).
pub(crate) fn web_players(env: &Env) -> bool {
    shipped(env).is_some_and(|shipped| {
        shipped.of(env!("FROST_SOURCE"))
            && ["gpu", "gl"].iter().all(|kind| shipped.kinds().any(|(name, _)| name.starts_with(kind)))
    })
}

pub(crate) const VERSION: Check = Check {
    name: "version",
    of: Of::Machine,
    instead: "frost --version",
    why: "This frost: its version and revision (the number of entries in CHANGES.md, which a game's recording names as the engine that wrote it), the commit it was built from (with + when built from changes not committed), its source number (what the players beside it must be built from), and its features: +csharp +dotnet for the download that compiles C#, +nodevices for one with no sound device or gamepads. Whether a newer frost exists is not asked: the doctor reaches no network.",
    run: |_, _| {
        let features = match (cfg!(feature = "dotnet"), cfg!(feature = "csharp")) {
            (true, _) => "Luau and C#",
            (false, true) => "Luau, and C# compiled ahead of time",
            (false, false) => "Luau (the -csharp download, or a build with `--features dotnet`, adds C#)",
        };
        ok(format!(
            "frost {} (commit {}, source {}){}: plays {features}",
            crate::changes::engine(),
            crate::COMMIT,
            env!("FROST_SOURCE"),
            crate::built_with()
        ))
    },
};

pub(crate) const PATH: Check = Check {
    name: "path",
    of: Of::Machine,
    instead: "command -v frost",
    why: "Whether `frost` is on PATH, and is this frost (by its real path, links followed). A terminal needs it to type `frost`; an agent's harness that runs `frost` by name needs it too (the .mcp.json `frost skills --here` writes names frost by its absolute path, so MCP does not). Another frost found first on PATH is a common reason a fix seems not to take.",
    run: |env, _| {
        let Some(name) = env.program.file_name() else { return skip("this frost's own path is not known") };
        let folder = env.program.parent().map(slashed).unwrap_or_default();
        let first = match env.os {
            "windows" => format!("$env:Path = \"{folder};$env:Path\"   (in PowerShell; to keep it, add the folder to Path in Windows' settings)"),
            _ => format!("export PATH=\"{folder}:$PATH\"   (and in your shell's profile, to keep it)"),
        };
        let found = env.path.iter().map(|folder| folder.join(name)).filter(|found| found.is_file());
        let found: Vec<PathBuf> = found.collect();
        match found.iter().find(|found| found.canonicalize().is_ok_and(|real| real == env.program)) {
            Some(at) if found.first() == Some(at) => ok(format!("frost is on PATH: {}", slashed(at))),
            Some(at) => fix(
                format!("another frost comes first on PATH ({}), before this one ({})", slashed(&found[0]), slashed(at)),
                first,
            ),
            None => fix(
                format!("frost is not on PATH ({} is not found by its name)", slashed(&env.program)),
                first,
            ),
        }
    },
};

/// Where a folder that comes with frost is read from: beside it, or the checkout.
fn beside(env: &Env, name: &str, from_checkout: &str) -> Line {
    let folder = env.program.parent().unwrap_or(Path::new("."));
    if folder.join(name).is_dir() {
        return ok(format!("{name}/ is beside frost"));
    }
    match &env.checkout {
        Some(root) if !from_checkout.is_empty() && root.join(from_checkout).is_dir() => {
            ok(format!("{name}: read from the checkout {}", slashed(root)))
        }
        _ => fix(
            format!("{name}/ is not beside frost ({})", slashed(folder)),
            "run the frost in its download's folder, or link to it (`ln -s /path/to/download/frost ~/bin/frost`), which frost follows",
        ),
    }
}

pub(crate) const TEMPLATES: Check = Check {
    name: "templates",
    of: Of::Machine,
    instead: "frost new --list",
    why: "`frost new` makes a game from a template, read from the templates/ folder beside the program (a download), else from the checkout this frost was built in. A frost copied out of its download's folder has none: run it where it is, or link to it.",
    run: |env, _| beside(env, "templates", "fixtures"),
};

pub(crate) const PLAYERS: Check = Check {
    name: "players",
    of: Of::Machine,
    instead: "ls players/",
    why: "`frost export` copies a player: for this system (desktop), and for browsers (gpu for WebGPU, gl for WebGL2), each also with 3D physics. A download keeps them in players/ beside frost, with players/source.txt naming the source they were built from, which must be this frost's; then exporting compiles nothing. A frost built with cargo builds players from its checkout, which needs Rust (see rust) and for browsers Emscripten (see emsdk). A download may carry the phones' players too (ios, android); without them, frost export ios and android build one from the engine's source.",
    run: |env, _| {
        let phones = match &env.checkout {
            Some(root) => format!("phones built from the checkout {}", slashed(root)),
            None => "phones need a download with their players, or the engine's source".to_owned(),
        };
        if let Some(shipped) = shipped(env) {
            let kinds: Vec<String> = shipped.kinds().map(|(name, _)| name.to_owned()).collect();
            let phones = match kinds.iter().any(|kind| kind.starts_with("ios") || kind.starts_with("android")) {
                true => "phones from it".to_owned(),
                false => phones,
            };
            return match shipped.of(env!("FROST_SOURCE")) {
                true => ok(format!("players/ beside frost: {}; {phones}", kinds.join(", "))),
                false => fix(
                    format!("players/ ({}) are of source {}, this frost of {}", shipped.place(), shipped.source(), env!("FROST_SOURCE")),
                    "take frost and players/ from one download (or `frost export --any-engine`)",
                ),
            };
        }
        match &env.checkout {
            Some(root) => ok(format!("players: built from the checkout {} when exported; {phones}", slashed(root))),
            None => beside(env, "players", ""),
        }
    },
};

pub(crate) const QUARANTINE: Check = Check {
    name: "quarantine",
    of: Of::Machine,
    instead: "xattr -p com.apple.quarantine \"$(command -v frost)\"",
    why: "macOS marks what a browser downloaded (com.apple.quarantine) and refuses to start an unsigned program so marked, frost or a player an export copies. Taking the mark off the download's folder is the fix; frost never does it itself.",
    run: |env, _| {
        if env.os != "macos" {
            return skip("not macOS: nothing marks a download there");
        }
        let program = slashed(&env.program);
        let folder = env.program.parent().map(slashed).unwrap_or_default();
        match env.run("xattr", &["-p", "com.apple.quarantine", &program]) {
            super::env::Ran::Done { ok: true, .. } => fix(
                "quarantined: macOS may refuse to start frost or the players an export copies",
                format!("xattr -dr com.apple.quarantine \"{folder}\""),
            ),
            super::env::Ran::Missing => skip("no xattr to ask"),
            _ => ok("not quarantined (macOS lets it and its players start)"),
        }
    },
};

pub(crate) const DOTNET: Check = Check {
    name: "dotnet",
    of: Of::Machine,
    instead: "dotnet --version",
    why: "A game's scripts in C# are compiled by the .NET SDK, 10 or later, which the frost download with C# (-csharp, +csharp +dotnet) calls. Without the SDK, Luau games still play; a C# game is refused with E0310. The plain download plays Luau only and needs no .NET. On the web a game's C# runs in .NET's runtime beside the player, and `frost export web` compiles it ahead of time (faster scripts and a smaller download than interpreted) with .NET's tools for WebAssembly, which no SDK carries: the line says where they are (the SDK's `wasm-tools` workload, the folder FROST_CSHARP_AOT_PACKS names, or frost's cache), or that they are not here, in which case the export still works and the scripts run interpreted; adding `--fetch` to an export fetches them once from nuget.org into frost's cache (about 390 MB, 1.5 GB kept), and `dotnet workload install wasm-tools` installs them into the SDK. `FROST_CSHARP_AOT=0`, or `[csharp] web = \"interpreted\"` in the project, keeps the interpreter.",
    run: |env, _| {
        if !cfg!(feature = "dotnet") {
            return skip("this frost plays Luau; for games in C#, take the download whose name ends in -csharp, or build frost with `--features dotnet`");
        }
        let version = env.run("dotnet", &["--version"]).said().map(str::to_owned);
        let major = version.as_deref().and_then(|v| v.split('.').next()?.parse::<u32>().ok());
        match (version, major) {
            (Some(version), Some(major)) if major >= 10 => {
                ok(format!(".NET SDK {version}: games in C# compile; {}", web_csharp(env)))
            }
            (Some(version), _) => fix(
                format!(".NET SDK {version} is older than 10: games in C# do not compile (E0310)"),
                "install the .NET SDK 10 or later from https://dot.net",
            ),
            (None, _) => fix(
                "no .NET SDK (`dotnet`) on PATH: games in C# do not compile (E0310); Luau games play",
                "install the .NET SDK 10 or later from https://dot.net",
            ),
        }
    },
};

/// How a game's C# goes to the web from this machine: whether .NET's tools that compile it
/// ahead of time are here, and where (`frost_script`'s `csharp/ahead.rs`).
#[cfg(feature = "dotnet")]
fn web_csharp(env: &Env) -> String {
    // A line is `Microsoft.NETCore.App 10.0.12 [/usr/share/dotnet/shared/Microsoft.NETCore.App]`.
    let listed = env.run("dotnet", &["--list-runtimes"]);
    let folders =
        listed.said().unwrap_or_default().lines().filter(|line| line.starts_with("Microsoft.NETCore.App "));
    let folder = folders.filter_map(|line| Some(line.split_once('[')?.1.trim_end_matches(']'))).next_back();
    let root = folder.and_then(|folder| Some(Path::new(folder).parent()?.parent()?.to_owned()));
    let (cache, named) = (env.folder("FROST_CACHE"), env.folder("FROST_CSHARP_AOT_PACKS"));
    let tools =
        root.and_then(|root| frost_script::csharp_web_tools(&root, cache.as_deref(), named.as_deref()));
    match tools {
        Some(tools) => format!("for the web they are compiled ahead of time (.NET's tools for WebAssembly: {tools})"),
        None => "for the web they run interpreted: .NET's tools that compile them ahead of time are not here, and `frost export web --fetch` gets them once (see --why dotnet)".to_owned(),
    }
}

#[cfg(not(feature = "dotnet"))]
fn web_csharp(_: &Env) -> String {
    String::new()
}

/// The Rust targets a checkout builds players for, on this system.
fn targets(env: &Env) -> Vec<&'static str> {
    let mut wanted = vec!["wasm32-unknown-emscripten", "aarch64-linux-android"];
    if env.os == "macos" {
        wanted.extend(["aarch64-apple-ios", "aarch64-apple-ios-sim"]);
    }
    wanted
}

pub(crate) const RUST: Check = Check {
    name: "rust",
    of: Of::Machine,
    instead: "rustup target list --installed",
    why: "A frost built from a checkout builds the players it exports with cargo: for browsers (wasm32-unknown-emscripten), Android (aarch64-linux-android) and on a Mac iOS (aarch64-apple-ios, aarch64-apple-ios-sim). Each needs its Rust target, which rustup adds. A download needs no Rust for the desktop and the web; a phone's player is always built from the source.",
    run: |env, _| {
        if env.checkout.is_none() {
            return skip("a download: its players came with it, and no Rust is needed but for phones");
        }
        let installed = match env.run("rustup", &["target", "list", "--installed"]) {
            super::env::Ran::Done { ok: true, out, .. } => out,
            super::env::Ran::Missing if env.find("cargo").is_some() => {
                return warn("cargo without rustup: the targets players are built for cannot be listed", None)
            }
            super::env::Ran::Missing => {
                return fix("no Rust: this frost builds the players it exports from its checkout", "install Rust: https://rustup.rs")
            }
            _ => return skip("rustup did not answer"),
        };
        let missing: Vec<&str> =
            targets(env).into_iter().filter(|target| !installed.lines().any(|line| line.trim() == *target)).collect();
        match missing.is_empty() {
            true => ok(format!("Rust targets for every player: {}", targets(env).join(", "))),
            false => warn(
                format!("no Rust target for {}: those players cannot be built", missing.join(", ")),
                Some(format!("rustup target add {}", missing.join(" "))),
            ),
        }
    },
};

pub(crate) const GPU: Check = Check {
    name: "gpu",
    of: Of::Machine,
    instead: "frost run GAME.toml --steps 1",
    why: "The graphics adapter games are drawn with, as wgpu picks it with no window (the same one `frost dev` and pictures use): its name, the API under it (Metal, Vulkan, Direct3D 12, GL) and whether it is a GPU or software. With none, frost still plays and tests games headless but takes no pictures. Software (llvmpipe, WARP) draws, slowly.",
    run: |env, _| match env.gpu() {
        Ok(adapter) if adapter.kind == "cpu" => warn(
            format!("drawn in software: {} ({}); pictures are slow", adapter.name, adapter.backend),
            Some(driver_fix(env).to_owned()),
        ),
        Ok(adapter) => {
            let driver = match adapter.driver.is_empty() {
                true => String::new(),
                false => format!(", {}", adapter.driver),
            };
            ok(format!("{}, {} ({}{driver})", adapter.name, adapter.backend, adapter.kind))
        }
        Err(reason) => fix(
            format!("no graphics adapter ({reason}): frost plays headless and takes no pictures"),
            driver_fix(env),
        ),
    },
};

fn driver_fix(env: &Env) -> &'static str {
    match env.os {
        "linux" => "install the GPU's Vulkan driver (Mesa: `sudo apt install mesa-vulkan-drivers`)",
        "windows" => "update the graphics driver (Direct3D 12 or Vulkan)",
        _ => "update the system: its graphics driver comes with it",
    }
}

pub(crate) const GPU_TIMING: Check = Check {
    name: "gpu-timing",
    of: Of::Machine,
    instead: "frost doctor --why gpu-timing",
    why: "The profiler's GPU time (profile.frame's and frost profile's gpu_ms, each pass's time) is measured with timestamp queries written at each pass's edges. An adapter without them measures nothing, so GPU time is null: that is the answer to \"why is my GPU time null\". Every desktop GPU of the last years has them; WebGL2 and the iOS simulator do not, so a game profiled there has none either. Nothing installs them.",
    run: |env, _| match env.gpu() {
        Ok(adapter) if adapter.timestamps => ok("timestamp queries: the profiler measures GPU time per pass"),
        Ok(adapter) => warn(
            format!("no timestamp queries on {}: the profiler's GPU times are null here (nothing to install)", adapter.name),
            None,
        ),
        Err(_) => skip("no graphics adapter (see gpu)"),
    },
};

pub(crate) const GPU_TARGETS: Check = Check {
    name: "gpu-targets",
    of: Of::Machine,
    instead: "frost doctor --why gpu-targets",
    why: "What a frame graph may ask of the adapter: half-float targets that are drawn into, read, filtered and blended (an HDR scene, bloom, tone mapping), and 4 samples a pixel on the colour, half-float and depth targets (render.msaa = 4). An adapter without them refuses those passes with a sentence that says so; an 8-bit graph and render.msaa = 1 draw everywhere.",
    run: |env, _| match env.gpu() {
        Ok(adapter) => {
            let mut lacks = Vec::new();
            if !adapter.floats {
                lacks.push("half-float targets (HDR, bloom: use an 8-bit graph)");
            }
            if !adapter.msaa4 {
                lacks.push("4 samples (set render.msaa = 1)");
            }
            match lacks.is_empty() {
                true => ok("half-float targets (HDR, bloom) and 4 samples a pixel (render.msaa = 4)"),
                false => warn(format!("no {}", lacks.join(", no ")), None),
            }
        }
        Err(_) => skip("no graphics adapter (see gpu)"),
    },
};

pub(crate) const EMSDK: Check = Check {
    name: "emsdk",
    of: Of::Machine,
    instead: "emcc --version",
    why: "The players for browsers (frost export web, frost dev --web) are built with Emscripten's emcc when they did not come with frost: a frost built from a checkout. A download carries them in players/ and needs no Emscripten. emcc is found on PATH, which `source ./emsdk_env.sh` in the SDK's folder sets for one shell.",
    run: |env, _| {
        if web_players(env) {
            return ok("players for browsers came with frost: no Emscripten needed");
        }
        if env.checkout.is_none() {
            return skip("no players for browsers and no checkout to build them in (see players)");
        }
        if let Some(found) = env.find("emcc") {
            let version = env.run_at(&found, &["--version"]);
            let first = version.said().and_then(|said| said.lines().next()).unwrap_or("").to_owned();
            let number = first.split_whitespace().find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit()));
            return ok(format!("emcc {} at {}: players for browsers build", number.unwrap_or("found"), slashed(&found)));
        }
        // The web is a target a game may not want: without it the desktop is ready, so
        // this is a note to act on when exporting for browsers, not a failure.
        let home = env.folder("EMSDK").or_else(|| env.home().map(|home| home.join("emsdk")));
        match home.filter(|home| home.join("emsdk_env.sh").is_file()) {
            Some(home) => warn(
                format!("Emscripten is at {} but emcc is not on PATH", slashed(&home)),
                Some(format!("source \"{}/emsdk_env.sh\"", slashed(&home))),
            ),
            None => warn(
                "no emcc: frost export web and frost dev --web build their players from the checkout with it",
                Some("install the Emscripten SDK (https://emscripten.org/docs/getting_started/downloads.html), then `source ./emsdk_env.sh`".into()),
            ),
        }
    },
};

/// A string a property list gives a key: read from its text, or asked of `plutil` for
/// one written in binary.
fn plist_string(env: &Env, file: &Path, key: &str) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    if bytes.starts_with(b"bplist") {
        let ran = env.run("plutil", &["-extract", key, "raw", "-o", "-", &file.to_string_lossy()]);
        return ran.said().map(str::to_owned).filter(|said| !said.is_empty());
    }
    let text = String::from_utf8_lossy(&bytes);
    let after = text.split(&format!("<key>{key}</key>")).nth(1)?;
    let value = after.split("<string>").nth(1)?.split("</string>").next()?;
    Some(value.trim().to_owned())
}

/// The major version in a version's text.
fn major(version: &str) -> u32 {
    version
        .split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())
        .and_then(|part| part.parse().ok())
        .unwrap_or(0)
}

/// The browsers installed, each with its version: never started, read from where they
/// are installed (or, on Linux, asked `--version`, which opens nothing).
pub(crate) fn browsers(env: &Env) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    match env.os {
        "macos" => {
            for (name, app) in [
                ("Chrome", "Google Chrome.app"),
                ("Edge", "Microsoft Edge.app"),
                ("Safari", "Safari.app"),
                ("Chromium", "Chromium.app"),
            ] {
                let version = env.apps.iter().find_map(|apps| {
                    plist_string(
                        env,
                        &apps.join(app).join("Contents/Info.plist"),
                        "CFBundleShortVersionString",
                    )
                });
                found.extend(version.map(|version| (name, version)));
            }
        }
        "windows" => {
            for (name, under) in
                [("Chrome", "Google/Chrome/Application"), ("Edge", "Microsoft/Edge/Application")]
            {
                let roots = ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"].map(|var| env.folder(var));
                let version = roots.into_iter().flatten().find_map(|root| {
                    let entries = std::fs::read_dir(root.join(under)).ok()?;
                    let mut versions: Vec<String> = entries
                        .flatten()
                        .map(|entry| entry.file_name().to_string_lossy().into_owned())
                        .filter(|name| name.chars().next().is_some_and(|c| c.is_ascii_digit()))
                        .collect();
                    versions.sort_by_key(|version| {
                        version.split('.').map(|part| part.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>()
                    });
                    versions.pop()
                });
                found.extend(version.map(|version| (name, version)));
            }
        }
        _ => {
            for (name, program) in [
                ("Chrome", "google-chrome"),
                ("Chrome", "google-chrome-stable"),
                ("Chromium", "chromium"),
                ("Chromium", "chromium-browser"),
                ("Edge", "microsoft-edge"),
            ] {
                if found.iter().any(|(had, _)| *had == name) || env.find(program).is_none() {
                    continue;
                }
                let said = env.run(program, &["--version"]);
                let version = said.said().and_then(|said| {
                    said.split_whitespace()
                        .find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit()))
                        .map(str::to_owned)
                });
                found.extend(version.map(|version| (name, version)));
            }
        }
    }
    found
}

/// Whether a browser of that version draws with WebGPU without a flag.
fn has_webgpu(name: &str, version: &str, os: &str) -> bool {
    match name {
        "Safari" => major(version) >= 26,
        _ if os == "linux" => major(version) >= 144,
        _ => major(version) >= 113,
    }
}

pub(crate) const BROWSER: Check = Check {
    name: "browser",
    of: Of::Machine,
    instead: "frost doctor --why browser",
    why: "`frost dev --web` and an exported web game play in a browser: with WebGPU in Chrome or Edge 113 and later (Linux: 144 and later, or with chrome://flags/#enable-unsafe-webgpu) and Safari 26 and later, else with WebGL2, which every browser has. The doctor reads the versions installed (an app's Info.plist on a Mac, the install folder on Windows, `--version` on Linux) and never starts a browser.",
    run: |env, _| {
        let found = browsers(env);
        let said: Vec<String> = found.iter().map(|(name, version)| format!("{name} {version}")).collect();
        let webgpu: Vec<&str> =
            found.iter().filter(|(name, version)| has_webgpu(name, version, env.os)).map(|(name, _)| *name).collect();
        match (found.is_empty(), webgpu.is_empty()) {
            (true, _) => warn(
                "no Chrome, Edge or Safari found: frost dev --web prints its address for any browser",
                Some("install Chrome: https://www.google.com/chrome/".to_owned()),
            ),
            (false, true) => warn(
                format!("{}: none has WebGPU, so the page draws with WebGL2", said.join(", ")),
                Some("update Chrome or Edge (113+) or Safari (26+)".to_owned()),
            ),
            (false, false) => ok(format!("{}: WebGPU in {}", said.join(", "), webgpu.join(", "))),
        }
    },
};

/// The developer folder `xcode-select` chose, when it answers.
pub(crate) fn developer(env: &Env) -> Result<PathBuf, Line> {
    if let Some(chosen) = env.folder("DEVELOPER_DIR") {
        return Ok(chosen);
    }
    match env.run("xcode-select", &["-p"]) {
        super::env::Ran::Done { ok: true, out, .. } => Ok(PathBuf::from(out.trim())),
        super::env::Ran::Missing => Err(skip("no xcode-select to ask")),
        _ => Err(fix(
            "no developer tools: iOS apps are built with Xcode",
            "install Xcode from the App Store (https://apps.apple.com/app/xcode/id497799835), then `xcode-select --install`",
        )),
    }
}

pub(crate) const XCODE: Check = Check {
    name: "xcode",
    of: Of::Phone(Phone::Ios),
    instead: "xcode-select -p && xcrun --sdk iphoneos --show-sdk-version",
    why: "frost export ios builds and signs an app with Xcode's tools (xcrun, the iOS SDKs), which must be the ones chosen with xcode-select: the command line tools alone have no iOS SDK. Xcode asks once that its license be accepted; until then every tool refuses.",
    run: |env, _| {
        if env.os != "macos" {
            return skip("not macOS: iOS apps are built on a Mac");
        }
        let developer = match developer(env) {
            Ok(developer) => developer,
            Err(line) => return line,
        };
        let xcode_app = env.apps.iter().map(|apps| apps.join("Xcode.app")).find(|app| app.is_dir());
        if developer.to_string_lossy().contains("CommandLineTools") {
            return match xcode_app {
                Some(app) => fix(
                    "the command line tools are chosen, not Xcode's: they have no iOS SDK",
                    format!("sudo xcode-select -s \"{}/Contents/Developer\"", slashed(&app)),
                ),
                None => fix(
                    "only the command line tools, no Xcode: iOS apps need Xcode",
                    "install Xcode from the App Store: https://apps.apple.com/app/xcode/id497799835",
                ),
            };
        }
        let version = developer.parent().and_then(|contents| plist_string(env, &contents.join("version.plist"), "CFBundleShortVersionString"));
        let version = version.map_or_else(|| "Xcode".to_owned(), |version| format!("Xcode {version}"));
        match env.run("xcrun", &["--sdk", "iphoneos", "--show-sdk-version"]) {
            super::env::Ran::Done { ok: true, out, .. } => {
                let sdk = out.trim();
                let said = format!("{version} at {}, iOS SDK {sdk}", slashed(&developer));
                // iOS 27 refuses an app built with an SDK of 27 or later that does not adopt
                // the scene life cycle.
                if major(sdk) >= 27 && !crate::export::scenes_adopted() {
                    return warn(
                        format!("{said}: iOS 27 refuses an app built with it that has no UIScene life cycle, and this frost's apps have none; iOS 26 plays them"),
                        Some("export with an iOS SDK older than 27 (another Xcode chosen with xcode-select), or play on an iOS 26 simulator (FROST_IOS_RUNTIME=iOS-26-5 for the phone tests)".to_owned()),
                    );
                }
                ok(said)
            }
            super::env::Ran::Done { err, .. } if err.contains("license") => {
                fix(format!("{version}'s license is not accepted: its tools refuse"), "sudo xcodebuild -license accept")
            }
            super::env::Ran::Late => skip("xcrun did not answer in time"),
            _ => fix(format!("{version} has no iOS SDK"), "xcodebuild -downloadPlatform iOS"),
        }
    },
};

pub(crate) const SIMULATORS: Check = Check {
    name: "simulators",
    of: Of::Phone(Phone::Ios),
    instead: "xcrun simctl list runtimes",
    why: "frost export ios --play plays the app in an iOS simulator when no iPhone is named: that needs a simulator runtime (Xcode downloads one per iOS) and a simulator made with it. The doctor lists them and boots none.",
    run: |env, _| {
        if env.os != "macos" {
            return skip("not macOS: iOS simulators run on a Mac");
        }
        let text = match env.run("xcrun", &["simctl", "list", "-j", "runtimes", "devices", "available"]) {
            super::env::Ran::Done { ok: true, out, .. } => out,
            super::env::Ran::Late => return skip("simctl did not answer in time"),
            _ => return skip("xcrun simctl did not answer (see xcode)"),
        };
        let Ok(listed) = serde_json::from_str::<serde_json::Value>(&text) else {
            return skip("simctl's list could not be read");
        };
        let runtimes: Vec<String> = listed["runtimes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|runtime| runtime["isAvailable"].as_bool() != Some(false))
            .filter_map(|runtime| runtime["name"].as_str())
            .filter(|name| name.starts_with("iOS"))
            .map(str::to_owned)
            .collect();
        let devices: Vec<&serde_json::Value> = listed["devices"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(runtime, _)| runtime.contains("iOS"))
            .flat_map(|(_, devices)| devices.as_array().into_iter().flatten())
            .filter(|device| device["isAvailable"].as_bool() != Some(false))
            .collect();
        let booted = devices.iter().filter(|device| device["state"] == "Booted").count();
        match (runtimes.is_empty(), devices.is_empty()) {
            (true, _) => fix("no iOS simulator runtime", "xcodebuild -downloadPlatform iOS"),
            (false, true) => fix(
                format!("{}, but no simulator made", runtimes.join(", ")),
                "Xcode > Window > Devices and Simulators > Simulators > +",
            ),
            (false, false) => ok(format!(
                "{} runtime{}; {} simulators, {booted} booted",
                runtimes.join(", "),
                if runtimes.len() == 1 { "" } else { "s" },
                devices.len()
            )),
        }
    },
};

pub(crate) const SIGNING: Check = Check {
    name: "signing",
    of: Of::Phone(Phone::Ios),
    instead: "security find-identity -v -p codesigning",
    why: "An app for an iPhone (frost export ios --device) is signed with a code signing identity in the keychain, which Xcode makes for an Apple ID (a free one signs for your own phones). The simulator needs none. The doctor says only whether one exists and how many: it never prints which.",
    run: |env, _| {
        if env.os != "macos" {
            return skip("not macOS: iOS apps are signed on a Mac");
        }
        let said = match env.run("security", &["find-identity", "-v", "-p", "codesigning"]) {
            super::env::Ran::Done { ok: true, out, .. } => out,
            _ => return skip("the keychain did not answer"),
        };
        // The last line counts them; the lines before it name them, which are not shown.
        let count = said
            .lines()
            .rev()
            .find_map(|line| line.trim().strip_suffix("valid identities found").or_else(|| line.trim().strip_suffix("valid identity found")))
            .and_then(|count| count.trim().parse::<usize>().ok())
            .unwrap_or(0);
        match count {
            0 => warn(
                "no code signing identity: the simulator plays, an iPhone needs one",
                Some("Xcode > Settings > Accounts: add an Apple ID (a free one signs for your own phone)".to_owned()),
            ),
            1 => ok("a code signing identity is in the keychain (which is not shown)"),
            n => ok(format!("{n} code signing identities are in the keychain (which are not shown)")),
        }
    },
};

/// The Android SDK's folder, looked for as `frost export android` looks.
pub(crate) fn android_sdk(env: &Env) -> Option<PathBuf> {
    crate::export::sdk_folder_in(|name| env.folder(name), env.home())
}

/// How to install a part of the Android SDK: its sdkmanager, when the SDK has one.
fn sdkmanager(sdk: &Path, package: &str, studio: &str) -> String {
    let manager = sdk.join("cmdline-tools/latest/bin/sdkmanager");
    match manager.is_file() {
        true => format!("\"{}\" \"{package}\"", slashed(&manager)),
        false => format!("Android Studio > Settings > SDK Manager > SDK Tools: {studio}"),
    }
}

pub(crate) const ANDROID_SDK: Check = Check {
    name: "android-sdk",
    of: Of::Phone(Phone::Android),
    instead: "ls \"$ANDROID_HOME\"",
    why: "frost export android makes an apk with the Android SDK's build-tools (aapt2, zipalign, apksigner) and a platform's android.jar, Android 16's (API 36) or a later one's, since the apk targets Android 16 as Google Play asks. The SDK is found at ANDROID_HOME, ANDROID_SDK_ROOT, ~/Library/Android/sdk or ~/Android/Sdk, as Android Studio installs it.",
    run: |env, _| {
        let Some(sdk) = android_sdk(env) else {
            return fix(
                "no Android SDK (ANDROID_HOME, ANDROID_SDK_ROOT, ~/Library/Android/sdk, ~/Android/Sdk)",
                "install Android Studio (https://developer.android.com/studio), whose SDK Manager installs the rest; or set ANDROID_HOME",
            );
        };
        let tools = crate::export::newest(&sdk.join("build-tools"), |folder| folder.join("aapt2").is_file());
        let platform = crate::export::newest(&sdk.join("platforms"), |folder| folder.join("android.jar").is_file());
        let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // `android-36`, `android-37.0`: the first number is the API level.
        let api = |name: &str| name.split(|letter: char| !letter.is_ascii_digit()).find_map(|part| part.parse::<u32>().ok()).unwrap_or(0);
        match (tools, platform) {
            // The apk targets Android 16 (Google Play's rule) and is linked against a
            // platform at least that new.
            (Some(_), Some(platform)) if api(&name(&platform)) < crate::export::ANDROID_TARGET_API => fix(
                format!("the SDK at {} has no platform newer than {}, and the apk targets Android 16 (API 36)", slashed(&sdk), name(&platform)),
                sdkmanager(&sdk, "platforms;android-36", "SDK Platforms: Android 16"),
            ),
            (Some(tools), Some(platform)) => {
                ok(format!("SDK at {}: build-tools {}, {}", slashed(&sdk), name(&tools), name(&platform)))
            }
            (None, _) => fix(
                format!("the SDK at {} has no build-tools with aapt2", slashed(&sdk)),
                sdkmanager(&sdk, "build-tools;36.0.0", "Android SDK Build-Tools"),
            ),
            (_, None) => fix(
                format!("the SDK at {} has no platform (android.jar)", slashed(&sdk)),
                sdkmanager(&sdk, "platforms;android-36", "SDK Platforms: Android 16"),
            ),
        }
    },
};

/// `adb`: the SDK's, else one on `PATH`.
fn adb(env: &Env) -> Option<PathBuf> {
    let sdk = android_sdk(env).map(|sdk| sdk.join("platform-tools/adb")).filter(|adb| adb.is_file());
    sdk.or_else(|| env.find("adb"))
}

pub(crate) const ADB: Check = Check {
    name: "adb",
    of: Of::Phone(Phone::Android),
    instead: "adb version",
    why: "adb is how frost talks to an Android phone or emulator: frost devices lists them, frost export android --play installs and starts the game and follows its log. It is the SDK's platform-tools/adb, else one on PATH. `adb version` is asked, which starts no server.",
    run: |env, _| {
        let Some(adb) = adb(env) else {
            return fix(
                "no adb: frost devices and --play talk to phones with it",
                "Android Studio > SDK Manager > SDK Tools: Android SDK Platform-Tools (or `brew install --cask android-platform-tools`)",
            );
        };
        let said = env.run_at(&adb, &["version"]);
        let version = said
            .said()
            .and_then(|said| said.lines().find_map(|line| line.trim().strip_prefix("Version ")).map(str::to_owned));
        ok(format!("adb {} at {}", version.unwrap_or_default(), slashed(&adb)).replace("adb  at", "adb at"))
    },
};

pub(crate) const NDK: Check = Check {
    name: "ndk",
    of: Of::Phone(Phone::Android),
    instead: "ls \"$ANDROID_HOME/ndk\"",
    why: "The Android player is built from the engine's source with the NDK's compilers (the C and C++ of Luau, Box2D and Jolt), the newest NDK in the SDK's ndk/ folder unless ANDROID_NDK_HOME names one. Its linker is told to align the player for 16 KB memory pages, which NDK r28 and later do by default; the export reads the library and refuses one that is not (E0553).",
    run: |env, _| {
        let sdk = android_sdk(env);
        let named = env.folder("ANDROID_NDK_HOME").filter(|folder| folder.is_dir());
        let ndk = named.or_else(|| crate::export::newest(&sdk.as_ref()?.join("ndk"), |folder| folder.join("toolchains").is_dir()));
        let Some(ndk) = ndk else {
            return match &sdk {
                Some(sdk) => fix(
                    "no NDK: frost export android builds the player with it",
                    sdkmanager(sdk, "ndk;27.2.12479018", "NDK (Side by side)"),
                ),
                None => fix("no NDK (and no SDK: see android-sdk)", "install Android Studio, then its SDK Manager's NDK (Side by side)"),
            };
        };
        let version = std::fs::read_to_string(ndk.join("source.properties")).ok().and_then(|text| {
            text.lines().find_map(|line| Some(line.split_once('=').filter(|(key, _)| key.trim() == "Pkg.Revision")?.1.trim().to_owned()))
        });
        let hosts = ["darwin-x86_64", "linux-x86_64", "windows-x86_64"];
        let compilers = hosts.iter().any(|host| ndk.join("toolchains/llvm/prebuilt").join(host).join("bin").is_dir());
        match compilers {
            true => ok(format!("NDK {} at {}", version.unwrap_or_default(), slashed(&ndk)).replace("NDK  at", "NDK at")),
            false => fix(format!("the NDK at {} has no compilers for this system", slashed(&ndk)), "install the NDK again from the SDK Manager"),
        }
    },
};

pub(crate) const JAVA: Check = Check {
    name: "java",
    of: Of::Phone(Phone::Android),
    instead: "java -version",
    why: "frost export android signs the apk with Java's keytool, from the first JDK of: JAVA_HOME; what /usr/libexec/java_home says (macOS); Android Studio's own (Android Studio.app/Contents/jbr/Contents/Home); Homebrew's openjdk kegs (/opt/homebrew/opt/openjdk*, /usr/local/opt/openjdk*, under HOMEBREW_PREFIX too; keg-only, so on no PATH), the newest of 17 or later first; and the JDK whose keytool is on PATH. A JDK is a folder with bin/keytool and a release file: on a Mac /usr/bin/keytool and /usr/bin/java are only stubs, which find nothing. The export looks before it builds the player, and stops at once without one. Android's Gradle builds want Java 17 or later.",
    run: |env, _| {
        let java_home = || match env.os {
            "macos" => env.run_at(&env.java_home, &[]).said().map(PathBuf::from),
            _ => None,
        };
        let found = crate::export::java_in(|name| env.folder(name), java_home, &env.apps, &env.brew, env.find("keytool"));
        let Some((home, how)) = found else {
            return fix(
                "no Java: frost export android signs the apk with Java's keytool (/usr/bin's on a Mac is a stub)",
                "brew install openjdk@21, or set JAVA_HOME to a JDK 17 or later",
            );
        };
        let version = crate::export::java_version(&home).unwrap_or_default();
        let said = format!("Java {version} at {} ({how})", slashed(&home)).replace("Java  at", "Java at");
        match major(&version) {
            0 | 17.. => ok(said),
            _ => warn(format!("{said}: older than 17, which Gradle builds want"), Some("brew install openjdk@21, or install a JDK 17 or later: https://adoptium.net".to_owned())),
        }
    },
};

/// Where the emulators made are kept.
fn avd_folder(env: &Env) -> Option<PathBuf> {
    env.folder("ANDROID_AVD_HOME")
        .or_else(|| env.folder("ANDROID_USER_HOME").map(|home| home.join("avd")))
        .or_else(|| env.home().map(|home| home.join(".android/avd")))
}

pub(crate) const EMULATORS: Check = Check {
    name: "emulators",
    of: Of::Phone(Phone::Android),
    instead: "emulator -list-avds",
    why: "frost export android --play starts an emulator made in Android Studio's Device Manager (an AVD) when no phone is connected. The doctor reads which are made from their folder (ANDROID_AVD_HOME, else ~/.android/avd) and starts none.",
    run: |env, _| {
        let made: Vec<String> = avd_folder(env)
            .and_then(|folder| std::fs::read_dir(folder).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().to_string_lossy().strip_suffix(".ini").map(str::to_owned))
            .collect();
        let program = android_sdk(env).map(|sdk| sdk.join("emulator/emulator")).is_some_and(|emulator| emulator.is_file());
        match (made.is_empty(), program) {
            (false, true) => {
                let mut made = made;
                made.sort();
                ok(format!("{} made: {}", made.len(), made.join(", ")))
            }
            (false, false) => warn(
                format!("{} made, but the SDK has no emulator program", made.len()),
                Some("Android Studio > SDK Manager > SDK Tools: Android Emulator".to_owned()),
            ),
            (true, _) => warn(
                "no emulator made: a phone plays instead",
                Some("Android Studio > Device Manager > Create Virtual Device".to_owned()),
            ),
        }
    },
};

/// Whether adb's server is listening, asked by connecting and saying nothing.
fn adb_server(env: &Env) -> bool {
    let port = env
        .var("ANDROID_ADB_SERVER_PORT")
        .and_then(|port| port.to_str()?.parse::<u16>().ok())
        .unwrap_or(5037);
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    std::net::TcpStream::connect_timeout(&address, Duration::from_millis(150)).is_ok()
}

pub(crate) const DEVICES: Check = Check {
    name: "devices",
    of: Of::Phone(Phone::Android),
    instead: "frost devices",
    why: "How many Android phones and emulators adb sees, as frost devices lists them. adb is asked only when its server already runs: asking it otherwise starts one, and the doctor starts nothing. A phone listed as unauthorized waits for you to allow USB debugging on it.",
    run: |env, _| {
        let Some(adb) = adb(env) else { return skip("no adb (see adb)") };
        if !adb_server(env) {
            return skip("adb's server is not running, and the doctor does not start it: `frost devices` lists phones");
        }
        let listed = match env.run_at(&adb, &["devices", "-l"]) {
            super::env::Ran::Done { ok: true, out, .. } => crate::devices::listed(&out),
            _ => return skip("adb did not answer"),
        };
        let ready = listed.iter().filter(|device| device.state == crate::devices::State::Ready).count();
        let waiting = listed.iter().filter(|device| device.state == crate::devices::State::Unauthorized).count();
        match (listed.len(), waiting) {
            (0, _) => ok("none connected (`frost devices --pair` pairs a phone over Wi-Fi)"),
            (n, 0) => ok(format!("{n} connected, {ready} ready (frost devices names them)")),
            (n, waiting) => warn(
                format!("{n} connected, {waiting} waiting for you to allow USB debugging"),
                Some("on the phone: tap Allow on \"Allow USB debugging?\"".to_owned()),
            ),
        }
    },
};

/// Free space where `folder` is (or its nearest folder that is), in bytes, and the
/// disk's mount point, as `df` says.
fn free(env: &Env, folder: &Path) -> Option<(u64, String)> {
    let existing = folder.ancestors().find(|folder| folder.is_dir())?;
    let said = env.run("df", &["-kP", &existing.to_string_lossy()]);
    let line = said.said()?.lines().nth(1)?.to_owned();
    let words: Vec<&str> = line.split_whitespace().collect();
    let available: u64 = words.get(3)?.parse().ok()?;
    Some((available * 1024, words.last()?.to_string()))
}

/// What a folder holds, in bytes, read until `until`: with `false` when it was cut short.
fn size(folder: &Path, until: Instant) -> (u64, bool) {
    let mut total = 0;
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        if Instant::now() > until {
            return (total, false);
        }
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => waiting.push(entry.path()),
                Ok(kind) if kind.is_file() => total += entry.metadata().map_or(0, |meta| meta.len()),
                _ => {}
            }
        }
    }
    (total, true)
}

/// Bytes in words.
pub(crate) fn bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    match bytes as f64 {
        n if n >= 10.0 * GB => format!("{:.0} GB", n / GB),
        n if n >= 0.1 * GB => format!("{:.1} GB", n / GB),
        n if n >= 1024.0 * 1024.0 => format!("{:.0} MB", n / 1024.0 / 1024.0),
        n => format!("{:.0} KB", n / 1024.0),
    }
}

/// Under this, the disk is said to be nearly full.
const LOW: u64 = 10 * 1024 * 1024 * 1024;

pub(crate) const DISK: Check = Check {
    name: "disk",
    of: Of::Machine,
    instead: "df -h",
    why: "The cook cache keeps every cooked picture and model (FROST_CACHE, else the system's folder for caches, in coldwave/cooked); a frost built from a checkout builds players into its target folder (CARGO_TARGET_DIR, else the checkout's target/). A disk under about 10 GB free makes builds and exports fail in ways that do not say so. Over 20 GB the cache lets go of what was used longest ago, but of nothing read within a day, or left unread for less long than it had been read: a large game worked on daily is never cooked again for it. It is made again when it is needed, so emptying it is safe. Its size is counted for as long as the doctor has, and says \"at least\" when it was cut short.",
    run: |env, _| {
        let off = env.var("FROST_CACHE").is_some_and(|cache| cache == "off");
        let cache = (!off).then(|| frost_assets::Cache::folder_for(env.os, |name| env.folder(name))).flatten();
        let target = env.folder("CARGO_TARGET_DIR").or_else(|| env.checkout.as_ref().map(|root| root.join("target")));
        let until = Instant::now() + env.patience / 2;
        let held = cache.as_ref().filter(|cache| cache.is_dir()).map(|cache| size(cache, until));
        let cache_said = match (&cache, held) {
            (None, _) => "the cook cache is off".to_owned(),
            (Some(cache), None) => format!("cook cache empty ({})", slashed(cache)),
            (Some(cache), Some((bytes, whole))) => format!(
                "cook cache {}{} (over {} it lets go what was used longest ago) at {}",
                if whole { "" } else { "at least " },
                self::bytes(bytes),
                self::bytes(frost_assets::CACHE_LIMIT),
                slashed(cache)
            ),
        };
        let at = cache.clone().or_else(|| target.clone()).or_else(|| env.home()).unwrap_or_else(|| env.here.clone());
        let Some((room, mount)) = free(env, &at) else {
            return ok(format!("{cache_said} (free space not read: no df)"));
        };
        let mut said = format!("{} free on {mount}; {cache_said}", bytes(room));
        let mut lowest = room;
        if let Some((target_room, target_mount)) = target.as_ref().and_then(|target| free(env, target)).filter(|(_, other)| *other != mount) {
            said.push_str(&format!("; {} free on {target_mount} (players' target)", bytes(target_room)));
            lowest = lowest.min(target_room);
        }
        match lowest < LOW {
            false => ok(said),
            true => warn(
                format!("{said}: under 10 GB, builds and exports may fail"),
                Some(match &cache {
                    Some(cache) => format!("free space; the cook cache is made again when needed: rm -rf \"{}\"", slashed(cache)),
                    None => "free space on this disk".to_owned(),
                }),
            ),
        }
    },
};

pub(crate) const AGENTS: Check = Check {
    name: "agents",
    of: Of::Machine,
    instead: "claude --version; codex --version",
    why: "Which agent harnesses are here, for reference: Claude Code (claude) and Codex (codex) on PATH, with their versions. A game's .mcp.json and skills are what an agent needs of the game (see mcp, skills); nothing here is required.",
    run: |env, _| {
        let mut found = Vec::new();
        for (name, program) in [("Claude Code", "claude"), ("Codex", "codex")] {
            if env.find(program).is_none() {
                continue;
            }
            let said = env.run(program, &["--version"]);
            let version = said.said().and_then(|said| {
                said.split_whitespace().find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit())).map(str::to_owned)
            });
            found.push(format!("{name} {}", version.unwrap_or_default()).trim().to_owned());
        }
        match found.is_empty() {
            true => skip("no Claude Code (claude) or Codex (codex) on PATH: report only"),
            false => ok(format!("{} (report only)", found.join(", "))),
        }
    },
};
