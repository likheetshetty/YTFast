//! Playlists made with other people: votes, the Collaborate tab, joining
//! and leaving.

use super::*;
use crate::backend::ShareChange;
use ytfast_core::invite::{InviteLink, playlist_link};
use ytfast_core::library::{PlaylistOrder, VotePermission};
use ytfast_core::read::{
    AddedBy, Collaboration, Header, Member, Shared, SharedRow, SortMenu, Thumb, TrackMore, Vote,
    Votes,
};

const INVITE: &str = "https://music.youtube.com/playlist?list=PLbeach&jct=TOKEN";

/// A song Noor added, with votes `name` can change; `mine`: the account can
/// take it out.
fn shared_song(id: &str, mine: bool) -> Track {
    Track {
        set_video_id: Some(format!("row-{id}")),
        more: Some(Box::new(TrackMore {
            shared: Some(Box::new(SharedRow {
                added_by: Some(AddedBy {
                    names: "Noor".into(),
                    pictures: Vec::new(),
                    channel: Some("UCnoor".into()),
                }),
                votes: Some(Votes::made_up(4, Vote::None, id)),
                removable: mine,
            })),
            ..TrackMore::default()
        })),
        ..by(id, "Artist")
    }
}

fn beach(editable: bool, collaborative: bool, songs: Vec<Track>) -> Page {
    let face = |name: &str| Thumb {
        url: format!("https://yt3.ggpht.com/{name}=s48"),
        width: 48,
        height: 48,
    };
    Page {
        header: Some(Header {
            title: "Beach weekend".into(),
            subtitle: "Playlist \u{2022} Unlisted \u{2022} 2026".into(),
            owner: "Noor and 1 other".into(),
            thumbnail: Some(face("cover")),
            editable,
            library_id: Some("PLbeach".into()),
            saved: (!editable).then_some(false),
            shared: Some(Box::new(Shared {
                collaborative,
                pictures: if collaborative {
                    vec![face("noor"), face("sam")]
                } else {
                    vec![face("noor")]
                },
                panel: collaborative.then(|| "panel".into()),
                privacy: editable.then_some(Privacy::Unlisted),
                voting: editable.then_some(VotePermission::Everyone),
            })),
            ..Header::default()
        }),
        sections: vec![Section {
            items: songs.into_iter().map(Item::Track).collect(),
            ..Section::default()
        }],
        ..Page::default()
    }
}

fn beach_route() -> Route {
    Route::browse("VLPLbeach".into(), None)
}

fn signed_in(h: &mut Harness) {
    h.app.auth = Auth::SignedIn {
        name: "Listener".into(),
        handle: None,
        photo: None,
    };
}

/// Shows `page` as "Beach weekend"'s, freshly loaded.
fn arrives(h: &mut Harness, page: Page) {
    let route = beach_route();
    let load = h.app.page_loads.get(&route).copied().expect("asked for");
    h.answer(Event::Page(route, load, Ok(page)));
}

fn opened(page: Page) -> Harness {
    let mut h = Harness::new();
    signed_in(&mut h);
    h.act(Action::Navigate(beach_route()));
    arrives(&mut h, page);
    h.requests();
    h
}

fn window_with(theme: crate::theme::Theme, page: Page) -> Window {
    let mut w = Window::new(theme);
    show_page(&mut w, &beach_route(), page);
    w
}

fn vote(playlist_id: &str, from: Vote, to: Vote) -> Action {
    Action::Share(ShareAction::Vote {
        playlist_id: playlist_id.into(),
        row: "row-a".into(),
        from,
        to,
        token: format!("{to:?}"),
    })
}

fn shares(requests: &[Request]) -> Vec<ShareChange> {
    requests
        .iter()
        .filter_map(|r| match r {
            Request::Share { change, .. } => Some(*change),
            _ => None,
        })
        .collect()
}

/// The sharing the open form shows.
fn sharing(h: &mut Harness) -> &mut Sharing {
    match h.app.dialog.get_mut() {
        Some(Dialog::Rename { sharing, .. } | Dialog::People { sharing, .. }) => sharing,
        other => panic!("no form open: {other:?}"),
    }
}

