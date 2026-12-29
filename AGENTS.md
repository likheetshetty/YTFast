# YTFast: guide for coding agents

Read this before changing anything. [docs/plan.md](docs/plan.md) has the
product decisions, phases and risks; this file is how to work in the code.
In a new chat, follow [docs/new-chat.md](docs/new-chat.md) first: which
laptop you are on, starting from GitHub's `main`, testing, shipping and
releasing.

## Who you are working with

The owner is **not a programmer**. They build YTFast by talking to AI coding
assistants. So:

- Explain in plain language. Say what changed for them, not how the code
  works. Avoid jargon; when a technical word is needed, explain it in a few
  words.
- Ask one clear question at a time, and only when the answer changes what
  you do. Recommend an option instead of listing many.
- Be exact about what was tested and how: "tested on this machine",
  "compiled only", "can only be tested on your laptop". Never claim
  something works on their Mac or Windows laptop unless they ran it there.
- They use a Mac (Apple Silicon) and a Windows laptop (Intel/AMD), and a
  YouTube Music Premium account.

## What YTFast is

YTFast (YouTube Music Fast) is a native, fast, light YouTube Music desktop
app: everything the YouTube Music desktop app does, at Spotifast's speed.
Songs play as sound; the video mode plays the queue's songs as their music
videos, decoded by YTFast itself. Premium only, Mac and Windows. No web
page inside the app, visible or hidden.

## Rules that always hold

### Sign-in and secrets

- Never print, log, save in a report, or commit cookie values, stream
  addresses or report addresses. Types holding them hide them in `Debug`.
  Messages pass through `redact::urls`.
- Keep only YouTube's cookies (`CookieJar::youtube_only`). A browser's cookie
  export holds every site's sign-in; drop the rest as soon as it is read.
- Cookie files go in private folders (0600 files, 0700 folders on Unix) and
  are deleted after use.
- Musixmatch's session (an anonymous token Musixmatch gives the app) is
  kept in `musixmatch-session.json` in the cache folder, readable by this
  user only. Never print or log it: musixmatch-inofficial writes part of it
  in its notes, so `main.rs` keeps that library to warnings, even with
  `--verbose`.
- The shared Radar's link (`cloud::Link`: the Turso database's key and the
  lock's) is kept in the computer's password store only: never in a
  setting, a file, a log or a chat. What goes to Turso is locked first.
- Never ask the owner to paste cookies or a cookies.txt file into a chat.
- The release signing key is the owner's alone (docs/releasing.md). Their
  copy sits in the project folder (`YTFast-releases/`, ignored by git):
  never read, print, search in, copy, move or commit it, and never loosen
  its rules in `.gitignore`. Only `ytfast-release` is given its path.

### Talking to YouTube

- All reading of YouTube's JSON lives in the `read` module (`src/read/`).
  Readers look for the piece they need wherever it is and return `None` or
  an empty list rather than failing. When a reply breaks a reader, save a real reply (nothing
  personal in it) to `tests/fixtures/` and add a test.
- Don't hard-code client versions or account details: they come from the
  page config (`ytcfg.rs`), with fallbacks. The one exception is the
  language: every request asks for English (`LANGUAGE` in
  `innertube.rs`), because some readers tell an artist from an album by
  YouTube's English words. Page and shelf titles are therefore English
  whatever the account's language.
