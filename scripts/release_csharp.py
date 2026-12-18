"""What `scripts/release` does for the download with C# alone, kept out of that file for its
length: the packages of .NET's for browsers it carries; where the .NET SDK is; wasm2c, built from WABT's source for `fusion/wasm2c`; and
the proof that a game Fusion has whole exports from the download as machine code
(docs/fusion-native.md). `kit` is `scripts/release` itself: its `say`, `run`, `given_away`
and `nameless`."""
import hashlib
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path
from xml.sax.saxutils import quoteattr

# What .NET publishes a game's C# for a browser with, and no SDK carries whole: copied into
# the download with C#, as packages, from the folder FROST_CSHARP_WEB_PACKAGES names.
WEB_PACKAGES = ("microsoft.net.sdk.webassembly.pack", "microsoft.netcore.app.runtime.mono.browser-wasm",
                "microsoft.net.illink.tasks")
# WABT's source, of which `wasm2c` is built for the download with C# (`fusion/wasm2c`): the
# version `frost export` holds it to (`WASM2C` in frost_script's csharp/machine.rs), and the
# sum of wabt-VERSION.tar.xz as its release publishes it. The release's own macOS program
# is not shipped: it wants an OpenSSL from Homebrew.
WABT = ("1.0.42", "a76cda3c174a43097863a07fc0b0c202f770f53e21806ea2636f167d1ffb1e30")

# What the download with C#'s README says of it, after what it says of .NET.
README = """
`FROST_FUSION_NATIVE=1 frost export desktop` (or `[csharp] fusion = "native"` in game.toml)
of a game whose C# is all marked `[FusionCompile]` ships no .NET: the game's code is
compiled to machine code, with `fusion/wasm2c` here and the C compiler of this machine (on
macOS, Xcode's command line tools: `xcode-select --install`). With no C compiler the export
says so in one line and compiles the game with .NET as above. Without the switch .NET
compiles it: that way is faster on a cheap step over many things today (csharp.md).
"""


def wabt_source():
    """The archive FROST_WABT names, WABT's source of the version in `WABT`; ends the
    script when it names none, or one with another sum."""
    version, wanted = WABT
    named = os.environ.get("FROST_WABT")
    where = (f"https://github.com/WebAssembly/wabt/releases/download/{version}/wabt-{version}.tar.xz "
             f"(7,568,944 bytes, sha256 {wanted})")
    if not named or not Path(named).is_file():
        said = f"FROST_WABT is {named}, which is no file" if named else "FROST_WABT is not set"
        sys.exit(f"scripts/release: {said}. The download with C# carries wasm2c, which this script builds from "
                 f"the source archive of the official WebAssembly/wabt release {version}: download {where} and set "
                 f"FROST_WABT to the path of that file (export FROST_WABT=/path/to/wabt-{version}.tar.xz).")
    sum_of = hashlib.sha256(Path(named).read_bytes()).hexdigest()
    if sum_of != wanted:
        sys.exit(f"scripts/release: {named} has the sha256 {sum_of}, and WABT {version}'s source is {where}")
    if not shutil.which("cmake"):
        sys.exit("scripts/release: cmake is not on PATH, and wasm2c is built with it.")
    return Path(named)


