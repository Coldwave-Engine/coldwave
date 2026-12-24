//! `frost export ios` and `frost export android`: a game as an app for a phone.
//!
//! ```text
//! DIR/NAME.app/             ios: the app, for the iPhone simulator (`--device`: an iPhone)
//!   NAME                    the player, named after the game (`game-player` for `game`)
//!   Info.plist              what the system reads of the app: its name, id, orientation
//!   PrivacyInfo.xcprivacy   the required reason APIs the player calls (`appstore.rs`)
//!   Assets.car              its icon and its launch screen's colour
//!   game/game.toml ...      the game's files, as a desktop export has them
//!   licences.txt            the licences of the libraries in the player
//!   Frameworks/ColdwaveScripts.framework/  a game in C#: its scripts, compiled ahead of time
//! DIR/NAME.apk              android: the app, for arm64 phones and emulators
//!   lib/arm64-v8a/libfrost_player.so  the player, which GameActivity loads (`game_activity.rs`)
//!   classes.dex                      GameActivity and the androidx it needs, shrunk by R8
//!   lib/arm64-v8a/libvenscripts.so   a game in C#: its scripts, which the player opens
//!   assets/game/game.toml ...        the game's files
//!   assets/frost-files.txt           their names, one a line (an apk lists no folders)
//!   assets/licences.txt              the licences of the libraries in the player
//! ```
//!
//! Both players are built from the engine's checkout with the `ship` profile, as every
//! player is: no player for a phone comes with a downloaded `frost`. Nothing is signed for
//! a person: the iOS app is not signed at all (the simulator runs it as the linker left
//! it) and the apk is signed with a debug key made here, kept in the build folder
//! (`players/android-debug.keystore`), which no store takes. `docs/export.md` says what a
//! real phone and a store need.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_platform::slashed;
use frost_remote::Session;
// The oldest iOS an exported app runs on, which a game's C# for a phone is compiled for too.
use frost_script::IOS_VERSION;

use super::bundle::Signer;
use super::pages::{add_compressed, add_stored, libraries_in_place, load_alignment, PAGE};
use super::{
    copy_game, file_name, first_lines, game_activity, game_name, licences, project_named, save_id, sharp,
    shippable, written, Engine, Packing, Players,
};
use crate::run::RunError;

/// The file the Android player is built as.
pub(crate) const LIBRARY: &str = "libfrost_player.so";
/// The oldest Android an exported app runs on: 8.0, the first with AAudio, which the
/// player's sound goes through.
pub(crate) const ANDROID_API: u32 = 26;
/// The Android an app says it was made for: 16, which Google Play asks of every app and
/// update from 31 August 2026 (`docs/export.md`, What Google Play asks). The platform the
/// apk is linked against is this one or a later.
pub(crate) const ANDROID_TARGET_API: u32 = 36;

/// The Vulkan an apk requires, as `android.hardware.vulkan.version` writes it: the
/// player draws with Vulkan alone, and wgpu hides a device of Vulkan 1.0 without
/// `VK_KHR_maintenance1` (wgpu-hal's `vulkan/adapter.rs`), an extension a manifest cannot
/// require. 1.1 has it in its core, so Play offers the game only to phones that draw it.
pub(crate) const ANDROID_VULKAN: (u32, &str) = (0x0040_1000, "1.1");
/// What `cargo` needs to build the player for iOS: the oldest iOS it runs on, which rustc
/// links the player for and the `cc` crate compiles its C for (Box2D, stb_vorbis, Luau).
/// Without it the C is compiled for the SDK's own iOS and the link for rustc's default,
/// and Box2D's C refers to `___chkstk_darwin`, which the older iOS has not.
pub(crate) fn ios_env() -> [(&'static str, &'static str); 1] {
    [("IPHONEOS_DEPLOYMENT_TARGET", IOS_VERSION)]
}

/// Writes the game's files into `to` as `copy_game` does, cooked for a phone (a model's
/// pictures packed, 2,048 pixels a side at most, as for the web): both phones' exports.
pub(super) fn phone_game(
    names: &[(PathBuf, String)],
    to: &Path,
    recorded: bool,
    (first, pictures): (&str, &frost_remote::Pictures),
    files: (Packing, &[(String, Vec<u8>)]),
) -> Result<Vec<String>, RunError> {
    copy_game(names, to, recorded, first, ("phone", pictures), files)
}

