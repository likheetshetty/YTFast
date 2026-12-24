//! "Tune Radar": one song at a time, its cover in front of the next ones,
//! and what to say of it ([`crate::app::Tune`]). YTFast's own window:
//! YouTube Music has none.
//!
//! Everything that moves follows one spring, `Look::turn`: it runs from one
//! song's number to the next as an answer is given, so the covers, the words
//! and the line at the top move together, however quickly the answers come.
//! In YouTube Music's own look it is always there already
//! ([`crate::motion::on`]).

use std::f32::consts::TAU;
use std::time::Duration;

use egui::epaint::{TextShape, Vertex, WHITE_UV};
use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Mesh, Pos2, Rect, Response, Sense, Shape,
    Stroke, TextureId, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
use ytfast_core::read::{Thumb, Track};
use ytfast_core::tune::Said;

use super::widgets;
use crate::app::{Action, App, Asked, Clip, Tune};
use crate::dynamic::lerp;
use crate::motion::{self, Spring, mix};
use crate::theme::{self, Icon, PALETTE, Pill, Round};

/// Its width, and the margin round what is in it.
const WIDTH: f32 = 600.0;
const MARGIN: f32 = 28.0;
/// The cover, in a window tall enough, and in the shortest.
const COVER: f32 = 330.0;
const SMALLEST_COVER: f32 = 96.0;
/// All that is not the cover, from top to foot.
const REST: f32 = ABOVE + BELOW;
const ABOVE: f32 = 146.0;
const BELOW: f32 = 256.0;
/// An answer's button, and between two of them.
const BUTTON: f32 = 60.0;
const GAP: f32 = 10.0;

/// The covers changing places.
const TURN: Spring = Spring {
    response: 0.6,
    damping: 0.86,
};
/// What an answer sets off (its colour, its hearts), and Radar's sweep at
/// the end.
const BURST: Spring = Spring {
    response: 0.85,
    damping: 1.0,
};
const SWEEP: Spring = Spring {
    response: 1.1,
    damping: 1.0,
};
/// On an answer's own colour.
const INK: Color32 = Color32::from_rgb(0x18, 0x18, 0x1c);
/// Two presses in less time are one, in seconds (egui's own measure).
const DOUBLE_CLICK: f64 = 0.3;
/// Between two frames while a clip sounds.
const BEAT: Duration = Duration::from_millis(33);

/// An answer's words, icon and colour.
struct Answer {
    said: Said,
    words: &'static str,
    icon: Icon,
}

const OLD: [Answer; 3] = [
    Answer {
        said: Said::Love,
        words: "Still love it",
        icon: Icon::Heart,
    },
    Answer {
        said: Said::NotNow,
        words: "Not now",
        icon: Icon::History,
    },
    Answer {
        said: Said::Gone,
        words: "No longer me",
        icon: Icon::NotInterested,
    },
];
const NEW: [Answer; 2] = [
    Answer {
        said: Said::More,
        words: "More like this",
        icon: Icon::Charts,
    },
    Answer {
        said: Said::Less,
        words: "Not for me",
        icon: Icon::NotInterested,
    },
];

fn answers(asked: &Asked) -> &'static [Answer] {
    if asked.new { &NEW } else { &OLD }
}

fn question_of(asked: &Asked) -> (&'static str, &'static str) {
    if asked.new {
        ("NEW FOR YOU", "Do you want more like this?")
    } else {
        ("OLD FAVOURITE", "Is it still you?")
    }
}

fn icon_of(said: Said) -> Icon {
    OLD.iter()
        .chain(&NEW)
        .find(|answer| answer.said == said)
        .map_or(Icon::SkipForward, |answer| answer.icon)
}

/// What an answer is shown in, all over the window.
fn color_of(said: Option<Said>) -> Color32 {
    match said {
        Some(Said::Love) => Color32::from_rgb(0xff, 0x6b, 0x86),
        Some(Said::More) => Color32::from_rgb(0x4d, 0xd6, 0xb4),
        Some(Said::NotNow) => Color32::from_rgb(0xff, 0xc4, 0x66),
        Some(Said::Gone | Said::Less) => Color32::from_rgb(0xb8, 0xbc, 0xc8),
        Some(Said::Heard) | None => Color32::from_rgb(0x80, 0x82, 0x8a),
    }
}

/// The window's measures and where its motion is, this frame.
struct Look<'a> {
    app: &'a App,
    tune: &'a Tune,
    /// Which opening of the window it is: another's motion is not taken up.
    id: Id,
    /// The number of the song in front; between two while they change.
    turn: f32,
    /// How far what the last answer set off has got (0 to 1).
    burst: f32,
    stage: Rect,
    cover: f32,
}

impl Look<'_> {
    /// How much a part of song `n` shows as the songs change: the one before
    /// goes in the first half, the next comes in the second.
    fn shown(&self, n: usize) -> f32 {
        (1.0 - 2.0 * (n as f32 - self.turn).abs()).clamp(0.0, 1.0)
    }

    /// The last answer (`None`: nothing said; and before any).
    fn last(&self) -> Option<Said> {
        self.tune.said.last().copied().flatten()
    }

    /// The songs with something to see of them as they change: the one asked
    /// about, and the one before.
    fn near(&self) -> impl Iterator<Item = (usize, &Asked)> {
        let from = self.tune.at.saturating_sub(1);
        self.tune.songs.iter().enumerate().skip(from).take(2)
    }
}

