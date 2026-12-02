//! Windows, Linux and macOS: controllers through SDL3's gamepad subsystem, its events read once a frame. SDL has no
//! window of its own here (winit owns the window and the event loop), only the gamepad side; it names the buttons by
//! position and knows most pads' makers, for the button prompts.

use std::{collections::HashMap, ffi::CStr};

use indexmap::IndexMap;
use sdl3_sys::everything::*;
use tracing::{error, info};

use crate::{
    inputs::{GamepadAxis, GamepadButton, GamepadFamily, PadButton},
    raw_input_state::UnifiedGamepadState,
};

/// SDL's gamepad subsystem, and each open pad's family
pub struct Pads {
    families: HashMap<u32, GamepadFamily>,
}

impl Pads {
    pub fn new() -> Option<Self> {
        // SAFETY: SDL's setup, once, on the main thread
        unsafe {
            // winit handles Ctrl+C and the like; SDL must not take them
            SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1".as_ptr());
            // SDL has no window to tell focus by: the game drops pad input in the background itself
            SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
            if !SDL_InitSubSystem(SDL_INIT_GAMEPAD) {
                error!(
                    "Failed to initialize gamepad input: {}",
                    sdl_str(SDL_GetError())
                );
                return None;
            }
        }
        // pads already plugged in come as added events on the first poll
        Some(Self {
            families: HashMap::new(),
        })
    }

