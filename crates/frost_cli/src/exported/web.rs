//! The web route of `frost test --exported web`: the game exported for the web, with its
//! recording, served from this program and played in headless Chrome, once in each of the
//! page's two players (WebGPU and WebGL2), through the five moves of [`super::held`] by
//! the page's own `frost` object (`frost.replay`, `frost.reset`, `frost.seek`).
//!
//! A machine that cannot do it says why in one sentence and the game is not passed: the
//! Emscripten SDK builds the two players (the export's own error says what it lacks), and
//! Chrome plays them (`FROST_CHROME` names one that is not where it is looked for).

use std::net::TcpListener;
use std::path::Path;

use serde_json::{json, Value};

use super::chrome::{self, Page};
use super::{held, Route, Strayed};
use crate::web_dev::{listen, Site};

/// What playing a game in a browser came to.
pub(super) enum Played {
    /// Both players held every world.
    Held,
    /// This machine cannot play a page: why.
    Unplayed(String),
    /// The page or the browser failed on the way.
    Stopped(String),
    /// A player (`gpu` or `gl`) went another way.
    Strayed(&'static str, Strayed),
}

/// A backend's name in a sentence.
pub(super) fn named(backend: &str) -> &'static str {
    if backend == "gpu" {
        "WebGPU"
    } else {
        "WebGL2"
    }
}

/// How many steps one script of the page plays: one answer of the browser's at a time.
const STRIDE: usize = 600;

/// The exported page, in one of its players.
struct Browser {
    page: Page,
}

impl Browser {
    /// The step and the checksum in what `frost.seek` and its kin return.
    fn at(answer: &Value) -> Result<(u64, u64), String> {
        let sum = answer["checksum"].as_str().and_then(|text| u64::from_str_radix(text, 16).ok());
        match (answer["step"].as_u64(), sum) {
            (Some(step), Some(sum)) => Ok((step, sum)),
            _ => Err(format!("the page answered {answer} where a step and a checksum were asked")),
        }
    }
}

impl Route for Browser {
    fn start(&mut self) -> Result<u64, String> {
        // The page drives the clock from here on, and stands on the recorded run.
        Ok(Self::at(&self.page.run("frost.drive(true); return frost.seek(0);")?)?.1)
    }

    fn reset(&mut self) -> Result<u64, String> {
        // A reset is a live start (the page's frame, the person's saves); the recorded
        // run starts at `seek(0)`, which loads the game once more.
        Ok(Self::at(&self.page.run("frost.reset(); return frost.seek(0);")?)?.1)
    }

    fn play(&mut self, want: &[u64]) -> Result<Option<(u64, u64)>, String> {
        for some in want.chunks(STRIDE) {
            let list: Vec<String> = some.iter().map(|sum| format!("{sum:016x}")).collect();
            let script = format!(
                "const want = {}; for (let i = 0; i < want.length; i++) {{ const at = frost.replay(); if (at.checksum !== want[i]) return at; }} return null;",
                json!(list)
            );
            let answer = self.page.run(&script)?;
            if !answer.is_null() {
                return Self::at(&answer).map(Some);
            }
        }
        Ok(None)
    }

    fn seek(&mut self, step: u64) -> Result<u64, String> {
        Ok(Self::at(&self.page.run(&format!("return frost.seek({step});"))?)?.1)
    }
}

/// Exports `game` for the web into `folder` and plays it in both players, each held to
/// `want`, the world's checksum under `frost` at every step.
pub(super) fn played(game: &Path, folder: &Path, want: &[u64]) -> Played {
    let Some(browser) = chrome::find() else {
        return Played::Unplayed(
            "no Chrome was found on this machine (FROST_CHROME names one that is somewhere else)".to_owned(),
        );
    };
    let out = folder.join("web");
    let _ = std::fs::remove_dir_all(&out);
    let exported = frost_remote::Session::load(game).map_err(crate::run::RunError::from);
    let exported = exported.and_then(|session| {
        crate::export::web(&session, game, &out, false, true, crate::export::Engine::default())
    });
    if let Err(error) = exported {
        // What the machine lacks to build a web player is the export's own sentence.
        let said = error.to_string();
        return match said.starts_with("E0509") || said.starts_with("E0510") {
            true => Played::Unplayed(said.lines().next().unwrap_or_default().to_owned()),
            false => Played::Stopped(format!("It could not be exported for the web. {said}")),
        };
    }
    let listener = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(listener) => listener,
        Err(error) => {
            return Played::Stopped(format!("No local port could be taken to serve the page: {error}"))
        }
    };
    let Ok(port) = listener.local_addr().map(|address| address.port()) else {
        return Played::Stopped("The local port taken to serve the page has no number".to_owned());
    };
    listen(listener, Site { folder: out.clone(), game: out.join("game"), port, lan: None }, None);
    for backend in ["gpu", "gl"] {
        let url = format!("http://127.0.0.1:{port}/?backend={backend}");
        let stopped = |why: String| Played::Stopped(format!("In the {} player: {why}", named(backend)));
        let mut route = match Page::open(&browser, &url, &folder.join(format!("chrome-{backend}"))) {
            Ok(page) => Browser { page },
            Err(why) => return stopped(why),
        };
        if let Err(why) = route.page.wait_for_the_page() {
            return stopped(why);
        }
        match held(&mut route, want) {
            Ok(None) => {}
            Ok(Some(strayed)) => return Played::Strayed(backend, strayed),
            Err(why) => return stopped(why),
        }
    }
    Played::Held
}
