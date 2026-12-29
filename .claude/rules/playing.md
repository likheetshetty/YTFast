---
paths:
  - "crates/ytfast-core/src/{audio,eq,stream,prepare,direct,solver,ytdlp,helpers}.rs"
  - "crates/ytfast/src/audio_thread.rs"
  - "crates/ytfast/src/queue.rs"
  - ".github/workflows/fast-way.yml"
---

# Finding, downloading and playing songs

## How it works

- Songs are found the fast way (`direct.rs`): one `player` request
  carrying the player code's signature timestamp, then the stream address
  unlocked by the solver (`solver.rs`: yt-dlp's own EJS scripts, from
  inside the yt-dlp download, kept running in Deno in V8's lite mode,
  about 70 MB, and stopped after 15 minutes unused). The player code and
  its prepared form are cached on disk by the player's ID; the solver is
  restarted after preparing a new player, which leaves it larger. If any
  step fails, yt-dlp finds the song instead (`prepare.rs`) and the log says
  why, with Deno's own words when the solver stopped. yt-dlp's scripts
  come with each yt-dlp, which YTFast downloads by itself, so their
  shape can change under YTFast: the solver's program joins them as
  yt-dlp's own program does (`solver::JOIN`; until yt-dlp 2026.12.06
  the core took its library as globals, since then it asks for it with
  `require`), and takes both shapes. The fast way is always tried first: Settings' switch for it went
  (11 October 2026, at the owner's word), as yt-dlp takes over by itself.
- A song plays from its first 256 KB (`START_BYTES` in `prepare.rs`)
  while the rest downloads (`stream.rs`). A connection that breaks or
  stalls (8 s without data) is asked again for the rest, three times; a
  download nobody wants any more (the song was skipped) stops. A song whose download broke off for good
  stops the player, as `PlayState::Failed`; it is not skipped.
- The next song is made ready while the current one plays, and more songs
  are asked for (YouTube Music's Up next) when the queue is about to run
  out. At the end of a playlist or album, with autoplay on, a radio of
  its last song follows. The top search result and a song the pointer
  rests on (0.15 s still on its row, its tile, or the Play or Shuffle
  button that starts it, Shuffle's chosen at random before the press:
  `page::shuffle_pick`; not rows scrolling past) are found ahead of time
  too, and its
  server is asked for one byte (`stream::touch`), so it has the song at
  hand and the connection stays open: found, not downloaded. A click on
  a song still being found waits for that answer rather than asking
  YouTube again (`direct::Underway`). Without
  that byte the first piece took 0.05 to 0.9 s after a click (the slow
  ones, songs the server did not have at hand); after it, under 0.03 s
  (measured on the owner's laptop, 10 October 2026).
- The next song follows on with nothing between (gapless), as an album
  was made. Once made ready ahead (`Event::ReadyAhead`), it is given to
  the player (`Command::Next`), which decodes it ahead and starts it on
  the same stream at the sample after the last of the song before
  (`Playing` and `Chain` in `audio.rs`); the window takes it up once it
  is heard (`Status::moved_on`, `App::moved_on`), with no Stop or Play.
  With Settings' crossfade (off by default, up to 12 s) it begins that
  long before the end, the two mixed at equal power (`Playing::mix`), but
  never between two songs of one album (`same_album`). Not in the video
  mode (each song starts with its picture) nor while one song repeats; a
  song in another format, or a queue changed meanwhile
  (`App::keep_ahead`), starts the usual way. A song whose download broke
  off is not followed: the player stops, as before (`Feed::broke_off`).
  Measured at volume 0 on the owner's laptop: the next song heard 0.003 s
  after the end of the one before, and a 1 s crossfade beginning on time.
- The equalizer (Settings, off by default): Winamp's ten bands, ±12 dB,
  and 14 presets. Each band's filter is solved so that the curve meets
  the sliders at the bands' centres, and the whole is turned down by the
  curve's highest point, so it never clips (`ytfast-core/src/eq.rs`,
  adapted from Spotifast's, MIT). It runs on the device's thread, after
  rodio's mixer (`MixerRender`), and never waits there for its settings
  (`try_lock`).
- A song that cannot play is skipped only when the problem is that song's
  (removed, private, not offered here), and at most five in a row; any
  other problem stops and waits for Play (`App::song_failed`).

## The sound device and the player

- The device keeps its buffer full ahead of what is heard (200 ms on
  Windows), and pausing does not empty it. So stopping a song (for the
  next one) and jumping in one move to a fresh, empty device stream
  (`Player::empty_the_device`); otherwise the end of the old sound plays
  first. Opening one takes about 0.15 s, which made songs start later, so
  a spare is opened while a song plays and nothing waits
  (`Player::prepare_spare`): moving to it takes about 0.01 s. The song is
  given to the stream before the stream starts (`Player::play_song`,
  `Player::seek`): started first, it took its first 0.2 s as silence about
  every other time, and the song sounded that much later. A new stream
  can hold such silence too: fastframe-audio opens it playing, and now
  and then the device takes a step from it before YTFast's pause. So the
  player's first stream is opened again then, and a spare is replaced
  (`OpenedOutput::holds_silence`).
- The song's position is what is heard: what the device was given, less
  the latency it reports (`Player::position`). Counting only what it was
  given ran 0.2 s ahead of the sound on the owner's laptop, so the lyrics
  lit early and the video's pictures came early by as much. A stream just
  started tells no latency for about 0.01 s, while it has 0.18 s of sound:
  none of that is heard yet (`not_heard` in `audio.rs`).
- A song that plays to its end is finished only once its end has been
  heard: silence follows it for the latency the device reports, and 20 ms
  more (`Playing` in `audio.rs`), so the fresh stream for the next song
  cuts nothing off. Before, the next song started while the device still
  held the last 0.2 s of the song, and that was lost. The sound thread
  looks just when the end is due (`Player::until_end`), not at its next
  look up to 0.1 s later, so the next song does not wait for it.
- The device is Windows' default output, opened by its name, the way
  most programs open a device, and YTFast follows the default itself,
  every 2 s (`Player::follow_default_by_name`). Windows' virtual default
  device (which would follow the default by itself) is only the second
  way (`audio::ways_to_open`): on some computers it refuses to open, and
  goes on refusing (seen with Bluetooth headphones, and after a user moved
  to a laptop's own speakers: "Failed to get audio client: Cannot change
  thread mode after it is set"), and the audio library opens a new stream
  when the default changes all the same. The audio library opens a
  failed stream again by itself, but only the same way (a device opened
  by name that has gone, as the virtual default); when that fails, YTFast
  opens the output itself and the song carries on (`Player::open_again`).
  On the Mac the default is opened as the default first. A failure
  inside the audio library leaves the sound thread running: it opens the
  device again and the song carries on where it was (`audio_thread::run`).
  Device moves and failures are written to the log as warnings.
- A song is downloaded whole, into memory (a song over 40 MB, into a
  temporary file instead: `IN_MEMORY` in `stream.rs`), and plays from its
  first bytes while the rest arrives. Its link expires, but nothing more
  needs fetching once it has arrived.
- The sound device must never wait. A song is decoded on a thread of its
  own, about two seconds ahead (`AHEAD_SECONDS` in `audio.rs`); the device
  takes only what is ready, and plays silence while the download is
  behind. That silence is not counted in the song's position, so the time
  and the lyrics do not run ahead. A song let go (skipped, or replaced by
  a seek) drops what was decoded for it.
- Give symphonia's MP4 reader a one-way (unseekable) stream until the
  song has fully arrived: with a seekable one it reads every top-level box
  first, which waits for the whole download. Seeking waits for the whole
  song, then opens it seekable.
- Seeking builds a new decoder at the target position (`SongSource::open`).
  Do not use rodio's seek: it cannot seek in YouTube's fragmented MP4 (it
  reads the length as zero) and it waits for the audio thread, which does
  not run while the device is paused.
- A jump anywhere but to a song's start needs the whole song
  (`Player::can_jump`), so the sound thread keeps a jump asked for until
  the song has arrived (`pending_jump` in `audio_thread.rs`). A song
  started partway (the one YTFast was left on, a switch to its video)
  waits there, silent or paused, and is shown at that place
  (`waits_to_start`); paused and played again meanwhile, or sent to its
  start, it still starts where it should, never from its start by
  mistake. When its download fails while it waits, the window is told
  (`Status::failed`, not the song's own fault, so the queue stays where
  it is) and Play tries again; until 1.15.1 it waited for ever, silent
  and shown as playing. A jump asked for while a song plays is let go
  when the download fails: the song plays on to where it breaks off,
  which is told as before. The silent clock (the demo, the tests) keeps
  to the same rule (`Engine::can_jump`).
- Turn loud songs down by YouTube's `loudnessDb`; never turn songs up.
  Each song's own figure is played by its voice (`Voice` in `audio.rs`),
  so two songs in a crossfade each keep theirs; the sink's volume is the
  listener's alone.
- A song queued to follow must be in the format of the one playing (its
  rate and channels: `Player::queue_next`), as it plays on the same
  stream; one in another follows the usual way, once the song before has
  ended. Songs are decoded the crossfade and a second ahead (at least
  two), so where one ends is known before its fade begins.

## Easy to get wrong

- **Skip or stop.** Only a problem with the song itself moves on to the
  next: `PrepareError::Unavailable` (yt-dlp's words for a removed, private
  or blocked song, `YtDlpError::song_unavailable`), `NoPlayableAudio`, or
  audio that cannot be decoded (`PlayFailure::song_only`). Anything else
  (the sign-in, the network, YouTube slowing the account down, a download
  that broke off part way) leaves the queue where it is, as
  `PlayState::Failed`, and Play tries again. So does an account without
  Premium (`PrepareError::NeedsPremium`, from 1.32.0): YouTube refuses its
  streams (HTTP 403), and YTFast shows no ads, so it asks for no song of
  such an account and says why. `Session::lacks_premium` knows from the
  flags in YouTube's replies, and one reply that says Premium settles it:
  never stop the music of somebody who pays. `App::song_failed` also stops
  after `MAX_SKIPS` songs in a row, so a problem every song has can never
  run through the queue.
- **yt-dlp's solver scripts are not YTFast's.** They come inside each
  yt-dlp, which YTFast downloads by itself, and their shape changed
  once already (yt-dlp 2026.12.06: the core asks for its library with
  `require`, and is a module's `default`). The solver's program
  (`solver::program`) must join them as yt-dlp's own program does
  (`_construct_stdin` in yt-dlp's `jsc/_builtin/ejs.py`): read that
  file when the solver stops. A solver that cannot start makes every
  song slow (yt-dlp finds it, in seconds) and nothing else: when the
  owner says songs start slowly, read `ytfast.log` first, which says so
  with Deno's own words, and run the solver's tests with the laptop's
  own Deno and yt-dlp scripts (AGENTS.md, "Before you push").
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
  `App::may_follow_on` no longer holds, or it was given as another
  version than the one now wanted (a video whose song became known). A
  new way to change the queue needs nothing more; a new reason for songs to start the usual way (as
  the video mode) belongs in `may_follow_on`. `moved_on` is read before
  `ended` in `handle_events`: the song that ends may be the one moved on
  to.
- **A song that cannot go on waits where it stopped.**
  `PlayState::Failed` keeps the place in `Playback::start_at`
  (`App::stopped_at`), as `PlayState::LeftOff` does: the player bar shows
  it, Play starts there, a jump moves it (`App::waits_for_play`). The
  player holds nothing of the song meanwhile, so never read
  `audio_status` for a song in either state.
- **The equalizer runs on the sound device's thread.** Nothing there may
  wait: `eq::Processor` takes new settings with `try_lock` and keeps the
  old ones a block longer when the window holds the lock.

## Helpers

- yt-dlp: the latest release, checked against its published SHA2-256SUMS.
  A start uses the one on the computer without asking (`helpers::installed`)
  and looks for a newer one once it is signed in (`backend::newer_yt_dlp`,
  one request to GitHub), which then takes its place for the songs from
  there on. Until 1.21.0 every start waited for GitHub, and for the whole
  download on the day of a release.
- Deno: pinned in `helpers.rs` (`DENO_VERSION` plus one SHA-256 per
  platform, from Deno's `.sha256sum` files). Update them together.
- On Windows, helpers start without a console window (`no_console_window`
  in `ytdlp.rs`); the app has none either in release builds.

