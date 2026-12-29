"""The Showcase's cards, made from docs/site/showcase.toml, the one table behind them: each
group's cards (`@@showcase:GROUP@@`: a line that counts which run live and which are films,
then the cards, as large as `GROUPS` says), the filters with their counts
(`@@showcase:filters@@`, which sort the groups placed after them), and the same items as lines of the page's Markdown twin.

A card is a picture or a film's poster, then its title, its line (what it shows that
matters, whole), what to look at (a large card), its tags and a "Credits" control where it
has one. Every piece is in the release the site is built with (the fact
`engine.version`, which the table's own words name as `{{facts:engine.version}}`) but one
marked `status = "dev"`, whose card says "Not in" and that version. What it does when
pressed is what the site already does: a film opens in the player (reel.js), a picture in
the lightbox (lightbox.js), a game plays in the page (the one play component, play.js); a
compare is a slider over two pictures (showcase.js). Nothing but a poster is fetched before
a card is pointed at or focused. Without script every card is
shown and the filters are not, so the page is the whole list.
"""
import posixpath
import tomllib

from . import facts as factsheet, page as template

KIND = {"play": "playable", "link": "playable", "film": "film", "picture": "picture", "compare": "picture",
        "terminal": "picture", "split": "film"}
# A piece that uses work not in the release says so; every other one is in it and says nothing.
NOT_IN = "Not in {{facts:engine.version}}"
LABEL = {"2d": "2D", "3d": "3D", "interface": "Interface", "luau": "Luau", "csharp": "C#"}
PLAY = '<svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.2 1.2v7.6L8.8 5z"/></svg>'
NEW = "media/showcase/new"
# The groups, in the page's order: how large their cards are, and which the filters sort.
GROUPS = {"places": "sc-large sc-first-wide", "story": "sc-large sc-first-wide", "text": "sc-large sc-first-wide", "earlier": "sc-large sc-first-wide",
          "draws": "sc-large sc-first-wide", "lead": "sc-lead sc-first-wide", "games": "sc-large", "templates": "sc-small",
          "interface": "sc-three"}
FILTERED = ("games", "templates", "interface")
# A small group shows its first row until "Show all" is pressed (showcase.js), or a filter or
# a search is on; without script every card is shown.
# The most one file of the published site may be (its host's limit), and how long the
# engine's splash that opens every film lasts: a film card's poster and clip start after it.
MOST, SPLASH = 25_000_000, 1.5


def data(site):
    if not hasattr(site, "_showcase"):
        # The release is named once, by the fact, in the table's words and in NOT_IN.
        fill = lambda text: factsheet.fill(text, site.facts, site.problems, "docs/site/showcase.toml", site.facts_used)
        table = tomllib.loads(fill((site.root / "docs/site/showcase.toml").read_text()))
        table["not_in"] = fill(NOT_IN)
        shown = site.config.get("games", [])
        table["item"] = [i for i in table["item"] if not i.get("game") or i["game"] in shown]
        site._showcase = table
    return site._showcase


def media_of(item):
    """An item's files under docs/: named in the table, or from its id when `make` made them."""
    m, stem, kind = dict(item), f"{NEW}/{item['id']}", item["kind"]
    if "make" in item:
        make = item["make"]
        if kind == "film":
            m.update(poster=f"{stem}.webp", clip=f"{stem}.mp4", watch=f"{stem}-720p.mp4")
            if make.get("full"):
                m.update(clip=f"{stem}-whole.mp4", phone=f"{stem}-whole.mp4", watch=f"{stem}-1080p.mp4")
        elif kind == "compare":
            m["pairs"] = [[f"{stem}-{n}-before.webp", f"{stem}-{n}-after.webp", label]
                          for n, (_, _, label) in enumerate(make["pairs"], 1)]
        else:
            m.update(poster=f"{stem}.webp", large=f"{stem}-large.webp",
                     stills=[[f"{stem}-{n}.webp", alt] for n, (_, alt) in enumerate(make.get("stills", []), 1)])
    return m


def quiet(item):
    """A film with no sound has no sound button in the player; one with sound opens muted."""
    return "" if item.get("sound") else ' data-sound="none"'


def kinds(items):
    """What a group's cards are, counted from their `kind`: which run live as games and which
    are films or pictures, so no reader takes a film for the engine running in the page."""
    count = lambda *kinds: sum(i["kind"] in kinds for i in items)
    said = ((count("play"), "plays live in this page", "play live in this page"),
            (count("link"), "plays live on another page", "play live on other pages"),
            (count("film", "split"), "film", "films"),
            (count("picture", "compare", "terminal"), "picture", "pictures"))
    return "In this group: " + ", ".join(f"{n} {one if n == 1 else many}" for n, one, many in said if n) + "."


