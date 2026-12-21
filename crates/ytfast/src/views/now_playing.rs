//! The player page, laid out as YouTube Music's in every look: the Song
//! and Video switch at the top of the room left of the panel, always at
//! the same height; under it the playing song's cover, large; and on the
//! right a panel with the tabs Up next, Lyrics and Related ([`places`]).
//!
//! A look changes what these are made of: the cover's corners, shadow and
//! outline ([`CoverLook`]), the tabs' colours, what lies behind the page,
//! and the lyrics' own type, the one thing here that is each look's
//! ([`lyrics`]): YouTube Music's look and Premium light the line being
//! sung word by word in the Even Better Lyrics Plus way; Dynamic
//! Background sets Better Lyrics' lines larger and blurs the others
//! (`views::dynamic`); Glassy Blur and Apple Music Refine set Apple
//! Music's (`views::glassy`). A click on a line jumps there; Translate
//! shows each line in Latin letters and in English under it.

use egui::epaint::Shadow;
use egui::{
    Align, Align2, Color32, CornerRadius, Layout, Rect, Sense, UiBuilder, Vec2, pos2, vec2,
};

use crate::app::{Action, App, NpTab, PlayState};
use crate::lyrics::{Lyrics, State};
use crate::queue::Entry;
use crate::theme::{self, Icon, PALETTE};
use crate::views::{lyric_lines, page, queue_panel, video, widgets};

pub fn show(app: &App, ui: &mut egui::Ui) {
    let area = ui.max_rect();
    // Dynamic Background (and Glassy Blur, drawn on it): the background
    // again, so the page rises over the page before it without a seam.
    let dynamic = theme::dynamic();
    if dynamic {
        crate::dynamic::paint_again(ui.painter(), area);
    }
    let Some(entry) = &app.playback.entry else {
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            "Play something to see it here.",
            theme::regular(16.0),
            PALETTE.secondary,
        );
        return;
    };
    if dynamic || crate::motion::on() {
        // The page fades in as it rises (Dynamic Background's
        // `open-playerpage`; so in every look that moves).
        let open = ui.ctx().animate_bool_with_time(
            egui::Id::new("player-page-open"),
            app.now_playing,
            0.3,
        );
        ui.set_opacity(open.max(0.0));
    }

    let places = places(ui.ctx().content_rect().width(), area, app.fullscreen);
    picture(app, ui, &places, entry);

    let mut ui = ui.new_child(
        UiBuilder::new()
            .max_rect(places.panel)
            .layout(Layout::top_down(Align::Min)),
    );
    ui.spacing_mut().item_spacing.y = 0.0;
    tabs(app, &mut ui, entry);
    // Where the look moves, what a tab shows comes in over a moment when
    // another tab is chosen (its words and pictures; nothing moves).
    if crate::motion::on() {
        let id = egui::Id::new("player-tab-coming-in");
        let last: Option<NpTab> = ui.data(|data| data.get_temp(id));
        if last != Some(app.np_tab) {
            ui.data_mut(|data| data.insert_temp(id, app.np_tab));
            if last.is_some() {
                crate::motion::put(ui.ctx(), id.with("shown"), 0.0);
            }
        }
        let shown = crate::motion::spring(
            ui.ctx(),
            id.with("shown"),
            1.0,
            crate::motion::Spring::SNAPPY,
        );
        if shown < 1.0 {
            ui.multiply_opacity(shown.clamp(0.0, 1.0));
        }
    }
    match app.np_tab {
        NpTab::UpNext => queue_panel::list(app, &mut ui),
        NpTab::Lyrics => lyrics(app, &mut ui, entry),
        NpTab::Related => related(app, &mut ui, entry),
    }
}

/// The player page's places, the same in every look.
pub(super) struct Places {
    /// The Song and Video switch's row: at the top of the room left of
    /// the panel, always at the same height, as YouTube Music's.
    pub switch: Rect,
    /// Under it, the room the cover or the video is centred in.
    pub room: Rect,
    /// Up next, Lyrics and Related.
    pub panel: Rect,
}

/// The player page's places in `area` (the window `window` wide): YouTube
/// Music's, or in full screen [`fullscreen_places`].
pub(super) fn places(window: f32, area: Rect, fullscreen: bool) -> Places {
    let (main, panel) = if fullscreen {
        fullscreen_places(area)
    } else {
        page_places(window, area)
    };
    let switch = Rect::from_min_size(main.min, vec2(main.width(), video::SWITCH_HEIGHT));
    let room = Rect::from_min_max(
        pos2(
            main.left(),
            (main.top() + video::SWITCH_ROOM).min(main.bottom()),
        ),
        main.max,
    );
    Places {
        switch,
        room,
        panel,
    }
}

