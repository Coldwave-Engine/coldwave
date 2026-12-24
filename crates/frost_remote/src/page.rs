//! A game and the web page it runs in talk (`frost_core`'s `page.rs`): the page's words as
//! they come, one line of TOML, `"NAME" = VALUE`, and where both sides' words wait.
//!
//! What the page says is input. Alone it is an event of the next step (`activity.rs`); in a
//! relay's room it goes to the relay, which gives every seat the same step for it
//! (`net/relay/words.rs`), in the game's own time and against the same limits whoever sends it.
//! What the game says waits until its step is certain, and only the program that shows the
//! player it is for hands it to a page: a run with no page, or on a recording, says nothing.

use frost_core::{Data, DataKey, PageSaid, PageWord, PlayerId};

use crate::error::RemoteError;
use crate::session::Session;

/// The most bytes a word of the page's is; one that brings a token, which is hex, twice that.
pub(crate) const MOST: usize = 512;
/// How deep its tables may nest: a script keeps them in its `state`, which has a limit too.
const DEEP: usize = 8;
/// What a relay says of a player, and a page of its token to it: no game's own word.
pub(crate) const TOKEN: &str = "token";
/// How many words of the game's wait for a page to take them.
const WAIT: usize = 256;

/// Reads a page's word: its name and its value, or why it is none. The same on every machine,
/// for each reads the words of the others' pages.
pub(crate) fn read(text: &str) -> Result<(String, Data), String> {
    let most = if text.starts_with("\"token\" = ") { 2 * MOST } else { MOST };
    if text.len() > most {
        return Err(format!("is {} bytes, and one is at most {most}", text.len()));
    }
    let Data::Table(entries) = crate::saves::read(text)? else { return Err("is no word".to_owned()) };
    match entries.as_slice() {
        [(DataKey::Text(name), said)] if (1..=64).contains(&name.len()) => match plain(said, 0) {
            true => Ok((name.to_string(), said.clone())),
            false => Err(format!("holds what a game cannot keep: tables more than {DEEP} deep, a number without end, or a name that begins with $")),
        },
        _ => Err("is not one name, of 1 to 64 letters, and one value".to_owned()),
    }
}

fn plain(data: &Data, deep: usize) -> bool {
    match data {
        Data::Number(number) => number.is_finite(),
        Data::Table(entries) => {
            let name = |key: &DataKey| !matches!(key, DataKey::Text(name) if name.starts_with('$'));
            deep < DEEP && entries.iter().all(|(key, value)| name(key) && plain(value, deep + 1))
        }
        _ => true,
    }
}

/// A page's word written as [`read`] reads it.
#[cfg(feature = "protocol")]
pub(crate) fn written(name: &str, said: &Data) -> String {
    let mut text = String::new();
    crate::saves::quoted(name, &mut text);
    text.push_str(" = ");
    // What cannot be written is not read either, which says why.
    let _ = crate::saves::inline(said, name, &mut text);
    text
}

impl Session {
    /// Takes in what the page of `player` said, one line of TOML: an event of the next step,
    /// or of the step a relay gives it. The word `token` is for the relay the project names:
    /// kept until the game asks it for a seat, and then given to it.
    pub fn hear_page(&mut self, player: PlayerId, text: &str) -> Result<(), RemoteError> {
        let refused = |problem: String| RemoteError::BadParams { command: "input.page".into(), problem };
        let (name, said) = read(text).map_err(|why| refused(format!("the page's word {why}.")))?;
        #[cfg(feature = "relayed")]
        if name == TOKEN {
            let token = match &said {
                Data::Text(hex) => crate::net::relay::unhex(hex),
                _ => None,
            };
            let token = token.ok_or_else(|| {
                refused(
                    "the page's word `token` is the connect token as text, the hex the game's server signed."
                        .to_owned(),
                )
            })?;
            crate::net::bring_token(&token);
            // In a room already: for the match that goes on, too.
            let Some(net) = self.net.as_mut().filter(|_| !token.is_empty()) else { return Ok(()) };
            return net.says(crate::net::relay::wire::TOKEN, token);
        }
        if name == TOKEN {
            return Err(refused("`token` is a relay's word: name this one another way.".to_owned()));
        }
        #[cfg(feature = "net")]
        if let Some(_net) = self.net.as_mut().filter(|net| net.rollback.is_some()) {
            #[cfg(feature = "relayed")]
            return _net.says(crate::net::relay::wire::SAID, text.as_bytes().to_vec());
            #[cfg(not(feature = "relayed"))]
            return Ok(());
        }
        self.game.activity.said_by_page(PageWord { player: player.0, name, said });
        Ok(())
    }

