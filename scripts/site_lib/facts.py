"""The numbers the site states, read from docs/site/facts.json (which scripts/site_facts
measures from a released binary) and put into pages where they write
`{{facts:PATH|FORMAT}}`, and the home page's terminal where it writes
`{{terminal:session}}`.

PATH is dotted; a list of records is entered by a record's `name`
(`templates.embers.test.steps`). FORMAT is `n` (2,653), `mb` (4.6 MB), `mb2` (4.61 MB), `m1` and
`m2` (4.6 and 4.61, where the page writes the unit), `kb` (54 KB), `ms` (0.043 ms), `.2` (0.76),
`s` (13.9 s), `sentence` (a printed line to the end of its first sentence), `line` (a printed
line up to its first bracket, its "ok" marked), `hexN` (the Nth checksum in a printed line) or
left out (as it is). A list is also entered by its index (`story.1.output.0`).

What is worked out of facts is written so, and is never typed: `{{share:PATH/OF}}` (5.8%) and
`{{rest:PATH/OF}}` (94%), a fact as a part of another or of a number; `{{bars:templates}}`,
every template's download as a chart, the smallest first; `{{commands:new dev}}`, every command
of `frost`, these first; `{{protocol:game.step world.get}}`, these commands of the protocol and how
many more there are.
"""
import html
import json
import math
import re
import statistics

from . import highlight

PLACE = re.compile(r"\{\{facts:([a-z0-9_.\-]+)(?:\|([a-z]+[0-9]*|\.[0-9]))?\}\}")
TERMINAL = re.compile(r"\{\{terminal:([a-z_]+)\}\}")
STORY = re.compile(r"\{\{story:([0-9,]+)\}\}")
INVENTORY = re.compile(r"\{\{protocol:inventory\}\}")
SHARE = re.compile(r"\{\{(share|rest):([a-z0-9_.\-]+)/([a-z0-9_.\-]+)\}\}")
BARS = re.compile(r"\{\{bars:templates\}\}")
COMMANDS = re.compile(r"\{\{commands:([a-z ]+)\}\}")
NAMED = re.compile(r"\{\{protocol:([a-z_. ]+)\}\}")


def load(path):
    return json.loads(path.read_text()) if path.is_file() else {}


RUNS = "benches/agents/results/runs.jsonl"
HARNESSES = {"claude-code": "Claude Code"}


def agents(root):
    """The agent benchmark's `one-prompt` task on Coldwave, from its recorded runs (RUNS,
    the rows `scripts/agent-bench table` counts: not dry, not superseded): how many runs and
    how many passed, the median seconds from the prompt to the agent's last message with
    the lowest and highest, and the model, harness and engine the runs name.
    scripts/site_facts writes it into facts.json, and a build of the site and `--stale`
    refuse a facts.json whose record differs from what the runs say now."""
    path = root / RUNS
    if not path.is_file():
        return None
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    rows = [r for r in rows if r.get("task") == "one-prompt" and r.get("engine") == "coldwave"
            and not r.get("dry") and not r.get("superseded")]
    seconds = sorted(r["seconds"] for r in rows if r.get("seconds") is not None)
    if not seconds:
        return None

    def said(key, read=lambda v: v):
        return " and ".join(sorted({str(read(r.get(key))) for r in rows}))

    return {"one_prompt": {
        "runs": len(rows), "passed": sum(1 for r in rows if r.get("pass")),
        "median_s": statistics.median(seconds), "low_s": seconds[0], "high_s": seconds[-1],
        "model": said("model"), "harness": said("harness", lambda h: HARNESSES.get(h, h)), "harness_version": said("cli"),
        "engine": said("engine_version", lambda v: " ".join(str(v).split()[1:3])),
        "dates": said("started", lambda v: str(v)[:10]),
        "how": f"`{RUNS}`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, "
               "not superseded): wall time from the prompt to the agent's last message, the median of every run; "
               "docs/agents/benchmark.md says the method"}}


def lookup(facts, path):
    value = facts
    for part in path.split("."):
        if isinstance(value, list) and part.isdigit():
            value = value[int(part)] if int(part) < len(value) else None
        elif isinstance(value, list):
            value = next((v for v in value if isinstance(v, dict) and v.get("name") == part), None)
        elif isinstance(value, dict):
            value = value.get(part)
        else:
            value = None
        if value is None:
            raise KeyError(path)
    return value


