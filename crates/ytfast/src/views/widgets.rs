//! The pieces pages are made of, sized as YouTube Music sizes them: a
//! cover picture, a song row, a card.

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Vec2, pos2, vec2};
use ytfast_core::read::{Card, Target, Thumb, Track, TrackKind};

use crate::app::{Action, App, PlayState};
use crate::menus::{Entry, Items, Kind};
use crate::theme::{self, Icon, PALETTE};

/// Draws a cover in `rect`: the picture when it has arrived, a quiet
/// placeholder until then. Round for artists. A picture of another shape
/// shows whole ([`picture`]).
pub fn cover(app: &App, ui: &egui::Ui, rect: Rect, thumb: Option<&Thumb>, round: bool) {
    cover_with(app, ui, rect, thumb, cover_radius(rect.width(), round));
}

/// How round a cover's corners are, by its width.
pub(super) fn cover_radius(width: f32, round: bool) -> CornerRadius {
    if theme::dynamic() {
        return super::dynamic::cover_radius(width, round);
    }
    if round {
        CornerRadius::same(255)
    } else if width > 200.0 {
        CornerRadius::same(12)
    } else if width > 64.0 {
        CornerRadius::same(6)
    } else {
        CornerRadius::same(4)
    }
}

/// [`cover`], with the corners' rounding chosen.
pub fn cover_with(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
) {
    cover_fitted(app, ui, rect, thumb, radius, Fit::Whole);
}

/// [`cover_with`] for a card: a picture of another shape fills `rect`, its
/// middle kept, as YouTube Music's cards do (`ASPECT_FILL`).
pub fn cover_filled(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
) {
    cover_fitted(app, ui, rect, thumb, radius, Fit::Fill);
}

/// The cover, or until it arrives a placeholder in its shape (so nothing
/// moves when it does).
fn cover_fitted(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
    fit: Fit,
) {
    if !picture_fitted(app, ui, rect, thumb, radius, fit) {
        let place = match fit {
            Fit::Whole => shape_in(rect, thumb),
            Fit::Fill => rect,
        };
        // With the corners the picture will have, so nothing changes shape
        // when it arrives.
        let radius = drawn_radius(rect, radius);
        ui.painter().rect_filled(place, radius, PALETTE.surface);
        let icon = place.width().min(place.height()) * 0.35;
        theme::paint_icon(ui, Icon::Music, place, icon, PALETTE.faint);
    }
}

/// How a picture of another shape than its place shows there, as YouTube
/// Music's replies say (`thumbnailScale`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Whole, as large as fits, centred (`ASPECT_FIT`): a song's row, the
    /// player. A fan's video, which has only its 16:9 still, shows it so
    /// in the square.
    Whole,
    /// Filling the place, its middle kept (`ASPECT_FILL`): a card.
    Fill,
}

/// The picture `thumb` in `rect`, once it has arrived (nothing before);
/// whether it was drawn. A picture of another shape (a video's 16:9 still
/// in a square) shows whole, centred, its corners rounded.
pub fn picture(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
) -> bool {
    picture_fitted(app, ui, rect, thumb, radius, Fit::Whole)
}

fn picture_fitted(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
    fit: Fit,
) -> bool {
    let Some(thumb) = thumb else {
        return false;
    };
    let pixels = (rect.width() * ui.ctx().pixels_per_point()).ceil() as u32;
    // Ask for a size the server makes, not every size drawn.
    let size = [60, 120, 226, 360, 544]
        .into_iter()
        .find(|s| *s >= pixels)
        .unwrap_or(544);
    picture_at(app, ui, rect, &thumb.sized(size), radius, fit)
}

/// The picture at `url` in `rect`, once it has arrived; whether it was
/// drawn.
fn picture_at(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    url: &str,
    radius: CornerRadius,
    fit: Fit,
) -> bool {
    let Some(texture) = app.picture(url) else {
        return false;
    };
    let [width, height] = texture.size();
    let aspect = width as f32 / height.max(1) as f32;
    // Apple Music Refine: every picture has a 1 edge of white@0.08, as Apple's.
    let refine = theme::apple_refine();
    let radius = drawn_radius(rect, radius);
    let mut zoom = 1.;
    if theme::lucid() && rect.width() <= 300. && rect.width() >= 32. {
        let over = ui.rect_contains_pointer(rect);
        let id = ui.id().with(("lucid-art", url));
        let t = ui.ctx().animate_bool_with_time(id, over, 0.3);
        zoom += t * if rect.width() >= 100. { 0.06 } else { 0.15 };
    }
    let image = egui::Image::new((texture.id(), rect.size())).corner_radius(radius);
    let drawn = match fit {
        Fit::Whole => contain(rect, aspect),
        Fit::Fill => rect,
    };
    let uv = match fit {
        Fit::Whole => Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        Fit::Fill => fill_uv(aspect, rect.aspect_ratio()),
    };
    image
        .uv(Rect::from_center_size(uv.center(), uv.size() / zoom))
        .paint_at(ui, drawn);
    if refine {
        ui.painter().rect_stroke(
            drawn,
            radius,
            egui::Stroke::new(1.0, Color32::from_white_alpha(20)),
            egui::StrokeKind::Inside,
        );
    }
    true
}

/// The corners a picture in `rect`, asked for with `radius`, is drawn
/// with: Apple Music Refine has its own for small covers. Whatever is
/// drawn over a picture takes them too (the dark square with Play on a
/// row's cover under the pointer kept the row's own, and its corners stood
/// out past the round cover's).
fn drawn_radius(rect: Rect, radius: CornerRadius) -> CornerRadius {
    let side = rect.width().min(rect.height());
    if let Some(corner) = crate::import_theme::active().art
        && f32::from(radius.nw) < side / 2.
    {
        return CornerRadius::same(corner.min((side / 4.) as u8));
    }
    if theme::apple_refine() {
        refine_radius(rect, radius)
    } else {
        radius
    }
}

/// Apple Music Refine's corners for a small picture in `rect` asked for
/// with `radius`: 6 up to 40 across, 8 up to 100, so a smaller picture is
/// never rounder than a larger one (cards 10, an album's cover 12, the
/// player page's 16). A round picture (an artist's) stays round: until 1.14.1
/// an artist in a list or among the search box's suggestions was a square
/// with round corners.
fn refine_radius(rect: Rect, radius: CornerRadius) -> CornerRadius {
    let side = rect.width();
    if f32::from(radius.nw) >= side.min(rect.height()) / 2.0 {
        radius
    } else if (28.0..=40.0).contains(&side) {
        CornerRadius::same(6)
    } else if (40.0..=100.0).contains(&side) {
        CornerRadius::same(8)
    } else {
        radius
    }
}

/// The playing song's picture on the player page, whole in `rect`: a
/// video's still as its whole frame, large ([`Thumb::whole_frame`]: the
/// still a row gives may be its middle, zoomed), else (and when the video
/// has no such frame) the picture as rows draw it. Whether it was drawn.
pub fn big_picture(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
) -> bool {
    match thumb.and_then(Thumb::whole_frame) {
        Some(url) if !app.picture_failed(&url) => {
            picture_at(app, ui, rect, &url, radius, Fit::Whole)
        }
        _ => picture(app, ui, rect, thumb, radius),
    }
}

/// [`big_picture`], with the quiet placeholder of [`cover`] in its shape
/// until it arrives.
pub fn big_cover(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&Thumb>,
    radius: CornerRadius,
) {
    if !big_picture(app, ui, rect, thumb, radius) {
        let place = shape_in(rect, thumb);
        ui.painter().rect_filled(place, radius, PALETTE.surface);
        let icon = place.width().min(place.height()) * 0.35;
        theme::paint_icon(ui, Icon::Music, place, icon, PALETTE.faint);
    }
}

/// Where a picture of `thumb`'s shape shows whole in `rect`, as YouTube
/// said it is: for its placeholder, before it arrives.
pub fn shape_in(rect: Rect, thumb: Option<&Thumb>) -> Rect {
    thumb.map_or(rect, |thumb| contain(rect, thumb.aspect()))
}

/// The largest place of `aspect` (width over height) inside `rect`,
/// centred; `rect` itself when its shape is within 2% of that (a
/// picture's size in pixels is rounded).
pub fn contain(rect: Rect, aspect: f32) -> Rect {
    if aspect <= 0.0 || (rect.aspect_ratio() / aspect - 1.0).abs() <= 0.02 {
        return rect;
    }
    let width = rect.width().min(rect.height() * aspect);
    Rect::from_center_size(rect.center(), vec2(width, width / aspect))
}

/// The part of a picture of `aspect` (width over height) that fills a
/// place of `place` (its middle kept), in the texture's coordinates.
pub(super) fn fill_uv(aspect: f32, place: f32) -> Rect {
    if aspect <= 0.0 || place <= 0.0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    let (width, height) = if aspect > place {
        (place / aspect, 1.0)
    } else {
        (1.0, aspect / place)
    };
    Rect::from_center_size(pos2(0.5, 0.5), vec2(width, height))
}

/// How a song row is drawn. The sizes are YouTube Music's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub height: f32,
    /// The space under the row, before the next.
    pub gap: f32,
    /// The cover's side (or the number's box).
    pub art: f32,
    /// The cover's corners.
    pub corner: u8,
    /// The space after the cover, before the words.
    pub art_gap: f32,
    /// The space left and right, inside the row.
    pub pad: f32,
    /// A hairline between rows (`rows` draws it, not under the last).
    pub line: bool,
    /// The artist, the plays and the album in columns of their own, beside
    /// the title (an artist's top songs), not under it.
    pub columns: bool,
    /// What the line under the title says.
    pub under: Under,
    /// The song's length, at the right.
    pub length: bool,
    /// The space between the title and the line under it: YouTube
    /// Music's own, list by list.
    pub text_gap: f32,
    /// The fill under the pointer (none on an album's or playlist's
    /// songs).
    pub hover: Color32,
    /// An album's or a playlist's own songs: the playing one filled r 8,
    /// covers r 2.
    pub album: bool,
    /// Like, dislike and ⋮ under the pointer, 36 each, their left edges
    /// this far from the row's right (YouTube Music's places); the words
    /// then end 16 before like.
    pub buttons: Option<[f32; 3]>,
    /// Their room is kept even while they are hidden (an artist's top
    /// songs); else the length shows there.
    pub keep_room: bool,
    /// The colour of the line under the title and of the length.
    pub quiet: Quiet,
    /// Under the pointer the length gives its place to ⋮ (Up next).
    pub menu_for_length: bool,
}

/// Which of the theme's quieter colours a row's second line takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    /// White at 70% (the theme's secondary).
    Secondary,
    /// `#aaa` (the theme's dim).
    Dim,
}

impl Quiet {
    pub fn color(self) -> Color32 {
        match self {
            Self::Secondary => PALETTE.secondary,
            Self::Dim => PALETTE.dim,
        }
    }
}

