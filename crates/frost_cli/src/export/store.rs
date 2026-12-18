//! `frost store check ios|android GAME.toml [--json]`: what a store still needs of a game
//! before it can be built for one and sent, each item with its fix, so nothing
//! half-set is built. It builds nothing, signs nothing, sends nothing and changes no file.
//!
//! The game's part (its id, version, build number and icon) is read from the project;
//! the machine's part (Xcode's SDK and a distribution identity, the Android SDK,
//! `bundletool` and the release key the project names) by asking the tools a store build
//! will use. `frost store build android` makes the signed `.aab` and apk once nothing is
//! missing (`bundle.rs`), and `frost store build ios` the signed `.ipa` (`ipa.rs`), which
//! `frost store check ios --ipa FILE` reads back item by item: an iOS check is ready only
//! with a package checked. Secrets are never read: of the keychain only how many
//! distribution identities it holds, of the release key's password only whether it is set.

use std::path::Path;
use std::process::Command;

use frost_platform::slashed;
use frost_remote::Session;

use super::appstore::STORE_SDK;
use super::bundle::PASSWORD;
use super::icon::side as icon_side;
use super::mobile::{android_sdk_missing, app_id, on_path};
use crate::run::RunError;

const USAGE: &str = "frost store check ios|android GAME.toml [--json] [--ipa FILE]
       frost store build android GAME.toml --out DIR
       frost store build ios GAME.toml --out DIR [--sign IDENTITY] [--profile FILE]";

/// The store a check is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Store {
    Ios,
    Android,
}

impl Store {
    fn name(self) -> &'static str {
        match self {
            Store::Ios => "ios",
            Store::Android => "android",
        }
    }
}

/// What the check knows of the game and the machine: read once, judged by [`items`].
pub(super) struct Facts {
    /// The app's id as the export makes it, and whether the project said it.
    pub(super) id: (String, bool),
    pub(super) version: Option<String>,
    pub(super) build: u32,
    /// `[export] icon`: its path as written and its side, or why it is not an icon.
    pub(super) icon: Option<(String, Result<u32, String>)>,
    /// `xcrun --sdk iphoneos --show-sdk-version`: the SDK's major version, or why none.
    pub(super) ios_sdk: Result<u32, String>,
    /// How many Apple Distribution identities the keychain holds, when it answered.
    pub(super) distribution: Option<usize>,
    /// Why there is no Android SDK to build with, or nothing.
    pub(super) android_sdk: Option<String>,
    /// Whether `bundletool`, which makes an `.aab`, is on `PATH`.
    pub(super) bundletool: bool,
    /// `[android] keystore` as written and whether it is there, and whether its password is set.
    pub(super) release_key: Option<(String, bool)>,
    pub(super) password: bool,
}

/// One thing a store needs: whether it is set, what it is, and where to set it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Item {
    pub(super) name: &'static str,
    pub(super) ok: bool,
    pub(super) says: String,
    pub(super) fix: Option<String>,
}

fn ok(name: &'static str, says: impl Into<String>) -> Item {
    Item { name, ok: true, says: says.into(), fix: None }
}

fn missing(name: &'static str, says: impl Into<String>, fix: impl Into<String>) -> Item {
    Item { name, ok: false, says: says.into(), fix: Some(fix.into()) }
}

/// The ids no store should be given: the export's own and the templates'.
const NOT_YOURS: [&str; 2] = ["dev.coldwave.", "com.example."];

