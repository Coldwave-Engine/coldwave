//! What an Android phone backs up of a game, and brings to a new phone: its saves,
//! and nothing else, or nothing at all when the project says `[export] backup = false`.
//!
//! The player keeps a game's saves under `.local/share` in the app's own folder (the
//! `file` domain: `frost_platform`'s `saves.rs`), and its pictures and nothing of the game
//! elsewhere there. A phone up to Android 11 reads `fullBackupContent`; from Android 12
//! `dataExtractionRules`, which also rules the cable or Wi-Fi move to a new phone that
//! `allowBackup="false"` alone does not stop. Left unsaid, Android backs up every file of
//! the app, up to 25 MB.
//!
//! An iPhone backs up `Library/Application Support`, where the saves are, to iCloud or the
//! computer; leaving them out there is a call into the system this engine does not make
//! yet, so `backup = false` is Android's alone (`docs/export.md`, Saves and backup).

/// The manifest's attributes for `backup`, and the files of `res/xml` they name.
pub(super) fn rules(backup: bool) -> (&'static str, [(&'static str, &'static str); 2]) {
    if backup {
        (
            r#"android:allowBackup="true" android:fullBackupContent="@xml/backup_rules" android:dataExtractionRules="@xml/data_extraction_rules""#,
            [("backup_rules.xml", SAVES_OLD), ("data_extraction_rules.xml", SAVES)],
        )
    } else {
        (
            r#"android:allowBackup="false" android:fullBackupContent="@xml/backup_rules" android:dataExtractionRules="@xml/data_extraction_rules""#,
            [("backup_rules.xml", NOTHING_OLD), ("data_extraction_rules.xml", NOTHING)],
        )
    }
}

const SAVES_OLD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<full-backup-content>
  <include domain="file" path=".local/share/"/>
</full-backup-content>
"#;

const SAVES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<data-extraction-rules>
  <cloud-backup>
    <include domain="file" path=".local/share/"/>
  </cloud-backup>
  <device-transfer>
    <include domain="file" path=".local/share/"/>
  </device-transfer>
</data-extraction-rules>
"#;

const NOTHING_OLD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<full-backup-content>
  <exclude domain="root" path="."/>
  <exclude domain="file" path="."/>
  <exclude domain="database" path="."/>
  <exclude domain="sharedpref" path="."/>
  <exclude domain="external" path="."/>
</full-backup-content>
"#;

const NOTHING: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<data-extraction-rules>
  <cloud-backup>
    <exclude domain="root" path="."/>
    <exclude domain="file" path="."/>
    <exclude domain="database" path="."/>
    <exclude domain="sharedpref" path="."/>
    <exclude domain="external" path="."/>
  </cloud-backup>
  <device-transfer>
    <exclude domain="root" path="."/>
    <exclude domain="file" path="."/>
    <exclude domain="database" path="."/>
    <exclude domain="sharedpref" path="."/>
    <exclude domain="external" path="."/>
  </device-transfer>
</data-extraction-rules>
"#;
