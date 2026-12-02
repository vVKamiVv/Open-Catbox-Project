use enum_map::{enum_map, EnumMap};
use gilrs::{EventType, GamepadId, Gilrs};
use glam::{vec2, Vec2};
use indexmap::IndexMap;
use petitset::PetitSet;
use tracing::{error, warn};
use winit::{
    event::{DeviceEvent, DeviceId, ElementState, TouchPhase, WindowEvent},
    keyboard::{Key, KeyCode, NamedKey, NativeKey, PhysicalKey},
};

use crate::inputs::{
    GamepadAxis, GamepadButton, GamepadFamily, InputDevice, MouseButton, VirtualGamepadButton,
};

#[derive(Clone)]
pub struct MouseState {
    /// Mouse buttons state, simple state of each button
    pub buttons: EnumMap<MouseButton, bool>,
    pub position: Vec2,
    pub scroll_amount: f32,
}

impl MouseState {
    pub fn new() -> Self {
        Self {
            buttons: enum_map! { _ => false },
            position: vec2(0.0, 0.0),
            scroll_amount: 0.0,
        }
    }
}

#[derive(Clone, Default)]
pub struct UnifiedGamepadState {
    pub buttons: EnumMap<GamepadButton, bool>,
    pub axes: EnumMap<GamepadAxis, f32>,
    pub virtual_keys: EnumMap<VirtualGamepadButton, bool>,
}

impl UnifiedGamepadState {
    pub fn new() -> Self {
        Self {
            buttons: enum_map! { _ => false },
            axes: enum_map! { _ => 0.0 },
            virtual_keys: enum_map! { _ => false },
        }
    }

    fn update_virtual_keys(&mut self) {
        self.virtual_keys = self.virtual_keys.map(|key, prev_state| {
            let (axis, thresholds) = match key {
                VirtualGamepadButton::StickLUp => (GamepadAxis::LeftStickY, (0.4, 0.7)),
                VirtualGamepadButton::StickLDown => (GamepadAxis::LeftStickY, (-0.4, -0.7)),
                VirtualGamepadButton::StickLLeft => (GamepadAxis::LeftStickX, (-0.4, -0.7)),
                VirtualGamepadButton::StickLRight => (GamepadAxis::LeftStickX, (0.4, 0.7)),
                VirtualGamepadButton::StickRUp => (GamepadAxis::RightStickY, (0.4, 0.7)),
                VirtualGamepadButton::StickRDown => (GamepadAxis::RightStickY, (-0.4, -0.7)),
                VirtualGamepadButton::StickRLeft => (GamepadAxis::RightStickX, (-0.4, -0.7)),
                VirtualGamepadButton::StickRRight => (GamepadAxis::RightStickX, (0.4, 0.7)),
            };

            let threshold = if prev_state {
                thresholds.0
            } else {
                thresholds.1
            };
            let matches_threshold = if threshold > 0.0 {
                self.axes[axis] >= threshold
            } else {
                self.axes[axis] <= threshold
            };

            matches_threshold
        });
    }
}

#[derive(Clone)]
pub struct GamepadsState {
    pub gamepads: IndexMap<GamepadId, UnifiedGamepadState>,
    pub unified: UnifiedGamepadState,
}

impl GamepadsState {
    pub fn new() -> Self {
        Self {
            gamepads: IndexMap::new(),
            unified: UnifiedGamepadState::new(),
        }
    }

    pub fn is_held(&self, button: GamepadButton) -> bool {
        self.unified.buttons[button]
    }

    pub fn is_vheld(&self, axis: VirtualGamepadButton) -> bool {
        self.unified.virtual_keys[axis]
    }
}

