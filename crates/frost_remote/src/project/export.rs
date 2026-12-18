//! The `[export]` table of a project file: what `frost export` writes beside the game.
//! And `[ios]` and `[android]`: what only an iOS app says, and the key an Android store
//! package is signed with.

use super::{find, Item, Project, ProjectError, Reader, Table};

/// What the stores are told of the app: `[export] version` (like "1.2.0") and `build` (1 when left out),
/// `[ios] local_network`, `[android] keystore` and `key`, the release key by its file and alias (its password
/// is never in the project); and what else `[export]` says an export carries.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stores {
    pub(crate) version: Option<String>,
    pub(crate) build: u32,
    pub(crate) local_network: Option<String>,
    pub(crate) ios_icon: Option<String>,
    pub(crate) icon_background: Option<u32>,
    pub(crate) keystore: Option<String>,
    pub(crate) key: Option<String>,
    pub(crate) backup: bool,
    /// `[export] files = "loose"`: the game's files as they are, not sealed in one pack (`"pack"`).
    pub(crate) loose: bool,
    #[cfg(feature = "timings")]
    pub(crate) timings: Option<crate::timings::Timings>,
}

impl Default for Stores {
    fn default() -> Self {
        Stores {
            version: None,
            build: 1,
            local_network: None,
            ios_icon: None,
            icon_background: None,
            keystore: None,
            key: None,
            backup: true,
            loose: false,
            #[cfg(feature = "timings")]
            timings: None,
        }
    }
}