    /// `input.page`: what a client says in the stead of a player's page. Alone it may also say
    /// what a relay would of a player's token, so that a test needs no relay.
    #[cfg(feature = "protocol")]
    pub(crate) fn say_page(&mut self, player: PlayerId, name: &str, said: Data) -> Result<(), RemoteError> {
        let refused = |problem: String| RemoteError::BadParams { command: "input.page".into(), problem };
        let text = written(name, &said);
        let (name, said) = read(&text).map_err(|why| refused(format!("the page's word {why}.")))?;
        #[cfg(feature = "relayed")]
        let relay = self.net.as_ref().map(|net| net.at.is_some());
        #[cfg(not(feature = "relayed"))]
        let relay = self.net.as_ref().map(|_| false);
        match relay {
            Some(true) if player == self.shown_player() => self.hear_page(player, &text),
            Some(true) => Err(refused("with peers only the player shown here has a page here: leave `player` out.".to_owned())),
            Some(false) => Err(crate::net::refused(
                "E0544",
                "a page's words are given a step by a relay, and these peers met without one: play through a relay (`net.host` with one, `[net] relay`), or alone.".to_owned(),
            )),
            None => {
                self.game.activity.said_by_page(PageWord { player: player.0, name, said });
                Ok(())
            }
        }
    }

    /// Takes what the game said to the page of the player this program shows, since the last
    /// call: names and values as JSON, each once, its step certain. Whoever comes in while the
    /// game runs is told nothing of the steps before: its game says it, from what it holds.
    pub fn take_page(&mut self) -> Vec<(String, String)> {
        let shown = self.shown_player().0;
        #[cfg(feature = "relayed")]
        if self.net.as_ref().is_some_and(|net| net.comes_in()) {
            return Vec::new();
        }
        #[cfg(feature = "net")]
        if let Some(rollback) = self.net.as_mut().and_then(|net| net.rollback.as_mut()) {
            self.game.page_said = rollback.take_said();
        }
        let said = std::mem::take(&mut self.game.page_said).into_iter();
        said.filter(|word| word.player.is_none_or(|player| player == shown))
            .map(|word| (word.name, word.json))
            .collect()
    }

    /// Takes why a relay did not take what this player's page brought, once.
    pub fn page_refused(&mut self) -> Option<String> {
        #[cfg(feature = "relayed")]
        return self.net.as_mut().and_then(|net| net.page_untaken());
        #[cfg(not(feature = "relayed"))]
        None
    }

    /// Whether the game talks with its page: `page.say` or the event `page` in a script's text,
    /// or `.say(` or `.on(` in the page's own. `frost export` gives a game that does not no code
    /// for it.
    pub fn talks(&self) -> bool {
        #[cfg(feature = "protocol")]
        if self
            .page_script()
            .is_ok_and(|files| files.iter().any(|(_, text)| text.contains(".say(") || text.contains(".on(")))
        {
            return true;
        }
        self.scripts_name(&["page.say", "\"page\"", "'page'"])
    }
}

/// Keeps the newest words of the game's while no page takes them.
pub(crate) fn hold(said: &mut Vec<PageSaid>, more: Vec<PageSaid>) {
    said.extend(more);
    let over = said.len().saturating_sub(WAIT);
    said.drain(..over);
}

#[cfg(all(test, feature = "protocol"))]
mod tests {
    use std::path::Path;

    use super::*;

    fn game() -> Session {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/page/game.toml");
        Session::load(&file).unwrap()
    }

