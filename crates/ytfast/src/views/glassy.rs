//! The player page of two looks from Better Lyrics' theme store, both by
//! ankit008-mishra, which share Apple Music's lyrics: Glassy Blur (on
//! Dynamic Background's background, `views::dynamic`) and Apple Music
//! Refine (on its own, darker one, `dynamic::APPLE_REFINE_WASH`). Each look's
//! cover, icon tabs and lyrics, in SF Pro Display Bold, as its [`Style`]
//! says. Full-screen column widths and artwork positions measured on
//! music.youtube.com wearing the themes as Better Lyrics compiles them
//! (`docs/look/better-lyrics-themes.md`).

use std::sync::Arc;

use egui::epaint::Shadow;
use egui::{
    Color32, CornerRadius, Galley, Layout, Painter, Pos2, Rect, Sense, UiBuilder, pos2, vec2,
};

use crate::app::{Action, App, NpTab};
use crate::lyrics::{Lyrics, State, Word};
use crate::queue::Entry;
use crate::theme::{self, Icon, PALETTE};
use crate::views::{lyric_lines, now_playing, page, queue_panel, video, widgets};

/// How a look draws its player page here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Style {
    /// The cover's corners.
    pub cover_radius: u8,
    /// Its shadow, if it has one.
    pub cover_shadow: Option<Shadow>,
    /// A thin outline round it, if it has one.
    pub cover_outline: Option<Color32>,
    /// Its largest side, as a share of the window's height, if capped.
    pub cover_share: Option<f32>,
    /// Centred in its room under the switch (YouTube Music's), not at its
    /// top.
    pub cover_centred: bool,
    /// The tabs' icons, their sizes, and how far below the tab's middle
    /// each sits: Up next, Lyrics, Related.
    pub tab_icons: [(Icon, f32, f32); 3],
    /// A line under the tabs.
    pub tab_line: bool,
    /// The lyrics' size (`--blyrics-font-size`).
    pub size: f32,
    /// How much wider than the panel the lyrics' lines are.
    pub wider: f32,
    /// The words rise into place as they are sung for lyrics timed by the
    /// line too, not only for those timed word by word.
    pub rise_always: bool,
    /// What is under a line (in Latin letters, in English), at this share
    /// of the inactive white.
    pub under: f32,
    /// How long the words' colour takes to change, in seconds
    /// (`--blyrics-lyric-scroll-duration`).
    pub lit_seconds: f32,
    /// Full screen as the theme's picture in the store shows it.
    pub full_screen: FullScreenLayout,
}

/// Full-screen columns in the two store stylesheets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FullScreenLayout {
    Glassy,
    Refine,
}

/// Glassy Blur's: the cover at most 55% of the window's height at the top
/// of its room (`max-width: 55vh`, `margin: 0 auto`), corners 16, shadow
/// `0 20px 50px` black@0.40; its own icons (35, 42, 35); the lyrics 50
/// (the Dynamic Background part's `:root` comes after the Apple part's 3rem
/// and 5rem), every word rising as sung, all lines at 40% before the first
/// (Dynamic Background's `opacity: 0.4`); the words' colour over 0.5 s.
pub(super) const GLASSY: Style = Style {
    cover_radius: 16,
    cover_shadow: Some(Shadow {
        offset: [0, 20],
        blur: 50,
        spread: 0,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 102),
    }),
    cover_outline: None,
    cover_share: Some(COVER_SHARE),
    cover_centred: false,
    tab_icons: [
        (Icon::GlassyQueue, 35.0, 0.0),
        (Icon::GlassyLyrics, 42.0, 0.0),
        (Icon::GlassyRelated, 35.0, 0.0),
    ],
    tab_line: false,
    size: 50.0,
    wider: WIDER,
    rise_always: true,
    under: 1.0,
    lit_seconds: 0.5,
    full_screen: FullScreenLayout::Glassy,
};

/// Apple Music Refine's: the cover as large as YouTube Music makes it,
/// centred in its room, corners 20 (`2rem`), a `0.67px` outline of
/// `rgb(175 175 175 / 15%)`, no shadow; its tabs the characters ≡, ❞ and ∞
/// in SF Pro (50, 50 and 41), each in a block 60 high centred in its tab:
/// their ink 28 by 25 a little low, 38 by 24 high (a quotation mark) and
/// 37 by 18 a little low, drawn with Glassy Blur's icons sized and placed
/// to match; over a `0.67px` line of white@0.10; the lyrics `5.8rem` (58),
/// words rising only
/// when timed word by word (`translateY(0px) !important` for lyrics timed
/// by the line), every line at full before the first, on lines as wide as
/// the panel less the room Chrome keeps for the scroll bar on Windows
/// (measured: 449 in a panel 464 wide); what is under a line at 55%
/// (`opacity: 0.55`); the words' colour over 0.4 s.
pub(super) const APPLE_REFINE: Style = Style {
    cover_radius: 20,
    cover_shadow: None,
    cover_outline: Some(Color32::from_rgba_premultiplied(26, 26, 26, 38)),
    cover_share: None,
    cover_centred: true,
    tab_icons: [
        (Icon::GlassyQueue, 38.0, 3.5),
        (Icon::GlassyLyrics, 62.0, -5.0),
        (Icon::GlassyRelated, 40.0, 2.5),
    ],
    tab_line: true,
    size: 58.0,
    wider: -page::CHROME_SCROLL_BAR,
    rise_always: false,
    under: 0.55,
    lit_seconds: 0.4,
    full_screen: FullScreenLayout::Refine,
};

/// The look being drawn's.
pub(super) fn style() -> &'static Style {
    if theme::apple_refine() {
        &APPLE_REFINE
    } else {
        &GLASSY
    }
}

/// Glassy Blur's cover at most 55% of the window's height (`max-width:
/// 55vh`), on the page and in full screen.
pub(super) const COVER_SHARE: f32 = 0.55;
/// The player bar the player page is laid out over
/// (`--ytmusic-player-bar-height`), whatever the look draws.
const PAGE_BAR: f32 = 72.0;
/// Glassy Blur's lyrics' scroll area is 10 wider than the panel
/// (`#tab-renderer`, measured: 474 beside a panel 464 wide), its scroll bar
/// hidden.
const WIDER: f32 = 10.0;
/// The lyrics' lines are 1.333 times their size apart, with `2rem` above
/// and below each line and `0.25em` at its sides.
const LINE_SPACING: f32 = 1.333;
const PAD_Y: f32 = 20.0;
const PAD_EM: f32 = 0.25;
/// Above the first line (`.blyrics-container { padding-top: 2rem }`).
const TOP: f32 = 20.0;
/// Every line is drawn at 95% from its left middle (`scale(0.95)`): the
/// theme's rule for the line being sung loses to its rule for all lines.
const SCALE: f32 = 0.95;
/// Where the line being sung sits: its middle 37% of the way down (Better
/// Lyrics' `blyrics-target-scroll-pos-ratio`).
const AT: f32 = 0.37;
/// Words not being sung: white at 20% (`--blyrics-lyric-inactive-color`).
const INACTIVE: f32 = 0.2;