/// White at 5%: a list's row under the pointer.
const ROW_HOVER: Color32 = Color32::from_rgba_premultiplied(13, 13, 13, 13);

/// What a song row says under the song's title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// "Artist".
    Artists,
    /// "Artist • Album".
    ArtistsAlbum,
    /// "Song • Artist", as search results say what each row is.
    Kind,
    /// "Song • 3:37", as the songs on search's top result card.
    KindLength,
    /// "Artists • 7.6M plays", as an album's songs.
    ArtistsCount,
}

impl Row {
    /// The same rows in the theme being drawn: Dynamic Background's are
    /// YouTube Music's sizes in its own corners. Premium: corners 8 and no
    /// hairlines between them; an album's and a playlist's songs closer
    /// together and lit under the pointer; a shelf's songs taller and apart.
    pub fn themed(self) -> Self {
        if theme::dynamic() {
            return super::dynamic::row(self);
        }
        if !theme::premium() {
            return self;
        }
        let mut row = Self {
            corner: 8,
            line: false,
            ..self
        };
        // Up next: the covers larger (48, r 6), the rows 64 high.
        if self == Self::QUEUE {
            row = Self {
                height: 64.0,
                gap: 2.0,
                art: 48.0,
                corner: 6,
                art_gap: 14.0,
                ..row
            };
        }
        if self == Self::LIST || self == Self::PLAYLIST {
            row.text_gap = 4.0;
            row.hover = ROW_HOVER;
        } else if self == Self::SHELF {
            row = Self {
                height: 60.0,
                gap: 4.0,
                art: 40.0,
                art_gap: 16.0,
                line: false,
                ..row
            };
        }
        row
    }

    /// An album's songs.
    pub const LIST: Self = Self {
        height: 68.0,
        gap: 8.0,
        art: 48.0,
        corner: 2,
        art_gap: 16.0,
        pad: 16.0,
        line: false,
        columns: false,
        under: Under::ArtistsCount,
        length: true,
        text_gap: 8.0,
        hover: Color32::TRANSPARENT,
        album: true,
        // Measured at 1280: like 200.5 from the right, dislike 2.5 after
        // it, ⋮ at 110.
        buttons: Some([200.5, 162.0, 110.0]),
        keep_room: false,
        quiet: Quiet::Secondary,
        menu_for_length: false,
    };
    /// A playlist's songs (and Liked Music's): as an album's, saying
    /// "Artist • Album".
    pub const PLAYLIST: Self = Self {
        under: Under::ArtistsAlbum,
        ..Self::LIST
    };
    /// A shelf of songs on a page (an artist's top songs): 48 high and a
    /// hairline, cover 32 r 4 with 24 after it.
    pub const SHELF: Self = Self {
        height: 48.0,
        gap: 1.0,
        art: 32.0,
        corner: 4,
        art_gap: 24.0,
        pad: 8.0,
        line: true,
        columns: true,
        under: Under::Artists,
        length: true,
        text_gap: 3.0,
        hover: ROW_HOVER,
        album: false,
        // Measured at 1280: like at 134.5 from the right, dislike 2.5
        // after it, then 8, ⋮ at 44.
        buttons: Some([134.5, 96.0, 44.0]),
        keep_room: true,
        quiet: Quiet::Secondary,
        menu_for_length: false,
    };
    /// Search results.
    pub const SEARCH: Self = Self {
        height: 80.0,
        gap: 0.0,
        art: 56.0,
        corner: 4,
        art_gap: 16.0,
        pad: 8.0,
        line: false,
        columns: false,
        under: Under::Kind,
        // Search's rows have no length column.
        length: false,
        text_gap: 4.0,
        hover: ROW_HOVER,
        album: false,
        buttons: None,
        keep_room: false,
        quiet: Quiet::Secondary,
        menu_for_length: false,
    };
    /// Search results narrowed to one kind: a hairline between rows.
    pub const SEARCH_ONLY: Self = Self {
        gap: 1.0,
        line: true,
        ..Self::SEARCH
    };
    /// Songs in columns that scroll sideways (Quick picks, "You might
    /// also like").
    pub const GRID: Self = Self {
        height: 48.0,
        gap: 16.0,
        art: 48.0,
        corner: 4,
        art_gap: 16.0,
        pad: 8.0,
        line: false,
        columns: false,
        under: Under::ArtistsAlbum,
        length: false,
        text_gap: 3.0,
        hover: ROW_HOVER,
        album: false,
        buttons: None,
        keep_room: false,
        quiet: Quiet::Secondary,
        menu_for_length: false,
    };
    /// Up next: 56 high and a hairline (57 apart), the artists and the
    /// length `#aaa`, ⋮ in the length's place under the pointer.
    pub const QUEUE: Self = Self {
        height: 56.0,
        gap: 1.0,
        art: 32.0,
        corner: 2,
        art_gap: 16.0,
        pad: 8.0,
        line: true,
        columns: false,
        under: Under::Artists,
        length: true,
        text_gap: 4.0,
        hover: ROW_HOVER,
        album: false,
        buttons: None,
        keep_room: false,
        quiet: Quiet::Dim,
        menu_for_length: true,
    };
    /// The songs on the right of search's top result card.
    pub const TOP_RESULT: Self = Self {
        height: 56.0,
        gap: 16.0,
        art: 56.0,
        corner: 4,
        art_gap: 16.0,
        pad: 0.0,
        line: false,
        columns: false,
        under: Under::KindLength,
        length: false,
        text_gap: 4.0,
        hover: ROW_HOVER,
        album: false,
        buttons: None,
        keep_room: false,
        quiet: Quiet::Secondary,
        menu_for_length: false,
    };

    /// Where the title's line and the line under it start, from the top:
    /// the two lines (and the gap between them) centred in the row.
    fn text_lines(&self, row: Rect) -> (f32, f32) {
        self.text_lines_sized(row, LINE, LINE)
    }

    /// As `text_lines`, for lines `title` and `under` high.
    fn text_lines_sized(&self, row: Rect, title: f32, under: f32) -> (f32, f32) {
        let top = row.center().y - (title + self.text_gap + under) / 2.0;
        (top, top + title + self.text_gap)
    }
}

/// The height of a line of 14 point text on YouTube Music (its line
/// height is 1.2).
const LINE: f32 = 16.8;

/// Paints one line of text in a line 1.2 times the font's size high (`LINE`
/// for 14) whose top is `top`, centred in it as a browser centres text in
/// its line.
fn line_at(
    ui: &egui::Ui,
    left: f32,
    top: f32,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
) {
    let line = font_line(&font);
    let galley = theme::fit(ui, text, font, color, width, 1);
    let at = pos2(left, top + (line - galley.size().y) / 2.0);
    ui.painter().galley(at, galley, color);
}

/// A line's height for `font`, as YouTube Music's (1.2 times the size).
fn font_line(font: &egui::FontId) -> f32 {
    font.size * 1.2
}

/// How long the pointer rests on a song before it is found ahead of time:
/// enough to tell a stop from a pass (resting counts only while the
/// pointer is still), short enough that a quick click finds it under way.
const WARM_AFTER: f32 = 0.15;

/// A song the pointer rests on (its row, its tile, or the Play button that
/// starts it) is found ahead of time, and its server gets it ready, so a
/// click starts it at once. Call while the pointer is on it. Rows scrolled
/// under a still pointer are only passing: resting counts from when this
/// song came under it.
pub fn warm_when_resting(app: &App, ui: &egui::Ui, video_id: &str, kind: &TrackKind) {
    let resting = app.resting_on(ui.ctx(), video_id);
    if resting >= WARM_AFTER {
        app.warm(video_id, kind);
    } else {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f32(
                WARM_AFTER - resting + 0.05,
            ));
    }
}

/// Draws `count` song rows in `style` from the cursor down, but only those
/// on screen (and one more at each end, so the keyboard can move on to
/// them); the rest is empty space of the same height. A list of thousands
/// of songs then costs no more each frame than a short one.
///
/// Each row must add exactly one widget of its own (`track_row_in` does):
/// the rows not drawn are counted as one each, so every row keeps the same
/// ID (its open menu, its keyboard focus) wherever the list is scrolled.
pub fn rows(
    ui: &mut egui::Ui,
    style: Row,
    count: usize,
    mut row: impl FnMut(&mut egui::Ui, usize),
) {
    let style = style.themed();
    let step = style.height + style.gap + ui.spacing().item_spacing.y;
    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    let index = |y: f32| (((y - top) / step).max(0.0) as usize).min(count);
    let first = index(clip.top()).saturating_sub(1);
    let last = (index(clip.bottom()) + 2).min(count);
    let (first, last) = (first.min(last), last);
    ui.add_space(first as f32 * step);
    ui.skip_ahead_auto_ids(first);
    for index in first..last {
        let across = ui.available_rect_before_wrap().x_range();
        row(ui, index);
        // A hairline between rows, in the row's last point (or its gap),
        // none under the last.
        if style.line && index + 1 < count {
            let y = ui.cursor().top() - ui.spacing().item_spacing.y - 0.5;
            ui.painter()
                .hline(across, y, egui::Stroke::new(1.0, PALETTE.outline));
        }
    }
    ui.add_space((count - last) as f32 * step);
    ui.skip_ahead_auto_ids(count - last);
}

/// One song in a list. `number` (on an album's page) is shown instead of
/// the cover; `playing` marks the song playing now.
pub fn track_row(
    app: &App,
    ui: &mut egui::Ui,
    style: Row,
    track: &Track,
    number: Option<usize>,
    playing: bool,
    on_click: impl FnOnce() -> Action,
) {
    track_row_in(
        app,
        ui,
        style,
        track,
        number,
        playing,
        Place::Page,
        on_click,
    );
}

/// Where a song's menu was opened, which decides what it offers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A row on the open page: on the account's own playlist, the song can
    /// be taken out of it.
    Page,
    /// A song in Up next (its entry), whose menu edits the queue.
    Queue(u64),
    /// The song playing, in the player bar or at the top of Up next.
    Playing,
}

