//! The menu on the left, as YouTube Music's: Home, Explore and Library
//! (and YTFast's own Radar under them), then New playlist and the
//! playlists in the library. The button in the top bar closes it to a
//! strip of icons.

use egui::{Align2, CornerRadius, Frame, Rect, Sense, Vec2, pos2, vec2};
use ytfast_core::read::{Card, CardLook, Item, PageKind, Target};

use crate::app::{Action, App, Dialog, Loadable};
use crate::backend::Route;
use crate::theme::{self, Icon, PALETTE};
use crate::views::widgets;

/// How wide the menu is now.
pub fn width(app: &App) -> f32 {
    if app.settings.mini_guide {
        theme::GUIDE_MINI_WIDTH
    } else {
        theme::guide_width()
    }
}

/// Each page's icon, and its icon while that page shows (YouTube Music
/// fills the one showing).
const PAGES: [((Icon, Icon), &str, Route); 4] = [
    ((Icon::Home, Icon::HomeFilled), "Home", Route::Home),
    (
        (Icon::Explore, Icon::ExploreFilled),
        "Explore",
        Route::Explore,
    ),
    (
        (Icon::Library, Icon::SavedToLibrary),
        "Library",
        Route::LibraryRecent,
    ),
    // YTFast's own recommendations, apart from YouTube's (the owner's
    // choice, 20 October 2026).
    ((Icon::Radar, Icon::Radar), "Radar", Route::Radar),
];

pub fn show(app: &App, ui: &mut egui::Ui) {
    let mini = app.settings.mini_guide;
    // The open menu is solid `#030303` (an album's background stays behind
    // it); the strip is see-through until the page scrolls.
    // Premium: the player page's colours show through it.
    let solid = app.page_scrolled.get() || (app.now_playing && !theme::premium());
    let shown = ui
        .ctx()
        .animate_bool_with_time(egui::Id::new("guide-solid"), solid, 0.2);
    let refine = theme::apple_refine();
    let fill = if mini {
        PALETTE.window.gamma_multiply(shown)
    } else if theme::premium() || refine {
        // Premium: see-through, one background behind the menu and page.
        egui::Color32::TRANSPARENT
    } else {
        PALETTE.window
    };
    egui::Panel::left(if mini { "guide-mini" } else { "guide" })
        .exact_size(width(app))
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(fill))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(8.0);
            if mini {
                // Once the page scrolls, a white@0.10 line at the strip's
                // right edge (`#mini-guide-background`).
                if shown > 0.0 {
                    ui.painter().vline(
                        rect.right() - 0.5,
                        rect.y_range(),
                        egui::Stroke::new(1.0, PALETTE.outline.gamma_multiply(shown)),
                    );
                }
                for (icon, text, route) in PAGES {
                    mini_item(app, ui, icon, text, route);
                }
                return;
            }
            // Apple Music Refine: glass with an edge at its right, its
            // entries 24 high (26.7 apart), no divider, New playlist right
            // under them.
            // Darky: Apple's list, 30 high, "Playlists" over the
            // playlists with its + beside it.
            if theme::darky() {
                ui.painter().vline(
                    rect.right() - 0.5,
                    rect.y_range(),
                    egui::Stroke::new(1.0, egui::Color32::from_white_alpha(26)),
                );
                darky_menu(app, ui);
                return;
            }
            if refine {
                crate::better_lyrics::apple_refine_guide(app, ui.painter(), rect);
                for (icon, text, route) in PAGES {
                    refine_nav_item(app, ui, icon, text, route);
                }
                new_playlist(app, ui);
                ui.add_space(16.0);
                playlists(app, ui);
                return;
            }
            // The hairline between the menu and the page (Glassy Blur's:
            // `0.67px solid` white@0.10).
            let edge = if theme::glassy_blur() {
                egui::Stroke::new(0.67, egui::Color32::from_white_alpha(26))
            } else {
                egui::Stroke::new(1.0, PALETTE.divider)
            };
            ui.painter()
                .vline(rect.right() - edge.width / 2.0, rect.y_range(), edge);
            for (icon, text, route) in PAGES {
                nav_item(app, ui, icon, text, route);
            }
            ui.add_space(24.0);
            ui.painter().hline(
                (rect.left() + 24.0)..=(rect.right() - 24.0),
                ui.cursor().top() + 0.5,
                egui::Stroke::new(1.0, PALETTE.divider),
            );
            // The divider is a border, a point high, then 24.
            if theme::premium() {
                // Premium: "YOUR LIBRARY" over New playlist.
                ui.add_space(20.0);
                let (heading, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                ui.painter().text(
                    pos2(heading.left() + 24.0, heading.center().y),
                    Align2::LEFT_CENTER,
                    "YOUR LIBRARY",
                    theme::medium(11.0),
                    PALETTE.dim,
                );
            } else {
                ui.add_space(25.0);
            }
            new_playlist(app, ui);
            ui.add_space(16.0);
            playlists(app, ui);
        });
}

