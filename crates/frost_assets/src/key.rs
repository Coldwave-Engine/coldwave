//! The key a cooked blob is kept under: the SHA-256 of everything that went into it.

use std::fmt;

use crate::importer::Importer;
use crate::sha256::sha256;

/// What a cooked blob is named by in the cache: 64 lowercase hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(String);

impl Key {
    /// The key of cooking `source` with `importer` for `profile` with `settings` (each
    /// `name = value`, in any order), from the blobs whose keys are `inputs`. The text
    /// hashed is written out line by line, settings sorted, so the key is the same
    /// whatever order anything was given in, on every machine.
    pub fn of(
        importer: &Importer,
        profile: &str,
        settings: &[(&str, &str)],
        source: &[u8],
        inputs: &[Key],
    ) -> Key {
        let Importer { name, version, code, .. } = importer;
        let mut text = format!("frost cook 1\nimporter {name} {version}\ncode {code}\nprofile {profile}\n");
        let mut settings = settings.to_vec();
        settings.sort();
        for (name, value) in settings {
            text += &format!("setting {name} = {value}\n");
        }
        text += &format!("source {}\n", crate::sha256::sha256_known(source));
        let mut inputs = inputs.to_vec();
        inputs.sort();
        for input in inputs {
            text += &format!("input {input}\n");
        }
        let hash = sha256(text.as_bytes());
        Key(hash.strip_prefix("sha256:").unwrap_or(&hash).to_owned())
    }

    /// The key of a blob made from `text` alone, which names everything that went into it
    /// (a bake's settings and the hash of the scene it read).
    pub fn of_text(text: &str) -> Key {
        let hash = sha256(text.as_bytes());
        Key(hash.strip_prefix("sha256:").unwrap_or(&hash).to_owned())
    }

    /// The 64 digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_moves_the_key_and_nothing_else_does() {
        let image = Importer { name: "image".into(), version: 1, code: "a", extensions: vec!["png".into()] };
        let key = |importer: &Importer, profile, settings: &[(&str, &str)], source: &[u8]| {
            Key::of(importer, profile, settings, source, &[])
        };
        let base = key(&image, "desktop", &[("filter", "nearest"), ("mips", "no")], b"pixels");
        assert_eq!(base.as_str().len(), 64);
        assert_eq!(
            base,
            key(&image, "desktop", &[("mips", "no"), ("filter", "nearest")], b"pixels"),
            "order of settings"
        );
        assert_ne!(base, key(&image, "web", &[("filter", "nearest"), ("mips", "no")], b"pixels"));
        assert_ne!(base, key(&image, "desktop", &[("filter", "linear"), ("mips", "no")], b"pixels"));
        assert_ne!(base, key(&image, "desktop", &[("filter", "nearest"), ("mips", "no")], b"pixelz"));
        let newer = Importer { version: 2, ..image.clone() };
        assert_ne!(base, key(&newer, "desktop", &[("filter", "nearest"), ("mips", "no")], b"pixels"));
        let rebuilt = Importer { code: "b", ..image.clone() };
        assert_ne!(base, key(&rebuilt, "desktop", &[("filter", "nearest"), ("mips", "no")], b"pixels"));
        let from = Key::of(&image, "desktop", &[], b"pixels", std::slice::from_ref(&base));
        assert_ne!(from, key(&image, "desktop", &[], b"pixels"), "the keys of what it was cooked from");
        // The text hashed is the engine's own record of the inputs: pinned, so a change
        // to it is seen, since it moves every key in every cache.
        assert_eq!(
            key(&image, "desktop", &[], b"").as_str(),
            "2775fa50169164cbe76a66ffe9b4d38c3133c26bdf82a39023e4d4c399f7c8c2"
        );
    }
}
