---
paths:
  - "crates/ytfast-core/src/{cookies,auth,ytcfg,innertube,library,playreport,net,redact}.rs"
  - "crates/ytfast-core/src/read/**"
  - "crates/ytfast/src/views/signin.rs"
---

# The sign-in, the account and YouTube's replies

- The sign-in is a copy of the browser's. A browser renews its own as it
  goes, which ends the copy (within the hour, with YouTube open in the
  browser). When YouTube stops accepting it (HTTP 401, a reply as if
  nobody were signed in, or yt-dlp saying its cookies are no longer
  valid), the session reads the browser's sign-in again and sends the
  request once more, without asking the user: `Session::renew_with` and
  `Session::send` (`innertube.rs`), `Preparer::prepare` (`prepare.rs`),
  `backend::renewer`. The browser is read at most once a minute. yt-dlp
  gets a copy of the cookie file of its own for each song (it writes its
  cookies back), and a refusal still there after reading the browser again
  shows the sign-in screen (`Event::SignedOut`).
- A start asks for Home and the playlists as soon as YouTube Music's own
  page says that it is signed in, beside the question whose account it is
  (`backend::try_sign_in`). Until 1.21.0 it asked one after the other.
- What a start shows is kept in the cache folder's `opening/`, readable by
  this user only: `read::Page` without what holds YouTube's tokens (menus,
  votes, sharing, sort orders: `#[serde(skip)]`, and so must be any new part
  that holds one). Sign out deletes it.
- Changes to the account (`backend::Edit`) show at once and go to YouTube
  one at a time, in order; a refusal from YouTube (`Event::EditFailed`)
  undoes them (back to what was shown before) and says so. Disliking the
  song playing moves on to the next, as YouTube Music does (Settings,
  "Skip songs you dislike", on by default).
- **A stale sign-in is mended in one place.** `Session::send` reads the
  browser's sign-in again and repeats the request; `Preparer::prepare`
  does the same when yt-dlp refuses its cookies. Do not add retries or
  "sign in again" prompts elsewhere; `Event::SignedOut` now means reading
  it again did not help either.
- **Playlist IDs come in two forms.** A playlist's page is `VL` plus its ID
  (Liked Music is `VLLM`); changes to it take the ID without `VL`
  (`library::bare`). `Route::browse` turns `VLLM` into `Route::Liked`, so
  Liked Music is one page however it is reached.
- **A menu's YouTube entries need its row's tokens.** Pin to Listen
  again, a song's Save to library, Remove from history, Not interested
  and Don't recommend artist are carried out by YouTube with tokens each
  row's or card's menu holds (`read::Menu`, `TrackMore::menu`,
  `Card::menu`): never make one up, never save one (`#[serde(skip)]`),
  and show an entry only where its token came. A new reader of rows or
  cards calls `read::menu_of` too. A vote's four tokens (cast and take
  back, up and down) are its row's in the same way (`read::Votes`).
- **An invite link is a secret.** Whoever has one can join: `InviteLink`
  and `InviteToken` (`invite.rs`) hide it in `Debug`; it is never logged,
  saved, put in a route or sent as search words. A link in a reply is
  taken only from YouTube's own site.
- **A refused join is not a lost sign-in.** YouTube answers HTTP 401 to an
  account that is in the playlist already and for a link that ended:
  `Session::call_refusable` gives it back as a refusal, without reading the
  browser again, and `backend::join` never sends `Event::SignedOut`.
- **Playlists made with others rest mostly on ytmusicapi.** Its actions
  and numbers are the only ones sent (`library.rs`); the panel that lists
  the people (`get_panel`) was never seen, so `read::collaboration` may
  answer `None` and everything works without it. The first real replies
  belong in `tests/fixtures/`, scrubbed.
