//! Better Lyrics' Glassy Blur (ankit008-mishra) on the player page. The
//! theme's CSS carries chengggit's Dynamic Background theme, so every other
//! screen, and the background here, is Dynamic Background's
//! (`views::dynamic`, drawn while `theme::dynamic()`). Here its own: the
//! cover (at most 55% of the window's height, corners 16, a deep shadow),
//! Apple Music's icon tabs, and the lyrics as Apple Music shows them, in SF
//! Pro Display Bold. In full screen, the theme's picture in the store: the
//! cover in the lower left corner with the song beside its foot, the lyrics
//! on the right. Measured on music.youtube.com wearing the theme as Better
//! Lyrics compiles it (`docs/look/better-lyrics-themes.md`).

use std::sync::Arc;

use egui::epaint::Shadow;
use egui::{
    Color32, CornerRadius, Galley, Layout, Painter, Pos2, Rect, Sense, UiBuilder, pos2, vec2,
};

use crate::app::{Action, App, NpTab};
use crate::lyrics::{Lyrics, State, Word};
use crate::queue::Entry;
use crate::theme::{self, Icon, PALETTE};
use crate::views::{lyric_lines, now_playing, queue_panel, video, widgets};

/// The cover's corners (`border-radius: 16px`).
const COVER_RADIUS: u8 = 16;
/// Its shadow: `0 20px 50px rgba(0, 0, 0, 0.4)`.
const COVER_SHADOW: Shadow = Shadow {
    offset: [0, 20],
    blur: 50,
    spread: 0,
    color: Color32::from_rgba_premultiplied(0, 0, 0, 102),
};
/// The cover's largest side, as a share of the window's height
/// (`max-width: 55vh`).
pub(super) const COVER_SHARE: f32 = 0.55;
/// Better Lyrics' side panel: half of what is inside the page's margins
/// (`--blyrics-panel-size: 50%`).
pub(super) const PANEL_SHARE: f32 = 0.5;
/// Where the cover starts under the top of the room left of the panel.
const COVER_TOP: f32 = 64.0;
/// The lyrics' scroll area is 10 wider than the panel (`#tab-renderer`,
/// measured: 474 beside a panel 464 wide).
const WIDER: f32 = 10.0;
/// In full screen, the lyrics take the right 40% of what is inside the
/// margins (the store picture's "corner" layout).
const FULL_SCREEN_PANEL: f32 = 0.4;

/// The lyrics' size (`--blyrics-font-size: 50px`, at every width: the
/// Dynamic Background part's `:root` comes after the Apple part's 3rem and
/// 5rem), their lines' height (`1.333`), and the space above and below
/// each line (`2rem`) and at its sides (`0.25em`).
const SIZE: f32 = 50.0;
const LINE_HEIGHT: f32 = SIZE * 1.333;
const PAD_Y: f32 = 20.0;
const PAD_X: f32 = SIZE * 0.25;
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
/// How far a word sits below its place until it is sung
/// (`translateY(3px)`), and how long after its own length it takes to rise
/// (`calc(var(--blyrics-duration) + 200ms)`, from 0.05 s before it starts).
const DROP: f32 = 3.0;
const RISE_MORE: f64 = 0.2;
const RISE_EARLY: f64 = 0.05;
/// The blur of the lines after the one being sung, in points: 2, 3.5, 5,
/// 6.5, 8, then 9.5 (the theme's "progressive blur").
const AHEAD_BLUR: [f32; 6] = [2.0, 3.5, 5.0, 6.5, 8.0, 9.5];
/// Before any line is sung, every line at 40% (Dynamic Background's
/// `opacity: 0.4`), blurred 9.5; a line already sung goes (`opacity: 0`,
/// `blur(5px)`).
const WAITING: f32 = 0.4;
const WAITING_BLUR: f32 = 9.5;
const SUNG_BLUR: f32 = 5.0;
/// Chrome thickens SF Pro Display Bold once more for the theme's
/// `font-weight: 600` (the font is declared as one plain face): about 0.75
/// points at the lyrics' size.
const BOLDER: f32 = 0.7;

