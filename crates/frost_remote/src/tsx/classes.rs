//! A Tailwind class list as the engine's nodes take it ([`Style`]). Every class is one
//! of the page's tables (docs/guide/guides/ui2.md) or an error (`E0494`) that names the
//! nearest one that is, never ignored.

use super::theme::Theme;
use super::{did_you_mean, Fault};

/// A size along one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Size {
    Units(f64),
    Full,
}

/// The state colours of a control: focused, pressed, disabled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct States {
    pub(crate) focus: Option<i32>,
    pub(crate) pressed: Option<i32>,
    pub(crate) off: Option<i32>,
}

/// What a class list says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Style {
    /// `Stack.dir`, from `flex`, `flex-col` and the rest.
    pub(crate) flow: Option<&'static str>,
    pub(crate) grid: Option<u32>,
    pub(crate) rows: Option<f64>,
    pub(crate) gap: Option<f64>,
    /// Padding: left, right, top, bottom.
    pub(crate) pad: [Option<f64>; 4],
    /// `items-*`: 0, 0.5 or 1, or None for stretch.
    pub(crate) items: Option<Option<f64>>,
    pub(crate) justify: Option<&'static str>,
    pub(crate) grow: bool,
    pub(crate) w: Option<Size>,
    pub(crate) h: Option<Size>,
    pub(crate) min_w: Option<f64>,
    pub(crate) min_h: Option<f64>,
    pub(crate) absolute: bool,
    pub(crate) left: Option<f64>,
    pub(crate) right: Option<f64>,
    pub(crate) top: Option<f64>,
    pub(crate) bottom: Option<f64>,
    pub(crate) inset_x: bool,
    pub(crate) inset_y: bool,
    /// `left-1/2` and `-translate-x-1/2`, each seen: both, or the error says which is missing.
    pub(crate) half_x: (bool, bool),
    pub(crate) half_y: (bool, bool),
    pub(crate) z: f64,
    /// `rotate-N`: degrees clockwise, as CSS turns.
    pub(crate) rotate: Option<f64>,
    /// `object-cover`: a picture fills its box and is cut to it, not stretched.
    pub(crate) cover: bool,
    /// `mix-blend-plus-lighter` (or `mix-blend-screen`): a picture adds its light.
    pub(crate) add: bool,
    /// `text-shadow-*`: how soft and how far down a text's shadow is, in units.
    pub(crate) shadow: Option<(f64, f64)>,
    /// `rounded-*`: every corner's radius, then each corner's own (-1: every corner's).
    pub(crate) corners: Option<[f64; 5]>,
    /// `border-*`: its width, colour and how much it covers.
    pub(crate) border: Option<(f64, i32, f64)>,
    /// `shadow-*`: alpha, down, blur, inside; and `shadow-C/N`'s colour.
    pub(crate) box_shadow: Option<(f64, f64, f64, bool)>,
    pub(crate) shadow_colour: Option<(i32, f64)>,
    /// `ring-*`: its width (-1 none) at rest and as the control is focused, pressed or off,
    /// and its colour.
    pub(crate) ring: [Option<f64>; 4],
    pub(crate) ring_colour: Option<(i32, f64)>,
    /// `bg-gradient-to-*`: the angle (anticlockwise from the right), and `from-`, `via-`, `to-`.
    pub(crate) gradient: Option<f64>,
    /// `bg-radial` (`bg-radial-[at_25%_75%]`): round a point, from the left and the bottom
    /// in parts of the box, in place of along a line.
    pub(crate) radial: Option<(f64, f64)>,
    /// `backdrop-blur-*` and `backdrop-saturate-*`: glass, what is under the box blurred.
    pub(crate) glass: Option<(f64, f64)>,
    /// `border-t-white/N`: glass's crisp highlight inside the top edge (`Border.light`).
    pub(crate) light: Option<f64>,
    pub(crate) from: Option<(i32, f64)>,
    pub(crate) via: Option<i32>,
    pub(crate) to: Option<(i32, f64)>,
    /// `translate-x-N` and `translate-y-N`: right and down, in units.
    pub(crate) translate: (f64, f64),
    /// `transition`: the milliseconds and the easing a change of opacity or place takes.
    pub(crate) transition: Option<(f64, &'static str)>,
    pub(crate) scroll: Option<&'static str>,
    pub(crate) bg: Option<i32>,
    pub(crate) transparent: bool,
    /// How much `bg-C/N` covers, 0 to 1.
    pub(crate) bg_alpha: Option<f64>,
    pub(crate) text: Option<i32>,
    pub(crate) accent: Option<i32>,
    pub(crate) backdrop: Option<(i32, f64)>,
    pub(crate) font: Option<std::rc::Rc<str>>,
    pub(crate) size: Option<u32>,
    pub(crate) align: Option<f64>,
    pub(crate) truncate: bool,
    pub(crate) opacity: Option<f64>,
    pub(crate) hidden: bool,
    pub(crate) bg_states: States,
    pub(crate) text_states: States,
}

