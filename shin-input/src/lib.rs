//! Input: the raw state of the keyboard, mouse and gamepads, and per-action states over time.
//!
//! [`RawInputAccumulator`] collects winit's keyboard and mouse events and, on desktop, polls SDL3 for gamepads
//! (`sdl.rs`: buttons, and stick directions as virtual buttons, pressed past 0.7 and released below 0.4; pads are
//! ignored while the window is out of focus); [`RawInputAccumulator::start_frame`] gives the frame's
//! [`RawInputState`], which also records the device used last (for the button prompts). An app's [`Action`] type
//! lowers that state to its actions (the game does it through its bindings table, `shin/src/bindings.rs`), and
//! [`ActionsState`] tracks each action's held, clicked and repeat states. Gamepad buttons are named by the Switch
//! role of their position ([`inputs::GamepadButton`]); the "Confirm button" setting swaps the south and east buttons
//! where they enter ([`inputs::set_bottom_confirms`]).
//!
//! Touch: the first finger acts as the mouse's left button and makes touch the last device (the prompts give way to
//! the touch buttons); a second finger gives [`Pointer::pinch`]. On Android controllers come through winit as keys and
//! axes, named by family from Android's InputDevice (`android.rs`), and Back is `BrowserBack`; on iOS through
//! GameController (`ios.rs`).

pub mod inputs;

mod action;
#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;
mod raw_input_state;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod sdl;

pub use action::{Action, ActionSignal, ActionState, ActionsState, DummyAction};
pub use raw_input_state::{RawInputAccumulator, RawInputState};

/// The mouse as the game sees it: its position on the 1920x1080 canvas (none when outside the canvas) and whether the
/// left button is held
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub position: Option<glam::Vec2>,
    pub held: bool,
    /// Port-only: the position in the same units anywhere on the screen's drawable area, the bars around the
    /// canvas included (x below 0 or past 1920, y above 0 or past 1080 there)
    pub extended: Option<glam::Vec2>,
    /// Port-only: the bars around the canvas, in canvas units
    pub margins: Margins,
    /// Port-only: two fingers down, their middle and the distance between them, in canvas units (the middle may be
    /// outside the canvas)
    pub pinch: Option<(glam::Vec2, f32)>,
}

/// The empty space around the 16:9 canvas, in canvas units (1920 wide): at the sides on wider screens, above and
/// below on taller ones
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Margins {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