#[test]
fn a_vote_shows_at_once_and_a_refused_one_goes_back() {
    let mut h = opened(beach(true, true, vec![shared_song("a", true)]));
    let shown = |h: &Harness| h.app.vote_of("PLbeach", "row-a", Vote::None);
    h.act(vote("PLbeach", Vote::None, Vote::Up));
    assert_eq!(shown(&h), Vote::Up);
    // The same row's ID stands in other playlists too.
    assert_eq!(h.app.vote_of("PLother", "row-a", Vote::None), Vote::None);
    let mut sent = feedback_sent(h.requests());
    assert_eq!(sent.len(), 1);
    let (token, change) = sent.remove(0);
    assert_eq!(token, "Up");
    // Taken; then a change of mind that is refused.
    h.answer(Event::Edited(Edit::Feedback { token, change }));
    h.act(vote("PLbeach", Vote::Up, Vote::Down));
    assert_eq!(shown(&h), Vote::Down);
    let (token, change) = feedback_sent(h.requests()).remove(0);
    h.answer(Event::EditFailed(
        Edit::Feedback { token, change },
        "no".into(),
    ));
    assert_eq!(shown(&h), Vote::Up);
    // The page, loaded again a moment later, may not count it yet.
    h.app.refresh(beach_route());
    arrives(&mut h, beach(true, true, vec![shared_song("a", true)]));
    assert_eq!(shown(&h), Vote::Up);
}

/// Votes and who added a song: the total alone until the row is pointed at,
/// then the arrows; an arrow votes, and does not play the song.
#[test]
fn a_shared_rows_votes_and_faces() {
    use crate::theme::Theme;
    for theme in [Theme::YouTubeMusic, Theme::DynamicBackground] {
        let songs = vec![shared_song("a", true), shared_song("b", false)];
        let mut w = window_with(theme, beach(false, true, songs));
        w.point(egui::pos2(5.0, 5.0));
        w.settle();
        assert!(w.says("4 votes") && !w.shows("Vote up"));
        assert!(w.shows("Added by Noor"));
        let row = w.find("A", 0);
        w.point(row.center());
        w.settle();
        w.press_named("Vote up");
        assert!(w.says("5 votes"), "{theme:?}");
        assert!(w.h.app.playback.entry.is_none(), "the song does not play");
        let sent = feedback_sent(w.h.requests());
        assert_eq!(sent[0].0, "a-up");
        // Again: taken back.
        w.press_named("Vote up");
        assert_eq!(feedback_sent(w.h.requests())[0].0, "a-undo-up");
        // The face opens the page of who added it.
        let face = w.find("Added by Noor", 0);
        w.click(face.center());
        assert_eq!(w.h.app.route, Route::browse("UCnoor".into(), None));
        assert!(w.h.app.playback.entry.is_none());
    }
    // On a playlist one person makes, nobody needs to be named.
    let mut w = window_with(
        Theme::YouTubeMusic,
        beach(true, false, vec![shared_song("a", true)]),
    );
    w.settle();
    assert!(!w.shows("Added by Noor"));
    crate::theme::set(Theme::YouTubeMusic);
}

#[test]
fn a_playlist_sorts_as_youtube_offers() {
    let order = |title: &str| SortOrder {
        title: title.into(),
        browse_id: "VLPLbeach".into(),
        params: format!("by-{title}"),
        keeps: None,
    };
    let mut page = beach(false, true, vec![shared_song("a", false)]);
    page.sort = Some(SortMenu {
        chosen: "Top voted".into(),
        orders: vec![order("Top voted"), order("Newest first")],
    });
    let mut w = window_with(crate::theme::Theme::YouTubeMusic, page);
    w.press_named("Sort");
    assert!(w.shows("Top voted") && !w.shows("Default ordering"));
    w.press_named("Newest first");
    let asked = w.h.requests().into_iter().find_map(|r| match r {
        Request::Page { route, order, .. } => Some((route, order)),
        _ => None,
    });
    assert_eq!(
        asked,
        Some((beach_route(), Some("by-Newest first".to_string())))
    );
}

#[test]
fn an_own_playlist_is_kept_in_an_order_apart_from_the_views() {
    let mut page = beach(true, false, vec![shared_song("a", true)]);
    page.sort = Some(SortMenu {
        chosen: "Default ordering".into(),
        orders: vec![
            SortOrder {
                title: "Default ordering".into(),
                keeps: Some(PlaylistOrder::Manual),
                ..SortOrder::default()
            },
            SortOrder {
                title: "Top voted".into(),
                keeps: Some(PlaylistOrder::TopVoted),
                ..SortOrder::default()
            },
        ],
    });
    let mut w = window_with(crate::theme::Theme::YouTubeMusic, page);
    w.press_named("Sort");
    assert!(w.shows("Title"), "YTFast's own orders stay");
    w.press_named("Top voted");
    assert!(w.h.requests().iter().any(|r| matches!(
        r,
        Request::Edit(Edit::KeepOrder { playlist_id, order: PlaylistOrder::TopVoted })
            if playlist_id == "PLbeach"
    )));
}