/// What `store` still needs, in the order a person sets them.
pub(super) fn items(store: Store, facts: &Facts) -> Vec<Item> {
    let mut items = Vec::new();
    let (id, said) = &facts.id;
    items.push(match NOT_YOURS.iter().find(|start| id.starts_with(*start)) {
        _ if !said => missing(
            "id",
            format!("no id: the export would make {id}, which is not yours"),
            "id = \"com.yourname.game\" at the top of the project file: a reverse domain you own, kept for the life of the app",
        ),
        Some(start) => missing(
            "id",
            format!("{id} starts with {start}, which is not yours"),
            "id = \"com.yourname.game\" at the top of the project file: a reverse domain you own, kept for the life of the app",
        ),
        None => ok("id", id.clone()),
    });
    items.push(match &facts.version {
        Some(version) => ok("version", version.clone()),
        None => missing("version", "no version: the stores would show 1.0", "[export] version = \"1.0.0\""),
    });
    items.push(ok(
        "build",
        format!(
            "{}: a store refuses a build number it has had, so raise [export] build before each upload",
            facts.build
        ),
    ));
    items.push(match &facts.icon {
        None => missing(
            "icon",
            "no icon: the export would make one from the title (W0463)",
            "[export] icon = \"art/icon.png\": a square PNG, 1,024 pixels a side",
        ),
        Some((path, Err(reason))) => {
            missing("icon", format!("{path}: {reason}"), "a square PNG, 1,024 pixels a side")
        }
        Some((path, Ok(side))) if *side < 1024 => missing(
            "icon",
            format!("{path} is {side} pixels a side, and a store asks for 1,024"),
            "a square PNG, 1,024 pixels a side",
        ),
        Some((path, Ok(_))) => ok("icon", path.clone()),
    });
    match store {
        Store::Ios => {
            items.push(match &facts.ios_sdk {
                Ok(major) if *major >= STORE_SDK => ok("sdk", format!("iOS {major}")),
                Ok(major) => missing(
                    "sdk",
                    format!("iOS {major}: App Store Connect takes iOS {STORE_SDK} or later"),
                    "update Xcode (App Store)",
                ),
                Err(why) => missing(
                    "sdk",
                    format!("no iOS SDK: {why}"),
                    "install Xcode (App Store), then xcodebuild -runFirstLaunch",
                ),
            });
            items.push(match facts.distribution {
                Some(0) => missing(
                    "signing",
                    "no Apple Distribution identity in the keychain",
                    "Xcode > Settings > Accounts > Manage Certificates > + > Apple Distribution (needs the Apple Developer Program)",
                ),
                Some(_) => ok("signing", "an Apple Distribution identity is in the keychain (which is not shown)"),
                None => missing("signing", "the keychain did not answer", "security find-identity -v -p codesigning"),
            });
            items.push(ok(
                "inside",
                "the export writes the privacy manifest, the launch screen, the encryption answer and the SDK line",
            ));
        }
        Store::Android => {
            items.push(match &facts.android_sdk {
                None => ok("sdk", format!("Android SDK with API {}", super::ANDROID_TARGET_API)),
                Some(why) => missing("sdk", why.clone(), "frost doctor --why android-sdk"),
            });
            items.push(match facts.bundletool {
                true => ok("bundletool", "on PATH: it makes the .aab Google Play takes"),
                false => missing(
                    "bundletool",
                    "not on PATH: Google Play takes new apps only as an .aab, which bundletool makes",
                    "brew install bundletool, or its jar from https://github.com/google/bundletool/releases",
                ),
            });
            items.push(match &facts.release_key {
                None => missing(
                    "signing",
                    "no release key: the export signs with a debug key, which Google Play refuses",
                    "[android] keystore = \"../keys/release.keystore\" and key = \"release\", a keystore outside the game's folder; make one with keytool -genkeypair -keystore release.keystore -alias release -keyalg RSA -keysize 4096 -validity 10000",
                ),
                Some((path, false)) => missing("signing", format!("the keystore {path} is not there"), "[android] keystore names it from the project file's folder"),
                Some(_) if !facts.password => missing(
                    "signing",
                    format!("{PASSWORD} is not set, which the signing tools read the key's password from"),
                    format!("export {PASSWORD}=$(security find-generic-password -s release.keystore -w) in the terminal you build from"),
                ),
                Some((path, true)) => ok("signing", format!("{path}, its password in {PASSWORD}")),
            });
            items.push(ok("inside", "the export targets API 36 with 16 KB pages and an adaptive icon"));
        }
    }
    items.push(ok(
        "exported",
        "before each upload run frost test --exported GAME.toml: it plays the exported game on its recording, again after a reset and after seeks, and holds every step to the game frost plays (this check reads the project and does not play it)",
    ));
    if store == Store::Ios {
        items.push(missing(
            "package",
            "no signed .ipa checked",
            "frost store build ios GAME.toml --out DIR makes one; frost store check ios GAME.toml --ipa DIR/NAME.ipa checks it",
        ));
    }
    items
}