/// Exports the game for the iPhone simulator, or with `device` for an iPhone, and
/// returns each file written with its size, as `frost export desktop` does.
pub(crate) fn ios(
    session: &Session,
    game: &Path,
    out: &Path,
    recorded: bool,
    engine: Engine,
    device: bool,
    play: Option<&super::play::Playing>,
) -> Result<Vec<(String, u64)>, RunError> {
    shippable(session, true)?;
    let (names, packing) = (project_named(session, game, recorded)?, Packing::of(engine.files, session));
    let (sdk, triple, platform, kind) = match device {
        false => ("iphonesimulator", "aarch64-apple-ios-sim", "iPhoneSimulator", "ios-sim"),
        true => ("iphoneos", "aarch64-apple-ios", "iPhoneOS", "ios"),
    };
    let found = Command::new("xcrun").args(["--sdk", sdk, "--show-sdk-version"]).output();
    let linked = match found {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        Ok(output) => {
            return Err(RunError::NoXcode { sdk, said: String::from_utf8_lossy(&output.stderr).into() })
        }
        Err(error) => return Err(RunError::NoXcode { sdk, said: error.to_string() }),
    };
    let fused = super::csharp::fuse(session, super::csharp::For::Ios(!device));
    let players = Players::phone(engine, "ios", kind)?;
    let built = players.player(session, kind, "wgpu", Some(triple))?;

    let name = file_name(&game_name(session, game));
    let app = out.join(format!("{name}.app"));
    // An app left by an earlier export would keep files this game no longer has.
    if app.exists() {
        fs::remove_dir_all(&app).map_err(written(&app))?;
    }
    fs::create_dir_all(&app).map_err(written(&app))?;
    let program = super::program_name(&name);
    fs::copy(built.join("frost_player"), app.join(&program)).map_err(written(&app.join(&program)))?;
    let (dsym, uuid) = super::symbols::ios(&app.join(&program), out, &format!("{name}.app"))?;
    // A game in C#: its scripts as a framework of the app's, which the player opens.
    // Fusion's, when it has the whole of the game's C#: a framework of the same kind.
    let scripts = match &fused {
        Some(fused) => fused.place(session, &app)?,
        None => super::csharp::ship_phone(session, triple, None, &app, engine.fetch)?,
    };
    let app_named = app_id(session, &name, false);
    println!("the app's id is {app_named}");
    let shown = match session.ios_icon() {
        Some(named) => super::appstore::layered_icon(game, named)?,
        None => icon(session, game)?,
    };
    let more = super::appstore::ios_catalog(&shown, session.background(), &app, sdk)?;
    let why = local_network(session, game);
    if let Some(why) = &why {
        println!("local network: \"{why}\", which iOS shows before the game first reaches another device");
    }
    let plist = info_plist(&InfoPlist {
        name: &game_name(session, game),
        executable: &program,
        id: &app_named,
        platform,
        wide: session.orientation(),
        encrypts: session.netted().then_some(()),
        local_network: why.as_deref(),
        release: Release::of(session),
        fast: session.fps().is_some_and(|fps| fps > 60),
        more: &more,
    });
    fs::write(app.join("Info.plist"), plist).map_err(written(&app.join("Info.plist")))?;
    let (manifests, reasons) = super::appstore::write_all(&app, &program)?;
    let id = save_id(session, game);
    let described = fused.as_ref().map(super::csharp::Fused::described).unwrap_or_default();
    let over = super::files::over_whole(session, game, &names, described)?;
    let named = (&*first_lines(session, &id), session.pictures_chosen());
    let shipped = phone_game(&names, &app.join("game"), recorded, named, (packing, &over))?;
    let credited = crate::credits::write(session, &game_name(session, game), out)?;
    // Inside the app: what is handed on is the app, not the folder it was exported to.
    let mut libraries = players.libraries(session, kind, "wgpu", Some(triple))?;
    if let (Some(libraries), Some(fused)) = (&mut libraries, &fused) {
        libraries.extend(fused.libraries());
    }
    let licensed = licences::write(&app, &[("", libraries)], sharp(session) && fused.is_none())?;
    let inside =
        [program.clone(), "Info.plist".to_owned(), "Assets.car".to_owned()].into_iter().chain(manifests);
    let inside = inside.chain(scripts.into_iter().map(|(path, _)| path));
    let inside = inside.chain(licensed.map(|(file, _)| file));
    let inside = inside.chain(shipped.iter().map(|file| format!("game/{file}")));
    let paths = inside.map(|path| format!("{name}.app/{path}")).chain(credited);
    let files = sized(out, paths.chain(std::iter::once(dsym.clone())))?;
    println!("symbols: {name}.app.dSYM (UUID {uuid})");
    let release = Release::of(session);
    println!("{}", super::appstore::store_line(reasons, &linked, session.netted(), &release));
    match play {
        Some(playing) if device => {
            let wanted = (playing.sign.as_deref(), playing.profile.as_deref());
            super::iphone::play(
                &super::iphone::Tools::real(),
                &app,
                &app_named,
                None,
                wanted,
                &playing.args,
            )?;
        }
        Some(_) => super::play::ios(&app, &app_named)?,
        None => {}
    }
    Ok(files)
}

/// Each file written with its size.
type Files = Vec<(String, u64)>;

