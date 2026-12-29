//! The guide's window (its rules: `app/guide.rs`): what is asked, a moving
//! picture of what to press, the steps with the one shown lit, and what
//! YTFast does by itself after them. It stands above other windows and never
//! takes the keyboard: that belongs to the password box beside it.

use egui::{
    Align2, Color32, CornerRadius, Frame, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
    pos2, vec2,
};
use ytfast_core::ytdlp::Browser;

use crate::app::guide::{Step, WIDTH, beside};
use crate::app::{Action, App};
use crate::theme::{self, Icon, PALETTE};

const PADDING: f32 = 20.0;
/// The picture's own measure; it is drawn as wide as the guide allows.
const SCENE: Vec2 = vec2(300.0, 172.0);

/// The Mac's own colours in the pictures (its windows are light there in
/// every look: they are pictures of something else than YTFast).
const DESK: Color32 = Color32::from_rgb(58, 84, 138);
const SHEET: Color32 = Color32::from_rgb(246, 246, 248);
const SIDE: Color32 = Color32::from_rgb(228, 229, 234);
const GREY: Color32 = Color32::from_rgb(208, 209, 215);
const INK: Color32 = Color32::from_rgb(29, 29, 31);
const BLUE: Color32 = Color32::from_rgb(10, 122, 255);
const GREEN: Color32 = Color32::from_rgb(48, 176, 84);
/// YTFast's red: the ring round what to press.
const HERE: Color32 = Color32::from_rgb(255, 0, 51);

/// A browser's own logo.
pub fn paint_browser(ui: &egui::Ui, browser: Browser, rect: Rect) {
    let logo = match browser {
        Browser::Chrome => egui::include_image!("../../assets/browsers/chrome.svg"),
        Browser::Firefox => egui::include_image!("../../assets/browsers/firefox.svg"),
        Browser::Safari => egui::include_image!("../../assets/browsers/safari.svg"),
        Browser::Edge => egui::include_image!("../../assets/browsers/edge.svg"),
        Browser::Brave => egui::include_image!("../../assets/browsers/brave.svg"),
    };
    egui::Image::new(logo).paint_at(ui, rect);
}

/// Keeps both windows' letters on one sheet. egui draws every window's from
/// one picture and begins it anew when it may be of another width, which each
/// window says for itself: the app's says less than the graphics card allows
/// (`App::raw_input_hook`), a second one all of it. The guide opening so threw
/// away the letters the app's window had just been laid out with, and that
/// showed scraps of others.
pub struct OneSheet;

impl egui::Plugin for OneSheet {
    fn debug_name(&self) -> &'static str {
        "ytfast-one-sheet"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id != egui::ViewportId::ROOT {
            let side = ctx.input_for(egui::ViewportId::ROOT, |root| root.max_texture_side);
            input.max_texture_side = Some(side);
        }
    }
}

pub fn show(app: &App, ctx: &egui::Context) {
    let now = std::time::Instant::now();
    let Some(guide) = &app.guide else {
        return;
    };
    if !guide.shows(now) {
        theme::repaint_in(ctx, std::time::Duration::from_millis(200));
        return;
    }
    let id = egui::ViewportId::from_hash_of("ytfast guide");
    let tall = egui::Id::new("ytfast guide's height");
    let height = ctx.data(|data| data.get_temp::<f32>(tall)).unwrap_or(420.0);
    let size = vec2(WIDTH, height);
    let screen = ctx
        .input(|input| input.viewport().monitor_size)
        .unwrap_or(vec2(1280.0, 800.0));
    // The Mac's password box stands in the middle: the guide right of it.
    let at = match guide.step {
        Step::Password(_) => pos2(
            (screen.x / 2.0 + 230.0).min(screen.x - size.x - 12.0),
            screen.y * 0.2,
        ),
        Step::FullDisk | Step::Browser(_) => beside(guide.window, screen, size),
    };
    let window = egui::ViewportBuilder::default()
        .with_title("YTFast guide")
        .with_inner_size(size)
        .with_position(at)
        .with_resizable(false)
        .with_decorations(cfg!(target_os = "macos"))
        // A Mac rounds and shades a window with a title bar only, which
        // can be there without showing.
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_titlebar_buttons_shown(false)
        .with_taskbar(false)
        .with_active(false)
        .with_always_on_top();
    ctx.show_viewport_immediate(id, window, |ui, _| {
        let shown = Frame::new()
            .fill(PALETTE.panel)
            .inner_margin(Margin::same(PADDING as i8))
            .show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * PADDING);
                contents(app, ui, guide.step, guide.done.is_some());
            });
        let tall_now = shown.response.rect.height().ceil();
        if (tall_now - height).abs() > 0.5 {
            ui.ctx().data_mut(|data| data.insert_temp(tall, tall_now));
            ui.ctx().request_repaint();
        }
    });
}

