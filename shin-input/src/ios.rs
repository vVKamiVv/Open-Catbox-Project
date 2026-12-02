//! iOS: controllers through Apple's GameController framework (gilrs has no backend there), read once a frame. Apple
//! names the face buttons by position as gilrs does (A at the bottom, B on the right, X on the left, Y on top), so
//! they map through [`GamepadButton::from_gilrs`] like any other pad's, with the same bottom-confirms setting.

use gilrs::Button;
use objc2_game_controller::{GCController, GCControllerButtonInput, GCDevice as _};

use crate::{
    inputs::{GamepadAxis, GamepadButton, GamepadFamily},
    raw_input_state::UnifiedGamepadState,
};

/// Reads every connected controller into `pad` (fused, as the other pads are); the family of one that was just used
/// (a button pressed, a stick pushed past halfway), for the button prompts
pub fn poll(pad: &mut UnifiedGamepadState) -> Option<GamepadFamily> {
    let before = std::mem::replace(pad, UnifiedGamepadState::new());
    // the sticks' virtual keys keep their state: they switch with some slack around their threshold
    pad.virtual_keys = before.virtual_keys;
    let mut used = None;
    // SAFETY: GameController's getters, called on the main thread, where the game reads its input
    unsafe {
        for controller in GCController::controllers().iter() {
            let Some(gamepad) = controller.extendedGamepad() else {
                continue;
            };
            let dpad = gamepad.dpad();
            let mut buttons: Vec<(Button, objc2::rc::Retained<GCControllerButtonInput>)> = vec![
                (Button::South, gamepad.buttonA()),
                (Button::East, gamepad.buttonB()),
                (Button::West, gamepad.buttonX()),
                (Button::North, gamepad.buttonY()),
                (Button::LeftTrigger, gamepad.leftShoulder()),
                (Button::RightTrigger, gamepad.rightShoulder()),
                (Button::LeftTrigger2, gamepad.leftTrigger()),
                (Button::RightTrigger2, gamepad.rightTrigger()),
                (Button::Start, gamepad.buttonMenu()),
                (Button::DPadUp, dpad.up()),
                (Button::DPadDown, dpad.down()),
                (Button::DPadLeft, dpad.left()),
                (Button::DPadRight, dpad.right()),
            ];
            buttons.extend(gamepad.buttonOptions().map(|b| (Button::Select, b)));
            buttons.extend(
                gamepad
                    .leftThumbstickButton()
                    .map(|b| (Button::LeftThumb, b)),
            );
            buttons.extend(
                gamepad
                    .rightThumbstickButton()
                    .map(|b| (Button::RightThumb, b)),
            );

            let mut just_used = false;
            for (button, input) in buttons {
                let Some(button) = GamepadButton::from_gilrs(button) else {
                    continue;
                };
                if input.isPressed() {
                    just_used |= !before.buttons[button];
                    pad.buttons[button] = true;
                }
            }
            let (left, right) = (gamepad.leftThumbstick(), gamepad.rightThumbstick());
            let axes = [
                (GamepadAxis::LeftStickX, left.xAxis().value()),
                (GamepadAxis::LeftStickY, left.yAxis().value()),
                (GamepadAxis::RightStickX, right.xAxis().value()),
                (GamepadAxis::RightStickY, right.yAxis().value()),
                (GamepadAxis::LeftTrigger, gamepad.leftTrigger().value()),
                (GamepadAxis::RightTrigger, gamepad.rightTrigger().value()),
            ];
            for (axis, value) in axes {
                let stick = !matches!(axis, GamepadAxis::LeftTrigger | GamepadAxis::RightTrigger);
                just_used |= stick && value.abs() > 0.5 && before.axes[axis].abs() <= 0.5;
                // the stronger push wins when two controllers are used at once
                if value.abs() > pad.axes[axis].abs() {
                    pad.axes[axis] = value;
                }
            }
            if just_used {
                let name = format!(
                    "{} {}",
                    controller
                        .vendorName()
                        .map(|n| n.to_string())
                        .unwrap_or_default(),
                    controller.productCategory()
                );
                used = Some(GamepadFamily::detect(&name, None, None));
            }
        }
    }
    used
}
