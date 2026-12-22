//! What a playlist made with other people shows beyond an ordinary one: who
//! added each song and its votes, the faces of its people under its name,
//! the form's Collaborate tab with the invite link, and the windows that
//! list its people and ask whether to join. YTFast's own arrangement: only
//! the signed-out page was seen, whose rows have the faces but no buttons.

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use ytfast_core::invite::InviteLink;
use ytfast_core::library::{PlaylistOrder, Privacy};
use ytfast_core::read::{Header, SortMenu, Thumb, Track, Vote};

use super::settings;
use crate::app::{Action, App, FormTab, Loadable, ShareAction, Sharing};
use crate::backend::{Route, ShareChange};
use crate::theme::{self, Icon, PALETTE, Pill};

/// A row narrower than this has no room for votes beside its words.
const LEAST_ROW: f32 = 440.0;
/// A vote arrow's place.
const ARROW: f32 = 28.0;

// ---- Song rows ----

/// The faces of who added a song, before the line under its title (`at`: its
/// left end and middle), on a playlist several people make: how much room
/// they took, and whether they were pressed (which opens their page).
pub fn added_by(app: &App, ui: &egui::Ui, track: &Track, id: egui::Id, at: Pos2) -> (f32, bool) {
    let Some(by) = track.shared().and_then(|shared| shared.added_by.as_ref()) else {
        return (0.0, false);
    };
    if !app.made_together() {
        return (0.0, false);
    }
    let count = by.pictures.len().clamp(1, 3);
    let width = faces_width(count, 18.0, 6.0);
    let rect = Rect::from_min_size(pos2(at.x, at.y - 9.0), vec2(width, 18.0));
    let sense = if by.channel.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect.expand(2.0), id.with("added-by"), sense);
    let words = format!("Added by {}", by.names);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &words));
    faces(app, ui, rect.min, &by.pictures, &by.names, (18.0, 6.0, 3));
    if sense.senses_click() {
        theme::pointing(ui, &response);
    }
    let pressed = response.clicked();
    if let (true, Some(channel)) = (pressed, &by.channel) {
        app.act(Action::Navigate(Route::browse(channel.clone(), None)));
    }
    theme::tip(response, words);
    (width + 6.0, pressed)
}

fn faces_width(count: usize, side: f32, overlap: f32) -> f32 {
    side + count.saturating_sub(1) as f32 * (side - overlap)
}

/// Round faces from `at` on, each over the next, thinly ringed: `side`
/// across, `overlap` shared, at most `most`. One without a picture shows
/// the first letter of `names`, the others none (whose they are is not
/// known).
fn faces(
    app: &App,
    ui: &egui::Ui,
    at: Pos2,
    pictures: &[Thumb],
    names: &str,
    (side, overlap, most): (f32, f32, usize),
) {
    let count = pictures.len().clamp(1, most);
    for index in (0..count).rev() {
        let left = at.x + index as f32 * (side - overlap);
        let rect = Rect::from_min_size(pos2(left, at.y), Vec2::splat(side));
        let photo = pictures.get(index).map(|picture| picture.url.as_str());
        super::topbar::face(app, ui, rect, if index == 0 { names } else { "" }, photo);
        ui.painter().circle_stroke(
            rect.center(),
            side / 2.0,
            Stroke::new(1.0, Color32::from_white_alpha(110)),
        );
    }
}

