//! What an atlas file says, and the atlas cooked from it.

use toml::de::{DeTable, DeValue};

use super::pack::{self, Options, Picture};
use super::{Atlas, Frame, Page, PAGE_MOST, PATTERN};
use crate::texture::Texture;

/// What an atlas file says.
enum Form {
    Pictures { patterns: Vec<String>, options: Options },
    Sheet { file: String, cell: (u32, u32), names: Vec<String> },
}

/// The keys an atlas file may have.
const KEYS: [&str; 8] = ["pictures", "sheet", "grid", "names", "trim", "rotate", "page", "pivots"];

/// The pivots an atlas file gives, by frame name or pattern of names, in its order.
type Pivots = Vec<(String, [f32; 2])>;

fn number(value: &DeValue) -> Option<f64> {
    match value {
        DeValue::Integer(number) => number.as_str().parse::<i64>().ok().map(|number| number as f64),
        DeValue::Float(number) => number.as_str().parse::<f64>().ok(),
        _ => None,
    }
}

fn form(source: &[u8]) -> Result<(Form, Pivots), String> {
    let text = std::str::from_utf8(source).map_err(|_| "it is not UTF-8 text".to_owned())?;
    let table =
        DeTable::parse(text).map_err(|error| format!("it does not read as TOML: {}", error.message()))?;
    let table = table.get_ref();
    let get = |key: &str| {
        table.iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value.get_ref().clone())
    };
    let texts = |value: Option<DeValue>, key: &str| -> Result<Vec<String>, String> {
        match value {
            Some(DeValue::Array(list)) => list
                .iter()
                .map(|item| match item.get_ref() {
                    DeValue::String(text) => Ok(text.to_string()),
                    _ => Err(format!("`{key}` must be a list of strings")),
                })
                .collect(),
            None => Ok(Vec::new()),
            _ => Err(format!("`{key}` must be a list of strings")),
        }
    };
    let flag = |key: &str| match get(key) {
        None => Ok(None),
        Some(DeValue::Boolean(on)) => Ok(Some(on)),
        Some(_) => Err(format!("`{key}` must be true or false")),
    };
    if let Some(other) =
        table.iter().map(|(name, _)| name.get_ref().to_string()).find(|name| !KEYS.contains(&name.as_str()))
    {
        return Err(format!(
            "it has `{other}`, which an atlas does not: `pictures` (with `trim`, `rotate` and `page`), or `sheet`, `grid` and `names`; and `pivots`"
        ));
    }
    let pivots = match get("pivots") {
        None => Vec::new(),
        Some(DeValue::Table(pivots)) => pivots
            .iter()
            .map(|(name, value)| {
                let name = name.get_ref().to_string();
                let point = match value.get_ref() {
                    DeValue::Array(list) if list.len() == 2 => {
                        number(list[0].get_ref()).zip(number(list[1].get_ref()))
                    }
                    _ => None,
                };
                let point = point.filter(|(x, y)| x.abs() <= 16384.0 && y.abs() <= 16384.0).ok_or_else(|| {
                    format!("its pivot for \"{name}\" must be two numbers, `[x, y]` in pixels from the frame's top left")
                })?;
                Ok((name, [point.0 as f32, point.1 as f32]))
            })
            .collect::<Result<_, String>>()?,
        Some(_) => {
            return Err("`pivots` must be a table of frame names (or patterns) and points, as `[pivots]` with `run_0 = [6, 17]`".to_owned())
        }
    };
    let (trim, rotate) = (flag("trim")?, flag("rotate")?);
    let page = match get("page") {
        None => None,
        Some(DeValue::Integer(number)) => {
            let side = number.as_str().parse::<u32>().ok().filter(|side| (16..=PAGE_MOST).contains(side));
            Some(side.ok_or(format!("`page` must be a whole number of pixels from 16 to {PAGE_MOST}"))?)
        }
        Some(_) => return Err(format!("`page` must be a whole number of pixels from 16 to {PAGE_MOST}")),
    };
    let (pictures, sheet) = (get("pictures"), get("sheet"));
    let form = match (pictures, sheet) {
        (Some(pictures), None) => {
            let patterns = texts(Some(pictures), "pictures")?;
            if patterns.is_empty() {
                return Err("its `pictures` is empty".to_owned());
            }
            if get("grid").is_some() || get("names").is_some() {
                return Err("`grid` and `names` go with `sheet`, not `pictures`".to_owned());
            }
            let tight = trim.is_some() || rotate.is_some() || page.is_some();
            let options = Options {
                trim: trim.unwrap_or(false),
                rotate: rotate.unwrap_or(false),
                most: page.unwrap_or(PAGE_MOST),
                tight,
            };
            Form::Pictures { patterns, options }
        }
        (None, Some(DeValue::String(file))) => {
            if let Some(key) = ["trim", "rotate", "page"].into_iter().find(|key| get(key).is_some()) {
                return Err(format!("`{key}` goes with `pictures`: a sheet is kept as it is"));
            }
            let cell = match get("grid") {
                Some(DeValue::Array(list)) if list.len() == 2 => {
                    let side = |at: usize| match list[at].get_ref() {
                        DeValue::Integer(number) => {
                            number.as_str().parse::<u32>().ok().filter(|side| *side > 0)
                        }
                        _ => None,
                    };
                    side(0).zip(side(1)).ok_or("`grid` must be two whole numbers above 0")?
                }
                _ => {
                    return Err("a `sheet` needs `grid = [WIDTH, HEIGHT]`, a cell's size in pixels".to_owned())
                }
            };
            Form::Sheet { file: file.to_string(), cell, names: texts(get("names"), "names")? }
        }
        (None, Some(_)) => return Err("`sheet` must be a string".to_owned()),
        (Some(_), Some(_)) => {
            return Err("it has both `pictures` and `sheet`; an atlas is one or the other".to_owned())
        }
        (None, None) => return Err("it has neither `pictures` nor `sheet`".to_owned()),
    };
    Ok((form, pivots))
}

