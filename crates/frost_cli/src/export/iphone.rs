//! A real iPhone: the iPhones and iPads the Mac knows (`frost devices`), an app
//! signed for one with the person's own development identity and profile, installed and
//! started there with its lines shown (`frost export ios --device --play`, `frost play
//! GAME.app`). Nothing of the person's is written or kept: the identity stays in the
//! keychain, the profiles where Xcode keeps them, and the only copy made of a profile is
//! the one iOS asks for inside the app (`embedded.mobileprovision`).
//!
//! The tools are Apple's: `xcrun devicectl` lists, installs and starts; `security` finds
//! the identities and opens a profile; `plutil` reads it; `codesign` signs. This file
//! reads what they say and decides; `iphone_run.rs` runs them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

use crate::run::RunError;

/// An iPhone or iPad the Mac knows, as `xcrun devicectl list devices` describes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Iphone {
    pub(crate) udid: String,
    pub(crate) name: String,
    pub(crate) model: String,
    /// Its model identifier (`iPhone19,2`), by which Xcode's profile of its screen is found.
    pub(crate) product: String,
    pub(crate) os: String,
    /// `usb`, `wifi`, or empty when the Mac cannot reach it now.
    pub(crate) link: &'static str,
    pub(crate) reach: Reach,
}

/// Whether an app can be put on a device now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reach {
    Ready,
    /// Paired, but not plugged in, not on this network, or locked since it was.
    Away,
    DeveloperModeOff,
    Unpaired,
}

impl Reach {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Reach::Ready => "ready",
            Reach::Away => "not reachable",
            Reach::DeveloperModeOff => "Developer Mode off",
            Reach::Unpaired => "not paired",
        }
    }

    /// What to do about a device that is not ready, as a sentence.
    /// The word `frost devices --json` gives for it.
    pub(crate) fn token(self) -> &'static str {
        match self {
            Reach::Ready => "ready",
            Reach::Away => "away",
            Reach::DeveloperModeOff => "developer_mode_off",
            Reach::Unpaired => "unpaired",
        }
    }

    pub(crate) fn fix(self, name: &str) -> String {
        match self {
            Reach::Ready => format!("{name} is ready"),
            Reach::Away => format!("{name} is paired but the Mac cannot reach it now: plug it in with a cable and unlock it (on Wi-Fi: the same network as the Mac, unlocked)"),
            Reach::DeveloperModeOff => format!("{name} has Developer Mode off: on the phone, Settings > Privacy & Security > Developer Mode, turn it on and restart when asked"),
            Reach::Unpaired => format!("{name} is not paired with this Mac: plug it in, unlock it and press Trust, or pair it once in Xcode > Window > Devices and Simulators"),
        }
    }
}

/// The physical devices in what `xcrun devicectl list devices --json-output FILE` wrote.
pub(crate) fn listed(json: &str) -> Vec<Iphone> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    let devices = value["result"]["devices"].as_array().cloned().unwrap_or_default();
    let physical = devices.into_iter().filter(|device| device["hardwareProperties"]["reality"] == "physical");
    physical
        .map(|device| {
            let (hardware, properties) = (&device["hardwareProperties"], &device["deviceProperties"]);
            let connection = &device["connectionProperties"];
            let link = match (connection["tunnelState"].as_str(), connection["transportType"].as_str()) {
                (None | Some("unavailable"), _) => "",
                (_, Some("wired")) => "usb",
                (_, _) => "wifi",
            };
            let reach = if connection["pairingState"] != "paired" {
                Reach::Unpaired
            } else if link.is_empty() {
                Reach::Away
            } else if properties["developerModeStatus"] != "enabled" {
                Reach::DeveloperModeOff
            } else {
                Reach::Ready
            };
            Iphone {
                udid: text(&hardware["udid"]),
                name: text(&properties["name"]),
                model: text(&hardware["marketingName"]),
                product: text(&hardware["productType"]),
                os: text(&properties["osVersionNumber"]),
                link,
                reach,
            }
        })
        .collect()
}

