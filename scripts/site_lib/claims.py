"""The landing page's claims check: every sentence that states a fact, and every number,
is either measured (a `{{facts:...}}` placeholder, filled from docs/site/facts.json) or
carries its source.

A claim is the text of a `p`, `li`, `dt`, `dd`, `h1`, `h3`, `figcaption` or an element of
class `cap`. It passes when it or an element round it has `data-src`:

  data-src="docs/guide/status.md#where-your-game-runs"   a file of the repository and a
                                                         heading in it (the anchor is the
                                                         heading's slug; one or more,
                                                         space-separated)
  data-src="facts"                                       every number in it is a placeholder
  data-claim="none"                                      words that state no fact: a call to
                                                         act, a heading, a navigation label

Any digit outside a placeholder needs a document source. `check` returns the problems
and the claims, which the build writes to docs/site/CLAIMS.md.
"""
import re
from html.parser import HTMLParser

from . import md

CLAIM_TAGS = {"p", "li", "dt", "dd", "h1", "h2", "h3", "figcaption"}
VOID = {"img", "br", "source", "input", "meta", "link", "hr", "wbr"}


class Walk(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.stack = []  # [tag, attrs, text parts, is claim]
        self.claims = []

    def handle_starttag(self, tag, attrs):
        if tag in VOID:
            return
        attrs = dict(attrs)
        claim = tag in CLAIM_TAGS or "cap" in (attrs.get("class") or "").split()
        if claim and any(c for c in self.stack if c[3]):
            claim = False  # a claim inside a claim is part of it
        self.stack.append([tag, attrs, [], claim])

    def handle_endtag(self, tag):
        while self.stack:
            top = self.stack.pop()
            if top[3]:
                text = " ".join("".join(top[2]).split())
                if text:
                    source = self.source(top)
                    if source == "none" and "hud" in (top[1].get("class") or "").split():
                        source = "label"  # a HUD label: its numbers count chapters, not facts
                    self.claims.append((text, source))
            if top[0] == tag:
                break

    def handle_data(self, data):
        for item in self.stack:
            item[2].append(data)

    def source(self, top=None):
        for item in ([top] if top else []) + list(reversed(self.stack)):
            attrs = item[1]
            if "data-claim" in attrs:
                return "none"
            if "data-src" in attrs:
                return attrs["data-src"]
        return None


def anchors(root, path, cache={}):
    if path not in cache:
        text = (root / path).read_text()
        cache[path] = {md.slug(re.sub(r"`", "", h)) for h in re.findall(r"^#{1,6}\s+(.+?)\s*#*$", text, re.MULTILINE)}
    return cache[path]


def check(root, raw_html):
    """Problems and claims of a hand-made page, from its source before placeholders are
    filled (so a digit can be told from a measured number)."""
    walk = Walk()
    walk.feed(raw_html)
    problems, claims = [], []
    for text, source in walk.claims:
        bare = re.sub(r"\{\{(facts|terminal):[^}]*\}\}", "", text)
        measured = bare != text
        # A digit inside a name (2D, 3D, WebGL2, arm64) is part of the name, not a number.
        bare = re.sub(r"\b\w*[A-Za-z]\w*\b", "", bare)
        if source is None:
            problems.append(f"no source for: {text[:90]}")
            continue
        if source == "label":
            claims.append((text, "none"))
            continue
        if source == "none":
            if re.search(r"\d", bare):
                problems.append(f"a number marked as no claim: {text[:90]}")
            claims.append((text, "none"))
            continue
        if source == "facts":
            if re.search(r"\d", bare):
                problems.append(f"a number not from facts.json: {text[:90]}")
            claims.append((text, "facts"))
            continue
        for ref in source.split():
            if ref == "facts":
                measured = True
                continue
            path, _, anchor = ref.partition("#")
            if not (root / path).is_file():
                problems.append(f"source {ref} is not a file of the repository: {text[:60]}")
            elif anchor and anchor not in anchors(root, path):
                problems.append(f"source {ref} has no heading #{anchor}: {text[:60]}")
        claims.append((text, source + (" + facts" if measured else "")))
    return problems, claims


def write_list(path, claims, unsourced_examples, version, used=(), facts=None):
    """docs/site/CLAIMS.md: every claim on the landing page and where it comes from, and
    the code examples in guides and recipes that are not pulled from a checked file."""
    measured = sum(1 for _, s in claims if "facts" in s)
    documented = sum(1 for _, s in claims if s not in ("none", "facts"))
    plain = sum(1 for _, s in claims if s == "none")
    out = ["# The landing page's claims, and where each comes from", "",
           f"Written by `scripts/site` from `docs/site/landing/index.html` (the front page) and `docs/site/parts/`, against facts measured from "
           f"{version}. Do not edit: change the page or its sources, and build.", "",
           f"- {len(claims)} text blocks. {plain} state no fact (headings, labels, calls to act); "
           f"the other {len(claims) - plain} are claims: {documented} sourced to a document and "
           f"{measured} with numbers measured into `docs/site/facts.json` (a block can be both).", "",
           "| Claim | Source |", "| --- | --- |"]
    for text, source in claims:
        cell = text.replace("|", "\\|")
        cell = cell if len(cell) <= 140 else cell[:137] + "..."
        out.append(f"| {cell} | {'measured: facts.json' if source == 'facts' else source} |")
    out += ["", "## Every number, and where it was measured", "",
            "Each `{{facts:...}}` a page shows, its value as shown, and how it is measured: "
            "`scripts/site_facts` runs the engine itself (`--ven`, `--ven-csharp`) and reads the "
            "gate's output (`--budgets`) and the games' repositories (`--caravan`, `--scrap-riot`), "
            "and writes `docs/site/facts.json`.", "",
            "| Fact | Shown as | Measured by |", "| --- | --- | --- |"]
    how = {
        "engine": "`frost --version`",
        "measured": "the day `scripts/site_facts` ran",
        "protocol_commands": "`frost protocol`, one line a command",
        "command_count": "`frost help`, which names every command that `frost` runs",
        "error_codes": "`frost reference --all`, every `E` and `W` code it names",
        "template_count": "`frost new --list`",
        "templates": "each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json`",
        "empty_game": "the blank template exported with `frost export web` and `desktop`",
        "caravan": "Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file",
        "scrap_riot": "Scrap Riot's repository, read only: its scripts and the `replay` of its project file",
        "budgets": ((facts or {}).get("budgets") or {}).get("source", "the gate's budgets stage"),
        "csharp_web": "`frost export web fixtures/csharp/again/game.toml` with C#, the gate's own measure",
        "mcp_tools": "`frost mcp`'s `tools/list`",
        "perf": "`scripts/perf` with a release build of `frost`, read by `scripts/site_facts --perf`: the machine, chip and build it measured on",
    }
    def measured_by(fact):
        # A record that says how it was measured (the Performance page's, with its command,
        # machine, build, frame and load) says so for each of its numbers.
        record, said = facts or {}, None
        for part in fact.split(".")[:-1]:
            if isinstance(record, list):
                record = next((r for r in record if isinstance(r, dict) and r.get("name") == part), {})
            elif isinstance(record, dict):
                record = record.get(part, {})
            if isinstance(record, dict) and record.get("how"):
                said = record["how"]
        return (said or how.get(fact.split(".")[0], "docs/site/facts.json")).replace("|", "\\|")

    for fact, value in sorted(set(used)):
        out.append(f"| `{fact}` | {value} | {measured_by(fact)} |")
    out += ["", "## Code examples not pulled from a checked file", "",
            "Each block below is written in a page rather than included from a game or example "
            "that `frost check` and `frost test` pass. Move it into a checked file and include it "
            "with `::: include PATH` (or `PATH#REGION`).", "",
            f"{len(unsourced_examples)} blocks.", ""]
    for page, lang, first in unsourced_examples:
        out.append(f"- `{page}` ({lang or 'no language'}): `{first[:80]}`")
    path.write_text("\n".join(out) + "\n")
    return measured, documented, plain
