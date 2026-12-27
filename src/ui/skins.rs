//! The Skins page: the skins already here, and a search of the Internet
//! Archive's Winamp collection where one click downloads a skin and wears it.

use egui::{Color32, CornerRadius, Rect, Sense, StrokeKind, Ui, pos2, vec2};

use super::skin_cards::{self, Card, Pick};
use super::widgets;
use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::skin_previews::BUILT_IN;
use crate::skin_search::Problem;
use crate::theme::{self, Icon};
use crate::winamp::SkinKind;

/// How long typing must pause before a search goes out.
const TYPING_PAUSE: f64 = 0.45;
const MIN_CARD_WIDTH: f32 = 140.0;
const GAP: f32 = 12.0;
const PADDING: f32 = 8.0;
const LABEL_HEIGHT: f32 = 26.0;
/// The collection's pictures are 180 by 228: the whole player, stacked.
const PICTURE_SHAPE: f32 = 228.0 / 180.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(12.0);
    theme::text(
        ui,
        gettext(locale, "Skins"),
        theme::bold(app.title_size(30.0)),
        palette.text,
    );
    ui.add_space(4.0);
    theme::text(
        ui,
        gettext(
            locale,
            "Click a skin to wear it. New ones come from the Winamp collection at the Internet Archive.",
        ),
        theme::regular(13.5),
        palette.secondary,
    );
    ui.add_space(14.0);

    let field = egui::Id::unique("skin-search");
    let typed_at = field.with("typed-at");
    let width = ui.available_width().min(440.0);
    let response = widgets::search_field(
        ui,
        &palette,
        locale,
        field,
        &mut app.skin_search.query,
        &gettext(locale, "Search Winamp skins"),
        width,
    );
    let now = ui.input(|input| input.time);
    if response.changed() {
        ui.data_mut(|data| data.insert_temp(typed_at, now));
    }
    if app.skin_search.stale() {
        let typed = ui.data(|data| data.get_temp::<f64>(typed_at));
        let wait = typed.map_or(0.0, |typed| typed + TYPING_PAUSE - now);
        if wait <= 0.0 || ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            app.actions.push(Action::SearchSkins { more: false });
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }
    ui.add_space(16.0);

    let searched = !app.skin_search.query.trim().is_empty();
    if !searched {
        heading(ui, app, &gettext(locale, "Your skins"));
        yours(app, ui);
        ui.add_space(20.0);
        heading(ui, app, &gettext(locale, "Popular skins"));
    }
    if let Some(problem) = app.skin_search.problem {
        ui.horizontal(|ui| {
            theme::icon(ui, Icon::CircleAlert, 16.0, palette.danger);
            let message = match problem {
                Problem::Unreachable => {
                    gettext(locale, "Couldn't reach the Internet Archive. Try again.")
                }
                Problem::NotASkin => gettext(
                    locale,
                    "That one isn't a classic skin this app can wear. Try another.",
                ),
                Problem::NotSaved => {
                    gettext(locale, "Couldn't save the skin to your skins folder.")
                }
            };
            theme::text(ui, message, theme::regular(13.0), palette.secondary);
            if problem == Problem::Unreachable
                && theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Refresh),
                    &gettext(locale, "Retry"),
                    false,
                )
                .clicked()
            {
                app.actions.push(Action::SearchSkins { more: false });
            }
        });
        ui.add_space(10.0);
    }
    found(app, ui);
    if app.skin_search.searching() || app.skin_search.stale() {
        ui.add_space(10.0);
        widgets::loading_row(ui, &palette, locale);
    } else if app.skin_search.found.is_empty() && app.skin_search.problem.is_none() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            &gettext(locale, "No skins found"),
            &gettext(locale, "Try fewer or different words."),
        );
    } else if app.skin_search.has_more() {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            if theme::soft_button(ui, &palette, None, &gettext(locale, "Show more"), false)
                .clicked()
            {
                app.actions.push(Action::SearchSkins { more: true });
            }
        });
    }
}

fn heading(ui: &mut Ui, app: &App, text: &str) {
    theme::text(ui, text, theme::bold(18.0), app.palette.text);
    ui.add_space(8.0);
}

