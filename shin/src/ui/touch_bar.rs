//! Port-only: touch buttons in the empty bars around the canvas. While touch is the last input, the screens draw no
//! key help: each entry that stands for an action is offered here instead, with the entry's own label, and a tap on
//! its button presses that action for the screen, as the pad's button would. Entries that only name a button (move,
//! switch pages) are left out: their gestures already do that by touch.
//!
//! Where the buttons go follows the screen: wider than 16:9 (phones), a column in the right bar, with Back at the
//! top of the left bar; taller (tablets), a row in the bar below; exactly 16:9, a row over the canvas's bottom edge.

use std::{cell::RefCell, sync::Arc};

use enum_map::EnumMap;
use glam::{Mat4, Vec2, vec2};
use shin_core::primitives::color::FloatColor4;
use shin_input::{ActionState, Margins, Pointer};
use shin_render::{
    gpu_texture::GpuTexture, render_pass::RenderPass, shin_orthographic_projection_matrix,
};

use crate::{
    app::AppAction,
    layer::user::minigame::{self, Sprite},
    ui::{self, prompts, serif::UiText},
};

/// What a button shows: a slice of the screen's help art (its uv and width in pixels, 48 tall), or a port label
#[derive(Clone)]
pub enum Label {
    Art {
        texture: GpuTexture,
        uv: [f32; 4],
        width: f32,
    },
    Text(Arc<UiText>),
}

impl Label {
    fn width(&self) -> f32 {
        match self {
            Label::Art { width, .. } => *width,
            Label::Text(text) => text.width(),
        }
    }
}

#[derive(Clone)]
struct Button {
    action: AppAction,
    label: Label,
    color: FloatColor4,
}

thread_local! {
    /// The buttons the screen offered while it drew this frame
    static OFFERED: RefCell<Vec<Button>> = const { RefCell::new(Vec::new()) };
}

/// Touch is the last input: the screens leave out their key help and offer it here
pub fn active() -> bool {
    prompts::touch()
}

/// Offers a button for `action` this frame (once per action: the first label wins)
pub fn offer(action: AppAction, label: Label, color: FloatColor4) {
    OFFERED.with_borrow_mut(|offered| {
        if !offered.iter().any(|b| b.action == action) {
            offered.push(Button {
                action,
                label,
                color,
            });
        }
    });
}

/// A key help entry of glyphs `glyphs` with its label from the help art `texture`: with touch it becomes a button
/// (when one of its glyphs stands for an action) and true is returned, so the screen draws nothing of it
pub fn help_entry(
    glyphs: impl IntoIterator<Item = u8>,
    texture: &GpuTexture,
    uv: [f32; 4],
    width: f32,
    color: FloatColor4,
) -> bool {
    help_entry_with(
        glyphs,
        || Label::Art {
            texture: texture.clone(),
            uv,
            width,
        },
        color,
    )
}

/// As [`help_entry`], with any label
pub fn help_entry_with(
    glyphs: impl IntoIterator<Item = u8>,
    label: impl FnOnce() -> Label,
    color: FloatColor4,
) -> bool {
    if !active() {
        return false;
    }
    if let Some(action) = glyphs.into_iter().find_map(prompts::action_of) {
        offer(action, label(), color);
    }
    true
}

const GAP: f32 = 12.0;
/// The narrowest side bar that takes a column of buttons
const MIN_COLUMN: f32 = 120.0;
/// The lowest bar below that takes a row of buttons
const MIN_ROW: f32 = 56.0;
const BUTTON_FILL: FloatColor4 = FloatColor4::from_rgba(0.08, 0.05, 0.04, 0.85);
const PRESSED_FILL: FloatColor4 = FloatColor4::from_rgba(0.35, 0.22, 0.16, 0.9);
const EDGE: FloatColor4 = FloatColor4::from_rgba(0.62, 0.48, 0.32, 0.9);
const BORDER: FloatColor4 = FloatColor4::from_rgba(0.1843, 0.0980, 0.0784, 1.0);

