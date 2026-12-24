use super::*;

/// A device as `devicectl list devices --json-output` writes one; every value made up.
fn device(
    name: &str,
    udid: &str,
    tunnel: &str,
    transport: Option<&str>,
    paired: &str,
    developer: &str,
) -> String {
    let transport = transport.map(|kind| format!(r#","transportType":"{kind}""#)).unwrap_or_default();
    format!(
        r#"{{"connectionProperties":{{"pairingState":"{paired}","tunnelState":"{tunnel}"{transport}}},
        "deviceProperties":{{"name":"{name}","osVersionNumber":"27.0.1","developerModeStatus":"{developer}"}},
        "hardwareProperties":{{"reality":"physical","marketingName":"iPhone 17 Pro","udid":"{udid}"}},
        "identifier":"0"}}"#
    )
}

fn listing(devices: &[String]) -> String {
    let simulated = r#"{"hardwareProperties":{"reality":"simulated","udid":"SIM"},"deviceProperties":{"name":"iPhone Air"},"connectionProperties":{}}"#;
    let all: Vec<&str> = devices.iter().map(String::as_str).chain([simulated]).collect();
    format!(r#"{{"info":{{}},"result":{{"devices":[{}]}}}}"#, all.join(","))
}

#[test]
fn the_device_list_is_read_with_how_each_is_reached() {
    let phones = listed(&listing(&[
        device("Ada's iPhone", "0001", "connected", Some("wired"), "paired", "enabled"),
        device("Wi-Fi phone", "0002", "disconnected", Some("localNetwork"), "paired", "enabled"),
        device("Away", "0003", "unavailable", None, "paired", "enabled"),
        device("No dev mode", "0004", "connected", Some("wired"), "paired", "disabled"),
        device("Stranger", "0005", "connected", Some("wired"), "unpaired", "enabled"),
    ]));
    let seen: Vec<(&str, &str, Reach)> =
        phones.iter().map(|phone| (phone.name.as_str(), phone.link, phone.reach)).collect();
    assert_eq!(
        seen,
        [
            ("Ada's iPhone", "usb", Reach::Ready),
            ("Wi-Fi phone", "wifi", Reach::Ready),
            ("Away", "", Reach::Away),
            ("No dev mode", "usb", Reach::DeveloperModeOff),
            ("Stranger", "usb", Reach::Unpaired),
        ],
        "a simulator is never listed"
    );
    assert_eq!(
        (phones[0].model.as_str(), phones[0].os.as_str(), phones[0].udid.as_str()),
        ("iPhone 17 Pro", "27.0.1", "0001")
    );
    assert!(listed("not json").is_empty());
    let said = report(&phones);
    assert!(said.starts_with("iPhones\n  Ada's iPhone (iPhone 17 Pro, iOS 27.0.1)  usb  ready\n"), "{said}");
    assert!(said.contains("  Away (iPhone 17 Pro, iOS 27.0.1)  -  not reachable\n"), "{said}");
    assert!(
        said.ends_with("`frost export ios GAME.toml --out DIR --device --play` plays on Ada's iPhone.\n"),
        "{said}"
    );
    assert_eq!(report(&[]), "");
}

#[test]
fn the_device_is_the_one_named_or_the_only_ready_one_and_a_refusal_says_the_fix() {
    let phones = listed(&listing(&[
        device("Ada", "0001", "connected", Some("wired"), "paired", "enabled"),
        device("Away", "0003", "unavailable", None, "paired", "enabled"),
        device("Off", "0004", "connected", Some("wired"), "paired", "disabled"),
    ]));
    assert_eq!(chosen(&phones, None).unwrap().name, "Ada");
    assert_eq!(chosen(&phones, Some("0001")).unwrap().name, "Ada");
    assert!(chosen(&phones, Some("Away")).unwrap_err().contains("plug it in with a cable and unlock it"));
    assert!(chosen(&phones, Some("Off"))
        .unwrap_err()
        .contains("Settings > Privacy & Security > Developer Mode"));
    assert!(chosen(&phones, Some("Bob")).unwrap_err().contains("it knows: Ada, Away, Off"));
    assert!(chosen(&[], None).unwrap_err().contains("no iPhone is known to this Mac"));
    let two = listed(&listing(&[
        device("Ada", "0001", "connected", Some("wired"), "paired", "enabled"),
        device("Bea", "0002", "connected", Some("wired"), "paired", "enabled"),
    ]));
    assert!(chosen(&two, None)
        .unwrap_err()
        .contains("2 iPhones are ready (Ada, Bea): say which with `frost play APP --device NAME|UDID`"));
    // Two phones of one name: the ready one, or its UDID asked for.
    let twins = listed(&listing(&[
        device("Ada", "0001", "unavailable", None, "paired", "enabled"),
        device("Ada", "0002", "connected", Some("wired"), "paired", "enabled"),
    ]));
    assert_eq!(chosen(&twins, Some("Ada")).unwrap().udid, "0002");
    // None ready: the fix is the plugged-in phone's, not the one away.
    let near = listed(&listing(&[
        device("Ada", "0001", "unavailable", None, "paired", "enabled"),
        device("Ada", "0002", "disconnected", Some("wired"), "paired", "disabled"),
    ]));
    assert!(report(&near).ends_with("Ada [0002] has Developer Mode off: on the phone, Settings > Privacy & Security > Developer Mode, turn it on and restart when asked.\n"), "{}", report(&near));
    assert!(chosen(&near, None).unwrap_err().contains("Developer Mode"));
    assert!(report(&twins).contains("  Ada [0001] (iPhone 17 Pro, iOS 27.0.1)  -  not reachable\n"));
    let both = listed(&listing(&[
        device("Ada", "0001", "connected", Some("wired"), "paired", "enabled"),
        device("Ada", "0002", "connected", Some("wired"), "paired", "enabled"),
    ]));
    let why = chosen(&both, Some("Ada")).unwrap_err();
    assert!(
        why.contains(
            "2 ready iPhones are named \"Ada\": say which by its UDID with `--device UDID` (0001, 0002)"
        ),
        "{why}"
    );
    assert_eq!(chosen(&both, Some("0002")).unwrap().udid, "0002");
}

const HASH_A: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const HASH_B: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";

#[test]
fn development_and_distribution_identities_are_read() {
    let text = format!(
        "  1) {HASH_A} \"Apple Development: Ada Lovelace (ABCDE12345)\"\n  2) {HASH_B} \"Apple Distribution: Some Co (TEAM000001)\"\n  3) {} \"Developer ID Application: Some Co (TEAM000001)\"\n     3 valid identities found\n",
        "C".repeat(40)
    );
    assert_eq!(
        identities(&text),
        [
            Identity { hash: HASH_A.into(), name: "Apple Development: Ada Lovelace (ABCDE12345)".into() },
            Identity { hash: HASH_B.into(), name: "Apple Distribution: Some Co (TEAM000001)".into() },
        ]
    );
}

/// For the App Store: a distribution identity, and a distribution profile that lists no
/// device; a development pair, or an ad hoc profile, is refused with why.
#[test]
fn the_app_store_is_signed_by_a_distribution_pair_and_a_profile_that_lists_no_device() {
    let both = identities(&format!(
        "  1) {HASH_A} \"Apple Development: Ada (ABCDE12345)\"\n  2) {HASH_B} \"Apple Distribution: Some Co (TEAM000001)\"\n"
    ));
    let (now, id, none) = ("2026-12-06T12:00:00Z", "dev.coldwave.pong", (None, None));
    let mut store = profile("Store", "TEAM000001.dev.coldwave.pong", &[], "2027-06-01T00:00:00Z", false);
    store.certificates = vec![HASH_B.into()];
    let (chosen, identity) = signer(std::slice::from_ref(&store), &both, none, id, None, now).unwrap();
    assert_eq!((chosen.name.as_str(), identity.hash.as_str()), ("Store", HASH_B));
    let why = |profiles: &[Profile]| signer(profiles, &both, none, id, None, now).unwrap_err();
    let mut dev =
        profile("Pong dev", "TEAM000001.dev.coldwave.pong", &["0001"], "2027-06-01T00:00:00Z", true);
    dev.certificates = vec![HASH_B.into()];
    assert!(why(&[dev]).contains("it is for development, and the App Store takes a distribution profile"));
    let mut ad_hoc =
        profile("Ad hoc", "TEAM000001.dev.coldwave.pong", &["0001"], "2027-06-01T00:00:00Z", false);
    ad_hoc.certificates = vec![HASH_B.into()];
    let said = why(&[ad_hoc]);
    assert!(said.contains("it lists devices") && said.contains("Profiles > +"), "{said}");
    let development = identities(&format!("  1) {HASH_A} \"Apple Development: Ada (ABCDE12345)\"\n"));
    assert!(signer(std::slice::from_ref(&store), &development, none, id, None, now)
        .unwrap_err()
        .contains("no Apple Distribution identity"));
    // A device is never signed for with the distribution identity.
    let mut phone =
        profile("Pong dev", "TEAM000001.dev.coldwave.pong", &["0001"], "2027-06-01T00:00:00Z", true);
    phone.certificates = vec![HASH_B.into()];
    assert!(signer(&[phone], &both, none, id, Some("0001"), now)
        .unwrap_err()
        .contains("certificates are none"));
}

fn profile(name: &str, app_id: &str, devices: &[&str], expires: &str, development: bool) -> Profile {
    Profile {
        path: PathBuf::from(format!("/profiles/{name}.mobileprovision")),
        name: name.into(),
        team: "TEAM000001".into(),
        app_id: app_id.into(),
        devices: devices.iter().map(|device| device.to_string()).collect(),
        every_device: false,
        expires: expires.into(),
        certificates: vec![HASH_A.into()],
        entitlements: serde_json::json!({
            "application-identifier": app_id,
            "get-task-allow": development,
            "keychain-access-groups": ["TEAM000001.*"],
        }),
    }
}

#[test]
fn the_profile_is_the_one_that_fits_the_app_the_device_and_an_identity() {
    let ada = identities(&format!("  1) {HASH_A} \"Apple Development: Ada (ABCDE12345)\"\n"));
    let now = "2026-12-06T12:00:00Z";
    let (id, phone) = ("dev.coldwave.pong", "0001");
    let wild = profile("Wildcard", "TEAM000001.*", &[phone], "2027-06-01T00:00:00Z", true);
    let exact = profile("Pong dev", "TEAM000001.dev.coldwave.pong", &[phone], "2027-06-01T00:00:00Z", true);
    let other = profile("Other app", "TEAM000001.dev.coldwave.other", &[phone], "2027-06-01T00:00:00Z", true);
    let none = (None, None);
    // An exact id before a pattern; another app's never.
    let profiles = [wild.clone(), exact.clone(), other.clone()];
    let (chosen, identity) = signer(&profiles, &ada, none, id, Some(phone), now).unwrap();
    assert_eq!((chosen.name.as_str(), identity.hash.as_str()), ("Pong dev", HASH_A));
    assert_eq!(
        signer(std::slice::from_ref(&wild), &ada, none, id, Some(phone), now).unwrap().0.name,
        "Wildcard"
    );
    // Each refusal says why.
    let why = |profiles: &[Profile]| signer(profiles, &ada, none, id, Some(phone), now).unwrap_err();
    assert!(why(std::slice::from_ref(&other))
        .contains("no provisioning profile fits the app's id dev.coldwave.pong"));
    let old = profile("Old", "TEAM000001.dev.coldwave.pong", &[phone], "2026-01-01T00:00:00Z", true);
    assert!(why(&[old])
        .contains("\"Old\" fits the app's id dev.coldwave.pong but cannot sign it: it has expired"));
    let elsewhere =
        profile("Elsewhere", "TEAM000001.dev.coldwave.pong", &["0009"], "2027-06-01T00:00:00Z", true);
    assert!(why(&[elsewhere]).contains("it does not list this device"));
    let store = profile("Store", "TEAM000001.dev.coldwave.pong", &[phone], "2027-06-01T00:00:00Z", false);
    assert!(why(&[store]).contains("it is not for development"));
    let mut foreign = exact.clone();
    foreign.certificates = vec![HASH_B.into()];
    assert!(why(&[foreign]).contains("its certificates are none of the keychain's identities"));
    let twin =
        Profile { path: "/profiles/twin.mobileprovision".into(), name: "Pong dev 2".into(), ..exact.clone() };
    assert!(why(&[exact.clone(), twin]).contains("2 profiles fit the app's id dev.coldwave.pong (\"Pong dev\", \"Pong dev 2\"): say which with `--profile FILE`"));
    // Named by the person: the file, and the identity by part of its name.
    let file = Path::new("/profiles/Wildcard.mobileprovision");
    assert_eq!(signer(&profiles, &ada, (None, Some(file)), id, Some(phone), now).unwrap().0.name, "Wildcard");
    let missing = Path::new("/elsewhere/x.mobileprovision");
    assert!(signer(&profiles, &ada, (None, Some(missing)), id, Some(phone), now)
        .unwrap_err()
        .contains("is not a provisioning profile that could be read"));
    assert!(signer(&profiles, &ada, (Some("Ada"), None), id, Some(phone), now).is_ok());
    assert!(signer(&profiles, &ada, (Some("Bob"), None), id, Some(phone), now)
        .unwrap_err()
        .contains("no development identity in the keychain is named \"Bob\""));
    assert!(signer(&profiles, &[], none, id, Some(phone), now)
        .unwrap_err()
        .contains("Manage Certificates > + > Apple Development"));
}

#[test]
fn the_app_is_signed_with_its_own_id_and_what_is_inside_first() {
    let wild = profile("Wildcard", "TEAM000001.*", &["0001"], "2027-06-01T00:00:00Z", true);
    let entitled = entitlements(&wild, "dev.coldwave.pong");
    assert_eq!(entitled["application-identifier"], "TEAM000001.dev.coldwave.pong");
    assert_eq!(entitled["get-task-allow"], true);
    assert_eq!(entitled["keychain-access-groups"][0], "TEAM000001.*");
    let app = codesign_args(HASH_A, Some(Path::new("/tmp/e.plist")), Path::new("/out/pong.app"));
    let words: Vec<String> = app.iter().map(|word| word.to_string_lossy().into_owned()).collect();
    assert_eq!(
        words,
        [
            "--force",
            "--sign",
            HASH_A,
            "--timestamp=none",
            "--generate-entitlement-der",
            "--entitlements",
            "/tmp/e.plist",
            "/out/pong.app"
        ]
    );
    let inside = codesign_args(HASH_A, None, Path::new("/out/pong.app/Frameworks/Scripts.framework"));
    assert_eq!(inside.len(), 5, "a framework inside is signed with no entitlements");
}

#[test]
fn a_profile_s_dates_and_data_are_read_as_plutil_prints_them() {
    assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso(1_796_558_400), "2026-12-06T12:00:00Z");
    assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(unbased("aGVsbG8="), Some(b"hello".to_vec()));
    assert_eq!(unbased("aGVs\nbG8h"), Some(b"hello!".to_vec()));
    assert_eq!(unbased("a$b="), None);
    // The certificate's SHA-1, in capitals, is the name `security` gives the identity.
    let hash: String =
        frost_remote::web_socket::sha1(b"abc").iter().map(|byte| format!("{byte:02X}")).collect();
    assert_eq!(hash, "A9993E364706816ABA3E25717850C26C9CD0D89D");
}