fn contents(app: &App, ui: &mut egui::Ui, step: Step, done: bool) {
    top(app, ui);
    ui.add_space(12.0);
    if done {
        finished(ui);
        return;
    }
    // How far the picture is, from 0 to 1, over and over.
    let lasts = 6.0;
    let t = ((ui.input(|input| input.time) % lasts) / lasts) as f32;
    let warns = app.machine.warns;
    let (title, steps, after): (String, Vec<String>, &str) = match step {
        Step::Password(_) => (
            "Your Mac asks for your password".into(),
            vec![
                "Type your Mac's password".into(),
                "Click Always Allow".into(),
            ],
            "It opens your browser's sign-in, on this Mac only.",
        ),
        Step::FullDisk if warns => (
            "Let YTFast read Safari".into(),
            vec![
                "Click + and choose YTFast".into(),
                "Click Bypass System Protections".into(),
            ],
            "This opens all your files to YTFast. It reads only Safari's YouTube \
             sign-in. Chrome and Firefox need less.",
        ),
        Step::FullDisk => (
            "Let YTFast read Safari".into(),
            vec![
                "Find YTFast in the list, or add it with +".into(),
                "Turn it on".into(),
            ],
            "This opens all your files to YTFast. It reads only Safari's YouTube \
             sign-in. Chrome and Firefox need less.",
        ),
        Step::Browser(_) => (
            "Sign in to YouTube Music".into(),
            vec![
                "Sign in with your Premium account".into(),
                "Come back with the button here".into(),
            ],
            "",
        ),
    };
    ui.label(
        egui::RichText::new(title)
            .font(theme::bold(18.0))
            .color(PALETTE.text),
    );
    ui.add_space(12.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(SCENE * (width / SCENE.x), Sense::hover());
    let scene = Scene::new(ui, rect);
    let second = match step {
        Step::Password(browser) => password_box(&scene, browser, t),
        Step::FullDisk => settings_window(&scene, warns, t),
        Step::Browser(browser) => browser_window(&scene, browser, t),
    };
    ui.add_space(14.0);
    for (at, words) in steps.iter().enumerate() {
        step_line(ui, at + 1, words, (at == 1) == second);
        ui.add_space(8.0);
    }
    if !after.is_empty() {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(after)
                .font(theme::regular(12.5))
                .color(PALETTE.dim),
        );
    }
    if let Step::Browser(_) = step {
        ui.add_space(4.0);
        if theme::pill_button(ui, "I've signed in", true).clicked() {
            app.act(Action::SignIn);
        }
    }
    theme::repaint_in(ui.ctx(), std::time::Duration::from_millis(33));
}