/// A song row in Up next (`place` is its entry), whose menu edits the
/// queue; there the row can be dragged (its response says so; `None` while
/// it is out of sight).
#[allow(clippy::too_many_arguments)]
pub fn track_row_in(
    app: &App,
    ui: &mut egui::Ui,
    style: Row,
    track: &Track,
    number: Option<usize>,
    playing: bool,
    place: Place,
    on_click: impl FnOnce() -> Action,
) -> Option<egui::Response> {
    let style = style.themed();
    let queued = matches!(place, Place::Queue(_));
    let entry = match place {
        Place::Queue(entry) => Some(entry),
        _ => None,
    };
    // The playing song's menu does not edit the queue.
    let place = if playing && queued {
        Place::Playing
    } else {
        place
    };
    let width = ui.available_width();
    let (slot, placed) =
        ui.allocate_exact_size(vec2(width, style.height + style.gap), Sense::hover());
    let rect = Rect::from_min_size(slot.min, vec2(width, style.height));
    // A row just out of sight can still take the keyboard's focus, and is
    // then scrolled into view.
    let near = rect.expand2(vec2(0.0, style.height + style.gap));
    if !ui.is_rect_visible(near) {
        return None;
    }
    let id = match entry {
        // Up next's rows keep their menu, focus and drag by the song's own
        // entry: what stands above them (a radio's chips) can come later,
        // and would count every row's own number on by one.
        Some(entry) => ui.id().with(("queue-row", entry)),
        None => placed.id.with("row"),
    };
    // Up next's rows move when dragged: the open hand shows it (the
    // owner's choice over YouTube Music's move arrows), a closed one while
    // one is carried (`queue_panel::carry`).
    let sense = if queued {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, id, sense);
    if queued && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &track.title));
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if !ui.is_rect_visible(rect) {
        return Some(response);
    }
    // Shift+F10 opens the menu of the row the keyboard is on.
    if response.has_focus()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10))
    {
        egui::Popup::open_id(ui.ctx(), id.with("menu-popup"));
    }
    let hovered = ui.rect_contains_pointer(rect) || menu_open(ui, id.with("menu-popup"), &response);
    // The song playing is marked white@0.10 (a list's rows r 8); the row
    // under the pointer gets the list's own fill.
    // Premium: every row r 8, and the focused one lit and outlined.
    let premium = theme::premium();
    let radius = if theme::better_ytm() {
        6
    } else if theme::lucid() {
        12
    } else if style.album || premium || theme::dynamic() || theme::apple_refine() {
        8
    } else {
        0
    };
    let focused = premium && response.has_focus();
    if playing {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius), PALETTE.surface);
        if queued && theme::better_ytm() {
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, vec2(4., rect.height())),
                2,
                Color32::WHITE,
            );
        }
    } else if hovered || focused {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius), style.hover);
    }
    if focused {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(radius),
            egui::Stroke::new(1.0, PALETTE.accent()),
            egui::StrokeKind::Inside,
        );
    }
    // A song YouTube no longer offers is shown at 60%, without its cover,
    // and does not play.
    let playable = track.playable;
    // A liked song's filled thumb stays shown (below, by the row's kind).
    let liked = playable && shown_like(app, track, place) == crate::app::LikeState::Liked;
    let shown = if playable { 1.0 } else { 0.6 };
    let (title_color, line_color) = (
        PALETTE.text.gamma_multiply(shown),
        style.quiet.color().gamma_multiply(shown),
    );
    // From a window 1364 wide an album's or playlist's words are 16 (an
    // album's second line stays 14).
    // Every row's words are 16 from a window 1364 wide
    // (`--ytmusic-responsive-font-size`).
    let big = theme::text_size(ui) > 14.0;
    let size = if big { 16.0 } else { 14.0 };
    let under_size = if big && style.under != Under::ArtistsCount {
        16.0
    } else {
        14.0
    };
    if response.hovered() && playable {
        warm_when_resting(app, ui, &track.video_id, &track.kind);
    }

    let art = Rect::from_min_size(
        pos2(rect.left() + style.pad, rect.center().y - style.art / 2.0),
        Vec2::splat(style.art),
    );
    // YouTube Music's small play button: a 24 icon (its 32 spot centred).
    // The playing song: bars while it sounds (still, so a playing list
    // costs nothing), pause under the pointer, play while paused.
    let sounding = app.playback.state == crate::app::PlayState::Playing && !app.audio_status.paused;
    let mark = |ui: &egui::Ui| {
        if !sounding {
            theme::paint_icon(ui, Icon::Play, art, 24.0, PALETTE.text);
        } else if hovered {
            theme::paint_icon(ui, Icon::Pause, art, 24.0, PALETTE.text);
        } else {
            paint_bars(ui, art.center(), 1.0, PALETTE.text);
        }
    };
    match number {
        Some(_) if playing => mark(ui),
        Some(_) if hovered && playable => {
            theme::paint_icon(ui, Icon::Play, art, 24.0, PALETTE.text);
        }
        Some(number) => {
            ui.painter().text(
                art.center(),
                egui::Align2::CENTER_CENTER,
                number.to_string(),
                theme::medium(size),
                PALETTE.dim.gamma_multiply(shown),
            );
        }
        None if !playable => {}
        None => {
            let radius = CornerRadius::same(style.corner);
            cover_with(app, ui, art, track.thumbnail.as_ref(), radius);
            // What darkens the cover has the cover's corners as drawn.
            let radius = drawn_radius(art, radius);
            // YouTube Music's own look: darkened by black at 80%
            // (measured), with the play icon 24. The others keep the cover
            // as it is, with the mark on a small see-through black disc;
            // bars while the song sounds.
            if !theme::darkens_covers() && (playing || (hovered && playable)) {
                let across = (art.width() * 0.56).max(22.0);
                if playing && sounding && !hovered {
                    let disc = Color32::from_black_alpha((255.0 * DISC) as u8);
                    ui.painter().circle_filled(art.center(), across / 2.0, disc);
                    paint_bars(ui, art.center(), across / 34.0, Color32::WHITE);
                } else {
                    let icon = if playing && sounding {
                        Icon::Pause
                    } else {
                        Icon::Play
                    };
                    on_disc(ui, icon, art.center(), across, across * 0.64, (DISC, 1.0));
                }
            } else if playing || (hovered && playable) {
                ui.painter()
                    .rect_filled(art, radius, Color32::from_black_alpha(204));
                if playing {
                    mark(ui);
                } else {
                    theme::paint_icon(ui, Icon::Play, art, 24.0, PALETTE.text);
                }
            }
        }
    }

    // From the right: the menu button (when pointed at), then the length.
    let duration = track
        .duration_seconds
        .filter(|_| style.length)
        .map(|s| theme::clock(f64::from(s)))
        .unwrap_or_default();
    let mut right = rect.right() - style.pad;
    let menu = Rect::from_center_size(pos2(right - 12.0, rect.center().y), Vec2::splat(32.0));
    let mut clicked_menu = false;
    if let Some(places) = style.buttons {
        // Like, dislike and ⋮ under the pointer. An album's or playlist's
        // row shows its length in their place otherwise; an artist's top
        // songs keep their room, the length (when known) before it.
        if hovered {
            row_actions(app, ui, rect, id, track, place, places, &mut clicked_menu);
        }
        // A liked song keeps its filled thumb shown where like is, as
        // YouTube Music's; the words end before it.
        let like_at = rect.right() - places[0];
        let marked = liked && !hovered;
        if marked {
            let at = Rect::from_min_size(pos2(like_at, rect.center().y - 18.0), Vec2::splat(36.0));
            liked_mark(ui, id, at, 24.0);
        }
        if style.keep_room || hovered {
            right = like_at;
        }
        // An album's or playlist's rows have a tick box at their right end,
        // under the pointer, and on every row while some are ticked (the
        // length then makes way for it), as YouTube Music's.
        let tickable = !style.keep_room && place == Place::Page;
        let picking = tickable && !app.selected.is_empty();
        if tickable && (hovered || picking) {
            tick_box(app, ui, rect, id, track, &mut clicked_menu);
        }
        if !duration.is_empty() && (style.keep_room || !hovered) && !picking {
            let end = if style.keep_room { right - 16.0 } else { right };
            let galley =
                ui.painter()
                    .layout_no_wrap(duration.clone(), theme::regular(size), line_color);
            let at = pos2(
                end - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            right = at.x - 4.0;
            ui.painter().galley(at, galley, line_color);
        }
        if marked {
            right = right.min(like_at);
        }
        // Votes for a playlist's song, before like.
        if place == Place::Page {
            let end = pos2(like_at - 8.0, rect.center().y);
            let voted = super::sharing::votes(app, ui, track, id, (rect, end), hovered);
            right = right.min(voted.0);
            clicked_menu |= voted.1;
        }
    } else if style.menu_for_length {
        // Up next: the length at the right edge; under the pointer ⋮
        // (`#909090`) in its place, 16 after the words.
        if hovered {
            let more = Rect::from_min_size(
                pos2(right - 36.0, rect.center().y - 18.0),
                Vec2::splat(36.0),
            );
            let response = ui.interact(more, id.with("menu"), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "More actions")
            });
            // A hand over it, in place of the row's move arrows.
            theme::pointing(ui, &response);
            if response.hovered() {
                ui.painter()
                    .circle_filled(more.center(), 18.0, PALETTE.surface);
            }
            theme::paint_icon(ui, Icon::MoreVertical, more, 24.0, PALETTE.quiet);
            clicked_menu = response.clicked();
            theme::menu_popup(&response)
                .id(id.with("menu-popup"))
                .show(|ui| song_menu(app, ui, track, place));
            right = more.left();
        } else if !duration.is_empty() {
            let galley = ui
                .painter()
                .layout_no_wrap(duration, theme::regular(size), line_color);
            let at = pos2(
                right - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            // The words end 8 before it.
            right = at.x + 8.0;
            ui.painter().galley(at, galley, line_color);
        }
        // A liked song's filled thumb (YTFast's own: YouTube Music's Up
        // next shows none) before the length, or ⋮ under the pointer, in
        // the same place either way; the words end 8 before it.
        if liked {
            let edge = rect.right() - style.pad - 36.0;
            let at =
                Rect::from_min_size(pos2(edge - 24.0, rect.center().y - 10.0), Vec2::splat(20.0));
            liked_mark(ui, id, at, 20.0);
            right = right.min(at.left() + 8.0);
        }
    } else if !duration.is_empty() {
        let galley = ui
            .painter()
            .layout_no_wrap(duration, theme::regular(size), PALETTE.secondary);
        let at = pos2(
            right - 32.0 - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        );
        right = at.x;
        ui.painter().galley(at, galley, PALETTE.secondary);
    } else {
        right -= 32.0;
    }
    // Other lists (search, Quick picks): a liked song's filled thumb before
    // the length, or where ⋮ shows under the pointer.
    if liked && style.buttons.is_none() && !style.menu_for_length {
        let at = Rect::from_min_size(
            pos2(right - 24.0, rect.center().y - 10.0),
            Vec2::splat(20.0),
        );
        liked_mark(ui, id, at, 20.0);
        right = at.left();
    }
    if hovered && style.buttons.is_none() && !style.menu_for_length {
        let menu_response = ui.interact(menu, id.with("menu"), Sense::click());
        menu_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "More actions")
        });
        theme::pointing(ui, &menu_response);
        if menu_response.hovered() {
            ui.painter()
                .circle_filled(menu.center(), 16.0, PALETTE.surface);
        }
        // Grey, as YouTube Music's rows draw it (`--ytmusic-menu-renderer-overflow-button-color`).
        theme::paint_icon(ui, Icon::MoreVertical, menu, 18.0, PALETTE.dim);
        clicked_menu = menu_response.clicked();
        theme::menu_popup(&menu_response)
            .id(id.with("menu-popup"))
            .show(|ui| song_menu(app, ui, track, place));
    }

    // A chart's place: 4 after the cover, a 52 column (the number in its
    // last 24, 14/500 white, 16 from a window 1364 wide), then 16.
    let mut text_left = art.right() + style.art_gap;
    if let Some(rank) = track.rank() {
        let column = Rect::from_min_size(
            pos2(art.right() + 4.0, rect.center().y - 8.4),
            vec2(52.0, 16.8),
        );
        ui.painter().text(
            pos2(column.right() - 12.0, column.center().y),
            egui::Align2::CENTER_CENTER,
            rank,
            theme::medium(size),
            PALETTE.text,
        );
        text_left = column.right() + 16.0;
    }
    let text_right = right - 16.0;
    let space = (text_right - text_left).max(0.0);
    let title_font = theme::medium(size);
    let line = theme::regular(under_size);
    let single = rect.center().y - font_line(&title_font) / 2.0;
    if style.columns && space > 420.0 {
        // YouTube Music's flex columns: the title 6 parts of 15, then the
        // artist, the plays (when said) and the album sharing the other 9,
        // 16 before each.
        let title_width = space * 6.0 / 15.0;
        // An explicit song's "E" at the end of its title's column.
        let badge = if app.explicit(track) { 32.0 } else { 0.0 };
        line_at(
            ui,
            text_left,
            single,
            &track.title,
            title_font,
            title_color,
            title_width - badge,
        );
        if badge > 0.0 {
            explicit_badge(
                ui,
                pos2(text_left + title_width - 16.0, rect.center().y - 8.0),
            );
        }
        let others: Vec<&str> = [
            Some(track.artists.as_str()),
            track.count(),
            Some(track.album.as_deref().unwrap_or_default()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let each = space * 9.0 / 15.0 / others.len() as f32 - 16.0;
        for (index, text) in others.into_iter().enumerate() {
            let x = text_left + title_width + 16.0 + index as f32 * (each + 16.0);
            line_at(ui, x, single, text, line.clone(), line_color, each);
        }
    } else {
        let mut under = described(track, style.under);
        // Up next's rows of Radar's station say why each song plays.
        if style.under == Under::Artists
            && matches!(place, Place::Queue(_) | Place::Playing)
            && let Some(why) = app.radar_why(track)
        {
            if !under.is_empty() {
                under.push_str(" \u{2022} ");
            }
            under.push_str(why);
        }
        if under.is_empty() {
            let badge = if app.explicit(track) && space >= 20.0 {
                explicit_badge(ui, pos2(text_left, rect.center().y - 8.0));
                20.0
            } else {
                0.0
            };
            line_at(
                ui,
                text_left + badge,
                single,
                &track.title,
                title_font,
                title_color,
                space - badge,
            );
        } else {
            let (title_top, under_top) =
                style.text_lines_sized(rect, font_line(&title_font), font_line(&line));
            line_at(
                ui,
                text_left,
                title_top,
                &track.title,
                title_font,
                title_color,
                space,
            );
            // Who added it to a playlist made by several people, first.
            let height = font_line(&line);
            let by = if style.album && place == Place::Page {
                let at = pos2(text_left, under_top + height / 2.0);
                let by = super::sharing::added_by(app, ui, track, id, at);
                clicked_menu |= by.1;
                by.0
            } else {
                0.0
            };
            let (text_left, space) = (text_left + by, (space - by).max(0.0));
            // An explicit song's "E" (16, then 4) before the line under.
            let badge = if app.explicit(track) { 20.0 } else { 0.0 };
            if badge > 0.0 {
                explicit_badge(ui, pos2(text_left, under_top + (height - 16.0) / 2.0));
            }
            line_at(
                ui,
                text_left + badge,
                under_top,
                &under,
                line,
                line_color,
                space - badge,
            );
        }
    }
    if response.clicked() && !clicked_menu {
        app.act(on_click());
    }
    theme::context_menu(&response).show(|ui| song_menu(app, ui, track, place));
    Some(response)
}

/// A row's tick box (YouTube Music's, 24, 18 from the row's right end): an
/// outline `#aaa`; white with a black tick once ticked. Ticked songs bring
/// up the bar of what can be done with them (`selection_bar`).
fn tick_box(app: &App, ui: &egui::Ui, rect: Rect, id: egui::Id, track: &Track, clicked: &mut bool) {
    let ticked = app
        .selected
        .iter()
        .any(|t| t.video_id == track.video_id && t.set_video_id == track.set_video_id);
    let spot = Rect::from_min_size(
        pos2(rect.right() - 42.0, rect.center().y - 12.0),
        Vec2::splat(24.0),
    );
    let response = ui.interact(spot, id.with("tick"), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            true,
            ticked,
            format!("Tick {}", track.title),
        )
    });
    let square = Rect::from_center_size(spot.center(), Vec2::splat(18.0));
    if theme::dynamic() {
        super::dynamic::tick_box_look(ui, square, ticked);
    } else if ticked {
        ui.painter()
            .rect_filled(square, CornerRadius::same(2), PALETTE.text);
        theme::paint_icon(ui, Icon::Check, square, 16.0, PALETTE.ink);
    } else {
        ui.painter().rect_stroke(
            square,
            CornerRadius::same(2),
            egui::Stroke::new(2.0, PALETTE.dim),
            egui::StrokeKind::Inside,
        );
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        app.act(Action::ToggleSelected(track.clone()));
        *clicked = true;
    }
}

