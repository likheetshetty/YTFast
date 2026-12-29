//! The guide: the small window that shows what to press in the Mac's own
//! questions, and in the browser.

use super::*;
use crate::app::guide::{Step, beside};

fn mac() -> Machine {
    Machine {
        only_firefox: false,
        found: vec![Browser::Chrome, Browser::Firefox, Browser::Safari],
        ..Machine::default()
    }
}

/// On a computer `machine`, `browser` chosen and nobody signed in.
fn choosing(machine: Machine, browser: Browser) -> Harness {
    let mut h = Harness::new();
    h.app.machine = machine;
    h.app.auth = Auth::Choosing { browser };
    h
}

fn sign_ins(h: &mut Harness) -> usize {
    h.requests()
        .iter()
        .filter(|request| matches!(request, Request::SignIn(_)))
        .count()
}

fn step(h: &Harness) -> Option<Step> {
    h.app.guide.as_ref().map(|guide| guide.step)
}

fn reading(browser: Browser) -> Event {
    Event::Progress(crate::backend::reading(browser))
}

/// The Mac asks for a password while the sign-in of Chrome, Edge or Brave
/// is read: the guide comes a moment after that begins, and goes as soon as
/// it is over, whichever way.
#[test]
fn the_password_box_has_its_guide_while_it_may_show() {
    let ends: [fn() -> Event; 3] = [
        || Event::Progress("Opening YouTube Music...".into()),
        || Event::SignInFailed("no".into()),
        || Event::SignedIn {
            name: "A".into(),
            handle: None,
            photo: None,
            id: None,
        },
    ];
    for end in ends {
        let mut h = choosing(mac(), Browser::Chrome);
        h.act(Action::SignIn);
        assert_eq!(step(&h), None, "a helper may be downloading first");
        h.answer(reading(Browser::Chrome));
        assert_eq!(step(&h), Some(Step::Password(Browser::Chrome)));
        let guide = h.app.guide.as_ref().unwrap();
        assert!(
            !guide.shows(guide.since),
            "a Mac that asks nothing sees none"
        );
        assert!(guide.shows(guide.since + Duration::from_secs(2)));
        h.answer(end());
        assert_eq!(step(&h), None);
    }
}

/// A browser used before was allowed: its guide waits longer, for the Mac
/// that asks each time all the same.
#[test]
fn a_browser_used_before_has_a_later_guide() {
    let mut h = choosing(mac(), Browser::Chrome);
    h.app.settings.browser = Some(Browser::Chrome.label().into());
    h.act(Action::SignIn);
    h.answer(reading(Browser::Chrome));
    let guide = h.app.guide.as_ref().unwrap();
    assert!(!guide.shows(guide.since + Duration::from_secs(2)));
    assert!(guide.shows(guide.since + Duration::from_secs(5)));
}

#[test]
fn nothing_to_allow_has_no_guide() {
    let windows = Machine {
        only_firefox: true,
        found: vec![Browser::Firefox],
        ..Machine::default()
    };
    for machine in [mac(), windows] {
        let mut h = choosing(machine, Browser::Firefox);
        h.act(Action::SignIn);
        h.answer(reading(Browser::Firefox));
        assert_eq!(step(&h), None);
    }
}

/// Safari's sign-in needs Full Disk Access: YTFast shows how before it
/// tries, watches for it, says so when it is there, and signs in by itself.
#[test]
fn full_disk_access_is_watched_for_and_then_signs_in() {
    let mut h = choosing(mac(), Browser::Safari);
    h.app.full_disk = || Some(false);
    h.act(Action::SignIn);
    assert_eq!(sign_ins(&mut h), 0, "it could only fail");
    assert_eq!(step(&h), Some(Step::FullDisk));
    let now = Instant::now();
    h.app.tend_guide(now + Duration::from_secs(2));
    assert!(h.app.guide.as_ref().unwrap().done.is_none());

    h.app.full_disk = || Some(true);
    let given = now + Duration::from_secs(4);
    h.app.tend_guide(given);
    assert!(h.app.guide.as_ref().unwrap().done.is_some(), "it says so");
    assert_eq!(sign_ins(&mut h), 0);
    h.app.tend_guide(given + Duration::from_secs(3));
    assert_eq!(step(&h), None);
    assert_eq!(sign_ins(&mut h), 1);
}

