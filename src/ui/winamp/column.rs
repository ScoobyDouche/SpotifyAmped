//! The player docked beside the library: the main window, the equalizer and
//! the playlist, stacked in a column down the left of the one window. The
//! playlist takes whatever height the others leave.

use egui::{Color32, Frame, Ui, Vec2, ViewportCommand, vec2};

use crate::app::App;
use crate::settings::{Fold, Settings};
use crate::skin::layout;
use crate::skin::{Sheet, Skin, generic};
use crate::winamp::MAX_SCALE;

/// How the player fits the column's side of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// Logical points per skin pixel: always whole screen pixels.
    pub unit: f32,
    /// The column's width, in points.
    pub width: f32,
    /// The playlist's height, in skin pixels, when it is open and unrolled.
    pub playlist_height: u32,
    /// The largest size that fits, in screen pixels per skin pixel.
    pub largest: u32,
}

/// Sizes the player for a window with `room`, leaving the library beside it
/// at least `library_min` wide. The chosen size is a wish: the player shrinks
/// a whole size at a time until it fits, down to 1x.
pub fn fit(settings: &Settings, room: Vec2, library_min: f32, pixels_per_point: f32) -> Column {
    let fixed = super::sections_height(settings);
    let playlist_min = if settings.playlist_open && !settings.playlist_shaded {
        layout::PLAYLIST_MIN_HEIGHT
    } else {
        0
    };
    let unit_at = |scale: u32| scale as f32 / pixels_per_point;
    let fits = |scale: u32| {
        let unit = unit_at(scale);
        layout::WINDOW_WIDTH as f32 * unit <= room.x - library_min
            && (fixed + playlist_min) as f32 * unit <= room.y
    };
    let largest = (1..=MAX_SCALE)
        .rev()
        .find(|scale| fits(*scale))
        .unwrap_or(1);
    let chosen = settings
        .skin_scale
        .map_or_else(|| (2.0 * pixels_per_point).round() as u32, u32::from);
    let unit = unit_at(chosen.clamp(1, largest));
    let whole = (room.y / unit + 0.001).floor().max(0.0) as u32;
    Column {
        unit,
        width: layout::WINDOW_WIDTH as f32 * unit,
        playlist_height: whole.saturating_sub(fixed).max(layout::PLAYLIST_MIN_HEIGHT),
        largest,
    }
}

/// Sizes the player on its own, with the library folded away, and the window
/// it wants. The size is limited by the screen rather than by the window,
/// which follows the player.
pub fn fit_alone(
    settings: &Settings,
    height: f32,
    screen: Vec2,
    pixels_per_point: f32,
) -> (Column, Vec2) {
    let mut column = fit(settings, screen, 0.0, pixels_per_point);
    let fixed = super::sections_height(settings);
    let stretches = settings.playlist_open && !settings.playlist_shaded;
    let least = fixed + u32::from(stretches) * layout::PLAYLIST_MIN_HEIGHT;
    let least = least as f32 * column.unit;
    let height = if stretches {
        height.max(least).min(screen.y.max(least))
    } else {
        least
    };
    let whole = (height / column.unit + 0.001).floor() as u32;
    column.playlist_height = whole.saturating_sub(fixed).max(layout::PLAYLIST_MIN_HEIGHT);
    (column, vec2(column.width, height))
}

/// Remembers that the window was held to the player's size, and to which.
fn held_id() -> egui::Id {
    egui::Id::unique("window-held-to-player")
}