fn line_brightness(lit: f32) -> f32 {
    let inactive = crate::import_theme::inactive(INACTIVE);
    inactive + (1.0 - inactive) * lit
}
/// How far a word sits below its place until it is sung
/// (`translateY(3px)`), and how long after its own length it takes to rise
/// (`calc(var(--blyrics-duration) + 200ms)`, from 0.05 s before it starts).
const DROP: f32 = 3.0;
const RISE_MORE: f64 = 0.2;
const RISE_EARLY: f64 = 0.05;
/// The blur of the lines after the one being sung, in points: 2, 3.5, 5,
/// 6.5, 8, then 9.5 (the theme's "progressive blur").
const AHEAD_BLUR: [f32; 6] = [2.0, 3.5, 5.0, 6.5, 8.0, 9.5];
/// A line already sung goes (`opacity: 0`, `blur(5px)`).
const SUNG_BLUR: f32 = 5.0;
/// Chrome thickens SF Pro Display Bold once more for the theme's
/// `font-weight: 600` (the font is declared as one plain face): about 0.75
/// points at the lyrics' size.
const BOLDER: f32 = 0.7;

/// The player page in Glassy Blur and Apple Music Refine, over the
/// background the caller painted.
pub(super) fn page(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    let style = style();
    let area = ui.max_rect();
    let window = ui.ctx().content_rect();
    if app.fullscreen {
        return full_screen(app, ui, entry, area, window, style);
    }
    // Apple Music Refine's player bar floats 20 over the window's foot,
    // taking 80 of it, but its player page is laid out over YouTube
    // Music's 72 (measured: the panel's foot 72 over the window's).
    let area = Rect::from_min_max(
        area.min,
        pos2(
            area.right(),
            area.bottom() + (theme::player_bar_height() - PAGE_BAR).max(0.0),
        ),
    );
    let share = if theme::glassy_blur() && video::shown(app) {
        now_playing::StorePanel::GlassyVideo
    } else {
        now_playing::StorePanel::Half
    };
    let places = now_playing::places_sharing(window.width(), area, share);
    video::switch(app, ui, places.switch);
    let (art, room) = cover_places(&places, area, window, style);
    picture(app, ui, entry, art, room, style);
    let mut panel = ui.new_child(
        UiBuilder::new()
            .max_rect(places.panel)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    panel.spacing_mut().item_spacing.y = 0.0;
    tabs(app, &mut panel, entry, style);
    match app.np_tab {
        NpTab::UpNext => queue_panel::list(app, &mut panel),
        NpTab::Lyrics => lyrics(app, &mut panel, entry, false, style),
        NpTab::Related => {
            let look = related_look(panel.available_width());
            now_playing::related_in(app, &mut panel, entry, &look);
        }
    }
}

/// The narrowest a column of songs is in the store looks' Related: a
/// cover, a name that can be read, and its like.
const RELATED_COLUMN: f32 = 280.0;

/// Related in the store looks' panel: YouTube Music's sizes, but its songs
/// in as many columns as keep their names readable: one, two or three
/// across the panel, each at least 280 wide, 16 apart (more columns scroll
/// sideways). YouTube Music's own columns are 216 wide whatever the room,
/// which cuts nearly every name short ("Blue Note ...").
fn related_look(width: f32) -> page::Look {
    let panel = page::Look::PANEL;
    let gap = panel.column_gap;
    let across = ((width + gap) / (RELATED_COLUMN + gap))
        .floor()
        .clamp(1.0, 3.0);
    page::Look {
        column: ((width - gap * (across - 1.0)) / across).max(panel.column),
        ..panel
    }
}

/// Where the cover goes left of the panel, and the room it is in. The
/// Song and Video switch (32 high) and the page's space above again under
/// it come first (64 under the column's top at 1280, where that space is
/// 32; measured on both themes); then Glassy Blur's cover sits at the
/// room's top (`margin: 0 auto`), Apple Music Refine's in its middle
/// (YouTube Music's).
pub(super) fn cover_places(
    places: &now_playing::Places,
    area: Rect,
    window: Rect,
    style: &Style,
) -> (Rect, Rect) {
    let column_top = places.switch.top();
    let above = (column_top - area.top()).max(0.0);
    let room = Rect::from_min_max(
        pos2(
            places.room.left(),
            (column_top + above + 32.0).min(places.room.bottom()),
        ),
        places.room.max,
    );
    // Without a share of its own, YouTube Music's largest (800).
    let largest = style
        .cover_share
        .map_or(800.0, |share| window.height() * share);
    let art = if style.cover_centred {
        now_playing::cover_in(room, largest)
    } else {
        top_square_in(room, largest)
    };
    (art, room)
}

/// The largest square in `room` of at most `largest`, at its top, centred
/// across it (`#player` is the first thing in its column).
pub(super) fn top_square_in(room: Rect, largest: f32) -> Rect {
    let side = room.width().min(room.height()).min(largest).max(0.0);
    Rect::from_min_size(
        pos2(room.center().x - side / 2.0, room.top()),
        vec2(side, side),
    )
}

/// The cover at `art`, or in the video mode the video in `room`, with the
/// look's corners, shadow and outline.
fn picture(app: &App, ui: &egui::Ui, entry: &Entry, art: Rect, room: Rect, style: &Style) {
    let corners = CornerRadius::same(style.cover_radius);
    let edge = |place: Rect| {
        if let Some(color) = style.cover_outline {
            ui.painter().rect_stroke(
                place,
                corners,
                egui::Stroke::new(0.67, color),
                egui::StrokeKind::Outside,
            );
        }
    };
    if video::shown(app) {
        let place = now_playing::video_in(room);
        if let Some(shadow) = style.cover_shadow {
            ui.painter().add(shadow.as_shape(place, corners));
        }
        video::paint(app, ui, place, corners);
        edge(place);
        super::dynamic::cover_click(app, ui, place);
        return;
    }
    let thumb = entry.track.thumbnail.as_ref();
    let place = widgets::shape_in(art, thumb);
    if let Some(shadow) = style.cover_shadow {
        ui.painter().add(shadow.as_shape(place, corners));
    }
    if !widgets::big_picture(app, ui, art, thumb, corners) {
        ui.painter().rect_filled(place, corners, PALETTE.thumb);
    }
    edge(place);
    super::dynamic::cover_click(app, ui, art);
    video::note(app, ui, art);
}

/// Apple Music's icon tabs (`tp-yt-paper-tab`): Up next's three lines,
/// Lyrics' quotes and Related's infinity, the panel's width shared between
/// them, each 50 high with 8 at either side, corners 8. The one chosen at
/// full strength on white@0.15, the others at 40% (80% on white@0.08 under
/// the pointer), changing over 0.2 s; under them, in Apple Music Refine, a
/// line of white@0.10. Lyrics stays at 15% when the song has none. (The
/// themes show the others at 5%, which hides that they are there.)
fn tabs(app: &App, ui: &mut egui::Ui, entry: &Entry, style: &Style) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
    if style.tab_line {
        ui.painter().hline(
            bar.x_range(),
            bar.top() + 48.7,
            egui::Stroke::new(0.67, Color32::from_white_alpha(26)),
        );
    }
    let no_lyrics = matches!(app.lyrics.get(&entry.track.video_id), Some(State::Missing));
    let [queue, words, related] = style.tab_icons;
    let tabs = [
        (NpTab::UpNext, queue, "Up next"),
        (NpTab::Lyrics, words, "Lyrics"),
        (NpTab::Related, related, "Related"),
    ];
    let slot = bar.width() / tabs.len() as f32;
    for (index, (tab, (icon, size, below), name)) in tabs.into_iter().enumerate() {
        let left = bar.left() + slot * index as f32;
        let rect = Rect::from_min_max(
            pos2(left + 8.0, bar.top()),
            pos2(left + slot - 8.0, bar.bottom()),
        );
        let chosen = app.np_tab == tab;
        let enabled = !(tab == NpTab::Lyrics && no_lyrics) || chosen;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, ui.id().with(("glassy-tab", name)), sense);
        theme::pointing_or_not(ui, &response, enabled);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, chosen, name)
        });
        let hovered = enabled && response.hovered();
        let (fill, strength) = if chosen {
            (38.0, 1.0)
        } else if hovered {
            (20.0, 0.8)
        } else if enabled {
            (0.0, 0.4)
        } else {
            (0.0, 0.15)
        };
        let ctx = ui.ctx();
        let fill = ctx.animate_value_with_time(response.id.with("fill"), fill, 0.2);
        let strength = ctx.animate_value_with_time(response.id.with("strength"), strength, 0.2);
        // The tab's opacity dims its fill too.
        let fill = Color32::from_white_alpha((fill * strength).round() as u8);
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        theme::paint_icon(
            ui,
            icon,
            rect.translate(vec2(0.0, below)),
            size,
            Color32::WHITE.gamma_multiply(strength),
        );
        if enabled && response.clicked() {
            app.act(Action::NowPlayingTab(tab));
        }
    }
}