def wasm2c(kit, folder, licences, target_dir):
    """Builds wasm2c from WABT's source into the download with C#'s `fusion/`: what `frost
    export` writes a game's Fusion module as C with. Its SHA-256 is WABT's own copy of
    picosha2 and not OpenSSL's, so the program wants no library but the system's, which is
    checked. The two licences go in `licences`."""
    version, _ = WABT
    work = target_dir / "wabt"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    kit.say(f"building wasm2c {version} from WABT's source")
    with tarfile.open(wabt_source()) as packed:
        packed.extractall(work, filter="data")
    source = work / f"wabt-{version}"
    env = kit.given_away()
    for flags in ("CFLAGS", "CXXFLAGS"):
        env[flags] += f" -ffile-prefix-map={work}=wabt"
    kit.run(["cmake", "-S", str(source), "-B", str(work / "build"), "-DCMAKE_BUILD_TYPE=Release", "-DBUILD_TESTS=OFF",
         "-DBUILD_LIBWASM=OFF", "-DUSE_INTERNAL_SHA256=ON", "-DWABT_INSTALL_RULES=OFF",
         "-DCMAKE_OSX_DEPLOYMENT_TARGET=11.0"], env=env)
    kit.run(["cmake", "--build", str(work / "build"), "--target", "wasm2c", "-j", "4"], env=env)
    exe = ".exe" if platform.system() == "Windows" else ""
    made = work / "build" / f"wasm2c{exe}"
    if kit.run([made, "--version"]).strip() != version:
        sys.exit(f"scripts/release: {made} is not wasm2c {version}")
    kit.nameless([made])
    if str(work).encode() in made.read_bytes():
        sys.exit(f"scripts/release: {made} holds the path {work}; it must not leave this machine")
    if platform.system() == "Darwin":
        linked = [line.split()[0] for line in kit.run(["otool", "-L", str(made)]).splitlines()[1:]]
        other = [library for library in linked if not library.startswith(("/usr/lib/", "/System/"))]
        if other:
            sys.exit(f"scripts/release: wasm2c wants libraries that are not the system's: {', '.join(other)}")
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy2(made, folder / made.name)
    for name, kept, about in (
        ("wabt", source / "LICENSE", f"wasm2c {version} (WABT)\nlicence: Apache-2.0\nsource: https://github.com/WebAssembly/wabt\n"),
        ("picosha2-in-wabt", source / "third_party" / "picosha2" / "LICENSE",
         "picosha2, in wasm2c\nlicence: MIT\nsource: https://github.com/okdshin/PicoSHA2\n"),
    ):
        (licences / name).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(kept, licences / name / "LICENSE")
        (licences / name / "licence.txt").write_text(about)


def dotnet_root():
    """Where the .NET SDK is, as `frost` with C# finds it: `DOTNET_ROOT`, or what the
    `dotnet` on the path says of its runtimes. None when there is none."""
    if os.environ.get("DOTNET_ROOT"):
        return os.environ["DOTNET_ROOT"]
    dotnet = shutil.which("dotnet")
    if not dotnet:
        return None
    listed = subprocess.run([dotnet, "--list-runtimes"], capture_output=True, text=True).stdout
    for line in reversed(listed.splitlines()):
        if line.startswith("Microsoft.NETCore.App ") and "[" in line:
            return str(Path(line.split("[", 1)[1].rstrip("]")).parent.parent)
    return None


# Where a proof's `dotnet test` of a game's unit tests takes its packages from: this
# machine's NuGet cache as the one source (no nuget.org), unpacked into a folder of the proof's.
NUGET_CONFIG = """<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <clear />
    <add key="this machine's NuGet cache" value={cache} />
  </packageSources>
  <config>
    <add key="globalPackagesFolder" value={into} />
  </config>
</configuration>
"""


def nuget_offline(games, into):
    """Has the unit tests of the games under `games` (each game's `tests/*.csproj`, xUnit)
    restore their packages from this machine's NuGet cache alone (NUGET_PACKAGES, or
    ~/.nuget/packages: where the gate's own runs of these tests restored them from nuget.org
    once), into `into`, by a nuget.config in `games` that names it as the only source: a proof
    fetches nothing. Returns None, or why they cannot be run so: the packages a test project
    names that the cache has not."""
    cache = Path(os.environ.get("NUGET_PACKAGES") or Path.home() / ".nuget" / "packages")
    lacking = set()
    for project in sorted(games.glob("*/tests/*.csproj")):
        for name, version in re.findall(r'<PackageReference Include="([^"]+)" Version="([^"]+)"', project.read_text()):
            name, version = name.lower(), version.lower()
            if not (cache / name / version / f"{name}.{version}.nupkg").is_file():
                lacking.add(f"{name} {version}")
    if lacking:
        shown = str(cache).replace(str(Path.home()), "~", 1)
        return f"{', '.join(sorted(lacking))} not in this machine's NuGet cache ({shown})"
    (games / "nuget.config").write_text(NUGET_CONFIG.format(cache=quoteattr(str(cache)), into=quoteattr(str(into))))
    return None