#[test]
fn safari_with_full_disk_access_signs_in_at_once() {
    for allowed in [(|| Some(true)) as fn() -> Option<bool>, || None] {
        let mut h = choosing(mac(), Browser::Safari);
        h.app.full_disk = allowed;
        h.act(Action::SignIn);
        assert_eq!(sign_ins(&mut h), 1);
        assert_eq!(step(&h), None);
    }
}

/// music.youtube.com opened to sign in there: the guide waits over the
/// browser, and its button carries on, with no way back to YTFast to find.
#[test]
fn signing_in_in_the_browser_is_guided_back() {
    let mut h = choosing(mac(), Browser::Firefox);
    h.act(Action::OpenMusicIn(Browser::Firefox));
    assert_eq!(step(&h), Some(Step::Browser(Browser::Firefox)));
    h.app.tend_guide(Instant::now() + Duration::from_secs(600));
    assert!(h.app.guide.is_some(), "signing in may take a while");
    h.act(Action::SignIn);
    assert_eq!(sign_ins(&mut h), 1);
    assert_eq!(step(&h), None);
}

#[test]
fn the_guide_can_be_closed_and_leaves_with_another_choice() {
    let mut h = choosing(mac(), Browser::Safari);
    h.app.full_disk = || Some(false);
    h.act(Action::OpenFullDiskAccess);
    h.act(Action::CloseGuide);
    assert_eq!(step(&h), None);
    h.act(Action::OpenFullDiskAccess);
    h.act(Action::ChooseBrowser(Browser::Firefox));
    assert_eq!(step(&h), None);
}

/// Beside the window it explains, never over it while there is room: a
/// guide over the button to press is worse than none.
#[test]
fn the_guide_stands_beside_the_settings_window() {
    let screen = egui::vec2(1440.0, 900.0);
    let size = egui::vec2(340.0, 400.0);
    let window =
        |x: f32, y: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(720.0, 620.0));
    for at in [
        window(100.0, 80.0),
        window(700.0, 80.0),
        window(360.0, 200.0),
    ] {
        let guide = egui::Rect::from_min_size(beside(Some(at), screen, size), size);
        assert!(!guide.intersects(at), "{guide:?} over {at:?}");
        assert!(
            egui::Rect::from_min_size(egui::Pos2::ZERO, screen).contains_rect(guide),
            "{guide:?} is off the screen"
        );
    }
    // No window to stand beside, or no room beside it: the top right corner.
    let corner = egui::pos2(1440.0 - 340.0 - 24.0, 48.0);
    assert_eq!(beside(None, screen, size), corner);
    let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, screen);
    assert_eq!(beside(Some(whole), screen, size), corner);
}

/// The guide's window opening leaves the letters of YTFast's own alone. Both
/// are drawn from one picture, which egui begins anew when a window says that
/// it may be of another width: a second window says so of itself.
#[test]
fn a_second_window_keeps_the_letters_of_the_first() {
    // (Stands in for eframe, which opens a window of its own for it.)
    egui::Context::set_immediate_viewport_renderer(|ctx, viewport| {
        let mut draw = viewport.viewport_ui_cb;
        let input = egui::RawInput {
            viewport_id: viewport.ids.this,
            viewports: std::iter::once((viewport.ids.this, egui::ViewportInfo::default()))
                .collect(),
            max_texture_side: Some(16384),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| draw(ui)).textures_delta.clear();
    });
    let widths = |one_sheet: bool| {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        if one_sheet {
            ctx.add_plugin(crate::views::guide::OneSheet);
        }
        let input = egui::RawInput {
            max_texture_side: Some(4096),
            ..Default::default()
        };
        let mut widths = Vec::new();
        ctx.run_ui(input, |ui| {
            ui.label("YTFast");
            let width = |ui: &egui::Ui| ui.ctx().fonts(|fonts| fonts.font_image_size()[0]);
            widths.push(width(ui));
            ui.ctx().show_viewport_immediate(
                egui::ViewportId::from_hash_of("second"),
                egui::ViewportBuilder::default(),
                |ui, _| {
                    ui.label("Always Allow");
                },
            );
            widths.push(width(ui));
        })
        .textures_delta
        .clear();
        widths
    };
    assert_ne!(
        widths(false)[0],
        widths(false)[1],
        "egui no longer needs it"
    );
    assert_eq!(widths(true)[0], widths(true)[1]);
}
