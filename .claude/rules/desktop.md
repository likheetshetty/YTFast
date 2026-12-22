---
paths:
  - "crates/ytfast/src/{main,store,tray,instance,login,discord}.rs"
  - "crates/ytfast/src/views/window_frame.rs"
---

# The window, the icon by the clock, settings and other launches

## How it works

- Closing the window leaves YTFast running (Settings, "Keep playing when
  closed", on by default), as Spotifast does, with fastframe-shell: the
  window is destroyed with what it held (its textures and fonts), and
  `App` lives on, `App::background` doing what keeps the music going (the
  backend's and the player's news, media keys, the updater) with no window
  (`Resident::headless_frame`), asleep until a thread, a media key or the
  icon wakes it (the song playing looked at each second). The icon by the
  clock (`tray.rs`, fastframe-tray: Windows' notification area, a Mac's
  menu bar, and a Mac's Dock icon too) brings the window back, made anew
  (`App::attach`), and its menu plays, pauses, skips and quits. One YTFast
  runs at a time (`instance.rs`, fastframe-instance): a second launch asks
  the first for its window and ends, before its log (which would empty the
  first one's); the demo has a slot of its own. `--quit` asks the one
  running to quit (`tools/look/demo.ps1 stop` uses it). With no window
  eframe saves nothing, so `store.rs` writes the settings and the queue
  into eframe's own file itself (at most every 30 s, and as YTFast quits).
  Measured in the demo on the owner's laptop (release build, a song
  playing): 1.9% of one core and 120 MB private with the window, 0.00% and
  83 MB with it closed; started hidden and idle, 0% and 6 MB.
- With "Keep playing when closed" off (or no icon), closing while a song
  plays (its ×, Alt+F4, the taskbar, a Mac's red button: one close
  request, `App::ask_before_closing`) keeps the window open and asks first
  ("Do you really want to close? There's a song playing.",
  `Dialog::ConfirmClose`), with "Do not ask again" ticked: Yes with it
  ticked turns the question off (Settings, "Ask before closing while a
  song plays", shown only then, turns it back on). Paused, the icon's
  Quit, or an update closing YTFast, never asks.
- "Start with the computer" (Settings, off by default; `login.rs`): YTFast
  opens without its window (`--hidden`, only the icon) when the user signs
  in: an entry in the user's own Run list in the registry on Windows (the
  installer takes it away when YTFast is uninstalled), a LaunchAgent on a
  Mac (`open -g`). Each start points it at the copy running.
- The queue is kept for the next run (`LeftOff`): saved with the
  settings (eframe's storage, key `ytfast-queue`; not in the demo), its
  songs around the one playing (20 before, 200 after), which played, and
  the second it was at (a music video's moment as its song's, each song
  with its like as it stands). At the first sign-in it is taken up paused
  there (`PlayState::LeftOff`): the player bar shows the song, its time
  and length, Up next the queue, and a Mac's media keys reach YTFast
  (fastframe-now-playing's `claim`); nothing is asked of YouTube until
  Play, which gets the song ready and starts it at that second. A jump
  before Play moves where it starts.
- The Discord status (Settings, off by default): the song playing on the
  user's Discord profile, as listening, with its cover, artists and bar,
  through the Discord desktop app's own local connection (a named pipe on
  Windows, a socket on a Mac; Discord in a browser has none), on a thread
  of its own (`discord.rs`), as YTFast's own Discord application
  (`discord::APPLICATION_ID`, made by the owner; a public ID). Nothing
  while paused. At most one change every 4 s (Discord takes five in
  20 s), a Discord not found looked for every 15 s, and an older Discord
  that refuses the listening form told it plainly. Never in the demo.

## Easy to get wrong

- **The window can go away; YTFast stays.** With "Keep playing when
  closed" on, closing destroys the window (fastframe-shell) and `App`
  runs on without one. Everything tied to a window's egui (textures,
  fonts, loaders, its `Context`) is set up in `App::attach` and let go in
  `App::window_gone`; threads wake YTFast through `App.waker`, never a
  captured `egui::Context`. Read the close request in `logic` (eframe
  skips `ui` for a minimized window, closed from the taskbar). With no
  window eframe saves nothing: `store.rs` does, only then, never beside
  eframe's own saving.
- **A new window opens behind a curtain** (Windows; `ytfast_window`,
  `AppWindow`). winit maximises a hidden window by showing it and hiding it
  again, and the window is on the screen before its first picture is handed
  over: a maximised YTFast flashed empty for some 60 ms, went for seconds,
  and came back (until 1.20.0). Now the saved `maximized` is taken out as
  the window is made (`window_builder`), the window is cloaked, shown and
  then maximised, and uncloaked in the second frame. Never hide it in
  between. The demo out of the way cannot show the fault (its window is
  never maximised): it was measured on an invisible Windows desktop
  (`CreateDesktopW`), looking at the window every millisecond. That call is
  the workspace's only `unsafe` code, in a crate of its own.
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
- **One YTFast at a time.** A second launch hands its request to the
  first (`instance.rs`) and ends before its log, which would empty the
  first one's. Whatever must run beside YTFast (`--version`, the
  updaters' helpers, `--update-dry-run`, `--quit`) runs before the claim.
  The demo's slot is its own.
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
