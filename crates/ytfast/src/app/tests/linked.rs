//! One Radar on two computers, and Radar's playlist.

use super::*;
use crate::records::{Ask, How, Told};
use ytfast_core::radar::Listening;

fn asks(h: &mut Harness) -> Vec<Ask> {
    let asked = h.requests().into_iter();
    asked
        .filter_map(|r| match r {
            Request::Records { ask, .. } => Some(ask),
            _ => None,
        })
        .collect()
}

fn told(h: &mut Harness, others: Vec<Listening>) {
    h.answer(Event::Records(Told::Records {
        others,
        wrote: true,
    }));
}

/// Linked by a code, with the other computer's record there.
fn linked(others: Vec<Listening>) -> Harness {
    let mut h = Harness::new();
    h.play(&["here"]);
    at(&mut h, 199.0);
    h.act(Action::Next);
    let form = Linking {
        second: true,
        code: "ytfast-link-x".into(),
        ..Linking::default()
    };
    h.act(Action::OpenDialog(Dialog::Linking(Box::new(form))));
    h.requests();
    h.act(Action::Link);
    let asked = asks(&mut h);
    assert!(
        matches!(&asked[..], [Ask::Link { how: How::Code(_), record }] if record.knows("here"))
    );
    told(&mut h, others);
    h
}

fn other(id: &str) -> Listening {
    let mut record = Listening::default();
    let now = radar::now() - 3600;
    record.played(&song(id), 200.0, 200.0, radar::Ending::Finished, now);
    record
}

#[test]
fn what_the_other_computer_played_counts_and_stays_its_own() {
    let mut h = linked(vec![other("there")]);
    assert!(h.app.settings.linked && h.app.dialog.get_mut().is_none());
    assert!(h.app.listening.knows("here") && h.app.listening.knows("there"));
    // Only this computer's own is kept, and sent.
    assert!(!h.app.own_record().knows("there"));
    h.act(Action::Rate("here".into(), LikeState::Liked));
    h.app.sync_records();
    let asked = asks(&mut h);
    let [Ask::Sync { record: Some(sent) }] = &asked[..] else {
        panic!("not sent");
    };
    assert!(sent.knows("here") && !sent.knows("there"));
    assert_eq!(sent.ratings().len(), 1);
    assert_eq!(h.app.listening.ratings().len(), 1);
    // Unchanged since, it is only read.
    told(&mut h, vec![other("there")]);
    h.app.sync_records();
    assert!(matches!(&asks(&mut h)[..], [Ask::Sync { record: None }]));
    // Ended: this computer's alone.
    h.answer(Event::Records(Told::Unlinked { removed: true }));
    assert!(h.app.listening.knows("here") && !h.app.listening.knows("there"));
}

#[test]
fn a_failure_loses_nothing_and_a_start_without_a_network_knows_the_others() {
    let mut h = linked(vec![other("there")]);
    h.act(Action::Rate("here".into(), LikeState::Liked));
    h.app.sync_records();
    asks(&mut h);
    h.answer(Event::Records(Told::Failed(
        "Turso could not be reached.".into(),
    )));
    assert!(h.app.linked.problem.is_some());
    h.app.sync_records();
    assert!(matches!(&asks(&mut h)[..], [Ask::Sync { record: Some(_) }]));
    let (own, others) = (h.app.own_record().clone(), h.app.others().to_vec());
    let mut h = Harness::new();
    h.app.settings.linked = true;
    h.app.listening = own;
    h.app.take_up_linked(others);
    assert!(h.app.listening.knows("there") && !h.app.own_record().knows("there"));
}

/// A Forget from before, still in the file at the next start, would empty
/// the others.
#[test]
fn a_forget_from_before_is_saved_as_none() {
    let folder = tempfile::tempdir().unwrap();
    let files = || crate::radar_files::RadarFiles::at(folder.path().to_path_buf());
    let mut h = Harness::new();
    h.app.radar_files = Some(files());
    h.act(Action::ForgetListening);
    h.app.save_listening(true);
    assert!(files().listening().forgotten() > 0);
    h.act(Action::OpenDialog(Dialog::Linking(Box::default())));
    h.act(Action::Link);
    told(&mut h, Vec::new());
    assert_eq!(files().listening().forgotten(), 0);
}

#[test]
fn forgetting_there_forgets_here() {
    let mut forgot = other("there");
    let mut h = linked(vec![forgot.clone()]);
    forgot.forget(radar::now() + 5);
    told(&mut h, vec![forgot]);
    assert!(h.app.listening.is_empty() && h.app.own_record().is_empty());
}

#[test]
fn a_link_refused_says_why_and_links_nothing() {
    let mut h = Harness::new();
    let form = Linking {
        address: "x".into(),
        token: "secret".into(),
        ..Linking::default()
    };
    h.act(Action::OpenDialog(Dialog::Linking(Box::new(form))));
    h.act(Action::Link);
    h.answer(Event::Records(Told::Failed("No.".into())));
    assert!(!h.app.settings.linked);
    let Some(Dialog::Linking(form)) = h.app.dialog.get_mut() else {
        panic!("closed");
    };
    assert_eq!(form.problem.as_deref(), Some("No."));
    assert!(form.token.is_empty() && !format!("{form:?}").contains("secret"));
}

#[test]
fn radars_playlist_is_made_once_then_filled_again() {
    let mut h = Harness::new();
    h.app.radar = Some(made_radar(&["n1", "n2", "n3"]));
    let saves = |h: &mut Harness| {
        let asked = h.requests().into_iter();
        asked
            .filter_map(|r| match r {
                Request::RadarPlaylist {
                    playlist_id, songs, ..
                } => Some((playlist_id, songs.len())),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // Its playlists not there yet, one may have been made already.
    h.act(Action::SaveRadar);
    assert!(saves(&mut h).is_empty());
    let library = Loadable::Ready(Page::default());
    h.app.pages.insert(Route::Library, library);
    h.act(Action::SaveRadar);
    h.act(Action::SaveRadar);
    assert_eq!(saves(&mut h), [(None, 3)], "once for a double press");
    h.answer(Event::RadarPlaylist(Ok("PLradar".into())));
    // (The library does not list it yet.)
    h.act(Action::SaveRadar);
    assert_eq!(saves(&mut h), [(Some("PLradar".into()), 3)]);
    // Signed out as it is saved: the next account's is its own.
    h.app.forget_account();
    assert!(h.app.settings.radar_playlist.is_none() && !h.app.radar_saving);
}
