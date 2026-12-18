//! A device's screen, for `frost devices --json`: what an editor needs to draw the
//! phone around a game's frame. `{w, h, scale, corner, cutout}`: the screen upright in
//! pixels, pixels to a point (iOS) or to a density-independent pixel (Android), the radius
//! of its corners in pixels, and what is cut out of it at the top, each null where the
//! system does not say.
//!
//! An iOS simulator's and an iPhone's come from Xcode's profile of that model
//! (`capabilities.plist` of its `.simdevicetype`, found by `xcrun simctl list devicetypes`),
//! the same file the simulator itself is drawn from: its first integrated display. An
//! Android device's are asked of the device: `wm size`, `wm density`, and what
//! `dumpsys display` says of its rounded corners and its cutout.

use std::path::Path;
use std::process::{Command, Stdio};

/// What is cut out of the top of a screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cutout {
    /// An iPhone's Dynamic Island; its shape is the system's.
    Island,
    /// The rectangle the system keeps clear around a camera hole or a notch, in pixels
    /// from the top left of the screen upright.
    Rect { x: u32, y: u32, w: u32, h: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Screen {
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) scale: f64,
    pub(crate) corner: Option<u32>,
    pub(crate) cutout: Option<Cutout>,
}

impl Screen {
    pub(crate) fn json(screen: Option<&Screen>) -> serde_json::Value {
        let Some(screen) = screen else { return serde_json::Value::Null };
        let cutout = match &screen.cutout {
            None => serde_json::Value::Null,
            Some(Cutout::Island) => {
                serde_json::json!({"kind": "island", "x": null, "y": null, "w": null, "h": null})
            }
            Some(Cutout::Rect { x, y, w, h }) => {
                serde_json::json!({"kind": "rect", "x": x, "y": y, "w": w, "h": h})
            }
        };
        serde_json::json!({"w": screen.w, "h": screen.h, "scale": screen.scale, "corner": screen.corner,
            "cutout": cutout})
    }
}

/// The screen of an Xcode device profile, from its `capabilities.plist` as JSON: the first
/// integrated display, its corner radius given in points.
pub(crate) fn apple(capabilities: &serde_json::Value) -> Option<Screen> {
    let all = &capabilities["capabilities"];
    let display =
        all["displays"].as_array()?.iter().find(|display| display["displayType"] == "integrated")?;
    let (w, h) = (display["width"].as_u64()? as u32, display["height"].as_u64()? as u32);
    let scale = display["scale"].as_f64().unwrap_or(1.0);
    let points = display["cornerRadiusUL"].as_f64().or(all["DeviceCornerRadius"].as_f64());
    let cutout = (all["DeviceSupportsDynamicIsland"] == true).then_some(Cutout::Island);
    Some(Screen {
        w: w.min(h),
        h: w.max(h),
        scale,
        corner: points.map(|r| (r * scale).round() as u32),
        cutout,
    })
}

/// Xcode's device profiles: each model identifier (`iPhone19,2`) and simulator device type
/// with the folder of its profile, from `xcrun simctl list devicetypes -j`.
pub(crate) fn profiles(devicetypes: &serde_json::Value) -> Vec<(String, String, String)> {
    let Some(all) = devicetypes["devicetypes"].as_array() else { return Vec::new() };
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    all.iter()
        .map(|t| (text(&t["modelIdentifier"]), text(&t["identifier"]), text(&t["bundlePath"])))
        .collect()
}

/// The booted simulators by the name `frost devices` gives them (`iPhone 17 (iOS 26.5)`)
/// with their device type, from `xcrun simctl list devices booted -j`.
pub(crate) fn booted(devices: &serde_json::Value) -> Vec<(String, String)> {
    let Some(runtimes) = devices["devices"].as_object() else { return Vec::new() };
    let mut found = Vec::new();
    for (runtime, list) in runtimes {
        // com.apple.CoreSimulator.SimRuntime.iOS-26-5: iOS 26.5
        let system = runtime.rsplit('.').next().unwrap_or_default().replacen('-', " ", 1).replace('-', ".");
        for device in list.as_array().into_iter().flatten().filter(|device| device["state"] == "Booted") {
            let name = device["name"].as_str().unwrap_or_default();
            let kind = device["deviceTypeIdentifier"].as_str().unwrap_or_default();
            found.push((format!("{name} ({system})"), kind.to_owned()));
        }
    }
    found
}

/// What Xcode knows of Apple's screens, read once for a listing.
pub(crate) struct Apple {
    profiles: Vec<(String, String, String)>,
    booted: Vec<(String, String)>,
}