/// The mark and the name, so it is plain whose window this is, and Close.
fn top(app: &App, ui: &mut egui::Ui) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let mark = Rect::from_min_size(row.min + vec2(0.0, 1.0), Vec2::splat(20.0));
    theme::paint_logo(ui, mark);
    ui.painter().text(
        pos2(mark.right() + 8.0, row.center().y),
        Align2::LEFT_CENTER,
        "YTFast",
        theme::bold(13.5),
        PALETTE.text,
    );
    let close = Rect::from_center_size(row.right_center() - vec2(9.0, 0.0), Vec2::splat(26.0));
    let response = ui.interact(close, ui.id().with("close"), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Close the guide")
    });
    theme::pointing(ui, &response);
    let tint = if response.hovered() {
        PALETTE.text
    } else {
        PALETTE.dim
    };
    theme::paint_icon(ui, Icon::Close, close, 18.0, tint);
    if response.clicked() {
        app.act(Action::CloseGuide);
    }
}

fn finished(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(34.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 36.0, GREEN);
        theme::paint_icon(ui, Icon::Check, rect, 44.0, Color32::WHITE);
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("All set. Signing in...")
                .font(theme::bold(18.0))
                .color(PALETTE.text),
        );
        ui.add_space(34.0);
    });
}

/// A step under the picture; the one the picture is at is lit.
fn step_line(ui: &mut egui::Ui, number: usize, words: &str, lit: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (disc, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
        let (fill, ink) = if lit {
            (PALETTE.text, PALETTE.ink)
        } else {
            (PALETTE.surface, PALETTE.secondary)
        };
        ui.painter().circle_filled(disc.center(), 11.0, fill);
        ui.painter().text(
            disc.center(),
            Align2::CENTER_CENTER,
            number.to_string(),
            theme::bold(12.5),
            ink,
        );
        let color = if lit { PALETTE.text } else { PALETTE.secondary };
        ui.add(
            egui::Label::new(
                egui::RichText::new(words)
                    .font(theme::medium(14.0))
                    .color(color),
            )
            .wrap(),
        );
    });
}

/// A picture being drawn: places in it are in [`SCENE`]'s measure.
struct Scene<'a> {
    ui: &'a egui::Ui,
    painter: egui::Painter,
    rect: Rect,
    scale: f32,
}

impl<'a> Scene<'a> {
    fn new(ui: &'a egui::Ui, rect: Rect) -> Self {
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, CornerRadius::same(12), DESK);
        Self {
            ui,
            painter,
            rect,
            scale: rect.width() / SCENE.x,
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.scale
    }

    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.scale)
    }

    fn fill(&self, area: Rect, round: f32, color: Color32) {
        let round = CornerRadius::same((round * self.scale) as u8);
        self.painter.rect_filled(area, round, color);
    }

    /// A window of the Mac's: a soft shadow, and its sheet.
    fn sheet(&self, area: Rect, round: f32) {
        for (grow, shade) in [(5.0, 14), (3.0, 20), (1.0, 34)] {
            let shadow = area
                .expand(grow * self.scale)
                .translate(vec2(0.0, 2.0 * self.scale));
            self.fill(shadow, round + grow, Color32::from_black_alpha(shade));
        }
        self.fill(area, round, SHEET);
    }

    fn words(&self, at: Pos2, anchor: Align2, text: &str, size: f32, bold: bool, color: Color32) {
        let font = if bold {
            theme::bold(size * self.scale)
        } else {
            theme::regular(size * self.scale)
        };
        self.painter.text(at, anchor, text, font, color);
    }

    /// A button in the Mac's own colours, so the picture is of what is on
    /// the screen: `blue` is the one the Mac would rather have pressed.
    fn button(&self, area: Rect, text: &str, blue: bool) {
        let (fill, ink) = if blue {
            (BLUE, Color32::WHITE)
        } else {
            (GREY, INK)
        };
        self.fill(area, 5.0, fill);
        self.words(area.center(), Align2::CENTER_CENTER, text, 8.5, false, ink);
    }

    /// The ring round what to press, and one that leaves it as the pointer
    /// presses it (`pressed` from 0 to 1).
    fn ring(&self, area: Rect, round: f32, pressed: f32) {
        let line = |grow: f32, color: Color32| {
            self.painter.rect_stroke(
                area.expand(grow * self.scale),
                CornerRadius::same(((round + grow) * self.scale) as u8),
                Stroke::new(2.0 * self.scale, color),
                StrokeKind::Outside,
            );
        };
        line(1.5, HERE);
        if pressed > 0.0 && pressed < 1.0 {
            line(1.5 + 8.0 * pressed, HERE.gamma_multiply(1.0 - pressed));
        }
    }

    /// The pointer, its tip at `tip`; smaller while it presses.
    fn pointer(&self, tip: Pos2, pressing: bool) {
        let size = if pressing { 0.86 } else { 1.0 } * self.scale * 1.15;
        let shape: Vec<Pos2> = [
            (0.0, 0.0),
            (0.0, 14.0),
            (3.4, 11.0),
            (5.8, 16.0),
            (8.0, 15.0),
            (5.7, 10.2),
            (10.2, 10.0),
        ]
        .iter()
        .map(|&(x, y)| tip + vec2(x, y) * size)
        .collect();
        // (Not convex: painted in the two parts that are.)
        let arrow = vec![shape[0], shape[1], shape[2], shape[5], shape[6]];
        let stem = vec![shape[2], shape[3], shape[4], shape[5]];
        for part in [stem, arrow] {
            self.painter.add(egui::Shape::convex_polygon(
                part,
                Color32::BLACK,
                Stroke::NONE,
            ));
        }
        self.painter.add(egui::Shape::closed_line(
            shape,
            Stroke::new(1.3 * self.scale, Color32::WHITE),
        ));
    }
}