/// Darky's menu, as Apple Music's: Home, Explore, Library and Radar 30
/// high from 20 under the top bar (x 31, 178 wide; an icon 18 and the name
/// 14); "Playlists" (14 bold) with a + for a new playlist at its right;
/// the playlists 30 high, a note 16 and the name, no second line.
fn darky_menu(app: &App, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    for (icons, text, route) in PAGES {
        let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        let rect = slot.shrink2(vec2(31.0, 0.0));
        let response = ui.interact(rect, ui.id().with(("nav", text)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
        theme::pointing(ui, &response);
        let lit = showing(app, &route);
        entry_fill(ui, rect, lit, response.hovered());
        let icon = if lit { icons.1 } else { icons.0 };
        let spot = Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.center().y - 9.0),
            Vec2::splat(18.0),
        );
        theme::paint_icon(ui, icon, spot, 18.0, PALETTE.text);
        let font = if lit {
            theme::medium(14.0)
        } else {
            theme::regular(14.0)
        };
        ui.painter().text(
            pos2(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font,
            PALETTE.text,
        );
        if response.clicked() {
            app.act(Action::Navigate(route));
        }
    }
    ui.add_space(4.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().text(
        pos2(row.left() + 19.0, row.center().y),
        Align2::LEFT_CENTER,
        "Playlists",
        theme::bold(14.0),
        PALETTE.text,
    );
    let plus = Rect::from_center_size(pos2(row.left() + 198.0, row.center().y), Vec2::splat(28.0));
    let response = ui.interact(plus, ui.id().with("new-playlist"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "New playlist"));
    theme::pointing(ui, &response);
    if response.hovered() {
        ui.painter()
            .circle_filled(plus.center(), 14.0, egui::Color32::from_white_alpha(26));
    }
    theme::paint_icon(ui, Icon::Plus, plus, 22.0, PALETTE.text);
    if response.clicked() {
        app.act(Action::OpenDialog(Dialog::NewPlaylist {
            name: String::new(),
            description: String::new(),
            privacy: Default::default(),
            songs: Vec::new(),
            source: None,
        }));
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("guide-playlists")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let library = match app.pages.get(&Route::Library) {
                Some(Loadable::Ready(page)) => Some(page),
                _ => None,
            };
            let cards: Vec<&Card> = library
                .into_iter()
                .flat_map(|page| &page.sections)
                .flat_map(|section| &section.items)
                .filter_map(|item| match item {
                    Item::Card(card) => Some(card),
                    _ => None,
                })
                .collect();
            let liked = cards
                .iter()
                .find(|card| browse_id(card) == Some("VLLM"))
                .map(|card| (*card).clone())
                .unwrap_or_else(liked_music);
            darky_playlist(app, ui, &liked, Route::Liked);
            for card in cards {
                let Some(Target::Browse { id, params, .. }) = &card.open else {
                    continue;
                };
                if id == "VLLM" {
                    continue;
                }
                darky_playlist(app, ui, card, Route::browse(id.clone(), params.clone()));
            }
            ui.add_space(8.0);
        });
}

/// One of Darky's playlists: 30 high, a note 16 at 12 in, the name 14/500
/// at 39 in (`padding-left: 39px`), its card's menu on a right-click.
fn darky_playlist(app: &App, ui: &mut egui::Ui, card: &Card, route: Route) {
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    if !ui.is_rect_visible(slot) {
        return;
    }
    let rect = slot.shrink2(vec2(31.0, 0.0));
    let response = ui.interact(rect, ui.id().with(("playlist", &route)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &card.title));
    theme::pointing(ui, &response);
    theme::context_menu(&response).show(|ui| widgets::card_menu_in_library(app, ui, card));
    entry_fill(ui, rect, showing(app, &route), response.hovered());
    let spot = Rect::from_min_size(
        pos2(rect.left() + 12.0, rect.center().y - 8.0),
        Vec2::splat(16.0),
    );
    theme::paint_icon(ui, Icon::Music, spot, 16.0, PALETTE.text);
    theme::paint_line(
        ui,
        pos2(rect.left() + 39.0, rect.center().y - 8.4),
        &card.title,
        theme::medium(14.0),
        PALETTE.text,
        rect.width() - 39.0 - 8.0,
    );
    if response.clicked() {
        app.act(Action::Navigate(route));
    }
}

/// The library's playlists, Liked Music first, in a list that scrolls.
fn playlists(app: &App, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("guide-playlists")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let library = match app.pages.get(&Route::Library) {
                Some(Loadable::Ready(page)) => Some(page),
                _ => None,
            };
            let cards = library
                .into_iter()
                .flat_map(|page| &page.sections)
                .flat_map(|section| &section.items)
                .filter_map(|item| match item {
                    Item::Card(card) => Some(card),
                    _ => None,
                });
            // Liked Music first, with its card's menu once the Library has
            // come (its pin).
            let liked = cards
                .clone()
                .find(|card| browse_id(card) == Some("VLLM"))
                .cloned()
                .unwrap_or_else(liked_music);
            playlist_item(app, ui, &liked, Route::Liked);
            for card in cards {
                let Some(Target::Browse { id, params, .. }) = &card.open else {
                    continue;
                };
                // Liked Music is already listed first.
                if id == "VLLM" {
                    continue;
                }
                let route = Route::browse(id.clone(), params.clone());
                playlist_item(app, ui, card, route);
            }
            ui.add_space(8.0);
        });
}