/// YouTube's "E" for explicit: 16 across, white@0.70, `at` its top left.
pub(super) fn explicit_badge(ui: &egui::Ui, at: egui::Pos2) {
    let spot = Rect::from_min_size(at, Vec2::splat(16.0));
    theme::paint_icon(ui, Icon::Explicit, spot, 16.0, PALETTE.secondary);
}

/// One line of words with YouTube's "E" before them, the two together
/// centred on `middle`.
pub(super) fn marked_line(
    ui: &egui::Ui,
    middle: Pos2,
    words: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    let left = middle.x - (20.0 + words.size().x) / 2.0;
    explicit_badge(ui, pos2(left, middle.y - 8.0));
    let at = pos2(left + 20.0, middle.y - words.size().y / 2.0);
    ui.painter().galley(at, words, color);
}

/// Three still bars, as YouTube Music's equaliser marks the playing song
/// (3 wide, 2 apart, times `scale`).
fn paint_bars(ui: &egui::Ui, centre: egui::Pos2, scale: f32, color: Color32) {
    for (index, height) in [10.0_f32, 16.0, 7.0].into_iter().enumerate() {
        let x = centre.x + (-6.5 + index as f32 * 5.0) * scale;
        let foot = centre.y + 8.0 * scale;
        let bar = Rect::from_min_max(pos2(x, foot - height * scale), pos2(x + 3.0 * scale, foot));
        ui.painter().rect_filled(bar, 0.0, color);
    }
}

/// How strong the black disc over a cover is while the pointer is not on
/// it (YouTube Music's play button's).
const DISC: f32 = 0.6;

/// `icon`, white, on a see-through black disc `across` wide over a cover, as
/// YouTube Music's play button: it can be read on any cover, so nothing need
/// darken the cover itself. `strength`: the disc's, and the icon's. (White
/// discs with dark marks, in 1.20.0, "looks horrible" to the owner.)
pub(super) fn on_disc(
    ui: &egui::Ui,
    icon: Icon,
    centre: Pos2,
    across: f32,
    size: f32,
    (disc, mark): (f32, f32),
) {
    if mark <= 0.0 {
        return;
    }
    ui.painter().circle_filled(
        centre,
        across / 2.0,
        Color32::from_black_alpha((255.0 * disc.min(1.0)) as u8),
    );
    let spot = Rect::from_center_size(centre, Vec2::splat(across));
    theme::paint_icon(
        ui,
        icon,
        spot,
        size,
        Color32::from_white_alpha((255.0 * mark.min(1.0)) as u8),
    );
}

/// Whether a menu of the card or row `response` is open: its ⋮'s (`id`), or
/// the one a right-click opens. What shows only under the pointer (the ⋮
/// itself) must stay drawn meanwhile: egui drops a menu whose button is not
/// drawn.
pub fn menu_open(ui: &egui::Ui, id: egui::Id, response: &egui::Response) -> bool {
    egui::Popup::is_id_open(ui.ctx(), id)
        || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(response))
}

/// Like, dislike and ⋮ on a row under the pointer, their left edges
/// What a song's row shows of the account's like: as known
/// ([`App::known_like`]: chosen in this run, else as YouTube said); when
/// not known, every song on Liked Music's own page is liked.
fn shown_like(app: &App, track: &Track, place: Place) -> crate::app::LikeState {
    use crate::app::LikeState;
    app.known_like(track).unwrap_or(
        if place == Place::Page && app.route == crate::backend::Route::Liked {
            LikeState::Liked
        } else {
            LikeState::Neutral
        },
    )
}

/// A liked song's filled thumb `size` big in `at`, kept shown in its row
/// (`#f1f1f1`, as the like button's), named for screen readers.
fn liked_mark(ui: &egui::Ui, id: egui::Id, at: Rect, size: f32) {
    let response = ui.interact(at, id.with("liked"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Liked"));
    theme::paint_icon(ui, Icon::ThumbsUpFilled, at, size, PALETTE.button);
}

/// `places` from the row's right (`Row::buttons`), 36 each, their icons 24
/// `#f1f1f1`. A greyed-out song has only ⋮.
#[allow(clippy::too_many_arguments)]
fn row_actions(
    app: &App,
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    track: &Track,
    place: Place,
    places: [f32; 3],
    clicked_menu: &mut bool,
) {
    use crate::app::LikeState;
    let soft = PALETTE.button;
    let spot = |from_right: f32| {
        Rect::from_min_size(
            pos2(rect.right() - from_right, rect.center().y - 18.0),
            Vec2::splat(36.0),
        )
    };
    let button = |ui: &mut egui::Ui, at: Rect, icon: Icon, name: &str| {
        let response = ui.interact(at, id.with(name), Sense::click());
        theme::pointing(ui, &response);
        if response.hovered() {
            ui.painter()
                .circle_filled(at.center(), 18.0, PALETTE.surface_hover);
        }
        theme::paint_icon(ui, icon, at, 24.0, soft);
        response
    };
    let state = shown_like(app, track, place);
    let liked = state == LikeState::Liked;
    let disliked = state == LikeState::Disliked;
    let up = if liked {
        Icon::ThumbsUpFilled
    } else {
        Icon::ThumbsUp
    };
    let more_at = spot(places[2]);
    if !track.playable {
        let more = button(ui, more_at, Icon::MoreVertical, "menu");
        more.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "More actions")
        });
        *clicked_menu |= more.clicked();
        theme::menu_popup(&more)
            .id(id.with("menu-popup"))
            .show(|ui| song_menu(app, ui, track, place));
        return;
    }
    let like = button(ui, spot(places[0]), up, "like");
    like.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, liked, "Like"));
    if like.clicked() {
        *clicked_menu = true;
        let next = if liked {
            LikeState::Neutral
        } else {
            LikeState::Liked
        };
        app.act(Action::Rate(track.video_id.clone(), next));
    }
    let down = if disliked {
        Icon::ThumbsDownFilled
    } else {
        Icon::ThumbsDown
    };
    let dislike = button(ui, spot(places[1]), down, "dislike");
    dislike.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, disliked, "Dislike")
    });
    if dislike.clicked() {
        *clicked_menu = true;
        let next = if disliked {
            LikeState::Neutral
        } else {
            LikeState::Disliked
        };
        app.act(Action::Rate(track.video_id.clone(), next));
    }
    let more = button(ui, more_at, Icon::MoreVertical, "menu");
    more.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "More actions"));
    if more.clicked() {
        *clicked_menu = true;
    }
    theme::menu_popup(&more)
        .id(id.with("menu-popup"))
        .show(|ui| song_menu(app, ui, track, place));
}

