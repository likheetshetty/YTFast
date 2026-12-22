# The daily check of the fast way

YTFast downloads each new yt-dlp by itself, so a new yt-dlp can stop the
fast way with no change in YTFast (from 8 December 2026 each song took
about 5 seconds to start, for ten days). The workflow "Fast song start"
(`.github/workflows/fast-way.yml`) looks for this on GitHub once a day
(due at 02:37 UTC, often hours late: "When a run is late" below), and by
hand with `gh workflow run "Fast song start"`:

- "Look for a new yt-dlp" asks which release is the newest, as YTFast
  does. If that version passed before, the run ends here, green, after a
  few seconds. GitHub's cache remembers what passed, by the version and
  by the fingerprint of `solver.rs`, `helpers.rs` and the workflow, so a
  change to one of these is tried again too.
- "Try the newest yt-dlp" downloads that release and the Deno of
  `helpers.rs`, with the same SHA-256 checks as YTFast, and runs
  `solver::tests` with yt-dlp's own scripts. Then it spoils the core
  script and runs them again: both tests that use the scripts must fail
  now. If one passes, the run is red, because it did not use them.

It needs no secret, no account and no song, and it never asks YouTube.
So it cannot see a change that YouTube makes to its own player. The
three downloads (Windows, Mac, Linux) hold the same two scripts, so one
Linux machine is enough.

**When it is red**, the run's page says which of two things happened.

"Songs start slowly with yt-dlp ...": the fast way does not work with
that version, and YTFast finds each song with yt-dlp meanwhile.

1. Read in the run's summary which test failed, and why.
2. Get the same failure on a laptop: the solver's tests with the two
   variables ("Before you push") and that version's scripts.
3. If only `yt_dlps_core_prepares_a_player` fails, because the core did
   not find the puzzles, the core can look for something that the
   stand-in player in that test does not have. Try YouTube's own player
   on the laptop first (it needs no account). If that works, songs are
   not slow, and only the stand-in must change.
4. Else correct `JOIN` or `SERVER` in `solver.rs`. The older shapes must
   work too: a computer can still have an older yt-dlp. Add the new
   shape to `both_shapes_of_yt_dlps_scripts_load`.
5. Push, and run the check by hand: it must be green. Then release a new
   version: the correction reaches the owner only with that.

"The check could not do its work": a download, the build or the check
itself failed. This says nothing about the songs. If the next day's run
is green, there is nothing to do. If it is red too, correct the
workflow.

**When a run is late.** GitHub often starts a daily run hours after its
time. The first one was due at 02:37 UTC on 22 December 2026 and came at
09:26 UTC. That is normal: in 13 other public repositories, half of the
runs due between 00:00 and 03:00 UTC came more than 2.3 hours late, a
tenth more than 13 hours, and about 1 day in 100 had no run (122 days,
read on 22 December 2026). Over all times of the day, half came more than
5.9 hours late (95 schedules), so do not change the time for this.

It is a fault only when two days pass without a run. `gh run list
--workflow fast-way.yml --event schedule` lists the daily runs. After a
change of the time, wait a full day too. A push to `main` did not cancel
the first late run: two pushes came between its time and its start.

**Who gets the e-mail.** GitHub writes to one account about a red daily
run: the one that last changed the `cron` line, or the one that enabled
the workflow after that. The commits from the Windows laptop name the
old, suspended account `Likheet` as their author. So after each change to
the `cron` line, run `gh workflow disable fast-way.yml` and `gh workflow
enable fast-way.yml`, signed in as `likheetshetty`: the e-mail then goes
to that account (done on 22 December 2026, and the first daily run names
that account). It comes each day until the check is green. A red run by
hand goes to the account that started it: the owner got that e-mail on 22
December 2026.

**When GitHub stops the check.** GitHub stops the scheduled workflows of
a public repository after 60 days without activity in it. The page
Actions > "Fast song start" then says that the workflow is disabled and
has the button "Enable workflow", and `gh workflow list --all` says
`disabled_inactivity`. The button or `gh workflow enable fast-way.yml`
starts it again.

