# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

@docs/new-chat.md

AGENTS.md (above) is the guide every coding assistant reads: who the owner
is, what YTFast is, the rules, the layout, and what is not tested yet. Keep
it the source of truth. What follows is only what it leaves out.

The details of each part are in `.claude/rules/`. One of these files loads
by itself when you open a source file of its part. It does not load when you
only plan, search, or change a file with a shell command: read it yourself
then (the table in AGENTS.md, "Read before you change a part").

## Commands

AGENTS.md has the three checks to run before pushing. The rest:

```sh
# On the owner's Windows laptop use neither of the first two from a chat:
# start the demo with tools/look/demo.ps1 (AGENTS.md, "Where things can be
# tested").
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
- The compiler is pinned (`rust-toolchain.toml`, 1.98.0). The workflows name
  the same version in `RUST_TOOLCHAIN` (`ci.yml`, `release.yml` and
  `fast-way.yml` in `.github/workflows/`): change all of them together.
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

## Easy to get wrong in every part

- **egui is a pinned fork.** The root `Cargo.toml` patches egui, eframe and
  winit to fixed commits of Spotifast's forks, and both crates take
  fastframe at one tag. Move all of them together. The frame's entry points
  here are `eframe::App::logic` and `eframe::App::ui`, not the older
  `update`: follow the calls already in `views/` rather than older egui
  examples.
- **Give every new button a name** (`response.widget_info`). Screen
  readers need it, and it is how the demo is driven on the owner's laptop
  (see AGENTS.md, "Where things can be tested").