/// The skins in the folder, and the built-in one.
fn yours(app: &mut App, ui: &mut Ui) {
    let palette = app.palette;
    app.winamp.refresh_choices(&app.dirs.skins_dir(), ui.ctx());
    let choices = app.winamp.choices.clone();
    let generation = app.winamp.choices_generation();
    let listed = app.winamp.choices_known();
    app.winamp.previews.begin(
        ui.ctx(),
        &app.dirs.skin_preview_dir(),
        &choices,
        generation,
        listed,
    );
    let kept: Vec<_> = choices
        .iter()
        .filter(|choice| choice.kind == SkinKind::Winamp)
        .collect();
    let mut cards = vec![Card {
        key: BUILT_IN,
        label: crate::APP_NAME,
        deletable: false,
    }];
    cards.extend(kept.iter().map(|choice| Card {
        key: &choice.name,
        label: choice.label(),
        deletable: true,
    }));
    let current = match &app.settings.skin {
        None => Some(0),
        Some(name) => kept
            .iter()
            .position(|choice| choice.name == *name)
            .map(|at| at + 1),
    };
    let picked = skin_cards::grid(
        ui,
        &palette,
        app.locale,
        &mut app.winamp.previews,
        &cards,
        current,
    );
    app.winamp.previews.finish();
    let named = |at: usize| at.checked_sub(1).map(|at| kept[at].name.clone());
    match picked {
        Some(Pick::Wear(at)) => app.actions.push(Action::SetSkin(named(at))),
        Some(Pick::Delete(at)) => app.actions.extend(named(at).map(Action::DeleteSkin)),
        None => {}
    }
}

/// The search's results: only the cards in view ask for their picture.
fn found(app: &mut App, ui: &mut Ui) {
    let count = app.skin_search.found.len();
    if count == 0 {
        return;
    }
    let palette = app.palette;
    let width = ui.available_width();
    let columns = (((width + GAP) / (MIN_CARD_WIDTH + GAP)).floor() as usize).max(1);
    let card_width = (width - GAP * (columns as f32 - 1.0)) / columns as f32;
    let picture_width = (card_width - 2.0 * PADDING).max(1.0);
    let card = vec2(
        card_width,
        picture_width * PICTURE_SHAPE + LABEL_HEIGHT + 2.0 * PADDING,
    );
    let rows = count.div_ceil(columns) as f32;
    let (area, _) = ui.allocate_exact_size(
        vec2(width, rows * card.y + (rows - 1.0) * GAP),
        Sense::hover(),
    );
    let worn = app
        .skin_search
        .worn
        .as_ref()
        .filter(|(_, file)| app.settings.skin.as_ref() == Some(file))
        .map(|(id, _)| id.clone());
    let fetching = app.skin_search.fetching().map(str::to_owned);
    let mut picked = None;
    for (index, skin) in app.skin_search.found.iter().enumerate() {
        let at = vec2(
            (index % columns) as f32 * (card.x + GAP),
            (index / columns) as f32 * (card.y + GAP),
        );
        let rect = Rect::from_min_size(area.min + at, card);
        let selected = worn.as_deref() == Some(&*skin.id);
        let id = ui.scope_id().with(("found-skin", &skin.id));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::RadioButton,
                ui.is_enabled(),
                selected,
                &skin.title,
            )
        });
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            picked = Some(skin.id.clone());
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let response = response.on_hover_text(&skin.title);
        let rounding = CornerRadius::same(8);
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter().rect_filled(rect, rounding, fill);
        let inner = rect.shrink(PADDING);
        let (picture, label) = inner.split_top_bottom_at_y(inner.bottom() - LABEL_HEIGHT);
        ui.painter()
            .rect_filled(picture, CornerRadius::same(4), palette.surface_hover);
        egui::Image::new(skin.picture())
            .show_loading_spinner(false)
            .paint_at(ui, picture);
        let galley = crate::bidi::layout(
            ui.painter(),
            &skin.title,
            theme::medium(13.0),
            palette.text,
            label.width(),
            1,
            Some('…'),
        );
        let line = Rect::from_min_max(
            pos2(label.left(), label.center().y - galley.size().y / 2.0),
            label.max,
        );
        ui.painter()
            .galley(crate::bidi::galley_pos(line, &galley), galley, palette.text);
        if fetching.as_deref() == Some(&*skin.id) {
            ui.painter().rect_filled(
                picture,
                CornerRadius::same(4),
                Color32::from_black_alpha(150),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_center_size(picture.center(), vec2(28.0, 28.0))),
            );
            theme::spinner(&mut child, 28.0, Color32::WHITE);
        }
        if selected {
            ui.painter().rect_stroke(
                rect,
                rounding,
                egui::Stroke::new(2.0, palette.text),
                StrokeKind::Inside,
            );
        }
        theme::focus_ring(ui, &response);
    }
    if let Some(id) = picked {
        app.actions.push(Action::WearFoundSkin(id));
    }
}