/// What a class is refused for: the start of it and the sentence.
const REFUSED: &[(&str, &str)] = &[
    ("m-", "margins are not taken: today's stacks have no margin; space children with the parent's `gap-N`, or pad the parent (`p-N`, `px-N`)"),
    ("mx-", "margins are not taken: space children with the parent's `gap-N`, or pad the parent (`px-N`)"),
    ("my-", "margins are not taken: space children with the parent's `gap-N`, or pad the parent (`py-N`)"),
    ("mt-", "margins are not taken: space children with the parent's `gap-N`, or pad the parent (`pt-N`)"),
    ("mb-", "margins are not taken: space children with the parent's `gap-N`, or pad the parent (`pb-N`)"),
    ("ml-", "margins are not taken: space children with the parent's `gap-N`, or pad the parent (`pl-N`)"),
    ("mr-", "margins are not taken: space children with the parent's `gap-N`, or pad the parent (`pr-N`)"),
    ("space-", "`space-*` is not taken: write `gap-N` on the stack"),
    ("flex-wrap", "wrapping is not taken yet: today's stacks keep one line; use `grid grid-cols-N`"),
    ("shrink", "`shrink` is not taken yet: today's stacks do not shrink their children"),
    ("basis-", "`basis-*` is not taken yet: give a size with `w-N` or `h-N`"),
    ("justify-around", "`justify-around` is not taken: `justify-evenly` and `justify-between` are"),
    ("max-w", "`max-w-*` is not taken yet: give a size with `w-N`"),
    ("max-h", "`max-h-*` is not taken yet: give a size with `h-N`"),
    ("relative", "`relative` is not taken: an `absolute` child is placed in the box it is in already"),
    ("fixed", "`fixed` is not taken: place by the frame with `absolute` on a screen's outer element"),
    ("sticky", "`sticky` is not taken"),
    ("outline", "outlines are not taken yet: show the focus with `focus:bg-C` or `focus:text-C`"),
    ("transition-colors", "colours do not transition yet: `transition` moves opacity and `translate-*`"),
    ("animate-", "animations are not taken yet"),
    ("leading-", "line height is a text style's `line` under `[fonts]`: name the style in the theme (`--font-body: body`)"),
    ("tracking-", "letter spacing is a text style's `spacing` under `[fonts]`: name the style in the theme"),
    ("font-bold", "weights are text styles: add a style under `[fonts]` and name it in the theme (`--font-bold: bold`)"),
    ("font-semibold", "weights are text styles: add a style under `[fonts]` and name it in the theme"),
    ("font-medium", "weights are text styles: add a style under `[fonts]` and name it in the theme"),
    ("italic", "an italic is a text style with `slant` under `[fonts]`: name it in the theme"),
    ("uppercase", "write the words in the case you want them"),
    ("text-sm", "text sizes are whole multiples of a style: `text-base` is the smallest; for smaller text make a smaller style under `[fonts]`"),
    ("text-xs", "text sizes are whole multiples of a style: `text-base` is the smallest; for smaller text make a smaller style under `[fonts]`"),
    ("cursor-", "the pointer has no cursor style here"),
    ("select-", "text cannot be selected here"),
    ("block", "a `div` is a box already: leave `block` out"),
    ("inline", "boxes here are not inline: lay them out with `flex`"),
];

const VARIANTS: &[&str] = &["focus", "focus-visible", "hover", "active", "disabled", "backdrop"];

/// Every class form, for "did you mean".
const FORMS: &[&str] = &[
    "flex",
    "flex-row",
    "flex-col",
    "flex-row-reverse",
    "flex-col-reverse",
    "grid",
    "grid-cols-2",
    "auto-rows-[20]",
    "gap-2",
    "p-2",
    "px-2",
    "py-2",
    "pt-2",
    "pr-2",
    "pb-2",
    "pl-2",
    "items-start",
    "items-center",
    "items-end",
    "items-stretch",
    "justify-start",
    "justify-center",
    "justify-end",
    "justify-between",
    "justify-evenly",
    "flex-1",
    "grow",
    "w-10",
    "h-10",
    "size-10",
    "w-full",
    "h-full",
    "min-w-10",
    "min-h-10",
    "absolute",
    "top-2",
    "bottom-2",
    "left-2",
    "right-2",
    "inset-0",
    "inset-x-0",
    "inset-y-0",
    "left-1/2",
    "top-1/2",
    "-translate-x-1/2",
    "-translate-y-1/2",
    "z-10",
    "overflow-y-auto",
    "overflow-x-auto",
    "overflow-auto",
    "overflow-hidden",
    "bg-transparent",
    "text-base",
    "text-lg",
    "text-xl",
    "text-2xl",
    "text-left",
    "text-center",
    "text-right",
    "truncate",
    "opacity-50",
    "hidden",
];

