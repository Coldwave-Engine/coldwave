## Example 1

```toml
# game.toml
[fonts]
body = { files = ["fonts/Inter.ttf", "fonts/NotoSansSC.otf"], size = 24 }

# a scene
[greeting]
Transform = { x = 160, y = 90 }
Text = { text = "Hello, 你好" }
Font = { style = "body" }
```

## Example 2

```toml
[menu]
Transform = {}
Screen = {}
Node = {}
Anchor = {}
Stack = { gap = 4 }

[start]
Transform = {}
Screen = {}
Node = { parent = "menu", w = 120, h = 28 }
Rect = { color = 0x334455, layer = 10 }
Text = { text = "START", layer = 11 }
Button = { event = "start" }
```

## Example 3

```toml
# Optional: text styles, which a text is written in with `Font = { style = "body" }`
# beside its `Text`. A style is a size in pixels (4 to 200) and one to eight TrueType or
# OpenType files; each character is drawn from the first that has it. The files ship
# with the game. Left out: every text is in the built-in pixel font. `field` (1 to 16)
# keeps the style's glyphs as distance fields reaching that many pixels: sharp at any
# size, and such a text can have an `Outline` and a soft `Shadow`. A field style drawn
# larger than its size (`[ui] fit`, a phone's pixels) keeps its fields as many times finer,
# up to 128 pixels to the em, and sets its letters (kerned by the font) on those finer
# pixels: a small style is whole and evenly spaced drawn large. `slant` leans each
# letter's top right by that part of its height (-1 to 1; 0.2 an italic), `spacing` adds
# ems between letters (-0.5 to 2) and `line` sets baselines that many times the font's
# apart (0.5 to 4). A text in a style reads markup (`<color=ffcc00>`, `<size=1.5>`,
# `<style=italic>`, `<icon=coin.png>`, `</>`). See Text.
[fonts]
body = { files = ["fonts/Inter.ttf", "fonts/NotoSansSC.otf"], size = 24 }
title = { files = ["fonts/Inter.ttf"], size = 64, field = 8 }
italic = { files = ["fonts/Inter.ttf"], size = 24, slant = 0.2, spacing = 0.05, line = 1.4 }
```

## Example 4

```toml
[ui.theme]
focus = 0xf2a53b
```