/// A song's votes, ending at `end` (just before like) in the row `rect`:
/// where the row's words now end, and whether an arrow was pressed. Quiet
/// until the row is pointed at: then both arrows show; else the total alone,
/// and nothing for a song nobody voted for.
pub fn votes(
    app: &App,
    ui: &egui::Ui,
    track: &Track,
    id: egui::Id,
    (rect, end): (Rect, Pos2),
    pointed: bool,
) -> (f32, bool) {
    let none = (f32::INFINITY, false);
    let Some(votes) = track.shared().and_then(|shared| shared.votes.as_ref()) else {
        return none;
    };
    let (Some(row), Some(playlist_id)) = (&track.set_video_id, app.route.playlist()) else {
        return none;
    };
    if rect.width() < LEAST_ROW {
        return none;
    }
    let mine = app.vote_of(&playlist_id, row, votes.mine);
    let total = votes.count(mine);
    let arrows = pointed && votes.open();
    if !arrows && mine == Vote::None && total == "0" {
        return none;
    }
    let strong = |vote: Vote| {
        if mine == vote {
            PALETTE.text
        } else {
            PALETTE.secondary
        }
    };
    let color = if arrows || mine != Vote::None {
        PALETTE.text
    } else {
        PALETTE.secondary
    };
    let words = ui
        .painter()
        .layout_no_wrap(total.to_string(), theme::medium(13.0), color);
    // As wide as its widest total, so nothing moves as votes come.
    let middle = words.size().x.max(16.0);
    let left = end.x - 2.0 * ARROW - middle;
    let place = |x: f32| Rect::from_min_size(pos2(x, end.y - ARROW / 2.0), Vec2::splat(ARROW));
    let (up, down) = (place(left), place(end.x - ARROW));
    let count = Rect::from_min_max(pos2(up.right(), up.top()), pos2(down.left(), up.bottom()));
    let said = ui.interact(count, id.with("votes"), Sense::hover());
    said.widget_info(|| {
        let votes = if total == "1" { "vote" } else { "votes" };
        egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{total} {votes}"))
    });
    ui.painter()
        .galley(count.center() - words.size() / 2.0, words, color);
    let mut pressed = false;
    for (vote, at, name, plain, filled) in [
        (Vote::Up, up, "Vote up", Icon::VoteUp, Icon::VoteUpFilled),
        (
            Vote::Down,
            down,
            "Vote down",
            Icon::VoteDown,
            Icon::VoteDownFilled,
        ),
    ] {
        let chosen = mine == vote;
        let icon = if chosen { filled } else { plain };
        if !arrows {
            // The account's own vote, else the arrow that says what the
            // number counts, up or down.
            let says = if total.starts_with('-') {
                Vote::Down
            } else {
                Vote::Up
            };
            if chosen || (mine == Vote::None && vote == says) {
                theme::paint_icon(ui, icon, at, 16.0, strong(vote));
            }
            continue;
        }
        let response = ui.interact(at, id.with(name), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, chosen, name)
        });
        theme::pointing(ui, &response);
        if response.hovered() {
            ui.painter()
                .circle_filled(at.center(), ARROW / 2.0, PALETTE.surface_hover);
        }
        theme::paint_icon(ui, icon, at, 18.0, PALETTE.button);
        if response.clicked() {
            pressed = true;
            // The same arrow again takes the vote back.
            let to = if chosen { Vote::None } else { vote };
            if let Some(token) = votes.token(mine, to) {
                app.act(Action::Share(ShareAction::Vote {
                    playlist_id: playlist_id.clone(),
                    row: row.clone(),
                    from: mine,
                    to,
                    token: token.to_string(),
                }));
            }
        }
    }
    (left, pressed)
}

// ---- A playlist's page ----

/// The people who make the playlist, under its name: their faces, whose it
/// is, and an arrow, as one button that says who they are (on the account's
/// own, its form's Collaborate tab). False on an ordinary playlist, where
/// nothing is drawn.
pub fn makers(app: &App, ui: &mut egui::Ui, route: &Route, header: &Header, centred: bool) -> bool {
    let Some(shared) = header.shared.as_deref().filter(|shared| shared.several()) else {
        return false;
    };
    let Some(playlist_id) = route.playlist() else {
        return false;
    };
    const SIDE: f32 = 26.0;
    const OVERLAP: f32 = 8.0;
    const MOST: usize = 4;
    let room = ui.available_width();
    let faces_wide = faces_width(shared.pictures.len().clamp(1, MOST), SIDE, OVERLAP);
    let beside = 8.0 + faces_wide + 10.0 + 4.0 + 18.0 + 8.0;
    let font = theme::medium(13.0);
    let words = theme::fit(ui, &header.owner, font, PALETTE.text, room - beside, 1);
    let (row, _) = ui.allocate_exact_size(vec2(room, 36.0), Sense::hover());
    let size = vec2(beside + words.size().x, 36.0);
    let left = if centred {
        row.center().x - size.x / 2.0
    } else {
        row.left() - 8.0
    };
    let rect = Rect::from_min_size(pos2(left, row.top()), size);
    let response = ui.interact(rect, ui.id().with("makers"), Sense::click());
    response.widget_info(|| {
        let words = format!("Collaborators: {}", header.owner);
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, words)
    });
    theme::pointing(ui, &response);
    let lit = theme::lit(ui, &response).max(if response.has_focus() { 1.0 } else { 0.0 });
    if lit > 0.0 {
        let fill = Color32::from_white_alpha((28.0 * lit) as u8);
        ui.painter().rect_filled(rect, CornerRadius::same(18), fill);
    }
    let at = pos2(rect.left() + 8.0, rect.center().y - SIDE / 2.0);
    let look = (SIDE, OVERLAP, MOST);
    faces(app, ui, at, &shared.pictures, &header.owner, look);
    let left = at.x + faces_wide + 10.0;
    let wide = words.size().x;
    let top = rect.center().y - words.size().y / 2.0;
    ui.painter().galley(pos2(left, top), words, PALETTE.text);
    let arrow = Rect::from_min_size(
        pos2(left + wide + 4.0, rect.center().y - 9.0),
        Vec2::splat(18.0),
    );
    theme::paint_icon(ui, Icon::Forward, arrow, 18.0, PALETTE.secondary);
    if response.clicked() {
        app.act(Action::OpenDialog(if header.editable {
            app.playlist_form(playlist_id, header, FormTab::Collaborate)
        } else {
            app.people_window(playlist_id, header)
        }));
    }
    true
}