fn fault(at: usize, class: &str, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0494", format!("`{class}`: {}", said.into()))
}

/// A number of the spacing scale (`4`, `0.5`, `[110]`), in design units.
fn units(written: &str, theme: &Theme) -> Option<Result<f64, String>> {
    if let Some(inner) = written.strip_prefix('[').and_then(|w| w.strip_suffix(']')) {
        if let Some(number) = inner.strip_suffix("px") {
            return Some(Err(format!("numbers here are design units, not pixels: write `[{number}]`")));
        }
        return Some(
            inner.parse::<f64>().map_err(|_| format!("`[{inner}]` is not a number of units, like `[110]`")),
        );
    }
    if written == "px" {
        return Some(Ok(1.0));
    }
    written.parse::<f64>().ok().filter(|n| *n >= 0.0).map(|n| Ok(n * theme.spacing))
}

/// Reads a whole class list. `at` is where the list was written, for every error.
type Styles = std::collections::HashMap<u64, std::collections::HashMap<Box<str>, Style>>;

thread_local! {
    /// Each class list's style by its theme (`Theme::id`) and its text.
    static STYLES: std::cell::RefCell<Styles> = Default::default();
}

/// A class list's style (`style`), worked out once a theme: kept by its text.
pub(crate) fn kept(list: &str, at: usize, theme: &Theme) -> Result<Style, Fault> {
    if theme.id == 0 {
        return style(list, at, theme);
    }
    let found = STYLES.with_borrow(|styles| styles.get(&theme.id)?.get(list).cloned());
    if let Some(style) = found {
        return Ok(style);
    }
    let made = style(list, at, theme)?;
    STYLES.with_borrow_mut(|styles| {
        if styles.len() > 64 {
            styles.clear();
        }
        let of = styles.entry(theme.id).or_default();
        if of.len() >= 4096 {
            of.clear();
        }
        of.insert(list.into(), made.clone());
    });
    Ok(made)
}

pub(crate) fn style(list: &str, at: usize, theme: &Theme) -> Result<Style, Fault> {
    let mut style = Style::default();
    for class in list.split_whitespace() {
        one(&mut style, class, at, theme)?;
    }
    // Tailwind's default family: every text's style unless it names another.
    if style.font.is_none() {
        style.font = theme.fonts.iter().find(|(name, _)| name == "sans").map(|(_, style)| style.clone());
    }
    if style.half_x.0 != style.half_x.1 {
        let missing = if style.half_x.0 { "-translate-x-1/2" } else { "left-1/2" };
        return Err(fault(
            at,
            if style.half_x.0 { "left-1/2" } else { "-translate-x-1/2" },
            format!("centring across is the pair `left-1/2 -translate-x-1/2`: add `{missing}`"),
        ));
    }
    if style.half_y.0 != style.half_y.1 {
        let missing = if style.half_y.0 { "-translate-y-1/2" } else { "top-1/2" };
        return Err(fault(
            at,
            if style.half_y.0 { "top-1/2" } else { "-translate-y-1/2" },
            format!("centring up and down is the pair `top-1/2 -translate-y-1/2`: add `{missing}`"),
        ));
    }
    Ok(style)
}

fn colour(name: &str, theme: &Theme) -> Option<i32> {
    theme.colours.iter().find(|(known, _)| known == name).map(|(_, value)| *value)
}

/// A colour with what it covers: `ink`, `ink/50`.
fn coloured(written: &str, class: &str, at: usize, theme: &Theme) -> Result<(i32, Option<f64>), Fault> {
    let (name, alpha) = match written.split_once('/') {
        Some((name, alpha)) => {
            let alpha = alpha.parse::<f64>().ok().filter(|a| (0.0..=100.0).contains(a));
            let alpha = alpha.ok_or_else(|| {
                fault(at, class, "after `/` comes how much the colour covers, 0 to 100: `bg-black/50`")
            })?;
            (name, Some(alpha / 100.0))
        }
        None => (written, None),
    };
    match colour(name, theme) {
        Some(value) => Ok((value, alpha)),
        None => Err(fault(
            at,
            class,
            format!(
                "the theme has no colour `{name}`: add `--color-{name}: #rrggbb;` to its `@theme` block.{}",
                did_you_mean(name, theme.colours.iter().map(|(known, _)| known.as_str()))
            ),
        )),
    }
}