/// `frost devices`' rows of iPhones, and the line that says what to do next.
pub(crate) fn report(phones: &[Iphone]) -> String {
    if phones.is_empty() {
        return String::new();
    }
    let mut said = String::from("iPhones\n");
    for phone in phones {
        let link = if phone.link.is_empty() { "-" } else { phone.link };
        said.push_str(&format!(
            "  {} ({}, iOS {})  {link}  {}\n",
            label(phones, phone),
            phone.model,
            phone.os,
            phone.reach.word()
        ));
    }
    match phones.iter().find(|phone| phone.reach == Reach::Ready) {
        Some(phone) => said.push_str(&format!(
            "`frost export ios GAME.toml --out DIR --device --play` plays on {}.\n",
            phone.name
        )),
        None => {
            // The fix for the phone nearest to ready: one the Mac reaches before one it does not.
            let nearest = phones.iter().find(|phone| phone.reach != Reach::Away).unwrap_or(&phones[0]);
            said.push_str(&format!("{}.\n", nearest.reach.fix(&label(phones, nearest))));
        }
    }
    said
}

/// `frost devices --json`'s rows of iPhones.
pub(crate) fn rows(phones: &[Iphone]) -> Vec<serde_json::Value> {
    let row = |phone: &Iphone| {
        let link = if phone.link.is_empty() { serde_json::Value::Null } else { phone.link.into() };
        serde_json::json!({"kind": "ios", "name": phone.name, "udid": phone.udid, "model": phone.model,
            "product": phone.product, "os": phone.os, "link": link, "state": phone.reach.token()})
    };
    phones.iter().map(row).collect()
}

/// The device to play on: the one `wanted` names (by name or UDID), or the only ready one.
pub(crate) fn chosen<'a>(phones: &'a [Iphone], wanted: Option<&str>) -> Result<&'a Iphone, String> {
    if let Some(wanted) = wanted {
        let named: Vec<&Iphone> =
            phones.iter().filter(|phone| phone.udid == wanted || phone.name == wanted).collect();
        let ready: Vec<&&Iphone> = named.iter().filter(|phone| phone.reach == Reach::Ready).collect();
        if ready.len() > 1 {
            let udids: Vec<&str> = ready.iter().map(|phone| phone.udid.as_str()).collect();
            return Err(format!(
                "{} ready iPhones are named {wanted:?}: say which by its UDID with `--device UDID` ({})",
                ready.len(),
                udids.join(", ")
            ));
        }
        let found = ready.first().map(|phone| **phone).or(named.first().copied()).ok_or_else(|| {
            let names: Vec<String> = phones.iter().map(|phone| label(phones, phone)).collect();
            format!("no iPhone named {wanted:?} is known to this Mac (it knows: {})", known(&names))
        })?;
        return match found.reach {
            Reach::Ready => Ok(found),
            reach => Err(reach.fix(&found.name)),
        };
    }
    let ready: Vec<&Iphone> = phones.iter().filter(|phone| phone.reach == Reach::Ready).collect();
    match ready[..] {
        [one] => Ok(one),
        [] => match phones.iter().find(|phone| phone.reach != Reach::Away).or(phones.first()) {
            Some(phone) => Err(phone.reach.fix(&phone.name)),
            None => {
                Err("no iPhone is known to this Mac: plug one in with a cable, unlock it and press Trust"
                    .into())
            }
        },
        _ => {
            let names: Vec<String> = ready.iter().map(|phone| label(phones, phone)).collect();
            Err(format!(
                "{} iPhones are ready ({}): say which with `frost play APP --device NAME|UDID`",
                ready.len(),
                names.join(", ")
            ))
        }
    }
}

/// A phone's name, with its UDID after it when another phone has the same name.
fn label(phones: &[Iphone], phone: &Iphone) -> String {
    match phones.iter().filter(|other| other.name == phone.name).count() {
        1 => phone.name.clone(),
        _ => format!("{} [{}]", phone.name, phone.udid),
    }
}

fn known(names: &[String]) -> String {
    match names.is_empty() {
        true => "none".into(),
        false => names.join(", "),
    }
}

/// A signing identity in the keychain, by the SHA-1 of its certificate and its name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Identity {
    pub(crate) hash: String,
    pub(crate) name: String,
}

impl Identity {
    /// Whether it signs for the App Store (Apple Distribution) and not for a device.
    fn for_store(&self) -> bool {
        self.name.starts_with("Apple Distribution:") || self.name.starts_with("iPhone Distribution:")
    }
}