/// "Invite collaborators" opens the form on Collaborate, which asks once
/// who is in the playlist; its switches are carried out one at a time, and
/// stopping asks first.
#[test]
fn the_collaborate_tab_shares_a_playlist() {
    let songs = vec![shared_song("a", true)];
    let mut w = window_with(crate::theme::Theme::YouTubeMusic, beach(true, true, songs));
    w.press_named("More");
    w.press_named("Invite collaborators");
    let asked = |requests: &[Request]| {
        requests
            .iter()
            .filter(|r| matches!(r, Request::Collaborators { panel, .. } if panel == "panel"))
            .count()
    };
    assert_eq!(asked(&w.h.requests()), 1);
    w.h.answer(Event::Collaborators {
        playlist_id: "PLbeach".into(),
        result: Ok(Some(Collaboration {
            on: Some(true),
            allow_new: Some(true),
            link: None,
            people: vec![Member {
                name: "Sam".into(),
                ..Member::default()
            }],
        })),
    });
    w.settle();
    assert!(w.shows("Sam"));
    w.press_named("General");
    assert!(w.shows("Privacy: Unlisted") && w.shows("Voting: Everyone"));
    // (The chip: the switch on the tab has the same name.)
    w.press_named("Collaborate");
    assert_eq!(asked(&w.h.requests()), 0, "asked once");
    // No link is known: one is made, copied as it comes.
    w.press_named("Copy invite link");
    w.press_named("Copy invite link");
    assert_eq!(
        shares(&w.h.requests()),
        [ShareChange::Invite {
            unlist: false,
            settling: false
        }]
    );
    w.h.answer(Event::Shared {
        playlist_id: "PLbeach".into(),
        change: ShareChange::Invite {
            unlist: false,
            settling: false,
        },
        result: Ok(InviteLink::read(INVITE)),
    });
    w.frame(Vec::new());
    assert!(!sharing(&mut w.h).copy, "copied");
    assert!(sharing(&mut w.h).link.is_some());
    // Turning it off asks first.
    let switch = w.find("Collaborate", 1);
    w.click(switch.center());
    w.settle();
    assert!(shares(&w.h.requests()).is_empty());
    w.press_named("Stop");
    assert_eq!(shares(&w.h.requests()), [ShareChange::Stop]);
    w.h.answer(Event::Shared {
        playlist_id: "PLbeach".into(),
        change: ShareChange::Stop,
        result: Ok(None),
    });
    w.settle();
    assert!(!sharing(&mut w.h).on && !w.shows("Copy invite link"));
}

#[test]
fn a_private_playlist_is_made_unlisted_to_share_it() {
    let mut page = beach(true, false, vec![shared_song("a", true)]);
    if let Some(shared) = page.header.as_mut().and_then(|h| h.shared.as_mut()) {
        shared.privacy = Some(Privacy::Private);
    }
    let mut w = window_with(crate::theme::Theme::YouTubeMusic, page);
    w.h.act(Action::Share(ShareAction::Invite("PLbeach".into())));
    w.settle();
    assert!(!w.shows("Copy invite link"));
    w.press_named("Make it Unlisted and share");
    let change = ShareChange::Invite {
        unlist: true,
        settling: true,
    };
    assert_eq!(shares(&w.h.requests()), [change]);
    // It left Private; the link was refused: the window says both.
    w.h.answer(Event::Unlisted("PLbeach".into()));
    w.h.answer(Event::Shared {
        playlist_id: "PLbeach".into(),
        change,
        result: Err("Try again in a minute.".into()),
    });
    w.settle();
    assert!(!w.shows("Make it Unlisted and share"));
    let said = "The playlist is Unlisted now, but its invite link did not come. \
                Try again in a minute.";
    assert!(w.says(said));
    assert!(matches!(
        w.h.app.pages.get(&beach_route()),
        Some(Loadable::Ready(Page { header: Some(header), .. }))
            if header.shared.as_ref().unwrap().privacy == Some(Privacy::Unlisted)
    ));
    // Tried again, now without a change of its privacy.
    let switch = w.find("Collaborate", 1).center();
    w.click(switch);
    w.settle();
    let again = shares(&w.h.requests());
    assert!(matches!(
        again[..],
        [ShareChange::Invite { unlist: false, .. }]
    ));
    w.h.answer(Event::Shared {
        playlist_id: "PLbeach".into(),
        change: again[0],
        result: Ok(InviteLink::read(INVITE)),
    });
    w.settle();
    assert!(w.shows("Copy invite link"));
    // Saving the form's other tab does not make it private again.
    assert!(matches!(
        &*w.h.app.dialog.borrow(),
        Some(Dialog::Rename {
            privacy: Privacy::Unlisted,
            ..
        })
    ));
}

