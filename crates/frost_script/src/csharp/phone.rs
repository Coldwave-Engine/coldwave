//! A game's C# scripts compiled ahead of time for a phone (`frost export ios` and `android`):
//! the same projects as for the desktop (`ship.rs`), compiled by the same .NET SDK with
//! Native AOT into a shared library for the phone's runtime identifier, as Microsoft's guide
//! to Native AOT on iOS-like platforms has it. The library goes into the app where its system
//! loads an app's own code from, and the phone's player, the same for every game, opens it
//! there by name ([`crate::csharp::names::PHONE`]): on iOS a framework in the app's `Frameworks`
//! (`ColdwaveScripts.framework`, its install name `@rpath/ColdwaveScripts.framework/ColdwaveScripts`), on
//! Android `libvenscripts.so` beside the player in the apk.
//!
//! Native AOT compiles for a phone with the compiler the SDK has for this machine and one
//! more package, the runtime of the phone's own (`Microsoft.NETCore.App.Runtime.NativeAOT.`
//! and the identifier), which no SDK has beside itself: it is fetched once from nuget.org
//! with `--fetch` and kept in frost's cache, where a later export finds it with nothing
//! fetched. No workload of .NET's is asked for. Both are of one version, [`NATIVE_AOT`]: an
//! SDK of another is refused, naming the one wanted. For Android, .NET's own targets link
//! the library with the NDK's `clang`, found first on the `PATH` they are run with.

use std::fs;
use std::path::{Path, PathBuf};

/// The version of .NET's Native AOT a phone's scripts are compiled with: the compiler beside
/// the SDK and the phone's runtime package are both of it (the .NET SDK 11.0.1xx has it).
pub const NATIVE_AOT: &str = "11.0.0";

/// The framework a game's scripts are in, in an iOS app.
const FRAMEWORK: &str = "ColdwaveScripts";

/// A phone a game's scripts are compiled for.
#[derive(Clone, Debug)]
pub struct Phone {
    /// .NET's runtime identifier for it: `iossimulator-arm64`, `ios-arm64` or
    /// `linux-bionic-arm64`.
    pub rid: String,
    /// For Android, the NDK's folder of compilers (`toolchains/llvm/prebuilt/HOST/bin`).
    pub tools: Option<PathBuf>,
}

impl Phone {
    /// Whether it is one of Apple's.
    fn apple(&self) -> bool {
        self.rid.starts_with("ios")
    }

    /// The package of the phone's own runtime, which no SDK has beside it.
    pub(super) fn runtime_pack(&self) -> String {
        format!("Microsoft.NETCore.App.Runtime.NativeAOT.{}", self.rid)
    }

    /// What the project of the library sets for the phone, inside its `PropertyGroup`: a
    /// shared library of the phone's runtime pack, on iOS named as its framework.
    /// `PublishAotUsingRuntimePack` with a general (not OS-specific) target framework is the
    /// documented way to Native AOT on iOS-like platforms:
    /// <https://learn.microsoft.com/dotnet/core/deploying/native-aot/ios-like-platforms>.
    pub(super) fn properties(&self) -> String {
        let mut set = String::from(
            "    <NativeLib>Shared</NativeLib>\n    <PublishAotUsingRuntimePack>true</PublishAotUsingRuntimePack>\n",
        );
        if self.apple() {
            set.push_str(&format!(
                "    <SharedLibraryInstallName>@rpath/{FRAMEWORK}.framework/{FRAMEWORK}</SharedLibraryInstallName>\n"
            ));
        }
        set
    }