    /// Reads SDL's events into `pads`, by SDL's id; the family of a pad that was just used (a button pressed, a stick
    /// or trigger pushed past halfway), for the button prompts. Out of focus, presses and sticks are dropped
    pub fn poll(
        &mut self,
        pads: &mut IndexMap<u32, UnifiedGamepadState>,
        focused: bool,
    ) -> Option<GamepadFamily> {
        let mut used = None;
        let mut event = SDL_Event::default();
        // SAFETY: SDL is initialized (`new`), and each union field read is the one the event's type names
        while unsafe { SDL_PollEvent(&mut event) } {
            let kind = SDL_EventType(unsafe { event.r#type });
            match kind {
                SDL_EVENT_GAMEPAD_ADDED => {
                    let id = unsafe { event.gdevice.which };
                    if let Some(family) = unsafe { open(id) } {
                        self.families.insert(id.0, family);
                        pads.insert(id.0, UnifiedGamepadState::new());
                    }
                }
                SDL_EVENT_GAMEPAD_REMOVED => {
                    let id = unsafe { event.gdevice.which };
                    unsafe { SDL_CloseGamepad(SDL_GetGamepadFromID(id)) };
                    self.families.remove(&id.0);
                    pads.shift_remove(&id.0);
                }
                SDL_EVENT_GAMEPAD_BUTTON_DOWN | SDL_EVENT_GAMEPAD_BUTTON_UP if focused => {
                    let e = unsafe { event.gbutton };
                    let (Some(pad), Some(button)) = (
                        pads.get_mut(&e.which.0),
                        position(SDL_GamepadButton(e.button.into())),
                    ) else {
                        continue;
                    };
                    pad.buttons[GamepadButton::from_position(button)] = e.down;
                    if e.down {
                        used = self.families.get(&e.which.0).copied();
                    }
                }
                SDL_EVENT_GAMEPAD_AXIS_MOTION if focused => {
                    let e = unsafe { event.gaxis };
                    let Some(pad) = pads.get_mut(&e.which.0) else {
                        continue;
                    };
                    let value = (e.value as f32 / 32767.0).clamp(-1.0, 1.0);
                    // SDL's y points down; triggers, which SDL gives only as axes, are also ZL and ZR
                    let (axis, value, trigger) = match SDL_GamepadAxis(e.axis.into()) {
                        SDL_GAMEPAD_AXIS_LEFTX => (GamepadAxis::LeftStickX, value, None),
                        SDL_GAMEPAD_AXIS_LEFTY => (GamepadAxis::LeftStickY, -value, None),
                        SDL_GAMEPAD_AXIS_RIGHTX => (GamepadAxis::RightStickX, value, None),
                        SDL_GAMEPAD_AXIS_RIGHTY => (GamepadAxis::RightStickY, -value, None),
                        SDL_GAMEPAD_AXIS_LEFT_TRIGGER => (
                            GamepadAxis::LeftTrigger,
                            value,
                            Some(PadButton::LeftTrigger),
                        ),
                        SDL_GAMEPAD_AXIS_RIGHT_TRIGGER => (
                            GamepadAxis::RightTrigger,
                            value,
                            Some(PadButton::RightTrigger),
                        ),
                        _ => continue,
                    };
                    pad.axes[axis] = value;
                    if let Some(button) = trigger {
                        let held = &mut pad.buttons[GamepadButton::from_position(button)];
                        // some slack, so a trigger resting near the line doesn't flicker
                        *held = value > if *held { 0.3 } else { 0.5 };
                    }
                    if value.abs() > 0.5 {
                        used = self.families.get(&e.which.0).copied();
                    }
                }
                _ => {}
            }
        }
        used
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        // SAFETY: closes the pads opened in `poll` and SDL itself; nothing of SDL's is used after this
        unsafe { SDL_Quit() };
    }
}

/// Opens a pad SDL reports and logs it; its family, for the prompts
///
/// SAFETY: SDL's gamepad subsystem is initialized
unsafe fn open(id: SDL_JoystickID) -> Option<GamepadFamily> {
    unsafe {
        let pad = SDL_OpenGamepad(id);
        if pad.is_null() {
            error!("Failed to open a controller: {}", sdl_str(SDL_GetError()));
            return None;
        }
        let name = sdl_str(SDL_GetGamepadName(pad));
        let kind = SDL_GetGamepadType(pad);
        let (vendor, product) = (SDL_GetGamepadVendor(pad), SDL_GetGamepadProduct(pad));
        let family = match kind {
            SDL_GAMEPAD_TYPE_XBOX360 | SDL_GAMEPAD_TYPE_XBOXONE => GamepadFamily::Xbox,
            SDL_GAMEPAD_TYPE_PS3 | SDL_GAMEPAD_TYPE_PS4 | SDL_GAMEPAD_TYPE_PS5 => {
                GamepadFamily::PlayStation
            }
            SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO
            | SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_LEFT
            | SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_RIGHT
            | SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_PAIR => GamepadFamily::Nintendo,
            // 0 is SDL's "unknown"
            _ => GamepadFamily::detect(
                &name,
                Some(vendor).filter(|&v| v != 0),
                Some(product).filter(|&p| p != 0),
            ),
        };
        info!(
            "Controller: {name} (vendor {vendor:04x}, product {product:04x}, SDL type {}) -> {family:?} prompts",
            sdl_str(SDL_GetGamepadStringForType(kind))
        );
        Some(family)
    }
}

/// SDL's button names are by position, as ours are; the rest (guide, paddles, touchpad) aren't used
fn position(button: SDL_GamepadButton) -> Option<PadButton> {
    use PadButton::*;
    Some(match button {
        SDL_GAMEPAD_BUTTON_SOUTH => South,
        SDL_GAMEPAD_BUTTON_EAST => East,
        SDL_GAMEPAD_BUTTON_WEST => West,
        SDL_GAMEPAD_BUTTON_NORTH => North,
        SDL_GAMEPAD_BUTTON_START => Start,
        SDL_GAMEPAD_BUTTON_BACK => Select,
        SDL_GAMEPAD_BUTTON_LEFT_SHOULDER => LeftShoulder,
        SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER => RightShoulder,
        SDL_GAMEPAD_BUTTON_LEFT_STICK => LeftStick,
        SDL_GAMEPAD_BUTTON_RIGHT_STICK => RightStick,
        SDL_GAMEPAD_BUTTON_DPAD_UP => DPadUp,
        SDL_GAMEPAD_BUTTON_DPAD_DOWN => DPadDown,
        SDL_GAMEPAD_BUTTON_DPAD_LEFT => DPadLeft,
        SDL_GAMEPAD_BUTTON_DPAD_RIGHT => DPadRight,
        _ => return None,
    })
}

/// An SDL string, empty when SDL gives none
fn sdl_str(s: *const std::ffi::c_char) -> String {
    if s.is_null() {
        return String::new();
    }
    // SAFETY: SDL's strings are NUL-terminated and live at least until the next SDL call
    unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
}
