//! iOS: haptics, a tap felt with each of the game's menu sounds (`audio/sys_se.rs`): a tick for moving between items
//! and turning pages, a light tap for choosing, a soft one for going back, and the error buzz. With a controller in
//! hand the controller rumbles instead, for choosing and errors only ([`rumble_for_sound`]). The Advanced tab's
//! "Vibration" turns both off.

use std::cell::RefCell;

use objc2::{AllocAnyThread, MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_core_haptics::{
    CHHapticEngine, CHHapticEvent, CHHapticEventParameter, CHHapticEventParameterIDHapticIntensity,
    CHHapticEventTypeHapticContinuous, CHHapticPattern, CHHapticPatternPlayer as _,
};
use objc2_foundation::NSArray;
use objc2_game_controller::{GCController, GCHapticsLocalityDefault};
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

/// With a controller: a short rumble from the controller last used for choosing, a strong one for an error; none for
/// moving, which would buzz all through a menu
pub fn rumble_for_sound(name: &str) {
    let strength = match name {
        "decide" | "son" => 0.5,
        "error" => 1.0,
        _ => return,
    };
    thread_local! {
        /// The controller's haptic engine, made once for it
        static ENGINE: RefCell<Option<(Retained<GCController>, Retained<CHHapticEngine>)>> =
            const { RefCell::new(None) };
    }
    // SAFETY: GameController's and CoreHaptics' calls, as Apple's documentation makes them, on the main thread
    unsafe {
        let Some(controller) = GCController::current() else {
            return;
        };
        ENGINE.with_borrow_mut(|engine| {
            if engine
                .as_ref()
                .is_none_or(|(made_for, _)| *made_for != controller)
            {
                *engine = controller
                    .haptics()
                    .and_then(|haptics| haptics.createEngineWithLocality(GCHapticsLocalityDefault))
                    .map(|made| (controller.clone(), made));
            }
            let Some((_, engine)) = engine else {
                return;
            };
            // the system stops it in the background; starting a running one does nothing
            if engine.startAndReturnError().is_err() {
                return;
            }
            let strength = CHHapticEventParameter::initWithParameterID_value(
                CHHapticEventParameter::alloc(),
                CHHapticEventParameterIDHapticIntensity,
                strength,
            );
            // controllers play continuous events; a tenth of a second is felt as one bump
            let event = CHHapticEvent::initWithEventType_parameters_relativeTime_duration(
                CHHapticEvent::alloc(),
                CHHapticEventTypeHapticContinuous,
                &NSArray::from_retained_slice(&[strength]),
                0.0,
                0.1,
            );
            let pattern = CHHapticPattern::initWithEvents_parameters_error(
                CHHapticPattern::alloc(),
                &NSArray::from_retained_slice(&[event]),
                &NSArray::new(),
            );
            if let Ok(player) =
                pattern.and_then(|pattern| engine.createPlayerWithPattern_error(&pattern))
            {
                let _ = player.startAtTime_error(0.0);
            }
        });
    }
}