/// The development and distribution identities in what `security find-identity -v -p
/// codesigning` prints.
pub(crate) fn identities(text: &str) -> Vec<Identity> {
    let development = |name: &str| {
        ["Apple Development:", "iPhone Developer:", "Apple Distribution:", "iPhone Distribution:"]
            .iter()
            .any(|start| name.starts_with(start))
    };
    text.lines()
        .filter_map(|line| {
            let (_, rest) = line.trim().split_once(") ")?;
            let (hash, name) = rest.split_once(' ')?;
            let name = name.trim().trim_matches('"');
            (hash.len() == 40 && development(name))
                .then(|| Identity { hash: hash.to_owned(), name: name.to_owned() })
        })
        .collect()
}

/// A provisioning profile, as much of it as choosing and signing need.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Profile {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) team: String,
    /// Its `application-identifier`: `TEAM.ID`, or `TEAM.PREFIX*` for many apps.
    pub(crate) app_id: String,
    pub(crate) devices: Vec<String>,
    /// For every device (an enterprise profile), when it lists none.
    pub(crate) every_device: bool,
    /// When it ends, as ISO 8601 in UTC (`2027-01-31T10:00:00Z`).
    pub(crate) expires: String,
    /// The SHA-1 of each certificate it allows, in capitals, as `security` names identities.
    pub(crate) certificates: Vec<String>,
    /// Its entitlements; `get-task-allow` true is a development profile.
    pub(crate) entitlements: serde_json::Value,
}

impl Profile {
    fn development(&self) -> bool {
        self.entitlements["get-task-allow"] == true
    }

    /// Whether it may sign the app `id`; an exact id before a pattern.
    fn fits(&self, id: &str) -> Option<u8> {
        let wanted = format!("{}.{id}", self.team);
        match self.app_id.strip_suffix('*') {
            None => (self.app_id == wanted).then_some(0),
            Some(prefix) => wanted.starts_with(prefix).then_some(1),
        }
    }

    fn has(&self, udid: &str) -> bool {
        self.every_device || self.devices.iter().any(|device| device.eq_ignore_ascii_case(udid))
    }
}

/// The profile and identity to sign the app `id` with, at `now` (ISO 8601 in UTC): for
/// the device `udid` a development pair, for the App Store (`None`) a distribution pair.
/// `sign` names an identity (part of its name, or its hash) and `profile` a file, else the
/// one that fits is taken; several that fit as well are a question to the person, and none
/// a sentence that says why.
pub(crate) fn signer<'a>(
    profiles: &'a [Profile],
    identities: &'a [Identity],
    wanted: (Option<&str>, Option<&Path>),
    id: &str,
    udid: Option<&str>,
    now: &str,
) -> Result<(&'a Profile, &'a Identity), String> {
    let (sign, file) = wanted;
    let store = udid.is_none();
    let named =
        |identity: &&Identity| sign.is_none_or(|sign| identity.hash == sign || identity.name.contains(sign));
    let usable: Vec<&Identity> =
        identities.iter().filter(|identity| identity.for_store() == store).filter(named).collect();
    if usable.is_empty() {
        let kind = if store { "distribution" } else { "development" };
        return Err(match sign {
            Some(sign) => format!("no {kind} identity in the keychain is named {sign:?}: `security find-identity -v -p codesigning` lists them"),
            None if store => "the keychain has no Apple Distribution identity to sign with: in Xcode > Settings > Accounts, Manage Certificates > + > Apple Distribution (needs the Apple Developer Program)".into(),
            None => "the keychain has no Apple Development identity to sign with: in Xcode > Settings > Accounts, add your Apple ID, then Manage Certificates > + > Apple Development".into(),
        });
    }
    let considered: Vec<&Profile> =
        profiles.iter().filter(|profile| file.is_none_or(|file| profile.path == file)).collect();
    if let Some(file) = file.filter(|_| considered.is_empty()) {
        return Err(format!("{} is not a provisioning profile that could be read", slashed(file)));
    }
    let for_app: Vec<&Profile> =
        considered.iter().copied().filter(|profile| profile.fits(id).is_some()).collect();
    let why_not = |profile: &Profile| {
        if !store && !profile.development() {
            Some("it is not for development")
        } else if store && profile.development() {
            Some("it is for development, and the App Store takes a distribution profile")
        } else if profile.expires.as_str() <= now {
            Some("it has expired")
        } else if udid.is_some_and(|udid| !profile.has(udid)) {
            Some("it does not list this device")
        } else if store && (profile.every_device || !profile.devices.is_empty()) {
            Some("it lists devices (ad hoc or enterprise), and the App Store takes one that lists none")
        } else if !profile
            .certificates
            .iter()
            .any(|hash| usable.iter().any(|identity| &identity.hash == hash))
        {
            Some("its certificates are none of the keychain's identities")
        } else {
            None
        }
    };
    let fitting: Vec<&Profile> =
        for_app.iter().copied().filter(|profile| why_not(profile).is_none()).collect();
    let best = fitting.iter().filter_map(|profile| profile.fits(id)).min();
    let best: Vec<&Profile> = fitting.into_iter().filter(|profile| profile.fits(id) == best).collect();
    match best[..] {
        [profile] => {
            let identity = usable.iter().find(|identity| profile.certificates.contains(&identity.hash));
            Ok((profile, identity.copied().unwrap_or(usable[0])))
        }
        [] => Err(match for_app.first() {
            None => format!("no provisioning profile fits the app's id {id}: let Xcode make one (a project with this bundle id, Signing & Capabilities, your team), or name the file with `--profile`"),
            Some(profile) => format!(
                "the profile {:?} fits the app's id {id} but cannot sign it: {}{}",
                profile.name,
                why_not(profile).unwrap_or_default(),
                match store {
                    true => " (an App Store profile is made in your Apple Developer account, Profiles > +)",
                    false => " (Xcode makes a new one when the device is added to your team)",
                }
            ),
        }),
        _ => {
            let names: Vec<String> = best.iter().map(|profile| format!("{:?}", profile.name)).collect();
            Err(format!(
                "{} profiles fit the app's id {id} ({}): say which with `--profile FILE`",
                best.len(),
                names.join(", ")
            ))
        }
    }
}