#[test]
fn an_answer_for_a_closed_form_changes_no_other() {
    let mut h = opened(beach(true, false, vec![shared_song("a", true)]));
    h.act(Action::Share(ShareAction::Invite("PLbeach".into())));
    *h.app.dialog.get_mut() = None;
    let change = ShareChange::Invite {
        unlist: false,
        settling: false,
    };
    h.answer(Event::Shared {
        playlist_id: "PLbeach".into(),
        change,
        result: Ok(InviteLink::read(INVITE)),
    });
    assert!(h.app.dialog.get_mut().is_none());
    // The form, opened again, knows the link: no new one is made.
    h.act(Action::Share(ShareAction::Invite("PLbeach".into())));
    assert!(sharing(&mut h).on && sharing(&mut h).link.is_some());
}

/// A new playlist's Collaborate moves Private to Unlisted, and the playlist
/// is shared once it is made.
#[test]
fn a_new_playlist_is_shared_once_made() {
    let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
    w.h.act(Action::OpenDialog(Dialog::NewPlaylist {
        name: "Beach".into(),
        description: String::new(),
        privacy: Privacy::Private,
        songs: Vec::new(),
        source: None,
        collaborate: false,
    }));
    w.settle();
    assert!(w.shows("Privacy: Private"));
    w.press_named("Collaborate");
    assert!(w.shows("Privacy: Unlisted"));
    w.press_named("Create");
    let requests = w.h.requests();
    assert!(requests.iter().any(|r| matches!(
        r,
        Request::Edit(Edit::CreatePlaylist {
            collaborate: true,
            privacy: Privacy::Unlisted,
            ..
        })
    )));
    assert!(shares(&requests).is_empty(), "not before it is there");
    w.h.answer(Event::MadeToShare {
        playlist_id: "PLnew".into(),
        title: "Beach".into(),
    });
    assert_eq!(
        shares(&w.h.requests()),
        [ShareChange::Invite {
            unlist: false,
            settling: true
        }]
    );
    w.settle();
    assert!(w.shows("Copy invite link"));
    // Refused: it is not shared, and says why.
    w.h.answer(Event::Shared {
        playlist_id: "PLnew".into(),
        change: ShareChange::Invite {
            unlist: false,
            settling: true,
        },
        result: Err("not now".into()),
    });
    w.settle();
    assert!(!w.shows("Copy invite link") && w.says("not now"));
}

