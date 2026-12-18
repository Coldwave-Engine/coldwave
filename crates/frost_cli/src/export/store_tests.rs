use super::*;

fn ready() -> Facts {
    Facts {
        id: ("com.joydle.koi".into(), true),
        version: Some("1.2.0".into()),
        build: 7,
        icon: Some(("art/icon.png".into(), Ok(1024))),
        ios_sdk: Ok(26),
        distribution: Some(1),
        android_sdk: None,
        bundletool: true,
        release_key: Some(("../keys/release.keystore".into(), true)),
        password: true,
    }
}

fn missing_names(store: Store, facts: &Facts) -> Vec<&'static str> {
    items(store, facts).into_iter().filter(|item| !item.ok).map(|item| item.name).collect()
}

#[test]
fn a_game_with_everything_set_lacks_only_what_is_not_built() {
    // An iOS check is ready only with a package read back (`--ipa`): without one it
    // says so.
    assert_eq!(missing_names(Store::Ios, &ready()), ["package"]);
    assert!(missing_names(Store::Android, &ready()).is_empty());
    let build = items(Store::Ios, &ready()).into_iter().find(|item| item.name == "build").unwrap();
    assert!(build.ok && build.says.starts_with("7:"), "{build:?}");
}

#[test]
fn what_a_new_game_lacks_is_each_said_with_where_to_set_it() {
    let facts = Facts {
        id: ("dev.coldwave.koi".into(), false),
        version: None,
        icon: None,
        ios_sdk: Ok(18),
        distribution: Some(0),
        ..ready()
    };
    assert_eq!(missing_names(Store::Ios, &facts), ["id", "version", "icon", "sdk", "signing", "package"]);
    for item in items(Store::Ios, &facts) {
        assert_eq!(item.ok, item.fix.is_none(), "{item:?}");
    }
    let facts = Facts {
        android_sdk: Some("no SDK folder was found".into()),
        bundletool: false,
        release_key: None,
        ..ready()
    };
    assert_eq!(missing_names(Store::Android, &facts), ["sdk", "bundletool", "signing"]);
}

#[test]
fn a_release_key_needs_its_file_and_its_password_but_never_shows_it() {
    let gone = Facts { release_key: Some(("k.keystore".into(), false)), ..ready() };
    assert_eq!(missing_names(Store::Android, &gone), ["signing"]);
    let unset = Facts { password: false, ..ready() };
    let said = items(Store::Android, &unset).into_iter().find(|item| item.name == "signing").unwrap();
    assert!(!said.ok && said.says.contains(PASSWORD), "{said:?}");
}

#[test]
fn a_template_s_id_and_a_small_or_wrong_icon_are_not_taken() {
    let facts = Facts {
        id: ("com.example.pong".into(), true),
        icon: Some(("art/icon.png".into(), Ok(512))),
        ..ready()
    };
    let said = items(Store::Android, &facts);
    assert!(said[0].says.contains("com.example."), "{:?}", said[0]);
    assert!(said[3].says.contains("512 pixels"), "{:?}", said[3]);
    let facts = Facts { icon: Some(("art/icon.png".into(), Err("it is not a PNG file".into()))), ..ready() };
    assert!(!items(Store::Ios, &facts)[3].ok);
}