/// Holds the window to the player's width, and to its height too unless a
/// playlist there can take up more. A window the system sizes, maximised or
/// full screen, is left as it is.
fn hold(app: &mut App, ctx: &egui::Context, wanted: Vec2) {
    let current = ctx.viewport_rect().size();
    let (maximized, fullscreen) = ctx.input(|input| {
        let viewport = input.viewport();
        (
            viewport.maximized == Some(true),
            viewport.fullscreen == Some(true),
        )
    });
    let held: Option<(Vec2, f64)> = ctx.data(|data| data.get_temp(held_id()));
    if held.is_none() && current.x > wanted.x + 1.0 {
        if !maximized && !fullscreen {
            app.settings.unfolded_size = Some([current.x, current.y]);
            app.settings_dirty = true;
        }
        if maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
    }
    let now = ctx.input(|input| input.time);
    let fits = (current - wanted).abs().max_elem() < 1.0;
    // A size the system refuses is asked for again once a second.
    if held.is_some_and(|(size, at)| size == wanted && (fits || now - at < 1.0)) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(held_id(), (wanted, now)));
    let stretches = app.settings.playlist_open && !app.settings.playlist_shaded;
    let tallest = if stretches { UNLIMITED } else { wanted.y };
    let shortest = if stretches {
        let unit = wanted.x / layout::WINDOW_WIDTH as f32;
        (super::sections_height(&app.settings) + layout::PLAYLIST_MIN_HEIGHT) as f32 * unit
    } else {
        wanted.y
    };
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(wanted.x, shortest)));
    ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(vec2(wanted.x, tallest)));
    if !fits {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(wanted));
    }
}

/// No limit on a window's size, small enough for every window system.
const UNLIMITED: f32 = 8192.0;

/// Lets go of the window once more than the player shows, and gives it back
/// the size it had. Returns whether it was held.
pub fn release(app: &App, ctx: &egui::Context) -> bool {
    let held: Option<(Vec2, f64)> = ctx.data(|data| data.get_temp(held_id()));
    let Some((size, _)) = held else {
        return false;
    };
    let narrow = ctx.viewport_rect().width() < size.x + 1.0;
    ctx.data_mut(|data| data.remove::<(Vec2, f64)>(held_id()));
    ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(vec2(UNLIMITED, UNLIMITED)));
    if app.settings.fold != Fold::Library && narrow {
        let [width, height] = app.settings.unfolded_size.unwrap_or(UNFOLDED);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(width, height)));
    }
    true
}

/// The window's size when it has never been unfolded: the one it opens at.
const UNFOLDED: [f32; 2] = [1240.0, 800.0];

/// Draws the player on its own: the window is the player.
pub fn alone(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let inset = crate::ui::linux_left_controls_inset(&ctx);
    let screen = ctx
        .input(|input| input.viewport().monitor_size)
        .filter(|size| size.x.is_finite() && size.x > 0.0)
        .unwrap_or(vec2(UNLIMITED, UNLIMITED));
    // Leave room for the desktop's own bars.
    let screen = screen - vec2(0.0, 80.0 + inset);
    let height = ui.available_height() - inset;
    let (column, wanted) = fit_alone(&app.settings, height, screen, ctx.pixels_per_point());
    if !crate::window::fixed_size() {
        hold(app, &ctx, wanted + vec2(0.0, inset));
    }
    app.winamp.docked = Some(column);
    egui::CentralPanel::default()
        .frame(Frame::new().fill(background(&app.winamp.skin)))
        .show(ui, |ui| {
            let origin = ui.max_rect().min + vec2(0.0, inset);
            super::stack(app, ui, origin, column.unit, Some(column.playlist_height));
        });
}

/// What shows in the column where no section is: the skin's own window
/// background.
fn background(skin: &Skin) -> Color32 {
    let [r, g, b] = generic::window_background(skin.sheet(Sheet::GenEx))
        .unwrap_or(skin.playlist.normal_background);
    Color32::from_rgb(r, g, b)
}

/// The size of a skin pixel for the library's frame: the player's.
pub fn unit(app: &App, ui: &Ui) -> f32 {
    let ctx = ui.ctx();
    let library = crate::ui::topbar::least_width(ctx) + crate::ui::SIDEBAR_MIN_WIDTH;
    fit(
        &app.settings,
        ui.available_size(),
        library,
        ctx.pixels_per_point(),
    )
    .unit
}