def fused(kit, frost, home, scratch, env):
    """The game Fusion has whole (fixtures/csharp/fusion) exported to the desktop from the
    download: with a C compiler on this machine its C# must be machine code made with the
    download's own wasm2c, nothing built, no .NET in it, and play from the export to the
    run its project records; with none, the export must say so in one line and be .NET's."""
    game = scratch / "games" / "fusion" / "game.toml"
    kept = game.read_text().split('checksum = "')[1].split('"')[0]
    out = scratch / "out-fusion-desktop"
    # Fusion's machine code is asked for: .NET compiles such a game by default (the release
    # proves that default with Vigil's export, and fixtures' tests hold the line it says).
    env = dict(env, FROST_FUSION_NATIVE="1")
    done = subprocess.run([frost, "export", "desktop", "--verbose", str(game), "--out", str(out), "--recording"],
                          capture_output=True, text=True, env=env, cwd=scratch)
    said = done.stdout + done.stderr
    compiler = subprocess.run(["cc", "--version"], capture_output=True, env=env).returncode == 0 \
        if shutil.which("cc", path=env["PATH"]) else False
    if not compiler:
        if done.returncode != 0 or ".NET compiles it this time: there is no C compiler here" not in said:
            sys.exit(f"scripts/release: exporting the Fusion game with no C compiler:\n{said}")
        kit.say("  NOT proved with C#: Fusion's machine code (no C compiler on this machine); the export said so and was .NET's")
        return
    wanted = ("nothing is built", "to machine code in csharp/fusion.", "no .NET is in this game")
    if done.returncode != 0 or any(words not in said for words in wanted):
        sys.exit(f"scripts/release: exporting the Fusion game to the desktop as machine code:\n{said}")
    kit.licensed(home, out, said, "desktop", three=False)
    text = (out / "licences.txt").read_text()
    if "\nwasm2c " not in text or "\nsimde " not in text:
        sys.exit("scripts/release: licences.txt of the Fusion game does not list wasm2c and simde, which its machine code carries")
    listed = kit.sealed(frost, out, env)
    # Its pack played as a player opens it, the game's code Fusion's machine code again.
    ran, said = kit.played_exported(frost, game, scratch, env, "the Fusion game as machine code")
    if f"run checksum {kept};" not in ran or "to machine code in csharp/fusion." not in said:
        sys.exit(f"scripts/release: the Fusion game as machine code is not its recorded run {kept}, played from "
                 f"its pack:\n{ran}\n{said}")
    kit.say(f"  proved with C#: the Fusion game exported to the desktop as machine code, no .NET in it, sealed "
            f"({len(listed)} files in game/game.pack); played from its pack (frost test --exported): {ran}")


