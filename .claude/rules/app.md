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
  lined up. While two or more of them are still to play, anything that
  would put a new queue in their place asks first ("Replace your
  queue?", `asks_first` in `app.rs`; Cancel or Esc keeps them). A new
  way to start playing belongs in `asks_first` too.
- **Every page loading is numbered** (`Request::Page { load }`). An
  answer or `Event::MoreRows` for an older loading is dropped, and the
  backend stops following an older loading's batches.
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
  liked before this run shows as not liked.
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
