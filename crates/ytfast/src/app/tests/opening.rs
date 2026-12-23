//! YTFast opened with what the last run saw, while the sign-in is read.

use super::*;
use crate::opening::{Account, Seen};

fn home(shelves: &[&str]) -> Page {
    Page {
        sections: shelves
            .iter()
            .map(|title| Section {
                title: (*title).into(),
                items: vec![Item::Track(song(title))],
                ..Section::default()
            })
            .collect(),
        ..Page::default()
    }
}

fn account(name: &str) -> Account {
    Account {
        name: name.into(),
        handle: Some(format!("@{name}")),
        ..Account::default()
    }
}

fn signed_in(name: &str) -> Event {
    Event::SignedIn {
        name: name.into(),
        handle: Some(format!("@{name}")),
        photo: None,
        id: None,
    }
}

/// A start: Firefox's sign-in under way, "a" and "b" on the last Home.
fn started() -> Harness {
    let mut h = Harness::new();
    h.app.auth = Auth::Working {
        browser: Browser::Firefox,
        progress: String::new(),
    };
    h.app.left_off = Some(LeftOff {
        tracks: vec![song("left")],
        ..LeftOff::default()
    });
    h.app.open_as_last_seen(Seen {
        account: account("me"),
        home: home(&["a", "b"]),
        library: home(&["lists"]),
    });
    h
}

fn shelves(h: &Harness) -> Vec<&str> {
    match h.app.pages.get(&Route::Home) {
        Some(Loadable::Ready(page)) => page.sections.iter().map(|s| s.title.as_str()).collect(),
        _ => panic!("no Home"),
    }
}

fn load_of(h: &Harness, route: &Route) -> u64 {
    h.app.page_loads[route]
}

fn home_arrives(h: &mut Harness, shelves: &[&str]) {
    let load = load_of(h, &Route::Home);
    h.answer(Event::Page(Route::Home, load, Ok(home(shelves))));
}

/// The start of a drawn frame at `time`, with the pointer moving or not.
fn frame_at(h: &mut Harness, time: f64, pointer: Option<egui::Pos2>) {
    let input = egui::RawInput {
        time: Some(time),
        events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
        ..egui::RawInput::default()
    };
    let app = &mut h.app;
    let mut output = h.ctx.run_ui(input, |ui| app.show_new_home(ui.ctx()));
    output.textures_delta.clear();
}

#[test]
fn a_start_shows_the_last_home_and_song_at_once() {
    let mut h = started();
    assert!(matches!(&h.app.auth, Auth::SignedIn { name, .. } if name == "me"));
    assert_eq!(shelves(&h), ["a", "b"]);
    assert_eq!(h.app.playback.state, PlayState::LeftOff);
    let asked: Vec<Route> = h
        .requests()
        .into_iter()
        .filter_map(|r| match r {
            Request::Page { route, .. } => Some(route),
            _ => None,
        })
        .collect();
    assert_eq!(asked, [Route::Home, Route::Library], "once each");
    // The new pages come, before or after YouTube says whose they are.
    home_arrives(&mut h, &["c"]);
    assert_eq!(shelves(&h), ["c"]);
    assert!(
        h.requests()
            .iter()
            .all(|r| !matches!(r, Request::KeepSeen(_)))
    );
    h.answer(signed_in("me"));
    assert!(h.app.returning.is_none());
    assert_eq!(shelves(&h), ["c"]);
    assert!(
        !h.requests()
            .iter()
            .any(|r| matches!(r, Request::Page { .. })),
        "nothing is asked for twice"
    );
    let load = load_of(&h, &Route::Library);
    h.answer(Event::Page(Route::Library, load, Ok(home(&["new lists"]))));
    let kept = h.requests().into_iter().find_map(|r| match r {
        Request::KeepSeen(seen) => Some(seen),
        _ => None,
    });
    let kept = kept.expect("kept for the next start");
    assert_eq!(kept.account, account("me"));
    assert_eq!(kept.home, home(&["c"]));
    assert_eq!(kept.library, home(&["new lists"]));
}

/// A like and a report made before YouTube said whose account it is go
/// once it has; with another account signed in, they never go, and nothing
/// of the first one stays.
#[test]
fn changes_wait_until_the_account_is_known() {
    let changes = |h: &mut Harness| {
        h.requests()
            .iter()
            .filter(|r| matches!(r, Request::Edit(_) | Request::Report(_)))
            .count()
    };
    for (name, sent) in [("me", 2), ("another", 0)] {
        let mut h = started();
        h.act(Action::Rate("a".into(), LikeState::Liked));
        h.app.send_to_account(Request::Report("x".into()));
        assert_eq!(h.app.like_of(&song("a")), LikeState::Liked, "shown");
        assert_eq!(changes(&mut h), 0, "held");
        h.answer(signed_in(name));
        assert_eq!(changes(&mut h), sent, "{name}");
        let same = sent > 0;
        assert_eq!(h.app.like_of(&song("a")) == LikeState::Liked, same);
        assert_eq!(
            matches!(h.app.pages.get(&Route::Home), Some(Loadable::Ready(_))),
            same
        );
        // From then on they go at once.
        h.act(Action::Rate("b".into(), LikeState::Liked));
        assert_eq!(changes(&mut h), 1);
    }
}

