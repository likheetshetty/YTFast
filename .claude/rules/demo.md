---
paths:
  - "tools/look/**"
  - "crates/ytfast/src/{demo,driver}.rs"
---

# The demo, pictures and films of it

- `--demo` replaces the account with made-up music and no network or
  sound, for trying the interface and for screenshots. It can be open
  beside YTFast in real use without disturbing it: it keeps a log of its
  own (`ytfast-demo.log`), leaves the sign-in folders alone, saves no
  settings, and keeps its window's size in a file of its own
  (`demo-window.ron` in the cache folder). Its window closed, it runs on
  as YTFast does (its icon says "YTFast demo"): `ytfast --demo --quit` ends
  it.
- Its music videos, for "Songs instead of music videos": the album
  Skylines names its songs by their videos (`demo::official_video`; the
  songs come 0.3 s after its page, `Event::AlbumSongs`), and the playlist
  Late night holds a music video, a fan's video and one with no song
  (`demo::video_alone`).
- The check can be exercised in a cloud session up to the sign-in step with
  a fake Firefox profile (a `cookies.sqlite` with made-up YouTube cookies).
- The app can be seen in a cloud session in demo mode: run it under a
  virtual screen (Xvfb, with `libxkbcommon-x11-0`), click with `xdotool`
  and take screenshots with ImageMagick's `import`. Give the window
  keyboard focus first (`xdotool windowfocus`) or typing goes nowhere.
