use super::*;

#[test]
fn an_app_is_turned_to_its_frame_and_named_in_text_xml_can_hold() {
    let wide = InfoPlist {
        name: "Rock & Roll",
        executable: "Rock & Roll",
        id: "dev.coldwave.rock",
        platform: "iPhoneSimulator",
        wide: Some(true),
        encrypts: None,
        release: Release { version: "1.2.0", build: 7, backup: true },
        local_network: None,
        fast: false,
        more: "\t<key>CFBundleIcons</key>\n",
    };
    let plist = info_plist(&wide);
    assert!(
        plist.ends_with("\t<key>CFBundleIcons</key>\n</dict>\n</plist>\n"),
        "what actool says goes in the dict"
    );
    assert!(plist.contains("<string>Rock &amp; Roll</string>") && !plist.contains("Rock & Roll"), "{plist}");
    assert!(plist.contains("UIInterfaceOrientationLandscapeLeft") && !plist.contains("Portrait"), "{plist}");
    assert!(plist.contains(
        "<key>CFBundleSupportedPlatforms</key>\n\t<array><string>iPhoneSimulator</string></array>"
    ));
    // The launch screen is the catalog's colour; with no network play, no encryption.
    assert!(plist.contains("<key>UILaunchScreen</key>\n\t<dict><key>UIColorName</key><string>LaunchBackground</string></dict>"), "{plist}");
    assert!(
        plist.contains(
            "<key>ITSAppUsesNonExemptEncryption</key>\n\t<false/>\n\t<key>LSRequiresIPhoneOS</key>"
        ),
        "{plist}"
    );
    assert!(
        plist.contains("<key>CFBundleShortVersionString</key>\n\t<string>1.2.0</string>")
            && plist.contains("<key>CFBundleVersion</key>\n\t<string>7</string>"),
        "{plist}"
    );
    assert!(!plist.contains("NSLocalNetworkUsageDescription"), "no network play: {plist}");
    let why = "Find a friend's phone & duel.";
    let netted = info_plist(&InfoPlist { encrypts: Some(()), local_network: Some(why), ..wide });
    assert!(!netted.contains("ITSAppUsesNonExemptEncryption"), "the person answers: {netted}");
    assert!(netted.contains("<key>NSLocalNetworkUsageDescription</key>\n\t<string>Find a friend's phone &amp; duel.</string>\n\t<key>UIDeviceFamily</key>"), "{netted}");
    // iOS 27 starts no app that has not adopted the scene life cycle.
    assert!(
        plist.contains(
            "<key>UIApplicationSceneManifest</key>\n\t<dict><key>UIApplicationSupportsMultipleScenes</key><false/><key>UISceneConfigurations</key><dict><key>UIWindowSceneSessionRoleApplication</key><array><dict><key>UISceneConfigurationName</key>"
        ),
        "{plist}"
    );
    // A ProMotion iPhone gives more than 60 a second only to an app that says it may, and
    // the app says so only when the project asks for more.
    assert!(!plist.contains("CADisableMinimumFrameDurationOnPhone"), "{plist}");
    let fast = info_plist(&InfoPlist { fast: true, ..wide });
    assert!(fast.contains("<key>CADisableMinimumFrameDurationOnPhone</key>\n\t<true/>\n\t<key>CFBundleDevelopmentRegion</key>"), "{fast}");
    let tall = info_plist(&InfoPlist { wide: Some(false), ..wide });
    assert!(tall.contains("UIInterfaceOrientationPortrait") && !tall.contains("Landscape"), "{tall}");
    let any = info_plist(&InfoPlist { wide: None, ..wide });
    assert!(any.contains("UIInterfaceOrientationPortrait") && any.contains("LandscapeRight"), "{any}");
    let any = android_manifest("Any", "dev.example.any", None, false, 36, false, &Release::FIRST);
    assert!(any.contains("\"fullSensor\""));
    // The player draws with Vulkan alone, so the apk requires the one wgpu runs on.
    assert!(any.contains(r#"<uses-feature android:name="android.hardware.vulkan.version" android:version="0x401000" android:required="true"/>"#), "{any}");

    let [(plain, old), (newer, new), (splash, twelve), (latest, current)] = themes(0x10_2030);
    assert_eq!((plain, newer, splash, latest), ("values", "values-v28", "values-v31", "values-v35"));
    // From Android 12 the system's splash shows the icon on the game's background.
    let background = r#"<item name="android:windowSplashScreenBackground">#102030</item>"#;
    let animated = r#"<item name="android:windowSplashScreenAnimatedIcon">@mipmap/icon</item>"#;
    for theme in [&twelve, &current] {
        assert!(theme.contains(background) && theme.contains(animated), "{theme}");
    }
    assert!(!new.contains("Splash"), "{new}");
    assert!(old.contains("windowTranslucentNavigation") && !old.contains("Cutout"), "{old}");
    let cutout = r#"<item name="android:windowLayoutInDisplayCutoutMode">shortEdges</item>"#;
    assert!(new.contains(cutout), "{new}");
    // From Android 15 the system draws the app edge to edge: no deprecated theme or
    // attribute, the cutout kept.
    // GameActivity is an AppCompatActivity, which refuses a theme that is not AppCompat's.
    for (_, theme) in themes(0) {
        assert!(theme.contains(r#"parent="Theme.AppCompat.NoActionBar""#), "{theme}");
    }
    assert!(current.contains(cutout) && current.contains("windowFullscreen"), "{current}");
    assert!(!current.contains("Translucent") && !current.contains("NoTitleBar"), "{current}");
    // Libraries are loaded from the apk in place; the Game Mode config is named.
    let any = android_manifest("Any", "dev.example.any", None, false, 36, false, &Release::FIRST);
    assert!(any.contains(r#"android:extractNativeLibs="false""#), "{any}");
    assert!(
        any.contains(
            r#"<meta-data android:name="android.game_mode_config" android:resource="@xml/game_mode_config"/>"#
        ),
        "{any}"
    );
    for said in [
        "supportsPerformanceGameMode=\"true\"",
        "supportsBatteryGameMode=\"true\"",
        "allowGameDownscaling=\"false\"",
        "allowGameFpsOverride=\"false\"",
    ] {
        assert!(GAME_MODE.contains(said), "{said}: {GAME_MODE}");
    }
    let later = android_manifest(
        "Hi",
        "dev.coldwave.hi",
        None,
        false,
        36,
        false,
        &Release { version: "1.2.0", build: 7, backup: true },
    );
    assert!(later.contains(r#"android:versionCode="7" android:versionName="1.2.0""#), "{later}");
    let manifest =
        android_manifest("<Hi>", "dev.coldwave.hi", Some(false), false, 36, false, &Release::FIRST);
    assert!(manifest.contains(r#"android:label="&lt;Hi&gt;""#) && manifest.contains("sensorPortrait"));
    assert!(manifest.contains(r#"android:icon="@mipmap/icon""#));
    assert!(!manifest.contains("android.permission.INTERNET"));
    let peers = android_manifest("Duel", "dev.coldwave.duel", Some(true), true, 36, false, &Release::FIRST);
    assert!(peers.contains(r#"<uses-permission android:name="android.permission.INTERNET"/>"#));
    assert!(
        manifest.contains(r#"android:hasCode="true""#)
            && manifest.contains(r#"android:value="frost_player""#)
    );
    // A game, so a tablet does not stand it upright; and Back answered on purpose:
    // the system's own (predictive back) for a game that does not bind Back, the key
    // for one that does.
    assert!(manifest.contains(r#"android:appCategory="game" android:enableOnBackInvokedCallback="true" "#));
    let pauses = android_manifest("Hi", "dev.coldwave.hi", Some(true), false, 36, true, &Release::FIRST);
    assert!(pauses.contains(r#"android:enableOnBackInvokedCallback="false" "#), "{pauses}");
    assert_eq!(ANDROID_TARGET_API, 36);
    assert!(PLAYER_LINKING.contains("-Wl,-z,max-page-size=16384"));
    assert!(PLAYER_LINKING.contains("-Wl,-z,common-page-size=16384"));
    assert!(PLAYER_LINKING.contains("-Wl,--build-id=sha1"));
    // A second start is the running activity's, not a second activity.
    assert!(manifest.contains(r#"<activity android:name="com.google.androidgamesdk.GameActivity" android:exported="true" android:launchMode="singleTask""#));
    // Every change of the phone's settings is the app's own to take, so the system
    // never destroys the activity for one: the names the platform has, and no other.
    let named = |manifest: &str| {
        let changes = manifest.split("android:configChanges=\"").nth(1).unwrap();
        changes.split('"').next().unwrap().split('|').map(str::to_owned).collect::<Vec<_>>()
    };
    let all = named(&manifest);
    for name in ["fontScale", "locale", "layoutDirection", "density", "uiMode", "screenSize", "mcc"] {
        assert!(all.iter().any(|found| found == name), "{name} is not among {all:?}");
    }
    assert!(all.ends_with(&[
        "fontWeightAdjustment".into(),
        "grammaticalGender".into(),
        "resourcesUnused".into()
    ]));
    let old =
        named(&android_manifest("Hi", "dev.coldwave.hi", Some(true), false, 33, false, &Release::FIRST));
    assert!(old.contains(&"fontWeightAdjustment".to_owned()) && old.len() == all.len() - 2, "{old:?}");
    assert_eq!(api_of(Path::new("/sdk/platforms/android-37.0")), 37);
    assert_eq!(api_of(Path::new("/sdk/platforms/android-34")), 34);
    assert_eq!(api_of(Path::new("/sdk/platforms/latest")), 0);
}

#[test]
fn the_newest_version_of_a_tool_is_taken() {
    let folder = frost_platform::test_folder().join(format!("frost-newest-{}", std::process::id()));
    for name in ["9.0.0", "35.0.0", "36.0.0", "android-37.0", "android-34"] {
        fs::create_dir_all(folder.join(name)).unwrap();
    }
    let named = |path: Option<PathBuf>| path.unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(
        named(
            newest(&folder, |path| !path.ends_with("36.0.0") && !path.to_string_lossy().contains("android"))
        ),
        "35.0.0"
    );
    assert_eq!(named(newest(&folder, |path| path.to_string_lossy().contains("android"))), "android-37.0");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_apk_backs_up_the_saves_alone_or_nothing_when_the_project_says_so() {
    let kept = android_manifest("Hi", "dev.coldwave.hi", None, false, 36, false, &Release::FIRST);
    assert!(kept.contains(r#"android:allowBackup="true""#), "{kept}");
    assert!(kept.contains(r#"android:dataExtractionRules="@xml/data_extraction_rules""#), "{kept}");
    let (_, [(old, saves_old), (new, saves)]) = super::super::backup::rules(true);
    assert_eq!((old, new), ("backup_rules.xml", "data_extraction_rules.xml"));
    // The saves folder, under `.local/share` in the app's files, and only it.
    for text in [saves_old, saves] {
        assert!(text.contains(r#"<include domain="file" path=".local/share/"/>"#), "{text}");
        assert!(!text.contains("exclude"), "{text}");
    }
    assert!(saves.contains("<cloud-backup>") && saves.contains("<device-transfer>"), "{saves}");
    let kept_home = Release { backup: false, ..Release::FIRST };
    let home = android_manifest("Hi", "dev.coldwave.hi", None, false, 36, false, &kept_home);
    assert!(home.contains(r#"android:allowBackup="false""#), "{home}");
    // allowBackup="false" alone lets Android 12 and later move the files to a new phone.
    let (_, [(_, nothing_old), (_, nothing)]) = super::super::backup::rules(false);
    assert!(nothing.contains("<device-transfer>") && !nothing.contains("include"), "{nothing}");
    assert!(nothing_old.contains(r#"<exclude domain="file" path="."/>"#), "{nothing_old}");
}