    /// What a page says is an event of the next step, once, and in the recording: the run
    /// played again from it has no page and comes to the same world, and says nothing.
    #[test]
    fn what_a_page_says_is_recorded_input_and_what_the_game_says_is_told_once() {
        let mut live = game();
        live.hear_page(PlayerId(1), "\"colour\" = { \"hue\" = 2 }").unwrap();
        let wave = live.action("wave").unwrap();
        for step in 0..30 {
            live.set_input(PlayerId(0), wave, f32::from(u8::from(step == 7)));
            live.set_input(PlayerId(1), wave, f32::from(u8::from(step == 9)));
            live.step().unwrap();
        }
        // Player 1's page is not here: player 0 is shown.
        assert_eq!(live.take_page(), [("waved".to_owned(), "{\"times\":1}".to_owned())]);
        assert_eq!(live.take_page(), []);
        let said = live.game.activity.text();
        assert_eq!(
            said,
            "activity = [\n    { step = 1, event = \"page\", player = 1, name = \"colour\", said = { hue = 2 } },\n]\n"
        );
        live.show_player(PlayerId(1)).unwrap();

        // The game with that recording in place of its own.
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/page");
        let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
        let (head, rest) =
            read("game.toml").split_once("recording = [").map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap();
        let keys = rest.split_once("[input.keys]").unwrap().1;
        let of = "recording = [\n    { steps = 7 },\n    { steps = 1, wave = 1 },\n    { steps = 22 },\n    { player = 1, steps = 9 },\n    { player = 1, steps = 1, wave = 1 },\n]\n";
        let project = format!("{head}{of}{said}\n[input.keys]{keys}");
        let mut again = Session::from_files(
            Path::new("game.toml"),
            [
                ("game.toml".into(), project),
                ("lamps.toml".into(), read("lamps.toml")),
                ("talk.luau".into(), read("talk.luau")),
            ],
        )
        .unwrap();
        for _ in 0..30 {
            again.step_recorded().unwrap();
        }
        assert_eq!(again.checksum(), live.checksum());
        assert_eq!(again.take_page(), [], "a recording says nothing to a page");
    }

    /// A page's word is anyone's text: what no game can keep is refused with why, alone and
    /// at a relay's seat alike, and nothing of it reaches the game.
    #[test]
    fn a_word_that_is_none_is_refused() {
        let mut session = game();
        let deep = format!("\"a\" = {}1{}", "[".repeat(9), "]".repeat(9));
        let long = format!("\"a\" = \"{}\"", "x".repeat(MOST));
        // A build with no relay has no use for its word at all.
        let token = if cfg!(feature = "relayed") { "the connect token as text" } else { "is a relay's word" };
        for (text, why) in [
            ("", "is not one name"),
            ("a = 1\nb = 2", "is not one name"),
            ("\"\" = 1", "is not one name"),
            ("3 = 1", "is not one name"),
            ("a = {", ""),
            ("a = nan", "a number without end"),
            ("a = { b = inf }", "a number without end"),
            ("a = { \"$sound.loop\" = 1 }", "begins with $"),
            ("a = 2026-12-23", ""),
            ("\"token\" = { user = \"me\", owned = [7] }", token),
            (&deep, "more than 8 deep"),
            (&long, "at most 512"),
            (&format!("\"token\" = \"{}\"", "0".repeat(2 * MOST)), "at most 1024"),
        ] {
            let refused = session.hear_page(PlayerId(0), text).expect_err(text).to_string();
            assert!(refused.contains(why), "{text}: {refused}");
        }
        let still = game().checksum();
        assert_eq!(session.checksum(), still);
        session.step().unwrap();
        assert!(session.game.activity.text().is_empty());
        assert_eq!(read("a = 1.5").unwrap(), ("a".to_owned(), Data::Number(1.5)));
        // What `input.page` writes is read back the same.
        let said = Data::table(vec![
            (DataKey::Text("a b".into()), Data::Text("\u{7f}\"\\\n".into())),
            (DataKey::Text("n".into()), Data::Bool(true)),
        ]);
        assert_eq!(read(&written("it's", &said)).unwrap(), ("it's".to_owned(), said));
    }
}