/// YouTube Music's places on the player page, by the window's width: the
/// space above, at the sides, between the cover and the panel, and the
/// panel's share of the rest (at most 800). Returns the room left of the
/// panel (as tall as the space above leaves) and the panel.
fn page_places(window: f32, area: Rect) -> (Rect, Rect) {
    let (top, side, gap, share) = if window >= 1800.0 {
        (64.0, 96.0, 96.0, 0.36)
    } else if window >= 1578.0 {
        (48.0, 64.0, 64.0, 0.36)
    } else if window >= 1364.0 {
        (40.0, 56.0, 56.0, 0.36)
    } else if window >= 1150.0 {
        (32.0, 56.0, 56.0, 0.36)
    } else {
        (24.0, 48.0, 48.0, 0.40)
    };
    let inner = Rect::from_min_max(
        pos2(area.left() + side, area.top() + top),
        pos2(area.right() - side, area.bottom()),
    );
    let panel_width = (inner.width() * share).min(800.0);
    let panel = Rect::from_min_max(pos2(inner.right() - panel_width, inner.top()), inner.max);
    let main = Rect::from_min_max(
        inner.min,
        pos2((panel.left() - gap).max(inner.left()), inner.bottom() - top),
    );
    (main, panel)
}

/// The cover in `room`: square, as large as fits and at most `largest`
/// (YouTube Music's 800; none in full screen), centred.
pub(super) fn cover_in(room: Rect, largest: f32) -> Rect {
    let side = room.width().min(room.height()).clamp(0.0, largest);
    Rect::from_center_size(room.center(), Vec2::splat(side))
}

/// The video in `room`: 16:9, as large as fits, centred.
pub(super) fn video_in(room: Rect) -> Rect {
    let width = room.width().min(room.height() * 16.0 / 9.0).max(0.0);
    Rect::from_center_size(room.center(), vec2(width, width * 9.0 / 16.0))
}

/// How a look draws the cover and the video. Where they are, and how
/// large, is every look's ([`places`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CoverLook {
    /// The cover's corners.
    pub corners: u8,
    /// The video's: YouTube Music's `#player` keeps its r 8 for the cover
    /// only (`:not([video-mode])`); the other looks round both.
    pub video_corners: u8,
    /// A shadow under the picture, if the look has one.
    pub shadow: Option<Shadow>,
    /// A thin outline round it, if it has one.
    pub outline: Option<Color32>,
}

/// The look being drawn's cover. YouTube Music's: corners 8. Premium: 16.
/// Dynamic Background: 20 and the theme's shadow. Glassy Blur: 16 and
/// `0 20px 50px` of black@0.40. Apple Music Refine: 20 (`2rem`) and a
/// `0.67px` outline of `rgb(175 175 175 / 15%)`.
pub(super) fn cover_look() -> CoverLook {
    let plain = |corners| CoverLook {
        corners,
        video_corners: corners,
        shadow: None,
        outline: None,
    };
    if theme::glassy_blur() {
        CoverLook {
            shadow: Some(Shadow {
                offset: [0, 20],
                blur: 50,
                spread: 0,
                color: Color32::from_rgba_premultiplied(0, 0, 0, 102),
            }),
            ..plain(16)
        }
    } else if theme::dynamic() {
        CoverLook {
            shadow: Some(crate::dynamic::SHADOW),
            ..plain(crate::dynamic::RADIUS_ART_LG)
        }
    } else if theme::apple_refine() {
        CoverLook {
            outline: Some(Color32::from_rgba_premultiplied(26, 26, 26, 38)),
            ..plain(20)
        }
    } else if theme::premium() {
        plain(16)
    } else {
        CoverLook {
            video_corners: 0,
            ..plain(8)
        }
    }
}