- Keep to a normal listener's pace: never download in bulk, never loop
  requests. yt-dlp's documentation warns that accounts can be banned. The
  limits the code keeps now, which must not get looser:
  - The song after the playing one is made ready (downloaded) ahead, and
    again each time a queue change makes another song next
    (`App::prepare_next`), so quick queue edits can start a few downloads
    at once. At most three songs made ready are kept (`READY_AHEAD` in
    `backend.rs`); a download no longer kept or wanted stops.
  - The rest of a long list (a playlist, Liked Music, Library Songs) is
    asked for in up to 100 requests one straight after another
    (`MAX_BATCHES` in `backend.rs`, about 10,000 songs), each time that
    page is loaded afresh (Liked Music, for one, after a like elsewhere).
    A newer loading of the page stops the older one.
  - A playlist queued as a whole takes up to 5 more batches of its songs
    (`MAX_QUEUE_BATCHES` in `innertube.rs`), and the Library's tabs up to
    9 more batches of their cards (`MAX_LIBRARY_BATCHES`).
  - A page of shelves (Home) and a search of one kind ask for their next
    part only when their end comes near (three screens before it shows;
    a screen and a half until 11 October 2026, which a fast scroll passed
    before the part came: the same requests, asked sooner), one request
    at a time (`Request::MoreResults`), never by themselves.
  - Playlists made with others: their people are asked for once per
    window that shows them (`Request::Collaborators`), never ahead; one
    opened anew a minute or more after it loaded is loaded again
    (`STALE` in `app/sharing.rs`), never by itself; an invite link is one
    request a press, and only for a playlist just made or just taken from
    Private, which YouTube refuses for some 20 s, up to 6 tries 5 s apart
    (`INVITE_TRIES` in `backend.rs`); a vote is one, joining one.
  - Home is loaded again (one request) only as the listener opens it
    anew, from another page or as a window opens on it, and only when the
    one kept is half an hour old (`HOME_FRESH` in `app.rs`) or is still
    the last run's, as the start's did not load; never by itself, and not
    on the way back to it.
  - When the fast way cannot get a player ready, it rests for 15 minutes
    (`REST_AFTER_FAILURE` in `direct.rs`) and yt-dlp finds songs
    meanwhile, rather than trying again for every song.
  - A music video about to play (or a song started by its ID alone, which
    may be one) is asked for its song: its own `next`, kept (50), once (`Request::SongOf`); never a search, never for a fan's
    upload or an episode, and not while the pointer rests on it. An album
    whose page or queue names videos has its own playlist read once per
    loading (one request, `Session::album_songs`).
  - A song found ahead (the pointer resting on it, the top search
    result) gets one request for its first byte only (`stream::touch`),
    once per song (`App::warm`); nothing more of it is fetched until it
    plays.
  - Lyrics are asked for once per song (30 songs' kept): the playing
    song's when the player page opens, and the next song's while Lyrics
    shows. That is one request to YouTube, LRCLIB's one or two, and two to
    Musixmatch. Translate adds one or two to Musixmatch and one to Google
    Translate per song. Refused, Musixmatch is left alone for 15 minutes
    (`REST` in `musixmatch.rs`).
  - Radar is made at most once a day, and only when its page is opened:
    at most ten requests (History, Liked Music's first page, Home's first
    shelves, My Supermix's first songs, three radios, three artists'
    pages), one at a time, 0.3 s apart (`radar::gather`). Nothing of a
    song's audio is fetched for it. The rest of Liked Music is noted only
    as its page loads (`App::read_likes`), never asked for.
  - Radar's station asks YouTube for a song's radio only for a song
    liked in it (once per song), and when it runs low (under 30 songs
    left: the last song liked or heard to its end in it, at most once
    every three songs) (`Station::wants_radio`). Its songs are made ready
    one ahead, as any queue's; a like, dislike or early skip chooses the
    songs to come again, so at most one song made ready ahead is let go
    of each time.
  - "Tune Radar" (only when the listener opens it) plays at most
    twelve clips (six of old songs, from 1.24.0: the owner found them
    silent), one after another as they answer, the next one made ready ahead
    as any queue's; each is reported to YouTube as the short play it is.
  - "Save for my phone" (a press on Radar's page) reads Radar's playlist
    once and edits it twice, or makes it: at most three requests.
  - A song's genre is asked of Musixmatch once (`Request::Genre`, one
    request): when it was heard 30 s or more and its genre is not known
    (its lyrics, when shown, bring it with them). Each time Radar is
    made, up to 12 songs played before (or on other devices) have theirs
    asked, one of each artist whose genre is not known, 1.5 s apart
    (`Request::Genres`).
- Every song played is reported twice: when it starts, and how long it
  played (`playreport.rs`). Without this, History and recommendations stop
  learning.
- Use each playlist row's own ID (`set_video_id`) for playlist edits, never
  only the song ID: two copies of a song in one playlist share a song ID.

### Playing

- The interface is optimistic, as in Spotifast: a control shows its result
  at once, and a late answer from YouTube must not undo what the user just
  did. Tag requests so stale answers are ignored.
- A sign-in or network failure must not empty the queue or skip through it.

### Where things can be tested

- **Live YouTube testing happens only on the owner's laptops.** Cloud
  machines are blocked by or suspicious to YouTube, and the owner's sign-in
  must never be put on one. In a cloud session: build, run the unit tests,
  and say plainly what still needs a run on the laptops.
- On the owner's Windows laptop, look at the app in the demo, and start
  the demo only with `tools/look/demo.ps1`. The owner uses the laptop
  meanwhile: the script opens the demo out of the way and closes it at once
  if its window is on a screen or in front. Its `search` and `tour` give
  the window the keyboard, which brings it forward: only with the owner's
  leave. `.claude/rules/demo.md` says how to press, point, type, and take
  pictures and films.
- Never start the installed YTFast from an assistant's session in the
  Claude desktop app: the owner's own click then opens nothing
  (`.claude/rules/demo.md` says why). After you replace the installed
  program, leave it closed: the owner opens it. Their copy starts with the
  computer without a window (since 14 November 2026), so a YTFast without a
  window is theirs: leave it running.
- Try a change to the updater with `tools/update/rehearse.ps1`
  (`.claude/rules/updates.md`), never on the installed copy.
- On the owner's Mac, build and install with
  `packaging/macos/install.sh`. It puts YTFast in Applications, signed
  with that Mac's own fixed signature ("YTFast Local Signing", kept in the
  login keychain and made by the script the first time), so macOS takes
  every build for the same app and keeps the Full Disk Access that reading
  Safari's sign-in needs. CI's builds are signed ad hoc: macOS takes each
  for a new app and forgets what it allowed. Leave no other YTFast.app on
  the disk (not in `target/` either): the Mac lists every copy it finds.

