---
name: frost-text
description: Use when displaying text, loading fonts, wrapping, outlining or shadowing words.
---

# text

Use when displaying text, loading fonts, wrapping, outlining or shadowing words.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Text` | `text` | text | `""` | What to write. `\n` starts a new line |
| `Text` | `size` | whole number | 1 | World units to one font pixel: a glyph is 5 by 8 font pixels, the next starts 6 further on and the next line 10 down, so a line of n letters is `(6n - 1) * size` wide. Less than 1 is 1 |
| `Text` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB` |
| `Text` | `align` | number | 0.5 | Where `Transform.x` is along each line: 0 its left end, 0.5 its middle, 1 its right end |
| `Text` | `layer` | whole number | 0 | Drawing order, shared with `Rect` and `Sprite` |
| `Text` | `source` | text | `""` | What the engine writes in place of `text`. `"fps"`: the pictures the screen showed over the last second, a Show FPS label; measured where the game is shown, so no script reads it and no checksum moves. A picture taken off-screen shows the rate the game asks for (`[window] fps`, or 60). `"error"`: the error that stopped the game, on its fatal card (`fatal`). `""`: `text` |
| `Shadow` | `color` | whole number | `0x000000` | The colour of the copy of the entity's text drawn under it |
| `Shadow` | `x` | number | 2 | How far right of the text the copy is drawn, in the text's units |
| `Shadow` | `y` | number | -2 | How far up; below the text is negative |
| `Shadow` | `blur` | number | 0 | How soft the copy's edge is, in the text's units, in a style with a `field`: with `x` and `y` 0, a glow. 0 is sharp |
| `Outline` | `color` | whole number | `0x000000` | The colour of the line |
| `Outline` | `width` | number | 2 | How far the line reaches out from the letters, in the text's units |
| `Font` | `style` | text | `""` | The text style the entity's `Text` is written in: a name under `[fonts]` in the project file. `""` is the built-in font |
| `Wrap` | `w` | number | 0 | The entity's `Text` starts a new line before a word that would pass this width, in units. 0: it does not |
| `Wrap` | `ellipsis` | true or false | false | Truncate each explicit line to `w` with `...` instead of wrapping; dots shorten when the width cannot fit them |