/// The Song and Video switch, and under it the cover (the look's grey
/// while it loads) or, in the video mode, the video in its place, each as
/// the look draws it ([`cover_look`]). A fan's video, which has only its
/// still, shows it whole in the cover's square, 16:9.
fn picture(app: &App, ui: &egui::Ui, places: &Places, entry: &Entry) {
    let look = cover_look();
    video::switch(app, ui, places.switch);
    let framed = |ui: &egui::Ui, place: Rect, corners: CornerRadius| {
        if let Some(color) = look.outline {
            ui.painter().rect_stroke(
                place,
                corners,
                egui::Stroke::new(0.67, color),
                egui::StrokeKind::Outside,
            );
        }
    };
    if video::shown(app) {
        let place = video_in(places.room);
        let corners = CornerRadius::same(look.video_corners);
        if let Some(shadow) = look.shadow {
            ui.painter().add(shadow.as_shape(place, corners));
        }
        video::paint(app, ui, place, corners);
        framed(ui, place, corners);
        cover_click(app, ui, place);
        return;
    }
    let largest = if app.fullscreen { f32::INFINITY } else { 800.0 };
    let art = cover_in(places.room, largest);
    let corners = CornerRadius::same(look.corners);
    let thumb = entry.track.thumbnail.as_ref();
    // A fan's video's still shows whole in the square, its shadow under
    // the picture.
    let place = widgets::shape_in(art, thumb);
    // Where the look moves, the cover breathes with the music: a little
    // smaller while the song is paused, back to its size on a spring as it
    // plays. Paint only: it takes the pointer where it always is.
    let (art, place) = if crate::motion::on() {
        let sounding = app.playback.state == PlayState::Playing && !app.audio_status.paused;
        let size = crate::motion::spring(
            ui.ctx(),
            egui::Id::new("cover-breathes"),
            if sounding { 1.0 } else { PAUSED_COVER },
            BREATH,
        );
        (
            crate::motion::scaled(art, size),
            crate::motion::scaled(place, size),
        )
    } else {
        (art, place)
    };
    if let Some(flight) = Flight::now(app, ui, place) {
        // In flight between the player bar and here: drawn over
        // everything, and not here until it lands.
        flight.paint(app, ui, thumb, &look);
    } else {
        if let Some(shadow) = look.shadow {
            ui.painter().add(shadow.as_shape(place, corners));
        }
        if !widgets::big_picture(app, ui, art, thumb, corners) {
            ui.painter().rect_filled(place, corners, PALETTE.thumb);
        }
        framed(ui, place, corners);
    }
    cover_click(app, ui, cover_in(places.room, largest));
    video::note(app, ui, cover_in(places.room, largest));
}

/// The cover's size while the song is paused, of its own, where the look
/// moves, and the spring it comes back on as the song plays (it passes its
/// size a little and settles).
const PAUSED_COVER: f32 = 0.9;
const BREATH: crate::motion::Spring = crate::motion::Spring {
    response: 0.42,
    damping: 0.7,
};

/// The cover on its way between the player bar's small cover and its place
/// on the player page, while the page opens or closes, where the look
/// moves (`crate::motion`): one picture that grows out of the small one as
/// the page rises, and goes back into it as the page leaves. YouTube
/// Music's own look has none: its cover comes and goes with the page.
struct Flight {
    /// How far the page has opened, 0 to 1.
    open: f32,
    /// The small cover in the player bar, and its corners.
    from: Rect,
    from_corners: u8,
    /// The cover's place on the page once the page is open.
    to: Rect,
}

impl Flight {
    /// The flight under way this frame, if the page is opening or closing
    /// (`place` is the cover's place on the page as it is drawn now, still
    /// sliding).
    fn now(app: &App, ui: &egui::Ui, place: Rect) -> Option<Self> {
        if !crate::motion::on() || app.fullscreen {
            return None;
        }
        let open = ui.ctx().animate_bool_with_time(
            egui::Id::new("player-page-open"),
            app.now_playing,
            0.3,
        );
        if open <= 0.0 || open >= 1.0 {
            return None;
        }
        let (from, from_corners) = app.bar_art.get()?;
        Some(Self {
            open,
            from,
            from_corners,
            to: place.translate(vec2(0.0, -app.page_slide.get())),
        })
    }

    /// Where the cover is now, and its corners: quick away from the bar,
    /// slow into its place (`cubic-bezier(0.2, 0, 0, 1)`).
    fn at(&self, corners: u8) -> (Rect, CornerRadius) {
        let t = theme::bezier(0.2, 0.0, 0.0, 1.0, self.open);
        let round = crate::motion::mix(f32::from(self.from_corners), f32::from(corners), t);
        (
            crate::motion::mix_rect(self.from, self.to, t),
            CornerRadius::same(round.round() as u8),
        )
    }

