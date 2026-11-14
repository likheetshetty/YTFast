# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

@docs/new-chat.md

AGENTS.md (above) is the guide every coding assistant reads: who the owner
is, what YTFast is, the layout, the rules, and what has been tested. Keep it
the source of truth. What follows is only what it leaves out.

## Commands

AGENTS.md has the three checks to run before pushing. The rest:

```sh
cargo run -p ytfast                 # the app (needs a signed-in browser)
cargo run -p ytfast -- --demo       # made-up music, no account, no sound
cargo run -p ytfast -- --verbose    # everything in ytfast.log, not only warnings
cargo run -p ytfast-check           # the step 0 check

cargo test -p ytfast-core read::page          # one module's tests
cargo test -p ytfast-core seeking_lands_exactly   # one test, by name
cargo test -p ytfast queue                    # the app crate's tests

cargo build --release --locked -p ytfast -p ytfast-check   # what CI builds

# a real YouTube H.264 video decoded in time (never commit the file)
YTFAST_TEST_VIDEO=path/to/video.mp4 cargo test --release -p ytfast-core decodes_a_real_video_in_time
```


- Tests sit beside the code, in a `mod tests` at the foot of each file.
  `crates/ytfast-core/tests/` holds only the saved replies and the test
  tone; there are no separate test programs.
- The app's own rules are tested in `app.rs` without its threads:
  `App::with` takes `Backend::for_tests()` and `Audio::for_tests()`, whose
  receivers show what the app asked for, and `Harness::answer` hands it an
  `Event` as the next frame would. Add a test there for a new rule about
  stale answers, the queue or the account.
- Two checkouts (git worktrees) must not share one `CARGO_TARGET_DIR`:
  cargo names a workspace's crates the same in each, so one checkout's
  crates pass as fresh in the other's build.
- The compiler is pinned (`rust-toolchain.toml`, 1.98.0). CI names the same
  version in `RUST_TOOLCHAIN` (`.github/workflows/ci.yml`): change both.
- CI builds with `--locked`, so a dependency change must come with its
  `Cargo.lock` change. It checks formatting on Linux only.
- A debug build is fine to listen to: dependencies are built optimised even
  in debug (`[profile.dev.package."*"]`), and without debug info, which
  made each build much larger. Run `cargo clean` now and then all the
  same: cargo keeps every old build until then (`target/` reached 100 GB
  in three weeks).

## How one feature runs through the code

Nearly every feature is the same round trip through five places:

1. A view (`views/`) draws from `&App` and calls `app.act(Action::...)`.
2. `App::apply` (`app.rs`) shows the result at once and sends a
   `Request` to the backend.
3. `backend.rs` starts each request as a task of its own, so answers come
   back in any order. The task calls a `Session` method (`innertube.rs` to
   read, `library.rs` to change the account), which builds the request and
   hands YouTube's reply to a reader in `read/`.
4. The task sends an `Event`, and `App::handle_events` takes it in at the
   start of the next frame.
5. Every backend task answers from `demo.rs` when `shared.demo` is set. A
   new `Request` needs that branch too, or `--demo` shows nothing for it.

One frame runs `App::logic` first: `App::background` (events, media
keys, the icon by the clock, other launches, and the actions they
pushed), then the close request. Then `App::ui`: shortcuts, cover
colours, lyrics and related when wanted, the views, then the actions the
views pushed. eframe also runs `App::logic` alone while the window is
minimised or hidden (it draws nothing then), and with the window closed
(YTFast playing on) the shell runs `App::background` alone
(`Resident::headless_frame`), so whatever keeps the music going belongs
there, not in `App::ui`.

## Easy to get wrong

