//! UI 2: a game's screens written as Preact components in TSX with Tailwind classes
//! (docs/guide/guides/ui2.md), compiled when a game loads into the engine's interface
//! nodes, one scene part a screen, and their logic in the engine's form, which the engine
//! runs (`frost_ui::screens`). The compiler is the tools' (`tsx` feature); a player reads
//! only what it made (`screens.rs`).
//!
//! `read.rs` reads the TSX, `theme.rs` a theme's `@theme` block, `classes.rs` a class
//! list, `shape.rs` lays elements out as nodes, `elements.rs`, `hooks.rs`, `exprs.rs` and
//! `methods.rs` lower the logic with its names (`lowered.rs`), which `lowered::program`
//! makes the engine's form, and `form.rs` makes constants of the tables only the engine
//! reads.

mod classes;
mod elements;
mod expansion;
mod exprs;
mod form;
mod hooks;
mod lowered;
mod methods;
mod nodes;
mod parts;
mod read;
mod shape;
pub(crate) mod speed;
mod theme;
mod tree;

#[cfg(test)]
mod speed_tests;
#[cfg(test)]
mod tests;

use std::rc::Rc;

pub(crate) use tree::Ty;

/// What is wrong with a screen, at a byte of its file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fault {
    pub(crate) at: usize,
    pub(crate) code: &'static str,
    pub(crate) said: String,
}

impl Fault {
    pub(crate) fn new(at: usize, code: &'static str, said: impl Into<String>) -> Self {
        Self { at, code, said: said.into() }
    }
}

/// The line and column (each from 1, the column in characters) of a byte of `text`.
pub(crate) fn place(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, column)
}

/// What the game has that a screen may name: its components with their fields' types,
/// its input actions, its tuning values and its text styles.
#[derive(Clone, Debug, Default)]
pub(crate) struct Game {
    pub(crate) components: Vec<(String, Vec<(String, Ty)>)>,
    pub(crate) actions: Vec<String>,
    pub(crate) tuning: Vec<String>,
    pub(crate) fonts: Vec<String>,
    /// The design height (`[ui] fit`), 0 for pixels.
    pub(crate) fit: u32,
}

/// A screen: its file as scenes include it (`ui/menu.tsx`) and its text.
pub(crate) struct Screen {
    pub(crate) file: String,
    pub(crate) text: String,
}

/// What the screens compile to.
#[derive(Debug)]
pub(crate) struct Compiled {
    /// Each screen's nodes, in the scene form: the screen's file and the text.
    pub(crate) parts: Vec<(String, Rc<str>)>,
    /// Every screen's logic in the engine's own form (`frost_ui::screens::form`).
    pub(crate) form: Rc<str>,
}

/// An error in a file: the file, then what is wrong at which byte of it.
pub(crate) type Faults = Vec<(String, Fault)>;