    fn paint(
        &self,
        app: &App,
        ui: &egui::Ui,
        thumb: Option<&ytfast_core::read::Thumb>,
        look: &CoverLook,
    ) {
        let (rect, corners) = self.at(look.corners);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("cover-in-flight"));
        let painter = ui.ctx().layer_painter(layer);
        // A shadow under it while it is in the air, deepest midway (the
        // look's own, if it has one, as it lands).
        let lifted = (std::f32::consts::PI * self.open).sin().max(0.0);
        let air = Shadow {
            offset: [0, (18.0 * lifted) as i8],
            blur: (48.0 * lifted) as u8,
            spread: 0,
            color: Color32::from_black_alpha((120.0 * lifted) as u8),
        };
        painter.add(air.as_shape(rect, corners));
        if let Some(shadow) = look.shadow {
            let mut landing = shadow;
            landing.color = landing.color.gamma_multiply(self.open);
            painter.add(landing.as_shape(rect, corners));
        }
        if !widgets::flying_picture(app, &painter, rect, thumb, corners, self.to.width()) {
            painter.rect_filled(rect, corners, PALETTE.thumb);
        }
        if let Some(color) = look.outline {
            painter.rect_stroke(
                rect,
                corners,
                egui::Stroke::new(0.67, color.gamma_multiply(self.open)),
                egui::StrokeKind::Outside,
            );
        }
    }
}

/// The player page's places in full screen, in every look: margins of 4%
/// of the screen (48 to 120 at the sides, 32 to 80 above and below), the
/// panel (Up next, Lyrics, Related) 30% of what is inside (400 to 720), 4%
/// between them, and the rest for the cover or the video, as large as it
/// fits there. Returns that room and the panel.
pub(super) fn fullscreen_places(area: Rect) -> (Rect, Rect) {
    let side = (area.width() * 0.04).clamp(48.0, 120.0);
    let top = (area.height() * 0.05).clamp(32.0, 80.0);
    let inner = Rect::from_min_max(
        pos2(area.left() + side, area.top() + top),
        pos2(area.right() - side, area.bottom() - top),
    );
    let gap = side;
    let panel_width = (inner.width() * 0.30)
        .clamp(400.0, 720.0)
        .min((inner.width() - gap) / 2.0)
        .max(0.0);
    let panel = Rect::from_min_max(
        pos2(inner.right() - panel_width, inner.top()),
        pos2(inner.right(), area.bottom()),
    );
    let main = Rect::from_min_max(
        inner.min,
        pos2((panel.left() - gap).max(inner.left()), inner.bottom()),
    );
    (main, panel)
}

/// Clear glass, as an iPhone's, as a capsule over `rect`: white `fill`
/// inside (nearly none) and, when `rim` is more than none, one edge of
/// light in white `rim`.
pub(super) fn glass(painter: &egui::Painter, rect: Rect, fill: f32, rim: f32) {
    let radius = CornerRadius::same((rect.height() / 2.0).round() as u8);
    let white = |alpha: f32| Color32::from_white_alpha((alpha * 255.0) as u8);
    painter.rect_filled(rect, radius, white(fill));
    if rim > 0.0 {
        let edge = egui::Stroke::new(1.0, white(rim));
        painter.rect_stroke(rect, radius, edge, egui::StrokeKind::Inside);
    }
}

/// A click on the cover pauses and plays again, as on YouTube Music, and
/// shows what it did: a 52 circle of black@0.30 with a 36 icon, growing to
/// twice its size as it fades over 0.5 s (`#bezel`).
fn cover_click(app: &App, ui: &egui::Ui, art: Rect) {
    let sounding = app.playback.state == PlayState::Playing && !app.audio_status.paused;
    let id = ui.id().with("cover");
    let response = ui.interact(art, id, Sense::click());
    response.widget_info(|| {
        let name = if sounding { "Pause" } else { "Play" };
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
    });
    let now = ui.input(|i| i.time);
    if response.clicked() {
        app.act(Action::TogglePause);
        // What the click does: pause what sounds, or play.
        ui.data_mut(|d| d.insert_temp(id.with("bezel"), (now, sounding)));
    }
    let Some((since, paused)) = ui.data(|d| d.get_temp::<(f64, bool)>(id.with("bezel"))) else {
        return;
    };
    let t = ((now - since) / 0.5) as f32;
    if t >= 1.0 {
        ui.data_mut(|d| d.remove::<(f64, bool)>(id.with("bezel")));
        return;
    }
    ui.ctx().request_repaint();
    let grow = 1.0 + t;
    let fade = 1.0 - t;
    let disc = Rect::from_center_size(art.center(), Vec2::splat(52.0 * grow));
    ui.painter().circle_filled(
        disc.center(),
        26.0 * grow,
        Color32::from_black_alpha((77.0 * fade) as u8),
    );
    let icon = if paused { Icon::Pause } else { Icon::Play };
    theme::paint_icon(
        ui,
        icon,
        disc,
        36.0 * grow,
        Color32::from_white_alpha((255.0 * fade) as u8),
    );
}

