//! Where a game's scripts compiled ahead of time are found, by name: beside a desktop game,
//! and inside a phone's app.

/// Where a game's scripts compiled ahead of time are, from the game's folder: all of them in
/// one library, `csharp/scripts.dylib` on macOS (`.so` on Linux, `.dll` on Windows), with one
/// runtime under them all.
pub fn native_name() -> String {
    format!("csharp/scripts.{}", std::env::consts::DLL_EXTENSION)
}

/// Where a phone's player finds the game's scripts compiled ahead of time, by the names its
/// system's loader takes: in the iOS app's `Frameworks` (`ColdwaveScripts.framework`) and among an
/// Android app's own libraries (`lib/arm64-v8a` of the apk). See `csharp/phone.rs`.
#[cfg(not(feature = "csweb"))]
pub(crate) const PHONE: [&str; 2] =
    ["@executable_path/Frameworks/ColdwaveScripts.framework/ColdwaveScripts", "libvenscripts.so"];