- **The sizes are YouTube Music's, not taste.** The numbers in `theme.rs`
  and `views/widgets.rs` (`Row`) and in each view were measured on
  music.youtube.com at 1280 wide (bar heights, row heights, cover sizes,
  margins, colours). Do not round or "tidy" them; to change a screen,
  open the real one, measure it (the page's computed styles), then check
  the result in `--demo` beside it.
- **A look restyles; it never moves a part.** The owner's rule (13
  November 2026, Premium too): "themes just change the CSS". Every look
  puts every part where YouTube Music's look puts it, at the same size.
  A look may change colours (`PALETTE`), what lies behind the window,
  the font, corners, glass, edges and shadows, and nothing else. (One
  part is excepted from 1.17.0, at the owner's later word: the player
  bar, which may float as the dock; see "The dock is the one exception"
  below.) The other
  exception, told to the owner: the lyrics' own type (its size, blur and
  how words light) is each look's, inside the same panel
  (`now_playing::lyrics`). So never write a `theme::premium()` (or
  `dynamic()`, `apple_refine()`, `glassy_blur()`, `darky()`) check that
  changes a size, a place, an order, an icon, or whether a part is there:
  such a check may choose a colour, a `CornerRadius`, a fill or a frame.
  The bar heights, the menu's width and the page's foot are constants
  (`theme::TOP_BAR_HEIGHT`, `PLAYER_BAR_HEIGHT`, `GUIDE_WIDTH`,
  `PAGE_FOOT`), and `theme::Grid`, `responsive`, `display1` and
  `display2` ask no look. `*_puts_things_where_youtube_music_does`
  (`app.rs`, one test for each look) draws eleven screens at three
  window sizes and compares every named part with YouTube Music's look,
  to a point; `a_menus_entries_stand_in_the_same_places_in_every_look`
  does the same for a menu, and
  `the_search_suggestions_stand_in_the_same_places_in_every_look` for
  the search box's list (a look on glass draws that list as a panel of
  its own, clear of the box: its frame starts lower, its rows do not). A
  new look needs all of them to pass before anything else. They draw every look in Roboto: a look's own font sets
  words a little wider (Inter moves a row of chips up to 18 at the
  owner's window), which no look can help. When a look still looks
  wrong, change its style; if only another layout would help, change the
  layout for every look, and say so. History: until 1.15.0 Premium had a
  layout of its own (1.2.0 took it away and the owner disliked it, 1.2.1
  put it back), Apple Music Refine floated its bars as pills, and the
  two store looks had a player page of their own; measured then, 74%, 37%
  and 12% of the parts stood somewhere else than in YouTube Music's look.
- **The dock is the one exception to the looks' one layout**
  (`views/dock.rs`; the owner's word, 14 November 2026: "some themes can
  change a couple of components, maybe like the current playing bar").
  In the looks that have one, with Settings' "Floating player bar" on,
  the player bar's parts stand in a capsule and not where YouTube Music
  has them. The bar's strip keeps `theme::PLAYER_BAR_HEIGHT`, so nothing
  above it moves. The layout tests (`*_puts_things_where_youtube_music_
  does`) run with the dock off (`parts_at` turns it off);
  `the_dock_floats_under_the_page` (`app.rs`) and the tests in `dock.rs`
  hold the dock: its parts inside the capsule, play on its middle whether
  it is wide or small. Play, previous and next stand in the dock's
  middle, so nothing may open over the middle: a narrow window's volume,
  repeat and shuffle open in a capsule over the dock
  (`the_narrow_docks_controls_open_over_it`; the bar across the foot
  opens them over the song's words, which in the dock's first build hid
  play). What the dock holds is told by the window's width, never by how
  wide some words are just now (`dock::right_of_play`), or its buttons
  come and go as the time's digits change. What floats over the player
  bar (the bar for ticked songs) stands on the dock's middle line where
  the dock is worn (`dock::middle`), or the two stand on two middles.
  Look at a change to the dock in windows 960, 1000 and 1100 wide too,
  with the menu closed, with a song ticked, and with its queue open.
  Whatever rises from the dock (the narrow window's capsule, the queue's
  panel: `dock::queue`) is drawn in a layer of its own over the page
  (`egui::Popup`, `egui::Area`): the dock's own panel is clipped to its
  strip, and takes no pointer outside it. The queue's panel hosts
  `queue_panel::list` as it is, so a change to Up next shows in both
  places; it closes itself when it cannot show (the player page open, no
  dock), and the dock stays wide while it is open. The dock has no room
  to spare: a new button there moves `dock::right_of_play`'s widths, so
  look at what goes (the time went at 1280 until the time and the
  volume's slider shared one place, `player_bar::Slider::Shared`).
  Another part that leaves YouTube Music's place needs the owner's word
  first, and a test of its own.
- **What each look keeps of its own.** Dynamic Background: the playing
  song's colours behind everything (`dynamic.rs`), glass, Inter on
  Roboto's line heights (`theme::on_robotos_lines`: without them each
  line of text is a point taller), its own corners
  (`views/dynamic.rs`), and Better Lyrics' large blurred lyrics
  (`docs/look/dynamic-background.md`). Premium: charcoal, an accent, the
  song's colours washed behind the window, rounder corners
  (`docs/look/premium.md`). Glassy Blur: Dynamic Background's look (its
  CSS carries that theme, so `theme::dynamic()` holds for it too; a check
  of `theme::glassy()` made after `theme::dynamic()` reaches Darky only),
  SF Pro and Apple Music's lyrics (`views/glassy.rs`, `Style`). Apple
  Music Refine: the playing song's cover behind every page, dark and calm
  whatever the cover (`dynamic::APPLE_REFINE_WASH`), its glass
  (`better_lyrics.rs`), SF Pro, and the same lyrics at its size; their
  lyrics break lines as Chrome does (`lyric_lines::layout_as_browser`).
  Darky is drawn but not offered in Settings (`Theme::OFFERED`). A
  theme's `style.rics` may use Better Lyrics' rics language (variables,
  `@if`, nesting): compile it as Better Lyrics does (rics, its version in
  Better Lyrics' `package-lock.json`) before reading a colour or a corner
  from it, never paste it raw (`docs/look/better-lyrics-themes.md`). A
  look's window can be clear, so dark words on white use `PALETTE.ink`,
  never `PALETTE.window`. A clear colour hides nothing: never paint
  `PALETTE.window` to cover part of a shape (Explore's mood buttons
  showed whole in their stripe's colour in Apple Music Refine: cut the
  shape to its part with a clip instead), and whatever lies over a page
  (a dialog, a menu, a bar) needs a fill that can be seen in every look
  (until 1.14.0 Apple Music Refine's panel colour was clear, and its
  dialogs' words lay on the page's): look at a dialog and a menu in each
  look after changing either. Tests that draw in a look call `theme::set`
  themselves (it is per thread).
- **Motion is paint, and it ends.** What moves (`motion.rs`) is drawn
  larger, elsewhere or fainter for a few tenths of a second; the widget
  keeps its place and size, so the looks' layout tests stay true while it
  moves. Ask for motion with `motion::spring` (or `toward`, `rect`), which
  asks for a frame only until it rests: never a `request_repaint` of your
  own for it. YouTube Music's own look takes none of it (`motion::on`):
  there, and at rest in every look, each pixel is as it was before 1.16.0.
  Look at motion in a film (`tools/look/demo.ps1 film`), never in one
  picture. After a new animation
  `motion_ends_and_an_idle_window_draws_nothing` (`app.rs`) must pass: it
  moves the pointer over a card, opens and closes the player page and
  the dock's queue, and changes page in every look, and fails if the
  window still asks for
  frames a second and a half on. `theme::repaint_in` is
  `#[track_caller]`, so `ctx.repaint_causes()` names whoever asked for a
  frame (the test prints it).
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
- **Apple Music Refine's corners for small covers are for covers.**
  `widgets::drawn_radius` gives a picture the corners it is drawn with
  (16 for a row's cover, 8 for a smaller one, an artist's round picture
  left round): whatever is drawn over a picture, or in its place before
  it arrives, takes them too, or its corners stand out past the cover's.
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
- **What installs an update must leave YTFast as the listener left it.**
  "Restart to update" opens YTFast again; a version put in as YTFast
  quits must not (`update::STAY_CLOSED`, handled in `main` before the
  claim and the log: a run with it never opens a window, claims the slot
  or makes the log new), and one put in while YTFast runs without a
  window brings it back without one (`--hidden`,
  `App::update_while_hidden`). The demo comes back as the demo
  (`App::relaunch_words`): whatever words the helper starts YTFast with
  are all the new run knows. Whatever is added to `main` before the
  `STAY_CLOSED` line runs in that run too. A version goes in by itself
  only while nothing sounds, and at most three times (`CLOSING_TRIES`):
  a way that tries again without a count would download and restart for
  ever when a version cannot go in. Try a change to the updater with
  `tools/update/rehearse.ps1` (AGENTS.md, "Where things can be tested"):
  GitHub gives it nothing to find until a release carries the change.
- **Give every new button a name** (`response.widget_info`). Screen
  readers need it, and it is how the demo is driven on the owner's laptop
  (see AGENTS.md, "Where things can be tested").
- **The demo's window never comes forward.** The owner uses the laptop
  meanwhile, and three things that looked right were not (November 2026).
  .NET's `MainWindowHandle` is the window library's unseen helper window
  (empty, at 0, 0, counted as visible) whenever the app's window is not in
  front: find the window by its name (`AppWindow` in
  `tools/look/demo.ps1`). A press through Windows' UI Automation brings
  the window in front whatever its style: the demo presses its own
  buttons (`--press`, `driver.rs`); reading names that way is safe, but
  gives nothing while the screen sleeps, nor does `PrintWindow`, so the
  demo saves its own picture and list of names too (`--shot`, `--names`).
  A mouse message posted to the window is taken as gone at once: the demo
  has a made-up pointer (`--pointer`, from 1.14.1) and draws as the
  window in front, so what shows only under the pointer and the search
  box's suggestions can be looked at. Look at them in each look after
  changing a row, a card, a menu or a bar: faults sat there unseen until
  then.
  And
  eframe opens a window where its file says even with `persist_window`
  off: the demo out of the way has a file of its own (`demo-away.ron`).
  Start the demo only with the script, which looks where the window is
  before every step and closes the demo if it is on a screen or in front.
- **A look's background is checked with four kinds of cover.** Dark,
  pastel, pale and bright (`YTFAST_DEMO_COVERS`): a rule that suits one
  can be ugly with another, as 1.13.0's Apple Music Refine was (matched
  to its store pictures' dark covers, neon with a pale one).
  `no_cover_makes_a_background_loud` (`dynamic.rs`) keeps its backgrounds
  dark.
- **A menu's YouTube entries need its row's tokens.** Pin to Listen
  again, a song's Save to library, Remove from history, Not interested
  and Don't recommend artist are carried out by YouTube with tokens each
  row's or card's menu holds (`read::Menu`, `TrackMore::menu`,
  `Card::menu`): never make one up, never save one (`#[serde(skip)]`),
  and show an entry only where its token came. A new reader of rows or
  cards calls `read::menu_of` too.
- **Long lists draw only the rows on screen** (`widgets::rows`). Each row
  must add exactly one widget of its own, as `track_row_in` does: the rows
  not drawn are counted as one each, which keeps every row's ID (its open
  menu, its keyboard focus) the same wherever the list is scrolled.
- **A song's menu knows where it was opened** (`widgets::Place`): only a
  row on a playlist's own page offers "Remove from playlist", only Up next
  edits the queue. Greyed-out songs (`Track::playable` false) stay on
  their page but are left out of whatever plays.
- **Every page loading is numbered** (`Request::Page { load }`). An
  answer or `Event::MoreRows` for an older loading is dropped, and the
  backend stops following an older loading's batches.
- **A stale sign-in is mended in one place.** `Session::send` reads the
  browser's sign-in again and repeats the request; `Preparer::prepare`
  does the same when yt-dlp refuses its cookies. Do not add retries or
  "sign in again" prompts elsewhere; `Event::SignedOut` now means reading
  it again did not help either.
- **egui is a pinned fork.** The root `Cargo.toml` patches egui, eframe and
  winit to fixed commits of Spotifast's forks, and both crates take
  fastframe at one tag. Move all of them together. The frame's entry points
  here are `eframe::App::logic` and `eframe::App::ui`, not the older
  `update`: follow the calls already in `views/` rather than older egui
  examples.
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
- **The window can go away; YTFast stays.** With "Keep playing when
  closed" on, closing destroys the window (fastframe-shell) and `App`
  runs on without one. Everything tied to a window's egui (textures,
  fonts, loaders, its `Context`) is set up in `App::attach` and let go in
  `App::window_gone`; threads wake YTFast through `App.waker`, never a
  captured `egui::Context`. Read the close request in `logic` (eframe
  skips `ui` for a minimized window, closed from the taskbar). With no
  window eframe saves nothing: `store.rs` does, only then, never beside
  eframe's own saving.
