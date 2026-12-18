//! The key an apk is signed with, and the Android App Bundle (`.aab`) Google Play takes
//! new apps as: `frost store build android` signs both with the person's own key,
//! which the project names by its keystore and alias (`[android] keystore`, `key`); its
//! password is read from `FROST_KEYSTORE_PASSWORD` by the signing tools themselves, so it
//! is never on a command line, in a file or in a log.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_platform::slashed;

use super::mobile::{on_path, run, with_java, LIBRARY};
use super::written;
use crate::run::RunError;

/// Where the signing tools read a release key's password.
pub(crate) const PASSWORD: &str = "FROST_KEYSTORE_PASSWORD";

/// A key to sign with.
pub(super) struct Signer {
    /// The JDK whose tools sign: its `keytool` and `jarsigner`, and the `java` apksigner runs.
    java: PathBuf,
    keystore: PathBuf,
    alias: String,
    /// The person's own key, whose password is in [`PASSWORD`]; else the export's debug key.
    release: bool,
}

impl Signer {
    /// The debug key the export makes once, kept beside the players.
    pub(super) fn debug(base: &Path, java: &Path) -> Result<Self, RunError> {
        let keystore = base.join("android-debug.keystore");
        if !keystore.is_file() {
            let mut make = Command::new(java.join("bin/keytool"));
            make.args(["-genkeypair", "-keystore"]).arg(&keystore);
            make.args(["-storepass", "android", "-keypass", "android", "-alias", "debug", "-keyalg", "RSA"]);
            make.args(["-keysize", "2048", "-validity", "10000", "-dname", "CN=Coldwave debug key"]);
            run(&mut make, "keytool")?;
        }
        Ok(Signer { java: java.to_owned(), keystore, alias: "debug".into(), release: false })
    }

    /// The person's own key, as the project names it; its password must be set.
    pub(super) fn release(java: &Path, keystore: PathBuf, alias: &str) -> Result<Self, RunError> {
        if !keystore.is_file() {
            return Err(RunError::Signing(format!(
                "the keystore {} that [android] keystore names is not there",
                slashed(&keystore)
            )));
        }
        if std::env::var_os(PASSWORD).is_none() {
            return Err(RunError::Signing(format!(
                "{PASSWORD} is not set: export it in the terminal you build from, for example from the keychain, `export {PASSWORD}=$(security find-generic-password -s release.keystore -w)`"
            )));
        }
        Ok(Signer { java: java.to_owned(), keystore, alias: alias.to_owned(), release: true })
    }

    /// Signs `apk` into `signed` with apksigner.
    pub(super) fn apk(&self, apksigner: &Path, apk: &Path, signed: &Path) -> Result<(), RunError> {
        let mut sign = Command::new(apksigner);
        with_java(&mut sign, &self.java)
            .args(["sign", "--ks"])
            .arg(&self.keystore)
            .args(["--ks-key-alias", &self.alias]);
        match self.release {
            true => sign.args(["--ks-pass", &format!("env:{PASSWORD}")]),
            false => sign.args(["--ks-pass", "pass:android"]),
        };
        run(sign.arg("--out").arg(signed).arg(apk), "apksigner")
    }

    /// Signs a bundle in place with jarsigner, as Google Play takes an upload key's.
    fn bundle(&self, aab: &Path) -> Result<(), RunError> {
        let mut sign = Command::new(self.java.join("bin/jarsigner"));
        sign.arg("-keystore").arg(&self.keystore);
        match self.release {
            true => sign.args(["-storepass:env", PASSWORD]),
            false => sign.args(["-storepass", "android"]),
        };
        run(
            sign.args(["-sigalg", "SHA256withRSA", "-digestalg", "SHA-256"]).arg(aab).arg(&self.alias),
            "jarsigner",
        )
    }

    /// The key's SHA-256 fingerprint, as a store shows it, read with keytool.
    pub(super) fn fingerprint(&self) -> Option<String> {
        let mut list = Command::new(self.java.join("bin/keytool"));
        list.args(["-list", "-v", "-keystore"]).arg(&self.keystore).args(["-alias", &self.alias]);
        match self.release {
            true => list.args(["-storepass:env", PASSWORD]),
            false => list.args(["-storepass", "android"]),
        };
        let output = list.output().ok().filter(|output| output.status.success())?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.lines().find_map(|line| line.trim().strip_prefix("SHA256:").map(|print| print.trim().to_owned()))
    }

    pub(super) fn alias(&self) -> &str {
        &self.alias
    }
}

/// The Android SDK's tools a bundle is made with.
struct Tools<'a> {
    aapt2: PathBuf,
    jar: &'a Path,
    bundletool: PathBuf,
}