/// Exports the game as an apk for arm64 Android, signed with a debug key, and returns
/// each file written with its size, and the apk with the app's id, which `--play` plays.
pub(crate) fn android(
    session: &Session,
    game: &Path,
    out: &Path,
    recorded: bool,
    engine: Engine,
    store: bool,
) -> Result<(Files, PathBuf, String), RunError> {
    shippable(session, true)?;
    let (names, packing) = (project_named(session, game, recorded)?, Packing::of(engine.files, session));
    let sdk = AndroidSdk::find()?;
    if api_of(&sdk.platform) < ANDROID_TARGET_API {
        let missing = format!(
            "its newest platform is {}, older than Android 16 (API {ANDROID_TARGET_API}), which the apk targets: install it with `sdkmanager \"platforms;android-{ANDROID_TARGET_API}\"` (or Android Studio's SDK Manager > SDK Platforms: Android 16)",
            slashed(&sdk.platform)
        );
        return Err(RunError::NoAndroidSdk { missing });
    }
    let fused = super::csharp::fuse(session, super::csharp::For::Android(ndk_bin()?));
    let players = Players::phone(engine, "android", "android")?;
    let triple = "aarch64-linux-android";
    let built = players.player(session, "android", "wgpu", Some(triple))?;
    let base = players.workspace();

    let name = file_name(&game_name(session, game));
    // The apk is put together in a folder of its own, beside the players.
    let parts = base.join("android-apk");
    if parts.exists() {
        fs::remove_dir_all(&parts).map_err(written(&parts))?;
    }
    let assets = parts.join("assets");
    let id = save_id(session, game);
    let described = fused.as_ref().map(super::csharp::Fused::described).unwrap_or_default();
    let over = super::files::over_whole(session, game, &names, described)?;
    let named = (&*first_lines(session, &id), session.pictures_chosen());
    let shipped = phone_game(&names, &assets.join("game"), recorded, named, (packing, &over))?;
    let listed: String = shipped.iter().map(|file| format!("{file}\n")).collect();
    fs::write(assets.join("frost-files.txt"), listed).map_err(written(&assets))?;
    // Inside the apk, among its assets: what is handed on is the apk.
    let mut libraries = players.libraries(session, "android", "wgpu", Some(triple))?;
    if let Some(libraries) = &mut libraries {
        libraries.extend(fused.iter().flat_map(|fused| fused.libraries()).chain(game_activity::libraries()));
    }
    let dotnet = sharp(session) && fused.is_none();
    if let Some((file, count)) = licences::write(&assets, &[("", libraries)], dotnet)? {
        let bytes = fs::metadata(assets.join(&file)).map_err(written(&assets))?.len();
        println!(
            "assets/{file} in the apk has the licences of the {count} libraries in the player: {} bytes before the apk compresses it",
            super::grouped(bytes)
        );
    }
    let library = parts.join("lib/arm64-v8a");
    fs::create_dir_all(&library).map_err(written(&library))?;
    fs::copy(built.join(LIBRARY), library.join(LIBRARY)).map_err(written(&library))?;
    // A game in C#: its scripts as a library of the app's beside the player, which opens it.
    let scripts = match &fused {
        Some(fused) => fused.place(session, &library)?,
        None => super::csharp::ship_phone(session, triple, Some(ndk_bin()?), &library, engine.fetch)?,
    };
    // The player's symbols are kept beside the apk, and the player in it is stripped.
    let (symbols, build_id) = super::symbols::android(&library, &[LIBRARY], out, &name, &ndk_bin()?)?;
    // Every library is read before it goes into the apk: one linked for 4 KB pages does
    // not load on a 16 KB phone, and Google Play refuses it.
    for file in std::iter::once(LIBRARY).chain(scripts.iter().map(|(file, _)| file.as_str())) {
        let bytes = fs::read(library.join(file)).map_err(written(&library.join(file)))?;
        let found = load_alignment(&bytes)
            .map_err(|why| RunError::Pages { library: file.into(), found: Err(why) })?;
        if found < PAGE {
            return Err(RunError::Pages { library: file.into(), found: Ok(found) });
        }
    }
    let package = app_id(session, &name, true);
    println!("the app's id is {package}");
    let tools = &sdk.build_tools;
    let icon = icon(session, game)?;
    // The apk's resources: the theme the activity is drawn in, and the icon,
    // compiled as aapt2 takes resources.
    for (folder, theme) in themes(session.background()) {
        let values = parts.join("res").join(folder);
        fs::create_dir_all(&values).map_err(written(&values))?;
        fs::write(values.join("themes.xml"), theme).map_err(written(&values))?;
    }
    let xml = parts.join("res/xml");
    fs::create_dir_all(&xml).map_err(written(&xml))?;
    fs::write(xml.join("game_mode_config.xml"), GAME_MODE).map_err(written(&xml))?;
    for (file, text) in super::backup::rules(session.backup()).1 {
        fs::write(xml.join(file), text).map_err(written(&xml))?;
    }
    android_icon(&icon, &parts.join("res"), session.icon_background())?;
    let mut compile = Command::new(tools.join("aapt2"));
    run(compile.args(["compile", "--dir", "res", "-o", "res.zip"]).current_dir(&parts), "aapt2 compile")?;
    let manifest = android_manifest(
        &game_name(session, game),
        &package,
        session.orientation(),
        session.netted(),
        api_of(&sdk.platform),
        session.keys().iter().any(|bound| bound.is_of("Back")),
        &Release::of(session),
    );
    fs::write(parts.join("AndroidManifest.xml"), manifest).map_err(written(&parts))?;

    let jar = sdk.platform.join("android.jar");
    let (api, target) = (ANDROID_API.to_string(), ANDROID_TARGET_API.to_string());
    let mut link = Command::new(tools.join("aapt2"));
    link.arg("link").args(["-o", "unaligned.apk", "--manifest", "AndroidManifest.xml", "-A", "assets", "-I"]);
    link.arg(&jar).args(["--min-sdk-version", &api, "--target-sdk-version", &target]);
    let java = game_activity::parts(tools, &sdk.java.join("bin/jar"), engine.fetch)?;
    java.link(&mut link, &parts)?;
    run(link.arg("res.zip").current_dir(&parts), "aapt2 link")?;
    let dex = vec![("classes.dex".to_owned(), java.dex(&parts, &jar, &sdk.java.join("bin"), tools, &api)?)];
    // aapt2 adds no libraries: they are added here, stored, so the phone maps them in place.
    let unaligned = parts.join("unaligned.apk");
    let mut libraries = Vec::new();
    for file in std::iter::once(LIBRARY).chain(scripts.iter().map(|(file, _)| file.as_str())) {
        let bytes = fs::read(library.join(file)).map_err(written(&library.join(file)))?;
        libraries.push((format!("lib/arm64-v8a/{file}"), bytes));
    }
    let linked = fs::read(&unaligned).map_err(written(&unaligned))?;
    let added = add_compressed(&linked, &dex)
        .and_then(|linked| add_stored(&linked, &libraries))
        .map_err(|said| RunError::Packing { tool: "adding the libraries".into(), said })?;
    fs::write(&unaligned, added).map_err(written(&unaligned))?;
    // A library, stored uncompressed in the apk, starts on a 16 KB boundary (`-P 16`), so a
    // phone of either page size can map it from there; every other file on 4 bytes.
    let mut align = Command::new(tools.join("zipalign"));
    run(align.args(["-P", "16", "-f", "4", "unaligned.apk", "aligned.apk"]).current_dir(&parts), "zipalign")?;

    // A store build is signed with the person's own key (`bundle.rs`), else the debug key.
    let signer = match session.release_key().filter(|_| store) {
        Some((keystore, alias)) => {
            Signer::release(&sdk.java, game.parent().unwrap_or(Path::new("")).join(keystore), alias)?
        }
        None if store => {
            return Err(RunError::Signing(
                "the project names no release key: `[android] keystore` and `key`".into(),
            ))
        }
        None => Signer::debug(&base, &sdk.java)?,
    };
    fs::create_dir_all(out).map_err(written(out))?;
    let apk = out.join(format!("{name}.apk"));
    signer.apk(&tools.join("apksigner"), &parts.join("aligned.apk"), &apk)?;
    // apksigner leaves its own file beside the apk; it is not the game's.
    let _ = fs::remove_file(out.join(format!("{name}.apk.idsig")));
    // The apk as it is shipped is read back: every library stored and on 16 KB.
    let signed = fs::read(&apk).map_err(written(&apk))?;
    if let Err((library, why)) = libraries_in_place(&signed) {
        let _ = fs::remove_file(&apk);
        return Err(RunError::Unstored { library, why });
    }
    let bundled = match store {
        false => None,
        true => Some(super::bundle::store(
            &sdk.build_tools,
            &sdk.java,
            &jar,
            &parts,
            &signer,
            out,
            &name,
            &scripts,
        )?),
    };
    let credited = crate::credits::write(session, &game_name(session, game), out)?;

    let player = fs::metadata(library.join(LIBRARY)).map_err(written(&library))?.len();
    println!("the player in the apk is {} bytes before the apk compresses it", super::grouped(player));
    println!(
        "android: target API {ANDROID_TARGET_API}, libraries aligned to {} KB, version {} build {}",
        PAGE / 1024,
        session.version().unwrap_or("1.0"),
        session.build()
    );
    println!("native libraries stored and 16 KB aligned (loaded in place)");
    println!("requires Vulkan {}: phones without it are not offered the game on Play", ANDROID_VULKAN.1);
    println!("Game Mode: performance, battery");
    println!("symbols: {symbols} (build id {build_id})");
    let made = std::iter::once(format!("{name}.apk")).chain(bundled).chain(credited).chain([symbols]);
    Ok((sized(out, made)?, apk, package))
}

