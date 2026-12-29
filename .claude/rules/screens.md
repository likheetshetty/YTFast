---
paths:
  - "crates/ytfast/src/views/**"
  - "crates/ytfast/src/{images,colors,swipe}.rs"
  - "crates/ytfast-core/src/read/menu.rs"
---

# Screens, menus, lists and scrolling

## How it works

- The window is laid out as YouTube Music's own page: a bar across the
  top, the menu on the left (which closes to icons), the page, and the
  player bar across the bottom. Sizes and colours are YouTube Music's,
  measured from music.youtube.com (`theme.rs`, `views/widgets.rs`): an
  album or playlist has its cover and buttons on the left and its songs
  on the right, an artist's page begins under a wide picture, and the
  player page has the cover on the left and the tabs Up next, Lyrics and
  Related on the right. The owner wants a one-to-one copy of YouTube
  Music's look: when changing a screen, open the real one and measure.
- On Windows the window has no Windows title bar: the top bar moves it
  (drag) and maximizes it (double-click), YTFast draws Windows 11's
  minimize, maximize and close at its right end, round and on its middle
  line as the bar's other small buttons (close turns red under the
  pointer), each answering the pointer over the bar's whole height and
  close up to the window's corner, so the pointer thrown into the top
  right corner closes, as on Windows' own title bars; the edges resize it
  (`views/window_frame.rs`; the sign-in screen has a strip of its own for
  them). Windows still rounds the corners and draws the shadow. The Mac
  keeps its own title bar, and its Dock keeps YTFast.app's icon (eframe is
  given no icon there, or it would show the Windows one in its place).
- An album's or playlist's page has its cover, blurred, behind its top,
  and an artist's page its picture, both under the top bar and the menu
  (`views/backdrop.rs`, painted in a place `backdrop::paint` keeps under
  them). The player page is plain, as YouTube Music's, with lyrics that
  follow the song in the style of Better Lyrics' Even Better Lyrics Plus
  theme (recreated, not copied).
