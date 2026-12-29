# Design tokens

One set of tokens for the editor, the site and documents. No colour literal appears in
code; a source-scanning test enforces it (`DISCIPLINE.md`, section 14).

## Brand

The product is COLDWAVE and its logo is Horizon O (Meridian): the O of the wordmark cut by
the horizon, a heavy arc above the line, a light arc below and a blade that tapers to
nothing at both ends. The kit and its rules (pieces, the three symbol cuts by size,
clear space, minimum sizes, do and do not) are in the brand folder's `USAGE.md`; this
repository carries the wordmark as `docs/logo.svg` (ice, for dark grounds) and
`docs/logo_black.svg` (ink, for light ones), and the loader of a web export draws the
symbol's mid cut. The brand is cold only: no yellow, orange or red on the mark or as a
brand accent.

| Name | Hex | Use |
| --- | --- | --- |
| Ice | #d3e5ee | The mark and wordmark on dark; the loader's mark and line |
| White | #ffffff | One colour on dark, small sizes |
| Ink | #0a0e13 | One colour on light; dark ground |
| Night | #06080c | Page ground |
| Tile | #08090b | Favicon and app tile, the mark on it in white |
| Slate | #18232f | Panels, top of the tile gradient |
| Steel | #6f879a | Rules, secondary marks |
| Mist | #93a9b9 | Tagline, secondary text |
| Paper | #eef2f4 | Light ground |

The site adds ice blue #88c0d0 for links and focus and a little violet #c4a3bf.

## Colour

The working palette of the editor's screens, below, predates the Coldwave brand: its red
is a colour for actions and selection, not the brand, and never sits on or beside the
mark. A serif (Instrument Serif) carries the few big lines; everything else is the sans.
Hairlines and air instead of boxed panels. Small red text uses the tint #ff7885 on dark.

Each hue means one thing everywhere. Never use colour alone: a status also has a word, a
shape or a position.

| Token | Dark | Light | Means |
| --- | --- | --- | --- |
| `bg` | #15171c | #f7f4ef | Page ground |
| `panel` | #1a1d23 | #f0ece5 | Raised surface: cards, table heads, editor chrome |
| `panel-2` | #21242c | #e8e3da | Selected rows, code chips, hover |
| `line` | #2b2f38 | #d6d0c5 | Hairlines and control borders |
| `fg` | #eceae6 | #1b1a18 | Text |
| `mute` | #8f939d | #6f6a61 | Secondary text and labels. Core work |
| `verm` | #f2364b | #d21f3c | The primary action and selection (not the brand or the logo). Fills, borders and large type only. Editor work |
| `on-verm` | #ffffff | #ffffff | Text on a `verm` fill |
| `ochre` | #d9b98a | #8a6a34 | Warnings, time and budgets. Platform work |
| `green` | #7fd6a4 | #2f8156 | Passing checks, accepted changes. Script work |
| `teal` | #35c3d6 | #0b7285 | Physics and profiler work |
| `blue` | #8fb7ff | #2f62c4 | Agents, links, selection, information |
| `violet` | #b197fc | #6a45d1 | Render and UI work, keywords in code |

Hues appear as text, a small square, a 2 px rule or a 12 percent tint. Only the primary
button is a solid `verm` fill.

## Type

- **Archivo**, variable width: display at width 125 and weight 900, headings at width 112
  and weight 800, body at normal width, 15 px on a 1.5 line.
- **Spline Sans Mono** for labels, code, ids and every number in the editor. Labels are
  uppercase with 0.12em tracking.

## Shape and space

- Radius is 0 everywhere. Only status dots are round.
- Borders, not shadows: surfaces separate with a 1 px `line`.
- Spacing steps: 4, 8, 12, 16, 24, 36 px.

The browsable version is the Coldwave design system, kept by the maintainers outside this
repository.