/// Each path inside `out` with its size.
fn sized(out: &Path, paths: impl Iterator<Item = String>) -> Result<Vec<(String, u64)>, RunError> {
    paths
        .map(|path| {
            let bytes = fs::metadata(out.join(&path)).map_err(written(&out.join(&path)))?.len();
            Ok((path, bytes))
        })
        .collect()
}

/// Runs a program of the SDK, which must succeed.
pub(super) fn run(command: &mut Command, tool: &str) -> Result<(), RunError> {
    let output =
        command.output().map_err(|error| RunError::Packing { tool: tool.into(), said: error.to_string() })?;
    if output.status.success() {
        return Ok(());
    }
    let said =
        String::from_utf8_lossy(&output.stderr).into_owned() + &String::from_utf8_lossy(&output.stdout);
    Err(RunError::Packing { tool: tool.into(), said })
}

/// What a store shows of the app and knows its uploads apart by: `[export] version` (or
/// "1.0") and `[export] build` (or 1), which each upload must raise.
#[derive(Clone, Copy)]
pub(super) struct Release<'a> {
    pub(super) version: &'a str,
    pub(super) build: u32,
    /// `[export] backup`: whether a phone backs the saves up (`backup.rs`).
    pub(super) backup: bool,
}

impl<'a> Release<'a> {
    pub(super) fn of(session: &'a Session) -> Self {
        Release {
            version: session.version().unwrap_or("1.0"),
            build: session.build(),
            backup: session.backup(),
        }
    }

    #[cfg(test)]
    const FIRST: Release<'static> = Release { version: "1.0", build: 1, backup: true };
}

/// For a game that plays over a network (`[net]`), the sentence iOS shows when it first
/// reaches another device on the local network, which it refuses with none: the
/// project's `[ios] local_network`, else a plain one. None for any other game.
fn local_network(session: &Session, game: &Path) -> Option<String> {
    let default = || format!("{} plays with other players on your network.", game_name(session, game));
    session.netted().then(|| session.local_network().map_or_else(default, str::to_owned))
}

/// What the Info.plist of an iOS app says.
#[derive(Clone, Copy)]
struct InfoPlist<'a> {
    name: &'a str,
    executable: &'a str,
    id: &'a str,
    /// `iPhoneSimulator` or `iPhoneOS`.
    platform: &'a str,
    /// The phone is held on its side, upright, or (`None`) either way
    /// (`Session::orientation`).
    wide: Option<bool>,
    /// The game plays over a network, so whether it uses encryption App Store Connect
    /// asks about is the person's to answer; with none, the app says it uses none.
    encrypts: Option<()>,
    release: Release<'a>,
    /// Why the app reaches other devices on the local network: a game with `[net]`.
    local_network: Option<&'a str>,
    /// The project asks for more than 60 pictures a second (`[window] fps`), which a
    /// ProMotion iPhone gives an app only when its Info.plist says it may.
    fast: bool,
    /// More keys, as plist text: what `actool` says an icon needs.
    more: &'a str,
}

/// `UIApplicationSceneManifest` of the Info.plist: the app's one window scene.
const SCENES: &str = "<dict><key>UIApplicationSupportsMultipleScenes</key><false/>\
<key>UISceneConfigurations</key><dict><key>UIWindowSceneSessionRoleApplication</key>\
<array><dict><key>UISceneConfigurationName</key><string>Default Configuration</string></dict></array>\
</dict></dict>";

/// Whether the iOS app this frost writes adopts the UIScene life cycle (a scene manifest in
/// its Info.plist), which iOS 27 asks of every app built with an SDK of 27 or later and
/// refuses one without. Read off the Info.plist itself, so `frost doctor` says what
/// an export does.
pub(crate) fn scenes_adopted() -> bool {
    let app = InfoPlist {
        name: "app",
        executable: "app",
        id: "app",
        platform: "iPhoneOS",
        wide: None,
        encrypts: None,
        release: Release { version: "1.0", build: 1, backup: true },
        local_network: None,
        fast: false,
        more: "",
    };
    info_plist(&app).contains("<key>UIApplicationSceneManifest</key>")
}