def tags(item):
    """Every filter an item answers to, in the filters' order."""
    return [KIND[item["kind"]], *item.get("tags", [])] + ([item["lang"]] if item.get("lang") else [])


class Cards:
    def __init__(self, site, p):
        self.site, self.p = site, p
        self.here = posixpath.dirname(p.url) or "."
        self.where = p.src or p.url

    def file(self, path):
        """A file under docs/ as the page names it, published under files/; one of the front
        page's own (docs/site/landing/home/) is named where the front page publishes it,
        home/, so no film is published twice."""
        from .build import image_size
        src = self.site.root / "docs" / path
        if not src.is_file():
            self.site.problems.append(f"docs/site/showcase.toml: docs/{path} is missing")
        elif src.stat().st_size > MOST:
            self.site.problems.append(f"docs/site/showcase.toml: docs/{path} is over {MOST // 1_000_000} MB, the most one file may be")
        home = "site/landing/home/"
        if path.startswith(home):
            published = "home/" + path[len(home):]
        else:
            published = "files/" + path
            self.site.media["docs/" + path] = published
        size = image_size(src) if src.suffix in (".webp", ".png", ".jpg") and src.is_file() else None
        return posixpath.relpath(published, self.here), size

    def img(self, path, alt, cls="", extra=""):
        """A picture fetched as it comes near the screen, with its size, so nothing shifts."""
        at, size = self.file(path)
        dims = f' width="{size[0]}" height="{size[1]}"' if size else ""
        cls = f' class="{cls}"' if cls else ""
        return f'<img{cls} src="{at}" alt="{template.esc(alt)}"{dims} loading="lazy" decoding="async"{extra}>'

    def say(self, item, small=False, heading="h3"):
        """The words under a card's picture: its title first, then its line, whole, what a
        command printed, what to look at, a note set apart, tags, and its credit behind a
        control. A small card shows its title, its line and its tags; what to look at, the
        note and the credit are behind its own "More"."""
        esc = template.esc
        chips = [f'<span class="sc-tag sc-not-in">{data(self.site)["not_in"]}</span>'] if item.get("status") == "dev" else []
        chips += [f'<span class="sc-tag">{LABEL[t]}</span>' for t in item.get("tags", [])]
        if item.get("lang"):
            chips.append(f'<span class="sc-tag">{LABEL[item["lang"]]}</span>')
        credit = (f'<p class="sc-credit-say">{esc(item["credit"])} '
                  f'<a href="{posixpath.relpath("credits", self.here)}">All credits</a></p>') if item.get("credit") else ""
        out = f'<{heading} class="sc-name">{esc(item["title"])}</{heading}>' if item.get("title") else ""
        out += f'<p class="sc-line">{esc(item["line"])}</p>' if item.get("line") else ""
        if item.get("output") and item["kind"] != "terminal":
            out += f'<pre class="sc-out"><code><span class="sc-said">{esc(item["output"])}</span></code></pre>'
        rest = f'<p class="sc-look">{esc(item["look"])}</p>' if item.get("look") else ""
        rest += f'<p class="sc-note">{esc(item["note"])}</p>' if item.get("note") else ""
        tags = f'<p class="sc-tags">{"".join(chips)}</p>'
        if small:
            if rest or credit:
                tags += f'<details class="sc-rest"><summary>More</summary>{rest}{credit}</details>'
            return out + tags
        out += rest + tags
        if credit:
            out += f'<details class="sc-credit"><summary>Credits</summary>{credit}</details>'
        return out

    def media(self, item):
        """A card's picture, and what pressing it does."""
        esc, m, kind = template.esc, media_of(item), item["kind"]
        if kind == "film":
            make = item.get("make", {})
            at = [make.get("clip_at", 0)] + ([] if "poster" in make else [make.get("poster_at", make.get("clip_at", 0) + 1)])
            if make and min(at) < SPLASH:
                self.site.problems.append(f"docs/site/showcase.toml: {item['id']}'s clip or poster starts before the engine's splash has gone ({SPLASH} s)")
            watch, _ = self.file(m["watch"])
            poster, _ = self.file(m["poster"])
            extra = f' data-clip="{self.file(m["clip"])[0]}"' if m.get("clip") else ""
            extra += f' data-phone="{self.file(m["phone"])[0]}"' if m.get("phone") else ""
            top = " mark-top" if item.get("mark_top") else ""
            return (f'<button type="button" class="cw-press sc-media{top}" data-reel data-href="{watch}" data-poster="{poster}"'
                    f'{extra}{quiet(item)} data-title="{esc(item["title"])}" data-reel-name="{item["id"]}" '
                    f'aria-label="Play the film: {esc(item["title"])}">'
                    f'{self.img(m["poster"], item["alt"])}'
                    f'<span class="cw-mark">{PLAY}Film <i>&#183;</i> {item["time"]}</span></button>')
        if kind == "link":
            path, anchor = item["href"].split("#")
            # "/#x" is the front page: the way up from this page, never this page's own anchor.
            href = ("../" * self.p.url.count("/") or "./") if path == "/" else posixpath.relpath(path, self.here)
            href += "#" + anchor
            return (f'<a class="cw-press sc-media" href="{href}">{self.img(m["poster"], item["alt"])}'
                    f'<span class="cw-mark">{PLAY}{esc(item["mark"]).replace(" · ", " <i>&#183;</i> ")}</span></a>')
        if kind == "terminal":
            # A command and what it printed, as a terminal shows them, with the parts the card
            # is about marked in order; then the picture the same run kept, small, with what to
            # see in it. Pressing the picture opens it large.
            said = esc(item["output"])
            for n, part in enumerate(item.get("marks", []), 1):
                if esc(part) not in said:
                    self.site.problems.append(f"docs/site/showcase.toml: {item['id']}: mark {part!r} is not in its output")
                said = said.replace(esc(part), f'<mark data-n="{n}">{esc(part)}</mark>', 1)
            large, _ = self.file(m["large"])
            legend = "".join(f"<li>{esc(w)}</li>" for w in item.get("legend", []))
            return (f'<div class="sc-term"><pre><code><span class="sc-in">$ {esc(item["command"])}</span>\n{said}</code></pre>'
                    + (f'<ol class="sc-legend">{legend}</ol>' if legend else "")
                    + f'<figure class="sc-inset sc-card"><div class="sc-media">{self.img(m["poster"], item["alt"], "sc-pic", f' data-large="{large}"')}</div>'
                    f'<figcaption>{esc(item["inset"])}</figcaption></figure></div>')
        if kind == "split":
            # Two films of one run that start together, cut at a line the reader moves: the
            # compare's own slider over two films in place of two pictures. Play starts both.
            (before, before_word), (after, after_word) = item["films"]
            poster, _ = self.file(m["poster"])
            vid = lambda path, cls, extra="": (f'<video class="{cls}" muted playsinline preload="none" poster="{poster}"'
                                               f' width="1120" height="630"{extra}><source src="{self.file(path)[0]}" type="video/mp4"></video>')
            return (f'<div class="sc-media cmp sc-split" style="--at: 50%">'
                    f'{vid(after, "cmp-after", " aria-hidden=\"true\"")}'
                    f'{vid(before, "cmp-before", f" aria-label=\"{esc(item["alt"])}\"")}'
                    f'<span class="cmp-word cmp-was" aria-hidden="true">{esc(before_word)}</span>'
                    f'<span class="cmp-word cmp-now" aria-hidden="true">{esc(after_word)}</span>'
                    f'<i class="cmp-line" aria-hidden="true"></i>'
                    f'<input class="cmp-range" type="range" min="0" max="100" value="50" step="1" '
                    f'aria-label="{esc(item["title"])}: the left of the line is {esc(before_word).lower()}, the right {esc(after_word).lower()}">'
                    f'<button type="button" class="cw-press sc-split-go" aria-label="Play both films: {esc(item["title"])}">'
                    f'<span class="cw-mark">{PLAY}Play both <i>&#183;</i> {item["time"]}</span></button></div>')
        if kind == "picture":
            large, _ = self.file(m["large"])
            stills = "".join(f'<li>{self.img(s, alt)}</li>' for s, alt in m.get("stills", []))
            count = 1 + len(m.get("stills", []))
            mark = f'Pictures <i>&#183;</i> {count}' if count > 1 else "Picture"
            return (f'<div class="sc-media">{self.img(m["poster"], item["alt"], "sc-pic", f' data-large="{large}"')}'
                    f'<span class="cw-mark">{mark}</span></div>'
                    + (f'<ul class="sc-stills" hidden>{stills}</ul>' if stills else ""))
        # A compare: the after picture, the before one over it cut at the slider; a range
        # input is the slider, so a drag, a tap and the arrow keys move it by themselves.
        (before, after, label), rest = m["pairs"][0], m["pairs"][1:]
        out = (f'<div class="sc-media cmp" style="--at: 50%">'
               f'{self.img(after, item["alt"] + ", after", "cmp-after")}'
               f'{self.img(before, item["alt"] + ", before", "cmp-before")}'
               f'<span class="cmp-word cmp-was" aria-hidden="true">Before</span><span class="cmp-word cmp-now" aria-hidden="true">After</span>'
               f'<i class="cmp-line" aria-hidden="true"></i>'
               f'<input class="cmp-range" type="range" min="0" max="100" value="50" step="1" '
               f'aria-label="Before and after: {esc(item["title"])}, {esc(label)}. The left of the line is before"></div>')
        if rest:
            pairs = "".join(
                f'<button type="button" class="sc-pair" aria-pressed="{"true" if n == 0 else "false"}" '
                f'data-before="{self.file(b)[0]}" data-after="{self.file(a)[0]}">{esc(lab)}</button>'
                for n, (b, a, lab) in enumerate(m["pairs"]))
            out += f'<div class="sc-pairs" role="group" aria-label="Which picture: {esc(item["title"])}">{pairs}</div>'
        return out

    def card(self, item, anchor=True):
        small = GROUPS[item["group"]] == "sc-small"
        if item["kind"] == "play":
            body = self.site.play_figure(item["play"], "../" * self.p.url.count("/"), self.where, small) + self.say(item, small)
        else:
            body = self.media(item) + self.say(item, small)
        cls = "sc-item" + (" sc-card" if item["kind"] == "picture" else "") + (" sc-play" if item["kind"] == "play" else "")
        ident = f' id="{item["id"]}"' if anchor and item["kind"] != "play" else ""
        return (f'<li class="{cls}"{ident} data-tags="{" ".join(tags(item))}" data-src="{item["src"]}">{body}</li>')

    def group(self, name):
        """One group's cards, in the table's order."""
        items = [i for i in data(self.site)["item"] if i.get("group") == name]
        if not items:
            return ""
        filtered = " sc-filtered" if name in FILTERED else ""
        # the count's source is its cards' own sources
        cards = (f'<p class="sc-note" data-src="{" ".join(dict.fromkeys(i["src"] for i in items))}">{kinds(items)}</p>'
                 f'<ul class="sc-grid {GROUPS[name]}{filtered}" id="sc-{name}" data-group="{name}">{"".join(self.card(i) for i in items)}</ul>')
        if GROUPS[name] != "sc-small":
            return cards
        return (cards + f'<div class="sc-all-of" hidden><button type="button" class="sc-show" aria-expanded="false" '
                f'aria-controls="sc-{name}" data-n="{len(items)}">Show all {len(items)}</button></div>')

    def filters(self):
        """The filters (shown by showcase.js), over the groups placed after them."""
        esc = template.esc
        items = [i for i in data(self.site)["item"] if i.get("group") in FILTERED]
        groups = []
        for g in data(self.site)["filters"]:
            chips = "".join(
                f'<button type="button" class="sc-chip" data-f="{f}" aria-pressed="false">{esc(word)}'
                f' <span class="sc-n">{sum(f in tags(i) for i in items)}</span></button>' for f, word in g["chips"])
            groups.append(f'<span class="sc-group" role="group" aria-label="{esc(g["group"])}">'
                          f'<span class="sc-group-name">{esc(g["group"])}</span>{chips}</span>')
        bar = (f'<div class="sc-filters" hidden><div class="sc-chips">{"".join(groups)}</div>'
               f'<div class="sc-find"><input type="search" class="sc-search" placeholder="Search the showcase" '
               f'aria-label="Search the showcase" autocomplete="off"><span class="sc-shown" aria-live="polite">'
               f'{len(items)} shown</span><button type="button" class="sc-clear" hidden>Clear</button></div></div>')
        none = ('<p class="sc-none" hidden data-claim="none">Nothing here matches all of that. '
                '<button type="button" class="sc-clear-all">Clear the filters</button></p>')
        return f'<div class="sc-all">{bar}{none}</div>'