- On the owner's Windows laptop the demo can be driven without moving
  their mouse or taking the keyboard, with `tools/look/demo.ps1`. The
  owner uses the laptop meanwhile, so the demo opens itself out of the
  way (`YTFAST_DEMO_AWAY`, which the script sets; `app::demo_away`): its
  window far left of every screen, never given the keyboard, with no
  button on the taskbar (only its icon by the clock shows), its place
  neither read nor saved (a file of its own, `demo-away.ron`), the
  keyboard's media keys left alone, and full screen (F) only laid out,
  inside the window. Every button has a name for screen readers (set with
  `widget_info`): the script presses a button by handing its name to the
  demo (`ytfast --demo --press "Name"`, `driver.rs`), which presses it
  itself: a press through UI Automation brings the window in front,
  whatever the window asks for. The demo also saves its own picture and
  its own list of names and places (`--shot file.png`, `--names
  file.txt`, from 1.14.0): while the screen sleeps, as it does whenever
  the owner is away, `PrintWindow` gives a blank picture and UI
  Automation an empty tree (an older build is read through those two).
  It types by posting key messages to the window. Before every step the
  script
  looks where the window is, and closes the demo at once if it is on a
  screen or in front. Posted mouse moves do not work (the pointer is taken
  as gone at once), so the demo has a made-up pointer of its own (from
  1.14.1: `ytfast --demo --pointer "over Low Tide"`, or `at 520,300`,
  `down`, `up`, `click`, `menu` for the right button, `wheel 0,-300`,
  `off`; the script's `pointer -Text`), handed to egui with a frame's
  input, which the real pointer has no part in. It shows what shows only
  under the pointer: a row's buttons, a card's play button, tooltips, the
  menu a right click opens, a row carried in Up next, a list scrolled to
  its end. The demo out of the way also draws as
  the window in front does, though it never has the keyboard: egui counts
  nothing as having the keyboard in a window that has not, so the search
  box's suggestions never opened (go to the box, named "Search", with
  the made-up pointer, `click`, then type). A name said twice is counted
  from the top down, then from the left ("More#2"). Give new buttons a
  name, for this and for screen readers.
  search and tour give the window the keyboard, which brings it forward:
  not while the owner uses the laptop. The demo's covers are pastel;
  `YTFAST_DEMO_COVERS` makes them dark, bright or pale: look at a
  background with each kind before it ships (1.13.0's Apple Music Refine
  was matched to dark covers and was neon with a pale one); `mixed` gives
  each album one of the four, with something on it. Six songs have words and
  a pace of their own (`demo::OWN_WORDS`), for the lyrics stage: Neon
  Harbour, Low Tide, Honey & Thunder, Kites Over Lisbon, Wildflower Static
  and Faraway Radio. A large
  screen, on that laptop's
  smaller one: `YTFAST_DEMO_ZOOM` lays the demo out as another screen's
  (0.4962 at 1707 by 715 is a 3440 by 1440 screen, at 1270 by 715 a 2560
  by 1440 one, at 953 by 536 a 1920 by 1080 one), smaller. The demo starts
  in YouTube Music's look (it saves no settings); Settings' look buttons
  (`Theme::OFFERED`, by the names Settings shows: "Dynamic Background",
  "Better-YTM"...) can be pressed by name, on its Appearance tab (Settings
  opens on the tab it was left on: press "Appearance" first), and `YTFAST_DEMO_LOOK`
  (a look's name, as Settings lists it) starts the demo in that look.
  "Beach weekend" (in the menu on the left) is a playlist made with two
  friends; its Copy invite link gives a link that, typed in the search box
  with Enter, opens a friend's "Picnic" and asks to join it
  (`demo::INVITE`; `jct=ended` is refused). "Gym"'s Sort shows the orders
  YouTube keeps for everyone; every other playlist is private.
  Whether something moves well shows only in a film (from 1.16.0):
  `tools/look/demo.ps1 film -Name open -Frames 30 -Text "press Open the
  player page"` (`ytfast --demo --film "30|folder|press Name"`,
  `driver.rs`) saves so many frames one after another, each a sixtieth of
  a second of the demo's own clock after the one before, however long
  each took to draw and to keep, at half size, in
  `target\look\film\<name>`; what starts it (a press, or a step of the
  made-up pointer) is carried out in its first frame.
  `tools/look/film_sheet.py` lays the frames out on one sheet (`--crop`
  for a part of each, `--gif` for a moving picture). The frames are the
  same on every run. What YTFast times by the real clock (a short
  message) is not for a film.
  The demo is signed in at once, so the sign-in screen never shows in it;
  `YTFAST_DEMO_SIGNIN` keeps the demo on that screen in one state, on a
  made-up computer: `loading`, `windows`, `windows-no-firefox`,
  `windows-failed`, `mac`, `mac-loading`, `mac-safari`, `mac-failed`, or the
  guide at `guide-password`, `guide-disk` or `guide-browser` (inside the window:
  a second one would open on the owner's screen)
  (`App::sign_in_for_pictures`).
  `YTFAST_DEMO_OPENING` (seconds) opens the demo as YTFast is opened: the
  last run's Home and menu at once, the sign-in taking so long, and then
  Home with its shelves in another order (`demo::seen`).
- On a Mac (tried on 28 December 2026) the same flags work by hand:
  `YTFAST_DEMO_AWAY=1 ytfast --demo &`, then `ytfast --demo --press`,
  `--demo --names`, `--demo --shot` and `--demo --quit`; its window was on no
  screen then; on macOS 27.3.1 (29 December 2026) it opens at the screen's top
  left all the same (behind the program in front, which keeps the keyboard):
  not while the owner uses the Mac, until that is mended. Never leave `--demo` out of one: `ytfast --quit` closed the owner's
  own YTFast (29 December 2026), and the next one opened in its place. From 1.27.0 it never comes in
  front (`native_options`: a program macOS may not put there; asking it not to
  did nothing). One built before takes the keyboard from whoever types, as it
  opens: never start one while the owner uses the Mac. Processor use: `ps -o cputime= -p <pid>` twice; memory:
  `footprint <pid>`.
- The owner's own YTFast can be looked at without touching it:
  `tools/look/window.ps1` saves a picture of the installed copy's window
  as it is (`PrintWindow`: no press, no key, no focus), in
  `target\look\real`. It shows their account (their playlists, the song
  playing), so it goes to nobody but the owner. Look there first when the
  owner says something looks wrong: what they see is that window
  (maximised, 1707 by 1019 points), and 1.13.1's Apple Music Refine was
  wrong only there (its top bar began in the middle of the menu).
- On the owner's Windows laptop, never start the installed YTFast from
  an assistant's session in the Claude desktop app. That app is a
  packaged app: a program started from its session writes some new files
  under `%LOCALAPPDATA%` into Claude's own storage
  (`Packages\Claude_...\LocalCache`), and reads a private copy before the
  real file. A YTFast started there holds the real lock of its slot but
  publishes its address for other launches (`instance.key`) in that
  private storage, where the owner's taskbar and Start menu cannot read
  it: their click finds YTFast running, gets no answer for 3 s, and ends
  without a window or a word (12 November 2026, "I can't open the app";
  since 14 November the owner's copy starts with the computer without a
  window: that one is theirs, leave it running). After replacing the installed
  program, leave it closed: the owner opens it. Before a `--quit` from
  such a session, delete a private copy of the address left there
  (`...\LocalCache\Local\io.github.likheet.ytfast\data\instance\instance.key`),
  or the request goes to a copy that ended long ago. A demo started
  through Explorer runs outside that storage, does not see the demo
  running, and opens a second one on the screen: start the demo only
  with the script.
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