/// The line under a song's title: "Artist", "Artist • Album",
/// "Song • Artist" or "Song • 3:37".
fn described(track: &Track, under: Under) -> String {
    let kind = match (under, &track.kind) {
        (Under::Kind | Under::KindLength, TrackKind::Song) => "Song",
        (Under::Kind | Under::KindLength, TrackKind::MusicVideo) => "Video",
        _ => "",
    };
    let parts = match under {
        Under::Artists => [String::new(), track.artists.clone(), String::new()],
        // The album, else (a chart's songs) the views.
        Under::ArtistsAlbum => [
            String::new(),
            track.artists.clone(),
            track
                .album
                .clone()
                .or(track.count().map(str::to_string))
                .unwrap_or_default(),
        ],
        Under::Kind => [
            kind.to_string(),
            track.artists.clone(),
            track.count().unwrap_or_default().to_string(),
        ],
        Under::KindLength => [
            kind.to_string(),
            track
                .duration_seconds
                .map(|s| theme::clock(f64::from(s)))
                .unwrap_or_default(),
            track.count().unwrap_or_default().to_string(),
        ],
        Under::ArtistsCount => [
            String::new(),
            track.artists.clone(),
            track.count().unwrap_or_default().to_string(),
        ],
    };
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{2022} ")
}

/// What a right-click on a song (or its ⋮ button) offers, in YouTube
/// Music's words and order (read on the owner's account, 31 October
/// 2026): Play next, Add to queue, Start mix, Save to library, Add to
/// liked songs, Save to playlist, Remove from queue (or playlist), Go to
/// album, Go to artist, View song credits, Share, Remove from history,
/// Pin to Listen again, Not interested, Don't recommend artist, Dismiss
/// queue. (Download and Report are left out.) YouTube Music puts Start mix
/// first; the owner wanted Play next there, and Start mix, which replaces
/// the queue, below the queue's items. The entries that need YouTube's own
/// tokens show where the row brought them ([`App::menu_for`]).
pub fn song_menu(app: &App, ui: &mut egui::Ui, track: &Track, place: Place) {
    song_items(app, track, place).show(app, ui, Kind::Song);
}

/// What a song's menu offers ([`song_menu`]).
fn song_items(app: &App, track: &Track, place: Place) -> Items<'static> {
    let mut items = Items::default();
    let menu = app.menu_for(track);
    // A song YouTube no longer offers can only be taken out of a playlist
    // (and unliked, or added elsewhere).
    match place {
        Place::Queue(id) => {
            // (Moved elsewhere by dragging its row, as on YouTube Music.)
            items.act(
                Entry::PlayNext,
                Icon::PlayNext,
                "Play next",
                Action::MoveNextInQueue(id),
            );
        }
        Place::Page | Place::Playing if track.playable => {
            items.act(
                Entry::PlayNext,
                Icon::PlayNext,
                "Play next",
                Action::PlayNext(track.clone()),
            );
            items.act(
                Entry::AddToQueue,
                Icon::AddToQueue,
                "Add to queue",
                Action::AddToQueue(track.clone()),
            );
        }
        Place::Page | Place::Playing => {}
    }
    if track.playable {
        let mix = Target::Watch {
            video_id: Some(track.video_id.clone()),
            playlist_id: None,
        };
        items.act(
            Entry::StartMix,
            Icon::Mix,
            "Start mix",
            Action::Play(mix, Some(track.clone())),
        );
    }
    if let Some(library) = menu.and_then(|m| m.library.as_ref()) {
        let saved = app
            .songs_saved
            .get(&track.video_id)
            .copied()
            .unwrap_or(library.on);
        let (icon, words) = if saved {
            (Icon::SavedToLibrary, "Remove from library")
        } else {
            (Icon::Library, "Save to library")
        };
        items.act(
            Entry::SaveToLibrary,
            icon,
            words,
            Action::SaveSong {
                video_id: track.video_id.clone(),
                token: library.token(!saved).to_string(),
                save: !saved,
            },
        );
    }
    let liked = shown_like(app, track, place) == crate::app::LikeState::Liked;
    if liked {
        items.act(
            Entry::Like,
            Icon::ThumbsUpFilled,
            "Remove from liked songs",
            Action::Rate(track.video_id.clone(), crate::app::LikeState::Neutral),
        );
    } else {
        items.act(
            Entry::Like,
            Icon::ThumbsUp,
            "Add to liked songs",
            Action::Rate(track.video_id.clone(), crate::app::LikeState::Liked),
        );
    }
    items.act(
        Entry::SaveToPlaylist,
        Icon::SaveToPlaylist,
        "Save to playlist",
        Action::OpenDialog(crate::app::Dialog::SaveToPlaylist {
            video_ids: vec![track.video_id.clone()],
            source: None,
        }),
    );
    if let Place::Queue(id) = place {
        items.act(
            Entry::RemoveFromQueue,
            Icon::RemoveFromQueue,
            "Remove from queue",
            Action::RemoveFromQueue(id),
        );
    }
    // Only from the playlist's own page: the playing song may have come
    // from anywhere.
    if place == Place::Page
        && let Some(set_video_id) = &track.set_video_id
        && let Some(playlist_id) = app.takes_out(track)
    {
        items.act(
            Entry::RemoveFromPlaylist,
            Icon::RemoveFromPlaylist,
            "Remove from playlist",
            Action::RemoveFromPlaylist {
                playlist_id,
                songs: vec![(track.video_id.clone(), set_video_id.clone())],
            },
        );
    }
    if let Some(album) = &track.album_id {
        items.act(
            Entry::GoToAlbum,
            Icon::Album,
            "Go to album",
            Action::Navigate(crate::backend::Route::browse(album.clone(), None)),
        );
    }
    if let Some(artist) = &track.artist_id {
        items.act(
            Entry::GoToArtist,
            Icon::Artist,
            "Go to artist",
            Action::Navigate(crate::backend::Route::browse(artist.clone(), None)),
        );
    }
    if let Some(page) = menu.and_then(|m| m.credits.clone()) {
        items.act(
            Entry::Credits,
            Icon::Credits,
            "View song credits",
            Action::ShowCredits(page),
        );
    }
    items.share(format!(
        "https://music.youtube.com/watch?v={}",
        track.video_id
    ));
    // On History's own page: out of the account's history.
    if place == Place::Page
        && app.route == crate::backend::Route::History
        && let Some(forget) = menu.and_then(|m| m.forget.as_ref())
    {
        items.act(
            Entry::RemoveFromHistory,
            Icon::RemoveFromHistory,
            "Remove from history",
            Action::Hide {
                key: track.video_id.clone(),
                token: forget.token.clone(),
                said: forget
                    .said
                    .clone()
                    .unwrap_or_else(|| "Removed from history".into()),
            },
        );
    }
    if let Some(pin) = menu.and_then(|m| m.pin.as_ref()) {
        pin_item(app, &mut items, &track.video_id, pin);
    }
    if place == Place::Page {
        let unwanted = on_radar(app).then(|| ytfast_core::radar::Unwanted::Song(track.clone()));
        dont_suggest(app, &mut items, track.video_id.clone(), menu, unwanted);
    }
    if let Place::Queue(_) = place {
        items.act(
            Entry::DismissQueue,
            Icon::DismissQueue,
            "Dismiss queue",
            Action::DismissQueue,
        );
    }
    items
}

/// "Pin to Listen again", or "Unpin from Listen again" for what is pinned
/// (as chosen in this run, else as its menu said); `key` is what it is.
pub fn pin_item(app: &App, items: &mut Items<'_>, key: &str, pin: &ytfast_core::read::Toggle) {
    let pinned = app.pinned.get(key).copied().unwrap_or(pin.on);
    let (icon, words) = if pinned {
        (Icon::Unpin, "Unpin from Listen again")
    } else {
        (Icon::Pin, "Pin to Listen again")
    };
    items.act(
        Entry::Pin,
        icon,
        words,
        Action::Pin {
            key: key.to_string(),
            token: pin.token(!pinned).to_string(),
            pin: !pinned,
        },
    );
}

/// "Not interested" and "Don't recommend artist": on Radar's page,
/// Radar's own (`unwanted`: what it never suggests again); elsewhere
/// YouTube's, by the tokens its menu carries (Home's), which take `key`
/// off the page.
fn dont_suggest(
    app: &App,
    items: &mut Items<'_>,
    key: String,
    menu: Option<&ytfast_core::read::Menu>,
    unwanted: Option<ytfast_core::radar::Unwanted>,
) {
    if on_radar(app) {
        if let Some(what) = unwanted {
            items.act(
                Entry::NotInterested,
                Icon::NotInterested,
                "Not interested",
                Action::NotInterested(what),
            );
        }
        return;
    }
    let hide = |feedback: &ytfast_core::read::Feedback, said: &str| Action::Hide {
        key: key.clone(),
        token: feedback.token.clone(),
        said: feedback.said.clone().unwrap_or_else(|| said.to_string()),
    };
    if let Some(feedback) = menu.and_then(|m| m.not_interested.as_ref()) {
        items.act(
            Entry::NotInterested,
            Icon::NotInterested,
            "Not interested",
            hide(feedback, "Removed from your suggestions"),
        );
    }
    if let Some(feedback) = menu.and_then(|m| m.not_artist.as_ref()) {
        items.act(
            Entry::NotArtist,
            Icon::NotRecommended,
            "Don't recommend artist",
            hide(feedback, "This artist won't be recommended"),
        );
    }
}

/// The Radar page is showing (not the player page over it).
fn on_radar(app: &App) -> bool {
    app.route == crate::backend::Route::Radar && !app.now_playing
}

