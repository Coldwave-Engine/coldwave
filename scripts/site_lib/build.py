"""Builds the documentation site from docs/: HTML pages, their Markdown twins, the agent
files and the search index. Deterministic: the same sources give the same bytes."""
import hashlib
import html
import json
import posixpath
import re
import shutil
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from datetime import datetime, timezone
from email.utils import format_datetime
from pathlib import Path

import nameless  # scripts/nameless.py: scripts/site puts scripts/ on the path

from . import claims, facts as factsheet, generated, highlight, md, page as template, showcase

SITE_FILES = {"llms.txt", "llms-full.txt", "search.json"}
MEDIA = (".png", ".svg", ".jpg", ".jpeg", ".gif", ".webp")


@dataclass
class Page:
    url: str
    text: str  # Markdown as written, includes expanded
    section: str
    audience: str
    src: str | None = None  # repo path, when the page is a file under docs/
    nav: str | None = None
    description: str = ""
    soon: bool = False
    child: bool = False  # reached from its section's page, not listed in the nav
    parent: str = ""  # a child's page in the nav
    hand: str | None = None  # a page whose body is hand-made HTML (docs/site/...), its text the twin
    made: bool = False  # generated from the binary at build time, never written by hand
    language: str = ""  # a page about one language ("luau"): no "C# coming" on its samples
    layout: str = ""  # "wide": the front page's full-width column, no sidebar or contents
    date: str = ""  # a post's day, YYYY-MM-DD: said on its card and in feed.xml

    @property
    def virtual(self):
        return f"docs/{self.url}.md"
    title: str = ""
    html: str = ""
    twin: str = ""
    headings: list = field(default_factory=list)


# A number with its unit said twice: "1.3 MB MB".
UNIT_TWICE = re.compile(r"\d\s*(KB|MB|GB|ms|kB)\s+\1\b")