/// The app's Info.plist: full screen with no status bar, turned to the frame's shape.
fn info_plist(app: &InfoPlist) -> String {
    let turns: &[&str] = match app.wide {
        Some(true) => &["UIInterfaceOrientationLandscapeLeft", "UIInterfaceOrientationLandscapeRight"],
        Some(false) => &["UIInterfaceOrientationPortrait"],
        None => &[
            "UIInterfaceOrientationPortrait",
            "UIInterfaceOrientationLandscapeLeft",
            "UIInterfaceOrientationLandscapeRight",
        ],
    };
    let turns: String = turns.iter().map(|turn| format!("<string>{turn}</string>")).collect();
    let mut keys = vec![
        ("CFBundleDevelopmentRegion", "<string>en</string>".to_owned()),
        ("CFBundleDisplayName", format!("<string>{}</string>", escaped(app.name))),
        ("CFBundleExecutable", format!("<string>{}</string>", escaped(app.executable))),
        ("CFBundleIdentifier", format!("<string>{}</string>", app.id)),
        ("CFBundleInfoDictionaryVersion", "<string>6.0</string>".to_owned()),
        ("CFBundleName", format!("<string>{}</string>", escaped(app.name))),
        ("CFBundlePackageType", "<string>APPL</string>".to_owned()),
        ("CFBundleShortVersionString", format!("<string>{}</string>", app.release.version)),
        ("CFBundleSupportedPlatforms", format!("<array><string>{}</string></array>", app.platform)),
        ("CFBundleVersion", format!("<string>{}</string>", app.release.build)),
        ("LSRequiresIPhoneOS", "<true/>".to_owned()),
        ("MinimumOSVersion", format!("<string>{IOS_VERSION}</string>")),
        // One scene, and no second window: iOS 27 starts no app built with its SDK that
        // has not adopted the scene life cycle, and counts it adopted only when a
        // configuration is named for the scene (with the manifest alone it is refused
        // all the same). The scene has no delegate of ours; the patched winit attaches
        // its window to it.
        ("UIApplicationSceneManifest", SCENES.to_owned()),
        ("UIDeviceFamily", "<array><integer>1</integer><integer>2</integer></array>".to_owned()),
        ("UILaunchScreen", "<dict><key>UIColorName</key><string>LaunchBackground</string></dict>".to_owned()),
        ("UIRequiresFullScreen", "<true/>".to_owned()),
        ("UIStatusBarHidden", "<true/>".to_owned()),
        ("UISupportedInterfaceOrientations", format!("<array>{turns}</array>")),
    ];
    if let Some(why) = app.local_network {
        let at = keys.iter().position(|(key, _)| *key == "UIDeviceFamily").unwrap_or(0);
        keys.insert(at, ("NSLocalNetworkUsageDescription", format!("<string>{}</string>", escaped(why))));
    }
    if app.fast {
        // Apple's key: with it an app may ask for any rate the display has; without it a
        // ProMotion iPhone keeps the app at the system's default. Written only when the
        // project asks for more than 60, so a game is battery first unless it says.
        let at = keys.iter().position(|(key, _)| *key == "CFBundleDevelopmentRegion").unwrap_or(0);
        keys.insert(at, ("CADisableMinimumFrameDurationOnPhone", "<true/>".to_owned()));
    }
    if app.encrypts.is_none() {
        let at = keys.iter().position(|(key, _)| *key == "LSRequiresIPhoneOS").unwrap_or(0);
        keys.insert(at, ("ITSAppUsesNonExemptEncryption", "<false/>".to_owned()));
    }
    let keys: String = keys.iter().map(|(key, value)| format!("\t<key>{key}</key>\n\t{value}\n")).collect();
    let keys = keys + app.more;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{keys}</dict>\n</plist>\n"
    )
}

/// The changes of the phone's settings the app says it takes itself, for the manifest's
/// `configChanges`: every one the platform the apk is linked against has a name for
/// (`platform` is its API level; aapt2 refuses a name its platform lacks, and a phone
/// older than a name ignores it). The system destroys an activity and makes it again for
/// a change that is not named, which ends the game and starts it again from its saves
/// (`frost_platform/src/android.rs`): a font size changed in the system's settings is no
/// reason to lose what a game has not saved. The game draws nothing from
/// the system's resources, so none of them changes its picture.
fn config_changes(platform: u32) -> String {
    let mut names = vec![
        "mcc",
        "mnc",
        "locale",
        "touchscreen",
        "keyboard",
        "keyboardHidden",
        "navigation",
        "orientation",
        "screenLayout",
        "uiMode",
        "screenSize",
        "smallestScreenSize",
        "density",
        "layoutDirection",
        "colorMode",
        "fontScale",
    ];
    let later = [(31, "fontWeightAdjustment"), (34, "grammaticalGender"), (36, "resourcesUnused")];
    names.extend(later.into_iter().filter(|(since, _)| platform >= *since).map(|(_, name)| name));
    names.join("|")
}

/// The API level of a platform's folder, from its name (`android-36`, `android-37.0`);
/// 0 for a name with no number, which names only what every platform has.
fn api_of(platform: &Path) -> u32 {
    let name = platform.file_name().unwrap_or_default().to_string_lossy().into_owned();
    name.split(|letter: char| !letter.is_ascii_digit()).find_map(|part| part.parse().ok()).unwrap_or(0)
}

/// The activity's theme, `Coldwave`, by the folder of resources it is in: AppCompat's (it is an
/// AppCompatActivity), full screen, under a see-through navigation bar, from Android 9 under
/// the display cutout too (`shortEdges`, `values-v28`). What covers the window is then the
/// game's to keep clear of: the player asks the system for it (`frost_platform`'s
/// `android.rs`, `window_insets`) and a game under it gets it as `frame.safe()`; a game
/// kept inside it is fitted inside, with its background colour beside it, not black.
/// From Android 12 the system shows a splash before the app's first frame: its colour is
/// the game's `background` and its icon the app's (`values-v31`, and again in
/// `values-v35`).
fn themes(background: u32) -> [(&'static str, String); 4] {
    let theme = |more: &str| {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
  <style name="Coldwave" parent="Theme.AppCompat.NoActionBar">
    <item name="android:windowFullscreen">true</item>
    <item name="android:windowTranslucentNavigation">true</item>{more}
  </style>
</resources>
"#
        )
    };
    let cutout = "\n    <item name=\"android:windowLayoutInDisplayCutoutMode\">shortEdges</item>";
    // From Android 12 the system shows a splash while the app starts: the icon on the
    // game's background, so the first colour seen is the game's.
    let splash = format!(
        "{cutout}\n    <item name=\"android:windowSplashScreenBackground\">#{background:06x}</item>\n    <item name=\"android:windowSplashScreenAnimatedIcon\">@mipmap/icon</item>"
    );
    // From Android 15 an app that targets 35 or later is drawn edge to edge by the system:
    // no deprecated attribute is needed, and none is written.
    let current = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
  <style name="Coldwave" parent="Theme.AppCompat.NoActionBar">
    <item name="android:windowFullscreen">true</item>{splash}
  </style>
</resources>
"#
    );
    [
        ("values", theme("")),
        ("values-v28", theme(cutout)),
        ("values-v31", theme(&splash)),
        ("values-v35", current),
    ]
}