pub fn show(app: &App, ui: &mut egui::Ui) {
    let Some(tune) = &app.tune else {
        return;
    };
    let window = ui.ctx().content_rect();
    let width = WIDTH.min(window.width() - 32.0);
    let cover = COVER
        .min(window.height() - REST - 2.0 * MARGIN - 32.0)
        .max(SMALLEST_COVER);
    ui.set_width(width);
    let (all, _) = ui.allocate_exact_size(vec2(width, REST + cover + 2.0 * MARGIN), Sense::hover());
    let inside = all.shrink(MARGIN);
    let ctx = ui.ctx().clone();
    let id = Id::new(("tune", tune.opening()));
    let stage = Rect::from_min_size(
        pos2(inside.left(), inside.top() + ABOVE),
        vec2(inside.width(), cover),
    );
    let look = Look {
        app,
        tune,
        id,
        // (The covers come forward as the window opens.)
        turn: motion::spring_from(&ctx, id.with("turn"), -1.0, tune.at as f32, TURN),
        burst: match tune.at {
            0 => 1.0,
            n => motion::spring_from(&ctx, id.with(("burst", n)), 0.0, 1.0, BURST),
        },
        stage,
        cover,
    };
    top(&look, ui, inside);
    glow(&look, ui);
    if tune.now().is_some() {
        question(&look, ui, inside);
    } else {
        done(&look, ui, inside);
    }
    covers(&look, ui);
    if tune.now().is_some() {
        play_or_pause(&look, ui);
    }
    burst(&look, ui);
}

/// The title, how far along it is, and Close; under them a line for each
/// song, which fills in its answer's colour.
fn top(look: &Look<'_>, ui: &mut egui::Ui, inside: Rect) {
    let tune = look.tune;
    let row = Rect::from_min_size(inside.min, vec2(inside.width(), 32.0));
    let mut row_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let (icon, _) = row_ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    theme::paint_icon(&row_ui, Icon::RadarFilled, icon, 24.0, PALETTE.text);
    row_ui.add_space(10.0);
    theme::label(&mut row_ui, "Tune Radar", theme::bold(20.0), PALETTE.text);
    row_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let close = theme::round_button(
            ui,
            Icon::Close,
            32.0,
            20.0,
            Round::Plain,
            PALETTE.text,
            "Close",
        );
        if close.clicked() {
            look.app.act(Action::CloseTune { play: false });
        }
        if tune.now().is_some() {
            let words = format!("{} of {}", tune.at + 1, tune.songs.len());
            theme::label(ui, &words, theme::regular(14.0), PALETTE.secondary);
        }
    });
    let count = tune.songs.len().max(1) as f32;
    let gap = 4.0;
    let width = (inside.width() - gap * (count - 1.0)) / count;
    for n in 0..tune.songs.len() {
        let left = inside.left() + n as f32 * (width + gap);
        let line = Rect::from_min_size(pos2(left, row.bottom() + 14.0), vec2(width, 4.0));
        let rest = if n == tune.at { 0.45 } else { 0.15 };
        let painter = ui.painter();
        painter.rect_filled(line, 2.0, PALETTE.text.gamma_multiply(rest));
        let part = (look.turn - n as f32).clamp(0.0, 1.0);
        if let Some(said) = tune.said.get(n)
            && part > 0.0
        {
            let filled = Rect::from_min_size(line.min, vec2(width * part, 4.0));
            painter.rect_filled(filled, 2.0, color_of(*said));
        }
    }
}

/// `text` on one line in the middle of `row`, moved by `by` and as faint as
/// `shown` says.
fn line(
    ui: &egui::Ui,
    row: Rect,
    text: &str,
    (font, color): (FontId, Color32),
    by: f32,
    shown: f32,
) {
    if shown <= 0.0 {
        return;
    }
    let galley = theme::fit_centered(ui, text, font, color, row.width(), 1);
    let at = pos2(row.center().x + by, row.center().y - galley.size().y / 2.0);
    ui.painter()
        .add(TextShape::new(at, galley, color).with_opacity_factor(shown));
}