def shown(value, form):
    if form == "n":
        return f"{int(value):,}"
    if form == "mb":
        return f"{value / 1_000_000:.1f} MB"
    if form == "mb2":
        return f"{value / 1_000_000:.2f} MB"
    if form in ("m1", "m2"):
        return f"{value / 1_000_000:.{form[1]}f}"
    if form == "line":
        line = html.escape(str(value).partition(" (")[0])
        return re.sub(r"(?<=: )(ok|no problems)\b", r'<span class="ok">\1</span>', line)
    if form == "kb":
        return f"{value / 1000:.0f} KB"
    if form == "ms":
        return f"{value:g} ms"
    if form == "s":
        return f"{value / 1000:.1f} s"
    if form and re.fullmatch(r"\.\d", form):
        # a number to so many places: `.2` shows 0.757 as 0.76
        return f"{value:.{form[1]}f}"
    if form == "sentence":
        # a line the binary printed, to the end of its first sentence
        head, dot, rest = str(value).partition(". ")
        return head + "." + (" \u2026" if rest else "") if dot else str(value)
    if form and form.startswith("hex"):
        return re.findall(r"\b[0-9a-f]{16}\b", str(value))[int(form[3:] or 0)]
    return str(value)


def fill(text, facts, problems, where, used=None):
    """Every placeholder in text with its fact; one that names no fact is a problem."""
    def one(m):
        try:
            value = shown(lookup(facts, m.group(1)), m.group(2))
        except (KeyError, TypeError, ValueError):
            problems.append(f"{where}: no fact {m.group(1)} in docs/site/facts.json")
            return m.group(0)
        if used is not None:
            used.append((m.group(1), value))
        return value

    def made(make):
        """What `make` works out of the facts, each fact it reads listed as used."""
        def of(path, form=None):
            value = lookup(facts, path)
            if used is not None and not isinstance(value, list):
                used.append((path, shown(value, form)))
            return value

        def put(m):
            try:
                return make(of, m)
            except (KeyError, TypeError, ValueError, ZeroDivisionError) as e:
                problems.append(f"{where}: {m.group(0)[:60]}: {e} is not in docs/site/facts.json")
                return m.group(0)
        return put

    text = PLACE.sub(one, text)
    text = SHARE.sub(made(share), text)
    text = BARS.sub(made(bars), text)
    text = COMMANDS.sub(made(commands), text)
    text = STORY.sub(lambda m: story(facts.get("story", []), [int(n) for n in m.group(1).split(",")], where, problems), text)
    text = INVENTORY.sub(lambda m: inventory(facts.get("protocol", []), where, problems), text)
    text = NAMED.sub(made(named), text)
    return TERMINAL.sub(lambda m: terminal(facts.get(m.group(1), []), where, problems), text)


def share(of, m):
    """A fact as a part of another, or of a plain number."""
    whole = m.group(3)
    part = 100 * of(m.group(2)) / (float(whole) if re.fullmatch(r"[\d.]+", whole) else of(whole))
    return f"{part:.1f}%" if m.group(1) == "share" else f"{100 - part:.0f}%"


def bars(of, _):
    """What a browser downloads of each template, with Brotli over gzip, as bars to scale,
    the smallest first."""
    rows = []
    for t in of("templates"):
        head = t["about"].split(":")[0]
        web = f"templates.{t['name']}.web.webgpu"
        rows.append((of(f"{web}.brotli", "mb2"), of(f"{web}.gzip", "mb2"),
                     head if head.istitle() else t["name"].capitalize(),
                     ' class="three"' if "3D" in t["about"] else ""))
    rows.sort()
    top = math.ceil(max(gzip for _, gzip, _, _ in rows) / 1_000_000)
    lines = [f'<span class="name">{html.escape(name)}</span><span class="track">'
             f'<i class="gz" style="--w:{gzip / top / 10_000:.1f}%"></i><i{three} style="--w:{brotli / top / 10_000:.1f}%"></i></span>'
             f'<span class="val">{shown(brotli, "m2")} <em>{shown(gzip, "m2")}</em></span>'
             for brotli, gzip, name, three in rows]
    axis = "".join(f"<span>{n}{' MB' if n == top else ''}</span>" for n in range(top + 1))
    return (f'<div class="bars" style="--tick:{100 / top:.3f}%">\n' + "\n".join(lines)
            + f'\n<div class="axis">{axis}</div>\n</div>')


