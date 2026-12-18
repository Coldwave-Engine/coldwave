use super::*;

/// What `adb devices -l` prints with a phone on USB, the same phone and another on Wi-Fi,
/// a phone that waits to be allowed, one offline, an emulator, and one Linux cannot open.
const ADB: &str = "\
* daemon not running; starting now at tcp:5037
List of devices attached
28131FDH2000KX         device usb:1-1 product:panther model:Pixel_7 device:panther transport_id:3
adb-28131FDH2000KX-lTDTsL._adb-tls-connect._tcp device product:panther model:Pixel_7 device:panther transport_id:5
192.168.1.20:5555      device product:beyond1lte model:SM_G973F device:beyond1 transport_id:6
R58M12AB               unauthorized usb:1-2 transport_id:4
0123456789ABCDEF       offline usb:1-3 transport_id:7
emulator-5554          device product:sdk_gphone64_arm64 model:sdk_gphone64_arm64 device:emu64a transport_id:1
ZY22               no permissions (missing udev rules? user is in the plugdev group); see [http://developer.android.com/tools/device.html] usb:3-1 transport_id:8

";

#[test]
fn adb_devices_says_each_ones_state_and_how_it_is_connected() {
    let found = listed(ADB);
    let seen: Vec<(&str, &State, Link, &str)> = found
        .iter()
        .map(|device| (device.serial.as_str(), &device.state, device.link, device.name.as_str()))
        .collect();
    let other = State::Other("no permissions (missing udev rules? user is in the plugdev group); see [http://developer.android.com/tools/device.html]".into());
    assert_eq!(
        seen,
        [
            ("28131FDH2000KX", &State::Ready, Link::Usb, "Pixel 7"),
            ("adb-28131FDH2000KX-lTDTsL._adb-tls-connect._tcp", &State::Ready, Link::WiFi, "Pixel 7"),
            ("192.168.1.20:5555", &State::Ready, Link::WiFi, "SM G973F"),
            ("R58M12AB", &State::Unauthorized, Link::Usb, "Android phone"),
            ("0123456789ABCDEF", &State::Offline, Link::Usb, "Android phone"),
            ("emulator-5554", &State::Ready, Link::Emulator, "sdk gphone64 arm64"),
            ("ZY22", &other, Link::Usb, "Android phone"),
        ]
    );
    assert_eq!(found[3].state.said(), "waiting for you to allow USB debugging on the phone");
    assert!(listed("List of devices attached\n\n").is_empty());
    // The plain `adb devices`, with no `-l`, is read the same.
    let plain = listed("List of devices attached\nemulator-5556\toffline\n");
    assert_eq!(
        (plain[0].link, &plain[0].state, plain[0].name.as_str()),
        (Link::Emulator, &State::Offline, "Android emulator")
    );
}

#[test]
fn a_device_is_named_by_its_maker_model_and_android() {
    let getprop = "[ro.build.version.release]: [14]\n[ro.build.version.sdk]: [34]\n[ro.product.manufacturer]: [samsung]\n[ro.product.model]: [SM-S911B]\n[persist.sys.x]: []\n";
    let phone = listed(ADB).remove(2);
    let samsung = described(phone.clone(), &props(getprop));
    assert_eq!(samsung.titled(), "Samsung SM-S911B (Android 14)");
    assert_eq!(samsung.android, Some(("14".to_owned(), 34)));
    let pixel = "[ro.product.manufacturer]: [Google]\n[ro.product.model]: [Pixel 7]\n[ro.build.version.release]: [15]\n[ro.build.version.sdk]: [35]\n";
    assert_eq!(described(phone.clone(), &props(pixel)).titled(), "Google Pixel 7 (Android 15)");
    let named = "[ro.product.manufacturer]: [OnePlus]\n[ro.product.model]: [OnePlus 12]\n";
    assert_eq!(described(phone.clone(), &props(named)).titled(), "OnePlus 12", "the maker is not said twice");
    let xiaomi = "[ro.product.manufacturer]: [Xiaomi]\n[ro.product.model]: [23049PCD8G]\n[ro.product.marketname]: [Redmi Note 12]\n";
    assert_eq!(
        described(phone.clone(), &props(xiaomi)).titled(),
        "Xiaomi Redmi Note 12",
        "the name it is sold under"
    );
    let emulator = listed(ADB).remove(5);
    let avd = "[ro.boot.qemu.avd_name]: [Pixel_8_API_35]\n[ro.product.model]: [sdk_gphone64_arm64]\n[ro.build.version.release]: [15]\n[ro.build.version.sdk]: [35]\n";
    assert_eq!(described(emulator, &props(avd)).titled(), "Pixel 8 API 35 (Android 15)");
    // A phone that answers nothing keeps what `adb devices -l` said of it.
    assert_eq!(described(phone, &props("")).titled(), "SM G973F");
}

fn ready(serial: &str, link: Link, name: &str) -> Device {
    Device {
        serial: serial.into(),
        state: State::Ready,
        link,
        name: name.into(),
        android: Some(("14".into(), 34)),
    }
}

#[test]
fn a_phone_is_played_on_before_an_emulator_and_device_picks_another() {
    let emulator = ready("emulator-5554", Link::Emulator, "Pixel 8 API 35");
    let wifi = ready("192.168.1.20:5555", Link::WiFi, "Galaxy S10");
    let usb = ready("28131FDH2000KX", Link::Usb, "Pixel 7");
    let devices = [emulator.clone(), wifi.clone(), usb.clone()];
    assert_eq!(
        choose(&devices, None),
        Ok(Pick::Play(&devices[2], vec![&devices[1], &devices[0]])),
        "USB, then Wi-Fi, then an emulator"
    );
    assert_eq!(choose(&devices[..1], None), Ok(Pick::Play(&devices[0], vec![])));
    // By serial, or by a part of the name in any case, `_` for a space.
    assert_eq!(
        choose(&devices, Some("emulator-5554")),
        Ok(Pick::Play(&devices[0], vec![&devices[2], &devices[1]]))
    );
    assert_eq!(choose(&devices, Some("galaxy")), Ok(Pick::Play(&devices[1], vec![&devices[2], &devices[0]])));
    assert_eq!(
        choose(&devices, Some("pixel_8")),
        Ok(Pick::Play(&devices[0], vec![&devices[2], &devices[1]]))
    );
    let several = choose(&devices, Some("pixel")).unwrap_err();
    assert!(several.contains("names 2 devices") && several.contains("28131FDH2000KX"), "{several}");
    let none = choose(&devices, Some("iphone")).unwrap_err();
    assert!(
        none.contains("Pixel 7 (Android 14) (28131FDH2000KX)") && none.contains("`frost devices`"),
        "{none}"
    );
    assert!(choose(&[], Some("pixel")).unwrap_err().contains("how to connect a phone"));
}

#[test]
fn with_no_phone_ready_one_that_waits_is_waited_for_else_an_emulator_is_started() {
    let found = listed(ADB);
    let not_ready: Vec<Device> =
        found.iter().filter(|device| device.state != State::Ready).cloned().collect();
    assert_eq!(choose(&not_ready, None), Ok(Pick::Wait(&not_ready[0])), "the phone that waits for Allow");
    assert_eq!(choose(&not_ready[1..], None), Ok(Pick::Emulator), "an offline phone is not waited for");
    assert_eq!(choose(&[], None), Ok(Pick::Emulator));
    assert_eq!(choose(&not_ready, Some("R58M12AB")), Ok(Pick::Wait(&not_ready[0])));
    let offline = choose(&not_ready, Some("0123456789ABCDEF")).unwrap_err();
    assert!(offline.contains("is offline: unplug it and plug it in again"), "{offline}");
    let other = choose(&not_ready, Some("ZY22")).unwrap_err();
    assert!(other.contains("udev"), "{other}");
}

#[test]
fn devices_says_what_is_there_and_what_to_do_next() {
    let nothing = report(&[], &[], &[]);
    assert!(nothing.starts_with("Android\n  none connected\n\n"), "{nothing}");
    assert!(nothing.contains(GUIDE), "{nothing}");
    for step in ["\"Build number\" 7 times", "\"USB debugging\"", "press \"Allow\"", "`frost devices --pair`"]
    {
        assert!(GUIDE.contains(step), "the guide says {step}");
    }
    let made = report(&[], &["Pixel_8_API_35".into()], &["iPhone 17 (iOS 26.5)".into()]);
    assert!(made.contains("  emulators made, not running: Pixel_8_API_35"), "{made}");
    assert!(made.contains("iOS simulators\n  iPhone 17 (iOS 26.5)  booted\n"), "{made}");

    let devices = [
        ready("28131FDH2000KX", Link::Usb, "Pixel 7"),
        ready("emulator-5554", Link::Emulator, "Pixel 8 API 35"),
    ];
    let said = report(&devices, &[], &[]);
    assert!(said.contains("  Pixel 7 (Android 14)         USB       ready  28131FDH2000KX\n"), "{said}");
    assert!(said.contains("  Pixel 8 API 35 (Android 14)  emulator  ready  emulator-5554\n"), "{said}");
    assert!(!said.contains(GUIDE), "a phone is connected: {said}");
    assert!(
        said.ends_with(
            "plays on Pixel 7 (Android 14), the first ready phone; `--device NAME|SERIAL` picks another.\n"
        ),
        "{said}"
    );
    let emulator_only = report(&devices[1..], &[], &[]);
    assert!(
        emulator_only.contains(GUIDE) && emulator_only.ends_with("plays on Pixel 8 API 35 (Android 14).\n"),
        "{emulator_only}"
    );

    let waiting = report(&listed(ADB)[3..4], &[], &[]);
    assert!(
        waiting.contains("Android phone  USB  waiting for you to allow USB debugging on the phone  R58M12AB"),
        "{waiting}"
    );
    assert!(
        waiting.contains("Android phone is waiting for you: unlock the phone and press Allow"),
        "{waiting}"
    );
    assert!(report(&listed(ADB)[4..5], &[], &[]).contains("is offline: unplug it"));
}

#[test]
fn adb_discovery_finds_phones_to_pair_and_to_connect() {
    let text = "List of discovered mdns services\nadb-28131FDH2000KX-lTDTsL\t_adb-tls-connect._tcp\t192.168.1.20:37099\nadb-28131FDH2000KX-lTDTsL\t_adb-tls-pairing._tcp.\t192.168.1.20:41231\nadb-ZY22\t_adb._tcp\t192.168.1.30:5555\n";
    assert_eq!(
        services(text),
        [
            Service {
                name: "adb-28131FDH2000KX-lTDTsL".into(),
                pairing: false,
                address: "192.168.1.20:37099".into()
            },
            Service {
                name: "adb-28131FDH2000KX-lTDTsL".into(),
                pairing: true,
                address: "192.168.1.20:41231".into()
            },
        ],
        "the old unencrypted `_adb._tcp` is not paired with"
    );
    assert!(services("List of discovered mdns services\n").is_empty());
}

#[test]
fn the_simulators_that_are_booted_are_listed_by_name_and_system() {
    let text = "== Devices ==\n-- iOS 26.5 --\n    iPhone 17 (22966DC8-FF0C-4319-9E6A-199453A1632B) (Booted) \n-- watchOS 12.0 --\n";
    assert_eq!(booted_simulators(text), ["iPhone 17 (iOS 26.5)"]);
    assert!(booted_simulators("== Devices ==\n").is_empty());
}

#[test]
fn the_games_errors_are_red_and_old_crashes_are_not_its_own() {
    assert_eq!(
        painted("E/frost_player: E0201 no adapter", true),
        "\x1b[1;31mE/frost_player: E0201 no adapter\x1b[0m"
    );
    assert_eq!(painted("F/libc: Fatal signal 11", true), "\x1b[1;31mF/libc: Fatal signal 11\x1b[0m");
    assert_eq!(painted("W/frost_player: slow", true), "\x1b[33mW/frost_player: slow\x1b[0m");
    assert_eq!(painted("I/frost_player: ready", true), "I/frost_player: ready");
    assert_eq!(painted("E/frost_player: plain", false), "E/frost_player: plain");
    assert!(noise("--------- beginning of main"));
    assert!(noise("E/xample.brawler: Not starting debugger since process cannot load the jdwp agent."));
    assert!(!noise("E/frost_player: E0201 no adapter"));
    let log = "F/libc: Fatal signal 11 (SIGSEGV) in tid 10 (dev.coldwave.old), pid 10 (dev.coldwave.old)\nE/AndroidRuntime: Process: dev.coldwave.scrap, PID: 99\nF/libc: Fatal signal 6 in tid 120 (Thread-2), pid 120 (dev.coldwave.scrap)\nE/other: dev.coldwave.elsewhere\n";
    assert_eq!(crash_said(log, "dev.coldwave.scrap", 0), " Android's crash log says:\nE/AndroidRuntime: Process: dev.coldwave.scrap, PID: 99\nF/libc: Fatal signal 6 in tid 120 (Thread-2), pid 120 (dev.coldwave.scrap)");
    assert_eq!(
        crash_said(log, "dev.coldwave.scrap", 3),
        "",
        "lines before the game started are another start's"
    );
}

#[test]
fn the_json_rows_say_each_device_s_kind_link_and_state_in_words_a_program_reads() {
    let phone = Device {
        serial: "R58M".into(),
        state: State::Ready,
        link: Link::Usb,
        name: "Pixel 7".into(),
        android: Some(("14".into(), 34)),
    };
    let emulator = Device {
        serial: "emulator-5554".into(),
        state: State::Offline,
        link: Link::Emulator,
        name: "sdk".into(),
        android: None,
    };
    let rows = rows(&[phone, emulator], &["coldwave36".into()], &["iPhone 17 (iOS 26.5)".into()]);
    assert_eq!(
        rows[0],
        serde_json::json!({"kind": "android", "name": "Pixel 7", "serial": "R58M", "model": "Pixel 7",
            "os": "14", "link": "usb", "state": "ready"})
    );
    assert_eq!(
        (rows[1]["kind"].as_str(), rows[1]["state"].as_str(), rows[1]["os"].is_null()),
        (Some("emulator"), Some("offline"), true)
    );
    assert_eq!((rows[2]["name"].as_str(), rows[2]["state"].as_str()), (Some("coldwave36"), Some("stopped")));
    assert_eq!((rows[3]["kind"].as_str(), rows[3]["state"].as_str()), (Some("simulator"), Some("booted")));
}

/// An iPhone 17 Pro's profile, as `plutil -convert json` gives Xcode's: its corners are given
/// in points and come out in pixels, and the screen upright.
#[test]
fn an_apple_profile_gives_the_screen_in_pixels_with_its_corners_and_island() {
    let profile = serde_json::json!({"capabilities": {"DeviceCornerRadius": 62, "DeviceSupportsDynamicIsland": true,
        "displays": [{"displayType": "integrated", "width": 1206, "height": 2622, "scale": 3, "cornerRadiusUL": 62},
            {"displayType": "tvOut", "width": 720, "height": 480, "scale": 1}]}});
    let found = screen::apple(&profile).unwrap();
    assert_eq!(
        found,
        screen::Screen {
            w: 1206,
            h: 2622,
            scale: 3.0,
            corner: Some(186),
            cutout: Some(screen::Cutout::Island)
        }
    );
    let json = screen::Screen::json(Some(&found));
    assert_eq!(json["cutout"]["kind"], "island");
    assert_eq!(screen::Screen::json(None), serde_json::Value::Null);
    let no_island = serde_json::json!({"capabilities": {"displays": [{"displayType": "integrated", "width": 2000,
        "height": 1000, "scale": 2}]}});
    assert_eq!(
        screen::apple(&no_island).unwrap(),
        screen::Screen { w: 1000, h: 2000, scale: 2.0, corner: None, cutout: None }
    );
}

/// `simctl`'s JSON: a booted simulator is named as `frost devices` names it, and found in
/// the device types by its kind; an iPhone by its model identifier.
#[test]
fn simulators_and_iphones_find_their_profiles() {
    let devices = serde_json::json!({"devices": {
        "com.apple.CoreSimulator.SimRuntime.iOS-26-5": [{"name": "iPhone 17", "state": "Booted",
            "deviceTypeIdentifier": "com.apple.CoreSimulator.SimDeviceType.iPhone-17"},
            {"name": "iPhone Air", "state": "Shutdown", "deviceTypeIdentifier": "x"}],
        "com.apple.CoreSimulator.SimRuntime.iOS-27-0": []}});
    assert_eq!(
        screen::booted(&devices),
        [("iPhone 17 (iOS 26.5)".to_owned(), "com.apple.CoreSimulator.SimDeviceType.iPhone-17".to_owned())]
    );
    let types = serde_json::json!({"devicetypes": [{"modelIdentifier": "iPhone19,2", "bundlePath": "/p/18 Pro",
        "identifier": "com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro"}]});
    assert_eq!(
        screen::profiles(&types),
        [(
            "iPhone19,2".to_owned(),
            "com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro".to_owned(),
            "/p/18 Pro".to_owned()
        )]
    );
}

/// `wm size` and `wm density`: an override is what the game is given.
#[test]
fn an_android_screen_takes_its_override_size_and_density() {
    assert_eq!(screen::wm_size("Physical size: 1080x2400\n"), Some((1080, 2400)));
    assert_eq!(screen::wm_size("Physical size: 1080x2400\nOverride size: 720x1600\n"), Some((720, 1600)));
    assert_eq!(screen::wm_size("error: closed\n"), None);
    assert_eq!(screen::wm_density("Physical density: 420\n"), Some(2.625));
    assert_eq!(screen::wm_density("Physical density: 420\nOverride density: 320\n"), Some(2.0));
}

/// What an API 36 emulator's `dumpsys display` says of its screen (the built-in screen's
/// device line, cut short): its corners and its camera's cutout.
#[test]
fn an_android_display_says_its_corners_and_cutout() {
    let text = "Display Devices: size=1\n  DisplayDeviceInfo{\"Built-in Screen\": uniqueId=\"local:1\", 1080 x 2400, \
roundedCorners RoundedCorners{[RoundedCorner{position=TopLeft, radius=47, center=Point(47, 47)}, \
RoundedCorner{position=BottomRight, radius=48, center=Point(1032, 2352)}]}, FLAG_SECURE, \
cutout DisplayCutout{insets=Rect(0, 136 - 0, 0) waterfall=Insets{left=0, top=0, right=0, bottom=0} \
boundingRect={Bounds=[Rect(0, 0 - 0, 0), Rect(480, 0 - 625, 136), Rect(0, 0 - 0, 0), Rect(0, 0 - 0, 0)]}}\n";
    assert_eq!(
        screen::display(text),
        (Some(48), Some(screen::Cutout::Rect { x: 480, y: 0, w: 145, h: 136 }))
    );
    assert_eq!(screen::display("Display Devices: size=0\n"), (None, None));
}