/// Compiles every screen of a game. `read` reads another file of the game by its path
/// from the project file's folder (a theme). Every error of every screen is returned,
/// each with its file.
pub(crate) fn compile(
    screens: &[Screen],
    read: &dyn Fn(&str) -> Result<String, String>,
    game: &Game,
) -> Result<Compiled, Faults> {
    let _span = frost_profile::span("tsx.compile");
    let mut faults = Vec::new();
    let mut parts = Vec::new();
    let mut pieces: Vec<Rc<Made>> = Vec::new();
    let mut made_from = Vec::new();
    let fingerprint = format!("{game:?}");
    for screen in screens {
        match kept(screen, read, game, &fingerprint) {
            Ok((part, made, number)) => {
                parts.push((screen.file.clone(), part));
                pieces.push(made);
                made_from.push(number);
            }
            Err(found) => faults.extend(found),
        }
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    // Every screen as it was made for the last form: that form again, read and written once.
    let last = FORM.with(|last| {
        let last = last.borrow();
        last.as_ref().filter(|(from, _)| *from == made_from).map(|(_, form)| Rc::clone(form))
    });
    if let Some(form) = last {
        ASSEMBLED.with_borrow_mut(|kept| kept.taken_whole());
        return Ok(Compiled { parts, form });
    }
    // The screens' logic in the engine's form. A screen the engine cannot run is said,
    // never left to fail as the game loads: the first whose block does not resolve, with
    // why the first does (a component never made only when no name is unknown).
    let failed = pieces.iter().position(|made| made.piece.is_err());
    if let Some(at) = failed {
        let why =
            |late: bool| pieces.iter().find_map(|made| made.piece.as_ref().err().filter(|(l, _)| *l == late));
        let (_, why) = why(false).or_else(|| why(true)).expect("a block that does not resolve");
        let said = format!("the engine cannot run this screen yet ({why}): write the part another way, and tell the maintainers what it was");
        return Err(vec![(screens[at].file.clone(), Fault::new(0, "E0493", said))]);
    }
    let written: Rc<str> = {
        let _span = frost_profile::span("tsx.assemble");
        let all: Vec<&lowered::Piece> = pieces.iter().filter_map(|made| made.piece.as_ref().ok()).collect();
        // A component's name an earlier screen's file already has is `SCREEN/NAME`.
        let mut taken: std::collections::HashMap<&str, usize> = Default::default();
        let names: Vec<Vec<Rc<str>>> = all
            .iter()
            .zip(&pieces)
            .enumerate()
            .map(|(at, (piece, made))| {
                let screen = &made.block.entry.name;
                let mut names = Vec::with_capacity(piece.names.len());
                for name in &piece.names {
                    let own = *taken.entry(&**name).or_insert(at) == at;
                    names.push(if own { Rc::clone(name) } else { format!("{screen}/{name}").into() });
                }
                names
            })
            .collect();
        let with: Vec<(&frost_ui::screens::form::Piece, &[Rc<str>], u64)> = all
            .iter()
            .zip(&names)
            .zip(&made_from)
            .map(|((piece, names), making)| (&piece.piece, &names[..], *making))
            .collect();
        ASSEMBLED.with_borrow_mut(|kept| frost_ui::screens::form::assemble(kept, &with))
    };
    FORM.with(|last| *last.borrow_mut() = Some((made_from, Rc::clone(&written))));
    Ok(Compiled { parts, form: written })
}

/// What a screen's logic is made: its block, and the block resolved and written as its
/// piece of the form.
pub(crate) struct Made {
    pub(crate) block: lowered::Block,
    piece: Result<lowered::Piece, lowered::Unresolved>,
}

/// What a screen compiled to, with everything it was compiled from: its text, the game
/// it names, and each file it read (its theme) with that file's text.
struct Kept {
    text: String,
    game: String,
    read: Vec<(String, String)>,
    made: (Rc<str>, Rc<Made>),
    /// Which making of this screen it is, among every screen made in this program.
    number: u64,
}

thread_local! {
    /// The screens compiled in this program, by file: a load or a save compiles again only
    /// a screen whose text, theme or game changed (a one-file change compiles one file).
    static KEPT: std::cell::RefCell<std::collections::HashMap<String, Kept>> = Default::default();
    /// The last form written, with the making of each screen it was written from: a load
    /// or a save that compiles no screen again writes it again as it was.
    static FORM: std::cell::RefCell<Option<(Vec<u64>, Rc<str>)>> = const { std::cell::RefCell::new(None) };
    /// What the last form's assembly placed, for the next (a save places again only what
    /// moved).
    static ASSEMBLED: std::cell::RefCell<frost_ui::screens::form::Assembled> = Default::default();
    /// The number of the next screen made.
    static MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Each screen's components as its last compile made them, by file (`shape::Keeping`).
    static COMPONENTS: std::cell::RefCell<std::collections::HashMap<String, shape::Keeping>> = Default::default();
}

/// Forgets every screen compiled before (for a measure of a cold compile).
pub(crate) fn forget() {
    KEPT.with(|kept| kept.borrow_mut().clear());
    FORM.with(|last| *last.borrow_mut() = None);
    ASSEMBLED.with_borrow_mut(|kept| *kept = Default::default());
    COMPONENTS.with_borrow_mut(|kept| kept.clear());
}

/// A screen compiled, or as it was compiled before when nothing it was made from changed.
fn kept(
    screen: &Screen,
    read: &dyn Fn(&str) -> Result<String, String>,
    game: &Game,
    fingerprint: &str,
) -> Result<(Rc<str>, Rc<Made>, u64), Faults> {
    let found = KEPT.with(|kept| {
        let kept = kept.borrow();
        let kept = kept.get(&screen.file)?;
        let same = kept.text == screen.text
            && kept.game == fingerprint
            && kept.read.iter().all(|(path, text)| read(path).is_ok_and(|now| now == *text));
        same.then(|| (Rc::clone(&kept.made.0), Rc::clone(&kept.made.1), kept.number))
    });
    if let Some(made) = found {
        return Ok(made);
    }
    let reads = std::cell::RefCell::new(Vec::new());
    let reading = |path: &str| {
        let text = read(path)?;
        reads.borrow_mut().push((path.to_owned(), text.clone()));
        Ok(text)
    };
    let as_before = || {
        KEPT.with_borrow(|kept| {
            let kept = kept.get(&screen.file)?;
            Some((Rc::clone(&kept.made.0), Rc::clone(&kept.made.1), kept.number))
        })
    };
    let (made, number) = match (one(screen, &reading, game, fingerprint)?, as_before()) {
        // Every component of it as its last compile made them: what that compile made.
        (None, Some((part, made, number))) => ((part, made), number),
        (shaped, _) => {
            let (part, block) = match shaped {
                Some(shaped) => shaped,
                None => {
                    COMPONENTS.with_borrow_mut(|kept| kept.remove(&screen.file));
                    one(screen, &reading, game, fingerprint)?.expect("a screen with nothing kept is made")
                }
            };
            let piece = {
                let _span = frost_profile::span("tsx.form");
                lowered::piece(&block)
            };
            let made: (Rc<str>, Rc<Made>) = (part.into(), Rc::new(Made { block, piece }));
            (made, MADE.with(|n| n.replace(n.get() + 1)))
        }
    };
    let kept = Kept {
        text: screen.text.clone(),
        game: fingerprint.to_owned(),
        read: reads.into_inner(),
        made: (Rc::clone(&made.0), Rc::clone(&made.1)),
        number,
    };
    KEPT.with(|all| all.borrow_mut().insert(screen.file.clone(), kept));
    Ok((Rc::clone(&made.0), Rc::clone(&made.1), number))
}

/// The name a screen's nodes start with: its file's name without `.tsx`.
pub(crate) fn screen_name(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.strip_suffix(".tsx").unwrap_or(name).to_owned()
}

fn one(
    screen: &Screen,
    read: &dyn Fn(&str) -> Result<String, String>,
    game: &Game,
    fingerprint: &str,
) -> Result<Option<(String, lowered::Block)>, Faults> {
    let at_file = |fault: Fault| vec![(screen.file.clone(), fault)];
    let module = {
        let _span = frost_profile::span("tsx.read");
        read::module(&screen.text).map_err(at_file)?
    };
    let folder = screen.file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut theme = theme::kept("").map_err(|fault| vec![(screen.file.clone(), fault)])?;
    let mut outside = fingerprint.to_owned();
    for import in &module.imports {
        if import.from.ends_with(".css") {
            let _span = frost_profile::span("tsx.theme");
            let path = join(folder, &import.from);
            let text = read(&path).map_err(|why| {
                at_file(Fault::new(
                    import.at,
                    "E0496",
                    format!("the theme `{}` cannot be read: {why}", import.from),
                ))
            })?;
            theme = theme::kept(&text).map_err(|fault| vec![(path.clone(), fault)])?;
            outside.push_str(&text);
            if let Some((name, style)) =
                theme.fonts.iter().find(|(_, style)| !game.fonts.iter().any(|font| **font == **style))
            {
                let said = format!("the theme's `--font-{name}` names the text style `{style}`, which `[fonts]` in game.toml has not.{}", did_you_mean(style, game.fonts.iter().map(String::as_str)));
                return Err(vec![(path, Fault::new(0, "E0496", said))]);
            }
        }
    }
    let mut keeping = COMPONENTS.with_borrow_mut(|kept| kept.remove(&screen.file)).unwrap_or_default();
    let shaped = shape::screen(
        &screen_name(&screen.file),
        &module,
        &screen.text,
        &outside,
        &mut keeping,
        &theme,
        game,
    );
    COMPONENTS.with_borrow_mut(|kept| kept.insert(screen.file.clone(), keeping));
    let shaped = shaped
        .map_err(|found| found.into_iter().map(|fault| (screen.file.clone(), fault)).collect::<Vec<_>>())?;
    Ok(shaped.map(|shaped| (shaped.toml, shaped.block)))
}

/// A path written in a file of `folder`, from the project file's folder.
fn join(folder: &str, written: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in written.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The word of `known` nearest `asked`, when one is near enough to be what was meant.
pub(crate) fn nearest<'a>(asked: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let limit = (asked.chars().count() / 3).max(2);
    known
        .into_iter()
        .map(|word| (distance(asked, word), word))
        .filter(|(far, _)| *far <= limit)
        .min_by_key(|(far, word)| (*far, word.len()))
        .map(|(_, word)| word)
}

/// Edits from one word to another, a swap of two letters side by side counting one.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// " Did you mean `X`?" for the nearest of `known`, or nothing.
pub(crate) fn did_you_mean<'a>(asked: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    nearest(asked, known).map(|word| format!(" Did you mean `{word}`?")).unwrap_or_default()
}
