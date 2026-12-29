"""A small Markdown subset to HTML: what the engine's docs use, and nothing more.

Blocks: ATX headings, paragraphs, fenced code, bullet and numbered lists (nested by
indent), pipe tables, block quotes, rules and named sections (`::: name` to `:::`, a
`<div class="name">` round ordinary Markdown: how the home page lays out its hero, cards
and pictures). A paragraph that is one picture is a figure with its text as the caption.
Inline: code spans, links, images, strong and emphasis. Raw HTML is escaped, never
passed through.

`render(text, link)` returns (html, headings), where `link(url)` maps a link's target
to an href, or to None to show the text without a link. Headings are
(level, plain text, id).
"""
import html
import re

from . import highlight

LUAU = ("luau", "lua")
CSHARP = ("cs", "csharp", "c#")
# What a build's pages hold of the two languages: samples in both, Luau samples with no C#
# yet, and every C# body shown beside a Luau one (each must be a checked file's text); and
# each line of prose wrapped so that it begins as a numbered list would (`wrapped`).
STATS = {"pairs": 0, "luau_only": 0, "csharp": [], "wrapped": []}
# Luau's calls and their C# names, read by the build from the engine's own parity table
# (docs/reference/csharp.md), and the Luau calls C# does not have yet.
NAMES = {}
LUAU_ONLY = ()


def bilingual(code):
    """Inline code that names a Luau call, as both spellings: the reader's language shows.
    A call's arguments are kept only when they read the same in both languages."""
    m = re.match(r"^([a-z_][\w]*(?:\.[a-z_]\w*)?)(\(.*\))?$", code)
    if not m or (m.group(1) not in NAMES and not m.group(1).startswith(LUAU_ONLY or ("\0",))):
        return None
    luau = highlight.inline(code)
    if m.group(1) not in NAMES:
        return (f'<span class="lang-luau">{luau}</span>'
                f'<span class="lang-cs" title="Not in C# yet">{luau}</span>')
    args = m.group(2) or ""
    if re.search(r"[{}]|\.\.|\bnil\b|\bend\b", args):
        return None
    return (f'<span class="lang-luau">{luau}</span>'
            f'<span class="lang-cs">{highlight.inline(NAMES[m.group(1)] + args)}</span>')

FENCE = re.compile(r"^(\s*)(`{3,}|~{3,})\s*([\w+-]*)")
HEADING = re.compile(r"^(#{1,6})\s+(.*?)(?:\s+#+)?\s*$")
BULLET = re.compile(r"^(\s*)([-*+])\s+(.*)$")
NUMBER = re.compile(r"^(\s*)(\d+)[.)]\s+(.*)$")
LINK = re.compile(r"!?\[((?:[^\[\]`]|`[^`]*`)*)\]\(([^)\s]+)\)")
RULE = re.compile(r"^\s*([-*_])(\s*\1){2,}\s*$")
SECTION = re.compile(r"^::: ([a-z][a-z0-9-]*)(?: (.+?))?\s*$")
SECTION_END = re.compile(r"^:::\s*$")
TABLE_SEP = re.compile(r"^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$")


def slug(text):
    """The id a heading gets: lower case words joined by hyphens."""
    text = re.sub(r"<[^>]+>", "", text).lower()
    text = re.sub(r"[`*_\[\]()\"'.,:;!?/\\{}=+<>|&@#$%^~]", "", text)
    return re.sub(r"\s+", "-", text.strip()) or "section"


