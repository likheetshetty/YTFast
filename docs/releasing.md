# Releasing YTFast

A release is a GitHub release on `likheetshetty/YTFast` (public). Every copy of
YTFast looks at the newest one a minute after it starts and once a day,
downloads it in the background, checks it, and installs it when the
listener restarts (`crates/ytfast/src/update.rs`, fastframe-update; on a
Mac, `update_mac.rs`, for a copy in Applications). A Windows copy put in
place by the installer (`YTFast-Setup.exe`) updates by running the next
release's installer silently; any other is swapped in place.

## The signing key

The updater installs nothing whose `checksums.txt` is not signed with the
publisher key. Its public half is built into the app
(`crates/ytfast/assets/update-public-key.hex`); its private half is the
repository's secret `YTFAST_UPDATE_SIGNING_KEY` (for the Release
workflow, which nobody can read back) and on the owner's Windows laptop:

    %APPDATA%\YTFast-release\update-signing-key.hex

That is where an assistant's session in the Claude desktop app sees it.
The file itself is in that app's private storage, as it was made from
such a session (AGENTS.md, "Where things can be tested"):

    %LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\YTFast-release\update-signing-key.hex

Windows deletes that storage when the Claude app is uninstalled or reset
(an update of the Claude app keeps it). So the owner keeps a copy in the
project folder, from 12 November 2026 (the same file, by its checksum):

    YTFast-releases/update-signing-key.hex

Git ignores that folder, and any file with the key's name wherever it is
(`.gitignore`). Never loosen those rules, never `git add -f` the file,
and never read, print, search in, copy or move it; `git clean -x` would
delete it. Only `ytfast-release` is given its path. Whether the real
`%APPDATA%\YTFast-release` holds the key too is the owner's to say (File
Explorer showed no such folder earlier that day). A program started
outside the Claude app (a terminal, another assistant) sees only the
real folder: if it finds no key there, the key is not lost, and the copy
in the project folder is the one to use. Never make a new key then.
`ytfast-release public <key file>` must print the app's public half
(`crates/ytfast/assets/update-public-key.hex`; checked on 12 November
2026: the same); `pack` does not check that.

It never goes in the repository, a release, a chat or a log. Keep a copy
somewhere safe (a password manager, a USB stick): without it, no update can
be signed for the copies already out there, and everyone would have to
download YTFast by hand again. A new key (`ytfast-release key`) only works
for builds made after its public half is put in the app.

## Releasing from GitHub

From 4 December 2026 GitHub signs the releases, so either laptop
releases. The key is the repository's secret `YTFAST_UPDATE_SIGNING_KEY`
(put there by the owner from their copy; it cannot be read back, so the
file on the Windows laptop stays the copy to keep). The Release workflow
(`.github/workflows/release.yml`) takes CI's apps for `main`'s commit,
checks that the secret is the key the app checks with, packs and signs
them with `ytfast-release`, publishes the draft on that commit, and then
runs the release's Windows program's `--update-dry-run` (step 5 below).

1. Raise the version, with `Cargo.lock`, as in step 1 below, and push to
   `main` once the checks pass.
2. Make the draft with its notes (as in step 4: for listeners, plain
   words), no files, on that commit:

       gh release create v<version> --draft --target <commit> --title "YTFast <version>" --notes-file <notes>

3. Push the tag on that commit (GitHub lets no workflow's token make a
   tag on a commit that adds or changes a workflow, so the workflow only
   checks it):

       git tag -a v<version> <commit> -m "YTFast <version>"
       git push origin v<version>

4. Wait for CI to pass on that commit (`gh run list --commit <commit>
   --workflow CI`), then run the workflow on `main` and follow it:

       gh workflow run Release --ref main
       gh run watch $(gh run list --workflow Release --limit 1 --json databaseId --jq '.[0].databaseId')

   When CI is red only because GitHub had no free Mac, the workflow
   "Retry the Mac" starts that job again by itself; wait for it.

   It stops before anything is published when CI has not passed on the
   commit, the draft is missing or out already, the tag is missing or on
   another commit, or the secret is not the key. It releases `main`'s newest commit, which CI must have passed;
   after commits that changed no app (a document, a workflow), give it
   the version's commit instead (`-f commit=<commit>`), whose CI passed.

