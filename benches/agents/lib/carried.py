"""What a Coldwave run's every request carries for the engine, and what the scripted trips'
answers weigh, counted with no model.

Every request of a run sends the whole conversation again (`record.Stream.breakdown`), so
what the engine puts in its first request is paid once a request: `AGENTS.md` (the harness
reads it), each skill's name and description (listed, the body read only when used), the
MCP server's instructions and its tools. A harness that defers MCP tools (Claude Code)
lists their names only and loads a tool's schema when asked (`ToolSearch`); one that does
not (Codex, Cursor) carries every listed tool's schema in every request. What a run adds
after that is its answers, each sent again with every later request: the trips' answers
are counted in bytes, as `trips.py` plays them.

Tokens are estimated as `frost budgets` does (`frost_remote::reference::tokens`: a word a
token for every four letters, a token for each other mark), not by a model's tokenizer.

    python3 -I benches/agents/lib/carried.py --frost PATH/frost

Standard library only.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bench  # noqa: E402
import trips  # noqa: E402


def tokens(text):
    """`frost_remote::reference::tokens`, the same count."""
    count = run = 0
    for character in text:
        if character.isalnum():
            run += 1
            continue
        count += -(-run // 4) + (0 if character.isspace() else 1)
        run = 0
    return count - (-run // 4)


def game_for(frost, folder):
    """A task's start with what `scripts/agent-bench` puts beside it: `frost skills --here`."""
    bench.assemble(bench.AGENTS / "double-jump", "coldwave", folder)
    subprocess.run([frost, "skills", "--here"], cwd=folder, capture_output=True, check=True,
                   env=dict(os.environ, FROST_CACHE=str(folder.parent / "cache")))


def mcp(frost, folder):
    """The server's `initialize` and `tools/list` answers."""
    asked = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "carried"}}},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
    ]
    done = subprocess.run([frost, "mcp", "game.toml"], cwd=folder, capture_output=True, text=True, timeout=120,
                          input="".join(json.dumps(line) + "\n" for line in asked),
                          env=dict(os.environ, FROST_CACHE=str(folder.parent / "cache")))
    answers = {}
    for line in done.stdout.splitlines():
        message = json.loads(line)
        if "id" in message:
            answers[message["id"]] = message["result"]
    return answers[1]["instructions"], answers[2]["tools"]


def parts(frost, folder):
    """Each part of the first request the engine adds, as text."""
    skills = sorted((folder / ".claude" / "skills").glob("*/SKILL.md"))
    listed = []
    for skill in skills:
        head = skill.read_text().split("---\n")[1]
        fields = dict(line.split(": ", 1) for line in head.splitlines() if ": " in line)
        listed.append("- %s: %s" % (fields["name"], fields["description"]))
    instructions, tools = mcp(frost, folder)
    return {
        "AGENTS.md": (folder / "AGENTS.md").read_text(),
        "skills listed (%d)" % len(skills): "\n".join(listed),
        "MCP instructions": instructions,
        "MCP tool names (%d)" % len(tools): "\n".join("mcp__frost__" + tool["name"] for tool in tools),
        "MCP tool schemas (%d)" % len(tools): json.dumps(tools),
    }


def main():
    parser = argparse.ArgumentParser(description="Count what a Coldwave run carries in every request.")
    parser.add_argument("--frost", required=True)
    args = parser.parse_args()
    frost = str(Path(args.frost).resolve())
    with tempfile.TemporaryDirectory(prefix="carried-") as work:
        folder = Path(work) / "game"
        game_for(frost, folder)
        counted = parts(frost, folder)
        print("| every request carries | bytes | tokens |")
        print("| --- | ---: | ---: |")
        deferred = 0
        for name, text in counted.items():
            print("| %s | %d | %d |" % (name, len(text.encode()), tokens(text)))
            deferred += 0 if name.startswith("MCP tool schemas") else tokens(text)
        print("| a client that defers MCP tools (Claude Code), all but the schemas | | %d |" % deferred)
        print()
        print("| trip | calls | bytes of answers | the largest |")
        print("| --- | ---: | ---: | ---: |")
        for task, trip in sorted(trips.load().items()):
            wrong, sizes = trips.play(task, trip, frost, Path(work) / "trips")
            if wrong:
                print("%s: FAILED: %s" % (task, wrong))
                return 1
            print("| %s | %d | %d | %d |" % (task, len(sizes), sum(sizes), max(sizes)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