/// Apple Music Refine's Home, Explore, Library (and Radar): 24 high, 26.7
/// apart (`min-height: 18px`, measured), r 6, no fill for the page showing
/// (`background: transparent`), white@0.08 under the pointer; the icon 24
/// at 16 in, the name 16 at 60 in.
fn refine_nav_item(app: &App, ui: &mut egui::Ui, icons: (Icon, Icon), text: &str, route: Route) {
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.7), Sense::hover());
    let rect = Rect::from_min_max(
        pos2(slot.left() + 8.0, slot.top()),
        pos2(slot.right() - 8.0, slot.top() + 24.0),
    );
    let response = ui.interact(rect, ui.id().with(("nav", text)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    theme::pointing(ui, &response);
    let lit = showing(app, &route);
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            egui::Color32::from_white_alpha(20),
        );
    }
    let icon_rect = Rect::from_min_size(
        pos2(rect.left() + 16.0, rect.center().y - 12.0),
        Vec2::splat(24.0),
    );
    let icon = if lit { icons.1 } else { icons.0 };
    theme::paint_icon(ui, icon, icon_rect, 24.0, PALETTE.text);
    let font = if lit {
        theme::medium(16.0)
    } else {
        theme::regular(16.0)
    };
    ui.painter().text(
        pos2(rect.left() + 60.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        PALETTE.text,
    );
    if response.clicked() {
        app.act(Action::Navigate(route));
    }
}

