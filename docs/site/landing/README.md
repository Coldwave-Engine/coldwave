The front page (/), and home/ beside it: edited here, by hand.

index.html goes to the site's root and home/ beside it. `scripts/site` writes them after
every other page, so the page made from docs/guide/index.md is replaced at / (that file
still writes /index.md, the front page's Markdown twin for agents).

As it is published, every block of index.html is checked for its source, as the docs'
hand-made parts are: a `data-src` naming a document and a heading in it, `data-src="facts"`
for a block whose numbers are all `{{facts:...}}` placeholders (filled from
docs/site/facts.json), or `data-claim="none"` for words that state no fact. The list is
docs/site/CLAIMS.md. A block with neither stops the build.

No measured number is typed here. A size always comes from facts.json: one written by hand
stops the build. The chart of the templates, its order and its widths, the lists of commands
and every part of a whole are worked out from the facts (scripts/site_lib/facts.py says how
each is written), and a number that only a document has is quoted from under its heading
(`{{said:PATH#HEADING|TEXT}}`, scripts/site_lib/claims.py).

History: until 2 December 2026 this folder was the output of the landing's own generator,
which lived outside this repository and was lost with the machine it was on. The page as it
was published then (coldwave.sh, 2 December) is what this folder started from, so nothing
of it was lost; from 8 December it is the source.

It is a page of its own: its header, its stylesheet (home/style.css, whose tokens are its
first block) and its script (home/app.js) are here, and it loads nothing of the docs' but
the fonts (/fonts/), the brand's pictures (/favicon.svg, /brand/), the script that plays a
game in a page (/play.js; `@@play:NAME@@`, whose styles are home/style.css's own) and its own
films and pictures (home/assets/). Nothing of a game is fetched before its Play. Its links to pages go to the docs' own address (docs/site.toml,
`docs_url`); the installer's line and llms.txt name this one.

Its header's links are written here, not filled from the docs' list: four of the five are
places on this page. `scripts/site_phone` opens every built page at a phone's widths and
holds that none scrolls sideways.