/// Reads the game and asks the machine.
fn facts(store: Store, session: &Session, game: &Path) -> Facts {
    let name = super::file_name(&super::game_name(session, game));
    let folder = game.parent().unwrap_or(Path::new(""));
    let said = |program: &str, args: &[&str]| {
        Command::new(program)
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let ios = store == Store::Ios;
    Facts {
        id: (app_id(session, &name, store == Store::Android), session.id().is_some()),
        version: session.version().map(str::to_owned),
        build: session.build(),
        icon: session.icon().map(|path| (path.to_owned(), icon_side(&folder.join(path)))),
        ios_sdk: match ios {
            false => Err(String::new()),
            true => said("xcrun", &["--sdk", "iphoneos", "--show-sdk-version"])
                .ok_or_else(|| "xcrun --sdk iphoneos did not answer".to_owned())
                .and_then(|version| {
                    let major = version.trim().split('.').next().unwrap_or("");
                    major.parse().map_err(|_| format!("xcrun said {}", version.trim()))
                }),
        },
        distribution: match ios {
            false => None,
            // The lines name the identities; only those of distribution are counted.
            true => said("security", &["find-identity", "-v", "-p", "codesigning"])
                .map(|text| text.lines().filter(|line| line.contains("\"Apple Distribution")).count()),
        },
        android_sdk: (!ios).then(android_sdk_missing).flatten(),
        bundletool: !ios && on_path("bundletool").is_some(),
        release_key: session.release_key().map(|(path, _)| (path.to_owned(), folder.join(path).is_file())),
        password: std::env::var_os(PASSWORD).is_some(),
    }
}

/// `frost store`: reads the arguments and checks. Ok(true) when the game is ready.
pub(crate) fn store(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: &str| RunError::Usage(problem.to_owned(), USAGE);
    let mut rest = args.iter().map(String::as_str);
    let building = match rest.next() {
        Some("check") => false,
        Some("build") => true,
        Some("upload") => {
            return Err(wrong(
                "`upload` is not built yet: the upload is yours, in Play Console or Transporter.",
            ))
        }
        Some(other) => {
            return Err(wrong(&format!("`{other}` is not a step of `frost store`: `check` or `build`.")))
        }
        None => return Err(wrong("which step? `frost store check ios|android GAME.toml`.")),
    };
    let (mut target, mut game, mut json, mut out) = (None, None, false, None);
    let (mut ipa, mut sign, mut profile) = (None, None, None);
    while let Some(arg) = rest.next() {
        let mut next = |what: &str| {
            rest.next().map(str::to_owned).ok_or_else(|| wrong(&format!("`{arg}` needs {what} after it.")))
        };
        match arg {
            "ios" if target.is_none() => target = Some(Store::Ios),
            "android" if target.is_none() => target = Some(Store::Android),
            "--json" if !building => json = true,
            "--out" if building => out = Some(std::path::PathBuf::from(next("a folder")?)),
            "--ipa" if !building => ipa = Some(std::path::PathBuf::from(next("an .ipa")?)),
            "--sign" if building => sign = Some(next("an identity")?),
            "--profile" if building => profile = Some(std::path::PathBuf::from(next("a profile file")?)),
            flag if flag.starts_with("--") => {
                return Err(wrong(&format!("`{flag}` is not an option of `frost store check`.")))
            }
            path if target.is_some() && game.is_none() => game = Some(Path::new(path).to_owned()),
            extra => {
                return Err(wrong(&format!(
                    "`{extra}` is not a store (`ios`, `android`) or is a second game."
                )))
            }
        }
    }
    let store = target.ok_or_else(|| wrong("which store? `ios` or `android`."))?;
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file."))?;
    let session = Session::load(&game)?;
    let mut items = items(store, &facts(store, &session, &game));
    if building {
        return build(store, &game, out, &items, (sign.as_deref(), profile.as_deref()));
    }
    if let Some(ipa) = ipa.filter(|_| store == Store::Ios) {
        items.retain(|item| item.name != "package");
        items.extend(package(&session, &game, &ipa));
    }
    let ready = items.iter().all(|item| item.ok);
    let first = items.iter().find(|item| !item.ok);
    if json {
        let list: Vec<_> = items
            .iter()
            .map(|item| {
                serde_json::json!({
                    "name": item.name,
                    "state": if item.ok { "ok" } else { "missing" },
                    "says": item.says,
                    "fix": item.fix,
                })
            })
            .collect();
        let next = match first {
            Some(item) => vec![
                serde_json::json!({"tool": null, "args": null, "why": format!("{}: {}", item.name, item.fix.as_deref().unwrap_or(""))}),
            ],
            None => Vec::new(),
        };
        let answer = serde_json::json!({
            "store": store.name(),
            "game": slashed(&game),
            "ready": ready,
            "items": list,
            "next": next,
        });
        println!("{answer}");
        return Ok(ready);
    }
    println!("store check {} for {}:", store.name(), slashed(&game));
    for item in &items {
        println!("  {:<8} {:<11} {}", if item.ok { "ok" } else { "MISSING" }, item.name, item.says);
        if let Some(fix) = &item.fix {
            println!("  {:<8} {:<11} fix: {fix}", "", "");
        }
    }
    let count = items.iter().filter(|item| !item.ok).count();
    match ready {
        true => println!("ready for {}", store.name()),
        false => println!(
            "not ready: {count} missing{}",
            first.map_or(String::new(), |item| format!("; first: {}", item.name))
        ),
    }
    Ok(ready)
}

/// What the store asks of the `.ipa` at `ipa`, read back from it, as items with their fixes.
fn package(session: &Session, game: &Path, ipa: &Path) -> Vec<Item> {
    let name = super::file_name(&super::game_name(session, game));
    let id = app_id(session, &name, false);
    let version = super::mobile::Release::of(session);
    let tools = super::iphone::Tools::real();
    let met = super::iphone::ipa::inspected(&tools, ipa, (&id, version.version, version.build));
    met.into_iter()
        .map(|met| match met.ok {
            true => ok(met.name, met.says),
            false => missing(met.name, met.says, match met.name {
                "app" => "build the .ipa again after changing the project",
                "profile" => "an App Store profile from your Apple Developer account (Profiles > +), named with frost store build ios --profile FILE",
                "signature" => "frost store build ios with an Apple Distribution identity in the keychain",
                _ => "frost store build ios GAME.toml --out DIR writes it",
            }),
        })
        .collect()
}

/// `frost store build`: builds the signed package once nothing is missing.
fn build(
    store: Store,
    game: &Path,
    out: Option<std::path::PathBuf>,
    items: &[Item],
    wanted: (Option<&str>, Option<&Path>),
) -> Result<bool, RunError> {
    let out = out.ok_or_else(|| RunError::Usage("where to? Add `--out DIR`.".into(), USAGE))?;
    // Signed ad hoc (`--sign -`), a package is built to be checked, with no identity.
    let ad_hoc = wanted.0 == Some("-");
    let lacking: Vec<&Item> = items
        .iter()
        .filter(|item| !item.ok && item.name != "package" && !(ad_hoc && item.name == "signing"))
        .collect();
    if !lacking.is_empty() {
        println!("not built: {} missing (frost store check {} says each fix):", lacking.len(), store.name());
        for item in lacking {
            println!("  MISSING  {:<11} {}", item.name, item.says);
        }
        return Ok(false);
    }
    if store == Store::Ios {
        return ios(game, &out, wanted);
    }
    let (files, _, _) =
        super::mobile::android(&Session::load(game)?, game, &out, false, super::Engine::default(), true)?;
    for (path, bytes) in &files {
        println!("  {path} ({} bytes)", super::grouped(*bytes));
    }
    println!("still yours: the upload, to Play Console (internal testing first)");
    Ok(true)
}

/// `frost store build ios`: the device export, signed for the App Store (or ad hoc, to be
/// checked), told its tools, and zipped as `NAME.ipa`; then read back as the check reads it.
fn ios(game: &Path, out: &Path, wanted: (Option<&str>, Option<&Path>)) -> Result<bool, RunError> {
    let session = Session::load(game)?;
    super::mobile::ios(&session, game, out, false, super::Engine::default(), true, None)?;
    let name = super::file_name(&super::game_name(&session, game));
    let app = out.join(format!("{name}.app"));
    let tools = super::iphone::Tools::real();
    super::iphone::ipa::stamp(&tools, &app).map_err(RunError::Device)?;
    super::iphone::sign(&tools, &app, &app_id(&session, &name, false), None, wanted)?;
    let ipa = out.join(format!("{name}.ipa"));
    super::iphone::ipa::zipped(&app, &ipa).map_err(RunError::Device)?;
    let size = std::fs::metadata(&ipa).map(|meta| meta.len()).unwrap_or(0);
    println!("wrote {} ({} bytes)", slashed(&ipa), super::grouped(size));
    let items = package(&session, game, &ipa);
    for item in &items {
        println!("  {:<8} {:<11} {}", if item.ok { "ok" } else { "MISSING" }, item.name, item.says);
    }
    let ready = items.iter().all(|item| item.ok);
    match ready {
        true => println!("still yours: the upload, with Transporter or xcrun altool (App Store Connect)"),
        false => {
            println!("not ready for the App Store: {} missing", items.iter().filter(|item| !item.ok).count())
        }
    }
    Ok(ready)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