/// UP NEXT, LYRICS, RELATED: words in capitals in a row 48 high over a
/// hairline, in every look; the chosen one white with a white line 1
/// thick under it that slides to the tab chosen (0.15 s). The others'
/// colours are the look's: YouTube Music's white@0.56 (0.70 seen at 0.8),
/// LYRICS at 0.30 and not to be chosen when the song has none; Dynamic
/// Background's (and Glassy Blur's) all white, LYRICS at 0.25 then.
fn tabs(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 49.0), Sense::hover());
    ui.painter().hline(
        bar.x_range(),
        bar.top() + 48.5,
        egui::Stroke::new(1.0, PALETTE.outline),
    );
    let no_lyrics = matches!(app.lyrics.get(&entry.track.video_id), Some(State::Missing));
    let (others, off) = (PALETTE.secondary, PALETTE.faint);
    let mut x = bar.left();
    let mut line = None;
    for (tab, name) in [
        (NpTab::UpNext, "UP NEXT"),
        (NpTab::Lyrics, "LYRICS"),
        (NpTab::Related, "RELATED"),
    ] {
        let chosen = app.np_tab == tab;
        let enabled = !(tab == NpTab::Lyrics && no_lyrics) || chosen;
        let color = if chosen {
            PALETTE.text
        } else if enabled {
            others
        } else {
            off
        };
        let words = ui
            .painter()
            .layout_no_wrap(name.to_string(), theme::medium(14.0), color);
        let rect = Rect::from_min_size(pos2(x, bar.top()), vec2(words.size().x + 24.0, 48.0));
        x = rect.right();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, ui.id().with(("tab", name)), sense);
        theme::pointing_or_not(ui, &response, enabled);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, chosen, name)
        });
        let tile = rect.shrink2(vec2(2., 6.));
        if chosen || response.hovered() || response.has_focus() {
            ui.painter().rect_filled(
                tile,
                theme::control_radius(),
                if chosen {
                    PALETTE.surface_hover
                } else {
                    PALETTE.surface
                },
            );
        }
        let at = rect.center() - words.size() / 2.0;
        ui.painter()
            .galley_with_override_text_color(at, words, color);
        if chosen {
            line = Some(rect.x_range());
        }
        if enabled && response.clicked() {
            app.act(Action::NowPlayingTab(tab));
        }
    }
    if let Some(range) = line {
        let ctx = ui.ctx();
        let id = ui.id().with("tab-line");
        let left = ctx.animate_value_with_time(id.with("left"), range.min, 0.15);
        let right = ctx.animate_value_with_time(id.with("right"), range.max, 0.15);
        ui.painter().hline(
            left..=right,
            bar.top() + 47.5,
            egui::Stroke::new(2.0, PALETTE.accent()),
        );
    }
}

/// The Lyrics tab: a spinner while they are looked for, a word when the
/// song has none, else the lines in the look's own type. The lyrics' type
/// is the one thing on the page that is each look's: its size, its blur
/// and how its words light.
fn lyrics(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    match app.lyrics.get(&entry.track.video_id) {
        None | Some(State::Loading) => {
            ui.add_space(64.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Spinner::new().size(28.0).color(PALETTE.secondary));
            });
        }
        Some(State::Missing) => {
            ui.add_space(64.0);
            ui.vertical_centered(|ui| {
                theme::label(
                    ui,
                    "Lyrics not available",
                    theme::regular(16.0),
                    PALETTE.secondary,
                );
            });
        }
        Some(State::Ready(lyrics)) => {
            let video_id = &entry.track.video_id;
            if theme::glassy_blur() || theme::apple_refine() {
                super::glassy::lines(app, ui, lyrics, video_id);
            } else if theme::dynamic() {
                super::dynamic::lines(app, ui, lyrics, video_id);
            } else {
                lines(app, ui, lyrics, video_id);
            }
        }
    }
}

/// How bright a line is: the one being sung, those already sung, and
/// those still to come (and the words of the one being sung not yet sung).
const LIT: f32 = 1.0;
const SUNG: f32 = 0.34;
const COMING: f32 = 0.5;
/// What is under a line (in Latin letters, in English), as a share of the
/// line's brightness.
const UNDER: f32 = 0.7;
/// Premium's sung lines, a little brighter.
const PREMIUM_SUNG: f32 = 0.40;