pub struct RawInputAccumulator {
    gilrs: Option<Gilrs>,
    state: RawInputState,
    /// The finger that drives the pointer, as the left mouse button (the first one down)
    finger: Option<u64>,
    /// A second finger while the first is down, and where it is: the two make a pinch
    second: Option<(u64, Vec2)>,
    /// A controller as winit reports it on Android (gilrs has no backend there): buttons as keys, axes as device
    /// events (the patched winit, `third_party/winit`). On iOS, every controller as GameController reports it
    /// (`ios.rs`)
    android_pad: UnifiedGamepadState,
    /// Android's axis values by its axis number (`AXIS_X` 0 to `AXIS_BRAKE` 23)
    android_axes: [f32; 24],
    /// Each Android device's family, for the prompts
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    android_families: std::collections::HashMap<i32, GamepadFamily>,
}

/// Android's controller key codes (`KEYCODE_BUTTON_*`), named as gilrs names them
fn android_button(code: u32) -> Option<gilrs::Button> {
    use gilrs::Button::*;
    Some(match code {
        96 => South,
        97 => East,
        99 => West,
        100 => North,
        102 => LeftTrigger,
        103 => RightTrigger,
        104 => LeftTrigger2,
        105 => RightTrigger2,
        106 => LeftThumb,
        107 => RightThumb,
        108 => Start,
        109 => Select,
        _ => return None,
    })
}