#[test]
fn a_sign_in_that_fails_shows_the_sign_in_screen() {
    let mut h = started();
    // Asked for with a sign-in that is no longer good: its own answer says
    // so, with what can be done.
    h.answer(Event::SignedOut);
    assert!(matches!(h.app.auth, Auth::SignedIn { .. }));
    h.answer(Event::SignInFailed("no".into()));
    assert!(matches!(
        &h.app.auth,
        Auth::Failed { browser: Browser::Firefox, message } if message == "no"
    ));
    // Signed in after all: everything afresh.
    h.act(Action::SignIn);
    h.requests();
    h.answer(signed_in("me"));
    assert!(matches!(
        h.app.pages.get(&Route::Home),
        Some(Loadable::Loading)
    ));
    // A helper to download first is said on the sign-in's own screen.
    let mut h = started();
    h.answer(Event::Installing("Downloading".into()));
    assert!(matches!(&h.app.auth, Auth::Working { progress, .. } if progress == "Downloading"));
}

#[test]
fn sign_out_while_the_sign_in_is_read() {
    let mut h = started();
    h.act(Action::Rate("a".into(), LikeState::Liked));
    h.act(Action::SignOut);
    assert!(h.app.returning.is_none() && h.app.held.is_empty());
    assert!(matches!(h.app.auth, Auth::Choosing { .. }));
    assert!(h.app.pages.is_empty());
    // An answer that crossed with it changes nothing.
    h.answer(signed_in("me"));
    assert!(matches!(h.app.auth, Auth::Choosing { .. }));
    h.answer(Event::SignInFailed("late".into()));
    assert!(matches!(h.app.auth, Auth::Choosing { .. }));
}

/// The last run's Home that did not load anew stays, and is asked for again
/// as it is opened anew, the menu's playlists with it.
#[test]
fn a_home_that_did_not_load_is_asked_for_again() {
    let mut h = started();
    h.answer(signed_in("me"));
    for route in [Route::Home, Route::Library] {
        let load = load_of(&h, &route);
        h.answer(Event::Page(route, load, Err("no".into())));
    }
    assert_eq!(shelves(&h), ["a", "b"]);
    assert!(h.app.notice.is_some());
    h.requests();
    h.act(Action::Navigate(Route::Settings));
    h.act(Action::Navigate(Route::Home));
    let asked = h.requests().into_iter().filter_map(|r| match r {
        Request::Page { route, .. } => Some(route),
        _ => None,
    });
    assert_eq!(asked.collect::<Vec<_>>(), [Route::Home, Route::Library]);
    home_arrives(&mut h, &["c"]);
    assert_eq!(shelves(&h), ["c"]);
    assert!(!h.app.last_runs.contains(&Route::Home));
}

/// A card pressed stays the one that opens, though the new Home came
/// between the press and the release.
#[test]
fn a_press_opens_what_was_pressed() {
    let mut h = started();
    let at = egui::pos2(100.0, 100.0);
    frame_at(&mut h, 1.0, Some(at));
    let button = |h: &mut Harness, time: f64, pressed: bool| {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
            ..egui::RawInput::default()
        };
        let app = &mut h.app;
        let mut output = h.ctx.run_ui(input, |ui| app.show_new_home(ui.ctx()));
        output.textures_delta.clear();
    };
    button(&mut h, 5.0, true);
    home_arrives(&mut h, &["c"]);
    button(&mut h, 5.1, false);
    assert_eq!(shelves(&h), ["a", "b"], "as it is let go");
    frame_at(&mut h, 5.2, None);
    assert_eq!(shelves(&h), ["c"]);
}

/// What the listener wants to see no more is not there at the next start.
#[test]
fn a_hidden_card_is_not_kept() {
    let mut h = started();
    h.answer(signed_in("me"));
    home_arrives(&mut h, &["c", "d"]);
    let load = load_of(&h, &Route::Library);
    h.answer(Event::Page(Route::Library, load, Ok(home(&["lists"]))));
    h.requests();
    let key = item_key(&Item::Track(song("c"))).expect("a key");
    h.act(Action::Hide {
        key,
        token: "t".into(),
        said: "Gone".into(),
    });
    let kept = h.requests().into_iter().find_map(|r| match r {
        Request::KeepSeen(seen) => Some(seen.home),
        _ => None,
    });
    assert_eq!(kept, Some(home(&["d"])));
}