/// What is asked of the song in front, its name, how its clip does, and the
/// answers.
fn question(look: &Look<'_>, ui: &mut egui::Ui, inside: Rect) {
    let Some(asked) = look.tune.now() else {
        return;
    };
    let row = |top: f32, height: f32| {
        Rect::from_min_size(
            pos2(inside.left(), inside.top() + top),
            vec2(inside.width(), height),
        )
    };
    let under = |below: f32, height: f32| row(ABOVE + look.cover + below, height);
    let before = look.tune.at.checked_sub(1).map(|n| &look.tune.songs[n]);
    // The question and its answers stay while the next song is asked the same.
    let stays = before.is_some_and(|before| before.new == asked.new);
    for (n, near) in look.near() {
        let shown = look.shown(n);
        let by = (n as f32 - look.turn) * 48.0;
        let (kind, words) = question_of(near);
        if !stays || n == look.tune.at {
            let (shown, by) = if stays { (1.0, 0.0) } else { (shown, by) };
            line(
                ui,
                row(66.0, 16.0),
                kind,
                (theme::bold(12.0), PALETTE.secondary),
                by,
                shown,
            );
            let font = theme::bold(26.0);
            line(ui, row(86.0, 34.0), words, (font, PALETTE.text), by, shown);
        }
        let track = &near.track;
        let title = (theme::bold(22.0), PALETTE.text);
        line(ui, under(20.0, 28.0), &track.title, title, by, shown);
        let artist = (theme::regular(15.0), PALETTE.secondary);
        line(ui, under(50.0, 20.0), &track.artists, artist, by, shown);
    }
    read_out(look, ui, row(86.0, 34.0), "question", question_of(asked).1);
    read_out(look, ui, under(20.0, 28.0), "title", &asked.track.title);
    read_out(look, ui, under(50.0, 20.0), "artist", &asked.track.artists);
    clip_line(look, ui, under(80.0, 20.0));

    // The answers; as the songs change from old to new, the ones pressed go
    // before the others come.
    let row = under(118.0, BUTTON);
    let button = |answer: &Answer, first: bool, shown: f32| Button {
        icon: Some((answer.icon, color_of(Some(answer.said)))),
        words: answer.words,
        first,
        flash: if look.last() == Some(answer.said) {
            1.0 - look.burst
        } else {
            0.0
        },
        shown,
    };
    if let Some(before) = before.filter(|_| !stays) {
        let shown = look.shown(look.tune.at - 1);
        let places = split(row, answers(before).len());
        for (n, (place, answer)) in places.zip(answers(before)).enumerate() {
            button(answer, n == 0, shown).paint(ui, place, 0.0, 1.0);
        }
    }
    let shown = if stays { 1.0 } else { look.shown(look.tune.at) };
    let places = split(row, answers(asked).len());
    for (n, (place, answer)) in places.zip(answers(asked)).enumerate() {
        let button = button(answer, n == 0, shown);
        if button.show(look, ui, place) {
            look.app.act(Action::TuneSay(Some(answer.said)));
        }
    }
    let mut foot = ui.new_child(
        UiBuilder::new()
            .max_rect(under(186.0, 36.0))
            .layout(Layout::top_down(Align::Center)),
    );
    if once(look, &theme::pill(&mut foot, None, "Skip", Pill::Plain)) {
        look.app.act(Action::TuneSay(None));
    }
    let note = "Your likes do not change. Clips show in your YouTube history.";
    let font = theme::regular(12.0);
    line(ui, under(228.0, 16.0), note, (font, PALETTE.dim), 0.0, 1.0);
}

/// `row` in `count` equal parts.
fn split(row: Rect, count: usize) -> impl Iterator<Item = Rect> {
    let parts = count.max(1) as f32;
    let width = (row.width() - GAP * (parts - 1.0)) / parts;
    (0..count).map(move |n| {
        let left = row.left() + n as f32 * (width + GAP);
        Rect::from_min_size(pos2(left, row.top()), vec2(width, row.height()))
    })
}

/// A large button of this window.
struct Button {
    icon: Option<(Icon, Color32)>,
    words: &'static str,
    /// The first answer: brighter.
    first: bool,
    /// Just pressed: full of its colour, which fades (1 to 0).
    flash: f32,
    shown: f32,
}

impl Button {
    /// Whether it was pressed: once for a double-click, whose second press
    /// would answer for a song not heard yet.
    fn show(self, look: &Look<'_>, ui: &egui::Ui, place: Rect) -> bool {
        let response = ui.interact(place, look.id.with(self.words), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, self.words));
        theme::pointing(ui, &response);
        let lit = theme::lit(ui, &response);
        self.paint(ui, place, lit, theme::held(ui, &response, 0.05));
        if response.has_focus() {
            theme::focus_ring(ui, place, CornerRadius::same(18));
        }
        once(look, &response)
    }

    fn paint(&self, ui: &egui::Ui, place: Rect, lit: f32, held: f32) {
        let color = self.icon.map_or(PALETTE.text, |(_, color)| color);
        // (White glass on any background: a colour over a cover's own turns
        // to mud.)
        let (rest, over) = if self.first {
            (Color32::from_white_alpha(56), Color32::from_white_alpha(82))
        } else {
            (PALETTE.surface, PALETTE.surface_hover)
        };
        // (It swells a little as it is let go, and gives while it is held.)
        let scale = held * mix(1.0, 1.05, self.flash);
        let shape = motion::scaled(place, scale);
        let corners = CornerRadius::same(18);
        let fill = lerp(
            lerp(rest, over, lit),
            color.gamma_multiply(0.85),
            self.flash,
        );
        let painter = ui.painter();
        painter.rect_filled(shape, corners, fill.gamma_multiply(self.shown));
        let edge = lerp(
            Color32::from_white_alpha(18),
            color.gamma_multiply(0.7),
            lit,
        );
        painter.rect_stroke(
            shape,
            corners,
            Stroke::new(1.0, edge.gamma_multiply(self.shown)),
            egui::StrokeKind::Inside,
        );
        let icon_width = if self.icon.is_some() { 32.0 } else { 0.0 };
        let text = theme::fit(
            ui,
            self.words,
            theme::medium(15.0),
            PALETTE.text,
            place.width() - icon_width - 16.0,
            1,
        );
        let left = place.center().x - (text.size().x + icon_width) / 2.0;
        if let Some((icon, color)) = self.icon {
            let color = lerp(color, INK, self.flash).gamma_multiply(self.shown);
            let at = pos2(left + 12.0, place.center().y);
            stamp(ui, icon, at, (24.0, 24.0 * scale), color);
        }
        let at = pos2(left + icon_width, place.center().y - text.size().y / 2.0);
        let words = lerp(PALETTE.text, INK, self.flash);
        painter.add(
            TextShape::new(at, text, words)
                .with_override_text_color(words)
                .with_opacity_factor(self.shown),
        );
    }
}