/// An entry's fill: white@0.10 for the page showing, white@0.20 under the
/// pointer (`--ytmusic-guide-hover`).
fn entry_fill(ui: &egui::Ui, rect: Rect, lit: bool, hovered: bool) {
    // Glassy Blur and Darky: white@0.15 for the page showing, white@0.10
    // under the pointer, corners 12.
    if theme::glassy() {
        let fill = if lit {
            egui::Color32::from_white_alpha(38)
        } else if hovered {
            egui::Color32::from_white_alpha(26)
        } else {
            return;
        };
        ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
        return;
    }
    let fill = if lit {
        PALETTE.surface
    } else if hovered {
        PALETTE.surface_hover
    } else {
        return;
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
}

/// Whether an entry takes the fill under the pointer: also when the
/// keyboard is on it, in the Premium theme.
fn lit_by(response: &egui::Response) -> bool {
    response.hovered() || (theme::premium() && response.has_focus())
}

/// Whether `route` is the page showing (not hidden by the player page).
fn showing(app: &App, route: &Route) -> bool {
    // Library stays lit on all its tabs, as on YouTube Music; the page's
    // entry stays lit under the player page, which covers only the page.
    let library = |r: &Route| r.library_tab().is_some();
    app.route == *route
        || (*route == Route::LibraryRecent && library(&app.route))
        // The listener's numbers are Radar's.
        || (*route == Route::Radar && app.route == Route::Stats)
}

/// Home, Explore, Library: an icon and a name, 48 high.
fn nav_item(app: &App, ui: &mut egui::Ui, icons: (Icon, Icon), text: &str, route: Route) {
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    let premium = theme::premium();
    // Glassy Blur: 8 further in at each side (`margin: 0 8px`).
    let rect = slot.shrink2(if premium {
        vec2(12.0, 2.0)
    } else if theme::glassy() {
        vec2(16.0, 0.0)
    } else {
        vec2(8.0, 0.0)
    });
    let response = ui.interact(rect, ui.id().with(("nav", text)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    theme::pointing(ui, &response);
    let lit = showing(app, &route);
    entry_fill(ui, rect, lit, lit_by(&response));
    let icon_rect = Rect::from_min_size(
        pos2(rect.left() + 16.0, rect.center().y - 12.0),
        Vec2::splat(24.0),
    );
    let icon = if lit { icons.1 } else { icons.0 };
    // Glassy Blur: Apple Music's grids for Explore and Library.
    let icon = match route {
        Route::Explore if theme::glassy_blur() => Icon::GlassyExplore,
        Route::LibraryRecent if theme::glassy_blur() => Icon::GlassyLibrary,
        _ => icon,
    };
    theme::paint_icon(ui, icon, icon_rect, 24.0, PALETTE.text);
    // 16/400, and 500 for the page showing (Premium: 15, the others
    // quieter).
    let size = if premium { 15.0 } else { 16.0 };
    let font = if lit {
        theme::medium(size)
    } else {
        theme::regular(size)
    };
    let color = if premium && !lit {
        PALETTE.secondary
    } else {
        PALETTE.text
    };
    ui.painter().text(
        pos2(rect.left() + 60.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
    if response.clicked() {
        app.act(Action::Navigate(route));
    }
}

/// The same pages with the menu closed: entries 56×65 one under another,
/// the icon 24 from 12 in, 5 under it the name 10/500.
fn mini_item(app: &App, ui: &mut egui::Ui, icons: (Icon, Icon), text: &str, route: Route) {
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 65.0), Sense::hover());
    let rect = slot.shrink2(vec2(8.0, 0.0));
    let response = ui.interact(rect, ui.id().with(("mini", text)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    theme::pointing(ui, &response);
    let lit = showing(app, &route);
    entry_fill(ui, rect, lit, lit_by(&response));
    let icon_rect = Rect::from_min_size(
        pos2(rect.center().x - 12.0, rect.top() + 12.0),
        Vec2::splat(24.0),
    );
    let icon = if lit { icons.1 } else { icons.0 };
    theme::paint_icon(ui, icon, icon_rect, 24.0, PALETTE.text);
    ui.painter().text(
        pos2(rect.center().x, rect.top() + 47.0),
        Align2::CENTER_CENTER,
        text,
        theme::medium(10.0),
        PALETTE.text,
    );
    if response.clicked() {
        app.act(Action::Navigate(route));
    }
}

/// "+ New playlist", a wide pill: 200 wide, 20 in (measured signed in).
fn new_playlist(app: &App, ui: &mut egui::Ui) {
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    let rect = slot.shrink2(vec2(20.0, 0.0));
    let response = ui.interact(rect, ui.id().with("new-playlist"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "New playlist"));
    theme::pointing(ui, &response);
    // Darky: no fill until the pointer is on it.
    let fill = if response.hovered() {
        PALETTE.surface_hover
    } else if theme::darky() {
        egui::Color32::TRANSPARENT
    } else {
        PALETTE.surface
    };
    let corners = if theme::premium() { 10 } else { 18 };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(corners), fill);
    // YouTube's tonal button: its icon 24 with 6 after it, words 14/500
    // `#f1f1f1`, together centred.
    let words = ui.painter().layout_no_wrap(
        "New playlist".to_string(),
        theme::medium(14.0),
        PALETTE.button,
    );
    let left = rect.center().x - (words.size().x + 24.0) / 2.0;
    let plus = Rect::from_min_size(pos2(left - 6.0, rect.center().y - 12.0), Vec2::splat(24.0));
    theme::paint_icon(ui, Icon::Plus, plus, 24.0, PALETTE.button);
    ui.painter().galley(
        pos2(left + 24.0, rect.center().y - words.size().y / 2.0),
        words,
        PALETTE.button,
    );
    if response.clicked() {
        app.act(Action::OpenDialog(Dialog::NewPlaylist {
            name: String::new(),
            description: String::new(),
            privacy: Default::default(),
            songs: Vec::new(),
            source: None,
        }));
    }
}

/// A card's page (`VL...` for a playlist), when it opens one.
fn browse_id(card: &Card) -> Option<&str> {
    match &card.open {
        Some(Target::Browse { id, .. }) => Some(id),
        _ => None,
    }
}

/// Liked Music, before the Library's own card for it has come: no pin to
/// offer yet (its token comes with that card).
fn liked_music() -> Card {
    Card {
        title: "Liked Music".into(),
        subtitle: "Auto playlist".into(),
        thumbnail: None,
        round: false,
        open: Some(Target::Browse {
            id: "VLLM".into(),
            kind: PageKind::Playlist,
            params: None,
        }),
        play: Some(Target::Watch {
            video_id: None,
            playlist_id: Some("LM".into()),
        }),
        podcast: None,
        look: CardLook::default(),
        menu: None,
    }
}

/// A playlist: its name over a quieter line (who made it), 56 high
/// (measured signed in: padding 4 16, the two lines centred). Premium: its
/// cover and its name, 52 high, who made it under the pointer. A right
/// click opens its card's menu, as in the Library (YTFast's own: YouTube
/// Music's menu has none).
fn playlist_item(app: &App, ui: &mut egui::Ui, card: &Card, route: Route) {
    let (title, thumbnail) = (&card.title, card.thumbnail.as_ref());
    let subtitle = who_made(&card.subtitle);
    let premium = theme::premium();
    // Apple Music Refine's are 43 high (padding 4 16, measured), r 6,
    // white@0.08 under the pointer, no fill for the page showing.
    let refine = theme::apple_refine();
    let height = if premium {
        52.0
    } else if refine {
        43.0
    } else {
        56.0
    };
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(slot) {
        return;
    }
    let rect = slot.shrink2(vec2(if theme::glassy() { 16.0 } else { 8.0 }, 0.0));
    let response = ui.interact(rect, ui.id().with(("playlist", &route)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    theme::pointing(ui, &response);
    // Every playlist here is in the library.
    theme::context_menu(&response).show(|ui| widgets::card_menu_in_library(app, ui, card));
    let hovered = ui.rect_contains_pointer(rect);
    if refine {
        if hovered {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(6),
                egui::Color32::from_white_alpha(20),
            );
        }
    } else {
        entry_fill(
            ui,
            rect,
            showing(app, &route),
            hovered || (premium && response.has_focus()),
        );
    }
    // Glassy Blur: a playlist's note before each one, 8 left of the entry
    // and level with its name (`::before`, `left: -8px`).
    if theme::glassy_blur() {
        let at = Rect::from_min_size(pos2(rect.left() - 8.0, rect.top() + 4.0), Vec2::splat(24.0));
        theme::paint_icon(ui, Icon::GlassyPlaylist, at, 24.0, PALETTE.text);
    }
    // Under the pointer, a white disc 24 with a play icon 16 at the right
    // (16 in), and the words stop 50 from the right.
    let playlist = match &route {
        Route::Liked => Some("LM".to_string()),
        Route::Browse { id, .. } => id.strip_prefix("VL").map(str::to_string),
        _ => None,
    };
    let mut pressed = false;
    if hovered && let Some(playlist) = &playlist {
        let disc = Rect::from_center_size(
            pos2(rect.right() - 16.0 - 12.0, rect.center().y),
            Vec2::splat(24.0),
        );
        let play = ui.interact(
            disc,
            ui.id().with(("play-playlist", &route)),
            Sense::click(),
        );
        play.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Play {title}"))
        });
        if theme::dynamic() {
            // Dynamic Background: the icon alone, white (`#play-button`
            // clear).
            theme::paint_icon(ui, Icon::Play, disc, 18.0, PALETTE.text);
        } else {
            ui.painter()
                .circle_filled(disc.center(), 12.0, PALETTE.text);
            theme::paint_icon(ui, Icon::Play, disc, 16.0, PALETTE.ink);
        }
        if play.clicked() {
            pressed = true;
            app.act(Action::QueuePlaylist(
                playlist.clone(),
                crate::app::QueueMode::Play,
            ));
        }
    }
    if premium {
        let art = Rect::from_min_size(
            pos2(rect.left() + 12.0, rect.center().y - 17.0),
            Vec2::splat(34.0),
        );
        if route == Route::Liked {
            // Liked Music has no cover: a glass tile with its thumb.
            ui.painter().rect_filled(
                art,
                CornerRadius::same(7),
                egui::Color32::from_white_alpha(20),
            );
            theme::paint_icon(ui, Icon::ThumbsUpFilled, art, 18.0, PALETTE.accent);
        } else {
            widgets::cover_with(app, ui, art, thumbnail, CornerRadius::same(7));
        }
        let left = art.right() + 12.0;
        let width = (rect.right() - left - if hovered { 50.0 } else { 12.0 }).max(0.0);
        theme::paint_line(
            ui,
            pos2(left, rect.center().y - 8.4),
            title,
            theme::medium(14.0),
            PALETTE.text,
            width,
        );
        if response.clicked() && !pressed {
            app.act(Action::Navigate(route));
        }
        response.on_hover_text(subtitle);
        return;
    }
    let left = rect.left() + 16.0;
    let width = rect.width() - 16.0 - if hovered { 50.0 } else { 16.0 };
    // Its name 14/500 on an 18 line at 10.5, 3 under it the line under,
    // 12/400 on a 16 line (measured: 10.5 and 30.5 from the top); in Apple
    // Music Refine's 43 the two centred the same way.
    let top = rect.top() + (height - 56.0) / 2.0;
    theme::paint_line(
        ui,
        pos2(left, top + 11.1),
        title,
        theme::medium(14.0),
        PALETTE.text,
        width,
    );
    let mut below = pos2(left, top + 31.3);
    let mut below_width = width;
    if route == Route::Liked {
        // Its "Pinned" badge: the filled pin, white@0.7 (KEEP).
        let pin = Rect::from_min_size(below + vec2(0.0, 1.2), Vec2::splat(12.0));
        theme::paint_icon(ui, Icon::PinFilled, pin, 12.0, PALETTE.secondary);
        below.x += 16.0;
        below_width -= 16.0;
    }
    theme::paint_line(
        ui,
        below,
        subtitle,
        theme::regular(12.0),
        PALETTE.secondary,
        below_width,
    );
    if response.clicked() && !pressed {
        app.act(Action::Navigate(route));
    }
}

/// What YouTube Music's menu says under a playlist: who made it, without
/// the Library's count of songs (measured signed in, 8 November 2026:
/// "Likheet Shetty", where the Library says "Likheet Shetty • 177
/// tracks"; Liked Music's "Auto playlist").
fn who_made(subtitle: &str) -> &str {
    subtitle.split(" \u{2022} ").next().unwrap_or(subtitle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_says_who_made_it_without_its_count() {
        assert_eq!(
            who_made("Likheet Shetty \u{2022} 177 tracks"),
            "Likheet Shetty"
        );
        assert_eq!(who_made("Auto playlist"), "Auto playlist");
        assert_eq!(who_made(""), "");
    }
}
