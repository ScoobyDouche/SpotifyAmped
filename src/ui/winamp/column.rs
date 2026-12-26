//! The player docked beside the library: the main window, the equalizer and
//! the playlist, stacked in a column down the left of the one window. The
//! playlist takes whatever height the others leave.

use egui::{Color32, Frame, Ui, Vec2, vec2};

use crate::app::App;
use crate::settings::Settings;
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

/// What shows in the column where no section is: the skin's own window
/// background.
fn background(skin: &Skin) -> Color32 {
    let [r, g, b] = generic::window_background(skin.sheet(Sheet::GenEx))
        .unwrap_or(skin.playlist.normal_background);
    Color32::from_rgb(r, g, b)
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