/// The lyrics in the panel (in full screen, without a word while they are
/// looked for or when there are none).
pub(super) fn lyrics(
    app: &App,
    ui: &mut egui::Ui,
    entry: &Entry,
    full_screen: bool,
    style: &Style,
) {
    let message = |ui: &mut egui::Ui, words: &str, spinning: bool| {
        ui.add_space(48.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if spinning {
                ui.add(egui::Spinner::new().size(22.0).color(PALETTE.secondary));
                ui.add_space(12.0);
            }
            theme::label(ui, words, theme::medium(20.0), PALETTE.secondary);
        });
    };
    match app.lyrics.get(&entry.track.video_id) {
        None | Some(State::Loading) => message(ui, "Searching for lyrics", true),
        Some(State::Missing) if !full_screen => message(ui, "No lyrics found", false),
        Some(State::Missing) => {}
        Some(State::Ready(lyrics)) => lines(app, ui, lyrics, &entry.track.video_id, style),
    }
}

/// How one line is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LineLook {
    /// Its opacity.
    pub opacity: f32,
    /// Its blur, in points (before the line's 95%).
    pub blur: f32,
    /// Its words lit (white), not at the inactive 20%.
    pub lit: bool,
    /// How long it takes to get there, in seconds.
    pub seconds: f32,
}

/// How line `i` looks with line `current` being sung: the line sung white
/// and sharp; those after it at 20%, blurred more the further they are
/// (2, 3.5, 5, 6.5, 8, then 9.5); those already sung gone. Before any line
/// is sung, the first line is the next one: sharp, the lines after it
/// blurred as after a line sung (the themes blur every line 9.5 then,
/// which left a block of blurred shapes until the singing began). Lyrics
/// without times, a line under the pointer, and every line while scrolled
/// by hand show sharp.
pub(super) fn line_look(i: usize, current: Option<usize>, synced: bool, plain: bool) -> LineLook {
    if !synced {
        // Without times nothing is being sung: every line white.
        return LineLook {
            opacity: 1.0,
            blur: 0.0,
            lit: true,
            seconds: 0.3,
        };
    }
    let lit = current == Some(i);
    if plain {
        return LineLook {
            opacity: 1.0,
            blur: 0.0,
            lit,
            seconds: 0.3,
        };
    }
    match current {
        Some(c) if i == c => LineLook {
            opacity: 1.0,
            blur: 0.0,
            lit: true,
            seconds: 0.3,
        },
        Some(c) if i < c => LineLook {
            opacity: 0.0,
            blur: SUNG_BLUR,
            lit: false,
            seconds: 0.9,
        },
        Some(c) => LineLook {
            opacity: 1.0,
            blur: AHEAD_BLUR[(i - c - 1).min(AHEAD_BLUR.len() - 1)],
            lit: false,
            seconds: 0.5,
        },
        None => LineLook {
            opacity: 1.0,
            blur: match i {
                0 => 0.0,
                _ => AHEAD_BLUR[(i - 1).min(AHEAD_BLUR.len() - 1)],
            },
            lit: false,
            seconds: 0.5,
        },
    }
}

/// Better Lyrics' lines as these themes set them: SF Pro Display Bold at
/// the look's size on lines 1.333 times as tall, each with 20 above and
/// below and a quarter of the size at the sides, all drawn at 95%; the line
/// being sung white (its words lit one by one as they are sung when their
/// times are the source's own), its words rising 3 points into place as
/// they are sung (as the look has it); the lines after it at 20% and
/// blurred more the further they are; those sung fading away. The line
/// sung sits 37% of the way down, gliding there (`lyric_lines::Follower`).
/// A click on a line jumps there; the pointer on a line shows it sharp.
/// Under each line, with Translate on, it in Latin letters (20) and in
/// English (20, 16 under Latin letters), at 20% (of the look's share).
pub(super) fn catalog_lyrics(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    let wide = ui.ctx().content_rect().width() >= 1279.;
    let (size, lit_seconds) = match theme::current() {
        theme::Theme::BetterYtm => (42.5, 0.3),
        theme::Theme::Spotifont => (32.5, 0.15),
        _ => (if wide { 50. } else { 30. }, 0.4),
    };
    let style = Style {
        size,
        lit_seconds,
        wider: 0.,
        rise_always: !theme::lucid(),
        ..GLASSY
    };
    lyrics(app, ui, entry, app.fullscreen, &style);
}

fn catalog_line(i: usize, current: Option<usize>, synced: bool, plain: bool) -> LineLook {
    let mut look = line_look(i, current, synced, plain);
    if !synced || plain {
        return look;
    }
    if theme::lucid() {
        look.seconds = 0.4;
    }
    if theme::spotifont() || theme::better_ytm() {
        let past = current.is_some_and(|c| i < c);
        let fade = past && theme::spotifont();
        look.opacity = if fade { 0.5 } else { 1. };
        look.blur = if fade { 5. } else { 0. };
        look.seconds = if fade { 0.5 } else { 0.3 };
        look.lit |= past && theme::spotifont();
    }
    look
}