def html(site, which, p):
    cards = Cards(site, p)
    body = cards.filters() if which == "filters" else cards.group(which) if which in GROUPS else ""
    if not body:
        site.problems.append(f"{p.src}: @@showcase:{which}@@ is not a part of the showcase "
                             f"(filters, {', '.join(GROUPS)}), or names a group with no items")
    return site.hand_html(body, "docs/site/showcase.toml")


def text(site, which):
    """The same items in the Markdown twin: a line each."""
    items = [i for i in data(site)["item"] if i.get("group") == which]
    lines = [kinds(items), ""] if items else []
    for i in items:
        title, line = i.get("title"), i.get("line", "")
        if i["kind"] == "play":
            d = next(d for d in site.config["demo"] if d["name"] == i["play"])
            title, line = d["title"], d["say"] + f" (Played in the page at /{d['path']}/.)"
        what = ([data(site)["not_in"]] if i.get("status") == "dev" else []) + [LABEL[t] for t in i.get("tags", [])] + ([LABEL[i["lang"]]] if i.get("lang") else [])
        note = f" {i['note']}" if i.get("note") else ""
        look = f" {i['look']}" if i.get("look") else ""
        said = f" It prints: `{i['output'].replace(chr(10), ' ')}`" if i.get("output") else ""
        credit = f" Credit: {i['credit']}" if i.get("credit") else ""
        lines.append(f"- **{title}** ({', '.join(what)}): {line}{said}{look}{note}{credit}")
    return "\n".join(lines)