### Platforms and licences

- Keep macOS (Apple Silicon) and Windows (x64) compiling; CI builds both.
  Put platform code behind `cfg`.
- YTFast's own code and documents are MIT (`LICENSE`), the owner's choice
  (15 December 2026). That does not cover YouTube Music's icons
  (`crates/ytfast/assets/`: Google's, under no open licence), the browsers'
  logos there or anything
  else that is another's (THIRD-PARTY-NOTICES.txt). Code copied from
  another project keeps that project's credit, as before.
- Spotifast and fastframe: MIT, credit when copying. ytmusicapi fixtures:
  MIT, credited in the fixtures README. Better Lyrics: GPL, do not copy its
  code. yt-dlp and Deno are downloaded, not bundled in the repository.
- musixmatch-inofficial (MIT) asks Musixmatch as its Android app does. Its
  author means it for private use and says public apps can get into
  trouble; YTFast is public, and the owner chose to use it (11 October
  2026). Never copy its app key into YTFast: it stays in the library.
  It is built without an encryption engine of its own (`rustls-no-provider`)
  and given YTFast's (ring): a second engine (aws-lc-rs) would leave
  rustls unable to choose one for all of YTFast's connections.
- The video decoder is rusty_h264 (BSD 2-Clause; its SIMD kernels from
  OpenH264, BSD 2-Clause), with its default `global-alloc` off (it would
  replace YTFast's allocator); its notices are in
  THIRD-PARTY-NOTICES.txt. Read a library's licence before building on
  it: `rav1d-safe` (AGPL, or paid) would have bound all of YTFast.

## Before you push

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

On Linux the audio library needs ALSA headers: `sudo apt-get install
libasound2-dev`.

Two of the solver's tests run only when `YTFAST_TEST_DENO` names a Deno
program and `YTFAST_TEST_EJS` a folder with yt-dlp's `core.min.js` and
`lib.min.js` (in the yt-dlp download, under
`_internal/yt_dlp_ejs/yt/solver`); two more of its tests need Deno
alone. Without the variables they do nothing and pass. On the owner's
laptops both are among YTFast's helpers (the data folder's
`helpers/deno` and `helpers/yt-dlp`): run these tests with them
(`cargo test -p ytfast-core solver::tests`) after any change to the
solver, and when songs start slowly. GitHub runs them every day with the
newest yt-dlp (below, "The daily check of the fast way").

The video test that decodes a real video (`decodes_a_real_video_in_time`
in `video.rs`) runs only when `YTFAST_TEST_VIDEO` names a YouTube H.264
picture stream (720p, `yt-dlp -f 136`, as YouTube serves it); run it with
`--release`. Such a file is never committed.

`a_real_start` (`backend.rs`) signs in with the owner's browser and loads
Home, saying only how long it took, when `YTFAST_TEST_SIGN_IN` is set;
`a_real_radar` makes a Radar and says only numbers, when
`YTFAST_TEST_RADAR` is: on the owner's laptop and with their word each
time. Four tests ask the real
services, and only when told to:
`musixmatch_itself` when `YTFAST_TEST_MUSIXMATCH` names a folder for
Musixmatch's session, `lrclib_itself`
when `YTFAST_TEST_LRCLIB` is set, `google_translate_itself` when
`YTFAST_TEST_TRANSLATE` is set, and `discord_itself` (the Discord app on the computer says hello and takes
the status away: nothing shows) when `YTFAST_TEST_DISCORD` is set. None
sends anything of the owner's.

CI (`.github/workflows/ci.yml`) runs the same checks on macOS, Windows and
Linux, and uploads the app (`YTFast-for-Mac`: YTFast.app, signed ad hoc, in
a disk image, `YTFast.dmg`, beside a shortcut to Applications;
`YTFast-for-Windows`: YTFast.exe) and `ytfast-check` for both as
artifacts, each with its HOW-TO-RUN guide. A release offers the same two,
`YTFast.exe` and `YTFast.dmg`, as its downloads (docs/releasing.md).

Version numbers live in `Cargo.toml`, `packaging/macos/Info.plist` and
`packaging/windows/ytfast.rc`: change them together.

GitHub cancels a job that gets no computer within about 15 minutes, and
then CI is red with nothing wrong (its Macs are short since November 2026;
no setting makes it wait longer). The workflow "Retry the Mac"
(`.github/workflows/retry-mac.yml`) starts that job again after 5, 10, 20
and then 30 minutes, eight times in about five hours, until it gets a Mac.
It leaves a run alone when a job ran and failed. By hand, for a red run of
CI: `gh workflow run "Retry the Mac" -f run=<id>`.

Each day GitHub tries the newest yt-dlp with YTFast's solver (the workflow
"Fast song start"). When it is red, or no run came for two days, follow
[docs/daily-check.md](docs/daily-check.md).