/// Under Sort's own entries, on the account's playlist: the orders YouTube
/// can keep it in, which everyone who sees it gets.
pub fn kept_orders(app: &App, ui: &mut egui::Ui, menu: &SortMenu, playlist_id: &str) {
    // The rest are YTFast's own orders above, which change nothing.
    let kept = menu.orders.iter().filter_map(|order| {
        let words = match order.keeps? {
            PlaylistOrder::TopVoted => "Top voted",
            PlaylistOrder::NewestFirst => "Newest first",
            PlaylistOrder::OldestFirst => "Oldest first",
            PlaylistOrder::Manual => "As you arranged it",
            _ => return None,
        };
        Some((order, words))
    });
    let mut first = true;
    for (order, words) in kept {
        if std::mem::take(&mut first) {
            let (note, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
            let at = pos2(note.left() + 16.0, note.bottom() - 20.0);
            let font = theme::medium(12.0);
            let words = "Keep it this way, for everyone";
            theme::paint_line(ui, at, words, font, PALETTE.secondary, note.width() - 24.0);
        }
        let chosen = order.title == menu.chosen;
        if theme::menu_choice(ui, chosen, words).clicked() {
            if let (false, Some(keeps)) = (chosen, order.keeps) {
                let keep = ShareAction::Keep(playlist_id.to_string(), keeps);
                app.act(Action::Share(keep));
            }
            ui.close();
        }
    }
}

// ---- Sharing one of the account's own playlists ----

/// A new playlist's Collaborate switch. True when it was turned.
pub fn new_switch(ui: &mut egui::Ui, on: bool) -> bool {
    let mut turned = false;
    settings::card(ui, |ui| {
        let row = settings::row(
            ui,
            "Collaborate",
            "People with the invite link can add songs. Anyone with a link can see the playlist.",
            60.0,
            Sense::click(),
            |ui| turned = theme::toggle(ui, on, "Collaborate").clicked(),
        );
        turned |= row.clicked();
    });
    turned
}

/// Everything about sharing one of the account's own playlists, carried out
/// at once: the switch that lets others in, whether more may come, the
/// invite link, and who is in it.
pub fn collaborate(app: &App, ui: &mut egui::Ui, playlist_id: &str, sharing: &mut Sharing) {
    let ask = |change| {
        app.act(Action::Share(ShareAction::Change(
            playlist_id.to_string(),
            change,
        )));
    };
    const INVITE: ShareChange = ShareChange::Invite {
        unlist: false,
        settling: false,
    };
    // What was asked for shows at once.
    let waiting = sharing.waiting;
    let on = match waiting {
        Some(ShareChange::Invite { .. }) => true,
        Some(ShareChange::Stop) => false,
        _ => sharing.on,
    };
    let allow_new = match waiting {
        Some(ShareChange::Invite { .. }) => true,
        Some(ShareChange::CloseInvites) => false,
        _ => sharing.allow_new,
    };
    let getting_link = matches!(waiting, Some(ShareChange::Invite { .. }));
    // Its own playlist's window has no form, and is shared already.
    let private = sharing.saved.2 == Privacy::Private && !on && !sharing.saved.0.is_empty();
    if private {
        settings::card(ui, |ui| {
            settings::row(
                ui,
                "This playlist is private",
                "Only you can open it, so nobody can be invited. Unlisted, people with the link can open it, and it does not turn up in search.",
                210.0,
                Sense::hover(),
                |ui| {
                    if theme::pill(ui, None, "Make it Unlisted and share", Pill::Filled).clicked() {
                        ask(ShareChange::Invite {
                            unlist: true,
                            settling: true,
                        });
                    }
                },
            );
        });
    } else if sharing.asks_stop {
        settings::card(ui, |ui| {
            settings::row(
                ui,
                "Stop collaborating?",
                "Everyone who joined is taken out of the playlist. The songs they added stay.",
                190.0,
                Sense::hover(),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::pill(ui, None, "Stop", Pill::Filled).clicked() {
                        ask(ShareChange::Stop);
                    }
                    if theme::pill(ui, None, "Keep it", Pill::Tonal).clicked() {
                        sharing.asks_stop = false;
                    }
                },
            );
        });
    } else {
        settings::card(ui, |ui| {
            if switch(
                ui,
                "Collaborate",
                "People with the invite link can add songs.",
                on,
            ) {
                if on {
                    sharing.asks_stop = true;
                } else {
                    ask(INVITE);
                }
            }
            if !on {
                return;
            }
            if switch(
                ui,
                "Allow new collaborators",
                "Turn this off once everyone has joined: the link stops working.",
                allow_new,
            ) {
                ask(if allow_new {
                    ShareChange::CloseInvites
                } else {
                    INVITE
                });
            }
            if allow_new {
                let about = if getting_link {
                    "Getting the link ready. This can take half a minute\u{2026}"
                } else {
                    "Whoever has it can join. Send it only to people you want in."
                };
                settings::row(ui, "Invite link", about, 170.0, Sense::hover(), |ui| {
                    ui.add_enabled_ui(!getting_link, |ui| {
                        if theme::pill(ui, None, "Copy invite link", Pill::Filled).clicked() {
                            sharing.copy = true;
                            if sharing.link.is_none() {
                                ask(INVITE);
                            }
                        }
                    });
                });
            }
        });
    }
    if let (true, Some(link)) = (sharing.copy, &sharing.link) {
        ui.ctx().copy_text(InviteLink::as_str(link).to_string());
        app.act(Action::Notify("Invite link copied".into()));
        sharing.copy = false;
    }
    if let Some(problem) = &sharing.problem {
        quiet(ui, problem);
        ui.add_space(12.0);
    }
    if on && !sharing.asks_stop {
        people(app, ui, sharing, "");
    }
}