    /// What the project of the library adds to its link, inside its `ItemGroup`: for
    /// Android, segments aligned for 16 KB memory pages, as the player's are (`frost_cli`'s
    /// `export/mobile.rs`). A phone with 16 KB pages loads no library aligned to less and
    /// Google Play refuses an apk that has one; NDK r28 and later link so by default and an
    /// older one is told to. The export reads the library that comes out and refuses one
    /// that is not (E0553), whatever .NET's own targets did with these.
    pub(super) fn linking(&self) -> &'static str {
        if self.apple() {
            return "";
        }
        "    <LinkerArg Include=\"-Wl,-z,max-page-size=16384\" />\n    <LinkerArg Include=\"-Wl,-z,common-page-size=16384\" />\n"
    }

    /// The `PATH` .NET's targets are run with: for Android the NDK's compilers first, whose
    /// `clang` links the library (and `llvm-objcopy` strips it).
    pub(super) fn path(&self) -> Option<std::ffi::OsString> {
        let tools = self.tools.as_ref()?;
        let rest = std::env::var_os("PATH").unwrap_or_default();
        std::env::join_paths(std::iter::once(tools.clone()).chain(std::env::split_paths(&rest))).ok()
    }

    /// The library's file as .NET writes it.
    pub(super) fn built(&self) -> &'static str {
        if self.apple() {
            "libScripts.dylib"
        } else {
            "libScripts.so"
        }
    }

    /// Refuses an SDK whose Native AOT is of another version than [`NATIVE_AOT`].
    pub(super) fn pinned(&self, version: &str) -> Result<(), String> {
        match version == NATIVE_AOT {
            true => Ok(()),
            false => Err(format!(
                "a game in C# is compiled for a phone with .NET's Native AOT {NATIVE_AOT}, and this .NET SDK has {version}: install the .NET SDK of {NATIVE_AOT} (11.0.1xx), whose compiler matches the phone's runtime package {} {NATIVE_AOT}",
                self.runtime_pack()
            )),
        }
    }
}

/// Whether the package `name` at `version` is kept in the packages folder `packages`, as
/// NuGet keeps it (its name in small letters), so that a restore reads it from there.
pub(super) fn cached(packages: &Path, name: &str, version: &str) -> bool {
    packages.join(name.to_lowercase()).join(version).join(".nupkg.metadata").is_file()
}

/// Puts the library `built` into the app at `app` where the phone loads it from, and gives
/// each file written, as its path in the app, with its size.
pub(super) fn keep(phone: &Phone, built: &Path, app: &Path) -> Result<Vec<(String, u64)>, String> {
    let wrote =
        |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", super::slashed(at));
    let put = |name: &str, from: Option<&Path>, text: &str| -> Result<(String, u64), String> {
        let to = app.join(name);
        fs::create_dir_all(to.parent().unwrap_or(app)).map_err(|error| wrote(&to, error))?;
        let bytes = match from {
            Some(from) => fs::copy(from, &to),
            None => fs::write(&to, text).map(|()| text.len() as u64),
        };
        Ok((name.to_owned(), bytes.map_err(|error| wrote(&to, error))?))
    };
    if !phone.apple() {
        return Ok(vec![put(super::names::PHONE[1], Some(built), "")?]);
    }
    let folder = format!("Frameworks/{FRAMEWORK}.framework");
    let platform = if phone.rid.starts_with("iossimulator") { "iPhoneSimulator" } else { "iPhoneOS" };
    Ok(vec![
        put(&format!("{folder}/{FRAMEWORK}"), Some(built), "")?,
        put(
            &format!("{folder}/Info.plist"),
            None,
            &framework_plist(FRAMEWORK, "dev.coldwave.scripts", platform),
        )?,
    ])
}

