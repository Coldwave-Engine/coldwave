"""One page of the site as HTML: the frame (top bar, left nav, contents) around a body."""
import html
import posixpath
import re

# The theme is set before the page paints, by a script of the site's own (no inline code,
# so the content security policy needs none): the reader's choice, else the system's.
THEME = '<script src="{root}theme.js"></script>'


def clean_links(page_html):
    """Links between pages without `.html` (and a folder's `index.html` as the folder), the
    form the host serves without a redirect."""
    def one(m):
        attr, url = m.group(1), m.group(2)
        if re.match(r"^[a-z]+:|^#|^//", url):
            return m.group(0)
        path, sep, fragment = url.partition("#")
        if path.endswith("index.html"):
            path = path[: -len("index.html")] or "./"
        elif path.endswith(".html"):
            path = path[: -len(".html")]
        return f'{attr}="{path}{sep}{fragment}"'
    return re.sub(r'(href)="([^"]*)"', one, page_html)


def esc(text):
    return html.escape(text, quote=True)


def logo(site, name):
    """One of the brand's drawings (docs/site/brand/NAME.svg), inline so it takes the
    text colour, or "" when the build shows another name than the drawings spell."""
    path = site.root / "docs/site/brand" / f"{name}.svg"
    if site.config["title"] != site.config.get("brand_drawn", "") or not path.is_file():
        return ""
    svg = path.read_text().strip()
    return svg.replace("<svg ", f'<svg class="logo-{name}" aria-hidden="true" focusable="false" ', 1)


# The header's links, in order: the docs' header, its menu on a phone and the front page's
# header (`{{doors}}` in docs/site/landing/index.html) are all this one list.
DOORS = (("Docs", "docs/index"), ("Showcase", "showcase"), ("Fusion", "fusion"), ("Blog", "blog"),
         ("For agents", "agents/index"), ("Reference", "reference/index"))


def doors(root, clean=False):
    """The header's links from a page whose way to the site's top is `root`; `clean` for
    the front page, whose addresses have no ending (`/docs/`, `/showcase`)."""
    def to(url):
        return root + (url.removesuffix("index") if clean else url + ".html")
    return "".join(f'<a href="{esc(to(url))}">{esc(name)}</a>' for name, url in DOORS)


def wordmark(site):
    """The product's name in the header: the drawn mark beside the name in type when the
    drawings are this build's, else type alone, split into a plain part and an accent part
    when asked."""
    name = site.config["title"]
    mark = logo(site, "mark")
    if mark:
        return f'<span class="wordmark drawn">{mark}<span>{esc(name)}</span></span>'
    split, case = getattr(site, "wordmark", (0, ""))
    kind = f"wordmark {case}".strip()
    if 0 < split < len(name):
        return f'<span class="{kind}">{esc(name[:split])}<b>{esc(name[split:])}</b></span>'
    return f'<span class="{kind}">{esc(name)}</span>'


LANG_SWITCH = ('<div class="lang-switch{extra}" role="group" aria-label="Language of the code samples">'
               '<button type="button" data-set-lang="luau">Luau</button><button type="button" data-set-lang="cs">C#</button></div>')


def front(site, root, clean=False):
    """The way to the front page. In a published build it is the site's own address: the same
    pages are served at the docs' address too, whose root is the docs' home."""
    if site.base and site.config.get("docs_url"):
        return site.config["site_url"].rstrip("/") + "/"
    return root if clean else f"{root}index.html"


def top(site, root, clean=False, lang=True):
    """The header every page has, the front page's too (`{{header}}` in its source): the
    name, the doors, Luau or C# where there is code, search, light or dark: Luau or C# before
    search, so search and what follows it stand at the same pixels on every page."""
    home = front(site, root, clean)
    return f"""<header class="top"><div class="top-in">
  <button class="menu" type="button" aria-label="Menu" aria-expanded="false" aria-controls="pages">&#9776;</button>
  <a class="brand" href="{home}" aria-label="{esc(site.config['title'])}, home">{wordmark(site)}</a>
  <nav class="doors" aria-label="Sections">
    {doors(root, clean)}
  </nav>
  {LANG_SWITCH.format(extra="") if lang else ""}
  <div class="search">
    <input type="search" placeholder="Search the docs" aria-label="Search the docs" autocomplete="off" spellcheck="false">
    <kbd>/</kbd>
    <ol class="results" hidden></ol>
  </div>
  <button class="find-open" type="button" aria-label="Search the docs" aria-expanded="false"><svg viewBox="0 0 16 16" width="17" height="17" aria-hidden="true"><circle cx="7" cy="7" r="5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M11 11l3.5 3.5" stroke="currentColor" stroke-width="1.6"/></svg></button>
  {outside_icons(site)}<button class="theme" type="button" aria-label="Switch between light and dark">&#9680;</button>
</div></header>
"""