/// How far `t` is from `from` to `to`, eased.
fn part(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The Mac's password box: the password typed, then Always Allow pressed.
/// True once it is at the second step.
fn password_box(scene: &Scene<'_>, browser: Browser, t: f32) -> bool {
    let sheet = scene.area(38.0, 12.0, 224.0, 148.0);
    scene.sheet(sheet, 11.0);
    let lock = scene.area(52.0, 24.0, 34.0, 34.0);
    scene.fill(lock, 8.0, Color32::from_rgb(112, 116, 128));
    theme::paint_icon(
        scene.ui,
        Icon::Lock,
        lock,
        21.0 * scene.scale,
        Color32::WHITE,
    );
    let logo = Rect::from_center_size(lock.right_bottom(), Vec2::splat(17.0 * scene.scale));
    paint_browser(scene.ui, browser, logo);
    let key = browser.safe_storage().unwrap_or("Safe Storage");
    scene.words(
        scene.at(98.0, 26.0),
        Align2::LEFT_TOP,
        "security wants to use",
        9.0,
        false,
        INK,
    );
    let key = format!("\u{201c}{key}\u{201d}");
    scene.words(scene.at(98.0, 39.0), Align2::LEFT_TOP, &key, 9.0, true, INK);
    scene.words(
        scene.at(52.0, 82.0),
        Align2::LEFT_CENTER,
        "Password:",
        8.5,
        false,
        INK,
    );
    let field = scene.area(98.0, 73.0, 150.0, 18.0);
    scene.fill(field, 5.0, Color32::WHITE);
    let typing = t < 0.42;
    scene.painter.rect_stroke(
        field,
        CornerRadius::same(5),
        Stroke::new(
            if typing { 2.0 } else { 1.0 } * scene.scale,
            if typing { BLUE } else { GREY },
        ),
        StrokeKind::Inside,
    );
    let typed = (((t - 0.06) / 0.30).clamp(0.0, 1.0) * 9.0) as usize;
    for dot in 0..typed {
        scene.painter.circle_filled(
            scene.at(107.0 + dot as f32 * 8.0, 82.0),
            2.3 * scene.scale,
            INK,
        );
    }
    let pressed = part(t, 0.68, 0.84);
    let target = scene.area(50.0, 124.0, 78.0, 20.0);
    scene.button(target, "Always Allow", false);
    scene.button(scene.area(150.0, 124.0, 46.0, 20.0), "Deny", false);
    scene.button(scene.area(202.0, 124.0, 46.0, 20.0), "Allow", true);
    if !typing {
        scene.ring(target, 5.0, pressed);
    }
    let way = part(t, 0.42, 0.66);
    let from = scene.at(228.0, 104.0);
    scene.pointer(from.lerp(target.center(), way), (0.68..0.76).contains(&t));
    !typing
}

/// System Settings at Full Disk Access: YTFast added, then allowed.
fn settings_window(scene: &Scene<'_>, warns: bool, t: f32) -> bool {
    let window = scene.area(20.0, 12.0, 260.0, 150.0);
    scene.sheet(window, 11.0);
    let side = scene.area(20.0, 12.0, 74.0, 150.0);
    scene.fill(side, 11.0, SIDE);
    for (at, color) in [
        Color32::from_rgb(255, 95, 87),
        Color32::from_rgb(254, 188, 46),
        Color32::from_rgb(40, 200, 64),
    ]
    .into_iter()
    .enumerate()
    {
        let dot = scene.at(31.0 + at as f32 * 9.0, 23.0);
        scene.painter.circle_filled(dot, 3.0 * scene.scale, color);
    }
    for row in 0..6 {
        let y = 38.0 + row as f32 * 18.0;
        let chosen = row == 3;
        if chosen {
            scene.fill(scene.area(25.0, y - 4.0, 64.0, 16.0), 4.0, GREY);
        }
        let tint = if chosen {
            BLUE
        } else {
            Color32::from_gray(170)
        };
        scene.fill(scene.area(29.0, y - 0.5, 9.0, 9.0), 2.5, tint);
        scene.fill(
            scene.area(43.0, y + 2.0, 38.0, 4.0),
            2.0,
            Color32::from_gray(180),
        );
    }
    scene.words(
        scene.at(104.0, 24.0),
        Align2::LEFT_CENTER,
        "Full Disk Access",
        10.0,
        true,
        INK,
    );
    let list = scene.area(104.0, 40.0, 166.0, 110.0);
    scene.fill(list, 7.0, Color32::WHITE);
    let here = part(t, 0.30, 0.38);
    let row = |y: f32| scene.at(114.0, y);
    for y in [54.0, 74.0] {
        scene.fill(
            scene.area(112.0, y - 6.0, 12.0, 12.0),
            3.0,
            Color32::from_gray(190),
        );
        scene.fill(
            scene.area(130.0, y - 2.0, 52.0, 4.0),
            2.0,
            Color32::from_gray(200),
        );
        scene.fill(scene.area(246.0, y - 4.5, 16.0, 9.0), 4.5, GREY);
    }
    let second = t >= 0.46;
    if here > 0.0 {
        let y = 94.0;
        theme::paint_logo(scene.ui, scene.area(112.0, y - 6.0, 12.0, 12.0));
        scene.words(
            row(y) + vec2(16.0 * scene.scale, 0.0),
            Align2::LEFT_CENTER,
            "YTFast",
            9.0,
            true,
            INK,
        );
        let on = if warns { t > 0.86 } else { t > 0.72 };
        let switch = scene.area(246.0, y - 4.5, 16.0, 9.0);
        scene.fill(switch, 4.5, if on { BLUE } else { GREY });
        let knob = if on { 257.5 } else { 250.5 };
        scene
            .painter
            .circle_filled(scene.at(knob, y), 3.4 * scene.scale, Color32::WHITE);
    }
    // The + under the list.
    let plus = scene.area(110.0, 130.0, 15.0, 15.0);
    scene.fill(plus, 4.0, GREY);
    theme::paint_icon(scene.ui, Icon::Plus, plus, 12.0 * scene.scale, INK);
    if !second {
        scene.ring(plus, 4.0, part(t, 0.22, 0.36));
    }
    let start = scene.at(196.0, 122.0);
    if !second {
        let way = part(t, 0.04, 0.20);
        scene.pointer(start.lerp(plus.center(), way), (0.22..0.28).contains(&t));
        return false;
    }
    if !warns {
        scene.ring(scene.area(246.0, 89.5, 16.0, 9.0), 4.5, part(t, 0.68, 0.82));
        let switch = scene.at(254.0, 94.0);
        let way = part(t, 0.48, 0.66);
        scene.pointer(plus.center().lerp(switch, way), (0.68..0.76).contains(&t));
        return true;
    }
    if t < 0.88 {
        scene.fill(window, 11.0, Color32::from_black_alpha(70));
        scene.sheet(scene.area(48.0, 34.0, 204.0, 106.0), 11.0);
        theme::paint_logo(scene.ui, scene.area(139.0, 44.0, 22.0, 22.0));
        scene.fill(
            scene.area(84.0, 75.0, 132.0, 5.0),
            2.5,
            Color32::from_gray(90),
        );
        scene.fill(scene.area(74.0, 87.0, 152.0, 4.0), 2.0, GREY);
        scene.fill(scene.area(94.0, 95.0, 112.0, 4.0), 2.0, GREY);
        let target = scene.area(56.0, 112.0, 120.0, 19.0);
        scene.button(target, "Bypass System Protections", false);
        scene.button(scene.area(182.0, 112.0, 62.0, 19.0), "Choose Folder", true);
        scene.ring(target, 5.0, part(t, 0.72, 0.86));
        let way = part(t, 0.52, 0.70);
        let tip = target.center() + vec2(28.0, 3.0) * scene.scale;
        scene.pointer(plus.center().lerp(tip, way), (0.72..0.79).contains(&t));
    }
    true
}

/// The browser at music.youtube.com: Sign in pressed, and the account there.
fn browser_window(scene: &Scene<'_>, browser: Browser, t: f32) -> bool {
    let window = scene.area(20.0, 14.0, 260.0, 146.0);
    scene.sheet(window, 10.0);
    paint_browser(scene.ui, browser, scene.area(29.0, 20.0, 15.0, 15.0));
    let address = scene.area(54.0, 20.0, 190.0, 15.0);
    scene.fill(address, 7.5, SIDE);
    let words = "music.youtube.com";
    scene.words(
        address.center(),
        Align2::CENTER_CENTER,
        words,
        8.5,
        false,
        INK,
    );
    let page = scene.area(20.0, 41.0, 260.0, 119.0);
    scene.painter.rect_filled(
        page,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: (10.0 * scene.scale) as u8,
            se: (10.0 * scene.scale) as u8,
        },
        Color32::from_gray(12),
    );
    for card in 0..4 {
        let x = 34.0 + card as f32 * 60.0;
        let tint = [
            Color32::from_rgb(196, 78, 96),
            Color32::from_rgb(84, 122, 196),
            Color32::from_rgb(92, 160, 120),
            Color32::from_rgb(190, 140, 74),
        ][card];
        scene.fill(
            scene.area(x, 78.0, 50.0, 50.0),
            4.0,
            tint.gamma_multiply(0.75),
        );
        scene.fill(scene.area(x, 134.0, 38.0, 4.0), 2.0, Color32::from_gray(70));
    }
    let second = t >= 0.55;
    let button = scene.area(222.0, 49.0, 46.0, 17.0);
    if second {
        let face = scene.at(258.0, 57.5);
        scene.painter.circle_filled(face, 9.0 * scene.scale, GREEN);
        let tick = Rect::from_center_size(face, Vec2::splat(14.0 * scene.scale));
        theme::paint_icon(
            scene.ui,
            Icon::Check,
            tick,
            12.0 * scene.scale,
            Color32::WHITE,
        );
        return true;
    }
    scene.fill(button, 8.5, Color32::WHITE);
    scene.words(
        button.center(),
        Align2::CENTER_CENTER,
        "Sign in",
        8.5,
        true,
        INK,
    );
    scene.ring(button, 8.5, part(t, 0.34, 0.50));
    let way = part(t, 0.06, 0.32);
    let from = scene.at(150.0, 120.0);
    scene.pointer(from.lerp(button.center(), way), (0.34..0.41).contains(&t));
    false
}
