//! `frost cook`: a game's assets made into what a player loads, kept in the cache.
//!
//! ```text
//! $ frost cook fixtures/ballast/game.toml
//! cooked fixtures/ballast/game.toml for desktop in 4 ms: 7 cooked, 0 already in the cache
//!   art/glow.png                 1,370 ->     16,408  image  3f2a9c1e04d5  cooked
//!   ...
//! read as written: 12 sounds, 7 scripts and scenes
//! the cache: /Users/ada/Library/Caches/coldwave/cooked
//! ```
//!
//! Every file the game loads is given to its importer (`frost_assets`), which the cache
//! answers when it has the file's key: the SHA-256 of the file, the importer and its
//! version, its settings and the profile. A file no importer takes is read as written.
//! `--check` cooks every file again in an empty cache of its own and requires the same
//! bytes: what the gate's reproducibility test (G6) asks of every fixture, on this
//! machine. Nothing in the game's folder is written.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use frost_assets::Cache;
use frost_platform::slashed;
use frost_remote::Session;

use crate::export::grouped;
use crate::run::RunError;

const USAGE: &str = "Usage: frost cook (GAME.toml | FILE.png | FILE.jpg | FILE.glb | FILE.gltf | FILE.shape.toml | FILE.atlas.toml | FILE.aseprite) [--profile desktop|web] [--cache DIR] [--check] [--stills OUT.png]";

/// From now on every picture a game loads in this program is read through the cache
/// (`frost_remote::cook_pictures`): `FROST_CACHE`, or the system's folder for caches. With
/// `FROST_CACHE=off`, or no folder for it, pictures are decoded at every load as before.
/// A load that cooked anything now and took over half a second says so on stderr, and why.
pub(crate) fn read_pictures_through_the_cache() {
    // A load that cooked for over half a second says what and why on stderr.
    frost_remote::tell_when_cooking_is_slow();
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if env("FROST_CACHE").is_some_and(|chosen| chosen.as_os_str() == "off") {
        return;
    }
    if let Some(folder) = Cache::folder_for(std::env::consts::OS, env) {
        frost_remote::cook_pictures(Cache::at(folder), "desktop");
    }
}

/// One file of the game, cooked or not.
struct Done {
    path: String,
    source: usize,
    omissions: Vec<String>,
    cooked: Option<frost_assets::Cooked>,
}