#[derive(Default)]
pub struct TouchBar {
    /// The buttons as last drawn, and where (in canvas units, extended into the bars)
    buttons: Vec<(Button, [f32; 4])>,
    /// The button a press began on (by action, as the buttons can change under it): the press is the bar's until it
    /// lifts
    pressed: Option<AppAction>,
    held: bool,
}

impl TouchBar {
    /// Before the screen sees the input: a press that begins on a button is the bar's, and lifting it on the same
    /// button presses the button's action for this frame (held for the frame only, so release-triggered toggles
    /// fire on the next)
    pub fn filter(
        &mut self,
        pointer: Pointer,
        input: &mut EnumMap<AppAction, ActionState>,
    ) -> Pointer {
        let hit = pointer.extended.and_then(|at| {
            self.buttons
                .iter()
                .find(|(_, rect)| minigame::contains(*rect, at))
                .map(|(button, _)| button.action)
        });
        if pointer.held && !self.held {
            self.pressed = hit;
        }
        self.held = pointer.held;
        let Some(pressed) = self.pressed else {
            return pointer;
        };
        if !pointer.held {
            self.pressed = None;
            if hit == Some(pressed) {
                input[pressed] = ActionState {
                    is_held: true,
                    is_clicked: true,
                    is_clicked_or_repeated: true,
                    is_clicked_or_rapid_repeated: true,
                };
            }
        }
        Pointer {
            position: None,
            held: false,
            pinch: None,
            ..pointer
        }
    }

    /// Draws the buttons the screen offered this frame, over the whole drawable area
    pub fn render(&mut self, pass: &mut RenderPass, margins: Margins) {
        let offered = OFFERED.take();
        let widths: Vec<_> = offered
            .iter()
            .map(|b| (b.action, b.label.width()))
            .collect();
        let rects = layout(&widths, margins);
        self.buttons = offered.into_iter().zip(rects).collect();
        if self.buttons.is_empty() {
            return;
        }
        let projection = shin_orthographic_projection_matrix(
            -margins.left,
            1920.0 + margins.right,
            1080.0 + margins.bottom,
            -margins.top,
            -1.0,
            1.0,
        );
        for (button, rect) in &self.buttons {
            draw_button(
                pass,
                projection,
                button,
                *rect,
                self.pressed == Some(button.action),
            );
        }
    }
}

/// The bars' art: the matching edge of `texture` (1920 × 1080, as the galleries' backgrounds), darkened, in each
/// bar, so the picture seems to go on past the canvas
pub fn draw_backdrop(pass: &mut RenderPass, texture: &GpuTexture, m: Margins) {
    let projection = shin_orthographic_projection_matrix(
        -m.left,
        1920.0 + m.right,
        1080.0 + m.bottom,
        -m.top,
        -1.0,
        1.0,
    );
    let shade = FloatColor4::from_rgba(0.55, 0.55, 0.55, 1.0);
    // a bar wider than the art takes it whole, stretched
    let (u, v) = (
        (m.left.max(m.right) / 1920.0).min(1.0),
        (m.top.max(m.bottom) / 1080.0).min(1.0),
    );
    let (left, right) = (-m.left, 1920.0 + m.right);
    let bars = [
        ([left, -m.top, 0.0, 1080.0 + m.bottom], [0.0, 0.0, u, 1.0]),
        (
            [1920.0, -m.top, right, 1080.0 + m.bottom],
            [1.0 - u, 0.0, 1.0, 1.0],
        ),
        ([0.0, -m.top, 1920.0, 0.0], [0.0, 0.0, 1.0, v]),
        (
            [0.0, 1080.0, 1920.0, 1080.0 + m.bottom],
            [0.0, 1.0 - v, 1.0, 1.0],
        ),
    ];
    for (rect, uv) in bars {
        if rect[2] - rect[0] < 0.5 || rect[3] - rect[1] < 0.5 {
            continue;
        }
        let mut sprite = Sprite::new(texture, rect).uv(uv);
        sprite.color = shade;
        sprite.draw(pass, ui::builder(), projection);
    }
}

