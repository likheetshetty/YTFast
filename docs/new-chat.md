# Starting a new chat on YTFast

For any coding assistant (Claude, Codex) opening YTFast in a fresh chat.
[AGENTS.md](../AGENTS.md) is how the code works and its rules; this is the
order of work the owner expects, from the first command to the last
message. Keep it up to date when that changes.

## 1. Know which laptop you are on

The owner works from two laptops, one GitHub repository
(`likheetshetty/YTFast`), and one branch, `main`.

| | Mac (Apple Silicon) | Windows laptop |
|---|---|---|
| Build, test, push to `main` | yes | yes |
| Release (GitHub signs: the Release workflow) | yes | yes |
| Rust | Homebrew's rustup: if `cargo` is not found, run `export PATH="/opt/homebrew/opt/rustup/bin:$PATH"` first | as installed |
| Put a build in front of the owner | `packaging/macos/install.sh` (AGENTS.md says why) | the release's installer |

Releases are signed by GitHub, with the key kept as the repository's
secret `YTFAST_UPDATE_SIGNING_KEY` (from 4 December 2026), so either
laptop releases. The key's file is still on the Windows laptop
(`%APPDATA%\YTFast-release\update-signing-key.hex`), the copy to keep:
a secret cannot be read back. Never ask for it in a chat, and never copy
it anywhere yourself. A session in the Claude desktop
app sees it there; the file itself is in that app's private storage, so a
session of another program may find no key there. It is not lost then:
the owner keeps a copy in the project folder (`YTFast-releases/`, ignored
by git; never read, move or commit it), and a new key must never be made
([releasing.md](releasing.md), "The signing key").

## 2. Start from GitHub's main

The owner moves between laptops, so the other one may have pushed since
this one last looked.

```sh
git fetch origin
git switch main
git pull --ff-only
gh release list --limit 3
```

- If `main` will not move forward to `origin/main`, stop and say so; do
  not merge or force anything. On the Mac, `old-main-0.1.0` is an old line
  with no history in common with GitHub's: never build on it or push it.
- Changes already in the folder that are not committed came from another
  chat: ask the owner before touching them.
- A **draft** release in the list was started and not finished: see
  step 5.

## 3. Change it and test it yourself

The owner is not a programmer and does not try builds before they ship.
Testing is your job:

- While you work, run only the tests of the part that you change. Run the
  three checks once, before you push: `cargo fmt --all`,
  `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace` (AGENTS.md, "Before you push"). Run them again
  only when you changed something since.
- A test for each new rule; the app's own rules are tested in `app.rs`
  (CLAUDE.md says how).
- The demo for anything on screen. On the owner's Windows laptop start it
  only with `tools/look/demo.ps1`, which keeps it out of their way:
  `cargo run -p ytfast -- --demo` opens it on their screen.
- Take the time that a risky change needs (updates, the sign-in, the
  sound device, a release): test it in every way AGENTS.md names.

Then tell the owner plainly what was tested, and how and where (AGENTS.md,
"Who you are working with").

## 4. Ship it straight to main

- Commit to `main` and push. A short-lived local branch is fine; pull
  requests are not: the owner does not want them.
- Write commit messages as the owner's own: no "Co-Authored-By" or
  "Generated with" lines, no mention of AI.
- Add what changed and what was tested to the top of
  [history.md](history.md), in a few sentences. In AGENTS.md's "Current
  state", correct only the version, what is not tested yet and what waits
  for the owner. Keep AGENTS.md under 32 KB: Codex reads no more of it.
- A change that makes a rule untrue, in AGENTS.md or `.claude/rules/`,
  corrects that rule in the same commit.

## 5. Release it

Every change to the app ends in a release, so the owner gets it through
YTFast's Update button. Changes to documents alone need none. The steps
are in [releasing.md](releasing.md).

- **On either laptop:** follow "Releasing from GitHub" in releasing.md:
  raise the version, push, make the draft with its notes, push the tag on
  that commit, wait for CI to
  pass on that commit, run the Release workflow, and wait for its check.
- **Asked to finish a release:** a draft is waiting; run the Release
  workflow for it (releasing.md). "Finishing a draft" there is the way
  by hand, on the Windows laptop, if GitHub ever cannot sign.

## 6. Before the chat ends

- Nothing is left only on this laptop: everything is committed and
  pushed, and `git status` is clean.
- Say what changed for the owner, what was tested and where, and what
  waits for them, if anything (a release to finish on Windows, something
  only their account can show).