/// `response`'s button pressed, meaning this song: not by a double-click's
/// second press, nor by a key held down, either of which would answer for
/// songs not heard yet.
fn once(look: &Look<'_>, response: &Response) -> bool {
    if !response.clicked() {
        return false;
    }
    let (now, held) = response.ctx.input(|i| {
        let again = |event: &egui::Event| {
            let keys = [egui::Key::Enter, egui::Key::Space];
            matches!(event, egui::Event::Key { key, pressed: true, repeat: true, .. } if keys.contains(key))
        };
        (i.time, i.events.iter().any(again))
    });
    let last = look.id.with("pressed");
    let before = response.ctx.data(|data| data.get_temp::<f64>(last));
    let second = before.is_some_and(|before| now - before < DOUBLE_CLICK)
        && response.clicked_by(egui::PointerButton::Primary);
    if held || second {
        return false;
    }
    response.ctx.data_mut(|data| data.insert_temp(last, now));
    true
}

/// Where the clock is, for what moves in circles: taken anew each hour, as
/// a small number loses its small steps in a window open for days.
fn clock(ui: &egui::Ui) -> f32 {
    ui.input(|i| i.time % 3600.0) as f32
}

/// Words that are painted, for screen readers.
fn read_out(look: &Look<'_>, ui: &egui::Ui, place: Rect, name: &str, words: &str) {
    ui.interact(place, look.id.with(name), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
}

/// The colours of the cover in front, soft and round behind it.
fn glow(look: &Look<'_>, ui: &egui::Ui) {
    let beat = match look.app.clip() {
        Clip::Sounds if motion::on() => {
            let time = clock(ui);
            0.06 * (time * TAU / 2.4).sin()
        }
        _ => 0.0,
    };
    let centre = look.stage.center();
    let size = vec2(look.cover * 0.92, look.cover * 0.72);
    for (n, asked) in look.near() {
        let shown = (1.0 - (n as f32 - look.turn).abs()).clamp(0.0, 1.0);
        let texture = look.app.tune_glow(ui.ctx(), asked.track.thumbnail.as_ref());
        let Some(texture) = texture.filter(|_| shown > 0.0) else {
            continue;
        };
        const ROUND: u32 = 40;
        // How far out, and how strong there: a soft edge.
        const RINGS: [(f32, f32); 6] = [
            (0.0, 0.75),
            (0.45, 0.62),
            (0.6, 0.44),
            (0.75, 0.22),
            (0.9, 0.06),
            (1.0, 0.0),
        ];
        let mut mesh = Mesh::with_texture(texture);
        for (ring, (out, strength)) in RINGS.into_iter().enumerate() {
            for step in 0..ROUND {
                let way = Vec2::angled(step as f32 / ROUND as f32 * TAU) * out;
                let alpha = 255.0 * strength * shown * (1.0 + beat);
                mesh.vertices.push(Vertex {
                    pos: centre + way * size,
                    uv: (vec2(0.5, 0.5) + way * 0.5).to_pos2(),
                    color: Color32::from_white_alpha(alpha.min(255.0) as u8),
                });
                if ring > 0 {
                    let next = (step + 1) % ROUND;
                    let (inner, outer) = ((ring as u32 - 1) * ROUND, ring as u32 * ROUND);
                    mesh.add_triangle(inner + step, outer + step, outer + next);
                    mesh.add_triangle(inner + step, outer + next, inner + next);
                }
            }
        }
        ui.painter().add(Shape::mesh(mesh));
    }
}

/// Where a cover is and how it shows.
#[derive(Clone, Copy, Debug)]
struct Pose {
    /// From the stage's middle, in covers.
    at: Vec2,
    scale: f32,
    /// Turned, in radians.
    angle: f32,
    /// How light it is: those behind are darker.
    light: f32,
    alpha: f32,
}

impl Pose {
    fn between(a: Self, b: Self, t: f32) -> Self {
        Self {
            at: a.at + (b.at - a.at) * t,
            scale: mix(a.scale, b.scale, t),
            angle: mix(a.angle, b.angle, t),
            light: mix(a.light, b.light, t),
            alpha: mix(a.alpha, b.alpha, t),
        }
    }

    /// A cover `place` places behind the front one: beside it, a little
    /// turned, one on the right, the next on the left.
    fn waiting(place: f32) -> Self {
        let pose = |x: f32, scale, angle: f32, light, alpha| Self {
            at: vec2(x, 0.0),
            scale,
            angle,
            light,
            alpha,
        };
        let places = [
            pose(0.0, 1.0, 0.0, 1.0, 1.0),
            pose(0.3, 0.82, 0.10, 0.62, 1.0),
            pose(-0.3, 0.82, -0.10, 0.45, 1.0),
            pose(0.0, 0.7, 0.0, 0.2, 0.0),
        ];
        let place = place.clamp(0.0, places.len() as f32 - 1.0);
        let from = (place as usize).min(places.len() - 2);
        Self::between(places[from], places[from + 1], place - from as f32)
    }

    /// The cover answered with `said`, `t` of its way out (0 to 1): what is
    /// wanted flies up to the right, what is not falls away to the left, and
    /// "not now" sinks back.
    fn leaving(said: Option<Said>, t: f32) -> Self {
        let (at, angle, scale, light) = match said {
            Some(Said::Love | Said::More) => (vec2(0.85, -0.35), 0.3, 0.9, 1.0),
            Some(Said::Gone | Said::Less) => (vec2(-0.85, 0.3), -0.3, 0.8, 0.45),
            Some(Said::NotNow) => (vec2(0.0, 0.4), 0.0, 0.55, 0.6),
            Some(Said::Heard) | None => (vec2(0.0, -0.4), 0.0, 0.9, 0.8),
        };
        let gone = Self {
            at,
            scale,
            angle,
            light,
            alpha: 0.0,
        };
        let mut pose = Self::between(Self::waiting(0.0), gone, t);
        pose.alpha = 1.0 - t * t;
        pose
    }
}

/// The covers: the next ones behind, the one asked about in front, and the
/// one just answered on its way out, its answer on it.
fn covers(look: &Look<'_>, ui: &egui::Ui) {
    let tune = look.tune;
    let radius = f32::from(widgets::cover_radius(look.cover, false).nw);
    let place = |pose: Pose| look.stage.center() + pose.at * look.cover;
    for n in (tune.at..tune.songs.len().min(tune.at + 4)).rev() {
        let pose = Pose::waiting(n as f32 - look.turn);
        if n == tune.at && look.app.clip() == Clip::Sounds {
            sound_rings(look, ui, radius);
        }
        paint_cover(look, ui, &tune.songs[n].track, place(pose), pose, radius);
    }
    let left = look.turn - tune.at.saturating_sub(1) as f32;
    if tune.at == 0 || left >= 1.0 {
        return;
    }
    let said = look.last();
    let pose = Pose::leaving(said, left.max(0.0));
    let track = &tune.songs[tune.at - 1].track;
    paint_cover(look, ui, track, place(pose), pose, radius);
    if let Some(said) = said {
        let across = 84.0 * (left * 5.0).clamp(0.0, 1.0) * pose.scale;
        let color = color_of(Some(said)).gamma_multiply(pose.alpha);
        ui.painter().circle_filled(place(pose), across / 2.0, color);
        let mark = Color32::from_black_alpha((210.0 * pose.alpha) as u8);
        let sizes = (42.0, across * 0.5);
        stamp(ui, icon_of(said), place(pose), sizes, mark);
    }
}

/// A clip sounding: rings going out from its cover, as a radar's.
fn sound_rings(look: &Look<'_>, ui: &egui::Ui, radius: f32) {
    if !motion::on() {
        return;
    }
    let time = clock(ui);
    for half in [0.0, 0.5] {
        let t = (time / 2.4 + half).fract();
        let rect = Rect::from_center_size(look.stage.center(), Vec2::splat(look.cover));
        let shape = rect.expand(t * 26.0);
        let color = Color32::from_white_alpha((70.0 * (1.0 - t) * look.shown(look.tune.at)) as u8);
        ui.painter().rect_stroke(
            shape,
            CornerRadius::same((radius + t * 26.0) as u8),
            Stroke::new(1.5, color),
            egui::StrokeKind::Outside,
        );
    }
}

/// `icon` about `centre`, `size` wide, in `color`, from one
/// picture of it `drawn` wide: what grows or flies needs no new picture in
/// each frame, and may be of any size, none too.
fn stamp(ui: &egui::Ui, icon: Icon, centre: Pos2, (drawn, size): (f32, f32), color: Color32) {
    let picture = icon.image(Color32::WHITE, drawn);
    let picture = picture.load_for_size(ui.ctx(), Vec2::splat(drawn));
    if let Ok(egui::load::TexturePoll::Ready { texture }) = picture {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let place = Rect::from_center_size(centre, Vec2::splat(size));
        ui.painter().image(texture.id, place, whole, color);
    }
}

/// The picture for `thumb`, and the part of it that fills a square.
fn square(
    look: &Look<'_>,
    ui: &egui::Ui,
    thumb: Option<&Thumb>,
    side: f32,
) -> Option<(TextureId, Rect)> {
    let pixels = (side * ui.ctx().pixels_per_point()).ceil() as u32;
    let size = if pixels <= 226 { 226 } else { 544 };
    let texture = look.app.picture(&thumb?.sized(size))?;
    let [width, height] = texture.size();
    let uv = widgets::fill_uv(width as f32 / height.max(1) as f32, 1.0);
    Some((texture.id(), uv))
}

fn paint_cover(
    look: &Look<'_>,
    ui: &egui::Ui,
    track: &Track,
    centre: Pos2,
    pose: Pose,
    radius: f32,
) {
    // (Asked for before it shows, so it is there as it comes.)
    let picture = square(look, ui, track.thumbnail.as_ref(), look.cover);
    if pose.alpha <= 0.0 {
        return;
    }
    let side = look.cover * pose.scale;
    turned(ui, picture, (centre, side), pose, radius * pose.scale);
    if picture.is_none() {
        let spot = Rect::from_center_size(centre, Vec2::splat(side));
        let color = PALETTE.faint.gamma_multiply(pose.alpha);
        theme::paint_icon(ui, Icon::Music, spot, side * 0.35, color);
    }
}

/// A square with round corners, `side` wide about `centre`, turned; its
/// edges soft over a pixel, as egui's own shapes'.
fn turned(
    ui: &egui::Ui,
    picture: Option<(TextureId, Rect)>,
    (centre, side): (Pos2, f32),
    pose: Pose,
    radius: f32,
) {
    const STEPS: u32 = 10;
    let soft = 0.5 / ui.ctx().pixels_per_point();
    let radius = radius.min(side / 2.0);
    let (sin, cos) = pose.angle.sin_cos();
    let at = |p: Vec2| centre + vec2(p.x * cos - p.y * sin, p.x * sin + p.y * cos);
    let light = (255.0 * pose.light) as u8;
    let color = match picture {
        Some(_) => Color32::from_gray(light),
        None => lerp(Color32::BLACK, Color32::from_gray(0x3a), pose.light),
    };
    let color = color.gamma_multiply(pose.alpha);
    let (texture, uv) =
        picture.unwrap_or((TextureId::default(), Rect::from_min_max(WHITE_UV, WHITE_UV)));
    let mut mesh = Mesh::with_texture(texture);
    let mut corner = |p: Vec2, color: Color32| {
        let share = p / side + vec2(0.5, 0.5);
        mesh.vertices.push(Vertex {
            pos: at(p),
            uv: uv.min + share.clamp(Vec2::ZERO, Vec2::splat(1.0)) * uv.size(),
            color,
        });
    };
    corner(Vec2::ZERO, color);
    let mut edge = Vec::new();
    for (quarter, (x, y)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        let middle = vec2(x, y) * (side / 2.0 - radius);
        for step in 0..=STEPS {
            let turn = (quarter as f32 + step as f32 / STEPS as f32) * TAU / 4.0;
            let way = Vec2::angled(turn);
            corner(middle + way * (radius - soft), color);
            corner(middle + way * (radius + soft), Color32::TRANSPARENT);
            edge.push(at(middle + way * (radius - 0.5)));
        }
    }
    let count = edge.len() as u32;
    for n in 0..count {
        let (a, b) = (1 + 2 * n, 1 + 2 * ((n + 1) % count));
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, a + 1, b + 1);
        mesh.add_triangle(a, b + 1, b);
    }
    ui.painter().add(Shape::mesh(mesh));
    let line = Color32::from_white_alpha((28.0 * pose.alpha) as u8);
    ui.painter()
        .add(Shape::closed_line(edge, Stroke::new(1.0, line)));
}