/// A card, as YouTube Music's (`ytmusic-two-row-item-renderer`): a cover
/// `size` across (corners 8, or round for an artist), 16 under it the
/// title (14/500, up to 2 lines), 3 under that the subtitle (14/400
/// white@0.70, up to 2 lines); as tall as its words. Under the pointer the
/// cover darkens at its top (black 50% to clear at a third of the way
/// down), a round play button (40, black 60%) shows 32 in from its right
/// and bottom, and a ⋮ button (36) 4 from its right and 8 from its top;
/// they fade in over 0.2 s. Clicking opens it; the play button plays it.
/// Whether the queue plays from this card's album or playlist.
fn plays_from(app: &App, card: &Card) -> bool {
    let Some(Target::Watch {
        playlist_id: Some(list),
        ..
    }) = &card.play
    else {
        return false;
    };
    let bare = |id: &str| id.strip_prefix("VL").unwrap_or(id).to_string();
    app.playback.entry.is_some() && app.queue.source.as_deref().map(bare) == Some(bare(list))
}

/// How a card's cover lifts toward the pointer where the look moves: it
/// grows by this share of its size, on a spring with a little life.
const LIFT_BY: f32 = 0.045;
const LIFT: crate::motion::Spring = crate::motion::Spring {
    response: 0.3,
    damping: 0.72,
};

/// A card: its picture `size` across, its words 14 (16 from a window 1364
/// wide, [`theme::responsive`]).
pub fn card(app: &App, ui: &mut egui::Ui, card: &Card, size: f32) {
    card_with_text(app, ui, card, size, theme::text_size(ui));
}

/// [`card`] with words `text` big (the Library's grid keeps 14).
pub fn card_with_text(app: &App, ui: &mut egui::Ui, card: &Card, size: f32, text: f32) {
    let center = card.round;
    // A video's card is as tall and 16:9 wide.
    let height = size;
    let size = if card.look.wide {
        size * 16.0 / 9.0
    } else {
        size
    };
    let title = theme::fit(ui, &card.title, theme::medium(text), PALETTE.text, size, 2);
    // A pinned card's pin (12, then 4) and an explicit card's "E" (16,
    // then 4) begin its subtitle's first line. Pinned as chosen in this
    // run, else as YouTube said.
    let pinned = crate::app::card_key(card)
        .and_then(|key| app.pinned.get(&key).copied())
        .unwrap_or(card.look.pinned);
    let pin = if pinned { 16.0 } else { 0.0 };
    let badge = pin + if card.look.explicit { 20.0 } else { 0.0 };
    let subtitle = (!card.subtitle.is_empty()).then(|| {
        theme::fit_indented(
            ui,
            &card.subtitle,
            theme::regular(text),
            PALETTE.secondary,
            size,
            2,
            badge,
        )
    });
    let words = 16.0 + title.size().y + subtitle.as_ref().map_or(0.0, |s| 3.0 + s.size().y);
    let (rect, response) = ui.allocate_exact_size(vec2(size, height + words), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &card.title));
    let art = Rect::from_min_size(rect.min, vec2(size, height));
    let radius = if card.round {
        CornerRadius::same(255)
    } else if theme::dynamic() {
        CornerRadius::same(crate::dynamic::RADIUS_ART_LG)
    } else if theme::apple_refine() {
        CornerRadius::same(crate::better_lyrics::REFINE_CARD)
    } else {
        CornerRadius::same(8)
    };
    // Hovered by where the pointer is, not by which widget is on top: the
    // buttons over the cover must not make the card think the pointer
    // left (that made it flicker).
    let pointed = ui.rect_contains_pointer(rect);
    // Its menu open, the card stays as it is under the pointer: the menu is
    // a layer of its own, so the pointer in it has left the card, and a ⋮
    // no longer drawn takes its menu with it.
    let menu_id = response.id.with("menu-popup");
    let hovered = pointed || menu_open(ui, menu_id, &response);
    // Where the look moves, the cover lifts toward the pointer (a little
    // larger) and gives under a press: paint only, the card and what is on
    // it take the pointer where they always are.
    let lift = if crate::motion::on() {
        let to = if response.is_pointer_button_down_on() {
            -0.5
        } else if hovered {
            1.0
        } else {
            0.0
        };
        crate::motion::spring(ui.ctx(), response.id.with("lift"), to, LIFT)
    } else {
        0.0
    };
    if lift == 0.0 {
        cover_filled(app, ui, art, card.thumbnail.as_ref(), radius);
    } else {
        let lifted = crate::motion::scaled(art, 1.0 + LIFT_BY * lift);
        // The few points it grows past its place are not cut off by the
        // shelf it is in.
        let clip = ui.clip_rect();
        ui.set_clip_rect(clip.expand(size * LIFT_BY));
        cover_filled(app, ui, lifted, card.thumbnail.as_ref(), radius);
        ui.set_clip_rect(clip);
    }
    if pointed
        && let Some(Target::Watch {
            video_id: Some(song),
            ..
        }) = &card.play
    {
        warm_when_resting(app, ui, song, &card.look.kind);
    }
    let lit = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.2);
    // The album or playlist playing keeps its gradient and button without
    // the pointer (YouTube Music's play button in a state other than
    // "default").
    let current = plays_from(app, card);
    let shade = if current { 1.0 } else { lit };
    let mut pressed = false;
    if shade > 0.0 && !card.round && theme::darkens_covers() {
        // The gradient over the cover's top third.
        let mut mesh = egui::Mesh::default();
        let top = Rect::from_min_size(art.min, vec2(art.width(), art.height() / 3.0));
        let dark = Color32::from_black_alpha((128.0 * shade) as u8);
        mesh.colored_vertex(top.left_top(), dark);
        mesh.colored_vertex(top.right_top(), dark);
        mesh.colored_vertex(top.right_bottom(), Color32::TRANSPARENT);
        mesh.colored_vertex(top.left_bottom(), Color32::TRANSPARENT);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    }
    if lit > 0.0 && !card.round {
        // ⋮, which opens the card's menu.
        let dots = Rect::from_min_size(
            pos2(art.right() - 4.0 - 36.0, art.top() + 8.0),
            Vec2::splat(36.0),
        );
        let more = ui.interact(dots, response.id.with("more"), Sense::click());
        more.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "More actions")
        });
        if theme::darkens_covers() {
            if more.hovered() {
                ui.painter().circle_filled(
                    dots.center(),
                    18.0,
                    Color32::from_white_alpha((26.0 * lit) as u8),
                );
            }
            theme::paint_icon(
                ui,
                Icon::MoreVertical,
                dots,
                24.0,
                Color32::from_white_alpha((255.0 * lit) as u8),
            );
        } else {
            let disc = lit * if more.hovered() { 0.85 } else { DISC };
            let strength = (disc, lit);
            on_disc(ui, Icon::MoreVertical, dots.center(), 32.0, 20.0, strength);
        }
        pressed |= more.clicked();
        theme::menu_popup(&more)
            .id(menu_id)
            .show(|ui| card_menu(app, ui, card));
    }
    // A song's or a video's card: a play icon 48 in the middle, without a
    // disc, shown also without the pointer, as YouTube Music says
    // (`play_centered`; measured signed in, 8 November 2026). Premium, a
    // look of YTFast's own, keeps its button at the corner, and so do
    // Dynamic Background and Glassy Blur (the theme's "Big Persistent Play
    // Button To Small": 40, 12 from the corner, shown under the pointer).
    let always = card.look.play_centered && !theme::premium() && !theme::dynamic();
    let centered = card.look.wide || always;
    let shown = if always { 1.0 } else { lit };
    if centered && shown > 0.0 && card.play.is_some() && !card.round {
        let button = Rect::from_center_size(art.center(), Vec2::splat(48.0));
        let play = ui.interact(button, response.id.with("play"), Sense::click());
        play.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("Play {}", card.title),
            )
        });
        if theme::darkens_covers() {
            theme::paint_icon(
                ui,
                Icon::Play,
                button,
                48.0,
                Color32::from_white_alpha((255.0 * shown) as u8),
            );
        } else {
            // On a disc under the pointer; where it always shows, the bare
            // arrow until then.
            if shown > lit {
                let bare = 255.0 * (shown - lit);
                theme::paint_icon(
                    ui,
                    Icon::Play,
                    button,
                    48.0,
                    Color32::from_white_alpha(bare as u8),
                );
            }
            let disc = lit * if play.hovered() { 0.85 } else { DISC };
            on_disc(ui, Icon::Play, button.center(), 52.0, 32.0, (disc, lit));
        }
        if play.clicked()
            && let Some(target) = card.play.clone()
        {
            pressed = true;
            app.act(Action::Play(target, card.song()));
        }
    } else if !centered && shade > 0.0 && card.play.is_some() && !card.round {
        let button =
            Rect::from_center_size(art.right_bottom() - vec2(32.0, 32.0), Vec2::splat(40.0));
        let play = ui.interact(button, response.id.with("play"), Sense::click());
        // Playing: a speaker, and Pause under the pointer; paused: Play.
        let sounding = current
            && matches!(
                app.playback.state,
                PlayState::Playing | PlayState::Preparing
            )
            && !app.audio_status.paused;
        let pointed = ui.rect_contains_pointer(button);
        let (icon, name) = match (sounding, pointed) {
            (true, true) => (Icon::Pause, "Pause"),
            (true, false) => (Icon::Volume, "Pause"),
            (false, _) => (Icon::Play, "Play"),
        };
        play.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("{name} {}", card.title),
            )
        });
        // Under the pointer it turns solid and grows 1.2 times.
        let on = ui
            .ctx()
            .animate_bool_with_time(play.id.with("on"), pointed, 0.2);
        let grown = 1.0 + 0.2 * on;
        if theme::darkens_covers() {
            let alpha = (153.0 + 102.0 * on) * shade;
            ui.painter().circle_filled(
                button.center(),
                20.0 * grown,
                Color32::from_black_alpha(alpha as u8),
            );
            theme::paint_icon(
                ui,
                icon,
                button,
                24.0 * grown,
                Color32::from_white_alpha((255.0 * shade) as u8),
            );
        } else {
            let strength = (shade * (DISC + (1.0 - DISC) * on), shade);
            let across = 40.0 * grown;
            on_disc(ui, icon, button.center(), across, 24.0 * grown, strength);
        }
        if play.clicked() {
            pressed = true;
            if current {
                app.act(Action::TogglePause);
            } else if let Some(target) = card.play.clone() {
                app.act(Action::Play(target, card.song()));
            }
        }
    }

    let place = |galley: &egui::Galley, top: f32| {
        let x = if center {
            rect.center().x - galley.size().x / 2.0
        } else {
            rect.left()
        };
        pos2(x, top)
    };
    let mut top = art.bottom() + 16.0;
    let title_at = place(&title, top);
    // (Wide cards' words are as wide as their picture.)
    let title_rect = Rect::from_min_size(title_at, title.size());
    top += title.size().y + 3.0;
    ui.painter().galley(title_at, title, PALETTE.text);
    // The title is a link: underlined under the pointer.
    if ui.rect_contains_pointer(title_rect) {
        ui.painter().hline(
            title_rect.x_range(),
            title_rect.bottom() - 1.0,
            egui::Stroke::new(1.0, PALETTE.text),
        );
    }
    if let Some(subtitle) = subtitle {
        let at = place(&subtitle, top);
        // Centred on the first line (1.2 times the words' size).
        let line = text * 1.2;
        if pinned {
            // The filled pin, white@0.7 (YouTube's KEEP badge).
            let spot =
                Rect::from_min_size(pos2(at.x, at.y + (line - 12.0) / 2.0), Vec2::splat(12.0));
            theme::paint_icon(ui, Icon::PinFilled, spot, 12.0, PALETTE.secondary);
        }
        if card.look.explicit {
            explicit_badge(ui, pos2(at.x + pin, at.y + (line - 16.0) / 2.0));
        }
        ui.painter().galley(at, subtitle, PALETTE.secondary);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::context_menu(&response).show(|ui| card_menu(app, ui, card));
    if !pressed
        && response.clicked()
        && let Some(target) = card.open.clone().or_else(|| card.play.clone())
    {
        app.act(Action::Open(target, card.song()));
    }
}

