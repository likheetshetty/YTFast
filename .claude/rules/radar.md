---
paths:
  - "crates/ytfast-core/src/{radar,station,comeback,memory,tune,names,genre,stats,together,cloud}.rs"
  - "crates/ytfast/src/records.rs"
  - "crates/ytfast/src/radar_files.rs"
  - "crates/ytfast/src/app/{tune,linked}.rs"
  - "crates/ytfast/src/views/{stats,tune}.rs"
---

# Radar, its station and the listener's numbers

- Radar (the left menu's fourth entry, under Library; G then R): YTFast's
  own recommendations, apart from YouTube's, which stay as they are (the
  owner's choice, 20 October 2026; `docs/plan.md`). YouTube finds the
  songs, YTFast chooses (`ytfast-core/src/radar.rs`, `station.rs`,
  `comeback.rs`). Each play is noted as it
  ends, where its listening report is finished
  (`App::listened_report_at`): finished (heard to 80%, or to its end),
  skipped (Next pressed in its first 30 s, or first half), or neither
  (`Playback::ending`, set just before), with its date and how long it
  was heard (the last 35 days kept, for "this week" and "this month");
  likes and dislikes too. Each song's genre comes from Musixmatch (its
  Apple genres, put in plain families by `genre::family`: J-Pop, J-Rock,
  K-Pop, Hip-Hop, Rock...; a Japanese rock song is J-Rock), asked once
  per song (`App::want_genre`), or with its lyrics; a song of no known
  genre takes its artist's. `Listening::tastes` says which genres the
  listener plays (this week's plays, else this month's, else the
  record's songs by liking; early skips do not count), and the page
  tells them ("This week you played mostly ..."). The record
  (`radar::Listening`, at most 3000 songs, the least recently played let
  go) stays on the computer, in `listening.json` in YtFast's data folder
  (`radar_files.rs`; never in the demo, whose listener is made up:
  `demo::listening`), written at most every 30 s and as YTFast quits;
  Settings' Forget (asked first) clears it. Radar is made when opened, at
  most once a day by the clock (`Request::Radar`, `radar::gather`): first
  what the account says of the listener's playing on every device (the
  owner listens mostly on their phone): History, Liked Music's first page
  and Home's first shelves, whose "Listen again" lists songs played
  often (`radar::AccountPlays`). `Listening::take_account` takes them into
  the record: each History song not yet noted in its group's time
  (Today, Yesterday, This week, Last week: `radar::Ago`, with a day's
  leeway either way) becomes a play on another device (`Heard::elsewhere`,
  worth 0.7 of a song finished in YTFast, with no time heard). Reading
  the same History again adds nothing, nor does a song YTFast played
  (History lists those too); History lists a song once, at its latest
  play, so a song played on the phone counts at most once a day. A like
  is dated (for the listener's numbers) only when it is new at the top of
  Liked Music, from its second reading on (`likes_read`); a like on a
  History row is noted undated (liked songs are played again and again),
  a dislike there dated. A song of "Listen again" weighs 1.5, fading as
  plays do. The backend takes the account into its copy of the record
  before choosing, and the window into its own when the Radar arrives
  (`Radar::account`, never saved), so taking it in twice must add
  nothing. Then My Supermix's first songs (`Session::supermix_songs`), the
  radios of 3 songs and the pages of 3 favourite artists. The songs are
  favourites, but one gives its place to a song found in Radar in the last
  45 days, and every other day one to a song loved long ago; on the days
  between, the smaller genres take turns (`Listening::radio_seeds`). Each
  genre gets its share of them (`radar::eased`: the shares' square roots, so
  62%, 21% and 9% become about 51%, 30% and 19%), drawn each day from each
  genre's best, one song per artist, filled from History when the record
  is thin; one request at a time, 0.3 s apart. `radar::rank` then makes
  the station's pool (up to 200 songs new to the listener: not noted, not
  in History or Liked, not liked on YouTube, nor another version of one
  (its music video or song by YouTube's pair, or the same title and first
  artist, `radar::knows_song`); songs only, never a video: a radio's music
  video whose song exists is taken as its song, and videos with no song,
  fans' uploads among them, are left out (`read::radio_songs`, the owner's
  word, 31 October 2026); scored by the seed's weight and how early in its
  radio, half again for each more radio suggesting it; each played for its
  strongest seed's genre; at most 4 of one artist), "Artists to try" ("Fans
  might also like" on the favourites' pages, new to the listener; one row
  mixed by genre, taken in turn) and "New from your artists" (one album,
  EP or single of each artist, of this year or last, not played from; an
  album over an EP or single of the same name). `Radar::page` draws the
  rows as Home's shelves, leaving out what has since been marked "Not
  interested" (a card's menu on Radar; three songs of one artist disliked
  or unwanted leave out the artist). The last Radar is kept in `radar.json`
  and shown at once; a day old (or made by an older YTFast,
  `RADAR_VERSION`), it shows while the next is made. Signing out lets it
  go (it was the account's). Deezer's second opinion (1.6.0 to 1.21.0) is
  gone: its terms of 27 October 2026 want an approval YTFast does not have,
  and a moderator of its forum said on 19 December that access without a
  key ends in January 2027.
- **The station mixes new songs with ones that come back** (from 1.22.0,
  the owner's word of 24 December 2026; the page's Play button, named "Play
  Radar", `App::play_radar`, `station::Station`). Of 20 songs, 10 are new,
  2 bold, 3 finds and 5 old loves (`comeback::Mix`; guesses, no study has
  numbers for one listener). It begins with a favourite (played or liked,
  not heard for a day and a half, no opener twice in two weeks), a new
  song, an old love; then the kind furthest behind its share, never two
  known songs in a row while there are new ones. After 50 new songs in 60
  days, the mix moves by two songs towards new or old, as they are finished
  more than 65% or less than 35%.
  - New: first the genre furthest behind its share, then that genre's best
    song, times the session's leanings toward its artist and the songs
    whose radios suggested it. Bold: any genre, from further down, only
    after two songs heard to their end.
  - Finds: songs first heard in the station (`Listening::met`). Liked, they
    return 5, 16 and 40 days after they were last heard anywhere; heard to
    the end without a word, once, after 14 days; skipped, never.
  - Old loves: songs of My Supermix that the listener liked, songs the
    record saw finished twice or more, and the older three quarters of
    Liked Music (`comeback::Likes`, `likes.json`, noted whenever that page
    loads; however many, half as likely together as the mix's), all not
    heard for 150 days as far as the
    record and History know, no version of one that was. My Supermix is
    where they mostly come from: on the owner's account (24 December 2026)
    it held none of History's songs, and most of its songs were liked.
  - An artist waits nine songs, three when the session leans to them. No
    version of a song ever liked, or of My Supermix, is new
    (`Station::familiar`).
  - A like (1.6 times its artist, 1.25 its genre, 1.3 its seeds) brings its
    song's radio (`Request::StationRadio`), whose songs count as a
    favourite's; a dislike (0.15, 0.75, 0.6) or an early skip (0.6, 0.9,
    0.85) turns away, and an artist leaned under 0.3 is left out; each of
    these chooses the songs to come again (`App::steer_station`,
    `Queue::take_coming`); a song heard to its end only leans (1.15, 1.05,
    1.1). An early skip of a song that came back is "not now": it leans
    nothing away, and a second one in a row lets the song rest for a year.
  - **"Not now" for new songs** (from 1.23.0): two early skips or dislikes
    in a row, the last of a new song, and the next three are songs the
    listener knows, favourites first (`Station::only_known`; a short message
    says so). They count for nothing in the mix, or a flood of new ones
    would follow; one of them skipped too ends it.
  - **It remembers between days** (`memory.rs`, from 1.23.0): a station
    begins with leanings counted anew from the picks, likes and answers of
    the last 90 days, fading by half in 14. They are softer than a session's:
    no artist is shut out by them, only a like in the session shortens an
    artist's wait, and a genre moves by how its songs did on average, a
    little, as the mix follows the genres played already.
  - Three songs are kept coming in place of YouTube's Up next, "Playing
    from Radar"; another queue ends it. Closed and opened again, YTFast
    goes on with the station (`LeftOff::radar`, `Station::take_up`).
- **Each song of the station says why it plays**, after its artist in Up
  next and in the album's place in the player bar (`App::radar_why`: "New:
  like Lemon", "One of your older likes", "Found in Radar 5 days ago"). Only
  what the record knows is said: YouTube gives no date for a like, so never
  "liked in 2022", and "not played here since" only of plays noted here.
- **What the station plays is counted** (`Listening::played_by_radar`,
  `picks`, kept 180 days): `Playback::radar` says why a song plays, set as
  it starts, as the queue may be another's by the time its play is noted.
  A play the listener began themselves, on any device (also Previous,
  Repeat or a click on its row the same day), is `Met::own`; a song that
  goes on after a restart or as its video is the same hearing
  (`Playback::goes_on`, `Listening::played_on`). "Your stats" says how the new ones did (finished; kept: liked
  or played again).
- **"Your finds"** is the page's first row (`Listening::finds`): the songs
  first met in the station that the listener liked, or played again by
  themselves; the last found first, 40 at most. It is drawn again when one
  is liked or unliked.
- **What did not play stays** (`Radar::take_over`): the last Radar's songs
  join the next one's for half their score, 200 in all.
- **One Radar on the listener's computers** (`together.rs`, `cloud.rs`,
  `records.rs`, `app/linked.rs`; from 1.25.0, the owner's choice of Turso
  over Google Drive, whose API terms want no key in open source). Each
  computer keeps, saves and sends only its own record (`Linked::own`);
  Radar reads all of them joined (`App::listening`), made anew when another
  one changes. **Every change goes through `App::note`**, which makes it in
  both: one made to `App::listening` alone is lost at the next join. Both
  computers read the same History, so a play one noted is, to the other, one
  "elsewhere": the join counts it once. Forget spreads while linked
  (`forgotten`), never from before (`joins_at`), and keeps what was played
  since (`forget_before`). Read every ten minutes, written when changed and
  as YTFast quits.
- **"Save for my phone"** puts 50 songs, picked as a station's, in the
  private playlist "YTFast Radar": the one saved, or one of that name with
  its description, never another of the listener's own.
- **"Tune Radar"** (`tune.rs`, `app/tune.rs`, `views/tune.rs`; from 1.23.0,
  the owner's idea of a setup phase, made short and never asked for): up to
  six old songs, one of an artist, each asked about once a year (passed over
  with no word, after 60 days; "Still
  love it": before the other old ones for 30 days, one in two; "Not now":
  rests 60 days; "No longer me": out of Radar until the listener plays it
  themselves), then up to six new ones ("More like this": the
  first new songs of the next station; "Not for me": as Not interested).
  Nothing of it changes the account. **Every song asked about plays a clip**,
  the old ones too: silent until 1.24.0, they made the window look broken to
  the owner. The clips play in a queue of their
  own from a third into the song (a minute at most); such a song sounds once
  all of it has arrived, so `App::clip` says "Getting the clip" until then,
  never "Playing". The listener's queue is
  put aside whole (`Queue::put_aside`) and comes back however the window
  closes (`App::watch_tune`), with its station, its songs lined up and its
  second, playing if it was. A clip is no play for Radar
  (`Playback::clip`), though YouTube is told of it as of any: the record
  skips it when History lists it (`Listening::take_account`), and an
  old song whose clip alone put it there still comes back
  (`Listening::clip_played`).
- **How that window moves** (`views/tune.rs`): everything follows one spring,
  from one song's number to the next, so quick answers never leave a part
  behind. What is wanted flies up to the right, what is not falls to the
  left, "Not now" sinks back; the button pressed shows its colour. An icon
  that grows or flies is one picture drawn at any size (`stamp`): a new
  picture for each size is slow, and none at all shows egui's red mark.
- Radar's "Your stats" button opens the listener's own numbers
  (`Route::Stats`, drawn as Settings is, by `views/stats.rs`, from
  `stats::stats`): this week's, this month's (the plays kept with their
  dates; likes and dislikes are kept with theirs too, `Listening::rated`)
  or all time's (the record's counts since 1.5.0; older plays have no
  time); plays (a line under the chips says how many were on other
  devices), time in YTFast (none is known of the others), songs,
  artists, replays (a song's plays
  after its first), early skips, likes and dislikes as tiles (each named
  "Plays: 50" for screen readers), the genres as bars, and the songs
  played most, artists played most, songs skipped most, liked and
  disliked (a song's row plays it, an artist's opens their page). An
  artist shows by the name most of their songs give them (by commas
  only: "June & The Kites" is one artist). Counted again only when the
  record changes, or a minute on (`App::stats`).
- **Radar's page is made, not loaded.** `Route::Radar` never reaches
  `Request::Page`: `App::show_current` opens it from the Radar kept
  (`App::open_radar`) and `App::ask_for_page` makes a new one
  (`Request::Radar`, numbered so a late answer is dropped). Its page is
  drawn again from `App.radar` and `App.listening` whenever it shows, so
  what was played or marked Not interested since leaves at once, with no
  request. Plays are noted in one place, `App::listened_report_at` (once
  per play, as its report is finished); whatever ends a song in a new way
  sets `Playback::ending` first (`Finished`, `Skipped`), or it counts as
  stopped. Plays on the listener's other devices come only from the
  account, when Radar is made (`Listening::take_account`): the backend
  takes them into its copy of the record and the window into its own, so
  taking the same account in again must add nothing (a play already
  noted in its History group's time is skipped). Radar's limits on
  requests are in AGENTS.md's list: keep them.
- **Radar's station owns its queue.** While the queue playing is the one
  `App::play_radar` made (`StationRun::generation`), `App::ask_for_more`
  asks the station, never YouTube's Up next, and a reaction steers it
  where it happens: a like or dislike in `Action::Rate`, an early skip in
  `Action::Next` before the next song starts, a song heard to its end in
  `App::note_play` (that one only leans, so the song made ready ahead
  stays). Steering takes the station's songs still to come out
  (`Queue::take_coming`, never songs lined up by hand) and picks again.
  Don't steer from inside `App::start_from`'s work: `note_play` runs
  there, which is why it never chooses again. A station radio's answer
  carries the station's number; one for another station is dropped.