/// The `Info.plist` of the framework `name` with the identifier `id`: what the system reads
/// of a framework embedded in an app.
pub(super) fn framework_plist(name: &str, id: &str, platform: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>{name}</string>
  <key>CFBundleIdentifier</key><string>{id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundlePackageType</key><string>FMWK</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleSupportedPlatforms</key><array><string>{platform}</string></array>
  <key>MinimumOSVersion</key><string>{ios}</string>
</dict>
</plist>
"#,
        ios = crate::IOS_VERSION
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn android() -> Phone {
        Phone { rid: "linux-bionic-arm64".to_owned(), tools: Some(PathBuf::from("/ndk/bin")) }
    }

    fn simulator() -> Phone {
        Phone { rid: "iossimulator-arm64".to_owned(), tools: None }
    }

    #[test]
    fn a_phone_s_library_is_shared_of_its_own_runtime_and_android_s_is_linked_by_the_ndk() {
        let ios = simulator().properties();
        assert!(ios.contains("<NativeLib>Shared</NativeLib>"), "{ios}");
        assert!(ios.contains("<PublishAotUsingRuntimePack>true</PublishAotUsingRuntimePack>"), "{ios}");
        assert!(ios.contains("@rpath/ColdwaveScripts.framework/ColdwaveScripts"), "{ios}");
        assert!(!android().properties().contains("InstallName"));
        // Android's library is linked for 16 KB pages; an iPhone's linker has its own.
        assert!(android().linking().contains("<LinkerArg Include=\"-Wl,-z,max-page-size=16384\" />"));
        assert!(android().linking().contains("-Wl,-z,common-page-size=16384"));
        assert_eq!(simulator().linking(), "");
        assert!(simulator().path().is_none());
        let path = android().path().unwrap();
        assert_eq!(std::env::split_paths(&path).next().unwrap(), PathBuf::from("/ndk/bin"));
        assert_eq!(simulator().runtime_pack(), "Microsoft.NETCore.App.Runtime.NativeAOT.iossimulator-arm64");
    }

    #[test]
    fn an_sdk_of_another_native_aot_is_refused_naming_the_one_wanted() {
        assert!(simulator().pinned(NATIVE_AOT).is_ok());
        let refused = android().pinned("11.0.2").unwrap_err();
        assert!(refused.contains("Native AOT 11.0.0, and this .NET SDK has 11.0.2"), "{refused}");
        assert!(
            refused.contains("Microsoft.NETCore.App.Runtime.NativeAOT.linux-bionic-arm64 11.0.0"),
            "{refused}"
        );
    }

    #[test]
    fn the_library_goes_where_each_phone_loads_an_app_s_own_code_from() {
        let app = frost_platform::test_folder().join(format!("frost-phone-app-{}", std::process::id()));
        let _ = fs::remove_dir_all(&app);
        fs::create_dir_all(&app).unwrap();
        let built = app.join("built");
        fs::write(&built, "code").unwrap();
        let ios = keep(&simulator(), &built, &app).unwrap();
        let names: Vec<&str> = ios.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Frameworks/ColdwaveScripts.framework/ColdwaveScripts",
                "Frameworks/ColdwaveScripts.framework/Info.plist"
            ]
        );
        assert_eq!(super::super::names::PHONE[0], format!("@executable_path/{}", names[0]));
        let plist = fs::read_to_string(app.join(names[1])).unwrap();
        assert!(plist.contains("<string>FMWK</string>") && plist.contains("iPhoneSimulator"), "{plist}");
        let apk = keep(&android(), &built, &app).unwrap();
        assert_eq!(apk, [("libvenscripts.so".to_owned(), 4)]);
        fs::remove_dir_all(&app).unwrap();
    }

    #[test]
    fn a_runtime_kept_in_the_cache_is_read_from_there() {
        let packages =
            frost_platform::test_folder().join(format!("frost-phone-packages-{}", std::process::id()));
        let _ = fs::remove_dir_all(&packages);
        let name = simulator().runtime_pack();
        assert!(!cached(&packages, &name, "11.0.0"));
        let folder = packages.join(name.to_lowercase()).join("11.0.0");
        fs::create_dir_all(&folder).unwrap();
        assert!(!cached(&packages, &name, "11.0.0"), "a folder NuGet did not finish is not a package");
        fs::write(folder.join(".nupkg.metadata"), "{}").unwrap();
        assert!(cached(&packages, &name, "11.0.0"));
        assert!(!cached(&packages, &name, "11.0.1"));
        fs::remove_dir_all(&packages).unwrap();
    }
}