/// Scale a cached line about its left centre without rewrapping or
/// rasterising a new font size on every animation frame.
fn scale_line(galley: &Arc<Galley>, scale: f32) -> Arc<Galley> {
    let mut copy = (**galley).clone();
    let middle = copy.size().y * 0.5;
    for placed in &mut copy.rows {
        placed.pos.x *= scale;
        placed.pos.y = middle + (placed.pos.y - middle) * scale;
        let row = Arc::make_mut(&mut placed.row);
        for v in &mut row.visuals.mesh.vertices {
            v.pos.x *= scale;
            v.pos.y *= scale;
        }
    }
    Arc::new(copy)
}

fn lines(app: &App, ui: &mut egui::Ui, lyrics: &Lyrics, video_id: &str, style: &Style) {
    // The look's size where the panel has room for it (449 wide at 1280,
    // as measured); in a smaller window smaller, so a line stays a few
    // rows of words, not one word a row.
    let size =
        crate::import_theme::lyric_size(style.size).min((ui.available_width() / 7.7).max(24.0));
    let scale = if theme::catalog_player() { 1. } else { SCALE };
    let line_height = size
        * if theme::spotifont() {
            1.25
        } else {
            LINE_SPACING
        };
    let (pad_x, pad_y) = if theme::better_ytm() {
        (size * 0.4, size * 0.65)
    } else if theme::spotifont() {
        (15., 15.)
    } else {
        (size * PAD_EM, PAD_Y)
    };
    let id = ui
        .id()
        .with(("glassy-lyrics", video_id, theme::current().store_id()));
    let now = ui.input(|i| i.time);
    let clock = app.lyrics_clock();
    let current = clock.and_then(|position| lyrics.current(position));
    let translated = lyric_lines::translation(app, lyrics, video_id);
    let viewport = ui.available_height();
    let playing = app.audio_status.entry.is_some() && !app.audio_status.paused;
    if playing && let Some(wait) = clock.and_then(|position| lyrics.next_change(position)) {
        theme::repaint_in(
            ui.ctx(),
            std::time::Duration::from_secs_f64(wait.max(crate::lyrics::WORD_FRAME)),
        );
    }
    // Scrolling by hand pauses following for a few seconds, and shows every
    // line sharp meanwhile (`blyrics-user-scrolling`).
    let scrolled = ui.input(|i| i.smooth_scroll_delta.y != 0.0);
    if scrolled && ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        ui.data_mut(|d| d.insert_temp(id.with("manual"), now + 4.0));
    }
    let middles: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let manual_until: f64 = ui.data(|d| d.get_temp(id.with("manual"))).unwrap_or(0.0);
    let manual = now <= manual_until;
    let follow = lyrics.synced && !manual;
    let target = match current {
        Some(i) => middles
            .get(i)
            .map(|middle| (middle - viewport * AT).max(0.0)),
        None => Some(0.0),
    };
    let offset = lyric_lines::follow(ui, id.with("scroll"), target, follow);

    let mut area = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if let Some(offset) = offset {
        area = area.vertical_scroll_offset(offset);
    }
    let drawn = area.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let origin = ui.min_rect().top();
        ui.add_space(TOP);
        let width = ui.available_width();
        // Laid out at 95% so the lines wrap where the full size wraps.
        let inner = (width + style.wider - 2.0 * pad_x).max(0.0) * scale;
        let font = fastframe_fonts::Weight::Bold.font_id(size * scale);
        let latin_font = fastframe_fonts::Weight::Bold.font_id(20.0 * scale);
        let english_font = fastframe_fonts::Weight::Bold.font_id(16.0 * scale);
        let mut new_middles = Vec::with_capacity(lyrics.lines.len());
        let mut rising = false;
        for (i, line) in lyrics.lines.iter().enumerate() {
            let text = if line.text.trim().is_empty() {
                if lyrics.synced { "♪" } else { " " }
            } else {
                line.text.as_str()
            };
            let galley =
                lyric_lines::layout_as_browser(ui, text, &font, inner, Some(line_height * scale));
            // In Latin letters at 20, in English at 20 (16 under Latin
            // letters), 8 under the line.
            let unders: Vec<&str> = lyric_lines::under(translated, i).collect();
            let under: Vec<Arc<Galley>> = unders
                .iter()
                .enumerate()
                .map(|(k, words)| {
                    let font = if unders.len() == 2 && k == 1 {
                        &english_font
                    } else {
                        &latin_font
                    };
                    lyric_lines::layout_as_browser(ui, words, font, inner, None)
                })
                .collect();
            let under_height: f32 = under.iter().map(|g| 8.0 * scale + g.size().y).sum();
            // The line's own box, at full size: its text, what is under it,
            // and 20 above and below.
            let height = (galley.size().y + under_height) / scale + 2.0 * pad_y;
            let sense = if line.start.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
            lyric_lines::name(&response, text, line.start.is_some());
            new_middles.push(rect.center().y - origin);
            let plain = manual || response.hovered();
            let mut look = catalog_line(i, current, lyrics.synced, plain);
            if theme::spotifont() && !plain && current.is_some_and(|c| c == i + 1) {
                let end = lyrics.lines[i + 1].start;
                if let (Some(start), Some(t)) = (end, clock)
                    && t - start < 0.3
                {
                    look.opacity = 1.;
                    look.blur = 0.;
                    if playing {
                        theme::repaint_in(
                            ui.ctx(),
                            std::time::Duration::from_secs_f64((start + 0.3 - t).max(0.01)),
                        );
                    }
                }
            }
            let ctx = ui.ctx();
            let opacity =
                lyric_lines::ease(ctx, id.with(("opacity", i)), look.opacity, look.seconds);
            let blur =
                lyric_lines::ease(ctx, id.with(("blur", i)), look.blur, look.seconds.min(0.5));
            // The words' colour changes over the look's time
            // (`--blyrics-lyric-scroll-duration`).
            let lit = lyric_lines::ease(
                ctx,
                id.with(("lit", i)),
                f32::from(u8::from(look.lit)),
                style.lit_seconds,
            );
            if opacity > 0.004 && ui.is_rect_visible(rect) {
                // Drawn at 95% from the box's left middle.
                let text_top = rect.center().y - (rect.height() / 2.0 - pad_y) * scale;
                let at = pos2(rect.left() + pad_x * scale, text_top);
                let painter = ui.painter();
                let galley = if theme::better_ytm() && !plain && lit < 1. {
                    scale_line(&galley, 0.58 + 0.42 * lit)
                } else {
                    galley
                };
                let sung_now = current == Some(i) && blur < 0.05;
                match clock {
                    Some(position) if sung_now && !line.words.is_empty() => {
                        let (shaped, moving) = sung_line(
                            &galley,
                            &line.words,
                            Sung {
                                position,
                                lit,
                                opacity,
                                by_word: lyrics.timed_words,
                                rise: !theme::lucid() && (style.rise_always || lyrics.timed_words),
                                size,
                            },
                        );
                        rising |= moving;
                        if theme::catalog_player()
                            && line.words.iter().any(|w| {
                                w.end - w.start > 0.6 && (w.start..w.end).contains(&position)
                            })
                        {
                            for offset in
                                [vec2(1.5, 0.), vec2(-1.5, 0.), vec2(0., 1.5), vec2(0., -1.5)]
                            {
                                let mut glow = painter.clone();
                                glow.set_opacity(0.12);
                                glow.galley(at + offset, shaped.lit_only.clone(), Color32::WHITE);
                            }
                        }
                        bold(painter, at, &shaped.lit_only, None);
                        painter.galley(at, shaped.drawn, Color32::WHITE);
                    }
                    _ => {
                        let alpha = opacity * (line_brightness(lit));
                        // Words not sung sit 3 lower (as the look has it).
                        let drop = if !theme::lucid() && (style.rise_always || lyrics.timed_words) {
                            DROP * scale * (1.0 - lit)
                        } else {
                            0.0
                        };
                        let at = at + vec2(0.0, drop);
                        if blur < 0.05 && lit > 0.99 {
                            bold(painter, at, &galley, Some(alpha));
                        }
                        blurred(painter, at, &galley, alpha, blur * scale);
                    }
                }
                let mut y = at.y + galley.size().y;
                for (k, under) in under.iter().enumerate() {
                    y += 8.0 * scale;
                    blurred(
                        painter,
                        pos2(at.x, y),
                        under,
                        opacity * under_share(k, lit, style.under),
                        blur * scale,
                    );
                    y += under.size().y;
                }
            }
            if let Some(start) = line.start {
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() {
                    app.act(Action::Seek(app.lyrics_moment(start)));
                    ui.data_mut(|d| d.insert_temp(id.with("manual"), 0.0f64));
                }
            }
        }
        if rising && playing {
            theme::repaint_in(ui.ctx(), lyric_lines::lyric_frame());
        }
        ui.add_space(40.0);
        ui.horizontal(|ui| {
            ui.add_space(pad_x);
            theme::label(
                ui,
                &format!("Source: {}", lyrics.source),
                theme::regular(14.0),
                PALETTE.faint,
            );
        });
        ui.add_space(if lyrics.synced { viewport * 0.7 } else { 40.0 });
        ui.data_mut(|d| d.insert_temp(id, new_middles));
    });
    lyric_lines::drawn(ui, id.with("scroll"), drawn.state.offset.y);
}