/// Draws the column on the left of the window. `library_min` is the width
/// everything beside it needs.
pub fn show(app: &mut App, ui: &mut Ui, library_min: f32) {
    let ctx = ui.ctx().clone();
    // Window buttons on the left, as some desktops have them, sit above.
    let inset = crate::ui::linux_left_controls_inset(&ctx);
    let room = ui.available_size() - vec2(0.0, inset);
    let column = fit(&app.settings, room, library_min, ctx.pixels_per_point());
    app.winamp.docked = Some(column);
    egui::Panel::left("winamp-column")
        .exact_size(column.width)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(background(&app.winamp.skin)))
        .show(ui, |ui| {
            let origin = ui.max_rect().min + vec2(0.0, inset);
            super::stack(app, ui, origin, column.unit, Some(column.playlist_height));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the library asks for in these tests.
    const LIBRARY: f32 = 600.0;

    fn open() -> Settings {
        Settings {
            eq_open: true,
            playlist_open: true,
            skin_scale: None,
            ..Settings::default()
        }
    }

    fn at(settings: &Settings, width: f32, height: f32) -> Column {
        fit(settings, vec2(width, height), LIBRARY, 1.0)
    }

    #[test]
    fn a_roomy_window_doubles_the_player() {
        let column = at(&open(), 1400.0, 900.0);
        assert_eq!((column.unit, column.width), (2.0, 550.0));
        assert_eq!(column.playlist_height, 218);
    }

    #[test]
    fn a_narrow_window_drops_to_single_size() {
        let column = at(&open(), 1000.0, 900.0);
        assert_eq!((column.unit, column.width), (1.0, 275.0));
    }

    #[test]
    fn a_short_window_drops_to_single_size() {
        let column = at(&open(), 1400.0, 600.0);
        assert_eq!(column.unit, 1.0);
        assert_eq!(column.playlist_height, 368);
    }

    #[test]
    fn a_chosen_size_never_overflows() {
        let settings = Settings {
            skin_scale: Some(4),
            ..open()
        };
        let column = at(&settings, 1400.0, 900.0);
        assert_eq!((column.unit, column.largest), (2.0, 2));
        let small = Settings {
            skin_scale: Some(1),
            ..open()
        };
        assert_eq!(at(&small, 1400.0, 900.0).unit, 1.0);
    }

    #[test]
    fn the_smallest_window_still_fits() {
        let column = at(&open(), 760.0, 520.0);
        assert_eq!(column.unit, 1.0);
        let fixed = layout::WINDOW_HEIGHT + layout::EQ_HEIGHT;
        assert!(fixed + column.playlist_height <= 520);
        assert!(column.playlist_height >= layout::PLAYLIST_MIN_HEIGHT);
    }

    /// On a display at 125% the pixels stay whole and the height is still
    /// all used.
    #[test]
    fn a_scaled_display_keeps_whole_pixels() {
        let column = fit(&open(), vec2(1400.0, 1100.0), LIBRARY, 1.25);
        let screen = column.unit * 1.25;
        assert_eq!(screen, screen.round());
        let used = (232 + column.playlist_height) as f32 * column.unit;
        assert!(used <= 1100.0 && used > 1100.0 - column.unit);
    }

    /// On its own the player keeps its size when the window follows it, and
    /// the window ends where the last section does.
    #[test]
    fn alone_the_window_follows_the_player() {
        let screen = vec2(1920.0, 1080.0);
        let (column, window) = fit_alone(&open(), 900.0, screen, 1.0);
        assert_eq!((column.unit, column.playlist_height), (2.0, 218));
        assert_eq!(window, vec2(550.0, 900.0));
        // Asked again in that window, nothing changes.
        assert_eq!(fit_alone(&open(), 900.0, screen, 1.0).0, column);
        let closed = Settings {
            playlist_open: false,
            ..open()
        };
        let (_, short) = fit_alone(&closed, 900.0, screen, 1.0);
        assert_eq!(short, vec2(550.0, 464.0));
        // Opening the playlist again makes room for it at the same size.
        let (column, window) = fit_alone(&open(), short.y, screen, 1.0);
        assert_eq!(column.unit, 2.0);
        assert_eq!(window.y, (232 + 116) as f32 * 2.0);
        // A taller size than the screen has room for is not taken.
        let huge = Settings {
            skin_scale: Some(4),
            ..open()
        };
        assert_eq!(fit_alone(&huge, 900.0, screen, 1.0).0.unit, 3.0);
    }

    /// Rolled up, the equalizer gives its room to the playlist.
    #[test]
    fn a_shaded_section_leaves_its_height_to_the_playlist() {
        let settings = Settings {
            eq_shaded: true,
            ..open()
        };
        assert_eq!(at(&settings, 1400.0, 900.0).playlist_height, 450 - 116 - 14);
    }
}
