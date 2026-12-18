"""The release's proofs that a download ships what the engine's own pages and features
promise, with nothing built: every game of docs/examples/, a game played over a network,
and a 3D game whose physics runs on a page's threads. Called by scripts/release, which it
takes as `kit`.

A part that no prebuilt player has makes `frost export` refuse a game that uses it (E0518):
a download that refused a docs example's 3D navigation, or a desktop game's network play,
was once built and found only by hand. These proofs find it in the build."""
import subprocess
import sys
from pathlib import Path

# The games of fixtures/ that show a part no docs example uses: one played over a network
# (its desktop export takes a player with `net`), and the 3D physics pile on four worker
# threads (`threads.toml` in the 3D physics fixture).
NETTED = ("duel", "game.toml")
THREADED = ("space", "threads.toml")


def copied(kit, scratch, folder):
    """Copies `folder` of the engine, as git has it, into `scratch`; gives back the copy."""
    tracked = kit.run(["git", "ls-files", "-z", folder], cwd=kit.ROOT).split("\0")
    to = scratch / "games" / Path(folder).name
    for file in filter(None, tracked):
        into = to / Path(file).relative_to(folder)
        into.parent.mkdir(parents=True, exist_ok=True)
        into.write_bytes((kit.ROOT / file).read_bytes())
    return to


def exported(kit, frost, game, target, scratch, env, name):
    """Exports `game` to `target` with the download's `frost` and ends the script unless
    nothing was built; gives back what the export said."""
    out = scratch / f"out-{name}-{target}"
    done = subprocess.run([frost, "export", target, "--verbose", str(game), "--out", str(out)],
                          capture_output=True, text=True, env=env, cwd=scratch)
    said = done.stdout + done.stderr
    if done.returncode != 0 or "nothing is built" not in said:
        sys.exit(f"scripts/release: exporting {name} to {target} with the download:\n{said}")
    return said


def examples(kit, frost, scratch, env, web, csharp):
    """Every game of docs/examples/ in C# (with `csharp`, the download with C#) or in Luau
    (the other), exported to the desktop and, with `web`, to the web, nothing built."""
    folders = sorted({Path(file).parent for file in kit.run(["git", "ls-files", "docs/examples/*/game.toml"],
                                                            cwd=kit.ROOT).split()})
    games = []
    for folder in folders:
        in_csharp = bool(kit.run(["git", "ls-files", f"{folder}/*.cs"], cwd=kit.ROOT).strip())
        if in_csharp != csharp:
            continue
        game = copied(kit, scratch, str(folder)) / "game.toml"
        for target in ["desktop"] + (["web"] if web else []):
            exported(kit, frost, game, target, scratch, env, folder.name)
        games.append(folder.name)
    if not games:
        sys.exit("scripts/release: no game of docs/examples/ " + ("in C#" if csharp else "in Luau"))
    kit.say(f"  proved {len(games)} games of docs/examples/{' in C#' if csharp else ''} exported to the desktop"
            + (" and the web" if web else "") + " with nothing built")


def netted(kit, frost, scratch, env):
    """A game played over a network exported to the desktop, nothing built, on a player
    with `net`."""
    game = copied(kit, scratch, f"fixtures/{NETTED[0]}") / NETTED[1]
    said = exported(kit, frost, game, "desktop", scratch, env, NETTED[0])
    took = kit.taken(said).get("desktop", "")
    line = next((line for line in said.splitlines() if f"({took}, with " in line), "")
    if "net" not in line.partition(f"({took}, with ")[2].partition(":")[0].split(","):
        sys.exit(f"scripts/release: the game played over a network did not take a desktop player with net:\n{said}")
    kit.say(f"  proved a game played over a network ({NETTED[0]}) exported to the desktop on {took}, nothing built")


def threaded(kit, frost, home, scratch, env):
    """The 3D physics pile on four worker threads exported to the web and played in Chrome:
    on a cross-origin isolated page by each backend's threaded twin, and on a page that is
    not by its plain player, both to `frost run`'s checksum (kit.played, which says which
    player the page fetched). The threaded players in the export are the download's."""
    game = copied(kit, scratch, f"fixtures/{THREADED[0]}") / THREADED[1]
    for isolated in (True, False):
        kit.played(frost, game, scratch, env, f"threads-{'isolated' if isolated else 'plain'}", isolated=isolated)
    out = scratch / "out-played-threads-isolated"
    for kind in ("gpu", "gl"):
        shipped = home / "players" / f"{kind}3d-threads" / "frost_player.wasm"
        if kit.as_exported(shipped) != (out / f"{kind}-threads" / "frost_player.wasm").read_bytes():
            sys.exit(f"scripts/release: the threaded export's {kind}-threads player is not the download's {kind}3d-threads")
