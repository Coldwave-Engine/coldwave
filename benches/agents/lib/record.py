"""What a run records, read back from its transcript with no model: the tokens, the tool
calls, where the input tokens went, the scrub that keeps a record free of who ran it, and
the table of many runs.

Everything here reads files `scripts/agent-bench` wrote (a transcript is the CLI's
`--output-format stream-json` lines). `tests/test_record.py` replays recorded transcripts
through it and requires the numbers the runs recorded. Standard library only.
"""

import getpass
import json
import os
import re
import socket
import statistics
from pathlib import Path


class Stream:
    """Reads the CLI's stream-json lines as they come and keeps what the record needs."""

    def __init__(self):
        self.model = None
        self.cli = None
        self.result = None
        self.tools = {}
        self.calls = 0
        self.inputs = 0
        self.outputs = 0
        self.seen = set()
        self.requests = []  # per request, in order: (context, output), context = all input kinds
        self.listed = []  # the tools the harness listed to the model
        self.results = {}  # characters of tool results, by tool name
        self.named = {}  # tool_use id -> tool name

    def take(self, msg):
        kind = msg.get("type")
        if kind == "system" and msg.get("subtype") == "init":
            self.model = msg.get("model")
            self.cli = msg.get("claude_code_version")
            self.listed = list(msg.get("tools") or [])
        elif kind == "assistant":
            m = msg.get("message", {})
            for block in m.get("content") or []:
                if block.get("type") == "tool_use":
                    self.calls += 1
                    self.tools[block.get("name")] = self.tools.get(block.get("name"), 0) + 1
                    self.named[block.get("id")] = block.get("name")
            mid = m.get("id")
            if mid and mid not in self.seen:  # one request's usage is repeated on each of its blocks
                self.seen.add(mid)
                u = m.get("usage") or {}
                context = u.get("input_tokens", 0) + u.get("cache_read_input_tokens", 0) + u.get("cache_creation_input_tokens", 0)
                self.inputs += context
                self.outputs += u.get("output_tokens", 0)
                self.requests.append((context, u.get("output_tokens", 0)))
        elif kind == "user":
            for block in (msg.get("message") or {}).get("content") or []:
                if isinstance(block, dict) and block.get("type") == "tool_result":
                    name = self.named.get(block.get("tool_use_id"), "?")
                    self.results[name] = self.results.get(name, 0) + len(json.dumps(block.get("content")))
        elif kind == "result":
            self.result = msg

    def breakdown(self):
        """Where a run's input tokens went, from each request's usage alone.

        Every request sends the whole conversation again. The first request's context is
        what every request carries: the harness's system prompt, the tools it lists with
        their descriptions (the engine's MCP tools among them), the skills listed and the
        task's prompt (`fixed`, counted once a request). What a request adds over the one
        before, less the agent's own output there, is what came back from tools (`results`,
        counted again in every later request). The agent's own output is counted again in
        every later request too (`own`). `other` is what is left of the total (thinking the
        harness drops, compaction): it can be below zero."""
        n = len(self.requests)
        if not n:
            return None
        first = self.requests[0][0]
        fixed = first * n
        results = own = 0
        for i in range(1, n):
            added = self.requests[i][0] - self.requests[i - 1][0] - self.requests[i - 1][1]
            results += max(0, added) * (n - i)
            own += self.requests[i - 1][1] * (n - i)
        total = sum(c for c, _ in self.requests)
        mcp = [t for t in self.listed if t.startswith("mcp__")]
        return {
            "requests": n,
            "first_context": first,
            "input_total": total,
            "fixed": fixed,
            "results": results,
            "own": own,
            "other": total - fixed - results - own,
            "output": sum(o for _, o in self.requests),
            "tools_listed": len(self.listed),
            "mcp_tools_listed": len(mcp),
            "result_chars_by_tool": dict(sorted(self.results.items())),
        }


def read(transcript):
    stream = Stream()
    for line in Path(transcript).read_text(errors="replace").splitlines():
        try:
            stream.take(json.loads(line))
        except ValueError:
            continue
    return stream