/// How much of white a line under a lyric line shows (the first: in Latin
/// letters, or in English when that is all there is; the second: in
/// English), by how far its line has lit (0 to 1). Under a line not sung
/// it is the look's quiet share (white@0.20 times `under`, as the themes
/// have it for every line); under the line being sung it lights with it,
/// to 78% and 62%, so the line can be read along with. (The themes leave
/// it at the quiet share there too: 11% in Apple Music Refine, which
/// nobody could read beside a line 58 high.)
fn under_share(k: usize, lit: f32, under: f32) -> f32 {
    let quiet = crate::import_theme::inactive(INACTIVE) * under;
    let most = if k == 0 { 0.78 } else { 0.62 };
    quiet + (most - quiet) * lit.clamp(0.0, 1.0)
}

/// The line being sung, ready to draw: in its colours (`drawn`), and only
/// its lit part (`lit_only`, for the thicker strokes).
struct SungLine {
    drawn: Arc<Galley>,
    lit_only: Arc<Galley>,
}

/// How the line being sung is drawn this frame.
#[derive(Clone, Copy, Debug)]
struct Sung {
    /// Where the song is.
    position: f64,
    /// How far the whole line has lit (for lyrics timed by the line).
    lit: f32,
    /// The line's opacity.
    opacity: f32,
    /// Its words lit one by one (their times the source's own).
    by_word: bool,
    /// Its words rising into place as they are sung.
    rise: bool,
    /// The lyrics' size.
    size: f32,
}

/// The line being sung, as `sung` says: white where lit (word by word when
/// the times are the source's own, else the whole line, `lit` of the way
/// from 20%), each word rising 3 points into place as it is sung (when the
/// look has it). Also whether a word is still rising.
fn sung_line(galley: &Arc<Galley>, words: &[Word], sung: Sung) -> (SungLine, bool) {
    let Sung {
        position,
        lit,
        opacity,
        by_word,
        rise: rises,
        size,
    } = sung;
    let white = |share: f32| {
        crate::import_theme::lyric_color().gamma_multiply((share * opacity).clamp(0., 1.))
    };
    let feather = size * SCALE * 0.5;
    let (drawn, lit_only) = if by_word {
        (
            lyric_lines::sung(
                galley,
                words,
                position,
                white(1.0),
                white(crate::import_theme::inactive(INACTIVE)),
                feather,
            ),
            lyric_lines::sung(
                galley,
                words,
                position,
                white(1.0),
                Color32::TRANSPARENT,
                feather,
            ),
        )
    } else {
        let share = line_brightness(lit);
        (recolor(galley, white(share)), recolor(galley, white(lit)))
    };
    if !rises {
        return (SungLine { drawn, lit_only }, false);
    }
    let mut moving = false;
    let rise = |word: &Word, moving: &mut bool| -> f32 {
        let t =
            (position - (word.start - RISE_EARLY)) / (word.end - word.start + RISE_MORE).max(0.01);
        let t = t.clamp(0.0, 1.0) as f32;
        if t > 0.0 && t < 1.0 {
            *moving = true;
        }
        // CSS's `ease`.
        theme::bezier(0.25, 0.1, 0.25, 1.0, t)
    };
    let drops: Vec<f32> = words
        .iter()
        .map(|w| {
            if theme::better_ytm() || theme::spotifont() {
                let duration = if theme::better_ytm() { 1.75 } else { 2. };
                let t = ((position - w.start) / duration).clamp(0., 1.) as f32;
                moving |= t > 0. && t < 1.;
                -size * (0.085 * t + 0.055 * (t * std::f32::consts::PI).sin())
            } else {
                DROP * SCALE * (1. - rise(w, &mut moving))
            }
        })
        .collect();
    (
        SungLine {
            drawn: lowered(&drawn, words, &drops, position, size),
            lit_only: lowered(&lit_only, words, &drops, position, size),
        },
        moving,
    )
}

/// `galley` in one colour.
fn recolor(galley: &Arc<Galley>, color: Color32) -> Arc<Galley> {
    let mut each = (**galley).clone();
    for placed in &mut each.rows {
        let row = Arc::make_mut(&mut placed.row);
        let letters = row.visuals.glyph_vertex_range.clone();
        for vertex in row
            .visuals
            .mesh
            .vertices
            .get_mut(letters)
            .unwrap_or_default()
        {
            vertex.color = color;
        }
    }
    Arc::new(each)
}