/// The player page in Glassy Blur, over Dynamic Background's background
/// (painted by `views::dynamic::player_page`).
pub(super) fn page(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    let area = ui.max_rect();
    let window = ui.ctx().content_rect();
    if app.fullscreen {
        return full_screen(app, ui, entry, area, window);
    }
    // YouTube Music's places with Better Lyrics' half-wide panel; the cover
    // at the top of its room, at most 55% of the window's height.
    let places = now_playing::places_sharing(window.width(), area, PANEL_SHARE);
    video::switch(app, ui, places.switch);
    // The theme's Song and Video switch is 32 high with 32 under it: the
    // cover starts 64 under the room's top (measured at 1280 by 820).
    let room = Rect::from_min_max(
        pos2(
            places.room.left(),
            (places.switch.top() + COVER_TOP).min(places.room.bottom()),
        ),
        places.room.max,
    );
    let art = top_square_in(room, window.height() * COVER_SHARE);
    picture(app, ui, entry, art, room);
    let mut panel = ui.new_child(
        UiBuilder::new()
            .max_rect(places.panel)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    panel.spacing_mut().item_spacing.y = 0.0;
    tabs(app, &mut panel, entry);
    match app.np_tab {
        NpTab::UpNext => queue_panel::list(app, &mut panel),
        NpTab::Lyrics => lyrics(app, &mut panel, entry, false),
        NpTab::Related => super::dynamic::related(app, &mut panel, entry),
    }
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
/// theme's corners and shadow.
fn picture(app: &App, ui: &egui::Ui, entry: &Entry, art: Rect, room: Rect) {
    let corners = CornerRadius::same(COVER_RADIUS);
    if video::shown(app) {
        let place = now_playing::video_in(room);
        ui.painter().add(COVER_SHADOW.as_shape(place, corners));
        video::paint(app, ui, place, corners);
        super::dynamic::cover_click(app, ui, place);
        return;
    }
    let thumb = entry.track.thumbnail.as_ref();
    let place = widgets::shape_in(art, thumb);
    ui.painter().add(COVER_SHADOW.as_shape(place, corners));
    if !widgets::big_picture(app, ui, art, thumb, corners) {
        ui.painter().rect_filled(place, corners, PALETTE.thumb);
    }
    super::dynamic::cover_click(app, ui, art);
    video::note(app, ui, art);
}

/// Apple Music's icon tabs (`tp-yt-paper-tab`): Up next's three lines,
/// Lyrics' quotes and Related's infinity, the panel's width shared between
/// them, each 50 high with 8 at either side, corners 8. The one chosen at
/// full strength on white@0.15, the others at 5% (80% on white@0.08 under
/// the pointer), changing over 0.2 s; no line under them. Lyrics stays at
/// 5% when the song has none.
fn tabs(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
    let no_lyrics = matches!(app.lyrics.get(&entry.track.video_id), Some(State::Missing));
    let tabs = [
        (NpTab::UpNext, Icon::GlassyQueue, 35.0, "Up next"),
        (NpTab::Lyrics, Icon::GlassyLyrics, 42.0, "Lyrics"),
        (NpTab::Related, Icon::GlassyRelated, 35.0, "Related"),
    ];
    let slot = bar.width() / tabs.len() as f32;
    for (index, (tab, icon, size, name)) in tabs.into_iter().enumerate() {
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
        } else {
            (0.0, 0.05)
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
            rect,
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
fn lyrics(app: &App, ui: &mut egui::Ui, entry: &Entry, full_screen: bool) {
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
        Some(State::Ready(lyrics)) => lines(app, ui, lyrics, &entry.track.video_id),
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
/// is sung, every line at 40%, blurred 9.5. Lyrics without times, a line
/// under the pointer, and every line while scrolled by hand show sharp.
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
            opacity: WAITING,
            blur: WAITING_BLUR,
            lit: false,
            seconds: 0.5,
        },
    }
}

/// Better Lyrics' lines as Glassy Blur sets them: SF Pro Display Bold 50
/// on lines 1.333 times as tall, each with 20 above and below and 12.5 at
/// the sides, all drawn at 95%; the line being sung white (its words lit
/// one by one as they are sung when their times are the source's own),
/// each word rising 3 points into place as it is sung; the lines after it
/// at 20% and blurred more the further they are; those sung fading away.
/// The line sung sits 37% of the way down, gliding there
/// (`lyric_lines::Follower`). A click on a line jumps there; the pointer on
/// a line shows it sharp. Under each line, with Translate on, it in Latin
/// letters (20) and in English (20, 16 under Latin letters), at 20%.
fn lines(app: &App, ui: &mut egui::Ui, lyrics: &Lyrics, video_id: &str) {
    let id = ui.id().with(("glassy-lyrics", video_id));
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
        let inner = (width + WIDER - 2.0 * PAD_X).max(0.0) * SCALE;
        let font = fastframe_fonts::Weight::Bold.font_id(SIZE * SCALE);
        let latin_font = fastframe_fonts::Weight::Bold.font_id(20.0 * SCALE);
        let english_font = fastframe_fonts::Weight::Bold.font_id(16.0 * SCALE);
        let mut new_middles = Vec::with_capacity(lyrics.lines.len());
        let mut rising = false;
        for (i, line) in lyrics.lines.iter().enumerate() {
            let text = if line.text.trim().is_empty() {
                if lyrics.synced { "♪" } else { " " }
            } else {
                line.text.as_str()
            };
            let galley = lyric_lines::layout(ui, text, &font, inner, Some(LINE_HEIGHT * SCALE));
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
                    lyric_lines::layout(ui, words, font, inner, None)
                })
                .collect();
            let under_height: f32 = under.iter().map(|g| 8.0 * SCALE + g.size().y).sum();
            // The line's own box, at full size: its text, what is under it,
            // and 20 above and below.
            let height = (galley.size().y + under_height) / SCALE + 2.0 * PAD_Y;
            let sense = if line.start.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
            lyric_lines::name(&response, text, line.start.is_some());
            new_middles.push(rect.center().y - origin);
            let plain = manual || response.hovered();
            let look = line_look(i, current, lyrics.synced, plain);
            let ctx = ui.ctx();
            let opacity =
                lyric_lines::ease(ctx, id.with(("opacity", i)), look.opacity, look.seconds);
            let blur =
                lyric_lines::ease(ctx, id.with(("blur", i)), look.blur, look.seconds.min(0.5));
            // The words' colour changes over 0.5 s (`--blyrics-lyric-scroll-duration`).
            let lit =
                lyric_lines::ease(ctx, id.with(("lit", i)), f32::from(u8::from(look.lit)), 0.5);
            if opacity > 0.004 && ui.is_rect_visible(rect) {
                // Drawn at 95% from the box's left middle.
                let text_top = rect.center().y - (rect.height() / 2.0 - PAD_Y) * SCALE;
                let at = pos2(rect.left() + PAD_X * SCALE, text_top);
                let painter = ui.painter();
                let sung_now = current == Some(i) && blur < 0.05;
                match clock {
                    Some(position) if sung_now && !line.words.is_empty() => {
                        let (shaped, moving) = sung_line(
                            &galley,
                            &line.words,
                            position,
                            lit,
                            opacity,
                            lyrics.timed_words,
                        );
                        rising |= moving;
                        bold(painter, at, &shaped.lit_only, None);
                        painter.galley(at, shaped.drawn, Color32::WHITE);
                    }
                    _ => {
                        let alpha = opacity * (INACTIVE + (1.0 - INACTIVE) * lit);
                        // Words not sung sit 3 lower.
                        let at = at + vec2(0.0, DROP * SCALE * (1.0 - lit));
                        if blur < 0.05 && lit > 0.99 {
                            bold(painter, at, &galley, Some(alpha));
                        }
                        blurred(painter, at, &galley, alpha, blur * SCALE);
                    }
                }
                let mut y = at.y + galley.size().y;
                for under in &under {
                    y += 8.0 * SCALE;
                    blurred(
                        painter,
                        pos2(at.x, y),
                        under,
                        opacity * INACTIVE,
                        blur * SCALE,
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
            ui.add_space(PAD_X);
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

/// The line being sung, ready to draw: in its colours (`drawn`), and only
/// its lit part (`lit_only`, for the thicker strokes).
struct SungLine {
    drawn: Arc<Galley>,
    lit_only: Arc<Galley>,
}

/// The line being sung at `position`, at `opacity`: white where lit (word
/// by word when the times are the source's own, else the whole line, `lit`
/// of the way from 20%), each word rising 3 points into place as it is
/// sung. Also whether a word is still rising.
fn sung_line(
    galley: &Arc<Galley>,
    words: &[Word],
    position: f64,
    lit: f32,
    opacity: f32,
    by_word: bool,
) -> (SungLine, bool) {
    let white = |share: f32| {
        Color32::from_white_alpha(((share * opacity).clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    let feather = SIZE * SCALE * 0.5;
    let (drawn, lit_only) = if by_word {
        (
            lyric_lines::sung(
                galley,
                words,
                position,
                white(1.0),
                white(INACTIVE),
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
        let share = INACTIVE + (1.0 - INACTIVE) * lit;
        (recolor(galley, white(share)), recolor(galley, white(lit)))
    };
    let mut moving = false;
    let mut rise = |word: &Word| -> f32 {
        let t =
            (position - (word.start - RISE_EARLY)) / (word.end - word.start + RISE_MORE).max(0.01);
        let t = t.clamp(0.0, 1.0) as f32;
        if t > 0.0 && t < 1.0 {
            moving = true;
        }
        // CSS's `ease`.
        theme::bezier(0.25, 0.1, 0.25, 1.0, t)
    };
    let drops: Vec<f32> = words
        .iter()
        .map(|w| DROP * SCALE * (1.0 - rise(w)))
        .collect();
    (
        SungLine {
            drawn: lowered(&drawn, words, &drops),
            lit_only: lowered(&lit_only, words, &drops),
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
fn lowered(galley: &Arc<Galley>, words: &[Word], drops: &[f32]) -> Arc<Galley> {
    let mut moved = (**galley).clone();
    for placed in &mut moved.rows {
        let row = Arc::make_mut(&mut placed.row);
        let letters = row.visuals.glyph_vertex_range.clone();
        let mut before = drops.first().copied().unwrap_or(0.0);
        let count = row.glyphs.len();
        for k in 0..count {
            let glyph = &row.glyphs[k];
            let at = glyph.cluster as usize;
            let drop = match words.iter().position(|w| (w.from..w.to).contains(&at)) {
                Some(word) => {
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
            for vertex in row
                .visuals
                .mesh
                .vertices
                .get_mut(from..to)
                .unwrap_or_default()
            {
                vertex.pos.y += drop;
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
    let white = |a: f32| Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8);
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

/// The player page in full screen, as the theme's picture in the store
/// shows it (Better Lyrics' "corner" layout): margins of 64 (48 in a window
/// under 1280), the cover 55% of the screen's height in the lower left
/// corner, the song's name (25) and artist (20, at 70%) beside its foot,
/// the lyrics in the right 40% with no tabs.
fn full_screen(app: &App, ui: &mut egui::Ui, entry: &Entry, area: Rect, window: Rect) {
    let places = full_screen_places(area, window);
    video::switch(app, ui, places.switch);
    picture(app, ui, entry, places.cover, places.cover);
    if !video::shown(app) {
        song_beside(ui, entry, places.cover, places.panel.left() - 40.0);
    }
    let mut panel = ui.new_child(
        UiBuilder::new()
            .max_rect(places.panel)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    panel.spacing_mut().item_spacing.y = 0.0;
    lyrics(app, &mut panel, entry, true);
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

/// The places in full screen for the player page's `area` in `window`.
pub(super) fn full_screen_places(area: Rect, window: Rect) -> FullScreen {
    let side = if window.width() >= 1280.0 { 64.0 } else { 48.0 };
    let inner = area.shrink(side);
    let panel = Rect::from_min_max(
        pos2(
            inner.right() - inner.width() * FULL_SCREEN_PANEL,
            inner.top(),
        ),
        pos2(inner.right(), area.bottom()),
    );
    // The cover's foot sits a little above the margin (the store picture:
    // 150 above the screen's foot at 1080, the player bar's 72 included).
    let bottom = inner.bottom() - 16.0;
    let room = (panel.left() - inner.left() - 200.0).max(0.0);
    let side_length = (window.height() * COVER_SHARE)
        .min(room)
        .min(bottom - inner.top() - video::SWITCH_ROOM)
        .max(0.0);
    let cover = Rect::from_min_max(
        pos2(inner.left(), bottom - side_length),
        pos2(inner.left() + side_length, bottom),
    );
    let switch = Rect::from_min_size(
        pos2(cover.left(), cover.top() - video::SWITCH_ROOM),
        vec2(cover.width(), video::SWITCH_HEIGHT),
    );
    FullScreen {
        switch,
        cover,
        panel,
    }
}

/// The song's name (25, white) and its artists (20, at 70%) beside the
/// cover's foot, 25 to its right (`#blyrics-song-info`), one line each, cut
/// at `right`.
fn song_beside(ui: &egui::Ui, entry: &Entry, cover: Rect, right: f32) {
    let left = cover.right() + 25.0;
    let width = (right - left).max(0.0);
    if width < 40.0 {
        return;
    }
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
    let artist = line(&entry.track.artists, 20.0, PALETTE.secondary);
    let title = line(&entry.track.title, 25.0, PALETTE.text);
    let artist_top = cover.bottom() - artist.size().y - 2.0;
    let title_top = artist_top - title.size().y - 2.0;
    ui.painter()
        .galley(pos2(left, title_top), title, PALETTE.text);
    ui.painter()
        .galley(pos2(left, artist_top), artist, PALETTE.secondary);
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn before_any_line_every_line_waits_dim_and_blurred() {
        for i in 0..5 {
            let look = line_look(i, None, true, false);
            assert_eq!(
                (look.opacity, look.blur, look.lit),
                (WAITING, WAITING_BLUR, false)
            );
        }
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

    #[test]
    fn full_screen_puts_the_cover_low_left_and_the_lyrics_right() {
        // A 1920 by 1080 screen, the player bar's 72 under the page.
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1008.0));
        let places = full_screen_places(area, window);
        // The store picture: the cover 594 at 64 from the left, its foot
        // about 150 above the screen's.
        assert!((places.cover.width() - 594.0).abs() < 0.01);
        assert_eq!(places.cover.left(), 64.0);
        assert!((places.cover.bottom() - (1080.0 - 150.0)).abs() <= 4.0);
        // The lyrics in the right 40% of what is inside the margins.
        assert!((places.panel.left() - (1920.0 - 64.0 - 0.4 * 1792.0)).abs() < 0.01);
        assert_eq!(places.panel.right(), 1920.0 - 64.0);
        assert!(places.cover.right() + 200.0 <= places.panel.left());
        // The switch over the cover.
        assert!(places.switch.bottom() <= places.cover.top());
    }
}