def plain(text):
    """Inline Markdown as plain text: for titles, ids and the search index."""
    text = re.sub(r"!\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"(\*\*|__)(.+?)\1", r"\2", text)
    text = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*", r"\1", text)
    return text.replace("`", "")


class Renderer:
    def __init__(self, link):
        self.link = link
        self.headings = []
        self.ids = set()
        self.collapse = False
        self.bilingual = True
        self.tabsets = 0

    # ---- inline ---------------------------------------------------------------

    def inline(self, text):
        out = []
        i = 0
        while i < len(text):
            c = text[i]
            if c == "\\" and i + 1 < len(text) and text[i + 1] in "\\`*_[]()#+-.!|<>":
                out.append(html.escape(text[i + 1]))
                i += 2
                continue
            if c == "`":
                run = len(text[i:]) - len(text[i:].lstrip("`"))
                ticks = text[i:i + run]
                end = text.find(ticks, i + run)
                if end > 0:
                    code = text[i + run:end]
                    if code.startswith(" ") and code.endswith(" ") and code.strip():
                        code = code[1:-1]
                    out.append("<code>" + (bilingual(code) or highlight.inline(code)) + "</code>")
                    i = end + run
                    continue
                out.append(html.escape(ticks))
                i += run
                continue
            if c == "!" and text.startswith("![", i):
                m = self._link_at(text, i + 1)
                if m:
                    label, url, end = m
                    href = self.link(url)
                    src = html.escape(href if href is not None else url, quote=True)
                    out.append(f'<img src="{src}" alt="{html.escape(plain(label), quote=True)}" loading="lazy">')
                    i = end
                    continue
            if c == "[":
                m = self._link_at(text, i)
                if m:
                    label, url, end = m
                    href = self.link(url)
                    inner = self.inline(label)
                    if href is None:
                        out.append(f'<span class="repo-link">{inner}</span>')
                    else:
                        out.append(f'<a href="{html.escape(href, quote=True)}">{inner}</a>')
                    i = end
                    continue
            if c in "*_":
                m = self._emphasis_at(text, i)
                if m:
                    tag, inner, end = m
                    out.append(f"<{tag}>{self.inline(inner)}</{tag}>")
                    i = end
                    continue
            out.append(html.escape(c))
            i += 1
        return "".join(out)

    @staticmethod
    def _link_at(text, i):
        depth, j = 0, i
        while j < len(text):
            if text[j] == "`":
                close = text.find("`", j + 1)
                j = close + 1 if close > 0 else j + 1
                continue
            if text[j] == "[":
                depth += 1
            elif text[j] == "]":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        if j >= len(text) or not text.startswith("(", j + 1):
            return None
        close = text.find(")", j + 2)
        if close < 0:
            return None
        url = text[j + 2:close].strip()
        if " " in url:
            url = url.split(" ", 1)[0]
        return text[i + 1:j], url, close + 1

    @staticmethod
    def _emphasis_at(text, i):
        if text.startswith("**", i) or text.startswith("__", i):
            mark = text[i:i + 2]
            end = text.find(mark, i + 2)
            if end > i + 2 and not text[i + 2].isspace():
                return "strong", text[i + 2:end], end + 2
            return None
        mark = text[i]
        before = text[i - 1] if i else " "
        if before.isalnum() or i + 1 >= len(text) or text[i + 1].isspace():
            return None
        j = i + 1
        while True:
            end = text.find(mark, j)
            if end < 0:
                return None
            after = text[end + 1] if end + 1 < len(text) else " "
            if not text[end - 1].isspace() and not after.isalnum() and not text.startswith(mark * 2, end):
                return "em", text[i + 1:end], end + 1
            j = end + 1

    # ---- blocks ---------------------------------------------------------------

    def heading(self, level, raw):
        text = plain(raw)
        ident = base = slug(text)
        n = 1
        while ident in self.ids:
            n += 1
            ident = f"{base}-{n}"
        self.ids.add(ident)
        self.headings.append((level, text, ident))
        anchor = f'<a class="anchor" href="#{ident}" aria-label="Link to this section">#</a>'
        return f'<h{level} id="{ident}">{self.inline(raw)}{anchor}</h{level}>'

    def fold(self, block, body):
        """A long block on a page for people folds away, named by its file when it is one."""
        lines = body.split("\n")
        if self.collapse and len(lines) > 12:
            named = re.match(r"^(?:--|//|#) example: (\S+)", lines[0])
            what = f"Show {html.escape(named.group(1).split('/')[-1])}" if named else "Show the whole file"
            return (f'<details class="more"><summary>{what} ({len(lines)} lines)</summary>'
                    f'{block}</details>')
        return block

    def blocks(self, lines):
        out = []
        i = 0
        while i < len(lines):
            line = lines[i]
            if not line.strip():
                i += 1
                continue
            fence = FENCE.match(line)
            if fence:
                indent, mark, lang = fence.groups()
                body = []
                i += 1
                while i < len(lines) and not lines[i].strip().startswith(mark):
                    body.append(lines[i][len(indent):] if lines[i].startswith(indent) else lines[i].lstrip())
                    i += 1
                i += 1
                block = self.fold(code_block("\n".join(body), lang), "\n".join(body))
                if lang.lower() in LUAU:
                    # A Luau sample and the C# blocks right after it are one sample in two
                    # languages: the reader's choice shows one (site.js), with JS off both.
                    sharp, j = [], i
                    while True:
                        while j < len(lines) and not lines[j].strip():
                            j += 1
                        nxt = FENCE.match(lines[j]) if j < len(lines) else None
                        if not nxt or nxt.group(3).lower() not in CSHARP:
                            break
                        cmark, cbody, j = nxt.group(2), [], j + 1
                        while j < len(lines) and not lines[j].strip().startswith(cmark):
                            cbody.append(lines[j])
                            j += 1
                        j += 1
                        sharp.append("\n".join(cbody))
                    if sharp:
                        i = j
                        STATS["pairs"] += 1
                        STATS["csharp"] += sharp
                        cs = "".join(self.fold(code_block(c, "cs"), c) for c in sharp)
                        block = ('<div class="langs"><div class="lang-tabs" role="group" aria-label="Language">'
                                 '<button type="button" data-set-lang="luau">Luau</button>'
                                 '<button type="button" data-set-lang="cs">C#</button></div>'
                                 f'<div class="lang-luau" data-label="Luau">{block}</div>'
                                 f'<div class="lang-cs" data-label="C#">{cs}</div></div>')
                    elif self.collapse and self.bilingual:
                        STATS["luau_only"] += 1
                        block = (f'<div class="luau-only">{block}<p class="lang-cs lang-note">'
                                 'C# version coming: this sample is Luau for now.</p></div>')
                out.append(block)
                continue
            m = SECTION.match(line)
            if m:
                inner, depth = [], 1
                i += 1
                while i < len(lines):
                    if SECTION.match(lines[i]):
                        depth += 1
                    elif SECTION_END.match(lines[i]):
                        depth -= 1
                        if depth == 0:
                            break
                    inner.append(lines[i])
                    i += 1
                i += 1
                name, title = m.group(1), m.group(2) or ""
                if name == "did":
                    out.append(f'<div class="did"><p class="cw-eyebrow">{self.inline(title or "")}</p>\n'
                               + self.blocks(inner) + "\n</div>")
                elif name == "details":
                    # With no title and a heading first, the heading is the summary: the
                    # section folds under its own name and keeps its anchor in sight.
                    keep, self.collapse = self.collapse, False
                    first = HEADING.match(inner[0]) if inner and not title else None
                    summary = self.heading(len(first.group(1)), first.group(2)) if first else self.inline(title or "Details")
                    out.append(f'<details class="more{" fold" if first else ""}"><summary>{summary}</summary>\n'
                               + self.blocks(inner[1:] if first else inner) + "\n</details>")
                    self.collapse = keep
                elif name == "whole":
                    # A sample its page is about: open, however long it is.
                    keep, self.collapse = self.collapse, False
                    out.append('<div class="whole">\n' + self.blocks(inner) + "\n</div>")
                    self.collapse = keep
                elif name == "ways":
                    out.append(self.ways(inner))
                elif name == "assumes":
                    # What a reader should have done or know before the page: under its opening.
                    out.append('<aside class="assumes" aria-label="What this page assumes">'
                               '<p class="assumes-label">This page assumes</p>\n' + self.blocks(inner) + "\n</aside>")
                else:
                    out.append(f'<div class="{name}">\n' + self.blocks(inner) + "\n</div>")
                continue
            if SECTION_END.match(line):
                i += 1
                continue
            m = HEADING.match(line)
            if m:
                out.append(self.heading(len(m.group(1)), m.group(2)))
                i += 1
                continue
            if RULE.match(line):
                out.append("<hr>")
                i += 1
                continue
            if line.lstrip().startswith("|") and i + 1 < len(lines) and TABLE_SEP.match(lines[i + 1]):
                rows = [line]
                i += 2
                while i < len(lines) and lines[i].lstrip().startswith("|"):
                    rows.append(lines[i])
                    i += 1
                out.append(self.table(rows))
                continue
            if line.lstrip().startswith(">"):
                inner = []
                while i < len(lines) and lines[i].lstrip().startswith(">"):
                    inner.append(re.sub(r"^\s*>\s?", "", lines[i]))
                    i += 1
                out.append(self.quote(inner))
                continue
            if BULLET.match(line) or NUMBER.match(line):
                i, block = self.list_block(lines, i)
                out.append(block)
                continue
            para = []
            while i < len(lines) and lines[i].strip() and not self.starts_block(lines, i):
                para.append(lines[i].strip())
                i += 1
            # A list that breaks into a paragraph starts at 1; a line of prose wrapped before
            # "46." or "3)" would be read as one, so it is told (`STATS["wrapped"]`).
            number = NUMBER.match(lines[i]) if i < len(lines) else None
            if number and number.group(2) != "1" and not BULLET.match(lines[i]):
                STATS["wrapped"].append(lines[i].strip())
            text = " ".join(para)
            picture = self._link_at(text, 1) if text.startswith("![") else None
            if picture and picture[2] == len(text):
                caption = self.inline(picture[0])
                out.append(f"<figure>{self.inline(text)}<figcaption>{caption}</figcaption></figure>")
                continue
            out.append("<p>" + self.inline(text) + "</p>")
        return "\n".join(out)

    def ways(self, lines):
        """`::: ways` holding `::: way TITLE` sections: the same task done three ways (ask
        your agent, in the editor, by hand) as tabs."""
        self.tabsets += 1
        n, ways, i = self.tabsets, [], 0
        while i < len(lines):
            m = SECTION.match(lines[i])
            if m and m.group(1) == "way":
                body, depth = [], 1
                i += 1
                while i < len(lines):
                    if SECTION.match(lines[i]):
                        depth += 1
                    elif SECTION_END.match(lines[i]):
                        depth -= 1
                        if depth == 0:
                            break
                    body.append(lines[i])
                    i += 1
                ways.append((m.group(2) or "Way", body))
            i += 1
        tabs, panes = [], []
        for k, (title, body) in enumerate(ways):
            tid, pid = f"w{n}-tab{k}", f"w{n}-pane{k}"
            tabs.append(f'<button role="tab" id="{tid}" aria-controls="{pid}" aria-selected="{"true" if k == 0 else "false"}">'
                        f'{html.escape(title)}</button>')
            panes.append(f'<div role="tabpanel" id="{pid}" aria-labelledby="{tid}"{"" if k == 0 else " hidden"}>\n'
                         + self.blocks(body) + "\n</div>")
        return (f'<div class="ways"><div class="tabs" role="tablist" aria-label="Ways to do it">{"".join(tabs)}</div>'
                f'<div class="panes">{"".join(panes)}</div></div>')

    @staticmethod
    def starts_block(lines, i):
        line = lines[i]
        return bool(FENCE.match(line) or HEADING.match(line) or RULE.match(line)
                    or SECTION.match(line) or SECTION_END.match(line)
                    or BULLET.match(line) or NUMBER.match(line) or line.lstrip().startswith(">")
                    or (line.lstrip().startswith("|") and i + 1 < len(lines) and TABLE_SEP.match(lines[i + 1])))

    def quote(self, inner):
        first = inner[0].strip() if inner else ""
        kind = ""
        m = re.match(r"^\*\*(Note|Tip|Warning|Limit|Not yet|Coming next|For agents)\.?\*\*", first)
        if m:
            kind = " " + slug(m.group(1))
        return f'<blockquote class="callout{kind}">' + self.blocks(inner) + "</blockquote>"

    @staticmethod
    def cells(row):
        row = row.strip()
        if row.startswith("|"):
            row = row[1:]
        if row.endswith("|") and not row.endswith("\\|"):
            row = row[:-1]
        cells, cell, code = [], "", False
        i = 0
        while i < len(row):
            c = row[i]
            if c == "\\" and i + 1 < len(row) and row[i + 1] == "|":
                cell += "|"
                i += 2
                continue
            if c == "`":
                code = not code
            if c == "|" and not code:
                cells.append(cell.strip())
                cell = ""
            else:
                cell += c
            i += 1
        cells.append(cell.strip())
        return cells

    def table(self, rows):
        head = self.cells(rows[0])
        body = [self.cells(r) for r in rows[1:]]
        # A table of calls (a signature, then what it does) reads as a list of entries.
        if len(head) == 2 and body and all(re.match(r"^`[^`]+\([^`]*\)`$|^`[^`]+`$", r[0].strip()) for r in body) \
                and any("(" in r[0] for r in body):
            out = ['<dl class="api">']
            for cells in body:
                sig = cells[0].strip().strip("`")
                ident = "api-" + slug(sig.split("(")[0])
                name = sig.split("(")[0].strip()
                if name in NAMES:
                    other = f'<p class="lang-cs cs-name">In C#: <code>{highlight.inline(NAMES[name])}</code></p>'
                elif LUAU_ONLY and name.startswith(LUAU_ONLY):
                    other = '<p class="lang-cs cs-name">Not in C# yet: a game in C# cannot call it.</p>'
                else:
                    other = ""
                out.append(f'<div class="entry" id="{ident}"><dt><a class="sig" href="#{ident}"><code>'
                           f'{highlight.signature(sig) if "(" in sig else highlight.inline(sig)}</code></a></dt>'
                           f'<dd>{self.inline(cells[1]) if len(cells) > 1 else ""}{other}</dd></div>')
            out.append("</dl>")
            return "".join(out)
        # A table of settings (a name, then a column headed Default) reads compactly: the
        # names in the mono face, the defaults quieter than the rest (style.css).
        names = [plain(c).strip().lower() for c in head]
        settings = "default" in names
        kind = "table settings" if settings else "table"
        out = [f'<div class="{kind}"><table>', "<thead><tr>"]
        out += [f"<th>{self.inline(c)}</th>" for c in head]
        out.append("</tr></thead><tbody>")
        # A component with several fields is named on its first row only, so its rows read as
        # one group (the Markdown twin keeps the name on every row).
        above = None
        for row in rows[1:]:
            cells = self.cells(row)
            tags = ['<td class="default">' if settings and k < len(names) and names[k] == "default" else "<td>"
                    for k in range(len(cells))]
            more = settings and len(cells) > 2 and cells[0] == above
            above = cells[0] if cells else None
            shown = [""] + cells[1:] if more else cells
            out.append(('<tr class="more">' if more else "<tr>") + "".join(f"{tag}{self.inline(c)}</td>" for tag, c in zip(tags, shown)) + "</tr>")
        out.append("</tbody></table></div>")
        return "".join(out)

    def list_block(self, lines, i):
        first = BULLET.match(lines[i]) or NUMBER.match(lines[i])
        base = len(first.group(1))
        ordered = NUMBER.match(lines[i]) is not None and BULLET.match(lines[i]) is None
        items, loose = [], False
        while i < len(lines):
            line = lines[i]
            m = (NUMBER if ordered else BULLET).match(line)
            if not m or len(m.group(1)) != base:
                break
            content_indent = len(line) - len(m.group(3))
            body = [m.group(3)]
            i += 1
            while i < len(lines):
                nxt = lines[i]
                if not nxt.strip():
                    # A blank line ends the list unless an indented line or another item follows.
                    j = i + 1
                    while j < len(lines) and not lines[j].strip():
                        j += 1
                    if j < len(lines) and (indent_of(lines[j]) > base or same_item(lines[j], base, ordered)):
                        if same_item(lines[j], base, ordered):
                            loose = True
                            i = j
                            break
                        body.append("")
                        i += 1
                        continue
                    i = j
                    break
                if indent_of(nxt) <= base and (BULLET.match(nxt) or NUMBER.match(nxt) or self.starts_block(lines, i)):
                    break
                body.append(nxt[content_indent:] if indent_of(nxt) >= content_indent else nxt.strip())
                i += 1
            items.append(body)
            if i < len(lines) and not lines[i].strip():
                break
        tag = "ol" if ordered else "ul"
        start = ""
        if ordered and first.group(2) != "1":
            start = f' start="{int(first.group(2))}"'
        out = [f"<{tag}{start}>"]
        for body in items:
            inner = self.blocks(body)
            if not loose and inner.startswith("<p>") and inner.count("<p>") == 1:
                inner = inner[3:].replace("</p>", "", 1)
            out.append(f"<li>{inner}</li>")
        out.append(f"</{tag}>")
        return i, "\n".join(out)


def indent_of(line):
    return len(line) - len(line.lstrip())


def same_item(line, base, ordered):
    m = (NUMBER if ordered else BULLET).match(line)
    return bool(m) and len(m.group(1)) == base


def code_block(code, lang):
    """A code block, coloured by its language (see highlight.py), with its language's name
    for the block's corner. A block with no language whose lines are `ven` commands is
    shell."""
    lang = (lang or "").lower()
    if not lang and code.strip():
        lines = code.strip().split("\n")
        if all(l.startswith(("ven ", "frost ", "cargo ", "git ", "#", "$ ")) or not l.strip() for l in lines):
            lang = "sh"
        elif re.search(r"^\s*(local|function)\b", code, re.M):
            lang = "luau"
        elif re.search(r"^\s*\[[\w.]+\]\s*$", code, re.M):
            lang = "toml"
        elif re.search(r"^\s*(def |import |from )", code, re.M):
            lang = "python"
        else:
            lang = "text"
    if lang == "terminal":
        return terminal(code)
    name = highlight.label(lang)
    # A sample from an example names its file in the block's corner, not in a comment.
    named = re.match(r"(?:--|//|#) example: (\S+)\n", code)
    if named:
        code = code[named.end():]
    file = f'<span class="code-file">{html.escape(named.group(1))}</span>' if named else ""
    head = f'<div class="code-head"><span>{html.escape(name)}{file}</span></div>' if name else ""
    # What a command printed is there to compare with, not to copy: site.js gives it no button.
    kind = ' data-output' if lang in ("text", "txt", "console") else ""
    return (f'<div class="code"{kind}>{head}<pre><code>' + highlight.colour(code, lang)
            + "</code></pre></div>")


def terminal(code):
    """A terminal session: `$ ` lines are typed commands, coloured as shell, the rest is
    what they printed. Each line carries when it appears, for the stylesheet to play the
    session in order."""
    lines, at = [], 0.3
    for line in code.split("\n"):
        if line.startswith("$ "):
            command = line[2:]
            took = round(0.03 * len(command) + 0.2, 2)
            lines.append(f'<span class="line cmd" style="--d:{at:.2f}s;--t:{took}s;--n:{len(command) + 2}">'
                         f'<span class="prompt">$ </span>{highlight.colour(command, "sh")}</span>')
            at += took + 0.35
        else:
            lines.append(f'<span class="line out" style="--d:{at:.2f}s">{html.escape(line) or " "}</span>')
            at += 0.12
    return ('<div class="code terminal"><div class="code-head"><span class="lights" aria-hidden="true">'
            '</span><span>Terminal</span></div><pre><code>' + "\n".join(lines) + "</code></pre></div>")


def render(text, link=lambda url: url, collapse=False, bilingual=True):
    """Markdown text to (html, headings). With `collapse`, a code block taller than twelve
    lines sits behind a closed "Show the whole file" (pages for people; agents read the
    Markdown twin, which keeps everything)."""
    r = Renderer(link)
    r.collapse = collapse
    r.bilingual = bilingual  # False on a page about one language: its samples need no other
    body = r.blocks(text.replace("\t", "    ").split("\n"))
    return body, r.headings


def links(text):
    """Every link target written in Markdown text, outside code."""
    found = []
    for line in prose_lines(text):
        line = re.sub(r"`[^`]*`", "", line)
        found += re.findall(r"\]\(([^)\s]+)", line)
    return found


def prose_lines(text):
    fence = None
    for line in text.split("\n"):
        m = FENCE.match(line)
        if fence:
            if line.strip().startswith(fence):
                fence = None
            continue
        if m:
            fence = m.group(2)
            continue
        yield line


def without_sections(text):
    """The same Markdown without the `::: name` and `:::` lines of its named sections: what
    a page's Markdown twin and the search index hold."""
    out, fence, dropped = [], None, False
    for line in text.split("\n"):
        m = FENCE.match(line)
        if fence:
            if line.strip().startswith(fence):
                fence = None
        elif m:
            fence = m.group(2)
        elif SECTION.match(line) or SECTION_END.match(line):
            m = SECTION.match(line)
            if m and m.group(2):
                # A paragraph of its own: after text, a blank line first, or Markdown runs
                # the title into the text before it.
                if out and out[-1].strip():
                    out.append("")
                out.append(f"**{m.group(2)}**")
                out.append("")
            dropped = True
            continue
        elif dropped and not line.strip() and (not out or not out[-1].strip()):
            continue
        dropped = False
        out.append(line)
    return "\n".join(out)


def rewrite_links(text, change):
    """The same Markdown with each link target outside code replaced by change(url). A
    link's words may wrap over a line's end, so the lines between fences are read together."""
    def stretch(lines):
        chunk = "\n".join(lines)
        spans = [m.span() for m in re.finditer(r"`[^`\n]*`", chunk)]
        inside = lambda at: any(a < at < b for a, b in spans)

        def one(m):
            if inside(m.start()):
                return m.group(0)
            url = change(m.group(2))
            return m.group(0) if url is None and m.group(0).startswith("!") else (
                m.group(1) if url is None else f"{m.group(0)[:m.group(0).index('[')]}[{m.group(1)}]({url})")
        return LINK.sub(one, chunk)

    out, plain, fence = [], [], None
    for line in text.split("\n"):
        m = FENCE.match(line)
        if fence:
            if line.strip().startswith(fence):
                fence = None
            out.append(line)
            continue
        if m:
            fence = m.group(2)
            out += [stretch(plain)] if plain else []
            plain = []
            out.append(line)
            continue
        plain.append(line)
    out += [stretch(plain)] if plain else []
    return "\n".join(out)
