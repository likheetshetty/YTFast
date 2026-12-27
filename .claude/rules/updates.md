---
paths:
  - "crates/ytfast/src/{update,update_mac,main}.rs"
  - "packaging/**"
  - "tools/update/**"
  - "crates/ytfast-release/**"
---

# Installing and updating

## How it works

- YTFast installs as an app. On Windows `YTFast-Setup.exe`
  (`packaging/windows/ytfast.iss`, Inno Setup, adapted from Spotifast's,
  built, installed, run and uninstalled in CI) needs no administrator: the
  user's own Programs folder (`%LOCALAPPDATA%\Programs\YTFast`), the Start
  menu, a shortcut on the desktop (ticked), and Settings > Apps to
  uninstall it. It offers to close a YTFast running first (one opened from
  Downloads would keep the new one from opening). `ytfast-installer.txt`
  beside the program makes fastframe-update install updates by running
  the next release's installer silently
  (`ytfast-v<version>-x86_64-pc-windows-msvc-setup.exe`); `YTFast.exe`
  alone stays on each release, a portable copy. On a Mac, YTFast opened
  from its disk image (or the Mac's copy of an app opened where it was
  downloaded) offers to move itself to Applications
  (`update_mac::move_to_applications`: copied, signed as an update is, and
  put in place once YTFast has closed by the helper `--finish-mac-move`, an
  older copy there put back if that fails).