/// A switch in a card. True when it was turned.
fn switch(ui: &mut egui::Ui, title: &str, about: &str, on: bool) -> bool {
    let mut turned = false;
    let row = settings::row(ui, title, about, 60.0, Sense::click(), |ui| {
        turned = theme::toggle(ui, on, title).clicked();
    });
    turned || row.clicked()
}

fn quiet(ui: &mut egui::Ui, words: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(words)
                .font(theme::regular(14.0))
                .color(PALETTE.secondary),
        )
        .wrap(),
    );
}

/// Who makes the playlist: a face, a name and what they are, one to a line,
/// each opening their page. Until YouTube has said (or when it cannot be
/// read), their faces alone; `names`, when known, beside them.
fn people(app: &App, ui: &mut egui::Ui, sharing: &Sharing, names: &str) {
    if sharing.people.is_empty() {
        if sharing.reading {
            quiet(ui, "Loading who is in it\u{2026}");
        } else if sharing.faces.len() > 1 {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            let at = pos2(row.left(), row.center().y - 16.0);
            faces(app, ui, at, &sharing.faces, names, (32.0, 8.0, 8));
            let left = at.x + faces_width(sharing.faces.len().min(8), 32.0, 8.0) + 14.0;
            theme::paint_line(
                ui,
                pos2(left, row.center().y - 9.0),
                names,
                theme::medium(15.0),
                PALETTE.text,
                (row.right() - left).max(0.0),
            );
        }
        return;
    }
    // The rest of the window it is in takes 500.
    let tallest = (ui.ctx().content_rect().height() - 500.0).clamp(100.0, 312.0);
    egui::ScrollArea::vertical()
        .id_salt("playlist-people")
        .max_height(tallest)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for person in &sharing.people {
                let sense = if person.channel.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 52.0), sense);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &person.name)
                });
                if sense.senses_click() {
                    theme::pointing(ui, &response);
                    let lit = theme::lit(ui, &response);
                    let fill = Color32::from_white_alpha((20.0 * lit) as u8);
                    ui.painter().rect_filled(row, CornerRadius::same(12), fill);
                }
                let at = pos2(row.left() + 8.0, row.center().y - 18.0);
                let pictures: Vec<Thumb> = person.picture.iter().cloned().collect();
                faces(app, ui, at, &pictures, &person.name, (36.0, 0.0, 1));
                let left = at.x + 36.0 + 14.0;
                let room = (row.right() - 12.0 - left).max(0.0);
                let top = row.center().y - if person.role.is_empty() { 9.0 } else { 18.0 };
                let font = theme::medium(15.0);
                theme::paint_line(ui, pos2(left, top), &person.name, font, PALETTE.text, room);
                if !person.role.is_empty() {
                    let at = pos2(left, top + 20.0);
                    let font = theme::regular(13.0);
                    theme::paint_line(ui, at, &person.role, font, PALETTE.secondary, room);
                }
                if let (true, Some(channel)) = (response.clicked(), &person.channel) {
                    app.act(Action::Navigate(Route::browse(channel.clone(), None)));
                    ui.close();
                }
            }
        });
}