impl RawInputAccumulator {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            gilrs: match Gilrs::new() {
                Ok(gilrs) => {
                    for (_, pad) in gilrs.gamepads() {
                        log_gamepad(&pad);
                    }
                    Some(gilrs)
                }
                Err(gilrs::Error::NotImplemented(gilrs)) => {
                    warn!("Gamepad input is not implemented on this platform");
                    Some(gilrs)
                }
                Err(err) => {
                    error!("Failed to initialize gamepad input: {:?}", err);
                    None
                }
            },
            state: RawInputState::new(),
            finger: None,
            second: None,
            android_pad: UnifiedGamepadState::new(),
            android_axes: [0.0; 24],
            android_families: Default::default(),
        }
    }

    /// The family of the controller an event came from (Android; elsewhere gilrs tells)
    #[allow(unused_variables)]
    fn pad_family(&mut self, device_id: DeviceId) -> GamepadFamily {
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::DeviceIdExtAndroid as _;
            return crate::android::family(&mut self.android_families, device_id.android_device_id());
        }
        #[allow(unreachable_code)]
        GamepadFamily::Generic
    }

    /// A controller's sticks, triggers and hat on Android (the patched winit sends them as device events, by
    /// Android's axis numbers)
    pub fn on_device_event(&mut self, device_id: DeviceId, event: &DeviceEvent) {
        // elsewhere winit's `Motion` is the mouse's raw movement (axes 0 and 1), which would move the left stick
        if cfg!(not(target_os = "android")) {
            return;
        }
        let &DeviceEvent::Motion { axis, value } = event else {
            return;
        };
        let Some(slot) = self.android_axes.get_mut(axis as usize) else {
            return;
        };
        let value = value as f32;
        *slot = value;
        let a = self.android_axes;
        let pad = &mut self.android_pad;
        pad.axes[GamepadAxis::LeftStickX] = a[0];
        pad.axes[GamepadAxis::LeftStickY] = -a[1]; // Android's y points down
        pad.axes[GamepadAxis::RightStickX] = a[11];
        pad.axes[GamepadAxis::RightStickY] = -a[14];
        // pads report a trigger as LTRIGGER / RTRIGGER, as BRAKE / GAS, or as both
        pad.axes[GamepadAxis::LeftTrigger] = a[17].max(a[23]);
        pad.axes[GamepadAxis::RightTrigger] = a[18].max(a[22]);
        // a D-pad reported as the hat axes
        let hat = [
            (gilrs::Button::DPadLeft, a[15] < -0.5),
            (gilrs::Button::DPadRight, a[15] > 0.5),
            (gilrs::Button::DPadUp, a[16] < -0.5),
            (gilrs::Button::DPadDown, a[16] > 0.5),
        ];
        for (button, held) in hat {
            if let Some(button) = GamepadButton::from_gilrs(button) {
                pad.buttons[button] = held;
            }
        }
        // a stick pushed past halfway, or the hat, makes this pad the one the prompts follow
        if matches!(axis, 0 | 1 | 11 | 14 | 15 | 16) && value.abs() > 0.5 {
            self.state.last_device = InputDevice::Gamepad(self.pad_family(device_id));
        }
    }

    pub fn on_winit_event(&mut self, event: &WindowEvent) {
        let state = &mut self.state;

        match event {
            WindowEvent::KeyboardInput {
                device_id,
                event,
                // On some platforms, winit sends "synthetic" key press events when the window
                // gains or loses focus. These are not implemented on every platform, so we ignore
                // winit's synthetic key pressed and just reset keyboard state on unfocus.
                is_synthetic: false,
                ..
            } => {
                if let Key::Unidentified(NativeKey::Android(code)) = event.logical_key {
                    if let Some(button) = android_button(code) {
                        let pressed = event.state == ElementState::Pressed;
                        if let Some(button) = GamepadButton::from_gilrs(button) {
                            self.android_pad.buttons[button] = pressed;
                        }
                        if pressed {
                            self.state.last_device = InputDevice::Gamepad(self.pad_family(*device_id));
                        }
                        return;
                    }
                }
                let keycode = match event.physical_key {
                    PhysicalKey::Code(keycode) => Some(keycode),
                    // Android's Back button has no physical code in winit, only its meaning
                    PhysicalKey::Unidentified(_)
                        if event.logical_key == Key::Named(NamedKey::BrowserBack) =>
                    {
                        Some(KeyCode::BrowserBack)
                    }
                    PhysicalKey::Unidentified(_) => None,
                };
                if let Some(keycode) = keycode {
                    match event.state {
                        ElementState::Pressed => {
                            // Android sends a controller's D-pad as the arrow keys, so they keep the prompts as they are
                            let arrow = matches!(
                                keycode,
                                KeyCode::ArrowUp
                                    | KeyCode::ArrowDown
                                    | KeyCode::ArrowLeft
                                    | KeyCode::ArrowRight
                            );
                            if !(cfg!(target_os = "android") && arrow) {
                                state.last_device = InputDevice::KeyboardMouse;
                            }
                            state.keyboard.insert(keycode);
                        }
                        ElementState::Released => {
                            state.keyboard.remove(&keycode);
                        }
                    }
                }
            }
            WindowEvent::Focused(false) => {
                state.keyboard.clear();
                // fingers lifted while the window is away never report it, and a stuck finger would block touch
                if self.finger.take().is_some() {
                    state.mouse.buttons[MouseButton::Left] = false;
                }
                self.second = None;
                state.pinch = None;
            }
            WindowEvent::Touch(touch) => {
                let position = vec2(touch.location.x as f32, touch.location.y as f32);
                match touch.phase {
                    // the first finger down is the pointer, as the left mouse button; the gestures do the rest
                    TouchPhase::Started if self.finger.is_none() => {
                        self.finger = Some(touch.id);
                        state.last_device = InputDevice::Touch;
                        state.mouse.position = position;
                        state.mouse.buttons[MouseButton::Left] = true;
                    }
                    TouchPhase::Moved if self.finger == Some(touch.id) => {
                        state.mouse.position = position;
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled if self.finger == Some(touch.id) => {
                        self.finger = None;
                        state.mouse.position = position;
                        state.mouse.buttons[MouseButton::Left] = false;
                    }
                    TouchPhase::Started if self.second.is_none() => {
                        self.second = Some((touch.id, position));
                    }
                    TouchPhase::Moved => {
                        if let Some((id, at)) = &mut self.second
                            && *id == touch.id
                        {
                            *at = position;
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled
                        if self.second.is_some_and(|(id, _)| id == touch.id) =>
                    {
                        self.second = None;
                    }
                    _ => {}
                }
                state.pinch = match (self.finger, self.second) {
                    (Some(_), Some((_, second))) => {
                        let first = state.mouse.position;
                        Some(((first + second) / 2.0, first.distance(second)))
                    }
                    _ => None,
                };
            }
            WindowEvent::CursorMoved { position, .. } => {
                state.mouse.position = vec2(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // press virtual mouse buttons
                // TODO: handle it in a smarter way or smth...
                let amount = match delta {
                    &winit::event::MouseScrollDelta::LineDelta(_x, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => (p.y / 120.0) as f32, /* this value is windows-specific */
                };

                state.last_device = InputDevice::KeyboardMouse;
                if amount > 0.0 {
                    state.mouse.buttons[MouseButton::WheelUp] = true;
                } else if amount < 0.0 {
                    state.mouse.buttons[MouseButton::WheelDown] = true;
                }
                state.mouse.scroll_amount = amount;
            }
            &WindowEvent::MouseInput { button, state, .. } => {
                if state == ElementState::Pressed {
                    self.state.last_device = InputDevice::KeyboardMouse;
                }
                if let Some(button) = convert_winit_mouse_button(button) {
                    self.state.mouse.buttons[button] = match state {
                        ElementState::Pressed => true,
                        ElementState::Released => false,
                    }
                }
            }
            _ => {
                // don't care about other events
            }
        }
    }

    pub fn start_frame(&mut self) -> RawInputState {
        if let Some(gilrs) = &mut self.gilrs {
            let gamepads = &mut self.state.gamepads;
            while let Some(event) = gilrs.next_event() {
                // a press, or a stick pushed past halfway, makes this pad the device the prompts follow
                let active = match event.event {
                    EventType::ButtonPressed(..) => true,
                    EventType::AxisChanged(axis, value, _) => {
                        GamepadAxis::from_gilrs(axis).is_some() && value.abs() > 0.5
                    }
                    _ => false,
                };
                if let EventType::Connected = event.event {
                    log_gamepad(&gilrs.gamepad(event.id));
                }
                if active {
                    let pad = gilrs.gamepad(event.id);
                    self.state.last_device = InputDevice::Gamepad(GamepadFamily::detect(
                        pad.name(),
                        pad.vendor_id(),
                        pad.product_id(),
                    ));
                }
                let gamepad = gamepads.gamepads.entry(event.id).or_default();
                match event.event {
                    EventType::ButtonPressed(button, _) => {
                        if let Some(button) = GamepadButton::from_gilrs(button) {
                            gamepad.buttons[button] = true;
                        }
                    }
                    EventType::ButtonRepeated(_button, _) => {
                        // we do not handle repeated events, our input system has its own way of synthesizing these
                    }
                    EventType::ButtonReleased(button, _) => {
                        if let Some(button) = GamepadButton::from_gilrs(button) {
                            gamepad.buttons[button] = false;
                        }
                    }
                    EventType::ButtonChanged(_button, _value, _) => {
                        // we do not support analog buttons
                    }
                    EventType::AxisChanged(axis, value, _) => {
                        if let Some(axis) = GamepadAxis::from_gilrs(axis) {
                            gamepad.axes[axis] = value;
                        }
                    }
                    EventType::Connected | EventType::Disconnected => {
                        // reset the state just in case
                        *gamepad = UnifiedGamepadState::new();
                    }
                    EventType::Dropped | EventType::ForceFeedbackEffectCompleted => {
                        // nothing to do here
                    }
                    _ => {
                        // ignore events added in the future
                    }
                }
            }

            #[cfg(target_os = "ios")]
            if let Some(family) = crate::ios::poll(&mut self.android_pad) {
                self.state.last_device = InputDevice::Gamepad(family);
            }

            for (_, gamepad) in &mut gamepads.gamepads {
                gamepad.update_virtual_keys();
            }
            self.android_pad.update_virtual_keys();

            // fuse all gamepads into a single state
            gamepads.unified =
                gamepads
                    .gamepads
                    .values()
                    .chain([&self.android_pad])
                    .fold(UnifiedGamepadState::new(), |acc, gamepad| {
                        UnifiedGamepadState {
                            buttons: acc
                                .buttons
                                .map(|button, value| gamepad.buttons[button] | value),
                            axes: acc.axes.map(|axis, value| gamepad.axes[axis].max(value)),
                            virtual_keys: acc
                                .virtual_keys
                                .map(|key, value| gamepad.virtual_keys[key] | value),
                        }
                    });
        }

        self.state.clone()
    }

    pub fn finish_frame(&mut self) {
        // NOTE: this should be done __after__ everything has handled the events
        self.state.mouse.scroll_amount = 0.0;
        self.state.mouse.buttons[MouseButton::WheelUp] = false;
        self.state.mouse.buttons[MouseButton::WheelDown] = false;
    }
}

#[derive(Clone)]
pub struct RawInputState {
    /// Keyboard state, set of pressed keys
    pub keyboard: PetitSet<KeyCode, 16>,
    pub mouse: MouseState,
    pub gamepads: GamepadsState,
    /// The device a button was last pressed on
    pub last_device: InputDevice,
    /// Two fingers down: their middle and the distance between them, in window pixels
    pub pinch: Option<(Vec2, f32)>,
}

impl RawInputState {
    pub fn new() -> Self {
        Self {
            keyboard: PetitSet::new(),
            mouse: MouseState::new(),
            gamepads: GamepadsState::new(),
            // on a phone, touch until a key or a pad is pressed
            last_device: if cfg!(any(target_os = "android", target_os = "ios")) {
                InputDevice::Touch
            } else {
                InputDevice::default()
            },
            pinch: None,
        }
    }
}

// impl Display for RawInputState {
//     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
//         writeln!(f, "RawInputState: {{")?;
//         writeln!(
//             f,
//             "  keyboard: [{}]",
//             self.keyboard.iter().map(|v| format!("{:?}", v)).join(", ")
//         )?;
//         writeln!(
//             f,
//             "  mouse.buttons: [{}]",
//             self.mouse
//                 .buttons
//                 .iter()
//                 .filter_map(|(but, state)| state.then(|| format!("{:?}", but)))
//                 .join(", ")
//         )?;
//         writeln!(f, "}}")?;
//         Ok(())
//     }
// }

// impl OverlayVisitable for RawInputState {
//     fn visit_overlay(&self, collector: &mut crate::render::overlay::OverlayCollector) {
//         collector.overlay(
//             "Input State",
//             |_ctx, top_left| {
//                 top_left.label(format!(
//                     "Input State: [{}] [{}]",
//                     self.mouse_buttons
//                         .iter()
//                         .filter_map(|(but, state)| state.then(|| format!("{:?}", but)))
//                         .join(", "),
//                     self.keyboard.iter().map(|v| format!("{:?}", v)).join(", ")
//                 ));
//             },
//             true,
//         );
//     }
// }

#[inline]
fn convert_winit_mouse_button(winit: winit::event::MouseButton) -> Option<MouseButton> {
    match winit {
        winit::event::MouseButton::Left => Some(MouseButton::Left),
        winit::event::MouseButton::Right => Some(MouseButton::Right),
        winit::event::MouseButton::Middle => Some(MouseButton::Middle),
        // TODO: how should we model those?
        winit::event::MouseButton::Back | winit::event::MouseButton::Forward => None,
        winit::event::MouseButton::Other(_) => None,
    }
}

/// A controller and what the button prompts make of it, for diagnosing pads
fn log_gamepad(pad: &gilrs::Gamepad) {
    let family = crate::inputs::GamepadFamily::detect(pad.name(), pad.vendor_id(), pad.product_id());
    tracing::info!(
        "Controller: {} (vendor {:04x?}, product {:04x?}) -> {:?} prompts",
        pad.name(),
        pad.vendor_id(),
        pad.product_id(),
        family
    );
}