fn one(style: &mut Style, class: &str, at: usize, theme: &Theme) -> Result<(), Fault> {
    if let Some((variant, rest)) = class.split_once(':') {
        if ["sm", "md", "lg", "xl", "2xl"].contains(&variant) {
            return Err(fault(
                at,
                class,
                "breakpoints are not taken yet: one layout, at the design height, as wide as the window",
            ));
        }
        if !VARIANTS.contains(&variant) {
            return Err(fault(at, class, format!("`{variant}:` is not a state this takes: `focus:`, `hover:`, `active:`, `disabled:`, `backdrop:`.{}", did_you_mean(variant, VARIANTS.iter().copied()))));
        }
        if let Some(width) = rest.strip_prefix("ring") {
            let width = ring_width(width, theme)
                .ok_or_else(|| fault(at, class, "a ring's width is `ring`, `ring-2` or `ring-[N]`"))?;
            let slot = match variant {
                "active" => 2,
                "disabled" => 3,
                "backdrop" => return Err(fault(at, class, "a backdrop takes `backdrop:bg-C/N` only")),
                _ => 1,
            };
            style.ring[slot] = Some(width);
            return Ok(());
        }
        let (kind, name) = match (rest.strip_prefix("bg-"), rest.strip_prefix("text-")) {
            (Some(name), _) => ("bg", name),
            (_, Some(name)) => ("text", name),
            _ => return Err(fault(at, class, format!("after `{variant}:` this takes `bg-C` or `text-C`"))),
        };
        let (value, alpha) = coloured(name, class, at, theme)?;
        if variant == "backdrop" {
            if kind != "bg" {
                return Err(fault(at, class, "a dialog's backdrop takes `backdrop:bg-C/N`"));
            }
            style.backdrop = Some((value, alpha.unwrap_or(1.0)));
            return Ok(());
        }
        if alpha.is_some() {
            return Err(fault(at, class, "a state's colour covers all of the node: leave out the `/N`"));
        }
        let states = if kind == "bg" { &mut style.bg_states } else { &mut style.text_states };
        let slot = match variant {
            "active" => &mut states.pressed,
            "disabled" => &mut states.off,
            _ => &mut states.focus,
        };
        if slot.is_some_and(|was| was != value) {
            return Err(fault(at, class, "the pointer gives the focus to the node it is over, so `hover:`, `focus:` and `focus-visible:` are one state here: give them one colour"));
        }
        *slot = Some(value);
        return Ok(());
    }
    let number = |written: &str| -> Result<f64, Fault> {
        match units(written, theme) {
            Some(result) => result.map_err(|why| fault(at, class, why)),
            None => {
                Err(fault(at, class, "expected a number of the spacing scale (`4`) or of units (`[110]`)"))
            }
        }
    };
    let size = |written: &str| -> Result<Size, Fault> {
        match written {
            "full" => Ok(Size::Full),
            "screen" => Err(fault(
                at,
                class,
                "the frame is filled with `absolute inset-0` on a screen's outer element",
            )),
            written if written.contains('/') => {
                Err(fault(at, class, "fractions of a size are not taken yet: `w-full`, or `flex-1` to share"))
            }
            written => number(written).map(Size::Units),
        }
    };
    match class {
        "flex" | "flex-row" => style.flow = Some("right"),
        "flex-col" => style.flow = Some("down"),
        "flex-row-reverse" => style.flow = Some("left"),
        "flex-col-reverse" => style.flow = Some("up"),
        "grid" => style.grid = Some(style.grid.unwrap_or(1)),
        "items-start" => style.items = Some(Some(0.0)),
        "items-center" => style.items = Some(Some(0.5)),
        "items-end" => style.items = Some(Some(1.0)),
        "items-stretch" => style.items = Some(None),
        "justify-start" | "justify-center" | "justify-end" | "justify-between" | "justify-evenly" => {
            style.justify = Some(match class {
                "justify-start" => "start",
                "justify-center" => "center",
                "justify-end" => "end",
                "justify-between" => "between",
                _ => "evenly",
            })
        }
        "flex-1" | "grow" => style.grow = true,
        "transition" | "transition-opacity" | "transition-transform" | "transition-all" => {
            style.transition = Some(style.transition.unwrap_or((150.0, "in_out_quad")))
        }
        "ease-linear" | "ease-in" | "ease-out" | "ease-in-out" => {
            let ease = match class {
                "ease-linear" => "linear",
                "ease-in" => "in_quad",
                "ease-out" => "out_quad",
                _ => "in_out_quad",
            };
            style.transition = Some((style.transition.map_or(150.0, |t| t.0), ease));
        }
        "absolute" => style.absolute = true,
        "inset-0" => (style.inset_x, style.inset_y) = (true, true),
        "inset-x-0" => style.inset_x = true,
        "inset-y-0" => style.inset_y = true,
        "left-1/2" => style.half_x.0 = true,
        "-translate-x-1/2" => style.half_x.1 = true,
        "top-1/2" => style.half_y.0 = true,
        "-translate-y-1/2" => style.half_y.1 = true,
        "overflow-y-auto" | "overflow-y-scroll" => style.scroll = Some("y"),
        "overflow-x-auto" | "overflow-x-scroll" => style.scroll = Some("x"),
        "overflow-auto" | "overflow-scroll" => style.scroll = Some("both"),
        "overflow-hidden" | "overflow-clip" => style.scroll = Some("none"),
        "object-cover" => style.cover = true,
        "object-fill" => style.cover = false,
        "mix-blend-plus-lighter" | "mix-blend-screen" => style.add = true,
        "bg-transparent" => style.transparent = true,
        "text-base" => style.size = Some(1),
        "text-lg" => style.size = Some(2),
        "text-xl" => style.size = Some(3),
        "text-2xl" => style.size = Some(4),
        "text-3xl" | "text-4xl" | "text-5xl" => {
            style.size = Some(match class {
                "text-3xl" => 5,
                "text-4xl" => 6,
                _ => 8,
            })
        }
        "text-left" => style.align = Some(0.0),
        "text-center" => style.align = Some(0.5),
        "text-right" => style.align = Some(1.0),
        "truncate" => style.truncate = true,
        "hidden" => style.hidden = true,
        _ => return prefixed(style, class, at, theme, &number, &size),
    }
    Ok(())
}