# Marks of places outside the site, drawn inline in one colour as each brand asks: the
# GitHub mark (GitHub's own octicon) and Discord's Clyde (from Simple Icons, CC0).
MARKS = {
    "github": ('<svg viewBox="0 0 16 16" width="17" height="17" aria-hidden="true" focusable="false"><path fill="currentColor" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>'),
    "discord": ('<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" focusable="false"><path fill="currentColor" d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.74 19.74 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.041-.106 13.1 13.1 0 0 1-1.872-.892.077.077 0 0 1-.008-.128c.126-.094.252-.192.372-.291a.074.074 0 0 1 .078-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.3 12.3 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.84 19.84 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.03zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/></svg>'),
}


def outside(site):
    """The places outside the site this build shows (docs/site.toml `[links]`): those with
    an address, and the repositories only in a build with the source public."""
    shown = []
    for key, link in site.config.get("links", {}).items():
        if not link.get("url") or (link.get("source") and not getattr(site, "public_source", False)):
            continue
        shown.append((key, link["name"], link["url"]))
    return shown


def away(url, inner, label="", cls=""):
    """A link out of the site: a new tab, nothing of this page handed to it."""
    named = f' aria-label="{esc(label)}"' if label else ""
    kind = f' class="{cls}"' if cls else ""
    return f'<a{kind} href="{esc(url)}" target="_blank" rel="noopener"{named}>{inner}</a>'


def outside_icons(site):
    return "".join(away(url, MARKS[key], name, "out") for key, name, url in outside(site) if key in MARKS)


def outside_list(site):
    links = outside(site)
    if not links:
        return ""
    return '<nav class="out-list" aria-label="Elsewhere">' + "".join(away(url, esc(name)) for _, name, url in links) + "</nav>"


def help_lines(site):
    """Where to ask, where to report, how to contribute: one line each, for the places
    this build links."""
    links = {key: url for key, _, url in outside(site)}
    lines = []
    if "discord" in links:
        lines.append(("Ask a question, or show what you made, on " + away(links["discord"], "Discord") + ".", ""))
    if "github" in links:
        lines.append(("Report a bug in the " + away(links["github"] + "/issues", "issues") + ", with steps that reproduce it from a fresh start.", "CONTRIBUTING.md#issues"))
        lines.append(("To contribute, read " + away(links["github"] + "/blob/main/CONTRIBUTING.md", "how to contribute") + ": one problem per pull request, with how you verified it.", "CONTRIBUTING.md#pull-requests"))
    return lines


def help_list(site):
    lines = help_lines(site)
    if not lines:
        return ""
    return '<h2 id="help">Where to ask for help</h2><ul class="help-list">' + "".join(f"<li>{text}</li>" for text, _ in lines) + "</ul>"


def help_block(site):
    """The front page's block on getting help, or nothing when no place is linked."""
    lines = help_lines(site)
    if not lines:
        return ""
    items = "".join(f'<li{" data-src=" + chr(34) + src + chr(34) if src else " data-claim=" + chr(34) + "none" + chr(34)}>{text}</li>' for text, src in lines)
    return ('<section class="sec help" aria-labelledby="help"><header class="sec-head"><p class="cw-eyebrow" data-claim="none">Community</p>'
            '<h2 id="help" data-claim="none">Ask, report, contribute.</h2></header>'
            f'<ul class="help-list">{items}</ul></section>')


