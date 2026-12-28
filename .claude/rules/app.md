---
paths:
  - "crates/ytfast/src/app.rs"
  - "crates/ytfast/src/backend.rs"
  - "crates/ytfast/src/queue.rs"
---

# The app's state, requests and answers

- Each queue entry has its own ID. Answers about an entry (a song made
  ready, a song that ended) carry that ID, and answers about an entry no
  longer playing are ignored. Answers about the queue (more songs, a
  playlist to play) are tagged the same way, so a late one cannot change
  a queue the user has replaced.
- Songs the user puts in the queue (Play next, Add to queue, the ticked
  songs' bar, an album's Play next, Up next's Play next) are marked as
  lined up (`Entry::lined_up`, kept for the next run too). They stay when
  something else is played (Settings, "Keep my queue", on by default from
  1.31.0; the owner: "what does spotify do for queue?"): the song chosen
  plays, then they do, then the rest of what was chosen
  (`Queue::coming_lined_up` and `Queue::keep`, in `App::play_tracks`, which
  every new queue passes through). So the queue's last song may be one put
  in by hand: ask for more like `Queue::last_own`, and count what is left by
  `Queue::own_remaining`. With the setting off, while two or more of them
  are still to play, anything that would put a new queue in their place
  asks first ("Replace your queue?", `asks_first` in `app.rs`; Cancel or Esc
  keeps them): a new way to start playing belongs in `asks_first` too.
- **The queue holds songs, their videos are their pairs** (Settings,
  "Songs instead of music videos", `Settings::songs_first`, on by
  default). Where YouTube pairs a music video with its song, the entry is
  the song and the video its `TrackMore::counterpart`, for the Song and
  Video switch. Up next's rows come so from the reader
  (`read::up_next`; the backend knows the setting by
  `Request::SongsFirst`). Songs from anywhere else (a page, a card) go
  into the queue through `App::as_songs`; a video whose song is not
  known yet (`App::song_unknown`) is asked for it just before it plays
  or is got ready (`App::version_of` is `None` meanwhile,
  `Request::SongOf`, `App::song_of`), and `App::start_from` puts the
  song in its place. The one playing is never changed under the
  listener. A fan's upload and an episode play as they are. One started by
  its ID alone (an artist's Mix) says nothing of its kind, so it is asked
  too (`App::started_by_id`). An answer (`Event::Prepared`) names the
  version it is of: the video's, asked for before its song was known, must
  not pass for the song's. A new way to put songs in the queue passes them
  through `App::as_songs`. Pages keep YouTube's rows (a playlist is edited by
  them), but an album's, whose own playlist names its songs
  (`Event::AlbumSongs`); a row's "playing" mark is `App::plays_row`.
- **A radio is asked from a song** (`App::radio_seed`): a music video's
  radio is all videos (49 of 50, measured signed out, 23 December 2026).
  While the song of the queue's last video is not known, the radio waits
  for it (`App::radio_waits`). What YouTube fills by itself (a radio, a
  mix, an artist's Shuffle: `filled_by_youtube`) keeps its songs only
  (`youtube_picks`); lists the listener opened keep what they hold.
- **The explicit mark is asked of the app** (`App::explicit`), not of the
  row alone (`Track::explicit`): any answer that marked the song, by its
  ID, or its paired video, counts. Never mark by title, nor an album's
  songs from its header: a clean edition has the same names.
- **A start shows what the last run saw** (`opening.rs`, from 1.21.0): Home's
  first shelves, the menu's playlists, the account, the queue paused where it
  was, and their covers, while the browser's sign-in is read
  (`App::open_as_last_seen`; `App::returning` holds the browser meanwhile and
  `auth` is the last account). What needs the account waits in the backend
  until the sign-in has settled (`Shared::preparer`, `Settling`): never read
  `signed_in` past it. What changes the account goes through
  `App::send_to_account`, which holds it until YouTube has said that it is
  the same account; with another one, nothing of the first stays
  (`App::forget_account`, Sign out's too). Each sign-in and sign-out has a
  number (`Shared::sign_ins`): one that was overtaken changes nothing and
  writes nothing.
- **Home does not change under a pointer about to press it**
  (`App::show_new_home`): a new Home waits while the pointer moves over the
  one showing, a menu is open or the page is scrolled down; scrolled, its
  new shelves come after those there.
- **Every page loading is numbered** (`Request::Page { load }`). An
  answer or `Event::MoreRows` for an older loading is dropped, and the
  backend stops following an older loading's batches. A page's next part is
  not asked for while a new loading of it is on its way
  (`App::pages_asked`): there is nothing after that one yet, which would
  count as all there is.
- **Answers about the queue are tagged.** Up next answers carry the queue's
  generation (`Queue::generation`) and playlist answers a ticket
  (`App::wanted_playlist`); one for a queue since replaced is dropped. Do
  the same for any new answer that changes what plays.
- **What the user chose sits on top of what YouTube said.** `App.likes`,
  `saved` and `subscribed` hold this run's choices over the page's own
  state; a late `Event::Liked` never replaces one. Changes go to YouTube
  one at a time, in order (`backend::serve`), and an `EditFailed` undoes
  what was shown only when no newer change to the same thing is on its way
  (`App::edit_answered`); a like goes back to what it was before. A
  song's own like comes with its row (`Track::like`): views read
  `App::known_like` or `App::like_of`, never `App.likes` alone, or a song
  liked before this run shows as not liked. Votes in a playlist are kept by
  playlist and row (`App::vote_of`), never by row alone: the same
  `set_video_id` stands in several playlists. They outlast a loading of the
  page for 30 s, as YouTube counts them late.
- **A shortcut acts once for a press.** A key held down sends itself
  again, some thirty times a second, and egui's `consume_key` counts
  those. Read a shortcut with `pressed_now` (`app.rs`), which does not;
  only jumping in the song and the volume go on while their key is held
  (`held` in `App::youtube_keys`). A held J asked YouTube for one song
  after another, and a held "+" liked and unliked the song as often,
  each one a change to the account. A character with no key of its own
  in egui ("_": Shift and "-" on a keyboard) is read as text, and its
  key comes as "-" with Shift: take that key out before the volume's "-"
  is read, or the dislike turns the volume down too.
- **Everything kept in memory has a limit** (pages 24, with Home, Library
  and Liked Music always kept; lyrics, related, details and covers too:
  64 MB of covers as pictures, 16 MB as YouTube's files). Give any new
  store one: the target is about 200 MB.
- Long lists (a playlist, Liked Music) show their first songs at once and
  load the rest in the background (`Session::more_tracks`). A list
  playing from its first songs gets the rest as they arrive
  (`Event::MoreRows`): at the queue's end, or, with shuffle on in the
  player bar or after the list's Shuffle button, at random places among
  the songs to come (`Queue::insert_shuffled`), after the song that comes
  next, which is made ready already and so stays next. (Until 1.15.1
  shuffle as a mode shuffled only the list's first batch: the rest went
  to the end in the list's order.)
- `app/sharing.rs` (a child of `app.rs`, its tests in `app/tests/`) has
  what playlists made with other people add. Answers about one
  (`Event::Shared`, `Event::Collaborators`, `Event::Joined`) carry its ID:
  they change the window open for that playlist, and no other. YouTube does
  not say who is a member: `Settings::joined` notes those joined here, and
  collaborative ones in the library or with a song the account can take
  out, each time their page loads.
