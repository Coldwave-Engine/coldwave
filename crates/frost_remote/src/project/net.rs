//! The `[net]` table of a project file: how the game is played over a network by
//! rollback (`docs/multiplayer.md`). How many players there are is `[input] players`.

use super::{find, Item, Project, ProjectError, Reader, Table};

/// What a project sets about playing over a network: the `[net]` table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "net"), allow(dead_code))]
pub(crate) struct Netted {
    /// Steps between a player's input and the step it is for.
    pub(crate) delay: u64,
    /// The most steps played ahead of the confirmed one, and so rolled back.
    pub(crate) window: u64,
    /// Steps between two exchanges of the world's checksum.
    pub(crate) sync_every: u64,
    /// Milliseconds the game waits for a silent player before the others drop it (in a
    /// window and a shipped player; `net.run` takes its own `timeout_ms`).
    pub(crate) wait_ms: u64,
    /// Milliseconds a relay waits for a player's input that the others have given, before it
    /// rules that they held what they held last.
    pub(crate) late_ms: u16,
}

impl Default for Netted {
    fn default() -> Self {
        Self { delay: 2, window: 8, sync_every: 30, wait_ms: 10_000, late_ms: 100 }
    }
}

impl Reader<'_> {
    /// Reads what a game played online says at the top of the file: a relay needs the
    /// game's `id`, and an export writes what it was made from.
    pub(super) fn online(&self, root: Table<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        if let (true, None, Some(item)) = (project.net_relay.is_some(), &project.id, find(root, "net")) {
            return Err(ProjectError::BadValue {
                path: "net.relay".to_owned(),
                problem: "needs the game's `id` at the top of the file, like id = \"com.example.duel\": a relay tells one game's rooms from another's by it.".to_owned(),
                line: self.line(item.span().start),
            });
        }
        if let Some(item) = find(root, "made_from") {
            let hash = u64::from_str_radix(&self.string("made_from", item)?, 16);
            project.made_from = Some(hash.map_err(|_| ProjectError::BadValue {
                path: "made_from".to_owned(),
                problem: "is written by `frost export` alone: take it out.".to_owned(),
                line: self.line(item.span().start),
            })?);
        }
        Ok(())
    }

    /// Reads the `[net]` table into `project`.
    pub(super) fn net(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let net = self.table("net", item)?;
        project.netted = true;
        self.only(net, "net.", &super::keys::names(super::keys::NET))?;
        if let Some(item) = find(net, "wait_ms") {
            project.net.wait_ms =
                self.whole("net.wait_ms", item, 1000, 60_000, "milliseconds to wait for a silent player")?;
        }
        if let Some(item) = find(net, "late_ms") {
            let waits = "milliseconds a relay waits for a late input";
            project.net.late_ms = self.whole("net.late_ms", item, 20, 10_000, waits)? as u16;
        }
        if let Some(item) = find(net, "begin_with") {
            project.net_begin_with =
                Some(self.whole("net.begin_with", item, 1, 8, "players to begin with")? as u8);
        }
        if let Some(item) = find(net, "start") {
            project.net_start = Some(self.string("net.start", item)?);
        }
        if let Some(item) = find(net, "address") {
            let address = self.string("net.address", item)?;
            if address.parse::<std::net::SocketAddr>().is_err() {
                return Err(ProjectError::BadValue {
                    path: "net.address".to_owned(),
                    problem: format!(
                        "is \"{address}\", which is not an address: write IP:PORT, as \"127.0.0.1:7170\"."
                    ),
                    line: self.line(item.span().start),
                });
            }
            project.net_address = Some(address);
        }
        let text = |key: &str| {
            let item = find(net, key);
            item.map(|item| Ok((self.string(&format!("net.{key}"), item)?, item.span().start))).transpose()
        };
        let bad = |key: &str, problem: String, at: usize| ProjectError::BadValue {
            path: format!("net.{key}"),
            problem,
            line: self.line(at),
        };
        match (text("relay")?, text("relay_key")?) {
            (Some((relay, at)), Some((key, key_at))) => {
                #[cfg(feature = "relayed")]
                crate::net::relay::Relay::read(&relay, &key).map_err(|(of_key, problem)| match of_key {
                    true => bad("relay_key", problem, key_at),
                    false => bad("relay", problem, at),
                })?;
                if project.net_address.is_some() {
                    return Err(bad(
                        "relay",
                        "and `net.address` are two ways to play together: keep one. With a relay `net.host()` makes a room and `net.join(CODE)` takes a seat in it.".to_owned(),
                        at.max(key_at),
                    ));
                }
                project.net_relay = Some((relay, key));
            }
            (Some((_, at)), None) => {
                return Err(bad(
                    "relay",
                    "needs `relay_key` beside it, the relay's public key, which `frost relay --public-key` prints: players then know they speak to that relay.".to_owned(),
                    at,
                ))
            }
            (None, Some((_, at))) => {
                return Err(bad("relay_key", "needs `relay` beside it: the relay's address, wss://HOST.".to_owned(), at))
            }
            (None, None) => {}
        }
        if let Some(item) = find(net, "delay") {
            project.net.delay = self.whole("net.delay", item, 0, 8, "steps of input delay")?;
        }
        if let Some(item) = find(net, "window") {
            project.net.window = self.whole("net.window", item, 1, 16, "steps of rollback")?;
        }
        if let Some(item) = find(net, "sync_every") {
            project.net.sync_every = self.whole("net.sync_every", item, 1, 600, "steps between checksums")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::Netted;

    #[test]
    fn a_net_table_sets_the_delay_the_window_and_the_checksums_and_refuses_the_rest() {
        let net =
            |text: &str| parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap().net);
        assert_eq!(
            net(""),
            Ok(Netted { delay: 2, window: 8, sync_every: 30, wait_ms: 10_000, late_ms: 100 })
        );
        assert_eq!(
            net("[net]\ndelay = 0\nwindow = 16\nsync_every = 1\nwait_ms = 3000\nlate_ms = 60\n"),
            Ok(Netted { delay: 0, window: 16, sync_every: 1, wait_ms: 3000, late_ms: 60 })
        );
        let wide = net("[net]\nwindow = 17\n").unwrap_err();
        assert!(wide.to_string().contains("net.window"), "{wide}");
        assert_eq!(wide.line(), Some(3));
        assert!(net("[net]\nplayers = 4\n").is_err(), "an unknown key is refused by name");
        let menu =
            parse("scene = \"menu.toml\"\n[net]\nstart = \"court.toml\"\naddress = \"127.0.0.1:7170\"\n")
                .unwrap()
                .unwrap();
        assert_eq!(
            (menu.net_start.as_deref(), menu.net_address.as_deref()),
            (Some("court.toml"), Some("127.0.0.1:7170"))
        );
        let alone = parse("scene = \"a.toml\"\n[net]\nbegin_with = 1\n").unwrap().unwrap();
        assert_eq!(alone.net_begin_with, Some(1));
        assert!(parse("scene = \"a.toml\"\n[net]\nbegin_with = 9\n").is_err());
        let relayed = |text: &str| parse(&format!("id = \"a.b\"\nscene = \"a.toml\"\n[net]\n{text}"));
        let key = "ab".repeat(32);
        let named = format!("relay = \"wss://relay.example.com\"\nrelay_key = \"{key}\"\n");
        let relay = relayed(&named).unwrap().unwrap().net_relay;
        assert_eq!(relay, Some(("wss://relay.example.com".to_owned(), key)));
        for (text, says, line) in [
            ("relay = \"wss://relay.example.com\"", "needs `relay_key`", 4),
            ("relay_key = \"ab\"", "needs `relay` beside it", 4),
            // A program that plays through no relay does not read its address.
            #[cfg(feature = "relayed")]
            ("relay = \"https://a.b\"\nrelay_key = \"ab\"", "write wss://HOST", 4),
            #[cfg(feature = "relayed")]
            ("relay = \"wss://a.b\"\nrelay_key = \"ab\"", "64 hex digits", 5),
            (&format!("address = \"127.0.0.1:7170\"\n{named}"), "keep one", 6),
        ] {
            let error = relayed(text).unwrap_err();
            assert!(error.to_string().contains(says), "{text}: {error}");
            assert_eq!(error.line(), Some(line), "{text}");
        }
        let unnamed = parse(&format!("scene = \"a.toml\"\n[net]\n{named}")).unwrap_err();
        assert!(unnamed.to_string().contains("needs the game's `id`"), "{unnamed}");
        let nowhere = parse("scene = \"a.toml\"\n[net]\naddress = \"here\"\n").unwrap_err();
        assert!(nowhere.to_string().contains("not an address"), "{nowhere}");
    }
}