- Before the app shows, the window shows the sign-in (`views/signin.rs`,
  YTFast's own screen: YouTube Music has none; laid out once, the same in
  every look). A start after one that worked shows the app itself, as the
  last run left it (from 1.21.0: `.claude/rules/app.md`, "A start shows
  what the last run saw"). While a first sign-in is read, or a helper has
  to be downloaded: the logo, the name, a line with a light moving along it, and
  what is being done, in the window's middle; nothing to answer, so no
  form (until 1.15.3 every start showed the whole form, greyed out, with
  a spinner in it). A first start, or after Sign out, says where the
  sign-in comes from. On Windows only Firefox's can be read, so there is
  nothing to choose: when Firefox is on the computer
  (`Browser::found_here`: its profiles' folder is there; nothing in it is
  read), a first start signs in with it at once (`App::sign_in_alone`;
  not after Sign out, which is remembered until the next sign-in,
  `Settings::signed_out`: that start waits for Continue, or signing out
  would last only until YTFast is opened again),
  and the card, when it shows, says the three steps and what is done
  ("Firefox is on this computer", Open it, Get Firefox). Where any
  browser can be read (a Mac), the browsers found stand as tiles, the
  rest behind "Other browsers". Each has its logo and what the Mac wants for it
  (`signin::asks`), and `signin::journey` shows what comes after Continue.
- **The guide** (`app/guide.rs`, `views/guide.rs`, from 1.32.0; the owner: "it
  guides me through on how to give it permission and makes a popup") is a
  second window, above the others, for when YTFast's own is covered: beside
  the Mac's password box (Chrome, Edge, Brave), beside System Settings (Safari's
  Full Disk Access, which it watches for and then signs in), and over the
  browser while somebody signs in there. Its pictures have the Mac's own
  colours, where the blue button is often the wrong one: what to press is
  ringed in red, never recoloured. macOS 27.3 lists no app that was not added by
  hand and warns first (`Machine::warns`); an app's icon can no longer be
  dragged into the list there, so the guide shows the +. A second window must
  say the same `max_texture_side` as the first (`guide::OneSheet`), or egui
  throws away the letters the first was laid out with.
- The sign-in, still: a failure shows in the same card, set
  apart, with Try again (and a Mac's Open Full Disk Access). Which card it
  is comes from `App.machine` (`Machine`: the kind of computer and its
  browsers), never from `cfg!`, so each can be drawn anywhere. In a short
  window the logo and name take less room, and a card taller than the
  window scrolls.
- Menus are YouTube Music's, in its order (read on the owner's account,
  31 October 2026; `widgets::song_menu`, `widgets::card_menu`). A song:
  Play next, Add to queue, Start mix (the owner wanted Play next first),
  Save to library, Add to liked songs, Save to playlist, Remove from
  queue or playlist, Go to album, Go to artist, View song credits, Share,
  Remove from history (History), Pin to Listen again, Not interested and
  Don't recommend artist (Home), Dismiss queue (Up next: the queue goes,
  and the music with it). A song's card offers a song's menu. An album or
  playlist: Shuffle play, Start mix, Edit playlist (own), Play next, Add
  to queue, Save to library, Save to playlist (the whole list, YouTube's
  `ACTION_ADD_PLAYLIST`), Go to artist, Share, Delete playlist (own),
  Pin, Not interested. An artist: Shuffle play and Start mix (YouTube's
  own lists from its menu, `Menu::shuffle` and `Menu::mix`, the same as
  its page's Shuffle and Mix; Shuffle play shuffles here, as an album's
  does; Radar's artists keep them from their cards, `ArtistPick`),
  Subscribe, Share, Pin. The entries
  YouTube carries out by its own tokens (pin, a song in the library,
  Remove from history, Not interested, Don't recommend artist) send the
  token the row's menu holds (`read::Menu`, read with each row and card,
  never saved; `Session::feedback`), show at once (`App.pinned`,
  `App.songs_saved`; a row taken off its page) and are put back on a
  refusal. Credits come from their page into a dialog (`read::credits`).
  The playing song's menu comes from its details when its row brought
  none (`App::song_menus`). Download and Report are left out. A
  right-click on a playlist in the menu on the left opens its Library
  card's menu (YTFast's own: YouTube Music has none there), every one
  taken as in the library (`widgets::card_menu_in_library`); Liked
  Music's has no Save to playlist or Share, as YouTube's. An album's or
  playlist's header (read signed in, 8 November 2026): Edit (own) or
  Save, Play, Share and ⋮, 16 apart; its ⋮ (`page::header_menu`):
  Shuffle play, Find in playlist (own, and Liked Music), Start mix,
  Play next, Add to queue, Save to playlist, Go to artist (an album),
  Share, Delete playlist (own), Pin to Listen again, from the header's
  own menu (`Header::menu`); an artist's ⋮ ends with Pin too. Find in
  playlist is YouTube Music's find bar ("Find on this page", Cancel or
  Esc closes it) over the songs, keeping those whose name, artists or
  album hold its words (`page::found_songs`; the window's own state, not
  the app's). A card pinned to Listen again shows YouTube's pin before
  its subtitle (`CardLook::pinned`, under `App.pinned`). An own
  playlist's menus also have Invite collaborators (YTFast's own place for
  it); a joined one's has Leave playlist where Save to library is.
- A playlist made with other people (`views/sharing.rs`,
  `app/sharing.rs`, `read/shared.rs`): each song's row shows the face of
  who added it before the line under its title (only where several people
  make the playlist, `App::made_together`), and its votes just before
  like, on any playlist whose rows bring them: the total alone, quiet, and
  nothing at zero; both arrows under the pointer, in the same place. The
  faces under the playlist's name open its people. Its own page's Sort
  lists YouTube's orders for it (Top voted...), each a loading of the page
  (`Request::Page`'s `order`), kept for the run. On the account's own
  playlists YouTube may offer to keep an order for everyone instead
  (`SortOrder::keeps`): those stand apart under YTFast's own orders, which
  change nothing. An own playlist's form has two tabs, General (with
  Voting, where the header has it) and Collaborate, whose switches are
  carried out at once, one at a time. Every place is YTFast's own: YouTube
  Music's were read from a signed-out page and its script, not seen.