def footer(site, root, clean=False):
    """Every page's foot: the mark and the licence, then the site's links in three short
    columns; the community column only with places to link."""
    def to(url):
        return root + (url.removesuffix("index") if clean else url + ".html")
    links = {key: (name, url) for key, name, url in outside(site)}
    community = [away(url, esc(name)) for key, (name, url) in links.items() if key in ("discord", "github", "x", "youtube", "bluesky", "email")]
    if "github" in links:
        community.append(away(links["github"][1] + "/blob/main/CONTRIBUTING.md", "Contribute"))
    columns = [("Product", [f'<a href="{to(u)}">{n}</a>' for n, u in (("Docs", "docs/index"), ("Showcase", "showcase"), ("Fusion", "fusion"), ("What works today", "status"))]),
               ("Community", community),
               ("Project", [f'<a href="{to(u)}">{n}</a>' for n, u in (("Changelog", "changelog"), ("Licence", "license"), ("Credits", "credits"), ("For AI agents", "agents/index"))])]
    # Before the source is public, the licence is what it will be under, as the hero says.
    licence = (("Source available under " if getattr(site, "public_source", False) else "In private development, and source available at launch under ")
               + f'<a href="{to("license")}">the Coldwave License</a>: free for any game, commercial included.')
    cols = "".join(f'<div><h2>{t}</h2><ul>{"".join(f"<li>{a}</li>" for a in items)}</ul></div>' for t, items in columns if items)
    return f"""<footer class="site-foot">
  <div class="foot-about"><span class="foot-mark">{wordmark(site)}</span><p data-src="README.md#licence">{licence}</p><p class="fine" data-src="docs/guide/credits.md#sil-open-font-license-11">This site sets no cookies and runs no analytics. The typefaces are Mona Sans and IBM Plex Mono, under the SIL Open Font License.</p></div>
  <nav class="foot-cols" aria-label="More" data-claim="none">{cols}</nav>
</footer>
"""


def page(site, p, nav, prev, nxt):
    here = posixpath.dirname(p.url)
    root = posixpath.relpath(".", here) + "/" if here else ""

    def to(url, ext=".html"):
        return posixpath.relpath(url + ext, here or ".")

    groups, columns = [], []
    for title, audience, pages in nav:
        if len(pages) > 1 or pages[0].url != "index":
            links = "".join(f'<li><a href="{esc(to(q.url))}">{esc(q.nav or q.title)}</a></li>' for q in pages)
            columns.append(f'<div><h2>{esc(title)}</h2><ul>{links}</ul></div>')
        items, here_group = [], False
        for q in pages:
            current = q is p or q.url == p.parent
            here_group = here_group or current
            mark = ' aria-current="page"' if current else ""
            items.append(f'<li><a href="{esc(to(q.url))}"{mark}>{esc(q.nav or q.title)}</a></li>')
        if len(pages) == 1 and pages[0].url == "index":
            continue
        # Each group folds; the one holding this page, and short ones, start open.
        state = " open" if here_group or len(pages) <= 6 else ""
        groups.append(f'<details class="group"{state}><summary>{esc(title)}</summary><ul>{"".join(items)}</ul></details>')
    toc = [h for h in p.headings if h[0] == 2]
    toc_html = toc_fold = ""
    if len(toc) > 1:
        items = "".join(f'<li><a href="#{esc(h[2])}">{esc(h[1])}</a></li>' for h in toc)
        toc_html = f'<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>{items}</ul></nav>'
        # Where the column at the right does not fit, the same list folds above the article.
        toc_fold = f'<details class="toc-fold"><summary>On this page</summary><ul>{items}</ul></details>\n' if len(toc) > 2 else ""
    folder = getattr(site, "section_url", {}).get(p.section)
    section_crumb = (f'<a href="{esc(to(folder))}">{esc(p.section)}</a>' if folder and folder != p.url
                     else f'<span>{esc(p.section)}</span>')
    wide = getattr(p, "layout", "") == "wide"
    crumbs = (f'<nav class="crumbs" aria-label="Breadcrumb"><a href="{esc(to("docs/index"))}">Docs</a>'
              f'<span aria-hidden="true">/</span>{section_crumb}</nav>') if p.section and not wide else ""
    pager = []
    home = p.url == "index"
    if home:
        prev = nxt = None
        toc_html = toc_fold = ""
    if prev:
        before = front(site, root) if prev.url == "index" else to(prev.url)
        pager.append(f'<a class="prev" href="{esc(before)}"><span>Previous</span>{esc(prev.nav or prev.title)}</a>')
    if nxt:
        pager.append(f'<a class="next" href="{esc(to(nxt.url))}"><span>Next</span>{esc(nxt.nav or nxt.title)}</a>')
    # The page's title stands on the horizon in a band of Frozen Horizon, above the columns, with
    # the breadcrumb over it; the article starts with what follows the title.
    body, band = p.html, ""
    heading = re.match(r"\s*(<h1\b[^>]*>.*?</h1>)", body, re.S) if not home else None
    if heading:
        body = body[heading.end():]
        band = ('<header class="page-band"><div class="band-pic" aria-hidden="true"></div><div class="band-hz" aria-hidden="true"></div>'
                f'<div class="band-in">{crumbs}{heading.group(1)}</div></header>\n')
        crumbs = ""
    # a page lives at the docs' own address when the site has one (docs/site.toml `docs_url`)
    base = (site.config.get("docs_url") or site.config.get("site_url", "")).rstrip("/")
    # the docs' home is the root of that address (docs/site/deploy/worker.js)
    at_root = p.url == "index" or (p.url == "docs/index" and bool(site.config.get("docs_url")))
    clean = "" if at_root else (p.url[:-len("index")] if p.url.endswith("/index") else p.url)
    image = base + "/" + site.config.get("social_image", "") if base and site.config.get("social_image") else ""
    alt = site.config.get("social_image_alt", "")
    name = site.config["title"]
    title = f"{name}: {site.config['tagline'].rstrip('.')}" if home else f"{p.title} · {name}"
    kind = " home" if home else ""
    social = "\n".join(x for x in (
        f'<link rel="canonical" href="{esc(base)}/{esc(clean)}">' if base else "",
        f'<meta property="og:type" content="{"article" if getattr(p, "date", "") else "website"}">',
        f'<meta property="article:published_time" content="{esc(p.date)}">' if getattr(p, "date", "") else "",
        f'<meta property="og:site_name" content="{esc(name)}">',
        f'<meta property="og:title" content="{esc(title)}">',
        f'<meta property="og:description" content="{esc(p.description)}">',
        f'<meta property="og:url" content="{esc(base)}/{esc(clean)}">' if base else "",
        f'<meta property="og:image" content="{esc(image)}">' if image else "",
        '<meta property="og:image:width" content="1200">\n<meta property="og:image:height" content="630">' if image else "",
        f'<meta property="og:image:alt" content="{esc(alt)}">' if image and alt else "",
        f'<meta name="twitter:image" content="{esc(image)}">' if image else "",
        f'<meta name="twitter:image:alt" content="{esc(alt)}">' if image and alt else "",
        f'<meta name="twitter:card" content="summary_large_image">',
    ) if x)
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="dark light">
<meta name="theme-color" content="#08090b" media="(prefers-color-scheme: dark)">
<meta name="theme-color" content="#fbfbfa" media="(prefers-color-scheme: light)">
<title>{esc(title)}</title>
<meta name="description" content="{esc(p.description)}">
{social}
<link rel="alternate" type="text/markdown" href="{esc(to(p.url, '.md'))}">
<link rel="icon" href="{root}favicon.svg" type="image/svg+xml">
<link rel="icon" href="{root}brand/icon-32.png" type="image/png" sizes="32x32">
<link rel="icon" href="{root}brand/icon-16.png" type="image/png" sizes="16x16">
<link rel="apple-touch-icon" href="{root}brand/apple-touch-icon.png">

