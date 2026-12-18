The front page (/), and home/ beside it: edited here, by hand.

index.html goes to the site's root and home/ beside it. `scripts/site` writes them after
every other page, so the page made from docs/guide/index.md is replaced at / (that file
still writes /index.md, the front page's Markdown twin for agents).

As it is published, every block of index.html is checked for its source, as the docs'
hand-made parts are: a `data-src` naming a document and a heading in it, `data-src="facts"`
for a block whose numbers are all `{{facts:...}}` placeholders (filled from
docs/site/facts.json), or `data-claim="none"` for words that state no fact. The list is
docs/site/CLAIMS.md. A block with neither stops the build.

History: until 2 December 2026 this folder was the output of the landing's own generator,
which lived outside this repository and was lost with the machine it was on. The page as it
was published then (coldwave.sh, 2 December) is what this folder started from, so nothing
of it was lost; from 8 December it is the source.

It uses, by absolute path, files the docs build writes: /tokens.css, /fonts/, /reel.js,
/video/reel.*, /favicon.svg, /brand/, /index.md, /llms.txt. Its scripts are home/app.js;
its films and pictures are home/assets/.

The header's links are not written here: `{{doors}}` in index.html is filled from the one
list the docs' header and its phone menu have (`DOORS` in scripts/site_lib/page.py), so a
page added to the header is in all three. Under 640 pixels the links fold into a menu
(`.top-menu`, home/style.css and home/app.js). `scripts/site_phone` opens every built page
at a phone's widths and holds that none scrolls sideways and that the menus open and close.
