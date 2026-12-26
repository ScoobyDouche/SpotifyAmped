//! The 2000s shapes of the one-window layout. The app draws its views with
//! round corners and flat fills; once a frame is laid out, this goes over
//! what was drawn and squares it, giving controls the light and dark edges
//! that made a button of a grey box. Nothing's place or size changes, so
//! clicks land where they did.

use egui::epaint::{CircleShape, ClippedShape, RectShape};
use egui::{Color32, CornerRadius, Rect, Shape, Stroke, Vec2, pos2};

use crate::theme::Palette;

/// Discs smaller than this are dots and lamps, and stay round.
const SMALLEST_DISC: f32 = 7.0;
/// Taller than a control: a card, a cover or a page, which has no edges.
const TALLEST_CONTROL: f32 = 60.0;
/// Wider than a button, so a row or a field.
const WIDEST_BUTTON: f32 = 260.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    None,
    Raised,
    Sunken,
}

/// Squares everything drawn so far this frame.
pub fn finish(ctx: &egui::Context, palette: &Palette) {
    let layers: Vec<_> = ctx.memory(|memory| memory.layer_ids().collect());
    let background = egui::LayerId::background();
    ctx.graphics_mut(|graphics| {
        for layer in layers
            .into_iter()
            .chain([background])
            .collect::<std::collections::HashSet<_>>()
        {
            let Some(list) = graphics.get_mut(layer) else {
                continue;
            };
            for index in 0..list.next_idx().0 {
                list.mutate_shape(
                    egui::layers::ShapeIdx(index),
                    |clipped: &mut ClippedShape| {
                        square(&mut clipped.shape, palette);
                    },
                );
            }
        }
    });
}

fn square(shape: &mut Shape, palette: &Palette) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                square(shape, palette);
            }
        }
        Shape::Rect(rect) if rect.corner_radius != CornerRadius::ZERO => {
            rect.corner_radius = CornerRadius::ZERO;
            let edge = edge_of(rect, palette);
            if edge != Edge::None {
                let drawn = rect.clone();
                *shape = with_edges(drawn, edge);
            }
        }
        Shape::Circle(circle) if circle.radius >= SMALLEST_DISC => {
            *shape = square_disc(circle, palette);
        }
        _ => {}
    }
}

/// How a box is edged. Pictures, shadows and see-through washes are not
/// controls, and neither is anything too big to be one.
fn edge_of(rect: &RectShape, palette: &Palette) -> Edge {
    let size = rect.rect.size();
    if rect.brush.is_some()
        || rect.blur_width > 0.0
        || !rect.fill.is_opaque()
        || size.min_elem() < 10.0
    {
        return Edge::None;
    }
    // Menus and dialogs, which have an outline of their own.
    if rect.fill == palette.overlay && rect.stroke.width > 0.0 {
        return Edge::Raised;
    }
    if size.y > TALLEST_CONTROL {
        return Edge::None;
    }
    let button = size.x <= WIDEST_BUTTON;
    if rect.fill == palette.surface {
        // A wide box in the resting colour is somewhere to type.
        return if button { Edge::Raised } else { Edge::Sunken };
    }
    if button && rect.fill == palette.surface_hover {
        return Edge::Raised;
    }
    if button && [palette.text, palette.accent, palette.surface_active].contains(&rect.fill) {
        return Edge::Sunken;
    }
    Edge::None
}

fn square_disc(circle: &CircleShape, palette: &Palette) -> Shape {
    let rect = Rect::from_center_size(circle.center, Vec2::splat(circle.radius * 2.0));
    let shape = RectShape::new(
        rect,
        CornerRadius::ZERO,
        circle.fill,
        circle.stroke,
        egui::StrokeKind::Middle,
    );
    if circle.fill.is_opaque() && circle.fill != palette.panel {
        with_edges(shape, Edge::Raised)
    } else {
        shape.into()
    }
}

fn with_edges(shape: RectShape, edge: Edge) -> Shape {
    let toward = |end: u8, amount: f32| {
        let mix = |channel: u8| {
            (f32::from(channel) + (f32::from(end) - f32::from(channel)) * amount).round() as u8
        };
        let [r, g, b, _] = shape.fill.to_array();
        Color32::from_rgb(mix(r), mix(g), mix(b))
    };
    let (light, dark) = (toward(255, 0.35), toward(0, 0.55));
    let (top, bottom) = match edge {
        Edge::Sunken => (dark, light),
        _ => (light, dark),
    };
    let rect = shape.rect.shrink(0.5);
    let line = |from, to, color| Shape::line_segment([from, to], Stroke::new(1.0, color));
    let corner = pos2(rect.right(), rect.top());
    let foot = pos2(rect.left(), rect.bottom());
    Shape::Vec(vec![
        shape.into(),
        line(rect.min, corner, top),
        line(rect.min, foot, top),
        line(foot, rect.max, bottom),
        line(corner, rect.max, bottom),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(size: Vec2, fill: Color32) -> Shape {
        RectShape::filled(Rect::from_min_size(pos2(0.0, 0.0), size), 8.0, fill).into()
    }

    fn drawn(size: Vec2, fill: Color32) -> Shape {
        let mut shape = boxed(size, fill);
        square(&mut shape, &Palette::dark());
        shape
    }

    #[test]
    fn a_button_gets_edges_and_a_card_only_corners() {
        let palette = Palette::dark();
        let Shape::Vec(button) = drawn(Vec2::new(80.0, 28.0), palette.surface) else {
            panic!("a button has edges");
        };
        assert_eq!(button.len(), 5);
        let Shape::Rect(card) = drawn(Vec2::new(200.0, 260.0), palette.surface) else {
            panic!("a card has none");
        };
        assert_eq!(card.corner_radius, CornerRadius::ZERO);
    }

    #[test]
    fn a_play_disc_becomes_a_box_and_a_dot_stays_round() {
        let palette = Palette::dark();
        let mut disc = Shape::circle_filled(pos2(50.0, 50.0), 20.0, palette.accent);
        square(&mut disc, &palette);
        assert!(matches!(&disc, Shape::Vec(parts) if parts.len() == 5));
        let mut dot = Shape::circle_filled(pos2(50.0, 50.0), 3.0, palette.accent);
        square(&mut dot, &palette);
        assert!(matches!(dot, Shape::Circle(_)));
    }

    /// Squaring a focused button leaves the ring that says it has focus.
    #[test]
    fn keyboard_focus_is_still_visible() {
        let ctx = egui::Context::default();
        let palette = Palette::dark();
        let mut ring = Stroke::NONE;
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ring = ui.visuals().selection.stroke;
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(80.0, 28.0), egui::Sense::click());
                ui.painter().rect_filled(rect, 8.0, palette.surface);
                response.request_focus();
                crate::theme::focus_ring(ui, &response);
                finish(ui.ctx(), &palette);
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let bevel = shapes
            .iter()
            .position(|clipped| matches!(&clipped.shape, Shape::Vec(parts) if parts.len() == 5))
            .expect("the button has its edges");
        let focus = shapes
            .iter()
            .position(|clipped| {
                matches!(&clipped.shape, Shape::Rect(rect)
                    if rect.stroke == ring && ring.width > 0.0)
            })
            .expect("the ring is drawn");
        assert!(focus > bevel, "the ring is over the button");
    }
}