fn lines(app: &App, ui: &mut egui::Ui, lyrics: &Lyrics, video_id: &str) {
    let id = ui.id().with(("lyrics", video_id));
    let now = ui.input(|i| i.time);
    // Timed to the song: while its video plays, by YouTube's map.
    let clock = app.lyrics_clock();
    let current = clock.and_then(|position| lyrics.current(position));
    let translated = lyric_lines::translation(app, lyrics, video_id);
    let viewport = ui.available_height();
    // Lines that follow the song move on as it plays.
    // Drawn again when they next look different: often only while a word
    // lights.
    if app.audio_status.entry.is_some()
        && !app.audio_status.paused
        && let Some(wait) = clock.and_then(|position| lyrics.next_change(position))
    {
        theme::repaint_in(
            ui.ctx(),
            std::time::Duration::from_secs_f64(wait.max(crate::lyrics::WORD_FRAME)),
        );
    }
    // Scrolling by hand pauses following for a few seconds. Read before
    // the scroll area below takes the wheel's movement for itself.
    let scrolled = ui.input(|i| i.smooth_scroll_delta.y != 0.0);
    if scrolled && ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        ui.data_mut(|d| d.insert_temp(id.with("manual"), now + 4.0));
    }
    // Line positions from the last frame, to scroll the sung line into
    // view (a third of the way down).
    let tops: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let manual_until: f64 = ui.data(|d| d.get_temp(id.with("manual"))).unwrap_or(0.0);
    let follow = lyrics.synced && now > manual_until;
    let target = match current {
        Some(i) => tops.get(i).map(|top| (top - viewport * 0.3).max(0.0)),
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
        let origin = ui.min_rect().top();
        let clip = ui.clip_rect();
        ui.add_space(8.0);
        let mut new_tops = Vec::with_capacity(lyrics.lines.len());
        let width = ui.available_width() - 16.0;
        // Lines that follow the song are large and bold; plain ones are
        // set as YouTube Music sets them (14 on lines 19.6 apart).
        // Premium: larger (32 bold, 26 in less room; plain ones 18 on 27).
        let premium = theme::premium();
        let (mut font, gap, line_height) = match (lyrics.synced, premium) {
            (true, false) => (theme::bold(24.0), 16.0, None),
            (false, false) => (theme::regular(14.0), 0.0, Some(19.6)),
            (true, true) => (
                theme::bold(if width >= 480.0 { 32.0 } else { 26.0 }),
                24.0,
                None,
            ),
            (false, true) => (theme::regular(18.0), 10.0, Some(27.0)),
        };
        if lyrics.synced {
            font.size = crate::import_theme::lyric_size(font.size).min((width / 7.7).max(24.));
        }
        // Under a line, smaller: it in Latin letters, and in English.
        let (small, small_height) = match (lyrics.synced, premium) {
            (true, false) => (theme::regular(16.0), None),
            (false, false) => (theme::regular(13.0), Some(18.2)),
            (true, true) => (
                theme::regular(if width >= 480.0 { 19.0 } else { 16.0 }),
                None,
            ),
            (false, true) => (theme::regular(15.0), Some(22.0)),
        };
        // The edge between a word's sung part and the rest: softer when
        // its time is estimated.
        let feather = font.size * if lyrics.timed_words { 0.5 } else { 0.9 };
        let sung = if premium { PREMIUM_SUNG } else { SUNG };
        for (i, line) in lyrics.lines.iter().enumerate() {
            let goal = match current {
                Some(c) if c == i => LIT,
                Some(c) if i < c => sung,
                _ if lyrics.synced => COMING,
                _ => 1.0,
            };
            let bright = lyric_lines::ease(ui.ctx(), id.with(("line", i)), goal, 0.35);
            let text = if line.text.trim().is_empty() {
                if lyrics.synced { "♪" } else { " " }
            } else {
                line.text.as_str()
            };
            // Premium: lines fade out over the last 56 at the panel's top
            // and foot (where they were placed last frame), not cut off.
            let edge = match tops.get(i) {
                Some(&top) if premium => {
                    let middle = origin + top + font.size * 0.6;
                    let from_top = ((middle - clip.top()) / 56.0).clamp(0.0, 1.0);
                    let from_foot = ((clip.bottom() - middle) / 56.0).clamp(0.0, 1.0);
                    from_top.min(from_foot)
                }
                _ => 1.0,
            };
            let shade =
                |share: f32| crate::import_theme::lyric_color().gamma_multiply(share * edge);
            let color = shade(bright);
            let galley = lyric_lines::layout(ui, text, &font, width, line_height);
            let under: Vec<_> = lyric_lines::under(translated, i)
                .map(|words| lyric_lines::layout(ui, words, &small, width, small_height))
                .collect();
            let size = under.iter().fold(galley.size(), |size, line| {
                vec2(
                    size.x.max(line.size().x),
                    size.y + lyric_lines::UNDER_GAP + line.size().y,
                )
            });
            let sense = if line.start.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(size, sense);
            super::lyric_lines::name(&response, text, line.start.is_some());
            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                match clock {
                    // The line being sung, word by word.
                    Some(position) if current == Some(i) && !line.words.is_empty() => {
                        let unsung = shade(bright.min(COMING));
                        let lit = lyric_lines::sung(
                            &galley,
                            &line.words,
                            position,
                            color,
                            unsung,
                            feather,
                        );
                        painter.galley(rect.min, lit, color);
                    }
                    _ => painter.galley_with_override_text_color(rect.min, galley.clone(), color),
                }
                let mut y = rect.top() + galley.size().y;
                for line in under {
                    y += lyric_lines::UNDER_GAP;
                    let height = line.size().y;
                    painter.galley_with_override_text_color(
                        pos2(rect.left(), y),
                        line,
                        shade(bright * UNDER),
                    );
                    y += height;
                }
            }
            new_tops.push(rect.top() - origin);
            if let Some(start) = line.start {
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() {
                    app.act(Action::Seek(app.lyrics_moment(start)));
                    ui.data_mut(|d| d.insert_temp(id.with("manual"), 0.0f64));
                }
            }
            ui.add_space(gap);
        }
        ui.add_space(16.0);
        theme::label(
            ui,
            &format!("Source: {}", lyrics.source),
            theme::regular(14.0),
            PALETTE.dim,
        );
        ui.add_space(if lyrics.synced { viewport * 0.6 } else { 32.0 });
        ui.data_mut(|d| d.insert_temp(id, new_tops));
    });
    lyric_lines::drawn(ui, id.with("scroll"), drawn.state.offset.y);
}