- Updates come from the repository's GitHub releases (public): a minute
  after starting and once a day YTFast looks (one request, about 12 KB),
  the day counted by the computer's clock, not by time awake, and the
  clock read every 5 minutes, so a computer that slept looks soon after
  it wakes (`update::Schedule`; a Mac's waits stop in sleep, so a day of
  time awake can take two or three for a laptop asleep at night); a failed look
  tries again in an hour, a failed download the next day. It downloads a
  newer version in the background (Settings, "Download updates automatically", on by
  default), checks the release's `checksums.txt` signature against the
  publisher key built in, and installs it when the listener restarts
  ("Restart to update") or quits YTFast. As
  in Spotifast: a toast says a version is out, an Update badge stays in the
  top bar, and it opens the update window (the download's progress, then
  "Restart to update"). `YTFAST_DEMO_UPDATE=downloading` (or `ready`)
  shows them in the demo. fastframe-update's helper swaps the program
  while YTFast is closed and puts the old one back if the new one does
  not start. A version downloaded and not installed is thrown away, and
  the next run downloads it again: a listener who never pressed "Restart
  to update" never got one (the owner's copy stayed at 1.5.0 while 1.9.1
  was out). So, from 1.15.1, a version that is ready is handed to the
  helper as YTFast quits too (`App::shutdown`, `Updates::closing`: the
  quit waits about a second, until the helper watches). The helper
  starts the new version with `--stay-closed` (`update::STAY_CLOSED`,
  never to be renamed: two versions share it): that run tells the helper
  that it works and ends in `main`, before the claim and the log, with no
  window, as nobody asked for one; the old version, started again when
  the new one could not go in, ends there too. A copy that never quits
  (started with the computer, or its window closed with "Keep playing
  when closed" on, until the computer is shut down) gets it while it
  rests, from 1.15.2: with no window for ten minutes
  (`update::HIDDEN_QUIET`) and no song sounding (one paused rests too;
  one being got ready does not), it hands the version to the helper and
  ends, and the helper starts the new version with `--hidden`: it comes
  back without a window, its queue where it was, paused
  (`App::update_while_hidden`, asked once in a run from
  `Resident::headless_frame`, which wakes when the rest has lasted;
  `Updates::restart_hidden`). YTFast is away for about a second then
  (its icon by the clock, the media keys). A Mac's helper is told
  `--hidden` and opens the app as its login item does (`open -g`). After
  any update YTFast comes back as it was: the demo as the demo
  (`App::relaunch_words`). One version is tried by itself three times in
  all, both ways counted (`update-on-close.txt` in the cache folder),
  then only "Restart to update" installs it, which says what went wrong.
  The next start says once "YTFast was updated to ..." (held until the
  signed-in page shows, `App::say_at_start`: a notice is drawn only
  there), or writes in the log that the version is not in. A click on YTFast in the second or two
  after it quit, while a version goes in, opens nothing or the old
  version, whose running makes that try fail; the next quit tries again
  (not tried: read from the helper's and the installer's code).
  Each update works in a folder of its own beside the program
  (`.ytfast-update-` and 16 hex digits, about 45 MB with the old program
  in it), which fastframe-update never removes: as YTFast starts, before
  it looks for a new version, it removes those of updates that finished
  (their helper's `result.txt` at least 10 minutes old; one that did not
  go in says why in the log then), downloads an earlier run never
  installed (no `handoff.json`), and updates handed over a day ago that
  never finished, keeping an update under way
  (`update::clear_finished`). On a Mac fastframe-update installs only apps signed with a
  paid Apple developer certificate, so YTFast does it itself there
  (`update_mac.rs`, from 0.6.4): it downloads the release's `YTFast.dmg`,
  checks `checksums.txt`'s signature and the image's checksum as
  fastframe-update does, copies the app out into the cache, signs it with
  the Mac's own "YTFast Local Signing" when there is one (so the Mac keeps
  Full Disk Access), asks it its `--version`; "Restart to update" starts a
  helper (`--finish-mac-update`) that waits for YTFast to close, moves the
  old app aside and the new one in (the old one back if that fails), and
  opens it (`open -n`, `update_mac::open_again`: the Mac lists an app that
  has ended for a moment longer, and plain `open` then wakes that one, fails,
  and opens nothing); the next start says how it went. Quitting YTFast starts the
  same helper with `--stay-closed` as its last word: it does not open
  YTFast. Only a copy in a folder it
  may write in (Applications) does this; any other is told a version is
  out, and its update window opens the release's page. Downloaded by
  YTFast rather than a browser, the new app is not marked as from the
  internet, so the Mac does not ask about it again. Every release carries
  both builds, `YTFast.exe` and `YTFast.dmg` (named so: Mac copies look
  for it), even when only Windows was tried. Making a release: docs/releasing.md (the private signing key
  stays on the owner's laptop).

## Easy to get wrong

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
- **The installer's `AppId` never changes** (`packaging/windows/ytfast.iss`):
  Windows tells an update from a new program by it. Every release from
  the first with the installer carries
  `ytfast-v<version>-x86_64-pc-windows-msvc-setup.exe`: installed copies
  update from it.

## Rehearsing an update

- The updater can be rehearsed on the owner's Windows laptop without
  GitHub (which a new way to install would else need a release for):
  `tools/update/rehearse.ps1`, with two debug builds of the code at two
  versions (its head says how). A debug build's demo takes its releases
  from a feed on the computer (`Updates::rehearsal`:
  `YTFAST_UPDATE_REHEARSAL` and `YTFAST_UPDATE_REHEARSAL_KEY`; a release
  build knows neither), made by `ytfast-release` and signed with a key
  made for that run, never the release key. The script lets the demo
  find, download and check the version, then has it go in one of three
  ways (`-Way`): as the demo, out of the way, is asked to quit (`Quit`);
  while the demo runs without a window and rests (`Hidden`, five seconds
  there, not ten minutes); or by its "Restart to update" (`Restart`).
  It says what happened: the program in the folder, the helper's last
  word and the words it started the new version with, whether YTFast is
  left as it should be (closed, running without a window, open out of
  the way), and that no window was on a screen (one there ends the
  rehearsal at once). `-TriesSpent` rehearses a version tried three
  times already: nothing may go in by itself. It rehearses a portable
  copy only: an installed copy updates by the next release's installer,
  which must not be run there (it would take the place of the YTFast
  installed: the same `AppId`). A build before 1.15.2 must never be
  given "Restart to update" in such a demo: its helper starts the new
  version without `--demo`, as the real YTFast, on the screen.