#[test]
fn voting_is_sent_only_when_it_changed() {
    let save = |choice: Option<&str>| {
        let songs = vec![shared_song("a", true)];
        let mut w = window_with(crate::theme::Theme::YouTubeMusic, beach(true, true, songs));
        w.press_named("Edit playlist");
        if let Some(choice) = choice {
            w.press_named("Voting: Everyone");
            w.press_named(choice);
        }
        w.press_named("Save");
        w.h.requests()
            .into_iter()
            .filter_map(|r| match r {
                Request::Edit(Edit::RenamePlaylist { .. }) => Some(None),
                Request::Edit(Edit::Voting { voting, .. }) => Some(Some(voting)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(save(None), [None]);
    assert_eq!(
        save(Some("Collaborators only")),
        [None, Some(VotePermission::Collaborators)]
    );
}

/// A pasted invite link opens its playlist and asks; only Join joins, and a
/// refusal says so there, never at the sign-in screen.
#[test]
fn an_invite_link_asks_before_it_joins() {
    let mut w = Window::new(crate::theme::Theme::YouTubeMusic);
    let invite = "https://music.youtube.com/playlist?list=PLbeach&jct=TOKEN";
    w.h.act(Action::Suggest(invite.into()));
    assert!(w.h.requests().is_empty(), "the link is sent nowhere");
    w.h.act(Action::Search(invite.into()));
    assert_eq!(w.h.app.route, beach_route());
    let joins = |requests: &[Request]| {
        requests
            .iter()
            .filter(|r| {
                matches!(r, Request::Join { playlist_id, invite }
                    if playlist_id == "PLbeach" && invite.as_str() == "TOKEN")
            })
            .count()
    };
    assert_eq!(joins(&w.h.requests()), 0);
    arrives(&mut w.h, beach(false, true, vec![shared_song("a", false)]));
    w.settle();
    assert!(w.says("Join Beach weekend?"));
    w.press_named("Join");
    assert_eq!(joins(&w.h.requests()), 1);
    w.h.answer(Event::Joined {
        playlist_id: "PLbeach".into(),
        result: Err("no longer works".into()),
    });
    assert!(matches!(w.h.app.auth, Auth::SignedIn { .. }));
    w.settle();
    assert!(w.says("no longer works"));
    w.press_named("Join");
    w.h.answer(Event::Joined {
        playlist_id: "PLbeach".into(),
        result: Ok(()),
    });
    assert!(w.h.app.dialog.borrow().is_none());
    assert!(w.h.app.is_member("PLbeach"));
    // A link without an invite only opens.
    w.h.act(Action::Search(
        "https://music.youtube.com/playlist?list=PLother".into(),
    ));
    assert_eq!(w.h.app.route, Route::browse("VLPLother".into(), None));
    assert!(w.h.app.dialog.borrow().is_none());
    assert!(playlist_link(INVITE).is_some());
}

/// An invite asks to join a playlist that is only saved, too; and a song
/// refused by a playlist the account is no longer in is no word on the
/// sign-in.
#[test]
fn an_invite_asks_for_a_saved_playlist_too() {
    let mut page = beach(false, true, vec![shared_song("a", false)]);
    if let Some(header) = &mut page.header {
        header.saved = Some(true);
    }
    let mut h = opened(page);
    h.act(Action::Search(INVITE.into()));
    assert!(matches!(
        &*h.app.dialog.borrow(),
        Some(Dialog::Join { playlist_id, .. }) if playlist_id == "PLbeach"
    ));
    h.act(Action::AddToPlaylist {
        playlist_id: "PLbeach".into(),
        title: "Beach weekend".into(),
        video_ids: vec!["b".into()],
        source: None,
    });
    assert!(
        h.requests()
            .iter()
            .any(|r| matches!(r, Request::Edit(Edit::AddToPlaylist { theirs: true, .. })))
    );
}

/// Invites closed stay closed in a form opened again; and what was asked
/// before a change does not undo it.
#[test]
fn closed_invites_stay_closed() {
    let mut h = opened(beach(true, true, vec![shared_song("a", true)]));
    h.act(Action::Share(ShareAction::Invite("PLbeach".into())));
    let change = ShareChange::CloseInvites;
    h.act(Action::Share(ShareAction::Change("PLbeach".into(), change)));
    h.answer(Event::Shared {
        playlist_id: "PLbeach".into(),
        change,
        result: Ok(None),
    });
    assert!(!sharing(&mut h).allow_new);
    h.answer(Event::Collaborators {
        playlist_id: "PLbeach".into(),
        result: Ok(Some(Collaboration {
            on: Some(true),
            allow_new: Some(true),
            link: InviteLink::read(INVITE),
            ..Collaboration::default()
        })),
    });
    assert!(!sharing(&mut h).allow_new, "an older answer");
    assert!(sharing(&mut h).link.is_none());
    *h.app.dialog.get_mut() = None;
    h.act(Action::Share(ShareAction::Invite("PLbeach".into())));
    assert!(!sharing(&mut h).allow_new, "opened again");
}

/// An order whose loading failed is not the one ticked, and can be chosen
/// again.
#[test]
fn an_order_that_did_not_load_is_not_chosen() {
    let mut h = opened(beach(true, true, vec![shared_song("a", true)]));
    let order = SortOrder {
        title: "Top voted".into(),
        ..SortOrder::default()
    };
    h.act(Action::Share(ShareAction::Order(beach_route(), order)));
    assert!(h.app.order_of(&beach_route()).is_some());
    let load = h.app.page_loads[&beach_route()];
    h.answer(Event::Page(beach_route(), load, Err("offline".into())));
    assert!(h.app.order_of(&beach_route()).is_none());
}

/// A member adds songs, takes out their own and no other, and leaves after
/// a question.
#[test]
fn what_a_member_may_do() {
    let mut page = beach(
        false,
        true,
        vec![shared_song("a", true), shared_song("b", false)],
    );
    if let Some(header) = &mut page.header {
        header.saved = Some(true);
    }
    let mut w = window_with(crate::theme::Theme::YouTubeMusic, page);
    assert!(w.h.app.is_member("PLbeach"));
    let words = |row: egui::Rect| row.left_center() + egui::vec2(100.0, 0.0);
    let row = words(w.find("A", 0));
    w.right_click(row);
    assert!(w.shows("Remove from playlist"));
    w.press(egui::Key::Escape);
    w.settle();
    let row = words(w.find("B", 0));
    w.right_click(row);
    assert!(!w.shows("Remove from playlist"));
    w.press(egui::Key::Escape);
    w.settle();
    // Save to playlist offers it beside the account's own.
    w.h.app.pages.insert(
        Route::Library,
        Loadable::Ready(Page {
            sections: vec![Section {
                items: [
                    ("Mine", "PLmine", "Listener"),
                    ("Beach weekend", "PLbeach", "Noor"),
                    ("Hits", "PLhits", "YouTube Music"),
                ]
                .map(|(title, id, owner)| {
                    Item::Card(Card {
                        title: title.into(),
                        subtitle: format!("Playlist \u{2022} {owner}"),
                        thumbnail: None,
                        round: false,
                        open: Some(Target::Browse {
                            id: format!("VL{id}"),
                            kind: ytfast_core::read::PageKind::Playlist,
                            params: None,
                        }),
                        play: None,
                        podcast: None,
                        look: Default::default(),
                        menu: None,
                    })
                })
                .to_vec(),
                ..Section::default()
            }],
            ..Page::default()
        }),
    );
    let offered: Vec<String> =
        w.h.app
            .playlists_to_fill()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
    assert_eq!(offered, ["PLmine", "PLbeach"]);
    w.settle();
    w.press_named("Leave playlist");
    let left = |requests: Vec<Request>| {
        requests
            .iter()
            .any(|r| matches!(r, Request::Edit(Edit::Save { save: false, .. })))
    };
    assert!(!left(w.h.requests()), "asked first");
    w.press_named("Leave");
    assert!(left(w.h.requests()));
    assert!(!w.h.app.is_member("PLbeach"));
}

/// Another person's playlist: its faces open who is in it, asked for then.
#[test]
fn a_playlists_people() {
    let mut w = window_with(
        crate::theme::Theme::YouTubeMusic,
        beach(false, true, vec![shared_song("a", false)]),
    );
    w.press_named("Collaborators: Noor and 1 other");
    assert!(
        w.h.requests()
            .iter()
            .any(|r| matches!(r, Request::Collaborators { .. }))
    );
    // It could not be read: the faces and whose it is stay.
    w.h.answer(Event::Collaborators {
        playlist_id: "PLbeach".into(),
        result: Ok(None),
    });
    w.settle();
    w.press_named("Done");
    assert!(w.h.app.dialog.borrow().is_none());
}

#[test]
fn a_shared_playlist_opened_anew_is_loaded_again_after_a_minute() {
    let mut h = opened(beach(false, true, vec![shared_song("a", false)]));
    let loads = |requests: Vec<Request>| {
        requests
            .iter()
            .filter(|r| matches!(r, Request::Page { route, .. } if *route == beach_route()))
            .count()
    };
    h.act(Action::Navigate(Route::Explore));
    h.act(Action::Navigate(beach_route()));
    assert_eq!(loads(h.requests()), 0, "just loaded");
    let Some(earlier) = Instant::now().checked_sub(Duration::from_secs(61)) else {
        return;
    };
    h.app.together.loaded_at("PLbeach", earlier);
    h.act(Action::Navigate(Route::Explore));
    h.act(Action::Navigate(beach_route()));
    assert_eq!(loads(h.requests()), 1);
}

/// Every window of a shared playlist is drawn in every look.
#[test]
fn sharing_windows_are_drawn_in_each_look() {
    use crate::theme::Theme;
    for theme in Theme::OFFERED {
        let songs = vec![shared_song("a", true)];
        let mut w = window_with(theme, beach(true, true, songs));
        w.h.act(Action::Share(ShareAction::Invite("PLbeach".into())));
        w.settle();
        assert!(w.shows("Allow new collaborators"), "{theme:?}");
        w.press_named("General");
        assert!(w.shows("Voting: Everyone"), "{theme:?}");
        w.h.act(Action::Search(INVITE.into()));
        w.settle();
        assert!(w.says("This is your own playlist, so there is nothing to join."));
        w.press_named("Close");
    }
    crate::theme::set(Theme::YouTubeMusic);
}