def small_game(kit, frost, home, scratch, env):
    """The smallest game in C# (fixtures/csharp/again, the gate's measure of budgets.toml's
    `web_csharp_game_gzip_mb`) exported to the web from the download: its scripts are all C#,
    so it must take the players for C# with no Luau (`gpucs-noluau`), whose list of libraries
    names none of Luau's, and its page must be within that budget by `frost budgets`, as a
    person who exports it gets it. Ends the script otherwise; gives back the budget's line."""
    game, out = scratch / "games" / "again" / "game.toml", scratch / "out-again-web"
    done = subprocess.run([frost, "export", "web", "--verbose", str(game), "--out", str(out)],
                          capture_output=True, text=True, env=env, cwd=scratch)
    took = kit.taken(done.stderr)
    wanted = {"gpu": f"gpucs{kit.NO_LUAU}", "gl": f"glcs{kit.NO_LUAU}"}
    if done.returncode != 0 or "nothing is built" not in done.stderr or took != wanted:
        sys.exit(f"scripts/release: a game in C# alone (again) exported to the web did not take {wanted}:\n"
                 f"{done.stdout}{done.stderr}")
    kit.licensed(home, out, done.stderr, "web", dotnet=True)
    for name in took.values():
        listed = (home / "players" / name / "licences.txt").read_text()
        if re.search(r"lua", listed, re.I):
            sys.exit(f"scripts/release: players/{name}, which has no Luau, lists Luau's libraries:\n{listed}")
    # budgets.toml is read from the folder `frost budgets` runs in.
    shutil.copyfile(kit.ROOT / "budgets.toml", scratch / "budgets.toml")
    held = subprocess.run([frost, "budgets", "--csharp-web", str(out)], capture_output=True, text=True, env=env, cwd=scratch)
    line = next((line for line in held.stdout.splitlines() if "size.web_csharp_game_gzip_mb" in line), "")
    if not line.startswith("ok"):
        sys.exit(f"scripts/release: a game in C# alone (again) exported to the web from the download is over its "
                 f"budget:\n{held.stdout}{held.stderr}")
    return f"{'+'.join(took.values())}, no Luau in their licences; {line.split(None, 1)[1].rsplit(' in ', 1)[0]}"


def packages_source():
    """The folder FROST_CSHARP_WEB_PACKAGES names; ends the script when it names none."""
    source = os.environ.get("FROST_CSHARP_WEB_PACKAGES")
    if not source or not Path(source).is_dir():
        sys.exit("scripts/release: FROST_CSHARP_WEB_PACKAGES names no folder. The download with C# carries the packages "
                 "a game in C# is exported to the web with (" + ", ".join(WEB_PACKAGES) + "): name a NuGet folder that "
                 "has them (after `frost export web GAME.toml --out DIR --fetch` of a game in C#, frost's cache has: "
                 "$FROST_CACHE/frost-csharp/web/packages), or pass --no-web.")
    return source


def web_packages(folder, licences_in):
    """Copies the three packages a game's C# is published for a browser with into `folder`
    (the download's `csharp-web/`, a NuGet source as it is), the newest version of each in
    the folder FROST_CSHARP_WEB_PACKAGES names, and the runtime's licence and notices into
    `licences_in`. Returns the version. Ends the script when one is not there: a download
    with C# that cannot export a game in C# to the web is not the release."""
    source = packages_source()
    folder.mkdir(parents=True)
    versions = set()
    for name in WEB_PACKAGES:
        found = [file for file in Path(source).rglob("*.nupkg") if file.name.lower().startswith(name + ".")
                 and file.name[len(name) + 1][:1].isdigit()]
        if not found:
            sys.exit(f"scripts/release: no {name}.VERSION.nupkg under FROST_CSHARP_WEB_PACKAGES ({source})")

        def version(file):
            words = file.name[len(name) + 1:-len(".nupkg")].replace("-", ".").split(".")
            return [(0, int(word)) if word.isdigit() else (-1, word) for word in words]

        newest = max(found, key=version)
        versions.add(newest.name[len(name) + 1:-len(".nupkg")])
        shutil.copyfile(newest, folder / newest.name.lower())
        if "runtime" in name:
            to = licences_in / "dotnet-runtime-for-browsers"
            to.mkdir(parents=True)
            with zipfile.ZipFile(newest) as package:
                for notice in ("LICENSE.TXT", "THIRD-PARTY-NOTICES.TXT"):
                    (to / notice).write_bytes(package.read(notice))
            (to / "licence.txt").write_text(
                f"{', '.join(WEB_PACKAGES)}\nlicence: MIT\nsource: https://github.com/dotnet/dotnet\n"
                "the files here are from: the runtime's package; the packages are in csharp-web/ as Microsoft "
                "published them\n")
    if len(versions) != 1:
        sys.exit(f"scripts/release: the three packages under FROST_CSHARP_WEB_PACKAGES are of versions {sorted(versions)}")
    return versions.pop()