- Every song's row says whether the account likes it: a page's rows by
  their like button, Up next's by their menu's "Add to liked songs"
  (read on the owner's account, 11 October 2026: every row of Liked
  Music, an album, an artist's page and Top songs, and two Up nexts said
  so, so it costs no request). Each song keeps it (`Track::like`,
  `read::row_rating`), under this run's choices (`App::known_like`,
  `App::like_of`). A liked song keeps its filled thumb shown in its row:
  where like is under the pointer on an album's, a playlist's and an
  artist's songs (YouTube Music's), before the length in Up next and in
  other lists (YTFast's own). The menu, the like button, the player bar
  and the + key start from it.
- Back and Forward: the top bar's arrows, the mouse's side buttons,
  Alt+Left and Alt+Right (Cmd+[ and Cmd+] on a Mac), and, as in Chrome,
  a sideways swipe of two fingers on a touchpad (`swipe.rs`, run by
  `views::show` before and after the page): what no part of the window
  scrolls of it (a shelf at its end leaves it over) pulls an arrow in
  from the page's side, and let go full it goes back (swiped right) or
  forward (swiped left). A swipe a shelf takes as it starts stays the
  shelf's; one up or down, the wheel turned sideways by Shift, and
  swipes under the player page or a dialog never go. Windows says
  nothing when the fingers lift, so a pause of 0.2 s ends a gesture
  there; a Mac's lift goes at once, and its glide is ignored. One swipe
  goes once: after one that went by such a pause, nothing swipes until the
  touchpad has been still for 0.5 s (`swipe::REST`; resting fingers and the
  glide's end went back two and three times until 1.20.1), and a frame that
  comes late is no pause.
- F (and the shortcut list) puts the player page in full screen: the
  window fills the screen (`ViewportCommand::Fullscreen`), the top bar and
  menu go, and in YouTube Music's look, Dynamic Background and Darky the
  cover or video takes the room left of a
  panel 30% wide (400 to 720; `now_playing::fullscreen_places`). The other
  looks have columns of their own (`now_playing::places`,
  `glassy::full_screen_places`). F or
  Esc leaves it, and so does leaving the player page; a Mac's own
  leaving is followed (`App::sync_fullscreen`). On Windows a maximized
  window leaves maximized first and is maximized again after: maximized,
  a window without Windows' title bar keeps out of the taskbar's strip,
  which showed black under the player bar in full screen.
- A picture keeps its shape (`Thumb::aspect`, from the height YouTube
  gives). A fan's video has no cover, only its video's 16:9 still: song
  rows, Up next and the player page show it whole in their square
  (`widgets::Fit::Whole`, YouTube Music's `ASPECT_FIT`), the player bar
  71 by 40, and cards fill their place, cut at the sides (`Fit::Fill`,
  `ASPECT_FILL`). The player page asks for the video's whole frame
  (`hq720.jpg`, `Thumb::whole_frame`), as a row's still is often its
  middle, zoomed, and takes the row's still when the video has none.
- Up next's header has "Save" at its right (the queue, greyed-out songs
  left out, to Save to playlist), and a radio's chips under it, as
  YouTube Music's ("All", "Popular", "Discover", "Deep cuts", "2010s",
  "J-pop"...: `read::queue_chips`, from its `next` reply). Another chip
  tunes the radio: shown chosen at once, its list is asked for from the
  song playing (`Request::TuneRadio`, one `next` request) and takes the
  place of the songs still to come (songs lined up by hand stay, songs
  already in the queue are not added again); more then come from the
  tuned list (`Queue::source`). Tagged with the queue's generation and a
  ticket: a late answer, or one for a queue replaced since, is dropped,
  and a failure chooses the chip before again (`App::tune_radio`,
  `App::radio_tuned`).
- Home (and Explore, a mood's Home: `Route::shelves`) shows the shelves
  YouTube sends first, and asks for its next ones as its end comes near
  (three screens before it shows, `page::LOAD_AHEAD`, so a fast scroll
  seldom reaches it), one batch at a time, as YouTube Music's own does
  (`Session::more_shelves`; a spinner while they come). The owner's Home
  sent three shelves first, then four more batches of three. Nothing
  holds a scroll at the end of what has loaded: it goes on into what
  arrives, as a long document scrolls on (a hold there, until 11 October
  2026, made scrolling pause and slow at each batch). Covers that arrive
  together go to the graphics card at most 1 MB a frame
  (`images::UPLOAD_PER_FRAME`), so no frame takes long. Covers download
  six at a time, the newest asked for first (`backend::PictureLine`):
  after a fast scroll the covers on screen come before those scrolled
  past (oldest first, they came about a second late). A whole Home's
  covers stay (room for 64 MB, `images::BUDGET`: at 150% a Home of 15
  shelves takes about 45 to 50 MB), and one let go of comes back from
  the backend's memory (16 MB of covers as YouTube sent them,
  `backend::PictureFiles`), decoded again in milliseconds, not
  downloaded again: at 32 MB a long Home's covers were downloaded again
  on every pass, late, which the owner saw as fast scrolls lagging.
  Home is kept for the whole run. Opened anew half an hour or more after
  it loaded (from another page, or as a window opens on it), it is loaded
  again, and what it showed stays until the new one arrives
  (`App::renew_home`, `HOME_FRESH`): a YTFast that runs for days (started
  with the computer) showed the Home of its first minute until 1.17.2.
  Not on the way back to it (Back returns to where it was left), and
  never by itself.
- Every page is a header and sections of songs or cards (`read::Page`), so
  one view draws Home, Explore, search, albums, artists and playlists.

## Easy to get wrong

- **The sizes are YouTube Music's, not taste.** The numbers in `theme.rs`
  and `views/widgets.rs` (`Row`) and in each view were measured on
  music.youtube.com at 1280 wide (bar heights, row heights, cover sizes,
  margins, colours). Do not round or "tidy" them; to change a screen,
  open the real one, measure it (the page's computed styles), then check
  the result in `--demo` beside it.
- **A picture keeps its shape.** `Thumb::aspect` comes from the height
  YouTube gives (a video's still without one is 16:9). Draw pictures with
  `widgets::cover_with` or `picture` (whole, `Fit::Whole`: rows, Up next,
  the player) or `cover_filled` (cards and search's top result,
  `Fit::Fill`), as YouTube Music's `thumbnailScale` says (`ASPECT_FIT`,
  `ASPECT_FILL`); never stretch a texture over a place of another shape. A
  placeholder takes the picture's shape (`widgets::shape_in`), so nothing
  moves when it arrives. A fan's video has only its 16:9 still: the player
  bar gives it 71 by 40.
- **Nothing holds a scroll at the end of what has loaded.** The next part
  of a page (Home's shelves, a search's results) is asked for three
  screens ahead (`page::LOAD_AHEAD`), and a scroll that reaches the end
  goes on into what arrives. Holding it there (first every movement until
  a pause, then only a glide) made scrolling pause and slow at each batch;
  the owner wants it to run on as a long document does. Covers that
  arrive together go to the graphics card at most 1 MB a frame
  (`images::UPLOAD_PER_FRAME`), so no frame takes long.
- **The pointer is YouTube Music's** (read from its stylesheet): a hand on
  whatever can be pressed (`theme::pointing`; round buttons, chips, pills,
  switches and menus already do it), and "not allowed" on the player's
  buttons
  and the player page's tabs when off (`theme::pointing_or_not`). One
  difference, the owner's choice: Up next's rows (dragged to a new place)
  show the open hand, cover included, closed while one is dragged, where
  YouTube Music shows move arrows; their ⋮ keeps the pointing hand (a
  button's hand is set after the row's, so it wins).
- **A tooltip is `theme::tip`**, never egui's `on_hover_text`. egui opens
  a tooltip under its widget, at the widget's left, wherever it fits:
  the player bar's lay on the bar's lower edge, against the window's.
  `tip` centres it under the widget; for something in the player bar,
  over it and clear of the bar.
- **Long lists draw only the rows on screen** (`widgets::rows`). Each row
  must add exactly one widget of its own, as `track_row_in` does: the rows
  not drawn are counted as one each, which keeps every row's ID (its open
  menu, its keyboard focus) the same wherever the list is scrolled.
- **What shows only under the pointer stays while its menu is open**
  (`widgets::menu_open`). A menu is a layer of its own: the pointer in it
  has left the card or the row, a ⋮ no longer drawn takes its menu with
  it, and egui drops the menu. Cards lost theirs so until 1.20.0. Up next's
  rows are known by their queue entry, not their place, or a radio's chips
  arriving above them would close an open menu too.
- **Menus go through `menus::Items`.** A view says what a menu could offer
  (an `Entry`, its icon, words and action), in any order; the listener's
  own order and what they left out (Settings, Menus; `Settings::menus`) are
  applied as it shows. A new entry needs a key that never changes, and its
  place in `Kind::entries`; saved orders put it after the entry it follows
  there.
- **A song's menu knows where it was opened** (`widgets::Place`): only a
  row on a playlist's own page offers "Remove from playlist", only Up next
  edits the queue. Greyed-out songs (`Track::playable` false) stay on
  their page but are left out of whatever plays.
- **The window draws only when asked.** The backend and audio threads wake
  it when they have something; `App::logic` asks again after 250 ms only
  while a song plays. Views ask with `request_repaint_after` and a reason to
  stop (typing pause, synced lyrics following). An unconditional repaint
  makes an idle window use CPU; two such loops have been fixed already.
  egui brings a frame asked for later forward by the time it predicts one
  takes (16.7 ms at 60 Hz): a steady animation asked with
  `request_repaint_after` runs faster than meant (66 ms became 49). Use
  `theme::repaint_in` for one; each drawn frame costs the processor a few
  ms in painting and the driver, whatever it shows. Count the frames
  with `tools/look/demo.ps1 frames` (a song playing: 4 a second; paused:
  none; Dynamic Background: 15; words lighting: 30) before trusting a
  short `cost`: with the screen asleep the same frames cost from 0% to
  10% of one core in waves of some 20 s.
- **Sideways scrolling is offered to the page first.** A scroll area that
  can scroll sideways takes it (egui empties `smooth_scroll_delta.x`);
  only what is left over pulls Back or Forward (`swipe.rs`, which
  `views::show` runs before and after the page). A new sideways scroll
  area gets this for free; anything that reads sideways scrolling
  without scrolling must empty it, or a swipe over it goes back.

## Where YTFast differs from YouTube Music

Where the look still differs from YouTube Music's (the rest is in
`docs/look/gaps.md`): YouTube Sans is not shipped (Roboto Bold stands in);
a playlist's rows have their votes at the right, their height as before
(YouTube Music's newer rows are 80 high, the votes on a third line);
emoji are one colour; there is no Comments tab; back and forward arrows sit beside the account
(a browser has its own); on Windows the window's own buttons take the
top bar's right corner, so the account and the arrows stand 16 before
them when the content would reach there; History and Settings are in the
account's menu; the playing song's bars do not move (moving ones would keep the window
drawing). The signed-in screens (the account's menu, Library, the playlist
form, an own playlist's buttons) were measured on 8 October 2026 with the
owner's account; nothing of theirs is in the notes. What it does
differently: clicking a song in History queues the rest of that list;
the playlist form's Collaborate is a tab (a switch for a new one, which
moves Private to Unlisted, where YouTube Music refuses); Up next shows the Autoplay
switch for radios too; F puts the player page in full screen (YouTube
Music's own full screen is the video's); Up next's rows show the open
hand; a liked song shows its filled thumb in Up next too; a song's menu
has Play next first and Start mix third; songs lined up by hand stay when
something else is played (Settings, "Keep my queue"; off, a click that would
replace two or more asks first); the menu on the left has
YTFast's own Radar under Library (G then R), with its station's Play
button, whose cards' menus offer "Not interested"; its playlists open
their menu on a right-click; the account's menu has only History,
Your stats, Settings and Sign out (YouTube Music's other entries open web
pages) and is YTFast's own design since 1.20.0, as is Settings: six tabs
(`settings::Tab`) of cards of rows, a row's whole width turning its switch.