- **A minimised window's place is not the window's.** eframe writes the
  window's place and size (the `window` entry of its file) just before it
  asks the app to save, as Windows gives them: for a minimised window,
  -32000 and 158 by 26. A YTFast closed from the taskbar or asked to quit
  while minimised then opened small, in a corner, its maximised window
  forgotten. `App::keep_window` (first in `eframe::App::save`) puts back
  what the window had before; `store::minimised` tells the two apart.
  Keep it first in `save`. To try it for real, the demo must be on the
  screen (it keeps its window in `demo-window.ron`; out of the way it
  keeps none): only with the owner's leave. Minimise it, close it from
  the taskbar or with `--demo --quit`, and read that file's `window`.
- **A song that cannot go on waits where it stopped.**
  `PlayState::Failed` keeps the place in `Playback::start_at`
  (`App::stopped_at`), as `PlayState::LeftOff` does: the player bar shows
  it, Play starts there, a jump moves it (`App::waits_for_play`). The
  player holds nothing of the song meanwhile, so never read
  `audio_status` for a song in either state.
- **One YTFast at a time.** A second launch hands its request to the
  first (`instance.rs`) and ends before its log, which would empty the
  first one's. Whatever must run beside YTFast (`--version`, the
  updaters' helpers, `--update-dry-run`, `--quit`) runs before the claim.
  The demo's slot is its own.
