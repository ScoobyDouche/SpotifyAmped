//! The app's colours, taken from the worn skin: the list's text, background
//! and selection from `pledit.txt`, and the window's from `genex.bmp`.
//! Skins were never made with a whole app in mind, so every colour text is
//! drawn in is moved until it can be read.

use egui::Color32;

use super::{Rgb, Sheet, Skin, generic};
use crate::theme::Palette;

/// What body text needs against its background, and what large or passing
/// text does, as WCAG has them.
const BODY: f32 = 4.5;
const LARGE: f32 = 3.0;

fn luminance(color: Color32) -> f32 {
    let linear = egui::Rgba::from(color);
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

/// The WCAG contrast ratio of two opaque colours, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `from` moved `amount` of the way to `to`.
fn toward(from: Color32, to: Color32, amount: f32) -> Color32 {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    Color32::from_rgb(
        mix(from.r(), to.r()),
        mix(from.g(), to.g()),
        mix(from.b(), to.b()),
    )
}

/// Black or white, whichever shows better on `background`.
fn strongest(background: Color32) -> Color32 {
    if contrast(Color32::WHITE, background) >= contrast(Color32::BLACK, background) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// `text`, moved toward black or white only as far as it takes to stand out
/// from `background` by `minimum`.
pub fn readable(text: Color32, background: Color32, minimum: f32) -> Color32 {
    let end = strongest(background);
    (0..=20)
        .map(|step| toward(text, end, step as f32 / 20.0))
        .find(|color| contrast(*color, background) >= minimum)
        .unwrap_or(end)
}

/// `text` moved until it reads on both backgrounds, where one colour can.
fn readable_on(text: Color32, backgrounds: [Color32; 2], minimum: f32) -> Color32 {
    let worst = |color: Color32| {
        backgrounds
            .iter()
            .map(|background| contrast(color, *background))
            .fold(f32::INFINITY, f32::min)
    };
    let ends = [Color32::WHITE, Color32::BLACK];
    let end = if worst(ends[0]) >= worst(ends[1]) {
        ends[0]
    } else {
        ends[1]
    };
    (0..=20)
        .map(|step| toward(text, end, step as f32 / 20.0))
        .find(|color| worst(*color) >= minimum)
        .unwrap_or(end)
}

pub fn from_skin(skin: &Skin) -> Palette {
    let style = &skin.playlist;
    from_colours(
        style.normal,
        style.current,
        style.normal_background,
        style.selected_background,
        // Only the skin's own: the built-in one's grey fits no other colours.
        skin.has(Sheet::GenEx)
            .then(|| generic::window_background(skin.sheet(Sheet::GenEx)))
            .flatten(),
    )
}

fn from_colours(
    normal: Rgb,
    current: Rgb,
    background: Rgb,
    selected: Rgb,
    frame: Option<Rgb>,
) -> Palette {
    let rgb = |[r, g, b]: Rgb| Color32::from_rgb(r, g, b);
    let window = rgb(background);
    let wanted = readable(rgb(normal), window, BODY);
    let mut panel = frame.map_or_else(|| toward(window, wanted, 0.08), rgb);
    // One text colour serves both, so a frame too far from the list's
    // background comes closer to it.
    let end = strongest(window);
    while contrast(end, panel) < BODY + 0.5 && panel != window {
        let next = toward(panel, window, 0.25);
        panel = if next == panel { window } else { next };
    }
    let both = [window, panel];
    let text = readable_on(wanted, both, BODY);
    let secondary = readable_on(toward(text, window, 0.25), both, BODY);
    let dim = readable_on(toward(text, window, 0.45), both, LARGE);
    let accent = readable_on(rgb(current), both, LARGE);
    let surface = toward(panel, text, 0.06);
    let surface_hover = toward(panel, text, 0.12);
    let mut surface_active = rgb(selected);
    while contrast(text, surface_active) < BODY && surface_active != window {
        let next = toward(surface_active, window, 0.2);
        surface_active = if next == surface_active { window } else { next };
    }
    let dark = luminance(window) < 0.18;
    let base = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    Palette {
        dark,
        window,
        panel,
        surface,
        surface_hover,
        surface_active,
        outline: toward(panel, text, 0.25),
        text,
        secondary,
        dim,
        accent,
        accent_hover: toward(accent, strongest(window), 0.2),
        on_accent: strongest(accent),
        danger: readable_on(base.danger, both, LARGE),
        warning: readable_on(base.warning, both, LARGE),
        overlay: panel,
        shadow: base.shadow,
        tint: Color32::TRANSPARENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_twenty_one_to_one() {
        let ratio = contrast(Color32::BLACK, Color32::WHITE);
        assert!((ratio - 21.0).abs() < 0.1, "{ratio}");
    }

    #[test]
    fn readable_leaves_good_colours_alone() {
        let green = Color32::from_rgb(0, 255, 0);
        assert_eq!(readable(green, Color32::BLACK, BODY), green);
    }

    #[test]
    fn matching_text_and_background_become_readable() {
        let grey = Color32::from_gray(0x80);
        assert!(contrast(readable(grey, grey, BODY), grey) >= BODY);
    }

    #[test]
    fn the_builtin_skin_makes_a_dark_palette() {
        assert!(from_skin(&Skin::builtin()).dark);
    }

    #[test]
    fn every_text_colour_is_readable() {
        let skins: [(Rgb, Rgb, Rgb, Rgb); 5] = [
            ([0, 255, 0], [255; 3], [0; 3], [0, 0, 198]),
            ([0; 3], [0, 0, 255], [255; 3], [192; 3]),
            ([128; 3], [128; 3], [128; 3], [128; 3]),
            ([255, 255, 0], [255, 255, 0], [255; 3], [255, 255, 0]),
            ([90, 20, 20], [120, 0, 0], [30, 0, 0], [255, 0, 0]),
        ];
        for (normal, current, background, selected) in skins {
            for frame in [None, Some([255; 3]), Some([0; 3]), Some([60, 60, 90])] {
                let p = from_colours(normal, current, background, selected, frame);
                let what = format!("{normal:?} on {background:?} in {frame:?}");
                for ground in [p.window, p.panel] {
                    assert!(contrast(p.text, ground) >= BODY, "text {what}");
                    assert!(contrast(p.secondary, ground) >= BODY, "secondary {what}");
                    assert!(contrast(p.dim, ground) >= LARGE, "dim {what}");
                    assert!(contrast(p.accent, ground) >= LARGE, "accent {what}");
                }
                assert!(
                    contrast(p.text, p.surface_active) >= BODY,
                    "selected {what}"
                );
                assert!(contrast(p.on_accent, p.accent) >= BODY, "on accent {what}");
                assert_eq!(p.dark, background != [255; 3] && background != [128; 3]);
            }
        }
    }
}