/// The game's Game Mode configuration (`res/xml/game_mode_config.xml`, named by the
/// application's `android.game_mode_config`): it supports the performance and battery
/// modes the system's Game Dashboard offers, and the system may not lower its resolution
/// or frame rate in their name, since the game draws at the frame it asks for. Reading the
/// mode chosen is not built yet.
const GAME_MODE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<game-mode-config xmlns:android="http://schemas.android.com/apk/res/android"
    android:supportsPerformanceGameMode="true"
    android:supportsBatteryGameMode="true"
    android:allowGameDownscaling="false"
    android:allowGameFpsOverride="false"/>
"#;

/// The apk's manifest: GameActivity (`game_activity.rs`), the app's only Java, loading the
/// player, full screen and turned to the frame's shape. One of it at a time (`singleTask`):
/// a second start reaches the activity that runs (a second activity would take the game over).
///
/// The app is a game (`appCategory`): from Android 16 the system ignores the way an app
/// asks to be turned on a screen 600dp wide or more (a tablet, an unfolded phone) unless
/// it is one, and a game made for a phone on its side would be stood upright there.
///
/// Back (`back`: the game binds the key named `Back`): from Android 16 an app that
/// targets it is not sent Back as a key any more (`KEYCODE_BACK`): the system answers the
/// swipe itself, showing the home screen behind the app as the thumb drags (predictive
/// back), unless the app registers an `OnBackInvokedCallback`, which is a Java object and
/// GameActivity does not, or opts out with `enableOnBackInvokedCallback="false"`. So a
/// game that binds Back opts out and is sent the key as on every Android before; a game
/// that does not says `true` and gets the system's own answer, which is what Back did to
/// it already (the game is left: its activity is finished), now with the system's
/// animation. Android calls the opt-out temporary: `docs/export.md`, Back.
fn android_manifest(
    name: &str,
    package: &str,
    wide: Option<bool>,
    net: bool,
    platform: u32,
    back: bool,
    release: &Release,
) -> String {
    let predictive = !back;
    let changes = config_changes(platform);
    let permission =
        if net { "  <uses-permission android:name=\"android.permission.INTERNET\"/>\n" } else { "" };
    let turn = match wide {
        Some(true) => "sensorLandscape",
        Some(false) => "sensorPortrait",
        None => "fullSensor",
    };
    let vulkan = ANDROID_VULKAN.0;
    let backup = super::backup::rules(release.backup).0;
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{package}" android:versionCode="{build}" android:versionName="{version}">
{permission}  <uses-feature android:name="android.hardware.vulkan.version" android:version="{vulkan:#x}" android:required="true"/>
  <application android:label="{name}" android:icon="@mipmap/icon" android:hasCode="true" android:extractNativeLibs="false" android:appCategory="game" android:enableOnBackInvokedCallback="{predictive}" {backup}>
    <meta-data android:name="android.game_mode_config" android:resource="@xml/game_mode_config"/>
    <activity android:name="{ACTIVITY}" android:exported="true" android:launchMode="singleTask" android:screenOrientation="{turn}" android:configChanges="{changes}" android:theme="@style/Coldwave">
      <meta-data android:name="android.app.lib_name" android:value="frost_player"/>
      <intent-filter>
        <action android:name="android.intent.action.MAIN"/>
        <category android:name="android.intent.category.LAUNCHER"/>
      </intent-filter>
    </activity>
  </application>
</manifest>
"#,
        name = escaped(name),
        ACTIVITY = super::game_activity::ACTIVITY,
        build = release.build,
        version = release.version,
    )
}

/// The game's icon, when its project names one (`[export] icon`): the file, which must
/// be a square PNG; one under 1,024 pixels a side is said, since a store asks for that.
/// A game with no icon gets a placeholder made from its title (`icon.rs`), written beside
/// the build, and W0463 says a store wants its own: a phone shows every app with an icon,
/// and the system's plain one says nothing of the game.
fn icon(session: &Session, game: &Path) -> Result<PathBuf, RunError> {
    let Some(named) = session.icon() else {
        let title = game_name(session, game);
        let path = std::env::temp_dir().join(format!("frost-placeholder-icon-{}.png", std::process::id()));
        fs::write(&path, super::icon::placeholder(&title)).map_err(written(&path))?;
        eprintln!(
            "frost export: warning: W0463 the app's icon is a placeholder made from the title, \"{}\" on a colour: a store wants the game's own. Give a square PNG, 1,024 pixels a side, as `[export] icon = \"art/icon.png\"`.",
            super::icon::initials(&title)
        );
        return Ok(path);
    };
    let path = game.parent().unwrap_or(Path::new("")).join(named);
    let width = super::icon::side(&path).map_err(|reason| RunError::Icon { path: path.clone(), reason })?;
    if width < 1024 {
        eprintln!(
            "frost export: warning: the icon {} is {width} pixels a side; a store asks for 1,024.",
            slashed(&path)
        );
    }
    Ok(path)
}

/// Why `frost export android` could not build an apk on this machine, or nothing.
pub(super) fn android_sdk_missing() -> Option<String> {
    AndroidSdk::find().err().map(|error| error.to_string())
}

/// Android's launcher icon in the apk's resources `res`: the picture at each
/// density for Android before 8, and an adaptive icon for 8 and later (`icon.rs`), its
/// background `[export] icon_background` or else the picture's edge colour, and with a
/// monochrome layer for themed icons.
fn android_icon(icon: &Path, res: &Path, background: Option<u32>) -> Result<(), RunError> {
    let bytes = fs::read(icon).map_err(written(icon))?;
    let mut made =
        super::icon::adaptive(&bytes).map_err(|reason| RunError::Icon { path: icon.into(), reason })?;
    made.background = background.unwrap_or(made.background);
    let put = |folder: &str, file: &str, bytes: &[u8]| -> Result<(), RunError> {
        let at = res.join(folder);
        fs::create_dir_all(&at).map_err(written(&at))?;
        fs::write(at.join(file), bytes).map_err(written(&at.join(file)))
    };
    for (folder, png) in &made.legacy {
        put(folder, "icon.png", png)?;
    }
    put("mipmap-xxxhdpi", "icon_foreground.png", &made.foreground)?;
    put("mipmap-xxxhdpi", "icon_monochrome.png", &made.monochrome)?;
    put("mipmap-anydpi-v26", "icon.xml", super::icon::ADAPTIVE_XML.as_bytes())?;
    let colour = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n  <color name=\"icon_background\">#{:06x}</color>\n</resources>\n",
        made.background
    );
    put("values", "colors.xml", colour.as_bytes())?;
    println!("icon: adaptive on Android, background #{:06x}, with a monochrome layer", made.background);
    Ok(())
}