/// The files an atlas file names beside it, from its folder, in the order it uses
/// them: each pattern's matches among `listed` (the names of the files in the atlas
/// file's folder and below, from that folder).
pub(crate) fn files(source: &[u8], listed: &[String]) -> Result<Vec<String>, String> {
    let mut files: Vec<String> = Vec::new();
    for file in matched(source, listed)?.into_iter().flat_map(|(_, found)| found) {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    Ok(files)
}

/// Each pattern of an atlas file (or its sheet, as written) and the files it
/// matches among `listed`, as the cook reads them: what `frost check` shows.
pub fn matched(source: &[u8], listed: &[String]) -> Result<Vec<(String, Vec<String>)>, String> {
    match form(source)?.0 {
        Form::Sheet { file, .. } => Ok(vec![(file.clone(), vec![file])]),
        Form::Pictures { patterns, .. } => patterns
            .into_iter()
            .map(|pattern| {
                if !pattern.to_ascii_lowercase().ends_with(".png") {
                    return Err(format!("its pattern \"{pattern}\" does not end in .png"));
                }
                let found = crate::pattern::matching(&pattern, listed.iter().map(String::as_str))
                    .map_err(|reason| format!("its pattern \"{pattern}\": {reason}"))?;
                Ok((pattern, found))
            })
            .collect(),
    }
}

/// The frame name a picture's file gives: its name without the folder and `.png`.
fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    &name[..name.len() - 4]
}

/// Cooks an atlas file whose pictures `beside` reads, by the names [`files`] gives.
pub(crate) fn cook(
    source: &[u8],
    listed: &[String],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let picture = |file: &str| {
        let bytes = beside(file)?;
        crate::image::decode(&bytes).map_err(|reason| format!("its picture {file}: {reason}"))
    };
    let (form, pivots) = form(source)?;
    let mut atlas = match form {
        Form::Sheet { file, cell, names } => {
            let (width, height, rgba) = picture(&file)?;
            let (across, down) = (width / cell.0, height / cell.1);
            if names.len() as u64 > u64::from(across) * u64::from(down) {
                return Err(format!(
                    "it names {} cells, and {file} has {across} by {down} cells of {} by {}",
                    names.len(),
                    cell.0,
                    cell.1
                ));
            }
            let frames = names
                .iter()
                .enumerate()
                .map(|(at, name)| {
                    let (column, row) = (at as u32 % across, at as u32 / across);
                    Frame::whole(name, [column * cell.0, row * cell.1, cell.0, cell.1])
                })
                .collect::<Vec<_>>();
            unique(&frames)?;
            Atlas {
                frames,
                pages: vec![Page { texture: Texture::picture(width, height, rgba), blocks: None }],
            }
        }
        Form::Pictures { options, .. } => {
            let mut pictures = Vec::new();
            for file in files(source, listed)? {
                let (w, h, rgba) = picture(&file)?;
                pictures.push(Picture { name: stem(&file).to_owned(), w, h, rgba });
            }
            let atlas = pack::packed(pictures, options)?;
            unique(&atlas.frames)?;
            atlas
        }
    };
    pivoted(&mut atlas.frames, &pivots)?;
    Ok(atlas.to_bytes())
}

pub(crate) fn unique(frames: &[Frame]) -> Result<(), String> {
    for (at, frame) in frames.iter().enumerate() {
        if frames[..at].iter().any(|earlier| earlier.name == frame.name) {
            return Err(format!("two of its frames are called \"{}\"", frame.name));
        }
    }
    Ok(())
}

/// Gives each frame the pivot `pivots` names it by: its own name before a pattern of
/// names. A pattern (with `*`) that matches no frame, a name no frame has and a frame two
/// patterns match are refused.
fn pivoted(frames: &mut [Frame], pivots: &Pivots) -> Result<(), String> {
    for (name, _) in pivots {
        let found = frames.iter().any(|frame| crate::pattern::fits(name, &frame.name));
        if !found {
            let what = if name.contains('*') { "matches no frame" } else { "is no frame of it" };
            return Err(format!("{PATTERN}\"{name}\" in `pivots` {what}"));
        }
    }
    for frame in frames.iter_mut() {
        let own = pivots.iter().find(|(name, _)| *name == frame.name);
        let mut patterns =
            pivots.iter().filter(|(name, _)| name.contains('*') && crate::pattern::fits(name, &frame.name));
        let point = match own {
            Some((_, point)) => Some(*point),
            None => match (patterns.next(), patterns.next()) {
                (Some((first, _)), Some((second, _))) => {
                    return Err(format!(
                        "{PATTERN}\"{first}\" and the pattern \"{second}\" in `pivots` both give \"{}\" a pivot: give it its own",
                        frame.name
                    ))
                }
                (Some((_, point)), None) => Some(*point),
                _ => None,
            },
        };
        frame.pivot = point;
    }
    Ok(())
}