/// A store build's `.aab`, signed with the person's key: its file's name in `out`, after
/// the apk's parts in `parts` were made with the SDK's `build_tools`, signed with Java's
/// tools (`java`, a JDK's home).
#[allow(clippy::too_many_arguments)]
pub(super) fn store(
    build_tools: &Path,
    java: &Path,
    jar: &Path,
    parts: &Path,
    signer: &Signer,
    out: &Path,
    name: &str,
    scripts: &[(String, u64)],
) -> Result<String, RunError> {
    let bundletool = on_path("bundletool").ok_or_else(|| RunError::NoAndroidSdk {
        missing: "bundletool, which makes the .aab, is not on PATH: `brew install bundletool`, or its jar from https://github.com/google/bundletool/releases".into(),
    })?;
    let tools = Tools { aapt2: build_tools.join("aapt2"), jar, bundletool };
    let names: Vec<String> = scripts.iter().map(|(file, _)| file.clone()).collect();
    aab(parts, &tools, signer, java, out, name, &names)?;
    let print = signer.fingerprint().unwrap_or_else(|| "not read".into());
    println!("signed with {} (SHA-256 {print})", signer.alias());
    Ok(format!("{name}.aab"))
}

/// Makes `out/NAME.aab` from the parts the apk was made of in `parts` (its manifest, its
/// compiled resources `res.zip`, `assets/` and the libraries in `lib/arm64-v8a`, already
/// stripped and checked), signs it and has bundletool validate it.
fn aab(
    parts: &Path,
    tools: &Tools,
    signer: &Signer,
    java: &Path,
    out: &Path,
    name: &str,
    libraries: &[String],
) -> Result<PathBuf, RunError> {
    let (api, target) = (super::ANDROID_API.to_string(), super::ANDROID_TARGET_API.to_string());
    // A bundle's resources are protocol buffers, which aapt2 writes with --proto-format.
    let mut link = Command::new(&tools.aapt2);
    link.args([
        "link",
        "--proto-format",
        "-o",
        "proto.zip",
        "--manifest",
        "AndroidManifest.xml",
        "-A",
        "assets",
        "-I",
    ]);
    link.arg(tools.jar).args(["--min-sdk-version", &api, "--target-sdk-version", &target, "res.zip"]);
    run(link.current_dir(parts), "aapt2 link --proto-format")?;
    // The base module: the manifest under manifest/, the rest where the apk has it.
    let module = parts.join("module");
    if module.exists() {
        fs::remove_dir_all(&module).map_err(written(&module))?;
    }
    run(Command::new("unzip").args(["-q", "proto.zip", "-d", "module"]).current_dir(parts), "unzip")?;
    fs::create_dir_all(module.join("manifest")).map_err(written(&module))?;
    fs::rename(module.join("AndroidManifest.xml"), module.join("manifest/AndroidManifest.xml"))
        .map_err(written(&module))?;
    let lib = module.join("lib/arm64-v8a");
    fs::create_dir_all(&lib).map_err(written(&lib))?;
    for file in std::iter::once(LIBRARY).chain(libraries.iter().map(String::as_str)) {
        let from = parts.join("lib/arm64-v8a").join(file);
        fs::copy(&from, lib.join(file)).map_err(written(&from))?;
    }
    let _ = fs::remove_file(parts.join("base.zip"));
    run(Command::new("zip").args(["-q", "-r", "-D", "../base.zip", "."]).current_dir(&module), "zip")?;
    // The libraries stay stored and on 16 KB in the apks Google Play makes from it, as in
    // the apk the export makes, so a phone of either page size loads them in place.
    fs::write(parts.join("bundle.json"), BUNDLE_CONFIG).map_err(written(parts))?;
    fs::create_dir_all(out).map_err(written(out))?;
    // bundletool runs in `parts`, so the bundle is named by its whole path.
    let aab = fs::canonicalize(out).map_err(written(out))?.join(format!("{name}.aab"));
    let mut build = Command::new(&tools.bundletool);
    with_java(&mut build, java).args([
        "build-bundle",
        "--modules=base.zip",
        "--config=bundle.json",
        "--overwrite",
        "--output",
    ]);
    run(build.arg(&aab).current_dir(parts), "bundletool build-bundle")?;
    signer.bundle(&aab)?;
    let mut validate = Command::new(&tools.bundletool);
    run(with_java(&mut validate, java).args(["validate", "--bundle"]).arg(&aab), "bundletool validate")?;
    Ok(aab)
}

/// bundletool's configuration of the bundle.
const BUNDLE_CONFIG: &str =
    r#"{"optimizations":{"uncompressNativeLibraries":{"enabled":true,"alignment":"PAGE_ALIGNMENT_16K"}}}"#;