# --- The scrub: no person's or machine's name in anything a run keeps ----------------------

def scrubs(run_dir):
    """The replacements, longest first: the run's own folder (as given and resolved) by
    `$RUN`, the system's per-user temporary folder by `$TMPDIR`, the home folder by `~`, and
    the user's and the machine's names, wherever else they stand, by `user` and `host`."""
    pairs = []
    for path in {str(run_dir), os.path.realpath(run_dir)}:
        pairs.append((path, "$RUN"))
        if path.startswith("/private/"):
            pairs.append((path[len("/private"):], "$RUN"))
    tmp = os.environ.get("TMPDIR", "").rstrip("/")
    for t in {tmp, os.path.realpath(tmp)} if tmp else ():
        pairs.append((t, "$TMPDIR"))
        if t.startswith("/private/"):
            pairs.append((t[len("/private"):], "$TMPDIR"))
    # The per-user folder's own name under /var/folders (a machine's), also where a path is
    # written with dashes for slashes (a harness's per-folder settings).
    parts = os.path.realpath(tmp).split("/") if tmp else []
    if "folders" in parts and len(parts) > parts.index("folders") + 2:
        own = parts[parts.index("folders") + 2]
        pairs += [(own, "tmpid"), (own.replace("_", "-"), "tmpid")]
    home = os.path.expanduser("~")
    pairs.append((home, "~"))
    names = [(getpass.getuser(), "user"), (socket.gethostname().split(".")[0], "host")]
    pairs += [(n, r) for n, r in names if n and len(n) >= 3]
    return sorted(set(pairs), key=lambda p: -len(p[0]))


def scrub_text(text, pairs):
    for old, new in pairs:
        if new in ("user", "host"):
            text = re.sub(r"(?<![A-Za-z0-9])%s(?![A-Za-z0-9])" % re.escape(old), new, text)
        else:
            text = text.replace(old, new)
    return text


def scrub_tree(folder, pairs):
    """Scrubs every text file under folder in place (a file that is not UTF-8 is left), and
    names the files that still hold a replaced name after it, which should be none."""
    left = []
    for path in sorted(Path(folder).rglob("*")):
        if not path.is_file() or path.is_symlink():
            continue
        try:
            text = path.read_text()
        except (UnicodeDecodeError, OSError):
            continue
        clean = scrub_text(text, pairs)
        if clean != text:
            path.write_text(clean)
        if any(old in clean for old, new in pairs if new in ("~", "$RUN", "$TMPDIR") and old != new):
            left.append(str(path))
    return left


# --- The table -----------------------------------------------------------------------------

def total_tokens(r):
    t = r.get("tokens") or {}
    return sum(v for k, v in t.items() if isinstance(v, (int, float)))


def spread(xs, digits=1):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return "-"
    fmt = (lambda v: "%d" % round(v)) if digits == 0 else (lambda v: "%.*f" % (digits, v))
    med = statistics.median(xs)
    return "%s (%s to %s)" % (fmt(med), fmt(xs[0]), fmt(xs[-1])) if len(xs) > 1 else fmt(med)


def kilo(xs):
    return [x / 1000 for x in xs if x is not None]