## How the app works, in short

- Three threads. The window thread draws and never waits. The backend
  thread (`backend.rs`, a tokio runtime) does everything that waits on the
  network or yt-dlp. The audio thread (`audio_thread.rs`) owns the player.
  They talk through channels: `Request`/`Event` and `Command`/`Status`.
- Views draw from a shared `&App` and push `Action`s; `App::apply` runs
  them after the frame is drawn, so nothing changes under a view. What
  keeps the music going (backend and player news, media keys) runs in
  `App::logic`, which eframe also runs while the window is minimised or
  hidden.
- Every page is a header and sections of songs or cards (`read::Page`), so
  one view draws Home, Explore, search, albums, artists and playlists.
- Problems go to `ytfast.log` in the cache folder, made new each run
  (warnings; everything with `--verbose`). Every line passes through
  `redact::urls`. Ask the owner for this file when something fails on
  their laptop.

## Read before you change a part

The details of each part are in `.claude/rules/`. Claude Code loads a file
by itself when it opens a source file of that part. Any other assistant,
and anyone who plans a change first, reads the file here. When a change
makes a rule untrue, correct the rule in the same commit.

| Part | Read |
|---|---|
| The app's state, requests and answers (`app.rs`, `backend.rs`, `queue.rs`) | `.claude/rules/app.md` |
| Finding, downloading and playing songs, the solver, the sound device | `.claude/rules/playing.md` |
| The sign-in, the account, YouTube's replies | `.claude/rules/youtube.md` |
| Lyrics and the video mode | `.claude/rules/lyrics-and-video.md` |
| Radar, its station, the listener's numbers | `.claude/rules/radar.md` |
| Screens, menus, lists and scrolling (`views/`) | `.claude/rules/screens.md` |
| Looks (themes), motion, fonts and icons | `.claude/rules/looks.md` |
| The window, the icon by the clock, settings, other launches | `.claude/rules/desktop.md` |
| Installing and updating | `.claude/rules/updates.md` |
| The demo, pictures and films of it | `.claude/rules/demo.md` |
| Why something is as it is: what each version changed and what was tested | search `docs/history.md` |

