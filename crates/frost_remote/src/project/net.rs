//! The `[net]` table of a project file: how the game is played over a network by
//! rollback (`docs/multiplayer.md`). How many players there are is `[input] players`.

use super::{find, Item, Project, ProjectError, Reader};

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
}

impl Default for Netted {
    fn default() -> Self {
        Self { delay: 2, window: 8, sync_every: 30, wait_ms: 10_000 }
    }
}

impl Reader<'_> {
    /// Reads the `[net]` table into `project`.
    pub(super) fn net(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let net = self.table("net", item)?;
        project.netted = true;
        self.only(net, "net.", &super::keys::names(super::keys::NET))?;
        if let Some(item) = find(net, "wait_ms") {
            project.net.wait_ms =
                self.whole("net.wait_ms", item, 1000, 60_000, "milliseconds to wait for a silent player")?;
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
        assert_eq!(net(""), Ok(Netted { delay: 2, window: 8, sync_every: 30, wait_ms: 10_000 }));
        assert_eq!(
            net("[net]\ndelay = 0\nwindow = 16\nsync_every = 1\nwait_ms = 3000\n"),
            Ok(Netted { delay: 0, window: 16, sync_every: 1, wait_ms: 3000 })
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
        let nowhere = parse("scene = \"a.toml\"\n[net]\naddress = \"here\"\n").unwrap_err();
        assert!(nowhere.to_string().contains("not an address"), "{nowhere}");
    }
}
