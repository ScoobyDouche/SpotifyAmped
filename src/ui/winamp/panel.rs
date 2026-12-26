//! The skin's own window around the library, as Winamp 5 framed its Media
//! Library: `gen.bmp`'s title bar and edges, with the app's views inside.

use egui::{Frame, Panel, Sense, Ui, ViewportCommand};

use super::View;
use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::settings::Fold;
use crate::skin::Sheet;
use crate::skin::generic;
use crate::skin::layout::Area;

/// The letters are the skin's, which has only A to Z.
const TITLE: &str = "MEDIA LIBRARY";

/// How much of the window's width the frame takes, in skin pixels.
pub const SIDES: u32 = generic::LEFT_WIDTH + generic::RIGHT_WIDTH;

/// Draws the frame around what is left of `ui`, and leaves `ui` with the
/// room inside it.
pub fn frame(app: &mut App, ui: &mut Ui, unit: f32) {
    let ctx = ui.ctx().clone();
    let outer = ui.available_rect_before_wrap();
    let width = ((outer.width() / unit).floor() as u32).max(generic::MIN_WIDTH);
    let height = ((outer.height() / unit).floor() as u32).max(generic::MIN_HEIGHT);
    // What is left over after whole skin pixels goes to the right and bottom.
    let spare = outer.size() - egui::vec2(width as f32, height as f32) * unit;
    let edge = |pixels: u32, spare: f32| pixels as f32 * unit + spare.max(0.0);
    let fill = Frame::new().fill(app.palette.panel);
    let bar = |panel: Panel, size: f32| {
        panel
            .exact_size(size)
            .resizable(false)
            .show_separator_line(false)
            .frame(fill)
    };
    bar(
        Panel::top("library-frame-top"),
        edge(generic::TOP_HEIGHT, 0.0),
    )
    .show(ui, |_| {});
    bar(
        Panel::bottom("library-frame-bottom"),
        edge(generic::BOTTOM_HEIGHT, spare.y),
    )
    .show(ui, |_| {});
    bar(
        Panel::left("library-frame-left"),
        edge(generic::LEFT_WIDTH, 0.0),
    )
    .show(ui, |_| {});
    bar(
        Panel::right("library-frame-right"),
        edge(generic::RIGHT_WIDTH, spare.x),
    )
    .show(ui, |_| {});

    let focused = ctx.input(|input| input.viewport().focused.unwrap_or(true));
    let textures = app.winamp.textures(&ctx);
    let skin = app.winamp.skin.clone();
    let mut view = View {
        ui,
        origin: outer.min,
        unit,
        skin: &skin,
        textures: &textures,
        mask: None,
    };
    let letters = generic::letters(skin.sheet(Sheet::Gen), focused);
    let title = generic::title_width(&letters, TITLE);
    for (sprite, x, y) in generic::frame(width, height, title, focused) {
        view.sprite_at(sprite, x, y);
    }
    for (sprite, x, y) in generic::title(&letters, TITLE, width) {
        view.sprite_at(sprite, x, y);
    }
    let handle = view.interact(
        Area::new(0, 0, width, generic::TOP_HEIGHT),
        "library-title",
        Sense::click_and_drag(),
    );
    if handle.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if handle.double_clicked() {
        let maximized = ctx.input(|input| input.viewport().maximized == Some(true));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    // Closing Winamp's library left the player, and so does this.
    let close_area = generic::close_button(width);
    let close = view.interact(close_area, "library-close", Sense::click());
    if close.is_pointer_button_down_on() {
        view.sprite(generic::CLOSE_PRESSED, close_area);
    }
    if close
        .on_hover_text(gettext(app.locale, "Hide the library").as_ref())
        .clicked()
    {
        app.actions.push(Action::SetFold(Fold::Library));
    }
}