/// The cover in front is its clip's Play and Pause: the mark shows under the
/// pointer, and while it does not play.
fn play_or_pause(look: &Look<'_>, ui: &egui::Ui) {
    let place = Rect::from_center_size(look.stage.center(), Vec2::splat(look.cover));
    let response = ui.interact(place, look.id.with("play"), Sense::click());
    let clip = look.app.clip();
    let stopped = matches!(clip, Clip::Paused | Clip::Failed);
    let (icon, name) = if stopped {
        (Icon::Play, "Play the clip")
    } else {
        (Icon::Pause, "Pause the clip")
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    theme::pointing(ui, &response);
    if response.clicked() {
        look.app.act(Action::TogglePause);
    }
    let over = theme::lit(ui, &response);
    let shown = if stopped { 1.0 } else { over } * look.shown(look.tune.at);
    let across = 76.0_f32.min(look.cover * 0.6) * theme::held(ui, &response, 0.1);
    let strength = (0.6 * shown, shown);
    widgets::on_disc(ui, icon, place.center(), across, across * 0.5, strength);
    if response.has_focus() {
        theme::focus_ring(ui, place, widgets::cover_radius(look.cover, false));
    }
}

/// How the clip does: bars that move while it sounds, dots while it comes.
fn clip_line(look: &Look<'_>, ui: &egui::Ui, row: Rect) {
    let clip = look.app.clip();
    let words = match clip {
        Clip::Coming => "Getting the clip",
        Clip::Sounds => "Playing a clip",
        Clip::Paused => "Paused",
        Clip::Failed => "This clip did not play. Press the cover to try again.",
    };
    let moves = motion::on() && matches!(clip, Clip::Sounds | Clip::Coming);
    if moves {
        theme::repaint_in(ui.ctx(), BEAT);
    }
    let time = if moves { clock(ui) } else { 0.0 };
    let shown = look.shown(look.tune.at);
    let color = PALETTE.secondary;
    let text = theme::fit(ui, words, theme::medium(13.0), color, row.width(), 1);
    let marks = if matches!(clip, Clip::Failed) {
        0.0
    } else {
        30.0
    };
    let left = row.center().x - (text.size().x + marks) / 2.0;
    let painter = ui.painter();
    if marks > 0.0 {
        for n in 0..4 {
            let x = left + 2.0 + n as f32 * 5.0;
            // Each at its own pace, so they never march.
            let pace = [7.1, 9.7, 8.3, 11.0][n];
            let (height, alpha) = match clip {
                Clip::Sounds if moves => (
                    4.0 + 11.0 * (0.5 + 0.5 * (time * pace + n as f32 * 1.7).sin()),
                    1.0,
                ),
                Clip::Sounds => ([8.0, 14.0, 6.0, 11.0][n], 1.0),
                Clip::Coming if moves => (
                    3.0,
                    0.35 + 0.65 * (0.5 + 0.5 * (time * 5.0 - n as f32 * 0.9).sin()),
                ),
                _ => (3.0, 0.6),
            };
            let bar = Rect::from_center_size(pos2(x, row.center().y), vec2(3.0, height));
            painter.rect_filled(bar, 1.5, color.gamma_multiply(alpha * shown));
        }
    }
    let at = pos2(left + marks, row.center().y - text.size().y / 2.0);
    painter.add(TextShape::new(at, text, color).with_opacity_factor(shown));
    ui.interact(row, look.id.with("clip"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
}

/// What a song that is wanted sets off: hearts, or sparks, out of its cover.
fn burst(look: &Look<'_>, ui: &egui::Ui) {
    let t = look.burst;
    let Some(said) = look.last().filter(|_| t > 0.0 && t < 1.0) else {
        return;
    };
    if !matches!(said, Said::Love | Said::More) {
        return;
    }
    const COUNT: usize = 16;
    let color = color_of(Some(said)).gamma_multiply(1.0 - t * t);
    for n in 0..COUNT {
        // (By the golden ratio: spread, but in no pattern.)
        let odd = (n as f32 * 0.618).fract();
        let way = Vec2::angled((n as f32 + odd * 0.7) / COUNT as f32 * TAU);
        let far = look.cover * mix(0.2, 0.55 + 0.35 * odd, t);
        let at = look.stage.center() + way * far - vec2(0.0, 24.0 * t);
        let size = mix(10.0, 24.0, odd) * mix(1.0, 0.5, t);
        if said == Said::Love {
            stamp(ui, Icon::Heart, at, (24.0, size), color);
        } else {
            ui.painter().circle_filled(at, size * 0.22, color);
        }
    }
}

/// Every song was asked about: Radar turns once, and finds the songs kept.
fn done(look: &Look<'_>, ui: &mut egui::Ui, inside: Rect) {
    let tune = look.tune;
    let come = (look.turn - (tune.at as f32 - 1.0)).clamp(0.0, 1.0);
    let sweep = motion::spring_from(ui.ctx(), look.id.with("sweep"), 0.0, 1.0, SWEEP);
    // (Lower than a question: there is nothing under its buttons.)
    let down = vec2(0.0, 28.0);
    let inside = inside.translate(down);
    let centre = look.stage.center() + down;
    let reach = look.cover / 2.0;
    let painter = ui.painter();
    for ring in 1..=3 {
        let part = ring as f32 / 3.0;
        let radius = reach * part * mix(0.7, 1.0, come);
        let color = PALETTE.text.gamma_multiply(mix(0.26, 0.10, part) * come);
        painter.circle_stroke(centre, radius, Stroke::new(1.5, color));
    }
    if sweep < 1.0 {
        // The hand, and its light behind it.
        const STEPS: u32 = 24;
        let mut mesh = Mesh::default();
        let color = |part: f32| {
            Color32::from_white_alpha((90.0 * part * (1.0 - sweep).min(0.4) * 2.5) as u8)
        };
        mesh.colored_vertex(centre, color(0.6));
        for step in 0..=STEPS {
            let part = step as f32 / STEPS as f32;
            let turn = (sweep - 0.25 + (part - 1.0) * 0.18) * TAU;
            mesh.colored_vertex(centre + Vec2::angled(turn) * reach, color(part));
            if step > 0 {
                mesh.add_triangle(0, step, step + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
    let hub = 72.0_f32.min(look.cover * 0.4);
    painter.circle_filled(centre, hub / 2.0, PALETTE.surface.gamma_multiply(come));
    let spot = Rect::from_center_size(centre, Vec2::splat(hub));
    let color = PALETTE.text.gamma_multiply(come);
    theme::paint_icon(ui, Icon::RadarFilled, spot, hub * 0.55, color);
    let kept = tune.songs.iter().zip(&tune.said);
    let kept = kept.filter(|(_, said)| matches!(said, Some(Said::Love | Said::More)));
    let kept: Vec<_> = kept.collect();
    let count = kept.len().max(1) as f32;
    let small = look.cover * if kept.len() > 8 { 0.17 } else { 0.2 };
    for (n, (asked, _)) in kept.iter().enumerate() {
        // Each as the hand passes it, round from the top.
        let turn = (n as f32 + 0.5) / count;
        let found = ((sweep - turn * 0.8) * 6.0).clamp(0.0, 1.0);
        if found <= 0.0 {
            continue;
        }
        let far = reach * if n % 2 == 0 { 0.86 } else { 0.55 };
        let at = centre + Vec2::angled((turn - 0.25) * TAU) * far;
        let side = small * found * motion::pop(found, 0.18);
        let pose = Pose {
            alpha: found,
            ..Pose::waiting(0.0)
        };
        let picture = square(look, ui, asked.track.thumbnail.as_ref(), look.cover);
        turned(ui, picture, (at, side), pose, small * 0.16);
    }

    let row = |top: f32, height: f32| {
        Rect::from_min_size(
            pos2(inside.left(), inside.top() + top),
            vec2(inside.width(), height),
        )
    };
    let under = |below: f32, height: f32| row(ABOVE + look.cover + below, height);
    let by = (1.0 - come) * 24.0;
    let answered = tune.said.iter().any(Option::is_some);
    let (title, words) = if !kept.is_empty() {
        ("Radar is tuned", "The songs you kept come first now.")
    } else if answered {
        ("Radar is tuned", "It leaves out what you do not want.")
    } else {
        ("That was all", "You can tune Radar at any time.")
    };
    let font = theme::bold(26.0);
    line(ui, row(86.0, 34.0), title, (font, PALETTE.text), by, come);
    let font = theme::regular(15.0);
    line(
        ui,
        under(24.0, 20.0),
        words,
        (font, PALETTE.secondary),
        by,
        come,
    );
    read_out(look, ui, row(86.0, 34.0), "result", title);
    read_out(look, ui, under(24.0, 20.0), "what now", words);
    counts(look, ui, under(60.0, 32.0), come);
    let places = split(under(118.0, BUTTON), 2);
    let buttons = [("Play Radar now", true), ("Done", false)];
    for (place, (words, play)) in places.zip(buttons) {
        let button = Button {
            icon: play.then_some((Icon::Play, PALETTE.text)),
            words,
            first: play,
            flash: 0.0,
            shown: come,
        };
        if button.show(look, ui, place) {
            look.app.act(Action::CloseTune { play });
        }
    }
}

/// How many songs are still loved, are to bring more, wait, and are left out,
/// each as a small sign.
fn counts(look: &Look<'_>, ui: &egui::Ui, row: Rect, shown: f32) {
    let count = |said: &[Said]| said.iter().map(|said| look.tune.count(*said)).sum();
    let said: [(Said, usize, &str); 4] = [
        (Said::Love, count(&[Said::Love]), "Still loved"),
        (Said::More, count(&[Said::More]), "More like these"),
        (Said::NotNow, count(&[Said::NotNow]), "Not now"),
        (Said::Gone, count(&[Said::Gone, Said::Less]), "Left out"),
    ];
    let said = said.into_iter().filter(|(_, count, _)| *count > 0);
    let said: Vec<_> = said.collect();
    let (wide, gap) = (64.0, 8.0);
    let all = said.len() as f32 * (wide + gap) - gap;
    for (n, (said, count, name)) in said.into_iter().enumerate() {
        let left = row.center().x - all / 2.0 + n as f32 * (wide + gap);
        let place = Rect::from_min_size(pos2(left, row.top()), vec2(wide, row.height()));
        let painter = ui.painter();
        painter.rect_filled(place, 16.0, PALETTE.surface.gamma_multiply(shown));
        let color = color_of(Some(said)).gamma_multiply(shown);
        let spot = Rect::from_center_size(place.left_center() + vec2(22.0, 0.0), Vec2::splat(18.0));
        theme::paint_icon(ui, icon_of(said), spot, 18.0, color);
        let words = count.to_string();
        let words = theme::fit(ui, &words, theme::medium(14.0), PALETTE.text, wide, 1);
        let at = pos2(place.left() + 38.0, place.center().y - words.size().y / 2.0);
        painter.add(TextShape::new(at, words, PALETTE.text).with_opacity_factor(shown));
        let name = format!("{name}: {count}");
        ui.interact(place, look.id.with(("count", n)), Sense::hover())
            .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &name));
    }
}