- **The installer's `AppId` never changes** (`packaging/windows/ytfast.iss`):
  Windows tells an update from a new program by it. Every release from
  the first with the installer carries
  `ytfast-v<version>-x86_64-pc-windows-msvc-setup.exe`: installed copies
  update from it.
- **Playlist IDs come in two forms.** A playlist's page is `VL` plus its ID
  (Liked Music is `VLLM`); changes to it take the ID without `VL`
  (`library::bare`). `Route::browse` turns `VLLM` into `Route::Liked`, so
  Liked Music is one page however it is reached.
- **Skip or stop.** Only a problem with the song itself moves on to the
  next: `PrepareError::Unavailable` (yt-dlp's words for a removed, private
  or blocked song, `YtDlpError::song_unavailable`), `NoPlayableAudio`, or
  audio that cannot be decoded (`PlayFailure::song_only`). Anything else
  (the sign-in, the network, YouTube slowing the account down, a download
  that broke off part way) leaves the queue where it is, as
  `PlayState::Failed`, and Play tries again. `App::song_failed` also stops
  after `MAX_SKIPS` songs in a row, so a problem every song has can never
  run through the queue.
- **One fetch per song.** `Shared.prepared` keeps one cell per song, so a
  song made ready ahead and then played is fetched once (at most
  `READY_AHEAD` kept). `Shared.details` does the same for what likes,
  lyrics and Related all need. A download holds its song weakly
  (`stream::fetch`): once the player and the songs made ready ahead let go
  of it, it stops. Keep it that way, or skipping downloads in bulk.