def table(rows, apart=frozenset()):
    """The markdown table of runs: per task and engine, and in total per engine over the
    tasks both engines ran, medians with the lowest and highest beside them."""
    rows = [r for r in rows if not r.get("dry") and not r.get("superseded")]
    cells = {}
    for r in rows:
        cells.setdefault((r["task"], r["engine"]), []).append(r)
    both = {t for t, _ in cells if t not in apart and all((t, e) in cells for e in {e for _, e in cells})}
    out = ["| task | engine | n | passed | minutes | tokens, all (k) | tokens out (k) | tool calls | cost (USD) | failures |",
           "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]

    def line(task, engine, rs):
        fails = {}
        for r in rs:
            if r.get("failure"):
                fails[r["failure"]] = fails.get(r["failure"], 0) + 1
        out.append("| %s | %s | %d | %d | %s | %s | %s | %s | %s | %s |" % (
            task, engine, len(rs), sum(1 for r in rs if r.get("pass")),
            spread([r["seconds"] / 60 for r in rs if r.get("seconds") is not None]),
            spread(kilo([total_tokens(r) for r in rs]), 0),
            spread(kilo([(r.get("tokens") or {}).get("output") for r in rs])),
            spread([r.get("tool_calls") for r in rs], 0),
            spread([r.get("cost_usd") for r in rs], 2),
            ", ".join("%s %d" % kv for kv in sorted(fails.items())) or "-"))

    for (task, engine), rs in sorted(cells.items()):
        line(task + (" (apart)" if task in apart else ""), engine, rs)
    for engine in sorted({e for _, e in cells}):
        rs = [r for r in rows if r["engine"] == engine and r["task"] in both]
        if rs:
            line("all tasks both ran", engine, rs)
    return "\n".join(out)


def breakdown_table(rows, apart=frozenset()):
    """Where the input tokens went, per engine over the counted runs of the tasks both ran:
    medians, with the share of each part in the sum over all those runs."""
    rows = [r for r in rows if not r.get("dry") and not r.get("superseded") and r.get("breakdown") and r["task"] not in apart]
    tasks = {e: {r["task"] for r in rows if r["engine"] == e} for e in {r["engine"] for r in rows}}
    both = set.intersection(*tasks.values()) if tasks else set()
    out = ["| engine | runs | tools listed (MCP) | first request (k) | sent again with every request (k) | tool results (k) | the agent's own text (k) | other (k) |",
           "| --- | --- | --- | --- | --- | --- | --- | --- |"]
    for e in sorted(tasks):
        rs = [r["breakdown"] for r in rows if r["engine"] == e and r["task"] in both]
        if not rs:
            continue
        total = sum(b["input_total"] for b in rs) or 1

        def part(k):
            return "%s, %d%%" % (spread(kilo([b[k] for b in rs]), 0), round(100 * sum(b[k] for b in rs) / total))
        out.append("| %s | %d | %s (%s) | %s | %s | %s | %s | %s |" % (
            e, len(rs), spread([b["tools_listed"] for b in rs], 0), spread([b["mcp_tools_listed"] for b in rs], 0),
            spread(kilo([b["first_context"] for b in rs])), part("fixed"), part("results"), part("own"), part("other")))
    return "\n".join(out)


def superseded(rows):
    """The runs kept but not counted, by task, engine and why."""
    kinds = {}
    for r in rows:
        if r.get("superseded") and not r.get("dry"):
            key = (r["task"], r["engine"], r["superseded"])
            kinds[key] = kinds.get(key, 0) + 1
    return ["- %s on %s, %d run%s: %s" % (t, e, n, "" if n == 1 else "s", why) for (t, e, why), n in sorted(kinds.items())]


def checks_table(rows, task):
    """For a task whose check prints several checks: how many runs passed each."""
    rows = [r for r in rows if r["task"] == task and not r.get("dry") and not r.get("superseded") and r.get("checks")]
    if not rows:
        return ""
    names = [c.split(":")[0].split(" ", 1)[1] for c in rows[0]["checks"] if c.split(" ")[0] in ("PASS", "FAIL")]
    names = [n for n in names if n != task]
    out = ["| check | " + " | ".join(sorted({r["engine"] for r in rows})) + " |",
           "| --- |" + " --- |" * len({r["engine"] for r in rows})]
    for n in names:
        cells = []
        for e in sorted({r["engine"] for r in rows}):
            rs = [r for r in rows if r["engine"] == e]
            cells.append("%d of %d" % (sum(1 for r in rs if ("PASS %s:" % n) in " ".join(r["checks"])), len(rs)))
        out.append("| %s | %s |" % (n, " | ".join(cells)))
    return "\n".join(out)
