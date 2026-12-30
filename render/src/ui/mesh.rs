//! Triangles for the windows: solid rectangles, and one rectangle for each letter.

use std::ops::Range;

use algorithms::rendering::lettering::{self, Atlas, DESCENT, LINE, PEN};

use crate::backend::Vertex;
use crate::ui::components::{ControlState, Label, LabelTextAlign, Window, WindowChild};
use crate::ui::layout::Rect;
use crate::ui::theme::{Color, Theme};

const BORDER_WIDTH: f32 = 1.0;

/// Height of a line of text, as a part of the height of its label.
const TEXT_HEIGHT: f32 = 0.82;
/// Space at both ends of a label, as a part of its height.
const LABEL_MARGIN: f32 = 0.2;

/// Size of the letters in a label of this height, and the thickness of their lines.
fn letter_size(height: f32) -> (f32, f32) {
    let scale = TEXT_HEIGHT * height / LINE as f32;
    // A thinner pen would leave gray lines instead of black ones.
    (scale, (PEN as f32).max(0.55 / scale))
}

/// The width of a [`Label`] of this height that shows the whole text.
fn text_width(text: &str, height: f32) -> f32 {
    let (scale, pen) = letter_size(height);
    (lettering::width(text) as f32 + 2.0 * pen) * scale + 2.0 * LABEL_MARGIN * height
}

/// The windows from back to front.
#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Areas on the screen, each with the indices that are drawn there. Nothing leaves its area.
    pub parts: Vec<(Rect, Range<u32>)>,
}

impl Mesh {
    /// The content of a scrollable window moves up by its `scroll_y`.
    #[must_use]
    pub fn new(windows: &[Window], theme: &Theme, letters: &Atlas, viewport_width: f32) -> Self {
        let mut mesh = Self::default();
        for window in windows {
            let start = mesh.indices.len() as u32;
            mesh.frame(window, theme);
            let body = mesh.indices.len() as u32;
            mesh.parts.push((window.rect, start..body));

            let scroll = window.scroll_y.clamp(0.0, window.max_scroll_y());
            let up = |rect: Rect| Rect::new(rect.x, rect.y - scroll, rect.w, rect.h);
            for child in &window.children {
                match child {
                    WindowChild::Button(button) => {
                        let color = match button.state {
                            ControlState::Pressed => theme.button_pressed,
                            ControlState::Hover => theme.button_hover,
                            ControlState::Normal => theme.button_bg,
                        };
                        mesh.solid(up(button.rect), color, theme.corner_radius);
                    }
                    WindowChild::Slider(slider) => {
                        let thumb = up(slider.thumb_rect(viewport_width));
                        mesh.solid(up(slider.rect), theme.slider_track, theme.corner_radius);
                        mesh.solid(thumb, theme.slider_thumb, theme.corner_radius);
                    }
                    WindowChild::Checkbox(checkbox) => {
                        let rect = up(checkbox.rect);
                        if checkbox.checked {
                            mesh.solid(rect, theme.checkbox_on, theme.corner_radius);
                            let margin = (rect.w.min(rect.h) * 0.25).max(2.0);
                            mesh.solid(inside(rect, margin), theme.panel_bg, 0.0);
                        } else {
                            mesh.solid(rect, theme.checkbox_off, theme.corner_radius);
                        }
                    }
                    WindowChild::Label(label) => {
                        if label.draw_background {
                            mesh.solid(up(label.rect), theme.title_bar, theme.corner_radius);
                        }
                    }
                }
            }
            // A label can stand on a button that comes after it.
            for child in &window.children {
                if let WindowChild::Label(label) = child {
                    mesh.text(label, up(label.rect), theme.label_text, letters);
                }
            }
            let end = mesh.indices.len() as u32;
            mesh.parts.push((window.body_rect(), body..end));
        }
        mesh
    }

    fn frame(&mut self, window: &Window, theme: &Theme) {
        let Rect { x, y, w, h } = window.rect;
        self.solid(window.rect, theme.panel_bg, theme.corner_radius);
        if window.title_bar_height > 0.0 {
            let bar = Rect::new(x, y, w, window.title_bar_height);
            self.solid(bar, theme.title_bar, theme.corner_radius);
        }
        let b = BORDER_WIDTH;
        for side in [
            Rect::new(x, y, w, b),
            Rect::new(x, y + h - b, w, b),
            Rect::new(x, y, b, h),
            Rect::new(x + w - b, y, b, h),
        ] {
            self.solid(side, theme.panel_border, 0.0);
        }
    }

    fn solid(&mut self, rect: Rect, color: Color, corner_radius: f32) {
        let corner = |x, y| Vertex {
            position: [x, y, 0.0],
            uv: [-1.0, -1.0],
            color,
            rect_min: [rect.x, rect.y],
            rect_max: [rect.right(), rect.bottom()],
            corner_radius,
        };
        self.quad([
            corner(rect.x, rect.y),
            corner(rect.right(), rect.y),
            corner(rect.right(), rect.bottom()),
            corner(rect.x, rect.bottom()),
        ]);
    }

    /// One line in the middle of the label. What does not fit is cut off.
    fn text(&mut self, label: &Label, rect: Rect, color: Color, letters: &Atlas) {
        if rect.h <= 0.0 {
            return;
        }
        let (scale, pen) = letter_size(rect.h);
        let free = rect.w - text_width(&label.text, rect.h);
        let start = match label.alignment {
            LabelTextAlign::Left => 0.0,
            LabelTextAlign::Center => free.max(0.0) / 2.0,
            LabelTextAlign::Right => free.max(0.0),
        };
        let left = rect.x + LABEL_MARGIN * rect.h + start + pen * scale;
        // On whole pixels, the lower ends of the letters are sharp.
        let below = (1.0 - TEXT_HEIGHT) / 2.0 * rect.h + DESCENT as f32 * scale;
        let base = (rect.bottom() - below).round();

        for letter in letters.place(&label.text) {
            let [x0, bottom, x1, top] = letter.area.map(|side| side as f32 * scale);
            let area = [left + x0, base - top, left + x1, base - bottom];
            let [u0, v1, u1, v0] = letter.picture.map(|side| side as f32);
            let cut = [
                area[0].max(rect.x),
                area[1],
                area[2].min(rect.right()),
                area[3],
            ];
            if cut[0] >= cut[2] {
                continue;
            }
            let corner = |x: f32, y: f32| {
                let along = (x - area[0]) / (area[2] - area[0]);
                let down = (y - area[1]) / (area[3] - area[1]);
                Vertex {
                    position: [x, y, 0.0],
                    uv: [u0 + (u1 - u0) * along, v0 + (v1 - v0) * down],
                    color,
                    rect_min: [pen, scale],
                    rect_max: [0.0, 0.0],
                    corner_radius: 0.0,
                }
            };
            self.quad([
                corner(cut[0], cut[1]),
                corner(cut[2], cut[1]),
                corner(cut[2], cut[3]),
                corner(cut[0], cut[3]),
            ]);
        }
    }

    fn quad(&mut self, corners: [Vertex; 4]) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(corners);
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| base + corner));
    }
}

fn inside(rect: Rect, margin: f32) -> Rect {
    let [w, h] = [rect.w, rect.h].map(|side| side - 2.0 * margin);
    Rect::new(rect.x + margin, rect.y + margin, w, h)
}