fn prefixed(
    style: &mut Style,
    class: &str,
    at: usize,
    theme: &Theme,
    number: &dyn Fn(&str) -> Result<f64, Fault>,
    size: &dyn Fn(&str) -> Result<Size, Fault>,
) -> Result<(), Fault> {
    if let Some(rest) = class.strip_prefix("grid-cols-") {
        let columns = rest.parse::<u32>().ok().filter(|n| (1..=32).contains(n));
        style.grid =
            Some(columns.ok_or_else(|| fault(at, class, "columns are a whole number, `grid-cols-3`"))?);
    } else if let Some(rest) = class.strip_prefix("auto-rows-") {
        style.rows = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("gap-") {
        if rest.starts_with("x-") || rest.starts_with("y-") {
            return Err(fault(at, class, "one gap both ways: `gap-N`"));
        }
        style.gap = Some(number(rest)?);
    } else if let Some((sides, rest)) = padding(class) {
        let value = number(rest)?;
        for side in sides {
            style.pad[*side] = Some(value);
        }
    } else if let Some(rest) = class.strip_prefix("size-") {
        let value = size(rest)?;
        (style.w, style.h) = (Some(value), Some(value));
    } else if let Some(rest) = class.strip_prefix("min-w-") {
        style.min_w = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("min-h-") {
        style.min_h = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("w-") {
        style.w = Some(size(rest)?);
    } else if let Some(rest) = class.strip_prefix("h-") {
        style.h = Some(size(rest)?);
    } else if let Some(rest) = class.strip_prefix("top-") {
        style.top = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("bottom-") {
        style.bottom = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("inset-x-") {
        (style.left, style.right) = (Some(number(rest)?), Some(number(rest)?));
    } else if let Some(rest) = class.strip_prefix("inset-y-") {
        (style.top, style.bottom) = (Some(number(rest)?), Some(number(rest)?));
    } else if let Some(rest) = class.strip_prefix("inset-") {
        let n = number(rest)?;
        (style.left, style.right, style.top, style.bottom) = (Some(n), Some(n), Some(n), Some(n));
    } else if let Some(rest) = class.strip_prefix("left-") {
        style.left = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("right-") {
        style.right = Some(number(rest)?);
    } else if let Some(rest) = class.strip_prefix("duration-") {
        let rest = rest
            .strip_prefix('[')
            .and_then(|r| r.strip_suffix(']'))
            .map_or(rest, |r| r.trim_end_matches("ms"));
        let ms = rest.parse::<f64>().ok().filter(|ms| (0.0..=10000.0).contains(ms));
        let ms = ms.ok_or_else(|| fault(at, class, "a duration is milliseconds, `duration-300`"))?;
        style.transition = Some((ms, style.transition.map_or("in_out_quad", |t| t.1)));
    } else if let Some((sign, axis, rest)) = translate(class) {
        let value = sign * number(rest)?;
        if axis == 'x' {
            style.translate.0 = value;
        } else {
            style.translate.1 = value;
        }
    } else if let Some(rest) = class.strip_prefix("text-shadow") {
        style.shadow = Some(match rest {
            "-xs" => (0.0, 1.0),
            "-sm" | "" => (1.0, 1.0),
            "-md" => (2.0, 1.5),
            // A dark glow all round: words readable on bright sky and dark shade alike.
            "-lg" => (5.0, 0.0),
            "-none" => (0.0, 0.0),
            _ => {
                return Err(fault(
                    at,
                    class,
                    "a text's shadow is `text-shadow-xs`, `-sm`, `-md`, `-lg` or `-none`",
                ))
            }
        });
    } else if let Some((sign, rest)) =
        class.strip_prefix("-rotate-").map(|r| (-1.0, r)).or(class.strip_prefix("rotate-").map(|r| (1.0, r)))
    {
        let degrees = units(rest, &Theme { spacing: 1.0, ..Theme::default() });
        let degrees = degrees
            .and_then(Result::ok)
            .ok_or_else(|| fault(at, class, "a turn is degrees, `rotate-45` or `rotate-[12]`"))?;
        style.rotate = Some(sign * degrees);
    } else if look(style, class, at, theme)? {
    } else if let Some(rest) = class.strip_prefix("z-") {
        style.z = rest
            .parse::<f64>()
            .ok()
            .filter(|z| (0.0..=50.0).contains(z))
            .ok_or_else(|| fault(at, class, "stacking is `z-0` to `z-50`"))?;
    } else if let Some(rest) = class.strip_prefix("opacity-") {
        let value = rest.parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v));
        style.opacity =
            Some(value.ok_or_else(|| fault(at, class, "opacity is `opacity-0` to `opacity-100`"))? / 100.0);
    } else if let Some(rest) = class.strip_prefix("bg-") {
        let (value, alpha) = coloured(rest, class, at, theme)?;
        (style.bg, style.bg_alpha) = (Some(value), alpha);
    } else if let Some(rest) = class.strip_prefix("accent-") {
        let (value, alpha) = coloured(rest, class, at, theme)?;
        if alpha.is_some() {
            return Err(fault(at, class, "a fill's colour covers all of it: leave out the `/N`"));
        }
        style.accent = Some(value);
    } else if let Some(rest) = class.strip_prefix("font-") {
        if !theme.fonts.iter().any(|(name, _)| name == rest) {
            if let Some((_, said)) = REFUSED.iter().find(|(start, _)| class.starts_with(start)) {
                return Err(fault(at, class, *said));
            }
            return Err(fault(at, class, format!("the theme has no font `{rest}`: add `--font-{rest}: STYLE;` naming a text style under `[fonts]`.{}", did_you_mean(rest, theme.fonts.iter().map(|(n, _)| n.as_str())))));
        }
        style.font = theme.fonts.iter().find(|(name, _)| name == rest).map(|(_, style)| style.clone());
    } else if let Some(rest) = class.strip_prefix("text-") {
        if let Some((_, said)) = REFUSED.iter().find(|(start, _)| class == *start) {
            return Err(fault(at, class, *said));
        }
        let (value, alpha) = coloured(rest, class, at, theme)?;
        if alpha.is_some() {
            return Err(fault(at, class, "text covers all its letters: fade it with `opacity-N`"));
        }
        style.text = Some(value);
    } else if let Some((_, said)) =
        REFUSED.iter().find(|(start, _)| class.starts_with(start) || class.starts_with(&format!("-{start}")))
    {
        return Err(fault(at, class, *said));
    } else {
        return Err(fault(
            at,
            class,
            format!("this class is not taken.{}", did_you_mean(class, FORMS.iter().copied())),
        ));
    }
    Ok(())
}

/// A Tailwind length in pixels as design units: a quarter of a step of the spacing scale,
/// so `--spacing: 4` makes a pixel a unit.
fn px(pixels: f64, theme: &Theme) -> f64 {
    pixels * theme.spacing / 4.0
}

fn ring_width(rest: &str, theme: &Theme) -> Option<f64> {
    match rest {
        "" => Some(px(1.0, theme)),
        rest => {
            let rest = rest.strip_prefix('-')?;
            if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                return inner.parse().ok();
            }
            rest.parse::<f64>().ok().map(|n| px(n, theme))
        }
    }
}

/// The classes of a box's look, drawn by the renderer's boxes: corners, border, shadow,
/// ring and gradient. True when `class` is one of them.
fn look(style: &mut Style, class: &str, at: usize, theme: &Theme) -> Result<bool, Fault> {
    if let Some(rest) = class.strip_prefix("border-t-white") {
        let alpha = match rest.strip_prefix('/') {
            None if rest.is_empty() => 1.0,
            Some(n) => {
                n.parse::<f64>().map(|n| n / 100.0).map_err(|_| fault(at, class, "`border-t-white/20`"))?
            }
            None => return Err(fault(at, class, "`border-t-white/20`: glass's highlight along the top")),
        };
        style.light = Some(alpha);
        return Ok(true);
    }
    let radius = |size: &str| -> Option<f64> {
        Some(match size {
            "" => px(4.0, theme),
            "-none" => 0.0,
            "-sm" => px(2.0, theme),
            "-md" => px(6.0, theme),
            "-lg" => px(8.0, theme),
            "-xl" => px(12.0, theme),
            "-2xl" => px(16.0, theme),
            "-3xl" => px(24.0, theme),
            "-full" => 9999.0,
            other => other.strip_prefix("-[")?.strip_suffix(']')?.parse().ok()?,
        })
    };
    if let Some(rest) = class.strip_prefix("rounded") {
        let corners = style.corners.get_or_insert([0.0, -1.0, -1.0, -1.0, -1.0]);
        let sides: [(&str, &[usize]); 9] = [
            ("-tl", &[1]),
            ("-tr", &[2]),
            ("-br", &[3]),
            ("-bl", &[4]),
            ("-t", &[1, 2]),
            ("-r", &[2, 3]),
            ("-b", &[3, 4]),
            ("-l", &[4, 1]),
            ("", &[0]),
        ];
        for (side, which) in sides {
            let Some(size) = rest.strip_prefix(side) else { continue };
            let Some(r) = radius(size) else { continue };
            for corner in which {
                corners[*corner] = r;
            }
            return Ok(true);
        }
        return Err(fault(at, class, "a radius is `rounded`, `rounded-sm` to `rounded-3xl`, `rounded-full` or `rounded-[N]`, for every corner or one (`rounded-tl-lg`)"));
    }
    if let Some(rest) = class.strip_prefix("border") {
        let (width, colour, alpha) = style.border.unwrap_or((0.0, 0xffffff, 1.0));
        if let Some(width) = ring_width(rest, theme) {
            style.border = Some((width, colour, alpha));
            return Ok(true);
        }
        if let Some(name) = rest.strip_prefix('-') {
            let (colour, alpha) = coloured(name, class, at, theme)?;
            let width = if width == 0.0 { px(1.0, theme) } else { width };
            style.border = Some((width, colour, alpha.unwrap_or(1.0)));
            return Ok(true);
        }
    }
    if class == "shadow-inner" {
        style.box_shadow = Some((0.15, px(1.0, theme), px(2.0, theme), true));
        return Ok(true);
    }
    if let Some(rest) = class.strip_prefix("shadow") {
        let sizes: [(&str, f64, f64, f64); 7] = [
            ("", 0.15, 1.0, 3.0),
            ("-sm", 0.1, 1.0, 2.0),
            ("-md", 0.2, 4.0, 6.0),
            ("-lg", 0.25, 10.0, 15.0),
            ("-xl", 0.3, 20.0, 25.0),
            ("-2xl", 0.35, 25.0, 50.0),
            ("-none", 0.0, 0.0, 0.0),
        ];
        if let Some((_, alpha, down, blur)) = sizes.iter().find(|(size, ..)| *size == rest) {
            style.box_shadow = Some((*alpha, px(*down, theme), px(*blur, theme), false));
            return Ok(true);
        }
        if let Some(name) = rest.strip_prefix('-') {
            let (colour, alpha) = coloured(name, class, at, theme)?;
            style.shadow_colour = Some((colour, alpha.unwrap_or(1.0)));
            return Ok(true);
        }
    }
    if let Some(rest) = class.strip_prefix("ring") {
        if let Some(width) = ring_width(rest, theme) {
            style.ring[0] = Some(width);
            return Ok(true);
        }
        if rest.starts_with("-offset") {
            return Err(fault(
                at,
                class,
                "a ring here stands on the box's edge: `ring-offset-*` is not taken",
            ));
        }
        if let Some(name) = rest.strip_prefix('-') {
            let (colour, alpha) = coloured(name, class, at, theme)?;
            style.ring_colour = Some((colour, alpha.unwrap_or(1.0)));
            return Ok(true);
        }
    }
    if class == "bg-radial" || class.starts_with("bg-radial-[at_") {
        let at_point = class.strip_prefix("bg-radial-[at_").and_then(|rest| rest.strip_suffix(']'));
        let point = match at_point {
            None => (0.5, 0.5),
            Some(point) => {
                let parts: Vec<Option<f64>> = point
                    .split('_')
                    .map(|p| p.strip_suffix('%').and_then(|n| n.parse::<f64>().ok()).map(|n| n / 100.0))
                    .collect();
                match parts.as_slice() {
                    [Some(x), Some(y)] => (*x, 1.0 - *y),
                    _ => {
                        return Err(fault(
                            at,
                            class,
                            "a round gradient's middle is `bg-radial-[at_25%_75%]`: across, then down",
                        ))
                    }
                }
            }
        };
        style.radial = Some(point);
        style.gradient = Some(style.gradient.unwrap_or(270.0));
        return Ok(true);
    }
    if let Some(rest) = class.strip_prefix("backdrop-blur") {
        let blur = match rest {
            "-none" => 0.0,
            "-xs" => 2.0,
            "-sm" => 4.0,
            "" => 8.0,
            "-md" => 12.0,
            "-lg" => 16.0,
            "-xl" => 24.0,
            "-2xl" => 40.0,
            "-3xl" => 64.0,
            _ => return Err(fault(at, class, "a blur behind is `backdrop-blur-sm`, `-md`, `-lg` or `-xl`")),
        };
        style.glass = Some((blur, style.glass.map_or(1.0, |b| b.1)));
        return Ok(true);
    }
    if let Some(rest) = class.strip_prefix("backdrop-saturate-") {
        let n = rest.parse::<f64>().map_err(|_| fault(at, class, "`backdrop-saturate-150`: a percentage"))?;
        style.glass = Some((style.glass.map_or(8.0, |b| b.0), n / 100.0));
        return Ok(true);
    }
    let way = class.strip_prefix("bg-gradient-to-").or(class.strip_prefix("bg-linear-to-"));
    if let Some(way) = way {
        let angle = match way {
            "r" => 0.0,
            "tr" => 45.0,
            "t" => 90.0,
            "tl" => 135.0,
            "l" => 180.0,
            "bl" => 225.0,
            "b" => 270.0,
            "br" => 315.0,
            _ => {
                return Err(fault(
                    at,
                    class,
                    "a gradient runs `-to-t`, `-to-b`, `-to-l`, `-to-r` or a corner, `-to-br`",
                ))
            }
        };
        style.gradient = Some(angle);
        return Ok(true);
    }
    for (prefix, slot) in [("from-", 0), ("via-", 1), ("to-", 2)] {
        if let Some(name) = class.strip_prefix(prefix) {
            if name.ends_with('%') {
                return Err(fault(
                    at,
                    class,
                    "a gradient's stops are its ends and its middle here: leave out the `%`",
                ));
            }
            let (colour, alpha) = coloured(name, class, at, theme)?;
            let alpha = alpha.unwrap_or(1.0);
            match slot {
                0 => style.from = Some((colour, alpha)),
                1 => style.via = Some(colour),
                _ => style.to = Some((colour, alpha)),
            }
            return Ok(true);
        }
    }
    Ok(false)
}

/// `translate-x-4`, `-translate-y-2`: the sign, the axis and the number. Not the
/// centring halves, which are read before.
fn translate(class: &str) -> Option<(f64, char, &str)> {
    let (sign, rest) = match class.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, class),
    };
    let rest = rest.strip_prefix("translate-")?;
    let (axis, rest) = rest.split_at_checked(2)?;
    let axis = match axis {
        "x-" => 'x',
        "y-" => 'y',
        _ => return None,
    };
    (!rest.contains('/')).then_some((sign, axis, rest))
}

/// The sides a padding class sets (left, right, top, bottom) and what follows it.
fn padding(class: &str) -> Option<(&'static [usize], &str)> {
    const SIDES: &[(&str, &[usize])] = &[
        ("p-", &[0, 1, 2, 3]),
        ("px-", &[0, 1]),
        ("py-", &[2, 3]),
        ("pl-", &[0]),
        ("pr-", &[1]),
        ("pt-", &[2]),
        ("pb-", &[3]),
        ("ps-", &[0]),
        ("pe-", &[1]),
    ];
    SIDES.iter().find_map(|(start, sides)| class.strip_prefix(start).map(|rest| (*sides, rest)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        let mut theme = Theme::default();
        theme.colours.push(("ink".into(), 0x15171c));
        theme.colours.push(("accent".into(), 0xf2a53b));
        theme
    }

    #[test]
    fn a_menu_column_reads() {
        let s = style("absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 px-4 bg-ink/50 focus:bg-accent hover:bg-accent", 0, &theme()).unwrap();
        assert_eq!(s.flow, Some("down"));
        assert_eq!(s.pad, [Some(4.0), Some(4.0), Some(3.0), Some(3.0)]);
        assert_eq!(s.bg_alpha, Some(0.5));
        assert_eq!(s.bg_states.focus, Some(0xf2a53b));
    }

    #[test]
    fn refusals_name_the_way_that_works() {
        let said = |list| style(list, 0, &theme()).unwrap_err().said;
        assert!(said("mt-2").contains("gap-N"), "{}", said("mt-2"));
        assert!(said("w-[110px]").contains("`[110]`"));
        assert!(said("bg-slate-800").contains("--color-slate-800"));
        assert!(said("bg-ink-2").contains("Did you mean `ink`"), "{}", said("bg-ink-2"));
        assert!(said("left-1/2").contains("-translate-x-1/2"));
        assert!(said("roundd").contains("not taken"));
        assert!(said("gpa-2").contains("Did you mean `gap-2`"), "{}", said("gpa-2"));
        assert!(said("md:flex").contains("breakpoints"));
    }
}