/// Text as XML holds it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The app's id: the project's `id` when it has one, else `dev.coldwave.` and the
/// game's name. iOS takes letters, digits, `-` and `.`; Android takes parts of letters,
/// digits and `_` that start with a letter, two parts at least.
pub(super) fn app_id(session: &Session, name: &str, android: bool) -> String {
    let id =
        session.id().map_or_else(|| format!("dev.coldwave.{}", frost_remote::id_from(name)), str::to_owned);
    let mut parts: Vec<String> = id
        .split('.')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let kept = |letter: char| letter.is_ascii_alphanumeric() || (letter == '-' && !android);
            let part: String = part.chars().map(|letter| if kept(letter) { letter } else { '_' }).collect();
            match android && !part.starts_with(|letter: char| letter.is_ascii_alphabetic()) {
                true => format!("a{part}"),
                false => part,
            }
        })
        .collect();
    if parts.len() < 2 {
        parts.insert(0, if parts.is_empty() { "dev.coldwave".into() } else { "dev".into() });
    }
    parts.join(".")
}

/// The parts of the Android SDK an export uses.
struct AndroidSdk {
    /// The newest folder of `build-tools`: aapt2, zipalign, apksigner.
    build_tools: PathBuf,
    /// The newest platform's folder, with its `android.jar`.
    platform: PathBuf,
    /// The JDK's home: its `keytool` makes the debug key and its `java` runs apksigner.
    /// (`--play`'s `adb` is found by `devices::tools`, which `frost devices` shares.)
    java: PathBuf,
}

impl AndroidSdk {
    fn find() -> Result<Self, RunError> {
        let sdk = sdk_folder().ok_or(RunError::NoAndroidSdk { missing: "no SDK folder was found".into() })?;
        let lacks =
            |what: &str| RunError::NoAndroidSdk { missing: format!("{} has no {what}", slashed(&sdk)) };
        let build_tools = newest(&sdk.join("build-tools"), |folder| folder.join("aapt2").is_file())
            .ok_or_else(|| lacks("build-tools with aapt2"))?;
        let platform = newest(&sdk.join("platforms"), |folder| folder.join("android.jar").is_file())
            .ok_or_else(|| lacks("platform with android.jar"))?;
        let (home, from) = java().ok_or(RunError::NoAndroidSdk { missing: NO_JAVA.into() })?;
        // Run it before the player is built, so a JDK that cannot run stops the export now.
        let keytool = home.join("bin/keytool");
        let runs = Command::new(&keytool).arg("-help").output().is_ok_and(|output| output.status.success());
        if !runs {
            let missing = format!(
                "the JDK found ({from}) at {} does not run `keytool -help`: {NO_JAVA}",
                slashed(&home)
            );
            return Err(RunError::NoAndroidSdk { missing });
        }
        Ok(Self { build_tools, platform, java: home })
    }
}

/// A tool that runs `java` (apksigner, bundletool) run with the JDK at `java`: `JAVA_HOME`
/// and `PATH` with its `bin` first, where a Mac's own `java` is a stub.
pub(super) fn with_java<'a>(tool: &'a mut Command, java: &Path) -> &'a mut Command {
    let rest = std::env::var_os("PATH").unwrap_or_default();
    let first = std::iter::once(java.join("bin"));
    let path = std::env::join_paths(first.chain(std::env::split_paths(&rest))).unwrap_or(rest);
    tool.env("JAVA_HOME", java).env("PATH", path)
}

/// The newest `aapt2` of the SDK's build-tools, which reads an apk's id.
pub(crate) fn aapt2() -> Option<PathBuf> {
    let tools = newest(&sdk_folder()?.join("build-tools"), |folder| folder.join("aapt2").is_file())?;
    Some(tools.join("aapt2"))
}

/// The Android SDK's folder.
pub(crate) fn sdk_folder() -> Option<PathBuf> {
    sdk_folder_in(
        |name| std::env::var_os(name).map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

/// The Android SDK's folder, the variables read with `var` and the home folder `home`:
/// ANDROID_HOME, ANDROID_SDK_ROOT, then where Android Studio puts it on a Mac and on Linux.
pub(crate) fn sdk_folder_in(var: impl Fn(&str) -> Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let named = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].into_iter().filter_map(var);
    let usual =
        home.into_iter().flat_map(|home| [home.join("Library/Android/sdk"), home.join("Android/Sdk")]);
    named.chain(usual).find(|folder| folder.is_dir())
}

/// What `frost export android` tells a machine with no JDK, before it builds anything.
const NO_JAVA: &str = "no Java was found to sign the apk with (on a Mac /usr/bin/keytool is only a stub): `brew install openjdk@21`, or set JAVA_HOME to a JDK 17 or later (Android Studio's is Android Studio.app/Contents/jbr/Contents/Home)";

/// This machine's JDK, as [`java_in`] finds it: the export's and the doctor's one way.
pub(crate) fn java() -> Option<(PathBuf, &'static str)> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let apps: Vec<PathBuf> = [PathBuf::from("/Applications")]
        .into_iter()
        .chain(home.map(|home| home.join("Applications")))
        .collect();
    let brew = [std::env::var_os("HOMEBREW_PREFIX").map(PathBuf::from)].into_iter().flatten();
    let brew: Vec<PathBuf> = brew.chain(["/opt/homebrew", "/usr/local"].map(PathBuf::from)).collect();
    let java_home = || {
        let output =
            Command::new("/usr/libexec/java_home").output().ok().filter(|output| output.status.success())?;
        Some(PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()))
    };
    java_in(|name| std::env::var_os(name).map(PathBuf::from), java_home, &apps, &brew, on_path("keytool"))
}