/// The app's entitlements, from its profile's with its own id in place of a pattern.
pub(crate) fn entitlements(profile: &Profile, id: &str) -> serde_json::Value {
    let mut entitlements = profile.entitlements.clone();
    entitlements["application-identifier"] = format!("{}.{id}", profile.team).into();
    entitlements
}

/// `codesign`'s arguments for `target`, with entitlements for the app itself and none for a
/// framework inside it.
pub(crate) fn codesign_args(hash: &str, entitlements: Option<&Path>, target: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["--force", "--sign", hash, "--timestamp=none"].map(OsString::from).into();
    if let Some(entitlements) = entitlements {
        args.extend(["--generate-entitlement-der".into(), "--entitlements".into(), entitlements.into()]);
    }
    args.push(target.into());
    args
}

/// The bytes of a base64 text, as `plutil` prints a profile's data; `None` when it is not.
pub(crate) fn unbased(text: &str) -> Option<Vec<u8>> {
    let value = |letter: u8| match letter {
        b'A'..=b'Z' => Some(letter - b'A'),
        b'a'..=b'z' => Some(letter - b'a' + 26),
        b'0'..=b'9' => Some(letter - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let letters: Vec<u8> =
        text.bytes().filter(|letter| !letter.is_ascii_whitespace() && *letter != b'=').collect();
    let mut bytes = Vec::with_capacity(letters.len() * 3 / 4);
    for chunk in letters.chunks(4) {
        let mut word = 0u32;
        for (at, letter) in chunk.iter().enumerate() {
            word |= u32::from(value(*letter)?) << (18 - 6 * at);
        }
        bytes.extend(&word.to_be_bytes()[1..chunk.len()]);
    }
    Some(bytes)
}

/// Now, as ISO 8601 in UTC, which a profile's `ExpirationDate` is compared with.
pub(crate) fn now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);
    iso(seconds)
}

/// The moment `seconds` after 1970 as ISO 8601 in UTC (Howard Hinnant's civil date).
pub(crate) fn iso(seconds: u64) -> String {
    let (days, of_day) = ((seconds / 86_400) as i64, seconds % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (of_day / 3600, of_day / 60 % 60, of_day % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[path = "iphone_run.rs"]
mod run;
pub(crate) use run::{app, iphones, play, sign, Tools};

#[path = "ipa.rs"]
pub(crate) mod ipa;

#[cfg(test)]
#[path = "iphone_tests.rs"]
mod tests;