- **The next song is in the player before it plays.** For gapless and
  the crossfade, `Command::Next` puts the queue's next song in the player
  while one plays; the player says when it is heard (`Status::moved_on`),
  and only then does the queue move on (`App::moved_on`: no Stop, no
  Play, either of which would leave a gap). `App::keep_ahead` runs after
  every action and each frame's events, and lets it go once
  `App::may_follow_on` no longer holds. A new way to change the queue
  needs nothing more; a new reason for songs to start the usual way (as
  the video mode) belongs in `may_follow_on`. `moved_on` is read before
  `ended` in `handle_events`: the song that ends may be the one moved on
  to.
- **Radar's page is made, not loaded.** `Route::Radar` never reaches
  `Request::Page`: `App::show_current` opens it from the Radar kept
  (`App::open_radar`) and `App::ask_for_page` makes a new one
  (`Request::Radar`, numbered so a late answer is dropped). Its page is
  drawn again from `App.radar` and `App.listening` whenever it shows, so
  what was played or marked Not interested since leaves at once, with no
  request. Plays are noted in one place, `App::listened_report_at` (once
  per play, as its report is finished); whatever ends a song in a new way
  sets `Playback::ending` first (`Finished`, `Skipped`), or it counts as
  stopped. Plays on the listener's other devices come only from the
  account, when Radar is made (`Listening::take_account`): the backend
  takes them into its copy of the record and the window into its own, so
  taking the same account in again must add nothing (a play already
  noted in its History group's time is skipped). Radar's limits on
  requests are in AGENTS.md's list: keep them.
- **Radar's station owns its queue.** While the queue playing is the one
  `App::play_radar` made (`StationRun::generation`), `App::ask_for_more`
  asks the station, never YouTube's Up next, and a reaction steers it
  where it happens: a like or dislike in `Action::Rate`, an early skip in
  `Action::Next` before the next song starts, a song heard to its end in
  `App::note_play` (that one only leans, so the song made ready ahead
  stays). Steering takes the station's songs still to come out
  (`Queue::take_coming`, never songs lined up by hand) and picks again.
  Don't steer from inside `App::start_from`'s work: `note_play` runs
  there, which is why it never chooses again. A station radio's answer
  carries the station's number; one for another station is dropped.
- **The equalizer runs on the sound device's thread.** Nothing there may
  wait: `eq::Processor` takes new settings with `try_lock` and keeps the
  old ones a block longer when the window holds the lock.
- **The video mode keeps to the queue.** Only `App::play_tracks` turns it
  off (every new queue passes through it); Next, Previous, a song ending
  and Up next keep it. `Playback::version` is the ID asked for and
  `App::version_of` the one wanted: a `Prepared` for the other version
  (the switch moved meanwhile) starts the right one instead
  (`App::prepared`). A moment moves between a song and its video only by
  YouTube's map (`App::moment_in`, `App::lyrics_clock`), never as the
  same second. The video's thread decodes only while the player page
  draws it (`App::video_drawn`), and the window is asked to draw again
  only while the music runs.
- **Answers about the queue are tagged.** Up next answers carry the queue's
  generation (`Queue::generation`) and playlist answers a ticket
  (`App::wanted_playlist`); one for a queue since replaced is dropped. Do
  the same for any new answer that changes what plays.
- **Lyrics are checked against each other.** Musixmatch can hold another
  version under the same name (YOASOBI's アイドル sung in English, as
  "Idol", the same length): its word-timed lyrics show only when half
  their lines are YouTube's or LRCLIB's too (`lyrics::same_words`).
  Musixmatch's list of translations is empty for some songs that have
  them (Lemon): ask anyway (`Song::may_have`). Its rōmaji is a
  "translation" into `rj`.
- **Google Translate's free address answers HTTP/2 with 429** (too many
  requests) when an app asks; it answers HTTP/1.1. Its client is its own
  (`translate::client`, made the first time lyrics are translated); never
  hand it the shared download client.