/// A JDK to sign an apk with, and where it was found: JAVA_HOME, then what
/// `/usr/libexec/java_home` says (`java_home`; macOS), Android Studio's own in one of
/// `apps`, Homebrew's `openjdk` kegs under one of the `brew` prefixes (keg-only, so
/// neither on PATH nor known to `java_home`; the newest of 17 or later first), and last
/// the JDK whose `keytool` is on PATH. A JDK's home has `bin/keytool` and a `release`
/// file: the stub macOS keeps in /usr/bin has no `release` beside it, and runs nothing.
pub(crate) fn java_in(
    var: impl Fn(&str) -> Option<PathBuf>,
    java_home: impl FnOnce() -> Option<PathBuf>,
    apps: &[PathBuf],
    brew: &[PathBuf],
    keytool_on_path: Option<PathBuf>,
) -> Option<(PathBuf, &'static str)> {
    let jdk = |home: &Path| home.join("bin/keytool").is_file() && home.join("release").is_file();
    if let Some(home) = var("JAVA_HOME").filter(|home| jdk(home)) {
        return Some((home, "JAVA_HOME"));
    }
    if let Some(home) = java_home().filter(|home| jdk(home)) {
        return Some((home, "/usr/libexec/java_home"));
    }
    let studio = apps.iter().map(|apps| apps.join("Android Studio.app/Contents/jbr/Contents/Home"));
    if let Some(home) = studio.into_iter().find(|home| jdk(home)) {
        return Some((home, "Android Studio's"));
    }
    let kegs = brew.iter().filter_map(|prefix| fs::read_dir(prefix.join("opt")).ok()).flatten().flatten();
    let kegs = kegs.filter(|keg| keg.file_name().to_string_lossy().starts_with("openjdk"));
    // A Mac's keg holds a JDK bundle; Linux's keg is the JDK's home itself.
    let homes = kegs
        .flat_map(|keg| [keg.path().join("libexec/openjdk.jdk/Contents/Home"), keg.path().join("libexec")]);
    let major = |home: &Path| -> u32 {
        let version = java_version(home).unwrap_or_default();
        version
            .split(|letter: char| !letter.is_ascii_digit())
            .find(|part| !part.is_empty())
            .and_then(|part| part.parse().ok())
            .unwrap_or(0)
    };
    let mut homes: Vec<(u32, PathBuf)> =
        homes.filter(|home| jdk(home)).map(|home| (major(&home), home)).collect();
    homes.sort_by_key(|(major, _)| (*major >= 17, *major));
    if let Some((_, home)) = homes.pop() {
        return Some((home, "Homebrew's"));
    }
    let home =
        keytool_on_path.and_then(|keytool| Some(keytool.canonicalize().ok()?.parent()?.parent()?.to_owned()));
    home.filter(|home| jdk(home)).map(|home| (home, "PATH"))
}

/// A JDK's version, from the `release` file in its home.
pub(crate) fn java_version(home: &Path) -> Option<String> {
    let text = fs::read_to_string(home.join("release")).ok()?;
    let line = text.lines().find_map(|line| line.strip_prefix("JAVA_VERSION="))?;
    Some(line.trim_matches('"').to_owned())
}

/// The folder in `folder` with the highest version in its name that `fits`.
pub(crate) fn newest(folder: &Path, fits: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let version = |path: &Path| -> Vec<u64> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        name.split(|letter: char| !letter.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect()
    };
    let entries = fs::read_dir(folder).ok()?;
    let mut found: Vec<PathBuf> =
        entries.flatten().map(|entry| entry.path()).filter(|path| fits(path)).collect();
    found.sort_by_key(|path| version(path));
    found.pop()
}

/// A program in one of the folders of `PATH`.
pub(crate) fn on_path(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(format!("{program}{}", std::env::consts::EXE_SUFFIX)))
        .find(|path| path.is_file())
}

/// What `cargo` needs to build the player for Android: the NDK's compilers for the C and
/// C++ of Luau, Box2D and Jolt, its linker, and C++'s library linked into the player
/// (the system has none an app may load).
pub(crate) fn ndk_env() -> Result<Vec<(String, OsString)>, RunError> {
    let bin = ndk_bin()?;
    let clang =
        |end: &str| bin.join(format!("aarch64-linux-android{ANDROID_API}-clang{end}")).into_os_string();
    Ok(vec![
        ("CC_aarch64_linux_android".into(), clang("")),
        ("CXX_aarch64_linux_android".into(), clang("++")),
        ("AR_aarch64_linux_android".into(), bin.join("llvm-ar").into_os_string()),
        ("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER".into(), clang("")),
        ("CXXSTDLIB_aarch64_linux_android".into(), "c++_static".into()),
        ("CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS".into(), PLAYER_LINKING.into()),
    ])
}

/// How the Android player is linked: C++'s library's other half, and its segments
/// aligned for 16 KB memory pages, which a library linked for 4 KB does not load on.
/// NDK r28 and later link so by default; r27 and older are told to, with the two
/// arguments Android's guide to 16 KB pages gives for them, and a newer NDK takes them
/// as what it does already. `android()` reads what came out all the same (`pages.rs`).
/// And a GNU build id, by which Play and `ndk-stack` match a crash to the symbols the
/// export keeps beside the apk (`symbols.rs`).
const PLAYER_LINKING: &str = "-C link-arg=-lc++abi -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384 -C link-arg=-Wl,--build-id=sha1";

/// The NDK's folder of compilers for this machine, the newest NDK's of the SDK unless
/// `ANDROID_NDK_HOME` names one.
fn ndk_bin() -> Result<PathBuf, RunError> {
    let sdk = sdk_folder();
    let named = std::env::var_os("ANDROID_NDK_HOME").map(PathBuf::from);
    let ndk = named
        .filter(|folder| folder.is_dir())
        .or_else(|| newest(&sdk?.join("ndk"), |folder| folder.join("toolchains").is_dir()))
        .ok_or(RunError::NoAndroidSdk { missing: "no NDK was found".into() })?;
    let prebuilt = ndk.join("toolchains/llvm/prebuilt");
    let bin = ["darwin-x86_64", "linux-x86_64", "windows-x86_64"]
        .iter()
        .map(|host| prebuilt.join(host).join("bin"))
        .find(|bin| bin.is_dir())
        .ok_or_else(|| RunError::NoAndroidSdk {
            missing: format!("{} has no compilers", slashed(&prebuilt)),
        })?;
    Ok(bin)
}

#[cfg(test)]
#[path = "mobile_tests.rs"]
mod tests;