/// `galley` with each word moved down by its `drops` (what lies between
/// words moves with the word before it).
fn lowered(
    galley: &Arc<Galley>,
    words: &[Word],
    drops: &[f32],
    position: f64,
    size: f32,
) -> Arc<Galley> {
    let mut moved = (**galley).clone();
    for placed in &mut moved.rows {
        let row = Arc::make_mut(&mut placed.row);
        let letters = row.visuals.glyph_vertex_range.clone();
        let mut before = drops.first().copied().unwrap_or(0.0);
        let count = row.glyphs.len();
        for k in 0..count {
            let glyph = &row.glyphs[k];
            let at = glyph.cluster as usize;
            let mut wave = 0.;
            let drop = match words.iter().position(|w| (w.from..w.to).contains(&at)) {
                Some(word) => {
                    if theme::better_ytm() {
                        let w = &words[word];
                        let phase = (at - w.from) as f64 / (w.to - w.from).max(1) as f64;
                        let t = ((position - w.start - phase * 0.25) / 1.5).clamp(0., 1.);
                        wave = (t * std::f64::consts::PI).sin() as f32;
                    }
                    before = drops[word];
                    before
                }
                None => before,
            };
            let from = (glyph.first_vertex as usize).max(letters.start);
            let to = row
                .glyphs
                .get(k + 1)
                .map_or(letters.end, |next| next.first_vertex as usize)
                .min(letters.end);
            let center = if wave > 0. {
                row.visuals
                    .mesh
                    .vertices
                    .get(from..to)
                    .and_then(|v| Some(v.first()?.pos.lerp(v.last()?.pos, 0.5)))
            } else {
                None
            };
            for vertex in row
                .visuals
                .mesh
                .vertices
                .get_mut(from..to)
                .unwrap_or_default()
            {
                if let Some(pivot) = center {
                    vertex.pos = pivot + (vertex.pos - pivot) * (1. + 0.05 * wave);
                }
                vertex.pos.y += drop - 0.045 * size * wave;
            }
        }
    }
    Arc::new(moved)
}

/// The thicker strokes Chrome gives the lyrics (`BOLDER`): `galley` again
/// a little to each side, in white at `alpha`, or in its own colours.
fn bold(painter: &Painter, at: Pos2, galley: &Arc<Galley>, alpha: Option<f32>) {
    for offset in [
        vec2(-BOLDER, 0.0),
        vec2(BOLDER, 0.0),
        vec2(0.0, -BOLDER),
        vec2(0.0, BOLDER),
    ] {
        match alpha {
            Some(alpha) => painter.galley_with_override_text_color(
                at + offset,
                galley.clone(),
                Color32::WHITE.gamma_multiply(alpha.clamp(0.0, 1.0)),
            ),
            None => painter.galley(at + offset, galley.clone(), Color32::WHITE),
        }
    }
}

/// `galley` in white at `alpha`, blurred `sigma` points as CSS's
/// `blur()`: the text itself and three rings of fainter copies round it
/// (at 0.7, 1.45 and 2.3 sigma), each ring's share of a Gaussian's.
fn blurred(painter: &Painter, at: Pos2, galley: &Arc<Galley>, alpha: f32, sigma: f32) {
    let white = |a: f32| crate::import_theme::lyric_color().gamma_multiply(a.clamp(0., 1.));
    if alpha <= 0.004 {
        return;
    }
    if sigma < 0.3 {
        painter.galley_with_override_text_color(at, galley.clone(), white(alpha));
        return;
    }
    // A Gaussian's weight within each band, spread over a ring's copies;
    // copies over each other add up less than light does, so a little more.
    const RINGS: [(f32, usize, f32); 3] = [(0.7, 6, 0.364), (1.45, 8, 0.396), (2.3, 10, 0.17)];
    const MIDDLE: f32 = 0.06;
    const GAIN: f32 = 1.25;
    // A soft line keeps more of itself.
    let sharp = (1.0 - sigma / 2.0).clamp(0.0, 1.0);
    let middle = MIDDLE + (1.0 - MIDDLE) * sharp;
    painter.galley_with_override_text_color(at, galley.clone(), white(alpha * middle));
    let spread = (1.0 - sharp) * GAIN;
    for (radius, copies, share) in RINGS {
        let each = alpha * share * spread / copies as f32;
        if each < 0.002 {
            continue;
        }
        for k in 0..copies {
            let angle = std::f32::consts::TAU * (k as f32 + radius) / copies as f32;
            let offset = vec2(angle.cos(), angle.sin()) * radius * sigma;
            painter.galley_with_override_text_color(at + offset, galley.clone(), white(each));
        }
    }
}

/// Full-screen player with the lyrics alongside the cover.
fn full_screen(
    app: &App,
    ui: &mut egui::Ui,
    entry: &Entry,
    area: Rect,
    window: Rect,
    style: &Style,
) {
    let video = video::shown(app);
    let places = full_screen_places(area, window, style.full_screen, video);
    video::switch(app, ui, places.switch);
    picture(app, ui, entry, places.cover, places.cover, style);
    if !video {
        song_under(ui, entry, places.cover);
    }
    let mut panel = ui.new_child(
        UiBuilder::new()
            .max_rect(places.panel)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    panel.spacing_mut().item_spacing.y = 0.0;
    lyrics(app, &mut panel, entry, true, style);
}

/// The song's name (25, white: the theme's `2.5rem`) and its artists (15
/// at 50%: Better Lyrics' `1.5rem`, the theme's colour), each centred under
/// the cover, 20 under it (`padding-top: 2rem`) and 2.5 apart, one line
/// each.
fn song_under(ui: &egui::Ui, entry: &Entry, cover: Rect) {
    let width = cover.width();
    let line = |text: &str, size: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_string(),
            fastframe_fonts::Weight::Bold.font_id(size),
            color,
        );
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let half = Color32::from_white_alpha(128);
    let title = line(&entry.track.title, 25.0, PALETTE.text);
    let artist = line(&entry.track.artists, 15.0, half);
    let title_top = cover.bottom() + 20.0;
    let artist_top = title_top + title.size().y + 2.5;
    let x = |galley: &Arc<Galley>| cover.center().x - galley.size().x / 2.0;
    ui.painter()
        .galley(pos2(x(&title), title_top), title, PALETTE.text);
    ui.painter()
        .galley(pos2(x(&artist), artist_top), artist, half);
}

/// Where things go in full screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FullScreen {
    /// The Song and Video switch, over the cover.
    pub switch: Rect,
    /// The cover (or the video, as wide).
    pub cover: Rect,
    /// The lyrics.
    pub panel: Rect,
}