impl Reader<'_> {
    /// Reads the `[export]` table into `project`. `credits` is "file" (the default:
    /// `credits.txt` from the files' source notes, and the notes left out of the game) or
    /// "full" (the notes and the services' terms copied too, each beside its file).
    /// And `[ios] local_network`, the sentence iOS shows when the game first reaches
    /// another device on the network (`NSLocalNetworkUsageDescription`), and `[ios] icon`,
    /// an Icon Composer `.icon` the iPhone shows in place of `[export] icon`.
    pub(super) fn export(&self, root: Table<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        if let Some(item) = find(root, "ios") {
            let ios = self.table("ios", item)?;
            self.only(ios, "ios.", &super::keys::names(super::keys::IOS))?;
            if let Some(item) = find(ios, "local_network") {
                project.stores.local_network = Some(self.string("ios.local_network", item)?);
            }
            if let Some(item) = find(ios, "icon") {
                let icon = self.string("ios.icon", item)?;
                if !icon.to_ascii_lowercase().trim_end_matches('/').ends_with(".icon") {
                    return Err(ProjectError::BadValue {
                        path: "ios.icon".to_owned(),
                        problem: format!("is \"{icon}\", but must be the folder Icon Composer saves, its name ending in .icon: like \"art/AppIcon.icon\". A PNG is `[export] icon`."),
                        line: self.line(item.span().start),
                    });
                }
                project.stores.ios_icon = Some(icon);
            }
        }
        if let Some(item) = find(root, "android") {
            let android = self.table("android", item)?;
            self.only(android, "android.", &super::keys::names(super::keys::ANDROID))?;
            let keystore =
                find(android, "keystore").map(|item| self.string("android.keystore", item)).transpose()?;
            let key = find(android, "key").map(|item| self.string("android.key", item)).transpose()?;
            if keystore.is_some() != key.is_some() {
                return Err(ProjectError::BadValue {
                    path: "android".to_owned(),
                    problem: "names a release key by its keystore and its alias, both: `keystore = \"../keys/release.keystore\"` and `key = \"release\"`.".to_owned(),
                    line: self.line(item.span().start),
                });
            }
            (project.stores.keystore, project.stores.key) = (keystore, key);
        }
        let Some(item) = find(root, "export") else { return Ok(()) };
        let export = self.table("export", item)?;
        self.only(export, "export.", &super::keys::names(super::keys::EXPORT))?;
        if let Some(item) = find(export, "icon") {
            let icon = self.string("export.icon", item)?;
            if !icon.to_ascii_lowercase().ends_with(".png") {
                return Err(ProjectError::BadValue {
                    path: "export.icon".to_owned(),
                    problem: format!("is \"{icon}\", but must be a PNG file, square, 1024 pixels a side for a store: like \"art/icon.png\"."),
                    line: self.line(item.span().start),
                });
            }
            project.icon = Some(icon);
        }
        if let Some(item) = find(export, "icon_background") {
            let colour = self.whole("export.icon_background", item, 0, 0xff_ffff, "a colour (0xRRGGBB)")?;
            project.stores.icon_background = Some(colour as u32);
        }
        if let Some(item) = find(export, "version") {
            let version = self.string("export.version", item)?;
            let parts: Vec<&str> = version.split('.').collect();
            let number =
                |part: &&str| !part.is_empty() && part.len() <= 9 && part.bytes().all(|b| b.is_ascii_digit());
            if parts.len() > 3 || !parts.iter().all(number) {
                return Err(ProjectError::BadValue {
                    path: "export.version".to_owned(),
                    problem: format!("is \"{version}\", but must be one to three whole numbers with dots between, as both stores take: like \"1.2.0\"."),
                    line: self.line(item.span().start),
                });
            }
            project.stores.version = Some(version);
        }
        if let Some(item) = find(export, "build") {
            // Google Play's largest `versionCode`; App Store Connect takes as large.
            const MOST: i64 = 2_100_000_000;
            project.stores.build = match item.get_ref() {
                toml::de::DeValue::Integer(number) => {
                    number.as_str().parse::<i64>().ok().filter(|number| (1..=MOST).contains(number))
                }
                _ => None,
            }
            .map(|number| number as u32)
            .ok_or_else(|| ProjectError::BadValue {
                path: "export.build".to_owned(),
                problem: format!("must be a whole number from 1 to {MOST}: the build number, which each upload to a store must raise."),
                line: self.line(item.span().start),
            })?;
        }
        if let Some(item) = find(export, "backup") {
            let what =
                "true or false: whether a phone backs the game's saves up and brings them to a new phone";
            project.stores.backup =
                item.get_ref().as_bool().ok_or_else(|| self.wrong("export.backup", what, item))?;
        }
        if let Some(item) = find(export, "files") {
            project.stores.loose = match self.string("export.files", item)?.as_str() {
                "pack" => false,
                "loose" => true,
                other => {
                    return Err(ProjectError::BadValue {
                        path: "export.files".to_owned(),
                        problem: format!(
                            "is \"{other}\", but must be \"pack\" (the game sealed in one file, game.pack: the default) or \"loose\" (its files as they are, for a game that is to be read or modded)."
                        ),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        if let Some(item) = find(export, "credits") {
            project.credits_full = match self.string("export.credits", item)?.as_str() {
                "file" => false,
                "full" => true,
                other => {
                    return Err(ProjectError::BadValue {
                        path: "export.credits".to_owned(),
                        problem: format!(
                            "is \"{other}\", but must be \"file\" (credits.txt only) or \"full\" (credits.txt, and each file's source note and terms beside it)."
                        ),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        #[cfg(feature = "timings")]
        if let Some(item) = find(export, "timings") {
            let what = "true, false, or the line naming the build: whether its window shows its frame times";
            project.stores.timings = match (item.get_ref().as_bool(), item.get_ref().as_str()) {
                (Some(on), _) => on.then(|| crate::timings::Timings::new("")),
                (_, Some(line)) => Some(crate::timings::Timings::new(line)),
                _ => return Err(self.wrong("export.timings", what, item)),
            };
        }
        Ok(())
    }
}

impl Reader<'_> {
    /// `fatal`: the scene a shipped player shows when a script's step fails. It is one of
    /// the game's scenes, so it is loaded, checked and exported with them.
    pub(super) fn fatal(
        &self,
        item: Option<Item<'_, '_>>,
        project: &mut Project,
    ) -> Result<(), ProjectError> {
        let Some(item) = item else { return Ok(()) };
        let fatal = self.string("fatal", item)?;
        if fatal != project.scene && !project.scenes.contains(&fatal) {
            project.scenes.push(fatal.clone());
        }
        project.fatal = Some(fatal);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;

    #[test]
    fn credits_are_a_file_unless_the_project_asks_for_everything() {
        let full = |text: &str| {
            parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap().credits_full)
        };
        assert_eq!(full(""), Ok(false));
        assert_eq!(full("[export]\ncredits = \"file\"\n"), Ok(false));
        assert_eq!(full("[export]\ncredits = \"full\"\n"), Ok(true));
        let wrong = full("[export]\ncredits = \"all\"\n").unwrap_err();
        assert_eq!(wrong.line(), Some(3), "{wrong}");
        assert!(wrong.to_string().contains("export.credits"), "{wrong}");
        assert!(full("[export]\nnotes = true\n").is_err(), "an unknown key is refused by name");
    }

    #[test]
    fn an_export_is_one_sealed_pack_unless_the_project_asks_for_loose_files() {
        let loose = |text: &str| {
            parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap().stores.loose)
        };
        assert_eq!(loose(""), Ok(false));
        assert_eq!(loose("[export]\nfiles = \"pack\"\n"), Ok(false));
        assert_eq!(loose("[export]\nfiles = \"loose\"\n"), Ok(true));
        let wrong = loose("[export]\nfiles = \"zip\"\n").unwrap_err();
        assert_eq!(wrong.line(), Some(3), "{wrong}");
        assert!(wrong.to_string().contains("export.files") && wrong.to_string().contains("loose"), "{wrong}");
    }

    #[test]
    fn an_android_release_key_is_named_by_its_file_and_alias_both() {
        let read = |text: &str| parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap());
        let said = read("[android]\nkeystore = \"../keys/r.keystore\"\nkey = \"release\"\n").unwrap();
        assert_eq!(said.stores.keystore.as_deref(), Some("../keys/r.keystore"));
        assert_eq!(said.stores.key.as_deref(), Some("release"));
        let half = read("[android]\nkeystore = \"r.keystore\"\n").unwrap_err().to_string();
        assert!(half.contains("both"), "{half}");
        let password = read("[android]\npassword = \"x\"\n").unwrap_err().to_string();
        assert!(password.contains("android.password"), "a password is no key of the project: {password}");
    }

    #[test]
    fn an_ios_app_says_why_it_reaches_the_local_network() {
        let read = |text: &str| parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap());
        let said = read("[ios]\nlocal_network = \"Find a friend's phone to duel.\"\n").unwrap();
        assert_eq!(said.stores.local_network.as_deref(), Some("Find a friend's phone to duel."));
        assert_eq!(read("").unwrap().stores.local_network, None);
        assert_eq!(
            read("[export]\nicon_background = 0x123456\n").unwrap().stores.icon_background,
            Some(0x12_3456)
        );
        let layered = read("[ios]\nicon = \"art/AppIcon.icon\"\n").unwrap();
        assert_eq!(layered.stores.ios_icon.as_deref(), Some("art/AppIcon.icon"));
        let png = read("[ios]\nicon = \"art/icon.png\"\n").unwrap_err().to_string();
        assert!(png.contains("Icon Composer") && png.contains("[export] icon"), "{png}");
        assert!(read("[ios]\nbonjour = true\n").is_err(), "an unknown key is refused by name");
    }

    #[test]
    fn a_version_is_up_to_three_whole_numbers() {
        let read = |text: &str| {
            parse(&format!("scene = \"a.toml\"\n[export]\n{text}")).map(|project| project.unwrap())
        };
        assert_eq!(read("version = \"1.2.0\"\n").unwrap().stores.version.as_deref(), Some("1.2.0"));
        assert_eq!(read("version = \"3\"\n").unwrap().stores.version.as_deref(), Some("3"));
        assert_eq!(read("").unwrap().stores.version, None);
        assert_eq!(read("build = 7\n").unwrap().stores.build, 7);
        assert_eq!(read("").unwrap().stores.build, 1, "left out, the first build");
        for wrong in ["0", "-3", "\"7\"", "2100000001", "1.5"] {
            let said = read(&format!("build = {wrong}\n")).unwrap_err().to_string();
            assert!(said.contains("export.build"), "{wrong}: {said}");
        }
        for wrong in ["1.2.0.4", "1.2-beta", "v1", "1..2", ""] {
            let said = read(&format!("version = \"{wrong}\"\n")).unwrap_err().to_string();
            assert!(said.contains("export.version") && said.contains("1.2.0"), "{wrong}: {said}");
        }
    }

    #[test]
    fn a_phone_s_icon_is_a_png_file_and_its_way_up_is_landscape_or_portrait() {
        let read = |text: &str| parse(&format!("scene = \"a.toml\"\n{text}")).map(|project| project.unwrap());
        assert_eq!(
            read("[export]\nicon = \"art/icon.png\"\n").unwrap().icon.as_deref(),
            Some("art/icon.png")
        );
        let jpeg = read("[export]\nicon = \"art/icon.jpg\"\n").unwrap_err();
        assert!(jpeg.to_string().contains("export.icon") && jpeg.to_string().contains("PNG"), "{jpeg}");
        assert_eq!(read("[window]\norientation = \"portrait\"\n").unwrap().landscape, Some(false));
        assert_eq!(read("[window]\norientation = \"landscape\"\n").unwrap().landscape, Some(true));
        assert_eq!(read("").unwrap().landscape, None, "left out: the frame's shape says");
        let any = read("[window]\norientation = \"any\"\n").unwrap();
        assert_eq!((any.landscape, any.any_way), (None, true), "whichever way it is turned");
        let sideways = read("[window]\norientation = \"sideways\"\n").unwrap_err();
        assert!(sideways.to_string().contains("window.orientation"), "{sideways}");
    }
}