fn draw_button(
    pass: &mut RenderPass,
    projection: Mat4,
    button: &Button,
    rect: [f32; 4],
    pressed: bool,
) {
    let [x0, y0, x1, y1] = rect;
    ui::fill(pass, projection, rect, EDGE);
    let fill = if pressed { PRESSED_FILL } else { BUTTON_FILL };
    ui::fill(
        pass,
        projection,
        [x0 + 2.0, y0 + 2.0, x1 - 2.0, y1 - 2.0],
        fill,
    );
    // the label shrinks to fit, never grows: the help art is drawn 48 tall
    let (w, h) = (x1 - x0 - 2.0 * GAP, y1 - y0 - 16.0);
    let scale = (w / button.label.width().max(1.0)).min(h / 48.0).min(1.0);
    let center = vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    match &button.label {
        Label::Art { texture, uv, width } => {
            let half = vec2(width * scale, 48.0 * scale) / 2.0;
            let mut sprite = Sprite::new(
                texture,
                [
                    center.x - half.x,
                    center.y - half.y,
                    center.x + half.x,
                    center.y + half.y,
                ],
            )
            .uv(*uv);
            sprite.color = button.color;
            sprite.draw(pass, ui::builder(), projection);
        }
        Label::Text(text) => {
            let scaled = projection
                * Mat4::from_translation(center.extend(0.0))
                * Mat4::from_scale(glam::vec3(scale, scale, 1.0));
            text.draw_centered(pass, scaled, Vec2::ZERO, button.color, BORDER);
        }
    }
}

/// Where each button (its action and label width) goes, as the module's notes say, in canvas units extended into
/// the bars
fn layout(buttons: &[(AppAction, f32)], m: Margins) -> Vec<[f32; 4]> {
    if m.left.min(m.right) >= MIN_COLUMN {
        // a column up from the right bar's bottom; Back at the top of the left bar
        let width = (m.right - 2.0 * GAP).min(300.0);
        let height = 84.0;
        let x = 1920.0 + (m.right - width) / 2.0;
        let back_width = (m.left - 2.0 * GAP).min(300.0);
        let back_x = -m.left + (m.left - back_width) / 2.0;
        let mut y = 1080.0 + m.bottom - GAP - height;
        buttons
            .iter()
            .map(|&(action, _)| {
                if action == AppAction::Cancel {
                    let top = -m.top + GAP;
                    return [back_x, top, back_x + back_width, top + height];
                }
                let rect = [x, y, x + width, y + height];
                y -= height + GAP;
                rect
            })
            .collect()
    } else {
        // a row leftwards from the right edge: in the bar below, or over the canvas's bottom edge without one
        let (height, y) = if m.bottom >= MIN_ROW {
            let height = (m.bottom - GAP).min(84.0);
            (height, 1080.0 + (m.bottom - height) / 2.0)
        } else {
            (64.0, 1080.0 - 64.0 - GAP)
        };
        let label_scale = ((height - 16.0) / 48.0).min(1.0);
        let mut right = 1920.0 + m.right - GAP;
        buttons
            .iter()
            .map(|&(_, label_width)| {
                let width = label_width * label_scale + 2.0 * GAP + 16.0;
                let rect = [right - width, y, right, y + height];
                right -= width + GAP;
                rect
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_screens_get_columns_and_tall_screens_rows() {
        let buttons = [
            (AppAction::Cancel, 72.0),
            (AppAction::Save, 80.0),
            (AppAction::Enter, 110.0),
        ];
        let phone = Margins {
            left: 240.0,
            right: 240.0,
            ..Default::default()
        };
        let rects = layout(&buttons, phone);
        // Back in the left bar, the others stacked in the right one
        assert!(rects[0][2] <= 0.0);
        assert!(rects[1][0] >= 1920.0 && rects[2][0] >= 1920.0);
        assert!(rects[2][3] <= rects[1][1]);

        let tablet = Margins {
            top: 60.0,
            bottom: 60.0,
            ..Default::default()
        };
        let rects = layout(&buttons, tablet);
        assert!(rects.iter().all(|r| r[1] >= 1080.0 && r[3] <= 1140.0));
        assert!(rects[1][2] <= rects[0][0]);

        let rects = layout(&buttons, Margins::default());
        assert!(rects.iter().all(|r| r[3] <= 1080.0 && r[2] <= 1920.0));
    }
}
