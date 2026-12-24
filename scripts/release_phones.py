"""What `scripts/release` does for phones, kept out of that file for its length: the
players for the iPhone simulator, an iPhone and Android, each with every part of the engine
and again with 3D physics, built as `frost export ios|android` builds one from a checkout
(the `ship` profile, the symbol table kept for the export to write the dSYM or the symbols
zip and strip the player, Android's library linked for 16 KB pages), so a download exports
to a phone with no checkout and no Rust; and the proof that it does, the iPhone app played
on a simulator before the release is cut. `kit` is
`scripts/release` itself: its `say`, `run`, `given_away`, `nameless`, `ROOT`, `PARTS`."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import threading
from pathlib import Path

IOS_SIM, IOS, ANDROID = "aarch64-apple-ios-sim", "aarch64-apple-ios", "aarch64-linux-android"
# A phone plays over the network (a desktop's player adds `net` only when a game asks) and
# reads gamepads, so its player has these beside every part a desktop's has.
PHONE = "wgpu,audio,net,relayed,pads"


def players(parts):
    """The phone players for the engine's `parts`: name, features, target, as `PLAYERS` in
    scripts/release lists the others."""
    parts3d = parts.replace("physics", "physics3d,nav3d")
    listed = []
    for name, target in (("ios-sim", IOS_SIM), ("ios", IOS), ("android", ANDROID)):
        listed.append((name, f"{PHONE},{parts}", target))
        listed.append((f"{name}3d", f"{PHONE},{parts3d}", target))
    return listed


def mobile_rs(kit):
    return (kit.ROOT / "crates/frost_cli/src/export/mobile.rs").read_text()


def linking(kit):
    """How `frost export android` links the player (`PLAYER_LINKING` in mobile.rs), read
    from there so the two cannot differ."""
    found = re.search(r'const PLAYER_LINKING: &str = "([^"]+)";', mobile_rs(kit))
    if not found:
        sys.exit("scripts/release: PLAYER_LINKING is no longer in crates/frost_cli/src/export/mobile.rs")
    return found.group(1)


def android_api(kit):
    found = re.search(r"const ANDROID_API: u32 = (\d+);", mobile_rs(kit))
    if not found:
        sys.exit("scripts/release: ANDROID_API is no longer in crates/frost_cli/src/export/mobile.rs")
    return found.group(1)


def ios_version(kit):
    """The oldest iOS an app runs on (`IOS_VERSION` in frost_script), which `frost export
    ios` builds the player for with IPHONEOS_DEPLOYMENT_TARGET."""
    found = re.search(r'const IOS_VERSION: &str = "([^"]+)";', (kit.ROOT / "crates/frost_script/src/lib.rs").read_text())
    if not found:
        sys.exit("scripts/release: IOS_VERSION is no longer in crates/frost_script/src/lib.rs")
    return found.group(1)


def sdk():
    """The Android SDK's folder, looked for where `frost export android` looks."""
    for name in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        if os.environ.get(name) and Path(os.environ[name]).is_dir():
            return Path(os.environ[name])
    for folder in (Path.home() / "Library/Android/sdk", Path.home() / "Android/Sdk"):
        if folder.is_dir():
            return folder
    return None


def ndk_bin():
    named = os.environ.get("ANDROID_NDK_HOME")
    ndk = Path(named) if named and Path(named).is_dir() else None
    if ndk is None and sdk() and (sdk() / "ndk").is_dir():
        found = sorted(f for f in (sdk() / "ndk").iterdir() if (f / "toolchains").is_dir())
        ndk = found[-1] if found else None
    if ndk is None:
        return None
    bins = [ndk / "toolchains/llvm/prebuilt" / host / "bin" for host in ("darwin-x86_64", "linux-x86_64")]
    return next((b for b in bins if b.is_dir()), None)


def missing():
    """What the machine lacks to build the phone players, or None."""
    installed = subprocess.run(["rustup", "target", "list", "--installed"], capture_output=True, text=True).stdout
    for target in (IOS_SIM, IOS, ANDROID):
        if target not in installed.split():
            return f"the Rust target {target} (rustup target add {target})"
    if not shutil.which("xcrun"):
        return "Xcode"
    if ndk_bin() is None:
        return "the Android NDK (Android Studio > SDK Manager > SDK Tools > NDK)"
    return None