/// The Related tab: the song's shelves in the panel, sized as YouTube
/// Music sizes them there ([`page::Look::PANEL`]), in every look.
pub(super) fn related(app: &App, ui: &mut egui::Ui, entry: &Entry) {
    match app.related.get(&entry.track.video_id) {
        Some(crate::app::Loadable::Ready(found)) => {
            // Songs played from here start a queue of their own, not one
            // of the playlist open behind the player page.
            let route = crate::backend::Route::Browse {
                id: format!("related-{}", entry.track.video_id),
                params: None,
            };
            egui::ScrollArea::vertical()
                .id_salt(("related", &entry.track.video_id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    page::sections(app, ui, &route, found, &page::Look::PANEL);
                    ui.add_space(32.0);
                });
        }
        Some(crate::app::Loadable::Failed(message)) => {
            ui.add_space(64.0);
            ui.vertical_centered(|ui| {
                theme::label(ui, message, theme::regular(16.0), PALETTE.secondary);
            });
        }
        _ => {
            ui.add_space(64.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Spinner::new().size(28.0).color(PALETTE.secondary));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    /// The cover in flight sets out from the player bar's small cover and
    /// lands on its place on the page, growing all the way, its corners
    /// turning from the one's to the other's.
    #[test]
    fn the_cover_flies_from_the_bar_to_its_place() {
        use super::{CornerRadius, Flight, Rect, pos2, vec2};
        let from = Rect::from_min_size(pos2(500.0, 764.0), vec2(40.0, 40.0));
        let to = Rect::from_min_size(pos2(120.0, 140.0), vec2(520.0, 520.0));
        let at = |open: f32| {
            Flight {
                open,
                from,
                from_corners: 2,
                to,
            }
            .at(20)
        };
        let (start, start_corners) = at(0.0);
        assert!(
            (start.min - from.min).length() < 0.01 && (start.size() - from.size()).length() < 0.01
        );
        assert_eq!(start_corners, CornerRadius::same(2));
        let (end, end_corners) = at(1.0);
        assert!((end.min - to.min).length() < 0.01 && (end.size() - to.size()).length() < 0.01);
        assert_eq!(end_corners, CornerRadius::same(20));
        let mut width = 40.0;
        for step in 1..=20 {
            let (rect, _) = at(step as f32 / 20.0);
            assert!(rect.width() >= width - 0.01, "it only grows");
            assert!(
                (rect.width() - rect.height()).abs() < 0.01,
                "and stays square"
            );
            width = rect.width();
        }
        // Quick away from the bar: half its growth in the first third.
        assert!(at(0.33).0.width() > 280.0, "{}", at(0.33).0.width());
    }

    use super::*;

    /// The switch stays at the top of the room left of the panel, at the
    /// same height whatever the picture (a square cover or a 16:9 video, in
    /// a window of any size), and the picture is centred under it, inside
    /// the page and clear of the panel.
    #[test]
    fn the_switch_stays_at_the_top_and_the_picture_is_centred_under_it() {
        for (width, height) in [
            (1040.0, 684.0),
            (1467.0, 883.0),
            (720.0, 476.0),
            (2320.0, 1250.0),
        ] {
            let area = Rect::from_min_size(pos2(240.0, 64.0), vec2(width, height));
            for fullscreen in [false, true] {
                let places = places(width + 240.0, area, fullscreen);
                let cover = cover_in(places.room, 800.0);
                let video = video_in(places.room);
                for shown in [cover, video] {
                    assert!(area.contains_rect(shown), "{width}");
                    assert!(shown.right() + 24.0 <= places.panel.left(), "{width}");
                    assert!(shown.top() >= places.switch.bottom() + 16.0 - 0.01);
                    assert!((shown.center().x - places.switch.center().x).abs() < 0.01);
                    assert!((shown.center().y - places.room.center().y).abs() < 0.01);
                }
                assert!((video.width() / video.height() - 16.0 / 9.0).abs() < 0.01);
                // The same switch for both.
                let under = places.room.top() - video::SWITCH_ROOM;
                assert!((places.switch.top() - under).abs() < 0.01);
            }
        }
        // At 1280 by 820 (the page 1040 by 684 from 240, 64): the switch 32
        // under the top bar, the cover 537.9 where it always was.
        let page = Rect::from_min_size(pos2(240.0, 64.0), vec2(1040.0, 684.0));
        let places = places(1280.0, page, false);
        assert!((places.switch.top() - 96.0).abs() < 0.01);
        let cover = cover_in(places.room, 800.0);
        assert!((cover.width() - 537.92).abs() < 0.01, "{cover:?}");
        assert!((cover.top() - 163.04).abs() < 0.01, "{cover:?}");
    }

    /// In full screen, at a laptop's and larger screens' sizes: the cover
    /// takes most of the height (more than 0.8 of it), the panel keeps 400
    /// to 720, both inside, apart.
    #[test]
    fn full_screen_gives_the_cover_the_room_and_keeps_the_panel() {
        for (width, height) in [
            (1280.0, 748.0),
            (1707.0, 995.0),
            (1920.0, 1008.0),
            (2560.0, 1368.0),
            (3440.0, 1368.0),
        ] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height));
            let (main, panel) = fullscreen_places(area);
            assert!(area.contains_rect(main) && area.contains_rect(panel));
            assert!(main.right() + 48.0 <= panel.left(), "{width}");
            assert!((400.0..=720.0).contains(&panel.width()), "{width}");
            let cover = cover_in(places(width, area, true).room, f32::INFINITY);
            assert!(
                cover.width() > 0.8 * height,
                "{width} by {height}: {cover:?}"
            );
        }
    }

    /// Each look draws the cover its own way, and no look moves it: the
    /// looks differ in corners, shadow and outline only. YouTube Music's
    /// keeps square corners for the video, as its page does.
    #[test]
    fn each_look_draws_the_cover_its_own_way() {
        use crate::theme::Theme;
        let look = |theme| {
            theme::set(theme);
            cover_look()
        };
        let youtube = look(Theme::YouTubeMusic);
        assert_eq!((youtube.corners, youtube.video_corners), (8, 0));
        assert!(youtube.shadow.is_none() && youtube.outline.is_none());
        assert_eq!(look(Theme::Premium).corners, 16);
        let dynamic = look(Theme::DynamicBackground);
        assert_eq!(dynamic.corners, crate::dynamic::RADIUS_ART_LG);
        assert!(dynamic.shadow.is_some());
        let glassy = look(Theme::GlassyBlur);
        assert_eq!(glassy.corners, 16);
        assert!(glassy.shadow.is_some());
        let refine = look(Theme::AppleMusicRefine);
        assert_eq!(refine.corners, 20);
        assert!(refine.outline.is_some() && refine.shadow.is_none());
        theme::set(Theme::YouTubeMusic);
    }
}