## Layout

```
crates/ytfast-core/   the engine (no user interface)
  src/cookies.rs      the YouTube sign-in, from browser cookies
  src/invite.rs       links to playlists, and the invites among them
  src/auth.rs         the request signature (SAPISIDHASH)
  src/ytcfg.rs        settings read from the YouTube Music page
  src/innertube.rs    requests to YouTube Music's internal API
  src/library.rs      changing the account (likes, playlists, library,
                      subscriptions); suggestions, song details, lyrics
  src/read/           reading YouTube's replies: the ONLY place that does
  src/playreport.rs   reporting plays (History, recommendations)
  src/radar.rs        Radar, YTFast's own recommendations: what the
                      listener did, in YTFast and (from the account's
                      History, likes and "Listen again") on every
                      device, kept on the computer with dates and
                      genres; YouTube's radios and pages gathered; and
                      the choice
  src/station.rs      Radar's station: one button, new songs mixed with
                      ones that come back, chosen one at a time, steered
                      by likes, dislikes and skips
  src/comeback.rs     the songs that come back in the station: its finds
                      and old loves; and how its songs did
  src/memory.rs       what the station remembers between days: leanings
                      toward artists and genres, which fade
  src/tune.rs         "Tune Radar": what the listener says of old songs
                      and of clips of new ones
  src/together.rs     the records of the listener's computers joined, each
                      play once
  src/cloud.rs        those records, locked, in the listener's own Turso
                      database
  src/genre.rs        a song's genre in plain words, from Musixmatch's
  src/names.rs        names compared between services and versions
  src/stats.rs        the listener's own numbers ("Your stats"), from
                      Radar's record
  src/helpers.rs      downloading yt-dlp and Deno, checked by SHA-256
  src/ytdlp.rs        running yt-dlp (sign-in from browser, song audio)
  src/solver.rs       yt-dlp's challenge solver (EJS) kept running in Deno
  src/direct.rs       finding a song's audio the website's way (fast way)
  src/prepare.rs      getting a song ready: the fast way, else yt-dlp
  src/stream.rs       downloading a song while it plays
  src/audio.rs        decoding, the player; the next song following on
                      (gapless) or fading in (crossfade)
  src/beat.rs         how loud the song and its bass are at the moment
                      heard, for the lyrics stage
  src/eq.rs           the equalizer: ten bands and presets, kept from
                      distorting (adapted from Spotifast's)
  src/video.rs        the video mode's pictures: YouTube's H.264 read as
                      it downloads, decoded (rusty_h264) in time with the
                      music
  src/lyrics.rs       lyrics and LRC text; words' times estimated from
                      a line's
  src/hear.rs         lyrics put in time by listening to the song: a small
                      network (ear.bin, made with tools/ear/)
  src/lrclib.rs       LRCLIB: choosing among its records the timing most
                      agree on, and its word times
  src/musixmatch.rs   Musixmatch: lyrics timed word by word, people's
                      translations and rōmaji, and songs' genres
  src/translate.rs    lyrics in English and in Latin letters (people's,
                      else Google Translate's)
  src/net.rs          HTTP clients
  src/redact.rs       keeping secrets out of messages
  tests/fixtures/     saved YouTube replies (see its README)
crates/ytfast/        the app: an egui window on fastframe
  src/main.rs         starts YTFast (`--demo`, `--verbose`, `--hidden`,
                      `--quit`, the demo's `--press`, `--shot`, `--names`
                      and `--pointer`): one copy at a time, then its
                      windows; the updaters' helpers and `--version` first
  src/store.rs        the settings and the queue saved while no window
                      is open, in eframe's own file
  src/tray.rs         the icon by the clock (Windows' notification area,
                      a Mac's menu bar) and its menu
  src/instance.rs     one YTFast at a time: a second launch shows the
                      first one's window
  src/login.rs        "Start with the computer"
  src/opening.rs      what a start shows at once: the last run's Home,
                      playlists and covers
  src/radar_files.rs  Radar's three files: what the listener did, Liked
                      Music as last read, and the day's Radar
  src/discord.rs      the song playing on the user's Discord profile,
                      through Discord's local connection
  src/update.rs       updates from the GitHub releases (fastframe-update)
  src/update_mac.rs   the Mac's updates, done by YTFast itself
  src/app.rs          the app's state, and what every action does
  src/app/tune.rs     "Tune Radar": its clips, and what played before put
                      aside meanwhile (its drawing: views/tune.rs)
  src/app/guide.rs    the small window that shows what to press in the Mac's
                      questions and the browser (views/guide.rs)
  src/app/linked.rs   one Radar on the listener's computers, and Radar's
                      playlist for the phone (views/linked.rs, records.rs)
  src/app/sharing.rs  playlists made with other people (their drawing:
                      views/sharing.rs)
  src/backend.rs      network and yt-dlp work, on a thread of its own
  src/audio_thread.rs the player, on a thread of its own
  src/queue.rs        what plays now and next
  src/images.rs       album covers, loaded once and kept for a while
  src/colors.rs       a cover shrunk to a few pixels (the blurred cover
                      behind an album's page)
  src/lyrics.rs       lyrics as the player page shows them
  src/demo.rs         made-up music for `--demo`
  src/driver.rs       the demo's buttons pressed by name from outside
                      (`--press`), its own picture (`--shot`) and list
                      of names (`--names`), its made-up pointer
                      (`--pointer`) and a film of itself (`--film`), when
                      it is opened out of the way
  src/dynamic.rs      the Dynamic Background theme's background, glass
                      and buttons (its screens: views/dynamic.rs; see
                      docs/look/dynamic-background.md); Glassy Blur's
                      and Apple Music Refine's background too, each in
                      its colours (`Wash`)
  src/better_lyrics.rs the looks from Better Lyrics' theme store (Apple
                      Music Refine, Glassy Blur, Darky): their colours,
                      Darky's background made from the cover, glass and
                      floating bars (docs/look/better-lyrics-themes.md)
  src/catalog.rs      the list of Better Lyrics' themes that Settings shows
                      (Browse themes), and the styles they apply
  src/import_theme.rs a theme pasted or dropped into Settings: only its
                      colours, sizes and times are read
  src/swipe.rs        Back and Forward by a sideways swipe
  src/theme.rs        colours, fonts, icons, drawing helpers
  src/motion.rs       what moves: springs on egui's clock, drawn only
                      while they move
  src/views/          what the window draws: backdrop, sidebar, top bar,
                      page, player bar, player page (now_playing), the
                      video mode's switch and picture (video), the
                      lyrics' words lit as sung and Translate
                      (lyric_lines), the lyrics stage (stage; its scenes
                      made of the song: stage/), Up next, settings,
                      the listener's numbers (stats), dialogs, sign-in, Dynamic
                      Background's own corners and lyrics (dynamic), and
                      the store looks' lyrics (glassy: Glassy Blur's and
                      Apple Music Refine's)
  assets/             icons (YouTube Music's own, from its web page, for
                      the owner's use: not open; Radar's is YTFast's
                      own), the browsers' logos (their makers'), the Roboto and Noto Emoji fonts and those of
                      the lyrics stage's letters (OFL), and the app's
                      own mark
  build.rs            the icon and name in the Windows program
crates/ytfast-window/ the curtain over a new window on Windows, so it is
                      first seen whole, and where System Settings' window is
                      on a Mac: the one crate with `unsafe` calls
crates/ytfast-check/  step 0: the guided check program
crates/ytfast-release/ making a release: the signing key, the update
                      archive, checksums.txt and its signature
                      (docs/releasing.md)
packaging/            app icon files, the Mac Info.plist and its
                      build-and-install script, the Windows resource file
                      and installer (ytfast.iss, Inno Setup)
docs/                 plan, how to run the app and the check, what each
                      version changed (history.md), and what to do when
                      the daily check is red (daily-check.md)
.claude/rules/        the details of each part ("Read before you change a
                      part")
docs/look/            the look: how YouTube Music is measured (README),
                      its sizes (reference.md), and every difference
                      left, as a checklist (gaps.md); the Premium theme
                      (premium.md)
tools/look/           measuring YouTube Music in a browser (measure.js),
                      Better Lyrics' rics themes turned into CSS for it
                      (rics_lite.js), and driving the demo on Windows by
                      button names (demo.ps1)
tools/ear/            how the network that hears the words was made and
                      measured (README)
tools/update/         the updater rehearsed on one computer, without
                      GitHub (rehearse.ps1)
.github/workflows/    what GitHub runs: the checks and builds of each
                      push (ci.yml), the releases (release.yml,
                      check-release.yml), and each day the newest yt-dlp
                      tried with the fast way (fast-way.yml); the Mac job
                      again when GitHub had no free Mac (retry-mac.yml)
```

The app is modelled on [Spotifast](https://github.com/crmne/spotifast) and
built on [fastframe](https://github.com/crmne/fastframe). Copy Spotifast
code only where it fits, crediting it (MIT, Copyright (c) 2026 Carmine
Paolino), as `audio.rs` does.

## Current state

- The newest release is 1.32.0 (29 December 2026), for Windows and the Mac.
  What each version changed, and what was tested, is in
  [docs/history.md](docs/history.md), newest first.
- Not yet tested: 1.19.0 to 1.32.0 with the owner's account (real covers, the
  lyrics stage and lyrics put in time by listening with real songs, a real
  music video, songs in the place of videos, playlists shared with other
  people) and on the Mac; a daily check
  that GitHub starts by itself and that is red, with its e-mail; a release
  without a CI run of its tag.
- Known and not mended (from the review of 13 November 2026; look in the
  code first): uninstalling removes the whole
  install folder. Radar: every new song comes from YouTube's own radios.
- Radar's plan of December 2026 (docs/plan.md) is built, its three steps.
  Its numbers are guesses: change them by what "Your stats" counts and by
  what the owner says after some weeks of use, not by feel.