/// `frost cook`. `Ok(false)` when `--check` found a file that cooked to other bytes.
pub(crate) fn cook(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut game, mut profile, mut folder, mut check) = (None, "desktop".to_owned(), None, false);
    let mut stills = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--profile" => match rest.next().map(String::as_str) {
                Some(chosen @ ("desktop" | "web")) => profile = chosen.to_owned(),
                _ => return Err(wrong("`--profile` is `desktop` or `web`.".into())),
            },
            "--cache" => {
                let named = rest.next().ok_or_else(|| wrong("`--cache` needs a folder after it.".into()))?;
                folder = Some(PathBuf::from(named));
            }
            "--check" => check = true,
            "--stills" => {
                let named = rest
                    .next()
                    .ok_or_else(|| wrong("`--stills` needs a PNG file to write after it.".into()))?;
                stills = Some(PathBuf::from(named));
            }
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost cook`.")))
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. `frost cook` takes one."))),
        }
    }
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file or a scene.".into()))?;
    let folder = match folder {
        Some(folder) => folder,
        None => Cache::folder_for(std::env::consts::OS, |name| std::env::var_os(name).map(PathBuf::from))
            .ok_or(RunError::NoCache)?,
    };
    // One asset alone: what its importer makes of it, in full.
    let name = slashed(&game);
    if frost_assets::Importer::of(&name).is_some() {
        if stills.is_some() && !frost_assets::is_model(&name) {
            return Err(wrong("`--stills` draws a model: a .glb, .gltf or .shape.toml file.".into()));
        }
        let cooked = one(&game, &Cache::at(&folder), &profile)?;
        return match stills {
            Some(to) => crate::cook_stills::write(&game, &to).map(|()| cooked),
            None => Ok(cooked),
        };
    }
    if stills.is_some() {
        return Err(wrong("`--stills` goes with one model file, not a game.".into()));
    }
    let session = Session::load(&game)?;
    let cache = Cache::at(&folder);
    let started = Instant::now();
    let done = cook_all(&session, &cache, &profile)?;
    let took = started.elapsed();

    let cooked: Vec<&Done> = done.iter().filter(|done| done.cooked.is_some()).collect();
    let fresh = cooked.iter().filter(|done| done.cooked.as_ref().is_some_and(|cooked| cooked.fresh)).count();
    println!(
        "cooked {} for {profile} in {} ms: {fresh} cooked, {} already in the cache",
        slashed(&game),
        took.as_millis(),
        cooked.len() - fresh
    );
    for done in &cooked {
        for loss in &done.omissions {
            println!("  W0460 {}: {loss}", done.path);
        }
        let cooked = done.cooked.as_ref().expect("filtered on it");
        println!(
            "  {:<26} {:>9} -> {:>11}  {:<6} {}  {}",
            done.path,
            grouped(done.source as u64),
            grouped(cooked.blob.len() as u64),
            cooked.importer,
            &cooked.key.as_str()[..12],
            if cooked.fresh { "cooked" } else { "cached" }
        );
        if let Some(left) = left_out(&cooked.blob).filter(|left| *left > 0) {
            println!("  {:<26} {} triangles with no area left out", "", grouped(u64::from(left)));
        }
    }
    let read: Vec<&Done> = done.iter().filter(|done| done.cooked.is_none()).collect();
    if !read.is_empty() {
        println!("read as written: {}", kinds(&read));
    }
    // Each scene's baked light (`[render.baked]`), baked now or found in the program's cache,
    // so no game load bakes it later.
    let started = Instant::now();
    for (scene, bytes) in Session::load(&game)?.baked_scenes()? {
        println!(
            "  {:<26} baked light, {} bytes, {} ms",
            slashed(&scene),
            grouped(bytes.len() as u64),
            started.elapsed().as_millis()
        );
    }
    println!("the cache: {}", slashed(cache.folder()));
    if !check {
        return Ok(true);
    }

    // The same files, cooked again where nothing is kept yet.
    let again = std::env::temp_dir().join(format!("frost-cook-check-{}", std::process::id()));
    let _ = fs::remove_dir_all(&again);
    let second = cook_all(&session, &Cache::at(&again), &profile);
    let _ = fs::remove_dir_all(&again);
    let mut same = 0;
    for (file, again) in done.iter().zip(second?) {
        let (Some(first), Some(second)) = (&file.cooked, &again.cooked) else { continue };
        if first.blob == second.blob && first.key == second.key {
            same += 1;
        } else {
            println!("  {}: cooked again in an empty cache, the bytes differ", file.path);
        }
    }
    println!("cooked again in an empty cache: the same bytes for {same} of {}", cooked.len());
    Ok(same == cooked.len())
}

/// Cooks one asset file and says what it became: for a picture its size, for a model each
/// primitive's levels, their triangles and how far each strays from the whole.
fn one(file: &std::path::Path, cache: &Cache, profile: &str) -> Result<bool, RunError> {
    let unread =
        |reason: String| RunError::Game(frost_remote::RemoteError::Read { path: file.to_owned(), reason });
    let source = fs::read(file).map_err(|error| unread(error.to_string()))?;
    let started = Instant::now();
    let name = slashed(file);
    let beside = beside(file);
    let listed = frost_remote::listed(file.parent().unwrap_or(std::path::Path::new("")));
    let cooked = match frost_assets::cook_listed(cache, &name, &source, profile, &beside, &listed)
        .expect("an importer takes it")
    {
        Ok(cooked) => cooked,
        Err(reason) if reason.starts_with("the cache") => {
            return Err(RunError::Write { path: cache.folder().to_owned(), reason })
        }
        Err(reason) => return Err(RunError::Cook { path: file.to_owned(), reason }),
    };
    for loss in frost_assets::model_omissions(&source, &beside) {
        println!("  W0460 {name}: {loss}");
    }
    // Its rig file: whose clips it took, and which of its joints is what.
    if let Ok(Some(fitted)) = frost_assets::rig::fitted(&name, &source, &beside) {
        println!(
            "  {}: {} clips from {}, fitted by these roles:",
            fitted.file,
            fitted.clips.len(),
            fitted.library
        );
        fitted.roles.lines().for_each(|line| println!("    {line}"));
        println!("  and these of {}:", fitted.library);
        fitted.library_roles.lines().for_each(|line| println!("    {line}"));
        if !fitted.lacks.is_empty() {
            println!("  W0464 {name}: {}", frost_remote::roles_lacked(&fitted));
        }
    }
    let how = if cooked.fresh { "cooked" } else { "from the cache" };
    println!(
        "{name} for {profile}: {} -> {} bytes, {how} in {} ms, key {}",
        grouped(source.len() as u64),
        grouped(cooked.blob.len() as u64),
        started.elapsed().as_millis(),
        &cooked.key.as_str()[..12]
    );
    if let Ok(texture) = frost_assets::Texture::from_bytes(&cooked.blob) {
        println!("  {}", described(&texture));
    }
    if let Ok(atlas) = frost_assets::Atlas::from_bytes(&cooked.blob) {
        print_atlas(&atlas, &[]);
    }
    // A scatter: each kind's places kept, and those dropped by each reason.
    if let Ok(scatter) = frost_assets::Scatter::from_bytes(&cooked.blob) {
        println!("  {} places", grouped(scatter.count() as u64));
        for kind in &scatter.kinds {
            let [off, steep, height, layers] = kind.dropped.map(u64::from).map(grouped);
            let kept = grouped(kind.placed.len() as u64);
            println!(
                "  {}: {kept} kept; dropped {off} off the ground, {steep} off its slope, {height} off its heights, {layers} off its layers",
                kind.model
            );
        }
    }
    // An Aseprite file: its atlas, its slices' borders, its tags as clips, what the cook said.
    if let Ok(made) = frost_assets::aseprite::Cooked::from_bytes(&cooked.blob) {
        print_atlas(&made.atlas, &made.borders);
        for clip in &made.clips {
            let once = if clip.looped { "" } else { ", once" };
            let frames: Vec<String> = clip.frames.iter().map(u32::to_string).collect();
            println!("  clip {}: {} frames a second{once}: {}", clip.name, clip.fps(), frames.join(" "));
        }
        for note in &made.notes {
            println!("  note: {note}");
        }
    }
    if let Ok(model) = frost_assets::Model::from_bytes(&cooked.blob) {
        if frost_assets::is_shape(&name) {
            crate::cook_stills::said(&source, &model);
        }
        for mesh in &model.meshes {
            for (at, primitive) in mesh.primitives.iter().enumerate() {
                let triangles: Vec<String> =
                    primitive.levels.iter().map(|level| grouped(u64::from(level.count / 3))).collect();
                let errors: Vec<String> =
                    primitive.levels.iter().map(|level| format!("{:.4}", level.error)).collect();
                let mut has: Vec<&str> = [(1, "normals"), (2, "tangents"), (4, "uvs")]
                    .iter()
                    .filter(|(flag, _)| primitive.flags & flag != 0)
                    .map(|(_, name)| *name)
                    .collect();
                has.extend(primitive.extras.iter().map(|extra| extra.name.as_str()));
                println!(
                    "  {} {at}: {} vertices with {}; triangles by level {}; error {}; {} with no area left out",
                    mesh.name,
                    grouped(primitive.vertex_count() as u64),
                    has.join(", "),
                    triangles.join(" / "),
                    errors.join(" / "),
                    grouped(u64::from(primitive.left_out))
                );
            }
        }
        for material in &model.materials {
            let mode = format!("{:?}", material.alpha_mode).to_lowercase();
            let sides = if material.double_sided { ", both sides" } else { "" };
            println!("  material {}: {mode}{sides}", material.name);
        }
        for (at, image) in model.images.iter().enumerate() {
            let kind = if image.colour { "colour" } else { "data" };
            let said = match (image.file.is_empty(), frost_assets::Texture::from_bytes(&image.cooked)) {
                (false, _) => format!("{} beside it, cooked on its own", image.file),
                (true, Ok(texture)) => format!("inside, cooked as {}", described(&texture)),
                (true, Err(_)) => "inside, not cooked: only PNG and JPEG pictures are read".to_owned(),
            };
            println!("  picture {at} ({kind}): {said}");
        }
    }
    println!("the cache: {}", slashed(cache.folder()));
    Ok(true)
}

/// How many triangles with no area the cook left out of a cooked model, all its parts
/// together; `None` when the blob is not a model.
fn left_out(blob: &[u8]) -> Option<u32> {
    let model = frost_assets::Model::from_bytes(blob).ok()?;
    Some(model.meshes.iter().flat_map(|mesh| &mesh.primitives).map(|primitive| primitive.left_out).sum())
}

/// A cooked texture, as `frost cook FILE` says it: its size and its levels.
fn described(texture: &frost_assets::Texture) -> String {
    let levels = match texture.mips.len() {
        0 => "one level".to_owned(),
        more => format!("{} levels", more + 1),
    };
    format!("a texture of {} by {} pixels, {levels}", texture.width, texture.height)
}

/// Reads a file another names beside it (a `.gltf`'s buffer), from that file's folder.
fn beside(file: &std::path::Path) -> impl Fn(&str) -> Result<Vec<u8>, String> + '_ {
    move |name: &str| {
        let path = file.parent().unwrap_or(std::path::Path::new("")).join(name);
        fs::read(&path).map_err(|error| {
            format!("it names the file {} beside it, which cannot be read ({error})", slashed(&path))
        })
    }
}

/// Every file the game loads, given to its importer through `cache`.
fn cook_all(session: &Session, cache: &Cache, profile: &str) -> Result<Vec<Done>, RunError> {
    let folder = session.folder();
    let mut done = Vec::new();
    // As the game loads it: a model the project shows with plain pictures, with those.
    let chosen = frost_remote::pictures_in(session.files(), |file| fs::read_to_string(file).ok());
    for file in session.files() {
        let path = slashed(file.strip_prefix(folder).unwrap_or(file));
        let profile = &frost_assets::profile_with(profile, chosen.plain_for(&path));
        let source = fs::read(file).map_err(|error| {
            RunError::Game(frost_remote::RemoteError::Read { path: file.clone(), reason: error.to_string() })
        })?;
        let beside = beside(file);
        let listed = frost_remote::listed(file.parent().unwrap_or(std::path::Path::new("")));
        let cooked = match frost_assets::cook_listed(cache, &path, &source, profile, &beside, &listed) {
            None => None,
            Some(Ok(cooked)) => Some(cooked),
            Some(Err(reason)) if reason.starts_with("the cache") => {
                return Err(RunError::Write { path: cache.folder().to_owned(), reason })
            }
            Some(Err(reason)) if reason.starts_with(frost_assets::ALL_LEFT_OUT) => {
                return Err(RunError::Cook { path: file.clone(), reason })
            }
            Some(Err(reason)) => {
                return Err(RunError::Game(frost_remote::RemoteError::Read { path: file.clone(), reason }))
            }
        };
        let omissions = if cooked.as_ref().is_some_and(|c| c.importer == "model") {
            frost_assets::model_omissions(&source, &beside)
        } else {
            Vec::new()
        };
        done.push(Done { path, source: source.len(), cooked, omissions });
    }
    Ok(done)
}

/// The files read as written, counted by kind: "12 sounds, 7 scripts and scenes".
fn kinds(read: &[&Done]) -> String {
    let count = |ends: &[&str]| {
        read.iter()
            .filter(|done| ends.iter().any(|end| done.path.to_ascii_lowercase().ends_with(end)))
            .count()
    };
    let named = [
        (count(&[".wav", ".ogg"]), "sound", "sounds"),
        (count(&[".luau", ".toml"]), "script or scene", "scripts and scenes"),
        (count(&[".ttf", ".otf"]), "font", "fonts"),
    ];
    let known: usize = named.iter().map(|(count, ..)| count).sum();
    let mut parts: Vec<String> = named
        .iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| format!("{count} {}", if *count == 1 { one } else { many }))
        .collect();
    if read.len() > known {
        parts.push(format!("{} other", read.len() - known));
    }
    parts.join(", ")
}

/// What `frost cook` prints of an atlas: its pages, and each frame's size, place, page,
/// turn, trim, pivot and nine-slice `borders` where it has them.
fn print_atlas(atlas: &frost_assets::Atlas, borders: &[(String, [u32; 4])]) {
    let sizes: Vec<String> =
        atlas.pages.iter().map(|page| format!("{} by {}", page.texture.width, page.texture.height)).collect();
    match sizes.len() {
        1 => println!("  an atlas of {} frames on a page of {} pixels", atlas.frames.len(), sizes[0]),
        pages => {
            println!(
                "  an atlas of {} frames on {pages} pages of {} pixels",
                atlas.frames.len(),
                sizes.join(", ")
            )
        }
    }
    for frame in &atlas.frames {
        let mut more = String::new();
        if atlas.pages.len() > 1 {
            more += &format!(" on page {}", frame.page);
        }
        if frame.turned {
            more += ", turned";
        }
        let [left, top, wide, high] = frame.source;
        if frame.kept() != (wide, high) {
            more += &format!(", trimmed from {wide} by {high} at {left}, {top}");
        }
        if let Some([x, y]) = frame.pivot {
            more += &format!(", pivot {x}, {y}");
        }
        if let Some((_, [l, r, t, b])) = borders.iter().find(|(name, _)| *name == frame.name) {
            more += &format!(", borders {l} {r} {t} {b} (left, right, top, bottom)");
        }
        println!("  frame {}: {} by {} at {}, {}{more}", frame.name, frame.w, frame.h, frame.x, frame.y);
    }
}