def commands(of, m):
    """Every command of `frost`, the picked ones first."""
    first, every = m.group(1).split(), of("commands")
    if gone := [name for name in first if name not in every]:
        raise KeyError(gone[0])
    return "".join(f"<li>{name}</li>" for name in first + [name for name in every if name not in first])


def named(of, m):
    """The picked commands of the protocol, and how many more it has."""
    picked, every = m.group(1).split(), {c["name"] for c in of("protocol")}
    if gone := [name for name in picked if name not in every]:
        raise KeyError(gone[0])
    return f"{' '.join(picked)} <em>and {len(every) - len(picked)} more</em>"


def story(steps, picked, where, problems):
    """Steps of the recorded change story as a still terminal: what was typed or edited,
    and what came back, exactly as the binary printed it."""
    lines = []
    for n in picked:
        if n >= len(steps):
            problems.append(f"{where}: no story step {n} in docs/site/facts.json")
            continue
        step = steps[n]
        if "edit" in step:
            lines.append(f'<span class="line cmd"><span class="prompt">~ </span>edit {html.escape(step["edit"])}</span>')
            lines.append(f'<span class="line out del">- {html.escape(step["from"])}</span>')
            lines.append(f'<span class="line out ins">+ {html.escape(step["to"])}</span>')
            continue
        lines.append(f'<span class="line cmd"><span class="prompt">$ </span>{highlight.colour(step["command"], "sh")}</span>')
        for out in step["output"]:
            text = html.escape(out)
            text = re.sub(r"\b([0-9a-f]{16})\b", r'<span class="hash">\1</span>', text)
            kind = " bad" if "FAILED" in out or " failed" in out else (" ok" if re.search(r": ok:|no problems|all passed", out) else "")
            lines.append(f'<span class="line out{kind}">{text}</span>')
    return ('<div class="code terminal still"><div class="code-head"><span>Terminal</span></div><pre><code>'
            + "\n".join(lines) + "</code></pre></div>")


def inventory(commands, where, problems):
    """Every protocol command, grouped by area, each with its one-line purpose on hover
    and focus, as `ven protocol` lists them."""
    if not commands:
        problems.append(f"{where}: no protocol list in docs/site/facts.json")
        return ""
    groups = {}
    for c in commands:
        groups.setdefault(c["group"], []).append(c)
    out = []
    for group, items in sorted(groups.items(), key=lambda g: (-len(g[1]), g[0])):
        chips = "".join(f'<li tabindex="0" data-tip="{html.escape(c["purpose"], quote=True)}"><code>{html.escape(c["name"])}</code></li>'
                        for c in items)
        out.append(f'<div class="area"><h3 data-claim="none">{html.escape(group)} <span>{len(items)}</span></h3><ul data-src="facts">{chips}</ul></div>')
    return '<div class="inventory">' + "".join(out) + "</div>"


def terminal(steps, where, problems):
    """A recorded session as the terminal block: each command typed, then what it printed."""
    if not steps:
        problems.append(f"{where}: no session in docs/site/facts.json")
        return ""
    lines, at = [], 0.3
    for step in steps:
        command = step["command"]
        took = round(0.03 * len(command) + 0.2, 2)
        lines.append(f'<span class="line cmd" style="--d:{at:.2f}s;--t:{took}s;--n:{len(command) + 2}">'
                     f'<span class="prompt">$ </span>{highlight.colour(command, "sh")}</span>')
        at += took + 0.35
        for out in step["output"]:
            text = html.escape(out)
            text = re.sub(r"\b([0-9a-f]{16})\b", r'<span class="hash">\1</span>', text)
            text = re.sub(r": ok:", r': <span class="ok">ok</span>:', text)
            kind = " ok" if re.search(r"no problems|all passed", out) else ""
            lines.append(f'<span class="line out{kind}" style="--d:{at:.2f}s">{text}</span>')
            at += 0.15
        at += 0.3
    first = steps[0]["command"].split()[0]
    lines.append(f'<span class="line cmd" style="--d:{at:.2f}s;--t:0.9s;--n:28"><span class="prompt">$ </span>'
                 f'<span class="f">{first}</span> dev mygame/game.toml<span class="caret"></span></span>')
    return ('<div class="code terminal"><div class="code-head"><span class="lights" aria-hidden="true">'
            '</span><span>Terminal</span></div><pre><code>' + "\n".join(lines) + "</code></pre></div>")