impl Apple {
    pub(crate) fn read() -> Apple {
        let json = |args: &[&str]| {
            Command::new("xcrun")
                .args(args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
                .and_then(|output| serde_json::from_slice(&output.stdout).ok())
                .unwrap_or(serde_json::Value::Null)
        };
        Apple {
            profiles: profiles(&json(&["simctl", "list", "devicetypes", "-j"])),
            booted: booted(&json(&["simctl", "list", "devices", "booted", "-j"])),
        }
    }

    fn of_profile(folder: &str) -> Option<Screen> {
        let file = Path::new(folder).join("Contents/Resources/capabilities.plist");
        let output = Command::new("plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(file)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        apple(&serde_json::from_slice(&output.stdout).ok()?)
    }

    /// The screen of a booted simulator, by the name `frost devices` gives it.
    pub(crate) fn simulator(&self, name: &str) -> Option<Screen> {
        let (_, kind) = self.booted.iter().find(|(named, _)| named == name)?;
        let (_, _, folder) = self.profiles.iter().find(|(_, identifier, _)| identifier == kind)?;
        Self::of_profile(folder)
    }

    /// The screen of an iPhone by its model identifier (`iPhone19,2`).
    pub(crate) fn model(&self, product: &str) -> Option<Screen> {
        let (_, _, folder) =
            self.profiles.iter().find(|(model, _, _)| !product.is_empty() && model == product)?;
        Self::of_profile(folder)
    }
}

/// The first `W x H` after `prefix` on a line of `wm size`; an override (a size a person or
/// a test set) is what apps are given, so it wins over the physical size.
pub(crate) fn wm_size(text: &str) -> Option<(u32, u32)> {
    let size = |prefix: &str| {
        let line = text.lines().find_map(|line| line.trim().strip_prefix(prefix))?;
        let (w, h) = line.trim().split_once('x')?;
        Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
    };
    size("Override size:").or_else(|| size("Physical size:"))
}

/// The density of `wm density`, the override first, as pixels to a density-independent
/// pixel (160 dots an inch is 1).
pub(crate) fn wm_density(text: &str) -> Option<f64> {
    let density = |prefix: &str| -> Option<f64> {
        text.lines().find_map(|line| line.trim().strip_prefix(prefix))?.trim().parse().ok()
    };
    density("Override density:").or_else(|| density("Physical density:")).map(|dpi| dpi / 160.0)
}

/// The numbers after each `key` in a text, in order.
fn numbers_after<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = u32> + 'a {
    text.match_indices(key).filter_map(move |(at, _)| {
        let rest = &text[at + key.len()..];
        let digits: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    })
}

/// The corner radius and the cutout of the built-in display, from `dumpsys display`: on the
/// first line that gives either (its `DisplayDeviceInfo`), the largest `radius=` of its
/// `RoundedCorners`, and the first non-empty bounding rectangle of its `DisplayCutout`
/// (`Rect(480, 0 - 625, 136)`: left, top, right, bottom).
pub(crate) fn display(text: &str) -> (Option<u32>, Option<Cutout>) {
    let Some(info) =
        text.lines().find(|line| line.contains("RoundedCorners{") || line.contains("boundingRect="))
    else {
        return (None, None);
    };
    let corner = numbers_after(info, "radius=").max().filter(|radius| *radius > 0);
    let cutout = info.find("boundingRect=").and_then(|at| {
        let mut rest = &info[at..];
        while let Some(start) = rest.find("Rect(") {
            let inside = &rest[start + 5..];
            let end = inside.find(')')?;
            let numbers: Vec<u32> =
                inside[..end].split([',', '-']).filter_map(|part| part.trim().parse().ok()).collect();
            if let [left, top, right, bottom] = numbers[..] {
                if right > left && bottom > top {
                    return Some(Cutout::Rect { x: left, y: top, w: right - left, h: bottom - top });
                }
            }
            rest = &inside[end..];
        }
        None
    });
    (corner, cutout)
}

/// An Android device's screen, asked of it by `adb -s SERIAL shell`.
pub(crate) fn android(adb: &Path, serial: &str) -> Option<Screen> {
    let ask = |args: &[&str]| {
        Command::new(adb)
            .args(["-s", serial, "shell"])
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
            .unwrap_or_default()
    };
    let (w, h) = wm_size(&ask(&["wm", "size"]))?;
    let scale = wm_density(&ask(&["wm", "density"])).unwrap_or(1.0);
    let (corner, cutout) = display(&ask(&["dumpsys", "display"]));
    Some(Screen { w: w.min(h), h: w.max(h), scale, corner, cutout })
}