def build(kit, folder, target_dir):
    """Builds each phone player into `folder` (the download's players/) and lists it in its
    source.txt."""
    lines = (folder / "source.txt").read_text().splitlines()
    for name, features, target in players(kit.PARTS):
        kit.say(f"building the {name} player ({features})")
        built = target_dir / "players" / f"release-{kit.built_in(name)}"
        env = {**kit.given_away(), "CARGO_PROFILE_SHIP_STRIP": "debuginfo"}
        if target == ANDROID:
            bin, api = ndk_bin(), android_api(kit)
            clang = str(bin / f"aarch64-linux-android{api}-clang")
            env.update({"CC_aarch64_linux_android": clang, "CXX_aarch64_linux_android": clang + "++",
                        "AR_aarch64_linux_android": str(bin / "llvm-ar"),
                        "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER": clang,
                        "CXXSTDLIB_aarch64_linux_android": "c++_static"})
            # RUSTFLAGS, which takes the paths out, wins over a target's own flags: the
            # linking goes with it.
            env["RUSTFLAGS"] = f"{env['RUSTFLAGS']} {linking(kit)}"
            args = ["cargo", "rustc", "-q", "-p", "frost_player", "--lib", "--crate-type", "cdylib"]
            file = "libfrost_player.so"
        else:
            env["IPHONEOS_DEPLOYMENT_TARGET"] = ios_version(kit)
            args, file = ["cargo", "build", "-q", "-p", "frost_player"], "frost_player"
        args += ["--profile", kit.profile(features), "--target-dir", str(built), "--locked", "--no-default-features"]
        args += ["--features", features, "--target", target]
        kit.run(args, cwd=kit.ROOT, env=env)
        made = built / target / kit.profile(features) / file
        kit.nameless([made])
        (folder / name).mkdir(parents=True)
        shutil.copy2(made, folder / name / file)
        lines.append(f"{name} {features}")
    (folder / "source.txt").write_text("\n".join(lines) + "\n")


def prove(kit, frost, game, three, scratch, env):
    """Exports a 2D game and a 3D one to the iPhone simulator and to Android from the
    unpacked download, and requires that each took a player that came with it."""
    keep = ("ANDROID_HOME", "ANDROID_SDK_ROOT", "ANDROID_NDK_HOME", "JAVA_HOME", "DEVELOPER_DIR")
    env = {**env, **{name: os.environ[name] for name in keep if name in os.environ}}
    if "ANDROID_HOME" not in env and sdk():
        env["ANDROID_HOME"] = str(sdk())
    # GameActivity's Java parts are not in the download: a stranger's first Android export
    # fetches them once into frost's cache (`--fetch`, E0556). A proof fetches nothing: it
    # takes this machine's copies, each held to its SHA-256 in the lock, or says it could not.
    unheld = game_activity(kit, Path(env["FROST_CACHE"]))
    targets = ("ios",) if unheld else ("ios", "android")
    for project, label in ((game, "a 2D game"), (three, "a 3D game")):
        for target in targets:
            out = scratch / f"out-phone-{project.parent.name}-{target}"
            done = subprocess.run([frost, "export", target, "--verbose", str(project), "--out", str(out)],
                                  capture_output=True, text=True, env=env, cwd=scratch)
            if done.returncode != 0 or "that came with frost" not in done.stderr or "Java libraries into frost's cache" in done.stderr:
                sys.exit(f"scripts/release: exporting {label} to {target}:\n{done.stdout}{done.stderr}")
    kit.say(f"  proved phones: a 2D and a 3D game exported to the iPhone simulator{'' if unheld else ' and to Android'} "
            "with the players that came with frost, nothing built" + ("" if unheld else
            ", GameActivity's Java libraries from this machine's frost cache (held to the lock), nothing fetched"))
    if unheld:
        kit.say(f"  NOT PROVED: a game exported to Android from the download: {unheld}, and a proof fetches nothing "
                "(`frost export android --fetch` of any game fills it once)")
    played_on_ios(kit, frost, game, scratch / f"out-phone-{game.parent.name}-ios", scratch, env)
    kit.say("  NOT run here: the Android apps and the 3D game on a phone (frost_cli's mobile tests play them)")


def game_activity(kit, cache):
    """Gives the frost cache `cache` (a proof's, empty) the GameActivity libraries this
    machine's frost keeps (FROST_CACHE, or the system's folder for caches, as frost finds it:
    gameactivity/artifacts), each copied only when its SHA-256 is its line's in
    export/game_activity.lock, as `frost export android` holds them. Returns None, or why not
    every one could be."""
    lock = (kit.ROOT / "crates/frost_cli/src/export/game_activity.lock").read_text()
    chosen = os.environ.get("FROST_CACHE")
    if chosen == "off":
        return "this machine's FROST_CACHE is off, so frost keeps no copy of GameActivity's Java libraries"
    mine = Path(chosen) if chosen else Path.home() / "Library/Caches/coldwave/cooked"
    held, to = mine / "gameactivity" / "artifacts", cache / "gameactivity" / "artifacts"
    lacking = []
    for line in lock.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        # `androidx.core:core:1.13.1 aar SHA256 Apache-2.0`, kept as androidx.core__core-1.13.1.aar
        coordinate, kind, sha = line.split()[:3]
        group, name, version = coordinate.split(":")
        file = held / f"{group}__{name}-{version}.{kind}"
        if not file.is_file() or hashlib.sha256(file.read_bytes()).hexdigest() != sha:
            lacking.append(file.name)
            continue
        to.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(file, to / file.name)
    if lacking:
        shown = str(held).replace(str(Path.home()), "~", 1)
        return f"{len(lacking)} of GameActivity's Java libraries are not in this machine's frost cache ({shown}) as the lock has them"
    return None