/// What a right-click on a card (or its ⋮) offers, in YouTube Music's
/// words and order (read on the owner's account, 31 October 2026). A
/// song's card: a song's menu. An album: Shuffle play, Start mix, Play
/// next, Add to queue, Save album to library, Save to playlist, Go to
/// artist, Share, Pin to Listen again, Not interested, Don't recommend
/// artist. A playlist: the same, with Edit playlist and Delete playlist on
/// the account's own (which are not saved to the library). An artist:
/// Shuffle play, Start mix, Subscribe, Share, Pin to Listen again.
pub fn card_menu(app: &App, ui: &mut egui::Ui, card: &Card) {
    // As chosen in this run; else what the Library shows is saved.
    let in_library = matches!(
        app.route,
        crate::backend::Route::Library | crate::backend::Route::LibraryAlbums
    );
    card_menu_with(app, ui, card, in_library);
}

/// A card's menu where every card is in the library (the menu on the
/// left's playlists).
pub fn card_menu_in_library(app: &App, ui: &mut egui::Ui, card: &Card) {
    card_menu_with(app, ui, card, true);
}

/// A card's menu; `in_library` says whether a card not changed in this
/// run is in the library.
fn card_menu_with(app: &App, ui: &mut egui::Ui, card: &Card, in_library: bool) {
    if matches!(
        card.open,
        Some(Target::Watch {
            video_id: Some(_),
            ..
        })
    ) && let Some(song) = card.song()
    {
        song_menu(app, ui, &song, Place::Page);
        return;
    }
    use crate::app::QueueMode;
    let mut items = Items::default();
    let menu = card.menu.as_deref();
    let key = crate::app::card_key(card);
    let playlist = match &card.play {
        Some(Target::Watch {
            playlist_id: Some(id),
            ..
        }) => Some(id.clone()),
        _ => None,
    };
    let album = matches!(
        &card.open,
        Some(Target::Browse {
            kind: ytfast_core::read::PageKind::Album,
            ..
        })
    );
    let own = playlist
        .as_ref()
        .is_some_and(|id| app.own_playlists().iter().any(|(own, _)| own == id));
    if let Some(id) = &playlist {
        items.act(
            Entry::ShufflePlay,
            Icon::Shuffle,
            "Shuffle play",
            Action::QueuePlaylist(id.clone(), QueueMode::Shuffle),
        );
        let mix = Target::Watch {
            video_id: None,
            playlist_id: Some(format!("RDAMPL{id}")),
        };
        items.act(
            Entry::StartMix,
            Icon::Mix,
            "Start mix",
            Action::Play(mix, None),
        );
        if own {
            items.act(
                Entry::EditPlaylist,
                Icon::Edit,
                "Edit playlist",
                Action::EditPlaylist(id.clone()),
            );
            items.act(
                Entry::InviteCollaborators,
                Icon::Credits,
                "Invite collaborators",
                Action::Share(crate::app::ShareAction::Invite(id.clone())),
            );
        }
        items.act(
            Entry::PlayNext,
            Icon::PlayNext,
            "Play next",
            Action::QueuePlaylist(id.clone(), QueueMode::Next),
        );
        items.act(
            Entry::AddToQueue,
            Icon::AddToQueue,
            "Add to queue",
            Action::QueuePlaylist(id.clone(), QueueMode::End),
        );
        // Mixes, Liked Music and the account's own playlists are not
        // saved to the library.
        if app.is_member(id) {
            items.act(
                Entry::SaveToLibrary,
                Icon::SavedToLibrary,
                "Leave playlist",
                Action::OpenDialog(crate::app::Dialog::Leave {
                    playlist_id: id.clone(),
                    title: card.title.clone(),
                }),
            );
        } else if !own && !id.starts_with("RD") && id != "LM" && id != "SE" {
            let saved = app.saved.get(id).copied().unwrap_or(in_library);
            let what = if album { "album" } else { "playlist" };
            let (icon, label) = if saved {
                (Icon::SavedToLibrary, format!("Remove {what} from library"))
            } else {
                (Icon::Library, format!("Save {what} to library"))
            };
            items.act(
                Entry::SaveToLibrary,
                icon,
                label,
                Action::ToggleSave {
                    playlist_id: id.clone(),
                    save: !saved,
                },
            );
        }
        // Liked Music's menu has neither Save to playlist nor Share.
        if id != "LM" {
            items.act(
                Entry::SaveToPlaylist,
                Icon::SaveToPlaylist,
                "Save to playlist",
                Action::OpenDialog(crate::app::Dialog::SaveToPlaylist {
                    video_ids: Vec::new(),
                    source: Some(id.clone()),
                }),
            );
        }
    }
    // An artist's: YouTube's own lists, as its menu gives them (its page's
    // Shuffle and Mix are the same), first as in YouTube Music's menu.
    // Shuffle play shuffles the list here, as an album's does.
    if playlist.is_none() {
        if let Some(list) = menu.and_then(|m| m.shuffle.clone()) {
            items.act(
                Entry::ShufflePlay,
                Icon::Shuffle,
                "Shuffle play",
                Action::QueuePlaylist(list, QueueMode::Shuffle),
            );
        }
        if let Some(list) = menu.and_then(|m| m.mix.clone()) {
            let mix = Target::Watch {
                video_id: None,
                playlist_id: Some(list),
            };
            items.act(
                Entry::StartMix,
                Icon::Mix,
                "Start mix",
                Action::Play(mix, None),
            );
        }
    }
    // An album's artist, from its menu (the card names none).
    if album && let Some(artist) = menu.and_then(|m| m.artist.clone()) {
        items.act(
            Entry::GoToArtist,
            Icon::Artist,
            "Go to artist",
            Action::Navigate(crate::backend::Route::browse(artist, None)),
        );
    }
    // An artist's: subscribe or unsubscribe (as chosen in this run, else
    // as its menu said).
    if let (
        Some(Target::Browse {
            id,
            kind: ytfast_core::read::PageKind::Artist,
            ..
        }),
        Some(said),
    ) = (&card.open, menu.and_then(|m| m.subscribed))
    {
        let subscribed = app.subscribed.get(id).copied().unwrap_or(said);
        items.act(
            Entry::Subscribe,
            Icon::Subscribe,
            if subscribed {
                "Unsubscribe"
            } else {
                "Subscribe"
            },
            Action::ToggleSubscribe {
                channel_id: id.clone(),
                subscribe: !subscribed,
            },
        );
    }
    let link = match &card.open {
        Some(Target::Browse { id, .. }) if id.starts_with("VL") => Some(format!(
            "https://music.youtube.com/playlist?list={}",
            &id[2..]
        )),
        Some(Target::Browse { id, .. }) if id.starts_with("UC") => {
            Some(format!("https://music.youtube.com/channel/{id}"))
        }
        Some(Target::Browse {
            id, params: None, ..
        }) => Some(format!("https://music.youtube.com/browse/{id}")),
        _ => playlist
            .as_ref()
            .map(|id| format!("https://music.youtube.com/playlist?list={id}")),
    };
    if let Some(link) = link.filter(|_| playlist.as_deref() != Some("LM")) {
        items.share(link);
    }
    if own && let Some(id) = &playlist {
        items.act(
            Entry::DeletePlaylist,
            Icon::Delete,
            "Delete playlist",
            Action::OpenDialog(crate::app::Dialog::Delete {
                playlist_id: id.clone(),
                title: card.title.clone(),
            }),
        );
    }
    if let (Some(pin), Some(key)) = (menu.and_then(|m| m.pin.as_ref()), &key) {
        pin_item(app, &mut items, key, pin);
    }
    // On Radar's page: the artist, or the album or single, never
    // suggested again (Radar's own); elsewhere YouTube's, where its menu
    // offers them (Home).
    use ytfast_core::radar::Unwanted;
    let unwanted = match &card.open {
        Some(Target::Browse {
            id,
            kind: ytfast_core::read::PageKind::Artist,
            ..
        }) => Some(Unwanted::Artist {
            id: Some(id.clone()),
            name: card.title.clone(),
        }),
        Some(Target::Browse { id, .. }) if album => Some(Unwanted::Release(id.clone())),
        _ => None,
    };
    dont_suggest(app, &mut items, key.unwrap_or_default(), menu, unwanted);
    let artist = matches!(
        &card.open,
        Some(Target::Browse {
            kind: ytfast_core::read::PageKind::Artist,
            ..
        })
    );
    items.show(app, ui, if artist { Kind::Artist } else { Kind::List });
}

/// A card as a row (an album or artist in search results): a cover, the
/// title and the subtitle. Clicking opens it.
pub fn card_row(app: &App, ui: &mut egui::Ui, style: Row, card: &Card) {
    let style = style.themed();
    let width = ui.available_width();
    let (slot, response) =
        ui.allocate_exact_size(vec2(width, style.height + style.gap), Sense::click());
    let rect = Rect::from_min_size(slot.min, vec2(width, style.height));
    if !ui.is_rect_visible(rect) {
        return;
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &card.title));
    if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, style.hover);
        if let Some(Target::Watch {
            video_id: Some(song),
            ..
        }) = &card.play
        {
            warm_when_resting(app, ui, song, &card.look.kind);
        }
    }
    let art = Rect::from_min_size(
        pos2(rect.left() + style.pad, rect.center().y - style.art / 2.0),
        Vec2::splat(style.art),
    );
    if card.round {
        cover(app, ui, art, card.thumbnail.as_ref(), true);
    } else {
        cover_with(
            app,
            ui,
            art,
            card.thumbnail.as_ref(),
            CornerRadius::same(style.corner),
        );
    }
    let left = art.right() + style.art_gap;
    let space = (rect.right() - style.pad - left).max(0.0);
    let (title_top, under_top) = style.text_lines(rect);
    line_at(
        ui,
        left,
        title_top,
        &card.title,
        theme::medium(14.0),
        PALETTE.text,
        space,
    );
    // An explicit album's or single's "E", as a song's row has it.
    let badge = if card.look.explicit && space >= 20.0 {
        let line = font_line(&theme::regular(14.0));
        explicit_badge(ui, pos2(left, under_top + (line - 16.0) / 2.0));
        20.0
    } else {
        0.0
    };
    line_at(
        ui,
        left + badge,
        under_top,
        &card.subtitle,
        theme::regular(14.0),
        PALETTE.secondary,
        space - badge,
    );
    theme::context_menu(&response).show(|ui| card_menu(app, ui, card));
    if response.clicked()
        && let Some(target) = card.open.clone().or_else(|| card.play.clone())
    {
        app.act(Action::Open(target, card.song()));
    }
}

