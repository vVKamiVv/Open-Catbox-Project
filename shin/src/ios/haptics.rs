//! iOS: haptics, a tap felt with each of the game's menu sounds (`audio/sys_se.rs`): a tick for moving between items
//! and turning pages, a light tap for choosing, a soft one for going back, and the error buzz. The Advanced tab's
//! "Vibration" turns them off; they are left out while a controller is in use.

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_ui_kit::{
    UIImpactFeedbackGenerator, UIImpactFeedbackStyle, UINotificationFeedbackGenerator,
    UINotificationFeedbackType, UISelectionFeedbackGenerator,
};

/// The tap for the system sound `name` (as `sysse.bin` names it); nothing for the others, or off the main thread
pub fn for_sound(name: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // deprecated in iOS 17.5 for one tied to a view, which is not there before it (the app runs from iOS 15)
    #[allow(deprecated)]
    let impact = |style| {
        UIImpactFeedbackGenerator::initWithStyle(UIImpactFeedbackGenerator::alloc(mtm), style)
            .impactOccurred();
    };
    match name {
        "move" | "cursor" | "select" | "page" => {
            UISelectionFeedbackGenerator::new(mtm).selectionChanged();
        }
        "decide" | "son" => impact(UIImpactFeedbackStyle::Light),
        "cancel" | "close" => impact(UIImpactFeedbackStyle::Soft),
        "error" => UINotificationFeedbackGenerator::new(mtm)
            .notificationOccurred(UINotificationFeedbackType::Error),
        _ => {}
    }
}
