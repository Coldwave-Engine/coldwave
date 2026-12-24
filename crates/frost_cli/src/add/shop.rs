//! `frost add shop`: accounts by passkey, a shop paid through Stripe and hooks, written into
//! `shop/` beside the project file (`crates/frost_cli/shop`, whose README says the rest). It
//! is a Worker and a module of the game's web page, no part of any player: a game without it
//! has none of it.

use std::path::Path;

use super::RunError;

macro_rules! shipped {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../shop/", $name)))),*]
    };
}

/// The engine's files: written again each time, so that a repaired shop reaches a game by
/// `frost add shop` with a newer engine.
const ENGINES: &[(&str, &str)] = shipped![
    "README.md",
    "page.js",
    "tool.mjs",
    "local.mjs",
    "server/core.js",
    "server/hooks.js",
    "server/orders.js",
    "server/passkeys.js",
    "server/players.js",
    "server/schema.sql",
    "server/stripe.js",
    "server/tokens.js",
    "server/worker.js",
    "test/auth.js",
    "test/db.js",
    "test/fake.js",
    "test/page.test.js",
    "test/payments.test.js",
    "test/players.test.js",
    "test/token.js",
    "test/tokens.test.js",
];

/// The game's files, started once and left as they are from then on.
const GAMES: &[(&str, &str)] = shipped!["shop.toml", "wrangler.toml", "game.js"];
/// The game's file that puts the shop in its page.
const SCRIPT: &str = "shop/game.js";
const IGNORED: &str = ".dev.vars*\n.wrangler/\n.env*\n";

/// `frost add shop [GAME.toml]`.
pub(super) fn write(project: &str) -> Result<(), RunError> {
    let text = std::fs::read_to_string(project)
        .map_err(|error| frost_remote::RemoteError::Read { path: project.into(), reason: error.to_string() })
        .map_err(RunError::Game)?;
    let Some((Some(id), title)) = frost_remote::named(&text) else {
        let problem = format!(
            "{project} needs an `id` at the top first, like id = \"com.example.duel\": the shop and the relay know the game by it, and a sold item is bound to it for good."
        );
        return Err(RunError::Game(frost_remote::RemoteError::Add { problem }));
    };
    let shop =
        Path::new(project).parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let shop = shop.join("shop");
    let failed = |path: &Path, error: std::io::Error| RunError::Write {
        path: path.to_owned(),
        reason: error.to_string(),
    };
    for folder in ["server", "test"] {
        std::fs::create_dir_all(shop.join(folder)).map_err(|error| failed(&shop.join(folder), error))?;
    }
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut started = Vec::new();
    for (name, text) in GAMES.iter().copied().chain([(".gitignore", IGNORED)]) {
        let path = shop.join(name);
        if path.exists() {
            continue;
        }
        let text = text
            .replace("\"com.example.game\"", &quoted(&id))
            .replace("title = \"Shop\"", &format!("title = {}", quoted(title.as_deref().unwrap_or(&id))));
        std::fs::write(&path, text).map_err(|error| failed(&path, error))?;
        started.push(name);
    }
    for (name, text) in ENGINES {
        let path = shop.join(name);
        std::fs::write(&path, text).map_err(|error| failed(&path, error))?;
    }
    let script = frost_remote::add_page_script(Path::new(project), SCRIPT).map_err(RunError::Game)?;
    match started.contains(&"shop.toml") {
        true => println!(
            "added a shop for {id} in shop/: accounts by passkey, payment through Stripe, hooks. `node shop/local.mjs` plays it here with pretend money; shop/README.md says the game's side and how to put it online"
        ),
        false => println!(
            "wrote the engine's files in shop/ again; shop.toml, wrangler.toml and game.js are the game's and were left as they are"
        ),
    }
    // One script a page: the game's own brings the shop's.
    if script != SCRIPT && started.contains(&"game.js") {
        let up = "../".repeat(script.matches('/').count());
        let up = if up.is_empty() { "./" } else { &up };
        println!("next: the page's script is {script}: write `import '{up}{SCRIPT}'` in it, which puts the shop in the page");
    }
    Ok(())
}