/// A mood or genre button (a card without a picture): a chip, white
/// when it is the one chosen (clicking it again goes back to Home).
pub fn chip(app: &App, ui: &mut egui::Ui, card: &Card) {
    chip_sized(app, ui, card, 36.0);
}

/// [`chip`], `height` high (32: the chips over Liked Music's songs).
pub fn chip_sized(app: &App, ui: &mut egui::Ui, card: &Card, height: f32) {
    // On a page standing in while another loads, the button for the page
    // wanted is the one lit.
    let chosen = if app.standing_in.get() {
        matches!(
            &card.open,
            Some(Target::Browse { id, params, .. })
                if crate::backend::Route::browse(id.clone(), params.clone()) == app.route
        )
    } else {
        card.look.chosen
    };
    if theme::chip(ui, &card.title, chosen, height).clicked() {
        if chosen {
            app.act(Action::Navigate(crate::backend::Route::Home));
        } else if let Some(target) = card.open.clone() {
            app.act(Action::Open(target, None));
        }
    }
}

/// The fill of one of Explore's buttons under the pointer: YouTube Music's
/// `#212121` (the panel's colour) in its own look. The looks over a
/// coloured background grow lighter instead, as their other surfaces do:
/// the panel's colour was a dark box there, or (Glassy Blur's) clear.
fn under_pointer() -> Color32 {
    if theme::darkens_covers() || theme::premium() {
        PALETTE.panel
    } else {
        PALETTE.surface_hover
    }
}

/// Explore's tiles stack the icon above a single label on desktop.
pub fn big_button(app: &App, ui: &mut egui::Ui, card: &Card, width: f32) {
    let stacked = ui.ctx().content_rect().width() >= 936.0;
    let height = if stacked { 110.0 } else { 56.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &card.title));
    if ui.is_rect_visible(rect) {
        let hover =
            ui.ctx()
                .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.2);
        let icon_color = if theme::dynamic() && !theme::glassy_blur() {
            super::dynamic::big_button_look(ui, rect, hover)
        } else {
            let fill = lerp_color(PALETTE.field, under_pointer(), hover);
            ui.painter()
                .rect_filled(rect, CornerRadius::same(if stacked { 16 } else { 8 }), fill);
            PALETTE.text
        };
        let icon = match card.look.icon.as_deref() {
            Some("MUSIC_NEW_RELEASE") => Some(Icon::NewReleases),
            Some("TRENDING_UP") => Some(Icon::Charts),
            Some("STICKER_EMOTICON") => Some(Icon::Moods),
            _ => None,
        };
        let mut x = rect.left() + if stacked { 20.0 } else { 16.0 };
        if let Some(icon) = icon {
            let spot = Rect::from_min_size(
                pos2(x, rect.top() + if stacked { 20.0 } else { 15.0 }),
                Vec2::splat(26.0),
            );
            theme::paint_icon(ui, icon, spot, 26.0, icon_color);
            if !stacked {
                x = spot.right() + 12.0;
            }
        }
        let size = if width < 185.0 { 16.0 } else { 20.0 };
        let words = theme::fit(
            ui,
            &card.title,
            theme::medium(size),
            PALETTE.text,
            (rect.right() - x - 16.0).max(0.0),
            1,
        );
        let y = if stacked {
            rect.top() + 78.0
        } else {
            rect.center().y
        };
        let at = pos2(x, y - words.size().y / 2.0);
        ui.painter().galley(at, words, PALETTE.text);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    if response.clicked()
        && let Some(target) = card.open.clone()
    {
        app.act(Action::Open(target, None));
    }
}

/// A mood's button in Explore's "Moods & genres", as YouTube Music's
/// (`STYLE_SOLID`): `width` × 48, r 8, white@0.15 (`#212121` under the
/// pointer), a 6 wide stripe of the mood's colour at its left, its words
/// 14/500 white 12 after the stripe (up to 2 lines).
pub fn mood_button(app: &App, ui: &mut egui::Ui, card: &Card, width: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 48.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &card.title));
    if ui.is_rect_visible(rect) {
        let stripe = card.look.stripe.map_or(PALETTE.text, |rgb| {
            Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
        });
        let rest = if theme::dynamic() && !theme::glassy_blur() {
            super::dynamic::mood_button_look(ui, rect, stripe, response.hovered())
        } else {
            // The button's round shape twice: its first 6 in the stripe's
            // colour, the rest in the button's. (Each cut to its part: the
            // stripe was once the whole button with the rest painted over
            // it in the window's colour, which is clear in Apple Music
            // Refine, so the whole button showed in its stripe's colour.)
            let rest = Rect::from_min_max(pos2(rect.left() + 6.0, rect.top()), rect.max);
            let first = Rect::from_min_max(rect.min, pos2(rect.left() + 6.0, rect.bottom()));
            let fill = if response.hovered() {
                under_pointer()
            } else if theme::glassy_blur() {
                Color32::from_white_alpha(26)
            } else {
                PALETTE.field
            };
            let corners = CornerRadius::same(if theme::glassy_blur() { 16 } else { 8 });
            ui.painter()
                .with_clip_rect(first.intersect(ui.clip_rect()))
                .rect_filled(rect, corners, stripe);
            ui.painter()
                .with_clip_rect(rest.intersect(ui.clip_rect()))
                .rect_filled(rect, corners, fill);
            rest
        };
        let words = theme::fit(
            ui,
            &card.title,
            theme::medium(14.0),
            PALETTE.text,
            (rest.width() - 24.0).max(0.0),
            2,
        );
        let at = pos2(rest.left() + 12.0, rect.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, PALETTE.text);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    if response.clicked()
        && let Some(target) = card.open.clone()
    {
        app.act(Action::Open(target, None));
    }
}

/// `a` turning into `b` (`t` from 0 to 1).
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A video's 16:9 still shows whole in a square (as in a song's row or
    /// on the player page), centred; a picture of its place's shape fills
    /// it (a rounded size in pixels too); a card's fill keeps the middle.
    #[test]
    fn a_picture_of_another_shape_shows_whole_or_fills() {
        let square = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(64.0));
        let whole = contain(square, 16.0 / 9.0);
        assert_eq!(whole.center(), square.center());
        assert_eq!(whole.width(), 64.0);
        assert!((whole.height() - 36.0).abs() < 0.01, "{whole:?}");
        // A cover in a square, and a 544 by 306 still in a 16:9 place.
        assert_eq!(contain(square, 1.0), square);
        let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(71.0, 40.0));
        assert_eq!(contain(wide, 544.0 / 306.0), wide);
        // A square cover in a wide place: as high as it, centred.
        let tall = contain(wide, 1.0);
        assert_eq!((tall.width(), tall.height()), (40.0, 40.0));
        assert_eq!(tall.center(), wide.center());

        // Filling a square with a 16:9 still: its middle 9/16 across.
        let uv = fill_uv(16.0 / 9.0, 1.0);
        assert!((uv.width() - 9.0 / 16.0).abs() < 0.001, "{uv:?}");
        assert_eq!((uv.top(), uv.bottom()), (0.0, 1.0));
        assert!((uv.center().x - 0.5).abs() < 0.001);
        // A square in a 16:9 place: its middle 9/16 down.
        let uv = fill_uv(1.0, 16.0 / 9.0);
        assert!((uv.height() - 9.0 / 16.0).abs() < 0.001, "{uv:?}");
        assert_eq!(
            fill_uv(1.0, 1.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
        );
    }

    /// The placeholder before a picture arrives takes the shape YouTube said
    /// it has, so nothing moves when it arrives.
    #[test]
    fn a_placeholder_has_the_pictures_shape() {
        let square = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(32.0));
        let still = Thumb {
            url: "https://i.ytimg.com/vi/abc/sddefault.jpg?sqp=x".into(),
            width: 400,
            height: 225,
        };
        let place = shape_in(square, Some(&still));
        assert!((place.height() - 18.0).abs() < 0.01, "{place:?}");
        assert_eq!(shape_in(square, None), square);
    }

    /// Apple Music Refine gives small covers its own corners, and leaves
    /// an artist's round picture round, whatever its size.
    #[test]
    fn apple_music_refine_keeps_an_artist_round() {
        let square = |side: f32| Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(side));
        let (cover, round) = (CornerRadius::same(4), CornerRadius::same(255));
        // A row's cover and a suggestion's: 8 and 6.
        assert_eq!(refine_radius(square(56.0), cover), CornerRadius::same(8));
        assert_eq!(refine_radius(square(48.0), cover), CornerRadius::same(8));
        assert_eq!(refine_radius(square(40.0), cover), CornerRadius::same(6));
        assert_eq!(refine_radius(square(32.0), cover), CornerRadius::same(6));
        // Other sizes keep what was asked.
        assert_eq!(refine_radius(square(24.0), cover), cover);
        assert_eq!(
            refine_radius(square(160.0), CornerRadius::same(6)),
            CornerRadius::same(6)
        );
        // An artist: in a list (56), among the suggestions (32), on a card.
        for side in [32.0, 40.0, 56.0, 64.0, 160.0] {
            assert_eq!(refine_radius(square(side), round), round, "{side}");
        }
        // Round by its own corners too (16 on a picture 32 across).
        assert_eq!(
            refine_radius(square(32.0), CornerRadius::same(16)),
            CornerRadius::same(16)
        );
        // What is drawn over a cover (the dark square with Play, under the
        // pointer) takes the cover's corners as drawn; the other looks keep
        // what the row asks.
        crate::theme::set(crate::theme::Theme::AppleMusicRefine);
        assert_eq!(drawn_radius(square(56.0), cover), CornerRadius::same(8));
        assert_eq!(drawn_radius(square(32.0), cover), CornerRadius::same(6));
        crate::theme::set(crate::theme::Theme::YouTubeMusic);
        assert_eq!(drawn_radius(square(56.0), cover), cover);
    }
}