/// Radar's station left by one account does not go on for another.
#[test]
fn a_station_is_its_accounts_own() {
    for (name, goes_on) in [("me", true), ("another", false)] {
        let mut h = Harness::new();
        h.app.auth = Auth::Working {
            browser: Browser::Firefox,
            progress: String::new(),
        };
        h.app.left_off = Some(LeftOff {
            tracks: vec![song("left")],
            radar: vec![("left".into(), RadarKind::New, "New for you".into())],
            ..LeftOff::default()
        });
        h.app.open_as_last_seen(Seen {
            account: account("me"),
            home: home(&["a"]),
            library: home(&["lists"]),
        });
        assert!(h.app.station_playing().is_some());
        h.answer(signed_in(name));
        assert_eq!(h.app.station_playing().is_some(), goes_on, "{name}");
    }
}

/// A sign-in that takes long is said for as long as it does.
#[test]
fn a_slow_sign_in_is_said() {
    let mut h = started();
    let ctx = h.ctx.clone();
    h.app.say_still_signing_in(&ctx);
    assert!(h.app.notice.is_none());
    h.app.returning_since = Instant::now().checked_sub(SIGN_IN_SLOW).unwrap();
    h.app.say_still_signing_in(&ctx);
    assert!(h.app.notice.is_some());
    h.answer(signed_in("me"));
    h.app.notice = None;
    h.app.say_still_signing_in(&ctx);
    assert!(h.app.notice.is_none());
}

/// A card must not turn into another under a pointer about to press it.
#[test]
fn the_new_home_waits_while_the_pointer_moves() {
    let mut h = started();
    frame_at(&mut h, 1.0, Some(egui::pos2(100.0, 100.0)));
    home_arrives(&mut h, &["c"]);
    assert_eq!(shelves(&h), ["a", "b"]);
    // The next part of a page not shown yet is not asked for.
    h.requests();
    h.act(Action::MoreResults(Route::Home));
    assert!(h.requests().is_empty());
    frame_at(&mut h, 1.5, Some(egui::pos2(120.0, 100.0)));
    frame_at(&mut h, 2.9, None);
    assert_eq!(shelves(&h), ["a", "b"]);
    frame_at(&mut h, 3.1, None);
    assert_eq!(shelves(&h), ["c"]);
    h.act(Action::MoreResults(Route::Home));
    assert_eq!(h.requests().len(), 1);

    // One that shows the same takes its place at once, for its menus.
    frame_at(&mut h, 4.0, Some(egui::pos2(100.0, 100.0)));
    h.app.refresh(Route::Home);
    home_arrives(&mut h, &["c"]);
    assert!(h.app.new_home.is_none());

    // Another page opened: no need to wait.
    h.app.refresh(Route::Home);
    home_arrives(&mut h, &["d"]);
    assert_eq!(shelves(&h), ["c"]);
    h.act(Action::Navigate(Route::Explore));
    frame_at(&mut h, 4.1, Some(egui::pos2(120.0, 100.0)));
    assert_eq!(shelves(&h), ["d"]);
}

/// Scrolled down, what shows stays and the new shelves follow; back at the
/// top, the new Home shows whole, with what came after it.
#[test]
fn a_home_scrolled_down_goes_on_with_the_new_shelves() {
    let mut h = started();
    h.app.page_offset.set(300.0);
    frame_at(&mut h, 1.0, None);
    home_arrives(&mut h, &["c", "b"]);
    frame_at(&mut h, 1.1, None);
    assert_eq!(shelves(&h), ["a", "b", "c"]);
    let load = load_of(&h, &Route::Home);
    h.requests();
    h.act(Action::MoreResults(Route::Home));
    assert_eq!(h.requests().len(), 1);
    h.answer(Event::MoreSections {
        route: Route::Home,
        load,
        sections: home(&["a", "d"]).sections,
        done: true,
    });
    assert_eq!(shelves(&h), ["a", "b", "c", "d"]);
    h.app.page_offset.set(0.0);
    frame_at(&mut h, 5.0, None);
    assert_eq!(shelves(&h), ["c", "b", "a", "d"]);
}

/// Home's next part is not asked for with the number of a loading that has
/// not come: there is nothing after that one yet, and it would count as all.
#[test]
fn the_next_part_waits_for_the_page() {
    let mut h = started();
    h.requests();
    h.act(Action::MoreResults(Route::Home));
    assert!(h.requests().is_empty());
    home_arrives(&mut h, &["c"]);
    h.requests();
    h.act(Action::MoreResults(Route::Home));
    assert_eq!(h.requests().len(), 1);
}