## By hand (the Windows laptop)

The steps GitHub follows, for when it cannot (the secret gone with the
account, say).

1. Raise the version in `Cargo.toml`, `packaging/macos/Info.plist` and
   `packaging/windows/ytfast.rc` (three numbers, higher than the last
   release), with `Cargo.lock`. Push to `main` once the checks pass (the
   owner does not try builds before they ship).
2. Wait for CI on that `main` commit, then download its two apps (each
   can be downloaded as soon as its own job has finished). The Windows
   one holds the installer too (`YTFast-Setup.exe`, made with Inno Setup
   from `packaging/windows/ytfast.iss`, and installed, run and uninstalled
   on CI's machine):

       gh run download <run id> -n YTFast-for-Windows -D dist/windows
       gh run download <run id> -n YTFast-for-Mac -D dist/mac

3. Pack and sign (the version without a `v`):

       cargo run -p ytfast-release -- pack 0.6.0 "%APPDATA%\YTFast-release\update-signing-key.hex" dist/release dist/windows/YTFast.exe dist/mac/YTFast.dmg dist/windows/YTFast-Setup.exe

   It writes the downloads, `YTFast-Setup.exe` (the installer: YTFast as
   an app), `YTFast.exe` (the program alone) and `YTFast.dmg` (CI's disk
   image: the app beside a shortcut to Applications);
   `ytfast-v0.6.0-x86_64-pc-windows-msvc-setup.exe` (the installer again,
   under the name installed copies look for);
   `ytfast-v0.6.0-x86_64-pc-windows-msvc.zip` (a folder of that name with
   `ytfast.exe` and the `ytfast-portable.txt` marker: the updater's
   layout, which installed Windows copies look for, so it must be on every
   release); `checksums.txt` and `checksums.txt.sig`; and checks the
   signature. The zip carries no clock time: the same program packs to
   the same bytes, so a release can be packed again to add a file without
   changing what copies update from.

   Every release carries both builds, even when only Windows was tried.
   Mac copies (from 0.6.4) update themselves from `YTFast.dmg`, checked
   against the same signed `checksums.txt`: keep that name.

4. Publish, tagged `v` and the version, on `main`'s commit:

       gh release create v0.6.0 --target <commit> --title "YTFast 0.6.0" --notes-file <notes> dist/release/*

   The notes are for listeners: what changed, in plain words; that the
   builds are not signed by Microsoft or Apple (Windows' "protected your
   PC" and the Mac's "could not check" warnings); that YouTube's terms do
   not allow apps like this.

5. Check it as an update would, from a copy of the release's Windows
   program in a folder with its marker (no window opens):

       ytfast.exe --update-dry-run > dry-run.txt

   It finds the newest release as if it were the oldest version, downloads
   it, checks the signature, the checksum and the program's `--version`,
   and installs nothing. `dry-run.txt` should end with "all good".

## Finishing a draft

The key is only on the Windows laptop, so a release begun on the Mac
waits there as a draft: its notes, no files, and the commit it is for.
To finish it, on the Windows laptop:

1. Read the draft: `gh release view v<version> --json targetCommitish,body`.
   The commit is its `targetCommitish`; check that its `Cargo.toml` has
   that version.
2. Find CI's run on that commit (`gh run list --commit <commit>
   --workflow CI`), wait until it has passed, and download its two apps
   as in step 2.
3. Pack and sign as in step 3.
4. Put the files on the draft and publish it:

       gh release upload v<version> dist/release/*
       gh release edit v<version> --draft=false --latest

5. Check it as in step 5.

## What the updater needs

- `ytfast --version` prints `ytfast <version>` (the helper asks the
  downloaded program before installing it).
- On Windows the `ytfast-portable.txt` marker beside the program; YTFast
  writes it itself (not in Program Files, nor beside an installed copy),
  so a copy sent as a bare `YTFast.exe` updates too. An installed copy has
  `ytfast-installer.txt` beside it instead, from the installer, and
  updates from `ytfast-v<version>-x86_64-pc-windows-msvc-setup.exe`:
  every release from the first with the installer must carry it.
- Release files named as above; the tag is `v<version>`.
- The update flags (`--apply-update`, `--update-receipt`, `--update-error`)
  are a contract between versions: see fastframe-update's README.