HELD = 60


def newest_runtime():
    """The newest iOS simulator runtime here and an iPhone it makes, as `simctl` lists them,
    or None."""
    said = subprocess.run(["xcrun", "simctl", "list", "runtimes", "-j"], capture_output=True, text=True)
    try:
        runtimes = json.loads(said.stdout)["runtimes"]
    except (ValueError, KeyError):
        return None
    found = []
    for runtime in runtimes:
        phones = [kind["identifier"] for kind in runtime.get("supportedDeviceTypes", [])
                  if kind.get("productFamily") == "iPhone"]
        if runtime.get("platform") == "iOS" and runtime.get("isAvailable") and phones:
            version = [int(part) for part in runtime["version"].split(".") if part.isdigit()]
            found.append((version, runtime["identifier"], runtime["name"], phones[-1]))
    return max(found)[1:] if found else None


def played_on_ios(kit, frost, project, out, scratch, env):
    """The 2D game's app, as the download exported it, played on a simulator of the newest
    iOS here and held at step HELD: its checksum must be the released `frost run`'s, or the
    release stops with what the simulator logged (two releases were cut with an app
    iOS 27 refused)."""
    picked = newest_runtime()
    if picked is None:
        sys.exit("scripts/release: no iOS simulator runtime is installed, so the iPhone app cannot be "
                 "played before the release is cut: Xcode > Settings > Components")
    runtime, name, phone = picked
    ran = subprocess.run([frost, "run", "--headless", "--steps", str(HELD), str(project)],
                         capture_output=True, text=True, env=env, cwd=scratch)
    wanted = next((line.split(": ", 1)[1] for line in ran.stdout.splitlines()
                   if line.startswith("world checksum: ")), None)
    if wanted is None:
        sys.exit(f"scripts/release: frost run of {project} said no checksum:\n{ran.stdout}{ran.stderr}")
    app = next(out.glob("*.app"))
    plist = subprocess.run(["/usr/libexec/PlistBuddy", "-c", "Print CFBundleIdentifier", str(app / "Info.plist")],
                           capture_output=True, text=True)
    bundle = plist.stdout.strip()
    made = subprocess.run(["xcrun", "simctl", "create", f"frost-release-{os.getpid()}", phone, runtime],
                          capture_output=True, text=True)
    if made.returncode != 0:
        sys.exit(f"scripts/release: a simulator of {name} could not be made: {made.stderr}")
    udid = made.stdout.strip()
    try:
        kit.run(["xcrun", "simctl", "bootstatus", udid, "-b"])
        kit.run(["xcrun", "simctl", "install", udid, str(app)])
        held = launched(udid, bundle)
        if held != f"frost_player: holding at step {HELD} checksum {wanted}":
            logged = subprocess.run(
                ["xcrun", "simctl", "spawn", udid, "log", "show", "--last", "3m", "--style", "compact",
                 "--predicate", f'process == "{app.stem}" AND messageType == error'],
                capture_output=True, text=True).stdout
            errors = "\n".join(line for line in logged.splitlines() if line.split()[2:3] == ["E"]) or "nothing"
            sys.exit(f"scripts/release: {app.name} on {name} said {held or 'nothing'!r}, where frost run's "
                     f"step {HELD} is {wanted}; the simulator logged as errors:\n{errors}")
    finally:
        subprocess.run(["xcrun", "simctl", "shutdown", udid], capture_output=True)
        subprocess.run(["xcrun", "simctl", "delete", udid], capture_output=True)
    kit.say(f"  proved the iPhone app: {app.name} played on {name}, held at step {HELD} with frost run's "
            f"checksum {wanted}")


def launched(udid, bundle):
    """Launches the app held at step HELD and returns its `holding` line, or None after two
    minutes."""
    launch = subprocess.Popen(["xcrun", "simctl", "launch", "--console-pty", "--terminate-running-process",
                               udid, bundle, "--hold", str(HELD)],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    timer = threading.Timer(120, launch.kill)
    timer.start()
    try:
        for line in launch.stdout:
            if line.startswith("frost_player: holding at step"):
                return line.strip()
        return None
    finally:
        timer.cancel()
        launch.kill()
        launch.wait()