// ---- Windows ----

/// The people of a playlist; on the account's own, just made to be shared,
/// its sharing too. True when closed.
pub fn people_window(
    app: &App,
    ui: &mut egui::Ui,
    (playlist_id, title): (&str, &str),
    own: bool,
    sharing: &mut Sharing,
) -> bool {
    let mut close = false;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            let heading = if own {
                "Invite people"
            } else {
                "Collaborators"
            };
            theme::label(ui, heading, theme::bold(24.0), PALETTE.text);
            ui.add_space(4.0);
            theme::label(ui, title, theme::regular(14.0), PALETTE.secondary);
            ui.add_space(20.0);
            if own {
                collaborate(app, ui, playlist_id, sharing);
            } else {
                let owner = match app.pages.get(&app.route) {
                    Some(Loadable::Ready(page)) => page.header.as_ref().map(|h| h.owner.as_str()),
                    _ => None,
                };
                people(app, ui, sharing, owner.unwrap_or_default());
            }
            ui.add_space(20.0);
            close = buttons(ui, |ui| {
                theme::pill(ui, None, "Done", Pill::Filled).clicked()
            });
        });
    close
}

/// "Join this playlist?", after a friend's invite link was pasted: its name
/// and people once its page is here, and what joining means. Nothing is
/// joined without its Join. True when closed.
pub fn join_window(
    app: &App,
    ui: &mut egui::Ui,
    playlist_id: &str,
    waiting: bool,
    problem: Option<&str>,
) -> bool {
    let route = Route::browse(format!("VL{playlist_id}"), None);
    let page = app.pages.get(&route);
    let header = match page {
        Some(Loadable::Ready(page)) => page.header.as_ref(),
        _ => None,
    };
    let own = header.is_some_and(|header| header.editable);
    let mut close = false;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            let heading = match header {
                Some(header) => format!("Join {}?", header.title),
                None if matches!(page, Some(Loadable::Failed(_))) => "Join this playlist?".into(),
                None => "Opening the playlist\u{2026}".into(),
            };
            let words = theme::fit(
                ui,
                &heading,
                theme::bold(22.0),
                PALETTE.text,
                ui.available_width(),
                2,
            );
            let (at, response) = ui.allocate_exact_size(words.size(), Sense::hover());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &heading)
            });
            ui.painter().galley(at.min, words, PALETTE.text);
            if let Some(header) = header.filter(|header| !header.owner.is_empty()) {
                ui.add_space(12.0);
                let pictures = match header.shared.as_deref() {
                    Some(shared) if !shared.pictures.is_empty() => shared.pictures.clone(),
                    _ => header.owner_picture.iter().cloned().collect(),
                };
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                faces(app, ui, row.min, &pictures, &header.owner, (28.0, 8.0, 4));
                let left = row.left() + faces_width(pictures.len().clamp(1, 4), 28.0, 8.0) + 10.0;
                theme::paint_line(
                    ui,
                    pos2(left, row.center().y - 8.0),
                    &header.owner,
                    theme::medium(14.0),
                    PALETTE.text,
                    (row.right() - left).max(0.0),
                );
            }
            ui.add_space(16.0);
            quiet(
                ui,
                if own {
                    "This is your own playlist, so there is nothing to join."
                } else {
                    "You can then add songs to it, and take out the ones you added. The people in it see your name and picture."
                },
            );
            if let Some(problem) = problem {
                ui.add_space(12.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(problem)
                            .font(theme::medium(14.0))
                            .color(PALETTE.text),
                    )
                    .wrap(),
                );
            }
            ui.add_space(24.0);
            close = buttons(ui, |ui| {
                if own {
                    return theme::pill(ui, None, "Close", Pill::Filled).clicked();
                }
                let ready = !waiting && !matches!(page, None | Some(Loadable::Loading));
                ui.add_enabled_ui(ready, |ui| {
                    let words = if waiting { "Joining\u{2026}" } else { "Join" };
                    if theme::pill(ui, None, words, Pill::Filled).clicked() {
                        app.act(Action::Share(ShareAction::Join));
                    }
                });
                theme::pill(ui, None, "Not now", Pill::Plain).clicked()
            });
        });
    close
}

/// A window's buttons, from its right.
fn buttons(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 36.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            add(ui)
        },
    )
    .inner
}
