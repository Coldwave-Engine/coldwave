#!/usr/bin/env python3
"""The players scripts/release builds, read without running it.

    scripts/release_lists.py    a line for each player: LIST NAME FEATURES TARGET (`-` for this system)

Of scripts/release only the assignments of the lists' names and its `csharp_web` function
are run, and of scripts/release_phones.py its target names and its `players` function: nothing else of
either, so no module is imported, no file written, no process started and no variable of the
environment read. The gate's lints of the players (scripts/verify, `shipped_players`) and
frost_cli's export/features_tests.rs read the lists here, so both read what ships one way.
"""
import ast
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
LISTS = ("PLAYERS", "THREADED_PLAYERS", "NET_PLAYERS", "PHONE_PLAYERS", "KTX2_PLAYERS", "LIGHTER_PLAYERS", "CSHARP_WEB_PLAYERS",
         "KTX2_CSHARP_WEB_PLAYERS")


def chosen(path, names, functions=(), given=None):
    """The names of `path` given by an assignment among `names` or a function among
    `functions`, those statements alone run, in their order, over `given`."""
    tree = ast.parse(path.read_text(), str(path))
    def named(target):
        parts = target.elts if isinstance(target, ast.Tuple) else [target]
        return all(isinstance(part, ast.Name) and part.id in names for part in parts)

    kept = [node for node in tree.body
            if isinstance(node, ast.Assign) and any(named(target) for target in node.targets)
            or isinstance(node, ast.FunctionDef) and node.name in functions]
    space = dict(given or {})
    exec(compile(ast.Module(body=kept, type_ignores=[]), str(path), "exec"), space)
    return space


phones = chosen(HERE / "release_phones.py", {"IOS_SIM", "IOS", "ANDROID", "PHONE"}, {"players"})
release = chosen(HERE / "release", {"WEB_TARGET", "PARTS", "PARTS3D", "PLAYERS", "LITE", "LUAU", "LUAU3D", "LIGHTER_PLAYERS",
                                    "THREADED_PLAYERS", "NET_PLAYERS", "KTX2", "KTX2_PLAYERS", "PHONE_PLAYERS", "NO_LUAU", "OF_LUAU",
                                    "CSHARP_WEB_PLAYERS", "KTX2_CSHARP_WEB_PLAYERS"},
                 {"csharp_web"}, given={"release_phones": types.SimpleNamespace(players=phones["players"])})
for listed in LISTS:
    for name, features, target in release[listed]:
        print(listed, name, features, target or "-")