<link rel="preload" href="{root}fonts/mona-sans.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="{root}tokens.css">
<link rel="stylesheet" href="{root}style.css">
{THEME.format(root=root)}
</head>
<body data-root="{root}"{' class="landing"' if home else (' class="wide"' if getattr(p, "layout", "") == "wide" else "")}>
<a class="skip" href="#content">Skip to the content</a>
{top(site, root, lang=not (home or getattr(p, "layout", "") == "wide"))}{band if wide else ""}<div class="frame">
<aside class="nav" id="pages" aria-label="All pages"><nav class="doors-list" aria-label="Sections">{doors(root)}</nav>{"" if home or getattr(p, "layout", "") == "wide" else LANG_SWITCH.format(extra=" nav-lang")}{outside_list(site)}<button class="theme nav-theme" type="button">Light or dark</button><input class="filter" type="search" placeholder="Filter pages" aria-label="Filter pages" autocomplete="off">{"".join(groups)}</aside>
{"" if wide else band}<main id="content" class="{p.audience}{kind}">
{'' if home else crumbs}
{toc_fold}<article>
{body}{help_list(site) if p.url == "docs/index" else ""}
</article>
<footer class="page-foot">
  <div class="pager">{"".join(pager)}</div>
  <p class="twin"><a href="{esc(to(p.url, '.md'))}">View this page as Markdown</a></p>
</footer>
</main>
{toc_html}
</div>
{footer(site, root)}<script src="{root}site.js"></script>{f'<script src="{root}reel.js"></script>' if home or 'data-reel' in p.html else ""}<script src="{root}lightbox.js"></script>{f'<script src="{root}play.js"></script>' if 'class="play' in p.html else ""}{f'<script src="{root}showcase.js"></script>' if 'class="sc-grid' in p.html or 'class="sc-all' in p.html else ""}
</body>
</html>
"""