/// Use the page's horizontal padding and the themes' fullscreen panel
/// percentages. Refine reserves a 400-point artwork column before shrinking
/// the panel. Glassy caps the art at 55vh and centres it in its column.
fn full_screen_places(
    area: Rect,
    window: Rect,
    layout: FullScreenLayout,
    video: bool,
) -> FullScreen {
    let pad = match window.width() as u32 {
        1800.. => 96.,
        1578.. => 64.,
        1150.. => 56.,
        _ => 48.,
    };
    let inner = area.shrink2(vec2(pad, 0.));
    let (share, gap, limit, center) = match (layout, video) {
        (FullScreenLayout::Refine, false) => (0.66, pad, 400., window.center().y),
        (FullScreenLayout::Glassy, false) => (
            0.55,
            0.,
            window.height() * COVER_SHARE,
            window.center().y - 32.,
        ),
        (FullScreenLayout::Glassy, true) => (0.36, 0., inner.width(), inner.center().y),
        (FullScreenLayout::Refine, true) => (0.25, pad, inner.width(), inner.center().y),
    };
    let mut column = inner.width() * (1. - share) - gap;
    if layout == FullScreenLayout::Refine && !video {
        column = column.max(400_f32.min(inner.width() * 0.5));
    }
    let panel = Rect::from_min_max(pos2(inner.left() + column + gap, inner.top()), inner.max);
    let below = if video { 0. } else { 90. };
    let height = (inner.height() - video::SWITCH_ROOM - below).max(0.);
    let width = column
        .min(limit)
        .min(if video { height * 16. / 9. } else { height });
    let h = if video { width * 9. / 16. } else { width };
    let y = (center - h / 2.)
        .min(inner.bottom() - below - h)
        .max(inner.top() + video::SWITCH_ROOM);
    let cover = Rect::from_min_size(
        pos2(inner.left() + (column - width) / 2., y),
        vec2(width, h),
    );
    FullScreen {
        switch: video::row_above(cover),
        cover,
        panel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lyrics_keep_each_themes_focus_and_clear_on_manual_scroll() {
        for (look, past, blur, next) in [
            (theme::Theme::BetterYtm, 1., 0., 0.),
            (theme::Theme::Lucid, 0., 5., 2.),
            (theme::Theme::Spotifont, 0.5, 5., 0.),
        ] {
            theme::set(look);
            let line = catalog_line(1, Some(2), true, false);
            assert_eq!((line.opacity, line.blur), (past, blur));
            assert_eq!(catalog_line(3, Some(2), true, false).blur, next);
            assert_eq!(catalog_line(1, Some(2), true, true).blur, 0.);
            assert!(catalog_line(2, Some(2), true, false).lit);
        }
        theme::set(theme::Theme::YouTubeMusic);
    }

    #[test]
    fn the_line_sung_is_sharp_and_the_next_ones_blur_more_and_more() {
        let look = |i| line_look(i, Some(3), true, false);
        assert_eq!(look(3).opacity, 1.0);
        assert_eq!(look(3).blur, 0.0);
        assert!(look(3).lit);
        let blurs: Vec<f32> = (4..12).map(|i| look(i).blur).collect();
        assert_eq!(blurs, [2.0, 3.5, 5.0, 6.5, 8.0, 9.5, 9.5, 9.5]);
        assert!((4..12).all(|i| look(i).opacity == 1.0 && !look(i).lit));
        // Those already sung go.
        assert!((0..3).all(|i| look(i).opacity == 0.0));
    }

    /// Before the first line is sung, the first line can be read: it is
    /// the next one, and the lines after it blur more and more, as after a
    /// line sung. Every line blurred 9.5 left a block of blurred shapes
    /// until the singing began, which looked broken.
    #[test]
    fn before_any_line_the_first_line_can_be_read() {
        let look = |i| line_look(i, None, true, false);
        assert_eq!(
            (look(0).opacity, look(0).blur, look(0).lit),
            (1.0, 0.0, false)
        );
        let blurs: Vec<f32> = (1..9).map(|i| look(i).blur).collect();
        assert_eq!(blurs, [2.0, 3.5, 5.0, 6.5, 8.0, 9.5, 9.5, 9.5]);
        assert!((1..9).all(|i| look(i).opacity == 1.0 && !look(i).lit));
    }

    #[test]
    fn scrolled_by_hand_or_without_times_every_line_shows_sharp() {
        for i in 0..6 {
            let scrolled = line_look(i, Some(3), true, true);
            assert_eq!((scrolled.opacity, scrolled.blur), (1.0, 0.0));
            assert_eq!(scrolled.lit, i == 3);
            let untimed = line_look(i, None, false, false);
            assert_eq!(
                (untimed.opacity, untimed.blur, untimed.lit),
                (1.0, 0.0, true)
            );
        }
    }

    #[test]
    fn the_cover_sits_at_the_top_of_its_room_at_most_55_percent_of_the_window() {
        let room = Rect::from_min_size(pos2(56.0, 148.0), vec2(528.0, 568.0));
        let cover = top_square_in(room, 820.0 * COVER_SHARE);
        assert!((cover.width() - 451.0).abs() < 0.01);
        assert_eq!(cover.width(), cover.height());
        assert_eq!(cover.top(), room.top());
        assert_eq!(cover.center().x, room.center().x);
        // A narrow room limits it more.
        let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 800.0));
        assert_eq!(top_square_in(narrow, 1000.0).width(), 300.0);
    }

    /// The player page's places at 1920 by 1080 with the menu open: the
    /// page under the top bar (64) and over the player bar (72), right of
    /// the menu (240).
    fn places_at_1920() -> (now_playing::Places, Rect, Rect) {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
        let area = Rect::from_min_max(pos2(240.0, 64.0), pos2(1920.0, 1008.0));
        let places =
            now_playing::places_sharing(window.width(), area, now_playing::StorePanel::Half);
        (places, area, window)
    }

    #[test]
    fn apple_music_refines_cover_is_centred_under_the_switch() {
        // Measured on music.youtube.com wearing the theme, 1920 by 1080:
        // the column 648 wide from (336, 128), the cover 648 at (336, 260),
        // corners 20.
        let (places, area, window) = places_at_1920();
        assert_eq!(places.switch.min, pos2(336.0, 128.0));
        assert!((places.switch.width() - 648.0).abs() < 0.01);
        let (art, _) = cover_places(&places, area, window, &APPLE_REFINE);
        assert!((art.width() - 648.0).abs() < 0.01, "{art:?}");
        assert!((art.left() - 336.0).abs() < 0.01, "{art:?}");
        assert!((art.top() - 260.0).abs() < 0.01, "{art:?}");
        assert_eq!(APPLE_REFINE.cover_radius, 20);
        assert!(APPLE_REFINE.cover_shadow.is_none());
        // On a laptop's window it is as large as fits under the switch.
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 820.0));
        let area = Rect::from_min_max(pos2(240.0, 64.0), pos2(1280.0, 748.0));
        let places =
            now_playing::places_sharing(window.width(), area, now_playing::StorePanel::Half);
        let (art, room) = cover_places(&places, area, window, &APPLE_REFINE);
        assert_eq!(art.width(), room.width().min(room.height()));
        assert_eq!(art.center(), room.center());
    }

    #[test]
    fn glassy_blurs_cover_sits_at_the_top_under_the_switch() {
        // At 1280 by 820: 64 under the column's top (the switch, and 32).
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 820.0));
        let area = Rect::from_min_max(pos2(240.0, 64.0), pos2(1280.0, 748.0));
        let places =
            now_playing::places_sharing(window.width(), area, now_playing::StorePanel::Half);
        let (art, room) = cover_places(&places, area, window, &GLASSY);
        assert_eq!(art.top(), places.switch.top() + 64.0);
        assert_eq!(art.top(), room.top());
        assert!(art.width() <= 820.0 * COVER_SHARE + 0.01);
        // At 1920, the page's space above is 64: the cover 96 under the
        // column's top (that space again, and 32).
        let (places, area, window) = places_at_1920();
        let (art, _) = cover_places(&places, area, window, &GLASSY);
        assert_eq!(art.top(), places.switch.top() + 96.0);
    }

    #[test]
    fn each_look_has_its_own_lyrics() {
        // Glassy Blur 50, Apple Music Refine 58 (`5.8rem`), a quarter of
        // the size at the sides; only Glassy Blur's words rise as sung in
        // lyrics timed by the line.
        assert_eq!(GLASSY.size, 50.0);
        assert_eq!(APPLE_REFINE.size, 58.0);
        assert_eq!(APPLE_REFINE.size * PAD_EM, 14.5);
        assert_eq!(
            (GLASSY.rise_always, APPLE_REFINE.rise_always),
            (true, false)
        );
        assert_eq!(APPLE_REFINE.lit_seconds, 0.4);
        assert!((INACTIVE * APPLE_REFINE.under - 0.11).abs() < 1e-6);
        assert_eq!((GLASSY.tab_line, APPLE_REFINE.tab_line), (false, true));
    }

    /// The demo's lyrics break where Chrome breaks them wearing Apple Music
    /// Refine at 1280 by 820 on the owner's screen (150%): SF Pro Display
    /// Bold 58 at 95% on lines 449 wide (the panel's 464 less Chrome's
    /// scroll bar on Windows), less 14.5 at each side.
    #[test]
    fn apple_music_refines_lines_break_where_chromes_do() {
        const MEASURED: [&str; 12] = [
            "Streetlights / hum a song we / used to know",
            "Every window / glowing soft / and slow",
            "We ran the / harbour roads / till morning / came",
            "And every echo / seemed to call / your name",
            "Hold on, hold / on, the night is / young",
            "A thousand / lights and only / one",
            "We keep the / radio low, we / keep it near",
            "The city sings / the things we / never hear",
            "Paper planes / above the / sleeping town",
            "We never / learned the way / to settle down",
            "So turn it up, / the chorus / coming through",
            "Every road I / take comes / back to you",
        ];
        if cfg!(windows) {
            assert_eq!(464.0 + APPLE_REFINE.wider, 449.0);
        }
        let ctx = egui::Context::default();
        let mut fonts = theme::install(&ctx);
        fonts.set_face(theme::Face::SfPro);
        ctx.set_pixels_per_point(1.5);
        let size = APPLE_REFINE.size;
        let font = fastframe_fonts::Weight::Bold.font_id(size * SCALE);
        let inner = (449.0 - 2.0 * size * PAD_EM) * SCALE;
        let mut broken = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for measured in MEASURED {
                let text = measured.replace(" / ", " ");
                let galley = lyric_lines::layout_as_browser(
                    ui,
                    &text,
                    &font,
                    inner,
                    Some(size * LINE_SPACING * SCALE),
                );
                let rows: Vec<String> = galley
                    .rows
                    .iter()
                    .map(|placed| {
                        let row: String = placed.row.glyphs.iter().map(|g| g.chr).collect();
                        row.trim().to_string()
                    })
                    .collect();
                broken.push(rows.join(" / "));
            }
        });
        output.textures_delta.clear();
        assert_eq!(broken, MEASURED);
    }

    #[test]
    fn full_screen_columns_follow_the_browser_and_keep_the_song_visible() {
        for (layout, left, top, width, panel) in [
            (FullScreenLayout::Refine, 56., 210., 400., 512.),
            (FullScreenLayout::Glassy, 93.3, 152.5, 451., 581.6),
        ] {
            for size in [vec2(1280., 820.), vec2(960., 600.), vec2(1920., 1080.)] {
                let window = Rect::from_min_size(Pos2::ZERO, size);
                let area = Rect::from_min_size(Pos2::ZERO, size - vec2(0., 80.));
                for video in [false, true] {
                    let p = full_screen_places(area, window, layout, video);
                    assert!(area.expand(0.01).contains_rect(p.switch));
                    assert!(p.switch.bottom() <= p.cover.top() + 0.01);
                    assert!(p.cover.right() <= p.panel.left() + 0.01);
                    assert!(
                        p.cover.bottom() + if video { 0. } else { 90. } <= area.bottom() + 0.01
                    );
                    if size.x == 1280. && !video {
                        assert!((p.cover.width() - width).abs() < 0.01);
                        assert!((p.cover.left() - left).abs() < 0.01);
                        assert!((p.cover.top() - top).abs() < 0.01);
                        assert!((p.panel.left() - panel).abs() < 0.01);
                    }
                }
            }
        }
    }

    /// Related in the store looks' panel keeps a song's name readable: its
    /// columns are at least 280 wide, as many as the panel holds (one, two
    /// or three), 16 apart and together as wide as the panel; never
    /// narrower than YouTube Music's own 216.
    #[test]
    fn related_keeps_the_songs_names_readable() {
        let gap = page::Look::PANEL.column_gap;
        // The panel at 1280 wide, on the owner's window, and a wide one.
        for (panel, across) in [
            (464.0, 1.0),
            (650.0, 2.0),
            (700.0, 2.0),
            (960.0, 3.0),
            (1400.0, 3.0),
        ] {
            let look = related_look(panel);
            assert!(look.column >= RELATED_COLUMN, "{panel}: {}", look.column);
            let all = look.column * across + gap * (across - 1.0);
            assert!(
                (all - panel).abs() < 0.01,
                "{panel}: {across} of {}",
                look.column
            );
            // Everything else is the panel's own.
            assert_eq!(look.card, page::Look::PANEL.card);
            assert_eq!(look.column_gap, gap);
        }
        // A panel narrower than a readable column still shows one, no
        // narrower than YouTube Music's.
        assert_eq!(related_look(200.0).column, page::Look::PANEL.column);
    }

    /// The words under a lyric line (in Latin letters, in English) are
    /// quiet under a line not sung, as the themes have them, and light with
    /// the line being sung, the first more than the second, so they can be
    /// read along with.
    #[test]
    fn a_translation_lights_with_its_line() {
        for style in [&GLASSY, &APPLE_REFINE] {
            let quiet = INACTIVE * style.under;
            assert!((under_share(0, 0.0, style.under) - quiet).abs() < 1e-6);
            assert!((under_share(1, 0.0, style.under) - quiet).abs() < 1e-6);
            assert!((under_share(0, 1.0, style.under) - 0.78).abs() < 1e-6);
            assert!((under_share(1, 1.0, style.under) - 0.62).abs() < 1e-6);
            // Part way, between the two; never past them.
            let half = under_share(0, 0.5, style.under);
            assert!(half > quiet && half < 0.78, "{half}");
            assert_eq!(
                under_share(0, 2.0, style.under),
                under_share(0, 1.0, style.under)
            );
        }
    }
}