- **The icons are YouTube Music's own.** Draw them with
  `theme::paint_icon`, which takes YouTube's 18 design at 18 and under
  (`Icon::small`). A new one: take YouTube's file for that place (read
  the page's `yt-icon`: fonts.gstatic.com
  `youtube_outline_experimental/<name>/v<N>/<size>px.svg`, `youtube_fill_`
  for a filled one), its 18 design too when a menu draws it, and add it to
  `Icon` (and to `small`). They are Google's, not open: for the owner's
  use only (THIRD-PARTY-NOTICES.txt says so).
- **egui's `has_glyph` cannot see emoji.** It counts a character as
  missing when it comes from the face that also draws its box "◻",
  which is Noto Emoji: check what is drawn by its picture, as
  `newer_emoji_are_drawn` (`theme.rs`) does.
- **Fonts for other scripts load when needed.** `theme::ScriptFonts` adds
  the computer's fonts for Chinese, Arabic, the Indian scripts and so on
  (about 60 MB) only once some text needs them. Text that reaches the
  screen from somewhere new must pass through `ScriptFonts::want_for`
  (see `words` in `app.rs`), or it may show as empty boxes.
- **Everything kept in memory has a limit** (pages 24, with Home, Library
  and Liked Music always kept; lyrics, related, details and covers too:
  64 MB of covers as pictures, 16 MB as YouTube's files). Give any new
  store one: the target is about 200 MB.
- **What the user chose sits on top of what YouTube said.** `App.likes`,
  `saved` and `subscribed` hold this run's choices over the page's own
  state; a late `Event::Liked` never replaces one. Changes go to YouTube
  one at a time, in order (`backend::serve`), and an `EditFailed` undoes
  what was shown only when no newer change to the same thing is on its way
  (`App::edit_answered`); a like goes back to what it was before. A
  song's own like comes with its row (`Track::like`): views read
  `App::known_like` or `App::like_of`, never `App.likes` alone, or a song
  liked before this run shows as not liked.
- **Sideways scrolling is offered to the page first.** A scroll area that
  can scroll sideways takes it (egui empties `smooth_scroll_delta.x`);
  only what is left over pulls Back or Forward (`swipe.rs`, which
  `views::show` runs before and after the page). A new sideways scroll
  area gets this for free; anything that reads sideways scrolling
  without scrolling must empty it, or a swipe over it goes back.
- **The folder on disk is `YtFast`**, not `YTFast`
  (`ProjectDirs::from("", "", "YtFast")`, in the app and the check alike).
  Renaming it would lose the helpers and download them again. Each open
  run keeps its sign-in folder (`app-sessions/<pid>`) locked, so a second
  YTFast leaves it alone.
- **Settings** are saved by eframe under the key `ytfast`, in eframe's own
  folder named after the app id (`%APPDATA%\ytfast\data\app.ron` on
  Windows, `~/Library/Application Support/ytfast` on a Mac), not in
  `YtFast`. The demo keeps its window state in `demo-window.ron` in
  YtFast's cache folder, so it never writes the real file. `Settings` is
  `#[serde(default)]`, so a new field needs a default.