class Site:
    def __init__(self, root, ven, base="", brand=None, cli=None, wordmark=None, accent=None, public_source=False):
        self.accent = accent
        # The source's repository (docs/site.toml `repository`) is named and linked only in a
        # build for after launch (`scripts/site --public-source`); the leak rule refuses it otherwise.
        self.public_source = public_source
        self.root = Path(root)
        self.ven = ven
        self.base = base.rstrip("/")
        self.config = tomllib.loads((self.root / "docs/site.toml").read_text())
        # The product and command names the sources are written with, and the ones this
        # build shows: a different pair renames every page as it is written.
        written = self.config.get("written", {})
        self.written_as = (written.get("brand", self.config["title"]), written.get("cli", "ven"))
        self.brand = brand or self.config.get("brand", self.written_as[0])
        self.cli = cli or self.config.get("cli", self.written_as[1])
        self.config["title"] = self.brand
        split, _, case = (wordmark or str(self.config.get("wordmark", ""))).partition(",")
        self.wordmark = (int(split) if split else 0, case)
        budgets = tomllib.loads((self.root / "budgets.toml").read_text())["api"]
        self.page_budget = budgets["script_reference_page_tokens"]
        self.core_budget = budgets["script_reference_core_tokens"]
        self.pages = []
        self.problems = []
        # Figures and Markdown twins are made before the games are exported.
        for demo in self.config.get("demo", []):
            if "page" in demo and "say" not in demo:
                result = self.demo_page(demo, "--preview")
                try:
                    fields = json.loads(result) if result else {}
                    if not isinstance(fields, dict):
                        raise ValueError()
                    for key in ("say", "keys", "poster", "touch"):
                        if key in fields and isinstance(fields[key], str):
                            demo.setdefault(key, fields[key])
                except (ValueError, TypeError):
                    self.problems.append(f"{demo['page']} --preview: expected a JSON object")
                for key in ("say", "keys", "poster"):
                    if not demo.get(key):
                        self.problems.append(f"{demo['page']} --preview: missing {key}")
                        demo[key] = ""
        self.media = {}
        self.lives = set()
        self.facts_used = []  # (fact, value as shown), for docs/site/CLAIMS.md
        self.planned = []
        # What the site states as numbers: measured from a release by scripts/site_facts.
        self.facts = factsheet.load(self.root / "docs/site/facts.json")
        self.claims = []
        self.unsourced = []
        said = subprocess.run([ven, "--version"], capture_output=True, text=True).stdout.strip() if Path(ven).is_file() else ""
        self.version = re.sub(r"^(ven|frost) ", "", said.split(" (")[0]) or "?"
        measured = self.facts.get("engine", {})
        if measured and f"{measured.get('version')} {measured.get('revision')}" != self.version:
            self.problems.append(f"docs/site/facts.json was measured from {measured.get('version')} "
                                 f"{measured.get('revision')}, the site is built with {self.version}: "
                                 "run scripts/site_facts with this ven")
        if self.facts and self.facts.get("agents") != factsheet.agents(self.root):
            self.problems.append(f"docs/site/facts.json's `agents` is not what {factsheet.RUNS} says now: "
                                 "run scripts/site_facts")
        self.stamp = f"{self.version}, {self.facts.get('measured', '')}".rstrip(", ")

    # ---- reading ----------------------------------------------------------------

    def read(self):
        for section in self.config["section"]:
            for entry in section["pages"]:
                if entry.get("planned"):
                    self.planned.append((section["title"], entry["url"], entry.get("src")))
                    continue
                if not self.reached(entry.get("since", "0")):
                    continue
                common = dict(section=section["title"], audience=section["audience"],
                              soon=section.get("soon", False))
                if "generated" in entry:
                    self.generate(entry, common)
                    continue
                src = "docs/" + entry["src"]
                text = self.sourced(self.expand((self.root / src).read_text(), src))
                text = factsheet.fill(text, self.facts, self.problems, src, self.facts_used)
                if section["audience"] in ("people", "agents"):
                    self.note_examples(src, text)
                if common["soon"]:
                    text = soon_banner(text)
                parts = split(text, self.page_budget)
                for n, part in enumerate(parts):
                    url = entry["url"] if n == 0 else f"{entry['url']}-{n + 1}"
                    self.pages.append(Page(url=url, text=part, src=src, nav=entry.get("nav") if n == 0 else None,
                                           description=entry.get("description", "") if n == 0 else "",
                                           child=n > 0, parent=entry["url"] if n else "",
                                           hand=entry.get("html") if n == 0 else None,
                                           layout=entry.get("layout", "") if n == 0 else "",
                                           date=entry.get("date", "") if n == 0 else "",
                                           language=entry.get("language", ""), **common))
        self.folder_pages()
        self.by_url = {p.url: p for p in self.pages}
        self.by_src = {}
        for p in self.pages:
            if p.src:
                self.by_src.setdefault(p.src, p)
        # A generated page is also reached from a written one as if it were docs/URL.md.
        for p in self.pages:
            self.by_src.setdefault(p.virtual, p)
        for p in self.pages:
            p.title = title_of(p.text) or p.url
            if not p.description:
                # a later part of a long page is described by what it holds, the page itself by its opening
                held = [md.plain(h) for h in re.findall(r"^#{2,3}\s+(.+?)\s*$", "\n".join(md.prose_lines(p.text)), re.M)]
                p.description = generated.holding(p.title, held) if p.child and held else first_sentence(p.text)

    def folder_pages(self):
        """Every folder in a page's address is a page too: /concepts lists the Concepts
        pages. A folder with no written page gets one made from its pages' titles and
        descriptions, with the section's intro from docs/site.toml."""
        urls = {p.url[: -len("/index")] if p.url.endswith("/index") else p.url for p in self.pages}
        intros = {s["title"]: s.get("intro", "") for s in self.config["section"]}
        pictured = {s["title"] for s in self.config["section"] if s.get("pictures")}
        self.section_url = {}
        self.door_pictures = []
        for folder in sorted({"/".join(u.split("/")[:i]) for u in urls for i in range(1, u.count("/") + 1)}):
            inside = [p for p in self.pages if p.url.startswith(folder + "/") and not p.child]
            if not inside:
                continue
            sections = [p.section for p in inside]
            section = max(set(sections), key=sections.count)
            if all(p.section == section for p in self.pages if p.url.startswith(folder + "/")) and folder.count("/") == 0:
                self.section_url.setdefault(section, folder)
            if folder in urls:
                continue
            sub = folder.split("/")[-1]
            title = section if folder.count("/") == 0 else sub.capitalize()
            lines = [f"# {title}", "", intros.get(section, "") if folder.count("/") == 0 else
                     ("Each recipe is a task an agent can follow from start to finish, with the commands it runs."
                      if sub == "recipes" else ""), "", "::: doors-grid"]
            # A section marked `pictures = true` in docs/site.toml shows on each card the
            # picture its page opens with, when every page has one.
            shown = folder.count("/") == 0 and section in pictured
            pictures = [self.first_picture(p) if shown else None for p in inside]
            if not all(pictures):
                pictures = [None] * len(inside)
            for p, picture in zip(inside, pictures):
                head = title_of(p.text) or p.url
                about = p.description or first_sentence(p.text)
                if p.date:
                    about = f"{day(p.date)}. {about}"
                key = len(self.door_pictures)
                if picture:
                    self.door_pictures.append(picture)
                lines += ["::: door"] + ([f"@@picture:{key}@@", ""] if picture else [])
                lines += [f"### [{head}]({posixpath.relpath(p.url, posixpath.dirname(folder) or '.')}.md)", "", about, ":::", ""]
            lines.append(":::")
            page = Page(url=folder, text="\n".join(lines) + "\n", section=section, audience=inside[0].audience,
                        description=intros.get(section, "") or f"The {title} pages.", child=True, made=True)
            page.folder = True  # a list of its section's pages, made here, not by the binary
            self.pages.append(page)
            self.section_url.setdefault(section, folder)

    def first_picture(self, p):
        """The picture a written page opens with (before its first section), as raw HTML for a
        generated page's card, or None."""
        top = p.text.split("\n## ", 1)[0]
        m = re.search(r"^!\[([^\]]*)\]\(([^)\s]+)\)\s*$", top, re.M)
        if not m or not p.src:
            return None
        repo = posixpath.normpath(posixpath.join(posixpath.dirname(p.src), m.group(2)))
        if not repo.lower().endswith(MEDIA) or not (self.root / repo).is_file():
            return None
        self.media[repo] = "files/" + re.sub(r"^fixtures/", "templates/", repo.removeprefix("docs/"))
        folder = posixpath.dirname(p.url)
        src = posixpath.relpath(self.media[repo], posixpath.dirname(folder) or ".")
        return f'<figure><img src="{src}" alt="{html.escape(m.group(1), quote=True)}" loading="lazy"></figure>'

    def generate(self, entry, common):
        kind = entry["generated"]
        if kind == "reference":
            made = generated.reference(self.ven)
            for n, (url, text, nav, about) in enumerate(made):
                name = url.split("/")[-1]
                self.pages.append(Page(url=url, text=text, src=f"docs/reference/{name}.md",
                                       nav=entry.get("nav") if n == 0 else nav, description=about,
                                       child=n > 0, parent=made[0][0] if n else "", made=True, **common))
            return
        if kind == "protocol":
            made = generated.protocol(self.ven, self.page_budget)
        elif kind == "cli":
            made = generated.cli(self.ven, self.page_budget)
        elif kind == "changelog":
            made = generated.changelog(self.root, self.page_budget)
        elif kind == "license":
            made = generated.license(self.root)
        elif kind == "errors":
            self.errors_entry = (entry, common)
            made = [(entry["url"], "# Error and warning codes\n", None, "Every error and warning code, linked to where it is explained.")]
        else:
            raise SystemExit(f"docs/site.toml: no generated pages called {kind!r}")
        for n, (url, text, nav, about) in enumerate(made):
            self.pages.append(Page(url=url, text=text, nav=entry.get("nav") if n == 0 else nav,
                                   description=about, child=n > 0, parent=made[0][0] if n else "",
                                   made=True, **common))

    def expand(self, text, src):
        """`::: include PATH` (from docs/): the file itself as a code block, so a sample
        on a page is the sample the examples check runs."""
        out, skipping, depth, opened = [], False, 0, []
        def inner_open(lines):
            """Whether a ::: section other than a kept `::: game` is open at the end of lines."""
            level = 0
            for l in lines:
                if re.match(r"^::: [a-z]", l):
                    level += 1
                elif l.strip() == ":::":
                    level -= 1
            return level > 0
        text = text.replace("{{games:summary}}", self.games_summary())
        for line in text.split("\n"):
            # `::: game NAME` ... `:::`: kept only when docs/site.toml `games` lists NAME.
            # `::: snippet PATH`: a Markdown part kept in its own file (the editor's "In the
            # editor" steps), its links and pictures rewritten to work from this page.
            if skipping:
                depth += 1 if re.match(r"^::: [a-z]", line) else -1 if line.strip() == ":::" else 0
                if depth == 0:
                    skipping = False
                continue
            gm = re.match(r"^::: game ([\w-]+)\s*$", line)
            if gm:
                if gm.group(1) in self.config.get("games", []):
                    opened.append(True)
                else:
                    skipping, depth = True, 1
                continue
            if line.strip() == ":::" and opened and opened[-1] is True and not inner_open(out):
                opened.pop()
                continue
            pm = re.match(r"^::: part ([a-z0-9-]+)\s*$", line)
            if pm:
                out.append(f"@@part:{pm.group(1)}@@")
                continue
            sn = re.match(r"^::: snippet (\S+\.md)\s*$", line)
            if sn:
                part = self.root / "docs" / sn.group(1)
                if not part.is_file():
                    self.problems.append(f"{src}: snippet {sn.group(1)} is not a file under docs/")
                    continue
                here, there = posixpath.dirname(src), posixpath.dirname("docs/" + sn.group(1))
                def moved(m, here=here, there=there):
                    url = m.group(2)
                    if re.match(r"^[a-z]+:|^#", url):
                        return m.group(0)
                    path, _, frag = url.partition("#")
                    path = posixpath.relpath(posixpath.normpath(posixpath.join(there, path)), here)
                    return f"{m.group(1)}({path}{'#' + frag if frag else ''})"
                out.append(re.sub(r"(!?\[[^\]]*\])\(([^)\s]+)\)", moved, part.read_text().rstrip("\n")))
                continue
            m = re.match(r"^::: include ([^\s#]+)(?:#([\w-]+))?(?: (\w+))?\s*$", line)
            if not m:
                out.append(line)
                continue
            path = self.root / "docs" / m.group(1)
            if not path.is_file():
                self.problems.append(f"{src}: includes {m.group(1)}, which is not a file under docs/")
                continue
            if not m.group(1).startswith("examples/"):
                self.problems.append(f"{src}: includes {m.group(1)}, which no check runs: put it in docs/examples/")
            lang = m.group(3) or {".luau": "lua", ".toml": "toml", ".cs": "cs", ".wgsl": "wgsl",
                                   ".sh": "sh"}.get(path.suffix, "")
            body = path.read_text().rstrip("\n")
            if m.group(2):
                region = re.search(r"^[^\n]*\bregion " + re.escape(m.group(2)) + r"\b[^\n]*\n(.*?)^[^\n]*\bendregion\b",
                                   body + "\n", re.MULTILINE | re.DOTALL)
                if not region:
                    self.problems.append(f"{src}: {m.group(1)} has no region {m.group(2)}")
                    continue
                body = region.group(1).rstrip("\n")
            shown = m.group(1).removeprefix("examples/")
            mark = "--" if lang == "lua" else "//" if lang in ("cs", "wgsl") else "#"
            out += [f"```{lang}", f"{mark} example: {shown}", body, "```"]
        return "\n".join(out)

    # ---- links ------------------------------------------------------------------

    def target(self, page, url):
        """Where a link written on a page goes: ("page", Page, fragment), ("media", path),
        ("repo", path), ("web", url) or ("broken", why)."""
        if re.match(r"^[a-z]+:", url):
            return ("web", url)
        path, _, fragment = url.partition("#")
        if not path:
            return ("page", page, fragment)
        if page.src:
            resolved = posixpath.normpath(posixpath.join(posixpath.dirname(page.src), path))
            alias = self.config.get("aliases", {}).get(resolved.removeprefix("docs/"))
            if alias:
                return ("page", self.by_url[alias], fragment)
            if resolved in self.by_src:
                return ("page", self.by_src[resolved], fragment)
            if resolved.removeprefix("docs/") in SITE_FILES or resolved.removeprefix("docs/") in self.demo_pages():
                return ("site", resolved.removeprefix("docs/"))
            full = self.root / resolved
            if resolved.lower().endswith(MEDIA) and full.is_file():
                return ("media", resolved)
            if not resolved.startswith("..") and full.exists():
                return ("repo", resolved)
            return ("broken", f"{path} is not a page, a picture or a file of the repository")
        resolved = posixpath.normpath(posixpath.join(posixpath.dirname(page.url), path))
        if resolved.endswith(".md") and resolved[:-3] in self.by_url:
            return ("page", self.by_url[resolved[:-3]], fragment)
        return ("broken", f"{path} is no page of the site")

    def href(self, page, url, twin):
        kind, *rest = self.target(page, url)
        here = posixpath.dirname(page.url)
        if kind == "web":
            return rest[0]
        if kind == "page":
            other, fragment = rest
            if fragment and other.src and fragment not in {h[2] for h in other.headings}:
                other = next((q for q in self.pages if q.src == other.src
                              and fragment in {h[2] for h in q.headings}), other)
            if fragment and fragment not in {h[2] for h in other.headings} and other.headings:
                problem = f"{page.url}: {url}: no heading #{fragment} on {other.url}"
                if problem not in self.problems:
                    self.problems.append(problem)
            if other is page and not twin:
                return "#" + fragment
            rel = posixpath.relpath(other.url + (".md" if twin else ".html"), here or ".")
            return rel + ("#" + fragment if fragment else "")
        if kind == "media":
            # Pictures keep their names but not the source tree's folders.
            self.media[rest[0]] = "files/" + re.sub(r"^fixtures/", "templates/", rest[0].removeprefix("docs/"))
            return posixpath.relpath(self.media[rest[0]], here or ".")
        if kind == "repo":
            return None
        if kind == "site":
            return posixpath.relpath(rest[0], here or ".")
        problem = f"{page.src or page.url}: link {url}: {rest[0]}"
        if problem not in self.problems:
            self.problems.append(problem)
        return None

    # ---- making -----------------------------------------------------------------

    def csharp_names(self):
        """Luau's calls and their names in C#, from the engine's parity table, which its tests
        hold to both languages; and the Luau calls a game in C# cannot make yet."""
        # The table is `frost reference csharp.calls` (the engine's own, held by its tests);
        # what C# cannot call yet is docs/reference/csharp.md's "Not yet in C#".
        text = generated.said(self.ven, "reference", "csharp.calls") + "\n" + (self.root / "docs/reference/csharp.md").read_text()
        names = {}
        for luau, cs in re.findall(r"^\| `([a-z_][\w.]*)` \| `([A-Z][\w]*(?:\.[A-Z]\w*)?)", text, re.M):
            if luau not in ("data", "library", "state"):
                names[luau] = cs
        missing = tuple(f"{prefix}." for prefix in re.findall(r"\(`(\w+)\.\*`", text.split("## Not yet in C#", 1)[-1]))
        for luau in list(names):
            if luau.startswith(missing):
                del names[luau]
        return names, missing

    def render(self):
        self.landing()
        for p in self.pages:
            p.text = public(self.renamed(self.name_compiler(p.text)))
            p.title = title_of(p.text) or p.title
            p.description = public(self.renamed(self.name_compiler(p.description)))
            if p.nav:
                p.nav = self.renamed(self.name_compiler(p.nav))
        # Two passes: headings first, so a link's #fragment can be checked against them.
        for p in self.pages:
            _, p.headings = md.render(p.text, lambda url: None)
        if hasattr(self, "errors_entry"):
            self.make_errors()
        md.NAMES, md.LUAU_ONLY = self.csharp_names()
        md.STATS.update(pairs=0, luau_only=0, csharp=[], wrapped=[])
        checked_cs = [f.read_text() for folder in ("docs/examples", "fixtures/csharp")
                      for f in sorted((self.root / folder).rglob("*.cs"))]
        def squash(code):
            return "\n".join(l.strip() for l in code.strip().split("\n") if l.strip())
        checked_cs = [squash(c) for c in checked_cs]
        self.languages = []
        for p in self.pages:
            before = len(md.STATS["csharp"]), md.STATS["pairs"], md.STATS["luau_only"], len(md.STATS["wrapped"])
            p.html, p.headings = md.render(p.text, lambda url, p=p: self.href(p, url, False),
                                           collapse=p.audience == "people" and not p.made,
                                           bilingual=not p.language)
            for line in md.STATS["wrapped"][before[3]:]:
                self.problems.append(f"{p.url}: a line of prose begins as a numbered list does (`46.`, `3)`), so "
                                     f"it shows as one: wrap the line before it elsewhere: {line[:60]!r}")
            for body in md.STATS["csharp"][before[0]:]:
                shown = squash(re.sub(r"^// example: \S+\n", "", body.strip() + "\n"))
                if not any(shown in c for c in checked_cs):
                    self.problems.append(f"{p.url}: a C# sample that no checked file holds (put it in docs/examples/ "
                                         f"and check it with --ven-csharp): {shown[:60]!r}")
            pairs, only = md.STATS["pairs"] - before[1], md.STATS["luau_only"] - before[2]
            if pairs or only:
                self.languages.append((p.url, pairs, only))
            if p.hand:
                p.html = self.hand_page(p)
            # `::: part NAME` on a Markdown page: the shared hand-made piece, in place.
            p.html = re.sub(r"<p>@@part:([a-z0-9-]+)@@</p>", lambda m, p=p: self.hand_html(self.part(m.group(1), p.src or p.url), p.src or p.url), p.html)
            # `@@demo:NAME@@` and `@@live:NAME@@`: a recorded run's film, or a game played in the
            # page, from docs/site/demos.toml.
            p.html = re.sub(r"<p>@@(demo|live):([a-z0-9-]+)@@</p>", lambda m, p=p: self.figure(m.group(1), m.group(2), p), p.html)
            # `@@play:NAME@@`: a game played in the page, the front page's own component.
            p.html = re.sub(r"<p>@@play:([a-z0-9-]+)@@</p>",
                            lambda m, p=p: self.play_figure(m.group(1), "../" * p.url.count("/"), p.src or p.url), p.html)
            # `@@showcase:new@@` and `@@showcase:all@@`: the Showcase's cards (docs/site/showcase.toml).
            p.html = re.sub(r"<p>@@showcase:([a-z]+)@@</p>", lambda m, p=p: showcase.html(self, m.group(1), p), p.html)
            # A generated section page's card picture (`folder_pages`).
            p.html = re.sub(r"<p>@@picture:(\d+)@@</p>", lambda m: self.door_pictures[int(m.group(1))], p.html)
            # A picture NAME-dark.EXT with a NAME-light.EXT beside it: both, the page's theme shows one.
            p.html = re.sub(r'<img src="([^"]*)-dark\.(webp|png|jpg)"([^>]*)>', lambda m, p=p: self.themed(m, p), p.html)
            for m in re.finditer(r"<code>(.*?)</code>", p.html, re.S):
                text = re.sub(r"<[^>]+>", "", m.group(1))
                if not p.made and "<span" not in m.group(1) and len(text) > 2 and re.search(r"[A-Za-z0-9]", text):
                    self.problems.append(f"{p.url}: code with no colour: {text[:60]!r}")
            if p.made and not getattr(p, "folder", False):
                p.html += (f'\n<p class="stamp">Written by the engine itself: {template.esc(self.brand)} '
                           f'{template.esc(self.stamp)}.</p>')
            twin = re.sub(r"^@@(part:[a-z0-9-]+|picture:\d+)@@\n?", "", p.text, flags=re.M)
            twin = re.sub(r"^@@(demo|live):([a-z0-9-]+)@@$", lambda m, p=p: self.figure_text(m.group(1), m.group(2), p), twin, flags=re.M)
            twin = re.sub(r"^@@play:([a-z0-9-]+)@@$", lambda m: self.play_text(m.group(1)), twin, flags=re.M)
            twin = re.sub(r"^@@showcase:([a-z]+)@@$", lambda m: showcase.text(self, m.group(1)), twin, flags=re.M)
            p.twin = md.rewrite_links(md.without_sections(twin), lambda url, p=p: self.href(p, url, True))
            used = generated.tokens(p.twin)
            # A page the binary wrote is held to the budget by `frost budgets`, in the engine's own
            # count of its own text; the site's lead and stamp around it are not the engine's.
            if used > self.page_budget and not p.made:
                self.problems.append(f"{p.url}: {used} tokens, over the page budget of {self.page_budget}")

    def themed(self, m, p):
        here = posixpath.dirname(p.url) or "."
        dark_dest = posixpath.normpath(posixpath.join(here, f"{m.group(1)}-dark.{m.group(2)}"))
        source = next((s for s, d in self.media.items() if d == dark_dest), None)
        light = source and source.replace(f"-dark.{m.group(2)}", f"-light.{m.group(2)}")
        if not light or not (self.root / light).is_file():
            return m.group(0)
        self.media[light] = dark_dest.replace(f"-dark.{m.group(2)}", f"-light.{m.group(2)}")
        rest = m.group(3)
        return (f'<img class="theme-dark" src="{m.group(1)}-dark.{m.group(2)}"{rest}>'
                f'<img class="theme-light" src="{m.group(1)}-light.{m.group(2)}"{rest}>')

    def demos(self):
        if not hasattr(self, "_demos"):
            self._demos = tomllib.loads((self.root / "docs/site/demos.toml").read_text())
        return self._demos

    def figure(self, kind, name, p):
        """A demo's figure: its poster with a button that plays the film in place (site.js),
        or a live game's (lightbox.js), its files copied beside the page's."""
        here = posixpath.dirname(p.url) or "."
        esc = template.esc
        d = self.demos().get(kind, {}).get(name)
        if d is None:
            self.problems.append(f"{p.src or p.url}: @@{kind}:{name}@@ is not in docs/site/demos.toml")
            return ""
        if kind == "live":
            folder = f"live/{name}"
            if not (self.root / "docs/site" / folder / "index.html").is_file():
                self.problems.append(f"{p.src}: @@live:{name}@@ has no docs/site/{folder}/index.html")
            self.lives.add(name)
            at = posixpath.relpath(folder, here)
            return (f'<figure class="live" data-live="{at}/index.html" data-loop="{d["loop"]}">\n'
                    f'  <div class="live-box">\n'
                    f'    <img class="live-poster" src="{at}/{d["poster"]}" width="{d["width"]}" height="{d["height"]}" alt="{esc(d["alt"])}">\n'
                    f'    <button type="button" class="live-go" hidden>Play it here</button>\n'
                    f'    <p class="live-readout" aria-live="off"><span>step <b class="live-step">000</b></span><span>checksum <b class="live-sum">----------------</b></span><span class="live-same"></span></p>\n'
                    f'  </div>\n  <figcaption>{esc(d["caption"])}</figcaption>\n</figure>')
        for key in ("film", "poster"):
            src = "docs/" + d[key]
            if not (self.root / src).is_file():
                self.problems.append(f"docs/site/demos.toml: {name}: {src} is missing")
            self.media[src] = "files/" + d[key]
        film = posixpath.relpath("files/" + d["film"], here)
        poster = posixpath.relpath("files/" + d["poster"], here)
        say = esc(d["say"])
        if d.get("checksum"):
            say += f' · checksum <code>{highlight.inline(d["checksum"])}</code>'
        return (f'<figure class="demo{" demo-small" if d.get("small") else ""}" data-demo="{name}" style="--ar: {d["ar"]}" data-film="{film}" '
                f'data-from="{d["start"]}" data-steps="{d["steps"]}" data-rate="{d["rate"]}">'
                f'<button type="button" class="demo-go" aria-label="{esc(d["label"])}">'
                f'<img src="{poster}" alt="{esc(d["alt"])}" width="{d["width"]}" height="{d["height"]}" loading="lazy">'
                f'<span class="demo-cue"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5.5v13l11-6.5z"/></svg>'
                f'{esc(d["cue"])}</span></button><figcaption><span class="demo-say">{say}</span>'
                f'<span class="demo-at" aria-live="off"></span></figcaption></figure>')

    def figure_text(self, kind, name, p):
        """The same figure in a page's Markdown twin: the poster and what it shows."""
        d = self.demos().get(kind, {}).get(name)
        if d is None:
            return ""
        if kind == "live":
            return f"{d['caption']} (Played at /live/{name}/.)"
        here = posixpath.dirname(p.src or "x") or "."
        tail = f" · checksum `{d['checksum']}`" if d.get("checksum") else ""
        return f"![{d['alt']}]({posixpath.relpath('docs/' + d['poster'], here)})\n\n{d['say']}{tail}"

    def sourced(self, text):
        """`<!--source-->...<!--/source-->` kept only in a build with the source public
        (`--public-source`), `<!--no-source-->...<!--/no-source-->` only without it, and
        `{{repository}}` the engine's repository (docs/site.toml `[links] github`), and
        `{{editor_repository}}` the editor's (`[links] editor`).
        `<!--since 0.6-->...<!--/since-->` is kept from that version of the engine on, and
        `<!--before 0.6-->...<!--/before-->` until it: what is new in a version waits for it."""
        for word, kept in (("since", True), ("before", False)):
            text = re.sub(rf"<!--{word} ([\d.]+)-->\n?(.*?)<!--/{word}-->\n?",
                          lambda m: m.group(2) if self.reached(m.group(1)) == kept else "", text, flags=re.S)
        gone = "no-source" if self.public_source else "source"
        text = re.sub(r"<!--" + gone + r"-->.*?<!--/" + gone + r"-->\n?", "", text, flags=re.S)
        text = re.sub(r"<!--/?(?:no-)?source-->\n?", "", text)
        text = text.replace("{{editor_repository}}", self.config["links"]["editor"]["url"])
        return text.replace("{{repository}}", self.config["links"]["github"]["url"])

    def reached(self, version):
        """Whether the engine the site's facts were measured from is `version` or later."""
        parts = lambda v: [int(n) for n in v.split(".")]
        return parts(self.facts["engine"]["version"]) >= parts(version)

    def landing(self):
        """The front page as published: every block's source checked (listed in
        docs/site/CLAIMS.md) and its facts filled. Made once."""
        if not hasattr(self, "_landing"):
            where = "docs/site/landing/index.html"
            body = (self.root / where).read_text().replace("{{header}}", template.top(self, "/", clean=True, lang=False))
            body = self.sourced(body)
            body = body.replace("{{help}}", template.help_block(self)).replace("{{footer}}", template.footer(self, "/", clean=True))
            body = body.replace("{{elsewhere}}", template.outside_list(self))
            body = body.replace("{{doors}}", template.doors("/", clean=True))
            body = re.sub(r"@@play:([a-z0-9-]+)@@", lambda m: self.play_figure(m.group(1), "/", where), body)
            problems, found = claims.check(self.root, body)
            self.claims += found
            problems += claims.sizes(body)
            body = claims.quoted(self.root, body, problems)
            self.problems += [f"{where}: {x}" for x in problems]
            body = factsheet.fill(body, self.facts, self.problems, where, self.facts_used)
            self.publish_files(body, where, "/")
            # the recorded story is the binary's own words, under the command's name today
            self._landing = public(unsourced(self.renamed(body)))
        return self._landing

    def make_errors(self):
        """The error index is made from every other page, so it comes after their headings."""
        entry, common = self.errors_entry
        at = next(i for i, p in enumerate(self.pages) if p.url == entry["url"])
        listed = [(p.url, p.title, p.text, p.headings) for p in self.pages if not p.url.startswith(entry["url"])]
        made = generated.errors(listed, self.page_budget)
        pages = []
        for n, (url, text) in enumerate(made):
            p = Page(url=url, text=text, nav=entry.get("nav") if n == 0 else None, child=n > 0,
                     parent=made[0][0] if n else "", **common)
            p.title = title_of(text)
            p.description = (f"{p.title}, each linked to where it is explained." if n else
                             "Every error and warning code, linked to where it is explained.")
            _, p.headings = md.render(text, lambda url: None)
            pages.append(p)
        self.pages[at:at + 1] = pages
        for p in pages:
            self.by_url[p.url] = p
            self.by_src[p.virtual] = p

    def nav(self):
        sections = []
        for section in self.config["section"]:
            pages = [p for p in self.pages if p.section == section["title"] and not p.child]
            if pages:
                sections.append((section["title"], section["audience"], pages))
        return sections

    def reel_cut(self):
        """The reel cut this build shows: docs/site.toml `reel` names one of `[reel_cuts]`."""
        name = self.config.get("reel", "caravan")
        cut = dict(self.config.get("reel_cuts", {}).get(name, {}), name=name)
        hidden = [g for g in cut.get("games", []) if g not in self.config.get("games", [])]
        if hidden:
            self.problems.append(f"docs/site.toml: the reel {name!r} shows {', '.join(hidden)}, which `games` does not list")
        for ext in ("mp4", "webm"):
            if not (self.root / f"docs/media/reel/{name}.{ext}").is_file():
                self.problems.append(f"docs/site.toml: reel = {name!r} but docs/media/reel/{name}.{ext} is missing")
        return cut

    def hand_page(self, p):
        """A hand-made page body: its pictures under `files/` are copied like a Markdown
        page's, and every other address it names is checked once the site is written."""
        body = (self.root / "docs" / p.hand).read_text()
        self.claims = []
        return self.hand_html(body, p.hand)

    def games_summary(self):
        """The shown games as one phrase: "a, b and c", from site.toml's games and game_lines."""
        lines = [self.config.get("game_lines", {}).get(g, g) for g in self.config.get("games", [])]
        return lines[0] if len(lines) == 1 else ", ".join(lines[:-1]) + " and " + lines[-1] if lines else ""

    def part(self, name, where):
        """docs/site/parts/NAME.html: a piece of hand-made page shared by pages."""
        path = self.root / "docs/site/parts" / f"{name}.html"
        if not path.is_file():
            self.problems.append(f"{where}: no part {name} (docs/site/parts/{name}.html)")
            return ""
        return path.read_text()

    def hand_html(self, body, where):
        """Hand-made HTML as published: its parts in place, every block's source checked,
        facts filled, logos drawn, code coloured, its pictures copied."""
        p = type("Hand", (), {"hand": where})
        body = re.sub(r"\{\{part:([a-z0-9-]+)\}\}", lambda m: self.part(m.group(1), where), body)
        body = body.replace("{{games:summary}}", self.games_summary())
        problems, found = claims.check(self.root, body)
        self.claims += found
        self.problems += [f"{p.hand}: {x}" for x in problems + claims.fusion(self.root, body)]
        body = self.pieces(body, p.hand)
        body = factsheet.fill(body, self.facts, self.problems, p.hand, self.facts_used)
        body = re.sub(r"\{\{logo:([a-z0-9-]+)\}\}", lambda m: template.logo(self, m.group(1)), body)
        cut = self.reel_cut()
        # A game the site does not show (docs/site.toml `games`) is left out, whole.
        shown = self.config.get("games", [])
        body = re.sub(r'\s*<(li|article|button|section|figure)(?= [^>]*data-game="([\w-]+)")([^>]*)>(.*?)</\1>', lambda m: m.group(0).replace(f' data-game="{m.group(2)}"', "") if m.group(2) in shown else "", body, flags=re.S)
        body = re.sub(r"\{\{reel:([a-z_]+)\}\}", lambda m: html.escape(str(cut[m.group(1)])), body)
        # Code written straight into the page is coloured like code everywhere else.
        body = re.sub(r"<code>([^<]*)</code>", lambda m: "<code>" + md.highlight.inline(html.unescape(m.group(1))) + "</code>", body)
        self.publish_files(body, p.hand)
        return public(unsourced(body))

    def pieces(self, body, where):
        """`{{code:examples/NAME/FILE.cs 1-7}}` in hand-made HTML: those lines of an example's own
        file, coloured. The pieces of a file must be the whole of it in its order (only blank
        lines left out), so no note stands beside other lines once the file has changed."""
        at = {}
        def piece(m):
            name, first, last = m.group(1), int(m.group(2)), int(m.group(3))
            lines = (self.root / "docs" / name).read_text().rstrip("\n").split("\n")
            left_out = lines[at.get(name, 0):first - 1]
            if first <= at.get(name, 0) or last > len(lines) or any(l.strip() for l in left_out):
                self.problems.append(f"{where}: {name}: lines {first}-{last} do not go on from line {at.get(name, 0)}")
            at[name] = last
            return highlight.colour("\n".join(lines[first - 1:last]), "cs")
        body = re.sub(r"\{\{code:(examples/[\w./-]+\.cs) (\d+)-(\d+)\}\}", piece, body)
        for name, last in at.items():
            if last != len((self.root / "docs" / name).read_text().rstrip("\n").split("\n")):
                self.problems.append(f"{where}: {name} is shown to its line {last}, not to its end")
        return body

    def publish_files(self, body, where, lead=""):
        """The repository's files a hand-made page names under files/ (`lead` is "/" on the
        front page, which names them from the root): each is published there."""
        for path in re.findall(r'(?<![\w-])(?:src|href|poster|data-poster|data-webm)="' + lead + r'files/([^"#?]+)"', body):
            source = next((c for c in ("docs/" + path, path, re.sub(r"^templates/", "fixtures/", path))
                           if (self.root / c).is_file()), None)
            if source:
                self.media[source] = "files/" + path
            else:
                self.problems.append(f"{where}: files/{path} is not a file of the repository")

    def check_hand(self, out):
        for p in self.pages:
            if not p.hand:
                continue
            here = (out / p.url).parent
            for ref in re.findall(r'(?<![\w-])(?:src|href|poster|data-poster|data-reel)="([^"]+)"', p.html):
                path = ref.split("#")[0].split("?")[0]
                if not path or re.match(r"^[a-z]+:", path):
                    continue
                if not any((here / c).exists() for c in (path, path + ".html", path.rstrip("/") + "/index.html")):
                    self.problems.append(f"{p.hand}: {ref} is not in the site")

    def renamed(self, text):
        """Text under the build's names: the product (any case, so headings' anchors follow),
        the command, and the names built from it (`ven_player`, `VEN_CACHE`)."""
        brand, cli = self.written_as
        if brand != self.brand:
            text = re.sub(r"(?<![\w/])" + re.escape(brand) + r"(?![\w])", self.brand, text)
            text = re.sub(r"(?<![\w/])" + re.escape(brand.lower()) + r"(?![\w])", self.brand.lower(), text)
        if cli != self.cli:
            text = re.sub(r"(?<![\w./-])" + re.escape(cli) + r"(?![\w-])", self.cli, text)
            text = re.sub(r"(?<=#)" + re.escape(cli) + r"-", self.cli + "-", text)
            text = re.sub(r"(?<![\w])\." + re.escape(cli) + r"/", "." + self.cli + "/", text)
            text = re.sub(r"(?<![A-Za-z0-9])(lib)?" + re.escape(cli) + r"_", lambda m: (m.group(1) or "") + self.cli + "_", text)
            text = re.sub(r"(?<![\w])" + re.escape(cli.upper()) + r"_", self.cli.upper() + "_", text)
        # The engine's example games are named, not their place in its source tree.
        text = re.sub(r"`fixtures/\*/shots`", "the examples' `shots` folders", text)
        text = re.sub(r"`(?:fixtures|demos|stress)/`", "the engine's own games", text)
        text = re.sub(r"`(?:fixtures|docs/examples|demos)/([^`]+)`", r"the engine's `\1` example", text)
        text = re.sub(r"(?<![\w/.\[])(?<!\]\()(?:fixtures|docs/examples|demos)/([\w*./-]+)", r"the engine's \1 example", text)
        return text

    def cli_note(self, markdown):
        brand, cli = self.written_as
        if cli == self.cli:
            return ""
        if markdown:
            return (f"> **Note.** The command is `{cli}` in today's builds and becomes `{self.cli}` at "
                    f"launch, and so do the names built from it.\n")
        return (f'<blockquote class="callout note"><p><strong>Note.</strong> The command is <code>{cli}</code> '
                f"in today's builds and becomes <code>{self.cli}</code> at launch, and so do the names built "
                "from it.</p></blockquote>")

    def rename(self, out):
        """Every page, twin, index and llms file under the build's names, when they are
        not the ones the sources are written with. A page that shows the command says once
        what it is called today. Paths and file names keep theirs."""
        brand, cli = self.written_as
        if (brand, cli) == (self.brand, self.cli):
            return
        shown = re.compile(r"(?<![\w./-])" + re.escape(self.cli) + r"(?![\w-])")
        for path in out.rglob("*"):
            if path.suffix not in (".html", ".md", ".txt", ".json", ".js") or path.name == "site.js":
                continue
            if {"play", "live", "home"} & set(path.relative_to(out).parts):
                continue
            text = self.renamed(path.read_text())
            text = text.replace("<!--cli-note-->", "")
            path.write_text(text)

    def check_output(self, out):
        """What a public pre-launch site must not show, in any file, text or binary: links to
        the source or its repositories, their names, the old product and command names, and
        any dotfile but .assetsignore."""
        # Every folder in a page's address is a page as well, and every address the site
        # links to answers: crawled through scripts/site_preview, which serves as the host does.
        for page_file in Path(out).rglob("*.html"):
            parts = page_file.relative_to(out).with_suffix("").parts
            if parts[0] in ("live", "play"):  # a game played in a page is an export, not a page
                continue
            for i in range(1, len(parts)):
                folder = Path(out, *parts[:i])
                if not (folder.with_suffix(".html").is_file() or (folder / "index.html").is_file()):
                    self.problems.append(f"/{'/'.join(parts[:i])} is in a page's address but is no page")
        crawled = subprocess.run([sys.executable, "-I", str(self.root / "scripts/site_preview"), str(out), "--crawl"],
                                 capture_output=True, text=True)
        if crawled.returncode:
            self.problems += [f"crawl: {line}" for line in crawled.stdout.splitlines()[:-1][:20]]
        allowed = tuple(self.config.get("allowed_links", []))
        shown = [url.split("github.com/")[-1] for _, _, url in template.outside(self) if "github.com/" in url]
        allowed += tuple(shown)
        repository = shown[0].split("/")[0] if shown else ""
        github = re.compile(r"github\.com/(?!(?:" + "|".join(map(re.escape, allowed)) + r"))" if allowed else r"github\.com")
        # The company's name, which the licence and its notice carry (Copyright 2026 JOYDLE
        # INTERACTIVE LTD), is no repository's: only the bare word, as in an address, is.
        owner = re.escape(repository.encode()) if repository else b"(?!)"
        # `given_` is English, not the old name: a shader's function (`given_back`) is text in a player.
        names = re.compile(rb"vendetta|(?<!gi)ven_|(?<!github\.com/)(?!" + owner + rb"/)joydle(?!\s+interactive\b)", re.I)
        compiler_old = re.compile(r"\bFifth\b|[-/]fifth\b|\bFIFTH\b")
        source_paths = re.compile(r"docs/examples|(?<![\w/])demos/|fixtures/")
        old = re.compile(r"(?<![\w./#-])" + re.escape(self.written_as[1]) + r"(?![\w-])") if self.cli != self.written_as[1] else None
        # How the engine is made is not what a page tells a game's maker: an issue of the
        # tracker `public` did not take out, and each of docs/site.toml's `internal` words.
        internal = [re.compile(ISSUE)] + [re.compile(words) for words in self.config.get("internal", [])]
        cases = self.config.get("internal_cases", {})
        for text in cases.get("refused", []):
            if not any(words.search(text) for words in internal):
                self.problems.append(f"docs/site.toml: `internal` lets {text!r} through, which `internal_cases` refuses")
        for text in cases.get("allowed", []):
            if any(words.search(text) for words in internal):
                self.problems.append(f"docs/site.toml: `internal` refuses {text!r}, which `internal_cases` allows")
        for path in sorted(out.rglob("*")):
            rel = path.relative_to(out)
            if any(part.startswith(".") for part in rel.parts) and str(rel) != ".assetsignore":
                self.problems.append(f"{rel}: a dotfile in the site folder, which would be uploaded")
            if path.is_dir():
                continue
            raw = path.read_bytes()
            m = names.search(raw)
            if m and path.suffix in (".mp4", ".webm", ".jpg", ".png", ".webp"):
                # A name is text: in a film's or a picture's compressed bytes, only a match
                # among readable characters (its metadata) counts, not four bytes by chance.
                m = next((n for n in names.finditer(raw)
                          if re.fullmatch(rb"[\x20-\x7e]{4}", raw[max(0, n.start() - 4):n.start()])
                          and re.fullmatch(rb"[\x20-\x7e]{4}", raw[n.end():n.end() + 4])), None)
            if m:
                self.problems.append(f"{rel}: the old name or a repository name: {raw[max(0, m.start() - 30):m.end() + 30]!r}")
            if path.suffix in (".html", ".md", ".txt", ".json", ".js", ".css", ".xml"):
                text = raw.decode("utf-8", "replace")
                m = github.search(text)
                # An export's licences name each library's own source, as its licence asks.
                if m and not (rel.parts[0] == "play" and rel.name == "licences.txt"):
                    self.problems.append(f"{rel}: a GitHub link: {text[max(0, m.start() - 30):m.end() + 40]!r}")
                m = compiler_old.search(text) if rel.name != "_redirects" else None
                if m:
                    self.problems.append(f"{rel}: the compiler's old name: {text[max(0, m.start() - 40):m.end() + 30]!r}")
                for words in self.config.get("refused", []):
                    if words.lower() in text.lower():
                        self.problems.append(f"{rel}: says {words!r}, which docs/site.toml refuses")
                # A size whose unit a template adds once more ("1.3 MB MB"): a filled fact
                # that carries its unit, written with the unit after it again.
                if rel.parts[0] not in ("play", "live"):
                    m = UNIT_TWICE.search(text)
                    if m:
                        self.problems.append(f"{rel}: a unit said twice: {text[max(0, m.start() - 30):m.end() + 10]!r}")
                if path.suffix not in (".js", ".css"):
                    read = html.unescape(re.sub(r"<[^>]+>", " ", text)) if path.suffix == ".html" else text
                    for m in (m for words in internal for m in [words.search(read)] if m):
                        self.problems.append(f"{rel}: how the engine is made, not what a game's maker reads "
                                             f"(docs/site.toml `internal`): {read[max(0, m.start() - 40):m.end() + 30]!r}")
                m = source_paths.search(text)
                if m:
                    self.problems.append(f"{rel}: a path only the source has: {text[max(0, m.start() - 40):m.end() + 30]!r}")
                m = old.search(text) if old and path.suffix != ".js" else None
                if m:
                    self.problems.append(f"{rel}: the old command: {text[max(0, m.start() - 40):m.end() + 30]!r}")

    def note_examples(self, src, text):
        """Code a page writes itself rather than including from a checked game or example:
        listed in docs/site/CLAIMS.md so it can be moved into one."""
        # A block inside a list's step is indented with it, and is listed all the same.
        for m in re.finditer(r"^[ \t]*```(\w+)\n(.*?)^[ \t]*```", text, re.MULTILINE | re.DOTALL):
            lang, body = m.group(1), m.group(2)
            if lang not in ("lua", "luau", "toml", "cs", "csharp", "json", "gdscript", "cpp", "wgsl"):
                continue
            first = body.strip().split("\n")[0]
            if re.match(r"^(--|//|#) example: ", first):
                continue
            self.unsourced.append((src, lang, first))

    def write_claims(self):
        if self.claims:
            brand = self.written_as[0]
            named = [(text.replace(brand, self.brand), source) for text, source in self.claims]
            return claims.write_list(self.root / "docs/site/CLAIMS.md", named, self.unsourced,
                                     f"{self.brand} {self.stamp}", self.facts_used, self.facts)

    def not_found(self, out, nav):
        """404.html: served for any address the site has not, at any depth, so its own
        links start at the site's root."""
        p = Page(url="404", text="# Not found", section="", audience="people",
                 description="This page is not here.")
        p.title = "Not found"
        p.html = ('<h1>Not found</h1>\n<p>There is no page at this address. It may have moved when '
                  'the docs were reorganised. Search above, or start from one of these:</p>\n<ul>'
                  '<li><a href="/docs/">The docs home</a></li><li><a href="/start/first-game">Your first game</a></li>'
                  '<li><a href="/reference/">The scripting reference</a></li><li><a href="/showcase">The showcase</a></li>'
                  '<li><a href="/">The front page</a></li></ul>' + template.help_list(self))
        body = template.clean_links(template.page(self, p, nav, None, None))
        body = re.sub(r'(href|src)="(?![a-z]+:|/|#)', r'\1="/', body)
        body = body.replace('<a href="/404.md">View this page as Markdown</a>', "")
        body = re.sub(r'<link rel="alternate"[^>]*>\n?', "", body)
        write(out / "404.html", body)
        brand, cli = self.written_as
        if (brand, cli) != (self.brand, self.cli):
            (out / "404.html").write_text((out / "404.html").read_text().replace(brand, self.brand))

    def name_compiler(self, text):
        """The C# compiler for the web under its name (site.toml's `compiler`), and the
        attribute that marks a class for it (`compiler_attribute`), in prose and in code.
        A list line that begins with the old attribute is about the old name itself: renamed
        it would say the attribute to use is going away, so it is left out."""
        written = self.config.get("written", {}).get("compiler")
        shown = self.config.get("compiler", written)
        attribute = self.config.get("compiler_attribute")
        text = text.replace("{{compiler:note}}", "")
        if not written or written == shown:
            return text
        if attribute:
            text = re.sub(r"(?m)^- `\[" + re.escape(written) + r"\]`.*\n(?:  .*\n)*", "", text)
            text = text.replace(f"[{written}]", f"[{attribute}]")
        text = re.sub(r"(?<=[-/])" + re.escape(written.lower()) + r"\b", shown.lower(), text)
        return re.sub(r"\b" + re.escape(written) + r"\b", shown, text)

    def sized(self, page_html, page):
        """Every picture with its width and height, so the page does not shift as it loads."""
        here = posixpath.dirname(page.url)
        sources = {dest: src for src, dest in self.media.items()}

        def one(m):
            tag = m.group(0)
            if " width=" in tag:
                return tag
            src = re.search(r'src="([^"]+)"', tag)
            if not src or re.match(r"^[a-z]+:", src.group(1)):
                return tag
            dest = posixpath.normpath(posixpath.join(here, src.group(1)))
            source = sources.get(dest)
            path = self.root / source if source else (self.root / "docs/media" / dest if dest.startswith("video/") else None)
            size = image_size(path) if path and path.is_file() else None
            return tag[:-1] + f' width="{size[0]}" height="{size[1]}">' if size else tag
        return re.sub(r"<img\b[^>]*>", one, page_html)

    def demo_pages(self):
        return [f"{d['path']}/index.html" for d in self.config.get("demo", [])]

    def demo_page(self, demo, argument):
        script = demo["page"]
        ran = subprocess.run([sys.executable, "-I", str(self.root / script), str(argument)],
                             capture_output=True, text=True)
        if ran.returncode:
            self.problems.append(f"the demo {demo['name']}: {script} failed:\n{ran.stdout}{ran.stderr}")
            return None
        return ran.stdout

    def export_demo(self, out):
        """Export each project, making a temporary copy first for a template.
        Keep both download sizes for its figures. The page script, when given,
        owns the preview and runs after the site's CSP and corner changes."""
        import tempfile
        self.played = {}
        for demo in self.config.get("demo", []):
            folder = out / demo["path"]
            if ("game" in demo) == ("template" in demo):
                self.problems.append(f"docs/site.toml: demo {demo['name']}: choose one of game and template")
                continue
            with tempfile.TemporaryDirectory() as temp:
                if "game" in demo:
                    game = self.root / demo["game"]
                else:
                    game = Path(temp) / demo["name"] / "game.toml"
                    made = subprocess.run([self.ven, "new", str(game.parent), "--template", demo["template"]],
                                          capture_output=True, text=True)
                    if made.returncode:
                        self.problems.append(f"the demo {demo['name']} could not be made:\n{made.stdout}{made.stderr}")
                        continue
                exported = subprocess.run([self.ven, "export", "web", "--verbose", str(game), "--out", str(folder)],
                                          capture_output=True, text=True)
                if exported.returncode:
                    self.problems.append(f"the demo {demo['name']} did not export for the web:\n{exported.stdout}{exported.stderr}")
                    continue
            said = exported.stdout + exported.stderr
            sizes = dict(re.findall(r"a browser (with WebGPU|without it \(WebGL2\)) downloads [\d,]+ bytes, ([\d,]+) with gzip", said))
            self.played[demo["name"]] = {("gpu" if k == "with WebGPU" else "gl"): int(v.replace(",", "")) for k, v in sizes.items()}
            # The site's policy runs no script written in a page (docs/site/deploy/_headers:
            # script-src 'self'), so the export's own script moves beside its page as page.js.
            page = folder / "index.html"
            text = page.read_text()
            scripts = re.findall(r"<script>(.*?)</script>", text, re.S)
            if len(scripts) != 1:
                self.problems.append(f"the demo {demo['name']}'s page has {len(scripts)} scripts written in it, where page.js takes one")
                continue
            # Games with their own page keep their own controls. The other
            # demos wear the engine's mark in the corner.
            script = scripts[0]
            if "page" not in demo:
                script, marked = self.marked(script)
                if not marked:
                    self.problems.append(f"the demo {demo['name']}'s page has no three dots in its corner for the engine's mark")
                    continue
            (page.parent / "page.js").write_text(script)
            text = text.replace(f"<script>{scripts[0]}</script>", '<script src="page.js"></script>')
            if "page" in demo:
                page.write_text(text)
                if self.demo_page(demo, folder) is None:
                    continue
            else:
                page.write_text(self.introduced(text, demo["path"], f"{demo['title']}: {demo['say']}", "home/" + demo["poster"]))
            # Check the final files, including anything the game's page added.
            found, _ = nameless.named([folder], self.root)
            self.problems.extend(f"the demo {demo['name']}'s export: {line}" for line in found)

    def introduced(self, text, path, about, picture):
        """A game's own page (an export, which has only a title) with what a search engine and
        a link's preview show of it: what it is in a sentence, and its poster."""
        esc, base = template.esc, self.config.get("site_url", "").rstrip("/")
        title = re.search(r"<title>(.*?)</title>", text)
        said = [f'<meta name="description" content="{esc(about)}">',
                f'<meta property="og:title" content="{title.group(1)} · {esc(self.config["title"])}">' if title else "",
                f'<meta property="og:description" content="{esc(about)}">']
        if base:
            said += [f'<link rel="canonical" href="{esc(base)}/{esc(path)}/">',
                     f'<meta property="og:image" content="{esc(base)}/{esc(picture)}">',
                     '<meta name="twitter:card" content="summary_large_image">']
        return text.replace("</title>", "</title>\n" + "\n".join(x for x in said if x), 1)

    def marked(self, script):
        """A demo page's script with the engine's mark in its corner in place of the three
        dots, and whether they were there. A build under another name than the drawings
        spell keeps the dots, as it keeps the brand's drawings out (page.logo)."""
        if self.config["title"] != self.config.get("brand_drawn", ""):
            return script, True
        source = (self.root / "crates/frost_platform/src/page.rs").read_text()
        mark = re.search(r'const MARK: &str = r##"(<svg .*?</svg>)"##;', source)
        dots = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12h.01M12 12h.01M18 12h.01"/></svg>'
        corner = '<button id="mark" aria-expanded="false" aria-label="Controls">'
        if not mark or script.count(corner + dots) != 1:
            return script, False
        return script.replace(corner + dots, corner + mark.group(1)), True

    def play_figure(self, name, root, where, small=False):
        """A game played in the page, `@@play:NAME@@` on the front page and in a Markdown page:
        one markup everywhere, from docs/site.toml's `demo` entry, which play.js plays. `root`
        is the way from the page to the site's top ("/" on the front page). Nothing of the
        game is fetched before its Play: its picture is a poster, and its download's size is said
        (`{{play:NAME.gpu}}`). Its control is in the picture's middle; on a `small` card it is
        a label in the corner, as a film's is, so the game's picture shows. On the front page
        a game takes the whole window (`data-whole`), and Esc leads back to the page. The
        button is disabled and its mark unseen until play.js is there to answer it."""
        esc = template.esc
        d = next((d for d in self.config.get("demo", []) if d["name"] == name), None)
        if d is None:
            self.problems.append(f"{where}: @@play:{name}@@ names no game of docs/site.toml's `demo`")
            return ""
        home = self.root / "docs/site/landing/home"
        if not (home / d["poster"]).is_file():
            self.problems.append(f"docs/site.toml: demo {name}: docs/site/landing/home/{d['poster']} is missing")
        whole = root == "/"
        title, size = esc(d["title"]), f"{{{{play:{name}.gpu}}}}"
        mark = (f'<span class="cw-mark{"" if small else " play-mark"}"><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.2 1.2v7.6L8.8 5z"/></svg>'
                f'<span class="play-word">Play{"" if small else " in your browser"} <i>&#183;</i> <span class="play-size">{size}</span></span></span>')
        if whole:
            mark = (f'<span class="btn solid play-mark"><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.2 1.2v7.6L8.8 5z"/></svg>'
                    f'<span class="play-word">Play it here, <span class="play-size">{size}</span></span></span>')
        picture = f'<img src="{root}home/{d["poster"]}" alt="" width="1280" height="720" loading="lazy">'
        said = d["keys"].replace("Esc pauses", "Esc leads back") if whole else d["keys"]
        keys = f'<span class="by-keys">{esc(said)}</span>'
        keys += f'<span class="by-touch">{esc(d["touch"])}</span>' if d.get("touch") else ""
        classes = "play" + (" mark-low" if d.get("low") else "")
        options = f' data-needs="{esc(d["needs"])}"' if d.get("needs") else ""
        options += " data-whole" if whole else ""
        return (f'<figure class="{classes}" id="{d.get("id", "play-" + name)}" data-name="{title}"{options} '
                f'data-src="{esc(d.get("src", ""))}" data-game="{root}{d["path"]}/index.html" data-gpu="{size}" '
                f'data-gl="{{{{play:{name}.gl}}}}">\n'
                f'  <div class="play-box">\n'
                f'    <button type="button" class="cw-press play-go" disabled aria-label="{title}, a picture until its player has arrived">'
                f'{picture}{mark}</button>\n'
                f'    <i class="play-line" aria-hidden="true"></i>\n'
                f'  </div>\n'
                f'  <figcaption class="film-say"><b>{title}</b><span class="play-say">{esc(d["say"])}</span>'
                f'<span class="play-keys" hidden>{keys}</span>'
                f'<button type="button" class="play-stop" hidden aria-label="Stop the game">Stop <svg viewBox="0 0 12 12" aria-hidden="true">'
                f'<path d="M2.5 2.5l7 7M9.5 2.5l-7 7"/></svg></button></figcaption>\n'
                f'</figure>')

    def play_text(self, name):
        """The same game in a page's Markdown twin: where it is played."""
        d = next((d for d in self.config.get("demo", []) if d["name"] == name), None)
        if d is None:
            return ""
        return f"{d['title']}: {d['say']} (Played in the page at /{d['path']}/.)"

    def fill_played(self, text, where="docs/site/landing/index.html"):
        """A page's `{{play:NAME.gpu}}` and `{{play:NAME.gl}}`: what the export of that game
        said each kind of browser downloads, with gzip."""
        def one(m):
            size = getattr(self, "played", {}).get(m.group(1), {}).get(m.group(2))
            if size is None:
                self.problems.append(f"{where}: {m.group(0)} names no game the site exported")
                return m.group(0)
            return f"{size / 1_000_000:.1f} MB"
        return re.sub(r"\{\{play:([a-z0-9-]+)\.(gpu|gl)\}\}", one, text)

    def write(self, out):
        out = Path(out)
        if out.exists():
            shutil.rmtree(out)
        out.mkdir(parents=True)
        nav = self.nav()
        # The games played in pages (docs/site.toml `demo`), exported here by `ven` first, so
        # each page that plays one says what it downloads.
        self.export_demo(out)
        order = [p for p in self.pages]
        for n, p in enumerate(order):
            prev = order[n - 1] if n else None
            nxt = order[n + 1] if n + 1 < len(order) else None
            page_html = template.clean_links(template.page(self, p, nav, prev, nxt))
            page_html = self.sized(page_html, p)
            if "{{play:" in page_html:
                page_html = self.fill_played(page_html, f"{p.src or p.url}")
            write(out / f"{p.url}.html", page_html)
            write(out / f"{p.url}.md", p.twin.rstrip("\n") + "\n")
        for src, dest in sorted(self.media.items()):
            (out / dest).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(self.root / src, out / dest)
        video = self.root / "docs/media/video"
        if video.is_dir():
            shutil.copytree(video, out / "video")
        # The reel: one cut, chosen in docs/site.toml, ships as video/reel.*. The other cut
        # stays in the repository and is never copied.
        cut = self.reel_cut()
        (out / "video").mkdir(exist_ok=True)
        for ext in ("mp4", "webm"):
            shutil.copyfile(self.root / f"docs/media/reel/{cut['name']}.{ext}", out / f"video/reel.{ext}")
        shutil.copyfile(self.root / f"docs/media/reel/{cut['name']}-poster.webp", out / "video/reel-poster.webp")
        social = self.config.get("social_image")
        if social and social.startswith("files/"):
            target = out / social
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(self.root / "docs" / social.removeprefix("files/"), target)
        self.check_hand(out)
        assets = self.root / "docs/site"
        for name in ("tokens.css", "style.css", "site.js", "theme.js", "reel.js", "lightbox.js", "play.js", "showcase.js"):
            shutil.copyfile(assets / name, out / name)
        (out / "fonts").mkdir(exist_ok=True)
        for font in sorted((assets / "fonts").glob("*.woff*")):
            shutil.copyfile(font, out / "fonts" / font.name)
        if self.accent:
            a = self.accent
            with open(out / "style.css", "a") as css:
                css.write(f"\n/* This build's accent */\n:root, :root[data-theme=\"light\"] {{ --accent-fill: {a}; "
                          f"--accent-soft: color-mix(in srgb, {a} 14%, transparent); }}\n"
                          f":root {{ --accent: {a}; --link: {a}; --tok-k: {a}; }}\n"
                          f".button.primary:hover, .get:hover {{ background: color-mix(in srgb, {a} 80%, white); "
                          f"border-color: color-mix(in srgb, {a} 80%, white); }}\n")
        shutil.copyfile(self.root / "docs/site/favicon.svg", out / "favicon.svg")
        (out / "brand").mkdir(exist_ok=True)
        for drawing in sorted((self.root / "docs/site/brand").iterdir()):
            shutil.copyfile(drawing, out / "brand" / drawing.name)
        for name in (".assetsignore", "_headers", "_redirects"):
            shutil.copyfile(self.root / "docs/site/deploy" / name, out / name)
        # The Worker's configuration lives beside the site folder, never in it, so wrangler's
        # own cache (.wrangler/) is made outside what is uploaded.
        config = (self.root / "docs/site/deploy/wrangler.jsonc").read_text()
        config = config.replace('"directory": "."', f'"directory": "./{out.name}"')
        (out.parent / "wrangler.jsonc").write_text(config)
        shutil.copyfile(self.root / "docs/site/deploy/worker.js", out.parent / "worker.js")
        self.not_found(out, nav)
        index = [search_entry(p) for p in self.pages]
        data = json.dumps(index, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
        write(out / "search.json", data + "\n")
        write(out / "search-index.js", "window.CW_SEARCH=" + data + ";\n")
        write(out / "llms.txt", self.llms())
        if any(p.date for p in self.pages):
            write(out / "feed.xml", self.feed())
        write(out / "llms-full.txt", self.llms_full())
        self.rename(out)
        # The games played in pages (`@@live:NAME@@`): each export as it is.
        for name in sorted(self.lives):
            shutil.copytree(self.root / "docs/site/live" / name, out / "live" / name)
            d, page = self.demos()["live"][name], out / "live" / name / "index.html"
            page.write_text(self.introduced(page.read_text(), f"live/{name}", d["about"], f"live/{name}/{d['poster']}"))
            found, _ = nameless.named([out / "live" / name], self.root)
            self.problems.extend(f"docs/site/live/{name}: {line}" for line in found)
        # The front page (docs/site/landing/README.md): it replaces / and brings home/ beside
        # it, after the renaming, which it does not need. Its claims were checked and its
        # facts filled as the pages were made (`landing`).
        landing = self.root / "docs/site/landing"
        if (landing / "index.html").is_file():
            write(out / "index.html", self.fill_played(self.landing()))
            if (out / "home").exists():
                shutil.rmtree(out / "home")
            shutil.copytree(landing / "home", out / "home")
        self.check_output(out)
        used = generated.tokens(self.llms())
        if used > self.core_budget:
            self.problems.append(f"llms.txt: {used} tokens, over the core budget of {self.core_budget}")

    def feed(self):
        """feed.xml: the dated pages (the blog's posts), newest first, as RSS 2.0."""
        base = (self.config.get("docs_url") or self.config.get("site_url", "")).rstrip("/")
        name = self.config["title"]
        items = "".join(
            f"<item><title>{html.escape(p.title)}</title><link>{base}/{p.url}</link>"
            f'<guid isPermaLink="true">{base}/{p.url}</guid>'
            f"<pubDate>{format_datetime(datetime.fromisoformat(p.date).replace(tzinfo=timezone.utc))}</pubDate>"
            f"<description>{html.escape(p.description)}</description></item>\n"
            for p in sorted((p for p in self.pages if p.date), key=lambda p: p.date, reverse=True))
        return (f'<?xml version="1.0" encoding="utf-8"?>\n<rss version="2.0"><channel><title>{html.escape(name)}: blog</title>'
                f"<link>{base}/blog</link><description>Notes from the maintainers of {html.escape(name)}.</description>\n{items}</channel></rss>\n")

    def link(self, url):
        return f"{self.base}/{url}" if self.base else url

    def llms(self):
        lines = [f"# {self.config['title']}", "", f"> {self.config['tagline']} Rust underneath, Luau "
                 "and C# for gameplay, one protocol that people and agents drive equally.", "",
                 "## Agents: start here", "",
                 # An agent's way in comes before the pages for people.
                 f"1. [The reference core]({self.link('reference/core.md')}), once (`ven reference` offline).",
                 f"2. [For agents]({self.link('agents/index.md')}): the loop and the rules.",
                 "3. The recipe for the task, listed below.", "",
                 "Every page is Markdown. "
                 f"[llms-full.txt]({self.link('llms-full.txt')}) is every page in one file "
                 f"({len(self.llms_full().encode()) / 1e6:.2f} MB).", ""]
        compact = {sec["title"] for sec in self.config["section"] if sec.get("llms") == "compact"}
        first_only = {sec["title"] for sec in self.config["section"] if sec.get("llms") == "first"}
        # A section that is no help to an agent's task (the blog): not in the index at all.
        left_out = {sec["title"] for sec in self.config["section"] if sec.get("llms") == "none"}
        for title, _, pages in self.nav():
            if title in left_out:
                continue
            lines += [f"## {title}", ""]
            if title in first_only and pages:
                # A section whose first page lists the rest: that page alone.
                first = pages[0]
                lines += [f"- [{first.nav or first.title}]({self.link(first.url + '.md')}): {first.description} "
                          f"It links the section's {len(pages) - 1} other pages.", ""]
                continue
            if title in compact and pages:
                # A long section of pages for people: its first page, then the rest by title.
                first, rest = pages[0], pages[1:]
                lines.append(f"- [{first.nav or first.title}]({self.link(first.url + '.md')}): {first.description}")
                if rest:
                    lines.append("- Also: " + ", ".join(f"[{p.nav or p.title}]({self.link(p.url + '.md')})" for p in rest))
                lines.append("")
                continue
            # The reference's own pages are listed by its index (and the core above), not here.
            # Recipes (pages titled "Recipe: ...") on one line by what each makes.
            recipes = [p for p in pages if (p.nav or p.title).startswith("Recipe: ")]
            for p in pages:
                if p in recipes:
                    if p is recipes[0]:
                        lines.append("- Recipes, each a goal and its steps: " + ", ".join(
                            f"[{(r.nav or r.title)[len('Recipe: '):]}]({self.link(r.url + '.md')})" for r in recipes))
                    continue
                lines.append(f"- [{p.nav or p.title}]({self.link(p.url + '.md')}): {p.description}")
            lines.append("")
        return "\n".join(lines)

    def llms_full(self):
        parts = [f"# {self.config['title']}: every page\n\n> {self.config['tagline']}\n"]
        for p in self.pages:
            parts.append(f"\n---\n\nPage: {self.link(p.url + '.md')}\n\n{p.twin.strip()}\n")
        return "".join(parts)


# One issue of the engine's tracker as the sources name it, and several in a row.
ISSUE = r"(?:\bissues?\s+#?\d+|(?<![\w&#/=])#\d{2,5}\b(?!\s*=))"
ISSUES = rf"{ISSUE}(?:(?:,|\s+and)\s*{ISSUE})*"


def day(date):
    """2026-12-18 as it is said on a page: 18 December 2026."""
    d = datetime.fromisoformat(date)
    return f"{d.day} {d:%B %Y}"


def public(text):
    """Text as the public reads it: the sources name the issue of the engine's tracker
    that a change or a number answers (`(#123)`, `; issue 123)`), and the published page
    does not. A whole parenthesis of them goes; among other words in one, they alone.
    What this leaves (an issue named in a sentence) `check_output` refuses."""
    def whole(m):
        # "saves (#123), in" is "saves, in"; "it (#123) is" is "it is", on its line.
        if m.string[m.end():m.end() + 1] in ("", "\n", ",", ".", ";", ":", ")"):
            return ""
        return m.group(1) if "\n" in m.group(1) else " "
    text = re.sub(rf"(\s*)\({ISSUES}\)[ \t]*", whole, text)
    text = re.sub(rf"\({ISSUES}[,;:]\s*", "(", text)
    text = re.sub(rf"[,;]\s*{ISSUES}(?=\s*[),;:])", "", text)
    return text


def unsourced(body):
    """Hand-made HTML without what only the build reads: where each block's words come
    from (`data-src`, `data-claim`: checked, and listed in CLAIMS.md) and its comments. The
    published page does not carry the repository's file names."""
    body = re.sub(r'<span data-fusion="[^"]*">(.*?)</span>', r"\1", body, flags=re.S)
    body = re.sub(r'\s(?:data-src|data-claim)="[^"]*"', "", body)
    return re.sub(r"<!--.*?-->", "", body, flags=re.S)


def image_size(path):
    """(width, height) of a PNG, JPEG or WebP, read from its header; None if unknown."""
    import struct
    data = path.read_bytes()[:65536]
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", data[16:24])
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        kind = data[12:16]
        if kind == b"VP8 ":
            w, h = struct.unpack("<HH", data[26:30])
            return w & 0x3FFF, h & 0x3FFF
        if kind == b"VP8L":
            b = data[21:25]
            return 1 + (((b[1] & 0x3F) << 8) | b[0]), 1 + (((b[3] & 0xF) << 10) | (b[2] << 2) | ((b[1] & 0xC0) >> 6))
        if kind == b"VP8X":
            return 1 + int.from_bytes(data[24:27], "little"), 1 + int.from_bytes(data[27:30], "little")
    if data[:2] == b"\xff\xd8":
        i = 2
        while i < len(data) - 9:
            if data[i] != 0xFF:
                i += 1
                continue
            marker = data[i + 1]
            if marker in (0xC0, 0xC1, 0xC2):
                h, w = struct.unpack(">HH", data[i + 5:i + 9])
                return w, h
            i += 2 + struct.unpack(">H", data[i + 2:i + 4])[0]
    return None


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def title_of(text):
    m = re.search(r"^#\s+(.+)$", text, re.MULTILINE)
    return md.plain(m.group(1)).strip() if m else ""


def first_sentence(text):
    for block in re.split(r"\n\s*\n", text):
        block = block.strip()
        if not block or block[0] in "#|>-:" or block.startswith("```") or block[0].isdigit():
            continue
        line = md.plain(" ".join(block.split()))
        m = re.match(r"(.+?[.!?])(\s|$)", line)
        sentence = m.group(1) if m else line
        return sentence if len(sentence) <= 160 else sentence[:157].rsplit(" ", 1)[0] + "..."
    return ""


def split(text, budget):
    """A written page over the page budget, cut at its second-level headings into parts
    that each keep to it; each later part starts with the page's title and its part."""
    if generated.tokens(text) <= budget:
        return [text]
    title = title_of(text)
    sections, current, fence = [], [], None
    for line in text.split("\n"):
        m = md.FENCE.match(line)
        if fence:
            fence = None if line.strip().startswith(fence) else fence
        elif m:
            fence = m.group(2)
        elif line.startswith("## ") and current:
            sections.append("\n".join(current))
            current = []
        current.append(line)
    sections.append("\n".join(current))
    parts, part = [], ""
    for section in sections:
        if part and generated.tokens(part + section) > budget - 200:
            parts.append(part)
            part = ""
        part += section + "\n"
    parts.append(part)
    total = len(parts)
    out = [parts[0].rstrip() + f"\n\n(Part 1 of {total}: this page continues on the next.)\n"]
    for n, part in enumerate(parts[1:], 2):
        out.append(f"# {title}, part {n} of {total}\n\n" + part.rstrip() + "\n")
    return out


def soon_banner(text):
    banner = ("> **Coming next.** This feature is not in `ven` yet. The page is written ahead so "
              "you can plan for it; until it ships, nothing here works in the `ven` you have.\n")
    lines = text.split("\n")
    for i, line in enumerate(lines):
        if line.startswith("# "):
            return "\n".join(lines[:i + 1] + ["", banner] + lines[i + 1:])
    return banner + "\n" + text


def search_entry(p):
    body = re.sub(r"```.*?```", " ", md.without_sections(p.text), flags=re.DOTALL)
    words = " ".join(md.plain(body).replace("#", " ").replace("|", " ").split())
    # Past the opening, each word once: the whole page is searched in a small index.
    seen, rest = set(words[:1200].lower().split()), []
    for w in words[1200:].split():
        key = w.lower().strip(".,;:()[]`'\"")
        if key and key not in seen:
            seen.add(key)
            rest.append(key)
    words = (words[:1200] + " " + " ".join(rest)).strip()
    return {"t": p.title, "u": p.url, "s": p.section, "d": p.description,
            "h": [[h[1], h[2]] for h in p.headings if h[0] in (2, 3)][:40],
            "x": words[:3600]}


def digest(folder):
    """One hash of every file under a folder, by path: two builds compare by it."""
    h = hashlib.sha256()
    for path in sorted(Path(folder).rglob("*")):
        if path.is_file():
            h.update(str(path.relative_to(folder)).encode() + b"\0" + path.read_bytes())
    return h.hexdigest()
