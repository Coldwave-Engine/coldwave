//! iPhone: one buzz in the player's hand, by UIKit's feedback generators.
//!
//! The binding `winit` is built on (`objc2-ui-kit`, made from Apple's own headers) declares
//! every message to UIKit `unsafe`, which is why this file allows it: no signature is
//! written by hand here. What crosses into it is one of the six kinds, and what it makes
//! is let go of before it returns. The system says what each kind feels like, and does
//! nothing where the person turned haptics off, or on a device with nothing to buzz.
#![allow(unsafe_code)]

use frost_core::Haptic;
use objc2_foundation::MainThreadMarker;
use objc2_ui_kit::{
    UIImpactFeedbackGenerator, UIImpactFeedbackStyle, UINotificationFeedbackGenerator,
    UINotificationFeedbackType,
};

/// See [`crate::haptic`]. The game's loop runs on the main thread, UIKit's own; asked on
/// any other, nothing is done.
pub(crate) fn haptic(kind: Haptic) {
    let Some(main) = MainThreadMarker::new() else { return };
    // The one way to a style before iOS 17.5; an exported app runs from iOS 14.
    #[allow(deprecated)]
    // SAFETY: `main` proves this is the main thread, the one thing UIKit asks of a caller.
    // `initWithStyle:` and `impactOccurred` are messages of this class since iOS 10, sent to
    // an object made here, which lives until the statement ends.
    let impact = |style| unsafe {
        UIImpactFeedbackGenerator::initWithStyle(main.alloc(), style).impactOccurred();
    };
    // SAFETY: as above: `new` and `notificationOccurred:`, since iOS 10.
    let notice = |what| unsafe {
        UINotificationFeedbackGenerator::new(main).notificationOccurred(what);
    };
    match kind {
        Haptic::Light => impact(UIImpactFeedbackStyle::Light),
        Haptic::Medium => impact(UIImpactFeedbackStyle::Medium),
        Haptic::Heavy => impact(UIImpactFeedbackStyle::Heavy),
        Haptic::Success => notice(UINotificationFeedbackType::Success),
        Haptic::Warning => notice(UINotificationFeedbackType::Warning),
        Haptic::Error => notice(UINotificationFeedbackType::Error),
    }
}
