# What each version changed

Newest first: what changed, at whose word, what was tested and where. No
chat loads this file: search it when you need to know why something is as
it is. Put a new entry at the top, in a few sentences.

1.32.0 (29 December 2026), at the owner's word ("I'm getting 403 error, fix", with
an account without Premium; "make setup easier, like the things it needs to
bypass/allow on mac or windows"):

- **An account without Premium is told so.** Its songs stopped with "YouTube
  refused the stream (403)": YTFast never looked whether an account has Premium,
  though YouTube's replies say it. Now it says "YTFast needs YouTube Music
  Premium, which this account doesn't have.", and asks for none of its songs
  (`Session::lacks_premium`, `PrepareError::NeedsPremium`). Playing for free
  accounts, with ads or without, was considered and left: YouTube's terms allow
  it only in its own player.
- **Signing in is shown, not told** ("It needs to be very visual, also add the
  logos for the browsers", "random apps like Forel ... guides me through on how
  to give it permission and makes a popup as well"). The browsers have their
  logos and say what the Mac wants for each. A small window beside the Mac's
  password box, beside System Settings, or over the browser shows in a moving
  picture what to press, and goes by itself; for Safari it sees the permission
  given and signs in. Studied for it: Forel (GPL, nothing copied),
  PermissionGuide, PermissionFlow; and macOS 27.3, which lists no app by itself
  any more, takes no icon dragged into the list, and warns before Full Disk
  Access.
- **Getting it is one table** in the README, with links straight to the two
  downloads, and pictures of what to press when Windows or a Mac stops YTFast.
  The Mac's disk image holds its picture ("If your Mac blocks YTFast").

Tested on the Mac: the tests, Clippy, every sign-in screen and the guide in the
demo. A second window scrambled the letters of the first (found there, and
mended). Not tested: with a real account, with Premium or without; the guide
beside the Mac's real questions; on Windows.

1.31.0 (28 December 2026), at the owner's word, with a friend's two pictures ("in
the search area when it shows the song you should be able to add that song to
queue etc from there") and a question ("what does spotify do for queue? Like
say someone wants to click a song and play but doesn't want their queue to
mess up"):

- **The search box's songs have their menu**, by a ⋮ under the pointer or a
  right-click, as YouTube Music's; albums and artists theirs. Play next and
  Add to queue leave the list open, so several can be lined up.
- **Your queue stays** (Settings, Playback, "Keep my queue", on by default):
  what was put in it by hand plays after the song chosen, as Spotify's does,
  where YTFast asked "Replace your queue?" and dropped it. Off, it asks as
  before. Songs like the one chosen follow after them, and the next run still
  knows which were put in by hand.
- **No dark spots in the handwriting font** (Pacifico) where a word waits to be
  sung ("when its transperent waiting to become solid, it overlaps into the next
  text"): its letters lie over each other to join, and seen through, each
  join was painted twice. They wait in the same shade, solid
  (`verse::waiting`), in One page, Posters, Record, Places and Living cover.

Tested on the Mac: the tests, Clippy; the search box's menu in the demo, its
window out of the way; the font in the styles in still pictures, on three
covers, and the other fonts. Not tested: with the owner's account, and on
Windows.

1.30.1 (28 December 2026), the owner's report ("if I alt+tab in between and try
going back it crashed. Check if it's one time or a bug?"): a bug, of 1.29.0.

- **Coming back to YTFast no longer ends it.** Behind another window for about
  a minute, on the lyrics stage or after it, the width of egui's picture of
  letters lost 16 with each frame that is not drawn, until egui refused it
  ("Tiny texture atlas" in the log) as the window came back.
  `raw_input_hook` had read its own last answer as the graphics card's limit.
- **Moving words no longer slices its letters across**, one of its eight ways
  of dressing them ("Why are these cut in half"): it looked like a fault.

Tested on the Mac: the tests (one follows a covered window for 1,000 frames),
Clippy, and the program itself in the demo, minimised and brought back: with
the old lines it ended after 30 seconds, mended it went on after 45. Not
tested: on Windows, where a minimised window takes the same way in the code.

1.30.0 (28 December 2026), at the owner's word ("Can we perfect the lyrics
syncing? It's still sometimes a bit too quick or too slow", "it needs to be
perfect as ppl might sing along"):

- **Lyrics keep time with the singer.** YTFast listens to each song once it
  has downloaded, and puts every word where it hears it sung. Measured first:
  the clock was right, the times people had tapped were not (half of the words
  over 0.2 s off, early as a rule). On 79 songs it had not learned from, given
  such mistakes: words timed one by one went from 0.18 to 0.06 s off (83%
  within 0.2 s, from 59%), those timed by the line from 0.28 to 0.10 s (68%,
  from 43%); what was right stayed right. 0.35 s of work a song; the network is
  67 KB. How: `tools/ear/README.md`.
- **Messages sends emoji** in place of some words ("like say the goat emoji
  instead of goat? Wouldn't that be fun?"): 110 of them, in colour, by the
  song, one a message and seldom ("Don't overdo the emojis").

LRCLIB, which the owner had seen elsewhere, was one of YTFast's three sources
already. AMLL TTML DB (CC0, some 3,500 songs timed by hand) was used
to measure, not in the app: too few songs. Speech models that align words
(MMS, Qwen3 ForcedAligner) are hundreds of times larger, or not free to ship.

Tested on the Mac: the tests, Clippy; the listening on those 79 songs and, all
of it from the file on, on three as AAC; Messages in the demo, its window out of the way
(6% of a core, nothing while paused, memory as before). The program is 0.6 MB
larger. Not tested: with songs from YouTube, and on Windows.

1.29.0 (28 December 2026), at the owner's word, with two films and two projects
to learn from ("Our text animation is so flimsy", "I don't want so much
movement but I want more personality like this", "U can mix/match and
frankenstein them", and of jizura.net "this is kinda what I wanted but in a
small pack"):

- **Moving words, made again**: every phrase a small poster that builds itself.
  Twelve ways for the words to lie, ten to come, eight to be dressed, eight
  drawings, four grounds from the cover and five ways to change them, chosen
  by what the phrase says: over 100,000 posters from some fifty parts.
- **Messages, made again**: a chat of many kinds of message (bubbles, a picture
  of the song's place, voice messages, notes with a marker, shouts cut out and
  taped down, typing dots, hearts). Words land with weight, held vowels are
  drawn out ("slooow"), and some words do what they say (fall, fly, burn,
  shake, break and ten more).
- **Stars sparkle** ("How nice and pretty the stars look. urs look like a plus
  with a circle"): each a crisp star of four points, its rays flashing as its
  word comes, a fine ring while it is sung, and a spark that draws the line.

The ideas came of the owner's films, Stanza and JIZURA (both MIT, thanked in
THIRD-PARTY-NOTICES.txt; none of their code is here), Apple's text effects and
a paper on lyric videos (Visual Lyrics, 2026: tie a word's motion to what it
says or how it is sung). All of it added some 80 KB to the program.

- **Less memory**: the stage's large letters are let go of with their style and
  their song. egui kept all it ever drew, twice: 304 MB after a round of the
  eight styles, now 157 to 200 MB.

Tested on the Mac: the tests, Clippy, and the program itself in the demo, its
window out of the way: Moving words and Messages 5 to 8% of a core, nothing
while paused; memory through all eight styles and five more songs. Not tested:
with real songs, and on Windows.

1.28.0 (28 December 2026), at the owner's word ("the edge lightings should be
more low key. The big words, I don't think they're needed. And the stars, can
you like randomize them more?", and ideas "from those" best lyric apps); shown
still pictures of three new styles, they chose "All three":

- **Record**: the song as a record in its colour, its cover on the label,
  turning slowly; the grooves light up as they play and the lines
  go round it like a dial.
- **Moving words**, in place of Big words: each phrase composed anew, one word
  large, with line drawings that draw themselves.
- **One page**: the whole song as one poster; the view flies from line to
  line, and draws back in a rest.
- **Stars, made again**: a sky in the cover's colours, no two constellations
  alike, each staying in the sky once sung.
- **Letters of its own** for every song ("Use more fun fonts?"): one of
  sixteen fonts, fourteen for Latin letters and two for Japanese, by its cover's
  light, its pace and the song itself, the same each time. Songs in other
  scripts keep the plain ones.
- **The edge light** is a faint rim, on Stars and Messages.
- **The buttons**: the song's name, and one style at a time, by arrows or in a
  menu. Every style but Messages begins with the song's name.

A fresh reviewer read the change before the letters came and found thirteen
things, among them three crashes with rare words (a place kept in the window by
egui's `clamp`, which panics where rounding leaves no room), One page jumping
at each line and a second press on an arrow landing on the edge light. Twelve
are mended, the serious ones with a test each; right-to-left scripts are left,
as no part of the app sets them yet. All styles share one set of large letters,
at 208 pixels: after all eight the demo took some 280 MB, and 370 before.

Tested on the Mac: 779 tests, Clippy, and the demo's own window in Dynamic
Background and YouTube Music: 7 to 12% of a core at some 30 pictures a second,
186 MB on Places, no pictures while paused; the first frame takes no longer
with the new fonts. The program is 34 MB (27 before: the fonts). The fourteen
Latin fonts were each looked at in five styles. Not tested: with the owner's account and real songs,
and on Windows. Once, in an earlier build, the demo's window stopped drawing
partway through a tour of the styles; it did not happen again.

1.27.0 (28 December 2026), at the owner's word ("I want it to be super cool,
and somewhat unique to the songs"); shown still pictures of three ways to do
it, they chose "ALL 3 LOL":

- **Places**: the lyrics stage as a place made of the song. Its words choose
  among a city, a sea, mountains, dunes, a forest and clouds, and the weather;
  its cover, the colours and the time of day; how fast the words come, the
  skyline. Each word sung leaves something lit, and the sun or the moon
  crosses once as the song plays. The stage opens on it.
- **Posters**: each line as large as it goes, in a few of the cover's
  colours, with letters and a figure that are the song's.
- **Living cover**: the cover in dots, tiles, lines or rings, which the bass
  runs through and which come apart behind the words.
- Big words, Stars and Messages stay, with their edge light.
- The demo out of the way stays behind on a Mac too: it took the keyboard as
  it opened.

The same song has the same stage each time. A song without words has a place
too, which fills as it plays.

Tested on the owner's Mac: formatting, Clippy, all tests (764, 17 of them
new: the words readable on 55 made-up covers, nothing of a place reaching
them, the same stage each time, no frames once the song rests), and pictures
drawn by the app's own code without a window: every place at every time of
day, photographs as covers, English and Japanese, 960 by 600 to 2560 by 1440.
In the demo, a song playing: Places 9.3% of one core and 190 MB, Posters 9.1%
and 185 MB, Living cover 10.2% and 183 MB, where 1.26's Big words took 8.5%
and 179 MB; at rest none draws. A review by another who had not made it found six faults,
all mended (the worst: a song in Korean filled the memory with its letters).
Not tested: real songs and covers with the owner's account, the bass of a
real song, how it feels in motion for a whole song, Windows.

1.26.1 (28 December 2026), at the owner's word ("after clicking update on
YTFast mac, it doesn't relaunch automatically"):

- **A Mac's YTFast opens again after "Restart to update".** The Mac's log of
  the owner's update showed why it did not: the helper asked for YTFast
  0.14 s after the old one ended, the Mac still listed that one for 0.13 s
  more, and `open` tried to wake it, failed (-600) and opened nothing. The
  helper now asks for a new copy (`open -n`), after an update, after one put
  in without a window, and after a move to Applications.

The old version's helper does the opening, so the update to 1.26.1 itself may
still leave YTFast closed; those after it do not. Tested on the owner's Mac:
a unit test that fails on the code before; an unseen stand-in app asked for at
the instant it ended: plain `open` failed 4 times of 12, `open -n` never in
12; and the mended helper itself brought the stand-in back 16 times of 16,
with and without a window, and left it closed when told to. Formatting,
Clippy, all tests. Not tested: YTFast itself updated from 1.26.1 (it needs a
next release).

1.26.0 (27 December 2026), at the owner's word, after a film of two paid
apps ("Yes do the 2"):

- **The lyrics stage**: the whole screen for the words, each as it is sung,
  as big words, as stars or as messages.
- **The edge light**: round the stage, in the cover's colours, moving with
  the song's bass.

Tested on the owner's Windows laptop: formatting, Clippy, all tests, and the
demo with three kinds of cover, in English and Japanese and a small window
(about 10% of one core). A review by
another who had not made it found five faults, all mended (the light froze on
a pause; large letters filled the memory). Not tested: a real song's bass and words
with the owner's account, and the Mac.

1.25.0 (26 December 2026), at the owner's word ("feat 1 and 2 sound awesome",
"Do it all for me"):

- **One Radar on all the listener's computers**, through a free Turso
  database of their own; the records are locked before they leave. Google
  Drive was the owner's first idea: Google's terms forbid an app's key in
  open source, and backing an app's content up to Drive without consent.
- **"Save for my phone"**: 50 songs of Radar as a private playlist.

Tested on the owner's Windows laptop: formatting, Clippy, all tests, a
made-up Turso, the real password store, and the demo. Reviews by others who
had not made it found some 25 faults, all the grave ones mended; the worst:
a Forget pressed before linking would have emptied the other computer's
record. Not tested: the real Turso, a real playlist, the Mac (its Keychain
may ask again after an update).

1.24.0 (25 December 2026), at the owner's word ("When I tune radar, why
aren't the songs playing? Make it look more stylish [...] a little bigger,
make it have some kind of animation when you click on stuff").

- **Every song in "Tune Radar" plays.** The six old favourites were silent
  by design, and only the new songs after them had clips. A clip of an old
  song is no play for Radar, though YouTube's History lists it, and a
  song still loved comes back all the same.
- **"Playing a clip" is said only once it sounds**: until then, "Getting the
  clip" (a song begun partway waits for its whole download).
- **The window is new**: 600 wide (it was 440), the cover 330 (it was 240)
  in front of the next ones, the cover's colours behind it, a line for each
  song in its answer's colour. The cover flies away by what is said of it,
  hearts come out of a song still loved, and at the end Radar turns once and
  finds the songs kept. None of the motion in YouTube Music's own look.

Tested on the owner's Windows laptop: formatting, Clippy, all tests
(723, 4 of them new), the demo in five looks, with four kinds of cover, at the owner's
window size and at 960 by 600, and films of each answer. Two
reviews by others who had not made it found 10 faults, all mended, the
worst that a key held down answered for every song to come, and that an old
song's clip made it a favourite again after "No longer me". Not tested: real
clips with the owner's account, and the Mac.

1.23.0 (24 December 2026), at the owner's word ("Build the next steps"):
steps two and three of Radar's plan (docs/plan.md).

- **Radar remembers between days** which artists and genres went well, and
  forgets by half in two weeks (`memory.rs`). Until now each start of the
  station knew nothing of the last one.
- **"Not now"**: after two new songs skipped at once in a row, three songs
  the listener knows.
- **"Your finds"**, the page's first row: the new songs met in Radar and
  kept.
- **"Tune Radar"**, a window of twelve songs at most: old favourites (still
  love it, not now, no longer me) and clips of new songs (more like this,
  not for me). What played before waits and goes on after it.
- **New songs from more places**, with as many requests as before: the
  radios of a song found in Radar and of one loved long ago take turns with
  the favourites', and songs that did not play stay for the next day.

Tested on the owner's Windows laptop: formatting, Clippy, all tests (719,
35 of them new), a listener made up for 70 days (nothing back within 5
days; a genre they mostly skipped came as one new song in twelve), and the
demo in five looks and a small window. Reviews by others who had not made
it found 22 faults, all mended; the worst: a clip of the evening counted as
a play the next morning and then never came, and a song refused as Radar
was tuned could still play next. Not tested: a real Radar of the owner's
account with these seeds, real clips, weeks of real use, and the Mac. The
numbers are guesses.

1.22.0 (24 December 2026), at the owner's word: "help people discover new
songs, re listen to really old songs they haven't listened to in a while",
after research they asked for (docs/plan.md, "Radar, the plan of December
2026"); they chose step one.

- **Radar mixes new songs with ones that come back**: of 20, about 12 new
  (2 of them bolder), 3 good finds of Radar's own and 5 old loves, a sure
  favourite first (`comeback.rs`, `station.rs`). A song liked in Radar
  returns after 5, 16 and 40 days: until now it never played there again.
  Old loves come from My Supermix, the older part of Liked Music and the
  record, none heard for about five months.
- **Each song says why it plays**, after its artist, where the album stood.
- **An early skip of a song they know is "not now"**: nothing leans away.
- **What Radar plays is counted**: a line in Your stats.
- **Radar goes on after a restart**; until now a YouTube radio followed.
- **Deezer is gone**: its new terms want an approval YTFast does not have,
  and its access without a key may end in January 2027.

Tested on the owner's Windows laptop: formatting, Clippy, all tests (684,
the new ones on every rule above), a listener made up for 70 days (half new
songs; nothing back within 5 days), the demo in four looks, and with the
owner's leave two runs on their account that said only numbers: My
Supermix held none of History's songs, and most of its songs were liked; a
real Radar was made in 8 s, and sessions of 20 songs had old loves in their
places and 17 or 18 artists.
Two reviews by others who had not made it found 17 faults, all mended, the
worst that a like during a song's first play was not noted for it. Not
tested: weeks of real use, the numbers of the mix (guesses), and the Mac.

1.21.0 (24 December 2026), at the owner's word ("Faster opening").

- **A start shows the app at once**: Home, the menu's playlists, the
  account and their covers as the last run saw them, and the song left
  paused (`opening.rs`, kept in the cache folder without YouTube's tokens,
  deleted at Sign out). Until now each start showed the logo and a line for
  the seconds the sign-in took. What is pressed meanwhile waits for the
  sign-in; changes to the account go only once YouTube has said that it is
  the same one. After 8 s a message says that the sign-in goes on. A
  sign-in that fails shows the sign-in screen, as before.
- **The new Home does not come under the pointer**: it waits while the
  pointer moves, a button is held, a menu is open or Home is scrolled down.
- **The sign-in is shorter**: no question to GitHub first (a newer yt-dlp is
  looked for after, and takes the old one's place in the same run), and Home
  is asked for beside the account's name, not after it.
- Mended on the way: a Home loaded again could stop at its first shelves,
  as its next part was asked for before the new page had come.

Tested on the owner's Windows laptop: formatting, Clippy, all tests (659,
21 of them new; the solver's with Deno and yt-dlp's scripts too), the demo
with a slow sign-in in Dynamic Background at 1707 by 1019, and, with the
owner's leave, one real sign-in without a window (`a_real_start`): signed in
after 4.2 s, the playlists after 4.5 s, Home after 4.6 s. Two reviews by
others who had not made it found 14 faults, all mended. Not tested: the
installed app opened with their account, a new yt-dlp taking the old one's
place on a real release, and the Mac.

1.20.1 (23 December 2026), at the owner's word, after a day of 1.20.0.

- **One swipe goes back once** ("it sometimes doubles/triples"). Windows
  says nothing when the fingers lift, so a pause of 0.2 s ended a swipe:
  fingers that rested on the touchpad and moved on, or a slow frame, made
  the rest of the same swipe a second and a third one. Now nothing swipes
  after one until the touchpad has been still for 0.5 s, and a frame adds
  at most 0.1 s to a pause.
- **Play and ⋮ on a cover are white on see-through black again** ("the
  white play button and 3 dot looks horrible"), in every look that had the
  white discs. The cover itself stays undarkened.

Tested on the owner's Windows laptop: formatting, Clippy and the app's 350
tests passed (two new ones for the swipe, which 1.20.0's rule fails by
reading); the demo looked at in Dynamic Background with pale and dark
covers: cards, song rows and a video's card. The cause of the double swipe
was found by reading, not seen: only the owner's touchpad can show that it
is gone.

1.20.0 (23 December 2026), at the owner's word: a list of what bothered
them in daily use.

- **The window opens once, whole** ("there's a flicker of it opening, and
  then it opens properly"). winit maximises a hidden window by showing it
  and hiding it again (emilk/egui#7746). Measured on an invisible Windows
  desktop, looking at the window each millisecond: 1.19.2 showed it empty
  for 64 and 108 ms, hid it for 1.7 and 3.3 s, and showed it again; now it
  shows once, maximised, its first picture drawn (`ytfast-window`, the one
  crate with an `unsafe` call). The look's font is there from the first
  frame, and a window opened on a playing song has its colours at once.
- **Nothing dark under the pointer** ("an ugly dark shadow which makes
  everything look horrible"): no shadow under a card, no shade over its
  cover, no black square on a row's; Play and ⋮ are dark on white discs.
  YouTube Music's own look keeps YouTube Music's shade. Tooltips lost
  egui's hard shadow, and the store looks' menus their dark cloud.
- **A card's menu stays open** ("when I try to hover into the context menu,
  it suddenly disappears"). A card drew its ⋮, and the menu with it, only
  under the pointer. Up next's menus went too when a radio's chips arrived
  or the list moved on. Escape closes a menu before the player page.
- **Songs play in the place of their music videos** (Settings, "Songs
  instead of music videos", on). Where YouTube pairs a video with its song,
  the queue holds the song and the Song and Video switch still plays the
  video. A music video about to play is asked for its song first (one
  request, its own Up next), and its radio is asked from the song: a
  video's radio was 49 videos in 50, a song's 49 songs in 50 (measured
  signed out, 23 December 2026). Radios, mixes and an artist's Shuffle
  leave out fans' uploads, videos and podcast episodes; playlists the
  listener opens keep what they hold. An album whose page names music
  videos takes its songs from its own playlist, matched by row (one
  request, only then).
- **The explicit "E"** also shows on albums and singles in search, on the
  top result, in suggestions, on an album's own page, on Radar's new
  releases, in Your stats, on a dragged row and on more player pages; a
  mark seen in any answer is kept for that song. YouTube marks songs, never
  music videos (0 of 126 looked at), so most missing ones were videos. A
  song without it beside one of the same name with it is the clean edition.
- **Lyrics keep better time.** LRCLIB's own word times are used (72 of 100
  well-known songs have them): words start 0.20 s from another person's
  times, where the estimate was 0.45 s. Among LRCLIB's records the timing
  most agree on is taken, not the nearest length: judged by records it did
  not choose from, more than 1 s off fell from 6.1% to 3.0% of songs. A
  line's last word lights to its end (it was cut in 34% of lines), and the
  clock no longer leaps 0.18 s ahead after a jump.
- **Settings and the account's menu, new** ("looks very old gen"): six
  tabs, cards of rows whose whole width turns their switch, a small picture
  of each look. **Menus** (Settings): each kind of menu in the listener's
  own order, by dragging, with what they never use left out (`menus.rs`).
- **Apple Music Refine redesigned** ("horrible"): no capsule, no floating
  bar, YouTube Music's sizes for the menu, one glass, a calm background,
  words that read on any cover, lyrics sized to their panel
  (`docs/look/better-lyrics-themes.md`).
- **Icons:** each file compared with YouTube Music's page of the day: none
  out of date. Radar's is drawn again to YouTube's measures, with a filled
  one; the player page's arrow is YouTube's own; the window's buttons are
  as thick as the icons beside them; the Update badge has a download arrow.
- **Playlists made with other people** (the owner has none, and asked for
  what such playlists offer). A shared playlist shows who added each song,
  its votes, and the people who make it, and sorts by Top voted and
  YouTube's other orders. The Edit form has a Collaborate tab: let others
  add songs, copy the invite link, close it to new people, or stop; and a
  Voting choice. New playlist has a Collaborate switch. An invite link
  pasted into search opens the playlist and asks before joining; members
  can add songs, take out their own, and leave. The faces, totals and
  orders rest on a real signed-out reply; sharing, joining and voting
  follow ytmusicapi's code and notes, and the list of people was never
  seen in a real reply. The form now reads a playlist's privacy from
  YouTube's own field, its English words only when that is missing.
Tested on the owner's Windows laptop: formatting, Clippy and 636 tests
passed; the demo out of the way looked at in all eight looks at 1707 by
1019 (cards and rows under the pointer, menus, Settings' tabs, a dragged
entry, the account's menu, Apple Music Refine's pages, lyrics and full
screen with pastel and dark covers, search, albums, a playlist with music
videos). Not yet tested: with the owner's account (whether their albums
name videos, how often a radio brings one, a paired song's mark; `ytfast
--verbose` notes the counts), on the screen itself (the opening), with
Bluetooth headphones, and on the Mac.

Shorter instructions for the coding assistants (22 December 2026, no new
version), at the owner's word. A chat about YTFast began with 250 KB of
them, more than half of it this history; now it begins with 35 KB. The
history has this file of its own, and the details of each part are in
`.claude/rules/`, where one loads when a source file of its part is opened.
Corrected on the way: the rule that a look never moves a part (1.19.0 gave
the looks their own layouts, and the tests and fixed sizes that the rule
named are gone), five looks that are eight, the cover that travelled from
the player bar, full screen and the video switch "the same in every look",
a copy without a window that is the owner's own, and a command that opened
the demo on their screen. Checked on the owner's Windows laptop: every
other line of the old files is in a new one, word for word; about 600 names
and 17 numbers in the rules are the code's; each rule file's pattern finds
its source files. No code changed, only references in comments.

CI's Mac job is started again by itself when GitHub had no free Mac
(22 December 2026, no new version; "Before you push" says how). Tried on
the owner's Windows laptop with a made-up GitHub: twelve cases, among them
a Mac on the second or third try, none in eight, a real failure (left
alone), a run started by hand meanwhile, and GitHub not answering.

CI runs for branches only, no longer for a release's tag (22 December 2026,
no new version). The tag is on a commit of `main` that CI checks anyway,
and three of the last eight tag runs (1.18.5, 1.19.0, 1.19.2) went red
only because GitHub had no free Mac for them within 15 minutes; `main`'s
runs on the same commits passed. The Release workflow takes any CI run
that passed on the commit, and all of the last eight releases had one on
`main`. Should a tagged commit ever have no run of its own (it was not the
newest commit of its push), start one: `gh workflow run CI --ref
v<version>`. Not yet tested: a release without the tag's run.

1.19.2 (22 December 2026), at the owner's word ("Make videos bigger", to
pictures of a trial at their window's size): in Dynamic Background a music
video gets a wider column, as Glassy Blur and Lucid give theirs. It is 811
by 456 in the owner's window (1707 by 1019), where 1.19.0 and 1.19.1 drew
605 by 341 and 1.18.6 drew 793 by 446. Up next and the lyrics are 495 wide
beside it (669 beside a cover; the lyrics keep their 40). The page follows
the switch (`video::chosen`, `now_playing::video_places`): wide while it
says Video, the cover's columns for a song without a video, and the
picture's middle at one height in both. In a small window the panel keeps
250, the room its tabs need (a video is 350 by 197 at 960 by 650).
Formatting, Clippy and 555 tests passed, nine ignored (one of the two new
tests presses the switch in a drawn window, and fails without the wider
column), on the owner's Windows laptop. Looked at there in the demo out of
the way: a video beside Up next and beside the lyrics at 1707 by 1019, at
960 by 650, in full screen (as it was), and Song again after it. Not yet
tested: a real music video with the owner's account, and the Mac.

1.19.1 (22 December 2026), at the owner's word ("Make it bigger", to a
drawing of it at their window's size): in Dynamic Background, the look
the owner wears, the cover on the player page fills its side of the page.
1.19.0 had drawn it at 400, the theme's default for a setting of its
user's (`$album-art-size`). That was compared with the original at 1280 ×
820 only, and stood small in the owner's window (1707 by 1019): 400, where
1.18.6 drew 735. It is 605 there now, 408 at 1280 × 820, and at most 800
(`now_playing::largest_cover`). The wider column for Up next and the
lyrics stays, and Darky and Better-YTM keep their themes' 400. Look at a
change of a look at the owner's window size too, in the look they wear.
Formatting, Clippy and 552 tests passed, nine ignored (the three tests of
the new size, one of them on a drawn window, fail with 400), on the
owner's Windows laptop. Looked at there in the demo out of the way: Up
next and Lyrics at 1707 by 1019 and Up next at 960 by 650; the video
mode, full screen and Darky are as they were. Not yet tested: with the
owner's account (real covers), and the Mac.

The daily check of the fast way (22 December 2026, no new version), after
the ten slow days of December: GitHub tries each new yt-dlp with YTFast's
solver, mostly within a day (above, "The daily check of the fast way").
The solver's test with yt-dlp's real scripts did not see every fault: it
stayed green when the core script gave its answer under another name, and
then no song starts the fast way. The new test
`yt_dlps_core_prepares_a_player` fails for that. Its stand-in player
works with each version of the scripts since 13 March 2026. Tested on the
owner's Windows laptop: formatting, Clippy and 553 tests passed, nine
ignored; the new test green with the scripts of yt-dlp 2026.12.12 and red
with three changed copies of them; and the workflow's own steps, red with
a damaged download, without the two variables and with a test renamed. On
GitHub: green by hand with yt-dlp 2026.12.12 in 3 minutes; green again in
17 seconds, as nothing was new; red with the December fault put back (the
older way to join the scripts, on a temporary branch, deleted since),
with the words of December, and the owner got GitHub's e-mail about it.
The first daily run came by itself the same day, 6 hours and 49 minutes
late: it did the complete work with yt-dlp 2026.12.12 and was green after
3 minutes. Not yet seen: a red daily run with its e-mail, and a real new
yt-dlp that breaks the fast way.

1.19.0 brings the Better Lyrics catalog and explicit badges to the desktop app.
The owner now prioritizes matching each original over keeping one layout.
Offer YouTube Music, Apple Music Refine, Glassy Blur, Dynamic Background,
Darky, Better-YTM, Spotifont and Lucid. The latter three are native
versions of the highest ranked partial entries in the Better Lyrics
store at the time of comparison. Settings > Appearance > Browse themes lists the 32-entry
Better Lyrics snapshot (seven native, 21 partial and four source links).
Choosing a built-in look turns off overrides and keeps the local import.
See docs/look/better-lyrics-themes.md. The E badge follows YouTube Music's
explicit rating through cards, queue rows and the player bar.
Compared Dynamic Background and Darky players at 1280 × 820 against
signed-out Chrome with compiled CSS. The following earlier comparison
covered YouTube Music, Apple Music Refine and Glassy Blur.
Reused the project's earlier store layouts and icons, keeping the 1.18.6
font and lyric readability changes. The player no longer animates the
small artwork into the large cover. With YTFAST_REFERENCE_DEMO set,
the demo uses a separate instance and log so earlier demos can stay open.
Compared 17 views per look in signed-out Chrome with the Windows demo at
1280 × 820 and 960 × 650. Applied compiled Better Lyrics theme and base
styles in Chrome, with sample markup for the two themed lyrics panels.
See docs/look/better-lyrics-themes.md for measured differences and limits.
The Refine player, notices and selection bar now centre across the window.
Glassy Blur uses a wider video column. Both store looks use the measured
full-screen lyrics columns. YTFast keeps its controls and song details.
Formatting, Clippy and 550 tests passed, nine ignored. Mac, account-only
views, live YTFast playback and the extension's scripts were not tested.
Use the signed GitHub release for normal updates.

Local Windows preview based on 1.18.6, branch `codex/native-themes`.
Settings imports a limited set of Better Lyrics CSS and Rics declarations
from a paste or file drop. See docs/look/better-lyrics-themes.md and
docs/look/moonrise.css. Navigation, playlist images, search, filters,
row highlights, shelf spacing, player controls and tab treatments share
the same rules across looks. Formatting and Clippy passed, 529 tests
passed and nine were ignored. Checked Home and Lyrics in all five looks
in the Windows demo, plus Explore, Library and 960 by 600 Settings.
Tested pasting, applying and disabling a style with simulated UI input
and parsed four store files separately. Native file drop, signed-in
playback and macOS have not been exercised. No install or release.

Step 0 passed on the owner's Windows laptop: Firefox sign-in, account and
Liked songs, Premium audio (AAC 256 kbps, format 141), playing with pause
and next, and plays reaching History. The Mac run is still to do.

The first app ran on the owner's laptop: songs played, but each took about
10 seconds to start (yt-dlp for every song), and album covers flickered on
hover.

The second app (the fast way to start songs and playing while downloading;
the player page with time-synced lyrics, Up next and Related; likes;
Library tabs and History; making, renaming, deleting and editing
playlists; saving to the library and subscribing; search suggestions and
filters; Home's mood buttons; queue edits; Settings; artist Radio; see
[docs/plan.md](plan.md)) ran on the owner's Windows laptop with their
account in October 2026. The owner's words: almost everything works, and
it is quick. Two things were wrong. The sign-in stopped being accepted
after the app had been open a while (the log: the fast way got "Video
unavailable", then yt-dlp refused the cookies), and signing out and in
again mended it each time. And the look was unfinished beside YouTube
Music's, which the owner wants copied one to one.

Built since, on the owner's Windows laptop: the session reads the
browser's sign-in again by itself when YouTube stops accepting it; and the
window was laid out again as YouTube Music's own page, from measurements of
music.youtube.com (signed out, in a browser, 1280 wide). Tested: the unit
tests (among them when the sign-in is read again, and that it is read once
for requests refused together), and every screen in demo mode on that
laptop, beside the real pages, at 1280 by 820 and at 960 by 600. Since
then, that build's log from a run left open overnight (7 to 8 October,
the owner's account) shows the sign-in read again from Firefox twice, by
itself, with nothing failing. Not yet tested: the new look with real pages
(the owner's library, real covers, an artist's wide picture), what shows
only under the pointer (the menu button on a song row, the volume bar),
and the Mac.

An earlier build (before the new look) ran on the owner's Mac with their
account on 7 October 2026, built there, signed in through Safari. The
owner's words: it does everything well. Three things were wrong. A tile
of one song (as on Home and Explore) showed "Song" and no cover in the
player bar. macOS asked for Full Disk Access again with every new build.
And in demo mode the release build took about 210 to 225 MB of memory,
over the 200 MB target (80 MB of it window surfaces), not yet looked
into. Built since: a song's tile gives the player its name, artist and
cover (tested against the saved Explore page); the refusal shows an Open
Full Disk Access button; and builds made on the Mac carry a fixed
signature (above). Not yet tested: any of these with the owner's account,
the button's page in System Settings, and whether Full Disk Access now
lasts from one build to the next.

On 8 October 2026 a review of the whole code (seventeen readers, each
finding then checked by two more; the usage limit stopped about half of
the checks) found, above all, that the music stopped after the current
song while the window was minimised, and several ways the app could skip
through the queue or download in bulk. Built since, on the owner's Windows
laptop: songs advance and media keys work while the window is minimised
(`App::logic`); only a song's own problem skips it, at most five in a
row; downloads stop when no longer wanted, ask again after a broken or
stalled connection, and a song whose download broke off stops instead of
skipping; songs are found ahead only after the pointer rests on that row;
late answers about a queue are dropped, a finished album no longer starts
over (autoplay follows with a radio), and Play works after the queue
ends; lyrics are looked up with the right song's length, and lyrics and
Related that did not load are asked for again; yt-dlp gets its own copy
of the cookies, a renewal by another request counts for yt-dlp, a newer
yt-dlp that cannot be downloaded leaves the installed one in use, and a
second YTFast leaves the first's sign-in alone; changes to the account go
in order, and a refusal puts back what was shown; the sound device rests
when nothing plays, and a jump in a song still arriving no longer freezes
the controls; the fonts for other scripts are read only when some text
needs them (58 MB on that laptop: most of the demo's excess memory); the
demo keeps its window in a file of its own. Tested: the unit tests (128,
among them a download broken off and asked again, one refused, one
stopped when unwanted; yt-dlp's words for one song's problem and for
every song's; the queue's order and generations; a renewal by another
request; which characters need the other fonts), and in demo mode on that
laptop: the next song starts while the window is minimised, Enter makes a
playlist, the other fonts are read (in the background) only once such a
title shows, and at the same maximised window the demo's memory went from
about 190 to 132 MB (private) and from about 135-150 to 92 MB (working
set). Not yet tested: anything with the owner's account (a real dropped
connection, real yt-dlp failures, a renewal with yt-dlp, two windows
open), and the Mac. What that round left of the review was fixed in the
next (below), except that closing the window while minimised forgets its
size (eframe saves the minimised window's).

The next round (version 0.4.0, 8 October 2026) fixed the rest of the
review. Playing: each song decodes on a thread of its own, so the sound
device never waits for the network; songs over 40 MB go to a temporary
file; a broken fast way rests for 15 minutes instead of being retried for
every song, and a remembered address that fails is found again the fast
way; without a sound device, Play says so instead of playing silently
through the queue; the listening report counts what was heard after a
jump, and the last song's report is sent before the window closes.
Reading YouTube: greyed-out rows stay on their page but are not queued; a
whole playlist queued takes up to 5 more batches, the Library's tabs up
to 9; an artist's Shuffle and Radio, an episode's Play and Top songs'
"Show all" use YouTube's own; a video as top result says so; only AAC-LC
stereo audio is chosen, in the song's original language; every request
asks for English. The app: a renewal is refused when the browser has
another account signed in; an older loading of a page is dropped and
stops loading its batches; errors shown are plain words; "Add to
playlist" offers only the account's own playlists, scrolls, and starts
with New playlist; "Remove from playlist" only on that playlist's page;
long lists draw only the rows on screen; Page Up, Page Down, Home and End
scroll the page, and Shift+F10 opens a focused row's menu; "/" opens the
search box without typing itself into it; one-line titles are cut at the
edge, mid-word; the log's first line and Settings name the build
("YTFast 0.4.0 (abc1234)"). The check: the report keeps out names and
home folders, History counts only new plays, the sign-in copy goes when
the window closes, and `--save-replies` saves scrubbed replies for
fixtures. CI pins its actions to commits and ships the licence notices.
Tested on the owner's Windows laptop: the unit tests (176, among them the
app's own rules, now testable without its threads: stale answers, skip or
stop, repeat, likes and refusals, suggestions, page loadings), and in demo
mode: search's filters, an album's Play next (its own three songs), Page
Up and End in Liked Music, the version in Settings, and memory (122 MB
private, 93 MB working set at 1280 by 820, after browsing and playing;
0.02 s of processor time in 10 s paused). Once, a demo window closed by
itself during testing and could not be made to again; the log now says
why the window stops if it does. Not yet tested: everything with the
owner's account (the new decoding with real songs and real dropped
connections, greyed-out rows, batches of a real library, the artist
buttons, an episode), Shift+F10 (posted keys carry no Shift), and the Mac.

The next round (version 0.5.0, 8 October 2026) copied YouTube Music's
look screen by screen, from measurements of music.youtube.com (signed
out, 1280 wide, in a browser) and its stylesheet. The method, the sizes
and the checklist of differences (about 250; 200 done, the rest listed
there) are in `docs/look/`. Roboto and Material Symbols replaced Inter and
Lucide. Built: the page grid and how many cards fit, by window width; the
top bar, the menu and its strip of icons; every menu, and Save to
playlist as a dialog; the player bar; Home's chips and shelves, Explore's
buttons and moods; album and playlist pages (the blurred cover, two
columns by YouTube's formula, plays, like, dislike and ⋮ under the
pointer, greyed-out songs); artist pages (the picture under the bar, the
description, Subscribe with its count, Top songs in columns with Show
all); search (the top result card, one mixed list, YouTube's own filter
buttons, suggestions with pictures, the arrow keys and Enter in them);
the player page (plain, sliding up, YouTube's spacing and tabs, Up next
with what it plays from, every song, and the Autoplay switch); Shuffle as
a mode that stays on; toasts. Read anew from YouTube: descriptions, owner
pictures, plays, subscriber counts, search's filter buttons, suggestions
with pictures, and the queue's name. Tested on the owner's Windows laptop:
the unit tests (184, among them reading a real search and suggestions
reply, the filter buttons, and shuffle turned off), and every changed
screen in demo mode beside the real page at 1280 by 820 (some at 1100 and
1440): 0% processor time when idle, about 120 MB private memory. The
owner then ran CI's 0.5.0 builds with their account (8 October 2026):
"It works perfectly." 0.5.0 is YTFast's first public release, offered
from the owner's own website.

After 0.5.0 (8 October 2026, not yet released), the screens only a
signed-in page has were measured on music.youtube.com with the owner's
account, in the built-in browser (only measured: nothing on the account
changed, nothing played), and built: the account's menu with its photo;
the Library's front page, its six chips (Profiles and Podcasts are new)
and each tab's sort button with its own orders, kept per tab in Settings;
the playlist form (title, description, privacy) for New and Edit; an own
playlist's buttons; YouTube Music's keyboard shortcuts and their list
(`?`); past searches in the search box (a clock, and a bin that removes
one from the account's history); the explicit "E" on songs and cards; the
card of the album or playlist playing keeps its button; toasts as wide as
their words. Tested on the owner's Windows laptop: the unit tests (191,
among them the sort orders read from real tokens, a removed past search
staying gone, and a tab loading again in its order), and the demo at 1280
by 820 and 960 by 600: 0% processor time when idle, about 118 MB private
memory. Not yet tested: any of it in YTFast with the owner's account, and
the Mac.

Then, at the owner's word (8 October 2026): a moment of the old song
played when another was chosen (the device's buffer, above), now emptied;
on Windows, YTFast's own title bar and window buttons; on the Mac, the
Dock keeps YTFast.app's icon while it runs. Tested on the owner's Windows
laptop: the unit tests, and in the demo the buttons (Maximize fills the
screen above the taskbar, Restore and Minimize), the corners and shadow,
and 0% processor time when idle. Not yet tested: the sound fix (the demo
plays no sound), dragging, double-clicking and resizing the window (they
need the real mouse), the sign-in screen's strip, and the Mac's Dock.

The owner then found songs starting later (the fresh stream, above, now
ready ahead: a switch measured 8 ms with the spare, 120 ms without, at
volume 0 on that laptop's device), and songs that showed no name: an
artist's Shuffle and Mix, Start mix and some Play buttons name only the
first song's ID, and the placeholder ("Song", no artist or cover) was
never filled. Now the player's answer gives it its name and artist, and
Up next's its cover and album (`App::fill_in`, `queue::fill_in`; tested:
`a_song_started_by_its_id_alone_gets_its_name`, and an artist's Mix in
the demo). Not yet tested: both with the owner's account.

On 9 October 2026 (after Likheet/YTFast#7 was merged), at the owner's
word, more of YouTube Music's differences, measured signed in at the
owner's maximised window (1707 by 1019): the search box's placeholder is
16 and centred; text is 16 from a window 1364 wide wherever YouTube Music
grows it (`theme::responsive`: cards but the Library's grid, every song
row, Up next, the player bar's song, straplines, the top result,
suggestions, Save to playlist); a search of one kind loads its next
results when its end comes into view, one request at a time
(`Request::MoreResults`); Up next's rows are dragged to a new place (Move
up and Move down are gone, as on YouTube Music); the Moods & genres page
is grids of striped buttons under smaller titles; below 1150 wide the
player bar's volume, repeat and shuffle sit in a strip behind a "…"
button. The owner decided to keep YTFast's scroll bars. Tested: the unit
tests (194), and the demo at 1707 by 1019 and 1000 by 700 (0% processor
time once settled). Not yet tested: dragging in Up next (it needs the
real mouse), and a real search's next results (a made-up reply in
YouTube's shape was used, as a real one would add a search to the owner's
history).

Then, at the owner's word (9 October 2026): tick boxes on an album's or
playlist's rows and the bar for the ticked songs (Save to playlist, Play
next, Add to queue, Remove from playlist), as YouTube Music's
(`views/selection_bar.rs`); a playlist's Sort (Default ordering, Title,
Artist, Album; newest and oldest added first are left out); the page's
menu entry stays lit under the player page. The owner decided to keep
YTFast's lyrics, the 960 smallest window, and no Home picture. Tested: the
unit tests (195) and Sort in the demo; the tick boxes need the real
mouse. A playlist sorted in YTFast still plays in YouTube's order from its
Play button.

Then (10 October 2026), at the owner's word, the Premium look made on
`codex/premium-ui` became a theme to choose in Settings, YouTube Music's
own staying the default, with every feature of `main` kept in both.
Tested: the unit tests (197, among them Premium's page sizes and player
page), and in the demo on the owner's Windows laptop: choosing each theme
changes the whole window at once and back again, every main screen in
Premium, and 0% processor time when idle. Not yet tested: Premium with
the owner's account, and the Mac. The owner means to develop Premium
further. The same day Premium was reworked (`docs/look/premium.md`): one
charcoal with see-through menu and bars, a pink-red accent, the playing
song's colours behind the whole player page, lyrics fading at the edges,
a centred scrubber with the times, a larger album header. Tested: the
unit tests (197) and the demo at 1707 by 1019. Running the demo on the
owner's laptop takes their screen while they use it: open it once per
task at most.

The owner then ran it with their account and found it not premium
enough; reworked again (10 October 2026, `docs/look/premium.md`): the
player bar a glass panel with a clear edge and calmer buttons; the player
page's tabs and what they show on one glass panel beside the cover; the
song's colours a real blur of its cover (not one averaged grey), and a
background of the playing song's colours on the main pages too; the
search box glass; the top bar balanced (back and forward by the menu, the
search box in the middle); Settings centred; roomier margins. In both
looks: the window's buttons on the top bar's middle line, and a mood
button on Home keeps the page (dimmed) until the new one arrives. Tested:
the unit tests (199), and the demo off the screen at 1707 by 1019 and
960 by 600 (0% processor time paused on the player page). Not yet tested:
any of it with the owner's account (real covers, a real mood button's
page), and the Mac.

Version 0.6.1 (10 October 2026), at the owner's word. Songs had become
slow to start again (half a second to a second). The code that starts
them was the same as in the fast build; measured on the owner's laptop
with their sign-in (nothing played or reported), the wait was YouTube's
server sending the first piece: 0.05 to 0.9 s, the slow ones songs it
did not have at hand. A song found ahead now has its server get it ready
(one byte, above), and song tiles and an album's or playlist's Play
button find their song ahead too: the first piece then came in under
0.03 s for every song tried. The player itself starts in 0.01 to 0.03 s
(0.11 s for the first song, which opens the device). And the window's
buttons sit 4 from the edge and answer the pointer up to the corner.
Tested: the unit tests (among them that a song is found ahead from its
row, a tile and the Play button in each theme, and that a press in the
window's very corner closes it in each theme), the timings above, and
the demo off the screen. Not yet tested: the Mac. (Bluetooth is left to
the owner's brother, who uses it and will say if something is wrong.)

Version 0.6.2 (10 October 2026), at the owner's word. Releases offer
`YTFast.exe` and `YTFast.dmg` (the app beside a shortcut to Applications,
made by CI) instead of zips; the updater's zip and the signed checksums
stay beside them for the copies already out there. On a Mac, when a
browser's sign-in cannot be found or read and YTFast has no Full Disk
Access (`cookies::full_disk_access`: a file only that permission opens),
it says so for any browser, not only Safari, with the button that opens
the permission's switch (`backend::sign_in_problem`); without that
permission a Mac hides other apps' data, which yt-dlp reads as missing.
The update window of a copy that cannot install updates (every Mac copy)
opens the release's page. Tested: the unit tests (among them the words
for every browser with and without the permission, and the release
tool's files, packed again to the same bytes), compiled on Windows; the
Mac's own code and the disk image only in CI's Mac build. Not yet tested:
any of it on the owner's Mac.

Then, at the owner's word (10 October 2026, released in 0.6.3): a song is
found ahead once the pointer rests on it 0.15 s (was 0.35 s), and a click
on a song still being found waits for that answer instead of asking
YouTube again. Measured on the owner's laptop with their sign-in (nothing
played or reported), from the click until the song was ready: 0.37 to
0.46 s clicked straight away, 0.24 to 0.29 s with the pointer stopped 0.1 s
before the click. YouTube's answer about a song takes 0.21 to 0.29 s of
its own and the network trip 0.005 s, so a song clicked before anything
was found ahead cannot start much sooner. Tested: the unit tests (among
them work under way shared between two askers, and a song found after
0.2 s of rest, which fails at 0.35 s).

Then, at the owner's word (10 October 2026, released in 0.6.3): a
right-click on the player bar (not on its buttons) opens the playing
song's menu where the pointer is, as its ⋮ does and as a song's row
already did; and a song row's ⋮, like and dislike show the hand, in Up
next too, where the rest of the row keeps the move arrows. Tested: the
unit tests (a right-click on the player bar, and the pointer over an Up
next row and its ⋮, in each theme; both fail on the code before).

Version 0.6.5 (10 October 2026), at the owner's word: Premium's player
page on a large screen. It kept to at most 1280 in the middle, which on
the owner's external monitor looked huddled in the centre (on the laptop
it looked right, and stays as it was up to a page 1520 wide). Now the
margins stay 120 and the rest goes to what it shows: the panel to at most
960, the cover to at most 900 as the height allows, 160 between them, the
song's name larger with a larger cover (`now_playing::listening_layout`).
Tested: the unit tests (among them the laptop's layout unchanged to the
point, and the spread on a 2560 wide screen), and the demo with
`YTFAST_DEMO_ZOOM` laid out as 3440 by 1440, 2560 by 1440 and 1920 by
1080 screens (Up next, Lyrics, Related) and at the laptop's own size. Not
yet tested: on the owner's monitor. The owner then updated their Mac
from 0.6.4 to 0.6.5 by the Update button: the Mac's own updates work.

Then, at the owner's word (10 October 2026, released in 0.6.6): Home loads
its next shelves as its end comes into view. It showed only the three
shelves YouTube sends first: YouTube Music asks for more as the page is
scrolled, and YTFast never did. Read on the owner's Home with their
sign-in (only counts printed, nothing changed): three shelves first, then
four more batches of three, then no more. Explore and a mood's Home do
the same. Tested: the unit tests (the token in YouTube's older and newer
replies and in the reply with more shelves; Home asking once while its
end is in view, adding the shelves, dropping an older loading's, stopping
at the last), and the demo (one more made-up batch, after jumping to the
end).

Then, at the owner's word (10 October 2026, not yet released): scrolling
Home felt choppy, carried on by itself into shelves that loaded, and
stuck partway through a long scroll. A frame of Home with all seventeen
of the demo's shelves takes about 0.6 ms to lay out (release build,
measured in the tests), so the shelves themselves were not the cost: the
next shelves were asked for only once the end showed, so a long scroll
stopped at each batch and then ran on into it. Now they are asked for a
screen and a half earlier, and a scroll that reaches the end stops there
until it pauses. Tested: the unit tests (asked well before the end, held
at the end while shelves arrive and scrolling on after a pause; both fail
on the code before). Not yet tested: with the owner's touchpad and mouse.

Then, at the owner's word (10 October 2026, version 1.0.0): the video
mode (above), as YouTube Music's Song and Video switch. Its first build
decoded AV1, and the owner found every video "has no picture": YouTube
Music's web player is offered no AV1 (read on that laptop, signed out:
VP9 and H.264 only; the other players that get AV1 need tokens to
download it). It decodes H.264 since, which every video has. Also at the
owner's word: Video greyed out for a song without one; the same music
when switching, and lyrics that follow the video, by YouTube's map (read
on that laptop with the owner's sign-in, only the pairs printed:
every pair carried one); Up next's rows show the open hand, closed while
one is dragged. Tested: the unit tests (the mode keeping to the queue,
and off for a song chosen elsewhere; switching partway onto the same
music, in and out of a video's intro; lyrics by the map; Video greyed
out; waiting for a song's details; a switch while a song gets ready; the
player starting partway; the Song and Video buttons and the hand in each
look); a real music video (720p H.264 with B-frames, saved from YouTube
on that laptop, not committed) decoded in time: 249 pictures in 10 s at
25 a second, none late, a jump to 1:00 shown in 0.97 s, its pictures
right; and the demo in each look. Not yet tested: a real video in YTFast
with the owner's account (its picture found the fast way and
downloaded), and the Mac.

Then (11 October 2026), from a user's report on 1.0.0: after moving the
sound to a laptop's own speakers, the player bar said "No sound output:
Cannot open the audio output: Failed to get audio client: Cannot change
thread mode after it is set", and the music stayed silent. The audio
library opened its stream again only as Windows' virtual default device,
which refused every time; the way by the device's name was tried only
when YTFast started. Now on Windows the output is opened by its name
first (the virtual default second), and a stream the audio library
cannot open again is opened by YTFast itself, the song carrying on from
the same second. Tested on the owner's Windows laptop, which has one
output (its Realtek speakers): the unit tests (the order of the ways),
and at volume 0 the output opened by its name and as the default, a
song carrying on when YTFast opens the output again, and opening by name
as quick as before (0.13 to 0.16 s each way). Why Windows refuses is not
known: a guess (cpal leaving one of Windows' threads in the wrong COM
mode) did not reproduce on that laptop. Not yet tested: a real move
between two outputs (only the user's computer has the problem).

Then, at the owner's word (10 and 11 October 2026, version 1.1.0):
disliking the song playing skips it (Settings, on by default); closing
YTFast while a song plays asks first, with "Do not ask again" ticked; F
puts the player page in full screen in every look. And the lyrics, after
the owner asked to build on Better Lyrics: its code is GPL and its own
lyrics server lets only browsers in (an anti-bot check), so YTFast asks
the same kind of sources itself (above): word by word from Musixmatch,
estimated elsewhere; Translate; the next song's lyrics asked for ahead.
Tested on the owner's Windows laptop: the unit tests (277, among them the
words estimated by syllables in each script, Musixmatch's word times read
and its versions told apart, Google's answer read line by line, people's
translation needing no Google, the next song's lyrics and translations
asked for, the word lighting in each look, and the redraws only while a
word lights); Musixmatch and Google Translate asked for real from that
laptop, with public song titles and made-up lines only (Lemon timed word
by word with 32 lines translated by people, in 1.3 s; Kaikai Kitan's
rōmaji by people; Google over HTTP/1.1 only, as above); and the demo off
the screen in YouTube Music's look: Japanese lyrics, a line lighting word
by word, Translate's rōmaji and English, 20% of one core with the old 30
redraws a second (before the change to fewer). Not yet tested: the new
redraws measured, Premium and Dynamic Background in the demo (only in the
tests), any of it with the owner's account, and the Mac.

Then (11 October 2026, version 1.2.0), at the owner's word, after
their brother found things moving when the look changed: every look now
lays the window out as YouTube Music's (the top bar, the menu, the
player bar, pages, Settings and the player page) and keeps its own
colours, corners, glass and fonts; Dynamic Background's Inter takes
Roboto's line heights; the Song and Video switch stays at one height at
the top of the player page's picture; and a fan's video shows its 16:9
still whole (rows, Up next, the player page, from its whole frame
there), 71 by 40 in the player bar. Tested: the unit tests (287, among
them every named part of nine screens at three window sizes in the same
place in each look, Settings unmoved by Dynamic Background's font at
screens of 100, 150 and 200%, and a Mac's own words in it too (CI's Mac
build found its longer updates line taking a line more in Inter; it was
shortened), Inter's lines as tall as Roboto's at every size and weight, the switch at
one height, pictures' shapes read from real replies, and the whole frame
asked for, then the row's still when the video has none), and the demo off
the screen on the owner's laptop (its screen asleep, so the pictures were
taken by the app itself, with a hook not committed): Home, Settings and
the player page in each look, everything in the same place, and the
demo's made-up fan video (in a mix's Up next) shown whole in Up next and
on the player page, 71 by 40 in the player bar. Not yet tested: a real
fan's video with the owner's account, and the Mac.

Then (11 October 2026, version 1.2.1), at the owner's word: 1.2.0's
Premium looked cramped and worse to them, so Premium has its own layout
again, as in 1.1.2 (the play buttons in the middle of its floating player
bar and the song at its left, its sizes, menu, top bar, rows, pages,
Settings' cards and player page), keeping the fan videos' pictures (85 by
48 in its player bar) and a Song and Video switch at one height over its
cover. Home stuck at the end of each batch of shelves while the owner
scrolled on: the hold at the end kept every movement until a pause; now
the hand's own scrolling goes on into what loaded, and only a glide dying
away is held. And switching Song and Video while paused played the other
version: it now waits there, paused. Tested: the unit tests (295, among
them Premium's player page as in 1.1.2 and its switch at one height,
Premium's grid, scrolling on into new shelves (it fails on the old hold)
and a glide still held, the other version started paused at the same
moment, and the sound thread waiting silent until Play). Not yet tested:
the owner's touchpad and mouse on Home, a real video switched while
paused, and the Mac.

Then (11 October 2026, version 1.2.2), at the owner's word: the end of
every song was cut off. The device holds about 0.2 s of sound, and a song
counted as finished once the last of it reached the device, so the next
song, on a fresh stream, lost 0.1 to 0.2 s of it. Now silence follows
each song while the device plays out the last of it, and the sound thread
looks just when the end is due (above, under Playing). And about every
other song started 0.2 s late: the device was started before it was given
the song. Now and then a new stream also held such silence from before
its first pause. Tested on the owner's Windows laptop at volume 0: the
unit tests (298) and the tests with the sound device (a song finished
0.02 s after its end was heard, where before it was 0.21 s before; the
next song sounding 0.075 to 0.087 s after the end; every start 0.04 s
after the song was given; the old position test failing 2 of 30 runs
before, 0 of 30 after). Not yet tested: by ear, Bluetooth, and the Mac.

Then (11 October 2026, version 1.2.3), at the owner's word: scrolling
still paused wherever more was loading (Home's shelves, a search's
results), slowing and then going on, where a long document scrolls on.
The next part was asked for a screen and a half ahead, which a fast
scroll passed before it came; the end then held the scroll; and the
covers that came with it went to the graphics card all in one frame. Now
the next part is asked for three screens ahead, nothing holds the scroll,
and covers go up at most 1 MB a frame. The Translate chip over the lyrics
is gone (Translate is a switch in Settings). Full screen from a maximized
window left the taskbar's strip black under the player bar on Windows
(above, at full screen). And Settings was touched up: the looks as three
buttons, shorter words (one line each), the account's and the log's
buttons beside their words, and fewer switches: "Start songs the fast
way" is gone, and "Keep playing when the queue ends" is left to Up next's
Autoplay switch, as on YouTube Music. Tested: the unit tests (303, among
them a glide going on into shelves that arrived, where the old test held
it; covers sent a few each frame; full screen from a maximized window
leaving maximized first and maximized again after; no Translate chip;
the looks as named buttons and the switches gone; the updates' and the
log's words on one line in either font at 100 to 200%; Settings' parts in
the same place in YouTube Music's look and Dynamic Background), and the
demo off the screen: Settings in each look, the looks chosen by name. Not
yet tested: scrolling with the owner's touchpad and mouse, full screen on
the owner's screen, and the Mac. 1.2.3 also carries the daily look for
updates by the computer's clock (above, under Updates;
Likheet/YTFast#44).

Then (11 October 2026, version 1.2.4), at the owner's word: a fast
scroll over a long Home still lagged once more shelves had loaded.
Measured on the owner's laptop, at their window (1707 by 1019 at 150%)
with covers as large as YouTube's there: a frame takes about 1 ms
either way, and in the demo, covers let go of and loaded again cost no
frame (every frame 16.7 ms, the same with room for only 15 covers); but
the room for covers (32 MB) held about 60 of a long Home's, so each pass
downloaded 56 of them again, and they came in late. Now a whole Home's
covers stay, and one let go of comes back from memory (above, under
Home). Also at the owner's word: a liked song shows its filled thumb in
its row and in Up next, from what YouTube's replies already say of every
row (above), and a sideways swipe of two fingers goes Back and Forward,
as in Chrome (above, Back and Forward). Tested: the unit tests (316,
among them a long Home at the owner's window scrolled down, up and down
again asking for no cover twice (56 of 90 asked again with room for
32 MB), cover files let go of in order, each row's like read from a
page, Up next and search's top result, the thumbs in each look on a
playlist and in Up next, the menu and the like button starting from
them, and the swipe: back and forward when let go full, nowhere when
short, over a shelf that scrolls, up and down, with Shift or under the
player page, a Mac's glide ignored), and the demo off the screen: the
thumbs on Home's Quick picks, an album, Liked Music, a playlist and Up
next in YouTube Music's look and Dynamic Background, and a held swipe
pulling the arrow and going back when let go. Not yet tested: scrolling
and the swipe with the owner's touchpad (a Windows touchpad's sideways
swipe reaches YTFast as sideways scrolling; which way goes back follows
the touchpad's scrolling direction), covers coming back from memory
with real ones, and the Mac.

Then (12 October 2026, version 1.2.5), at the owner's word: YTFast
picks up where it was left (above), and memory and processor use were
measured, then trimmed where nothing shows. The owner's YTFast (1.2.4,
16 minutes after starting): 256 MB private memory (the target is about
200), 0.16% of one core idle, 8.8% on average since it started; the
solver (Deno) 45 MB more. In the demo at the owner's window: 113 MB at
start; the fonts for other scripts, read when Japanese first shows, 63 MB
more (fastframe-fonts reads one installed face for each of about 25
scripts whole into memory; only fastframe could read fewer, or map them);
egui's text atlas 2 MB. Each drawn frame costs the processor about 1 ms
on Home and 4 to 6 ms on the lyrics page, mostly in egui's painting and
the graphics driver whatever it shows (YTFast's own part under 1 ms; the
graphics card 2% busy), so drawing fewer frames is what saves. egui
brings a frame asked for later forward by the time it predicts one takes
(16.7 ms on a 60 Hz screen): Dynamic Background's moving background ran
at 20 frames a second where 15 were meant, a new song's colours fading
in at about 60 where 30 were; both now ask when meant (`theme::repaint_in`):
measured on Dynamic Background's Home with a song playing, 8.3 to 10.2%
of one core became 6.0 to 6.3%. The lyrics page asked the same way for
25 frames a second while a word lit and got about 42, its glides and
fades the screen's 60: 21% of one core in YouTube Music's look, 29 to
32% in Dynamic Background. At the owner's word everything on it that
moves now draws 30 times a second (above, Lyrics): 9.5 to 12% and 13%,
at 27 to 28 frames a second (frames further apart cost the driver less
each). Tested: the unit tests (321, among them the queue kept and taken
up paused without asking YouTube anything, then played from its second;
what is kept of a long queue and of a video's moment; saved beside the
settings, and not in the demo; a frame asked for later scheduled when
meant; the lyrics' fades eased at 30 frames a second), and the demo off
the screen (the measurements above). Not yet tested: the queue kept
with the owner's account, the lyrics at 30 frames a second by the
owner's eye, a Mac's media keys, and the Mac.

Then (12 and 13 October 2026, version 1.3.0), at the owner's word:
YTFast keeps running with its window closed, its icon by the clock (the
owner chose it on by default), starts with the computer when asked (a
switch, off by default), and installs as an app (above). fastframe moved
from 0.4.1 to 0.5.0 (the egui and winit forks unchanged): its shell sleeps
between background ticks until woken, and it maps the fonts for other
scripts from disk instead of reading them whole. Tested: the unit tests
(336, among them closing to the background with the icon and without, the
icon's menu with no window, a song ending with no window, the window asked
back by another launch, a hidden start only with the icon, the queue saved
with no window, eframe's file read and written as eframe does, the fonts
for other scripts back with a new window, the icon's tooltip and pictures,
the Run list's command and the Mac's login item, the release tool's
installer files, the Move to Applications question before signing in), and
the demo off the screen on the owner's laptop (release build): its window
closed and the demo running on (the measurements above), a hidden start
with no window and a second one ending at once, `--quit` ending it in 0.4
s, and, with the owner's leave (it shows on the screen), the window
brought back by a second launch (handed over in 0.13 s), drawn whole
again, the song playing on. Not yet tested: the icon clicked by hand, the
installer on the owner's laptop, starting with the computer for real,
anything with the owner's account, and the Mac (its menu bar icon, the
Dock, Move to Applications, the login item).

Then (13 October 2026, version 1.3.1), at the owner's word: the
folders finished updates leave beside the program are removed as YTFast
starts (above, Updates). The owner's Downloads held 9 of them, 411 MB,
which were moved to the Recycle Bin by hand. Tested: the unit tests (a
finished update's folder kept while its helper may still be ending and
removed 10 minutes on, a download never installed removed, an update
under way kept, and nothing else touched, in a folder of the test's own).
Not yet tested: on the owner's laptop, after a real update.

Then (18 October 2026, version 1.3.2), at the owner's word: a song's
menu offers Play next first, then Add to queue, then Start mix (which
replaces the queue), and with two or more songs lined up by hand, a
click that would replace them asks first (above). Tested: the unit
tests, among them the window drawn in a test: the menu's order, one song
lined up playing at once, two asking, Cancel, Play anyway, Esc and Up
next. Not yet tested: on the owner's laptops, with their account.

Then (19 October 2026, version 1.4.0), at the owner's word, a sound
upgrade: songs follow each other with nothing between them (gapless); a
crossfade (Settings, off to 12 s, off by default, never within an
album); an equalizer (ten bands and presets, off by default, kept from
distorting); and the Discord status (off by default). The owner's next
ideas wait in docs/plan.md (Ideas for later). Tested on the owner's
Windows laptop: the unit tests (367, among them two songs joined exact
to the sample, a crossfade's mix sample by sample, a broken download not
followed, the equalizer meeting its sliders and never going over, the
window taking up the next song with no Stop or Play, no crossfade within
an album and a new one given to the song waiting, the next song let go
when the queue changes or one song repeats, Settings' sliders and
presets in each look, and what Discord is told and how often); the
tests with the sound device at volume 0 (the next song heard 0.003 s
after the end of the one before; a 1 s crossfade on time); and the demo
off the screen (Settings' Sound, the presets' menu, a preset's bands).
Not yet tested: by ear, with the owner's account, the Discord status
with a real Discord (its app was not open on that laptop; the tests
talk to a stand-in), and the Mac.

Then (20 October 2026, version 1.5.0), at the owner's word, after
planning it with them (docs/plan.md): Radar, YTFast's own
recommendations, a fourth page in the left menu, Home, Explore and the
Library left as YouTube's (above). Tested on the owner's Windows laptop:
the unit tests (386, among them plays noted as finished, skipped early
or neither, the record kept to its newest 3000 and through saving and a
damaged file, the day's draw of favourites changing from day to day
while favouring the best, one seed per artist and History filling in,
"New to you" new, official and agreed on by several radios, two of one
artist at most, "Artists to try" new and agreed on, new releases of
this year or last not yet played, "Not interested" and three dislikes
leaving out a song and then its artist, the page's rows and their
words; in the app, Radar made when first opened and once a day, a late
answer dropped, a failure keeping the last Radar or saying why, Next
noted as a skip and a song's end as finished, a dislike and its undoing,
Not interested at once, Forget asked first, the menu's Radar and the
demo's made-up Radar); and the demo off the screen (its screen asleep,
so the pictures came from the app itself, with a hook not committed):
Radar's page in each look. Not yet tested: Radar with the owner's
account (real radios, artists' pages and History), how good its
suggestions are to the owner's ear, and the Mac.

Then (27 October 2026, version 1.6.0), at the owner's word: Radar's
station (above). The owner found rows of "songs like this song" dull and
asked for genres, this week and this month, and one button that plays
new songs and changes with each like and dislike; and for nothing that
needs an account or a key. Radar's page now says which genres the
listener plays and has one Play button; the record keeps each play's
date and how long it was heard, and each song's genre from Musixmatch;
"Artists to try" is one row mixed by genre; "New from your artists" has
one release per artist (it had duplicates); Deezer's listeners give a
second opinion (no key). Tested on the owner's Windows laptop: the unit
tests (413, among them Musixmatch's genres of public songs put in
families, dates kept 35 days, the genres of this week, else this month,
else lately, the shares eased and split, seeds and artists drawn by
genre, the pool new and agreed on by Deezer, one release of a title, the
station's genre mix, a like leaning toward and a dislike away, a
disliked artist left out, a liked song's radio coming next, a surprise
every fourth song, a low station asking for one radio; in the app, the
button playing the station and keeping songs coming without YouTube's
Up next, likes, dislikes and early skips choosing again, a late radio
for another station dropped, the button waiting for the first Radar,
genres asked once and kept, and a few older songs' genres a day);
Musixmatch and Deezer asked for real with public names (Lemon J-Pop,
Kesariya Indian; YOASOBI's 20 related artists and 40 radio songs); and
the demo off the screen: the page's line ("This week you played mostly
Pop, Rock and Electronic"), the button, "Playing from Radar" in Up next,
a like bringing the liked artist's song forward, a dislike moving on.
Not yet tested: with the owner's account (real genres, real Deezer
agreement with their artists, how good the picks are to their ear), and
the Mac.

Then (27 October 2026), at the owner's word: debug builds make
dependencies without debug info (`debug = false` in
`[profile.dev.package."*"]`). The owner's Windows laptop was out of
disk space: YTFast's `target/` had reached 100 GB in three weeks, as
cargo keeps every old build (`Cargo.lock` changed in 33 commits since
6 October). YTFast's own crates keep their debug info, and release
builds are unchanged, so this needs no release. Tested on that laptop:
fmt, clippy and the unit tests from an empty `target/` (run with another
chat's unfinished Radar work in the folder, which this change leaves
out), which then held 3 GB; the app's test program's debug file went
from 186 MB to 67 MB, `ytfast_core`'s from 110 MB to 51 MB.

Then (27 October 2026, version 1.7.0), at the owner's word: "Your
stats", the listener's own numbers (above), opened from Radar's page.
Tested on the owner's Windows laptop: the unit tests (419, among them
this week's, this month's and all time's numbers from a made-up record,
a play noted by 1.6.0 counted by its ending, likes and dislikes by their
dates, an artist shown by their songs' name, and in the app the page
opened from Radar's button, its tiles read as a screen reader reads
them, its chips, and a song of its lists played), and the demo off the
screen: the page this week and all time, in a small window (960 by 600),
and in each look (Premium's bars in its accent), and Radar's button
beside its line. Not yet tested: with the owner's own record, and the
Mac.

Then (29 October 2026, version 1.8.0), at the owner's word: Radar
learns from the owner's phone too. The owner listens mostly on their
phone, so YTFast's own record held little, and they wanted nothing to
export or import: everything from the sign-in. So Radar reads the
account each time it is made (above, Radar): History (about two weeks,
each song once, by its group; podcasts' episodes left out), Liked
Music's first page (now always) and
Home's first shelves for "Listen again" (in place of the fourth artist's
page, so still ten requests). Read on the owner's account first (only
counts printed; nothing changed or played): History held 200 songs (26
today, 32 yesterday, 91 this week, 51 last week), each with its artist's
page; Liked Music's first page 100 songs; Home's first shelves "Listen
again", 20 songs. YouTube's Replay Mix, which would tell how often each
song was played, comes only in Home's fourth batch, so it was left out.
Your stats counts the plays on other devices (a line says how many) and
names its time "Time in YTFast"; Settings' words for Radar and for its
Forget say so too. `RADAR_VERSION` 3 makes the first Radar after the
update read the account at once. Tested on the owner's Windows laptop:
the unit tests (427, among them History's songs taken in once however
often it is read, and as its groups move on, and a song played again
two days on counted again; a song YTFast played not counted twice;
likes dated only when new at the top of Liked Music, a dislike on a
History row dated; nothing noted when nothing was read; plays elsewhere
and "Listen again" weighed; History and "Listen again" read from saved
pages; genres asked one per artist; the numbers with plays on other
devices; and in the app, a Radar bringing the account into the record,
a late one nothing, and the demo's made-up account agreeing with its
listener), and the demo off the screen (its screen asleep, so the
pictures came from the app itself, with a hook not committed): Radar's
page, Your stats this week and all time ("12 of these plays were on
your other devices, from your YouTube history"), and Settings. Not yet
tested: YTFast with the owner's account (their phone's History taken
in, the genres and picks that follow), and the Mac.

Then (31 October 2026, version 1.9.0), at the owner's word, angry that
Radar played music videos and missed YouTube Music's menu entries.
Radar takes songs only: a radio's music video whose song exists is
taken as its song, videos with no song and fans' uploads are left out,
and a song is not new when the listener knows its music video or a song
of the same title and artist (above, Radar). And the menus are YouTube
Music's (above, Menus), read first on the owner's account (only the
entries' names, icons and order printed, and one song's credits page
saved on the laptop; nothing changed): Pin to Listen again, a song's
Save to library, View song credits, Remove from history, Home's Not
interested and Don't recommend artist, Dismiss queue, a whole album or
playlist saved to a playlist, an album's Go to artist, an artist's
Subscribe, a playlist card's Edit and Delete; a song's card now offers
a song's menu (it offered only Share). Tested on the owner's Windows
laptop: the unit tests (438, among them a radio read as songs only, a
video taken as its song with the same map, songs known by their video
or name left out of the pool and the station; a menu's tokens, pin
state, subscription and credits read; the History menu drawn in
YouTube's order, pinning sending its token and then offering to unpin,
Remove from history taking the row away and a refusal bringing History
back, a refused pin or save undone, credits arriving in their dialog, a
late answer dropped, Dismiss queue stopping the music, a whole album
added by its ID, a playlist card's Edit opening the form once its page
loads, and a song card offering a song's menu), and the demo off the
screen (its screen asleep: the pictures and a right-click came from the
app itself, with a hook not committed): History's song menu with every
new entry in order, and the credits dialog. Not yet tested: any of it
with the owner's account (YouTube taking the tokens: the pin showing on
Home's Listen again, a song saved to the library), and the Mac.

Then (31 October 2026, version 1.9.1), at the owner's word: an
artist's card offers Shuffle play and Start mix, first, as YouTube
Music's does (above, Menus). Read on the owner's account first (Library
> Artists, only the entries' names, icons and lists' first letters
printed): Shuffle play (`RDAO...`), Start mix (`RDEM...`), Share, Pin.
The lists are YouTube's own, from each card's menu (not made from the
artist's ID: the saved artist page shows they are not). Radar's artists
to try keep them from the cards they came from (`RADAR_VERSION` 5 makes
the next Radar at once, so they show). Tested on the owner's Windows
laptop: the unit tests (441, among them an artist's lists read from its
menu and a song's Start mix not taken for one, Radar's artists keeping
them, and the menu drawn with Shuffle play and Start mix before Share,
each asking for its own list, Shuffle play shuffled), and the demo off
the screen (its screen asleep: the pictures and clicks came from the
app itself, with a hook not committed): Library > Artists, a card's
menu, and Shuffle play starting a song of that artist with Shuffle lit.
Not yet tested: with the owner's account (YouTube's real lists), and
the Mac.

Then (8 November 2026, version 1.10.0), at the owner's word, while
GitHub had suspended their account (so nothing went to GitHub: it was
committed on the laptop only, and put in place of the installed copy by
hand; that copy was still 1.5.0, its updates from GitHub having
stopped, which is why the owner never saw 1.9.0's Pin): more of YouTube
Music, read on the owner's account in the built-in browser (only read:
nothing changed or played; one radio's `next` reply asked for to see
its chips). YouTube Music's own icons in place of Material Symbols, its
18 designs in menus, filled for the page showing and for shuffle and
repeat while on (the owner: "the symbols we use are completely
different"); emoji newer than egui's own emoji font drawn (a Home
shelf's "Diwali szn 🪔" showed boxes); a right-click on the playlists in
the menu on the left; an album's and playlist's header and ⋮ as YouTube
Music's (Share for every one, Start mix, Save to playlist, Go to artist,
Pin, Find in playlist), Pin on an artist's ⋮, the pinned badge on
cards; Up next's Save and a radio's chips (above). Tested on the owner's
Windows laptop: the unit tests (449, among them each new emoji drawn in
both looks' fonts and egui's own drawing the lamp as a box, the
header's menu and a radio's chips read from YouTube's shapes, the pinned
badge read, a chip tuning the radio with a late answer, an answer for a
replaced queue and a failure, the menu's playlists' right-click menu,
Up next's Save and chips, and an album's ⋮, Share and Find in playlist
in a window drawn in a test). Not yet tested: with the owner's account
(YouTube taking a chip's list and pins from a header, the badge on real
cards), and the Mac.

Then (8 November 2026, version 1.10.1), at the owner's word, still with
GitHub suspended (committed on the laptop only, installed by hand): fast
two-finger scrolls on Home stuck and went on again. Measured on the
owner's laptop with their account (a temporary probe, not committed,
played a touchpad's messages into the window off the screen; only Home
was loaded, nothing played): every frame took about 6 ms (the screen's
165 Hz), and three things stood out. The covers on screen waited behind
those scrolled past, six at a time, oldest first: at the end of a fast
scroll they came about a second late. They now download newest first
(above), and came at once. A fast scroll reached the end of Home's loaded
part before YouTube's next part arrived (0.3 to 0.4 s each) and stopped
there for 0.2 to 0.3 s; asking sooner would loosen a limit (Requests),
which the owner did not choose: it stays. And with a touchpad's sideways
messages between its up and down ones, the page stood still for 40 or
more frames in each flick: fastframe-scroll's axis lock decides each
frame on its own for wheel lines (every Windows touchpad sends lines) and
drops that frame's vertical scrolling when the frame held only a
sideways message. Left as it is, at the owner's word (the fix belongs in
fastframe-scroll, or in skipping its lock on Windows). Then, compared
side by side with music.youtube.com on the owner's account (the built-in
browser at 1280 by 820, its rules read from the live page): song and
video cards keep YouTube's play arrow (48, white, no disc) in the middle
of their cover without the pointer (`CardLook::play_centered`, YouTube's
`CONTENT_POSITION_CENTERED` and `DISPLAY_STYLE_PERSISTENT`; albums keep
their corner button under the pointer); a shelf that scrolls sideways has
its carousel's own 24 under it, and on Windows the 15 Chrome keeps for
its hidden scroll bar, under Home's chips too (`page::carousel_foot`,
`CHROME_SCROLL_BAR`; Premium unchanged): a shelf's cards ended 95 above
the next title there, 56 in YTFast; the menu's playlists say only who
made them (`sidebar::who_made`). Tested on the owner's Windows laptop:
the unit tests (451, among them covers newest first and the oldest
pushed out, a video's card read as centered and an album's not, and the
menu's words), the measurements above, and pictures of the installed
copy beside YouTube Music's page. Not yet tested: the Mac. Seen and left
for the owner to choose: YouTube Music's playlist rows now carry votes
(an up arrow, a count and a down arrow under the artist; rows 80 high),
which YTFast has not; YouTube Sans; colour emoji (egui draws one colour).

Then (8 November 2026, version 1.11.0), at the owner's word, still with
GitHub suspended: three looks from Better Lyrics' theme store, beside the
other three, for the owner to try and keep the ones they like: Apple Music
Refine, Glassy Blur and Darky, all by ankit008-mishra (above, and
`docs/look/better-lyrics-themes.md`). A Better Lyrics theme is CSS over
YouTube Music's page, so each is YouTube Music's look with what its CSS
changes; the CSS was read from the theme store's repository and measured
on music.youtube.com wearing it (the CSS added to the page in the
built-in browser, signed in, 1280 by 820). Apple Music Refine: the
playing song's cover behind every page (toned by the backend from the
cover, `Request::Backdrop`), a floating capsule for the top bar and a
floating pill for the player bar (the song in its middle part, the line
inside its foot), glass for the menu on the left (entries 24 high) and
for menus (words left, icons right) and the search suggestions, a thin
edge on pictures, the player page's tabs as icons and its cover's corners
32. Glassy Blur: chips of words only, the menu's entries set in with
corners 12, the song's colours behind the player page. Darky: Glassy
Blur's base, square outlined chips, Apple Music's menu ("Playlists" and +)
and player bar (the buttons over the time at the left, the song in a box
in the middle). All three set every word in Apple's SF Pro Display Bold,
as the themes do (downloaded at the owner's word from the copy the themes
load; Apple's, for the owner's use only). Tested on the owner's Windows
laptop: the unit tests (454, among them each look drawing every screen
with the pointer across it and asking for its background, the floating
bars' places as measured, a cover toned as the CSS filters it, and the
looks saved so older builds still read the settings), and the demo off
the screen: Home and the player page in each of the three. Not yet: the
three themes' own lyrics, their moving backgrounds, Glassy Blur's blue
links and playlist icons; the owner's account and the Mac untested.

Then (9 November 2026, version 1.12.0), at the owner's word, after
they found 1.11.0's three looks horrible: Glassy Blur done again, one to
one, the others to follow. Its `style.rics` is not plain CSS: its second
half is chengggit's Dynamic Background theme in Better Lyrics' rics
language, which 1.11.0 had measured by pasting the file into the page
as it was (the browser dropped that half). Compiled as Better Lyrics
compiles it (rics 0.3.22, in a browser tab of its own, no errors, 627
rules) and measured on music.youtube.com wearing it, signed in, with
Better Lyrics' own CSS and its lyrics' markup built by hand (nothing
played): Glassy Blur is Dynamic Background's look (the cover blurred
behind every page, clear bars, soft chips and buttons), so YTFast draws
it on that look's code (`theme::dynamic()` now holds for it too), with
SF Pro, the menu's entries set in with the theme's Explore, Library and
playlist icons, and a player page of its own (`views/glassy.rs`):
Better Lyrics' half-wide panel, the cover at most 55% of the window's
height (corners 16, a deep shadow), the theme's icon tabs, and the
lyrics as Apple Music shows them (SF Pro Bold 50, every line at 95%, the
line sung white with its words rising 3 points as they are sung, the
next ones at 20% blurred 2, 3.5, 5, 6.5, 8 then 9.5, those sung gone,
the line sung 37% of the way down); in full screen, the store picture's
layout (the cover low left with the song beside it, the lyrics in the
right 40%). Its background moves only on the player page, as the
theme's. Song cards in Dynamic Background and Glassy Blur show the
theme's small play button (40, 12 from the cover's corner, under the
pointer) where 1.10.1 had given every look YouTube Music's arrow in the
middle (the theme's "Big Persistent Play Button To Small"). The real
theme's places matched to the point at 1280 by 820
(the cover 408 at 296, 160; a line of three rows 228 high at 95%), and
the same made-up lyrics wrapped the same in both. Tested on the owner's
Windows laptop: the unit tests (460, among them each line's look, the
cover's place and full screen's places, every screen of the store looks
drawn, full screen included, and the song cards' play button in each
look), the demo off the screen (Home, the player page's tabs and lyrics,
and full screen's layout as a 1920 by 1230 screen, without the window
going full screen), and the installed build with the owner's account
off the screen (their queue paused, nothing played, their settings put
back after): Home and the player page with "ぽ", beside the real theme
on YouTube Music with the same song. Not yet: Apple Music Refine and
Darky done again the same way, full screen with the owner's account,
and the Mac.

Then (10 November 2026, version 1.13.0), at the owner's word, still
with GitHub suspended (committed on the laptop only, installed by hand):
Apple Music Refine done again as Glassy Blur was
(`docs/look/better-lyrics-themes.md`). Its sizes and places come from
the theme as it is now, measured on music.youtube.com wearing it
(signed in, in the built-in browser, at 1280 by 820 and 1920 by 1080,
nothing played). Its store pictures (an older version) give what its
CSS cannot show: the background vivid, darker and with more contrast,
moving on the player page (Dynamic Background's engine in its own
colours, `dynamic::Wash`), and clear glass on the menu and the player
bar, the background under them brighter (`dynamic::lift`). Its player
page is drawn by Glassy Blur's code (`views/glassy.rs`, each look's
`Style`): the cover centred under the Song and Video switch (408 at
296, 234 at 1280 by 820; 648 at 336, 260 at 1920 by 1080), corners 20
and a thin outline; the tabs ≡, ❞ and ∞ placed as the theme's characters
stand, over a line; the lyrics 58 on lines 449 wide (the panel less the
room Chrome keeps for its scroll bar on Windows), words rising only when
timed word by word, translations at 55%; full screen as its store
picture. Lyrics in both looks now break as Chrome breaks them: a space
at a line's end may pass the edge (`lyric_lines::layout_as_browser`;
egui counted it, so "learned the way" went to the next line). Glassy
Blur's cover starts where the measurements put it on larger windows too
(the page's space above again, and 32, under the switch's top). Darky
was not done again: its CSS must be measured on the page, YouTube Music
sends a browser without a window a robot check, and the other ways show
a browser on the owner's screen while they use the laptop. The demo
script now starts the demo without taking the keyboard
(`SW_SHOWMINNOACTIVE`: Windows' minimised start took it, which the owner
noticed) and says if the active window changed. Tested on the owner's
Windows laptop: the unit tests (466, among them each look's background
colours, Apple Music Refine's cover as measured at both sizes, Glassy
Blur's at both, each look's lyrics, the demo's twelve lines broken
where Chrome breaks them wearing the theme, and full screen's places),
and the demo off the screen: Apple Music Refine's player page (Up next,
Lyrics, Related, and full screen's layout inside the window, without
the window going full screen) and Glassy Blur's lyrics and full screen;
the cover where the real theme has it to the point, the Lyrics tab's
icon within 2 points of the real glyph. Not yet tested: with the owner's
account (real covers and lyrics), and the Mac.

Then (11 and 12 November 2026, version 1.13.1), at the owner's word,
still with GitHub suspended (committed on the laptop only, installed by
hand): the owner found the store looks warped and some ugly. Seen side by
side in the demo, two were: 1.13.0's Apple Music Refine was neon pink and
green over a pale cover (its background had been matched to its store
pictures, which show dark covers), and Darky is still its first version,
two designs side by side. Apple Music Refine keeps its shapes and takes
dark, calm colours whatever the cover (above, and
`docs/look/better-lyrics-themes.md`): no part of its background brighter
than 144 of 255, its menu and player bar dark glass as its top bar, and
its player page one surface from the window's top to its foot. Darky is
no longer offered in Settings (its code stays). The owner asked for
everything symmetric, pleasing and professionally done, and gave more
freedom to get there. And the demo script disturbed the owner twice more
while this was checked: 1.13.0's start without the keyboard had left the
demo's window on the screen, in front. Three causes, each found by
measuring: .NET's `MainWindowHandle` is the window library's unseen helper
window whenever the app's window is not in front, so the script moved
and sized the wrong window; a press through Windows' UI Automation brings
the window in front whatever its style; and eframe opens a window where
its file says even when told not to save its place. So the demo now opens
itself out of the way (`YTFAST_DEMO_AWAY`, above, "Where things can be
tested"), presses its own buttons (`--press`, `driver.rs`), and the
script closes it at once if its window is ever on a screen or in front.
Tested on the owner's Windows laptop: the unit tests (470, among them no
cover making a background loud, Darky not offered and read back as
YouTube Music's look, a name handed in pressing its button at the next
frame, presses kept until taken, and the demo's four kinds of cover), and
the demo out of the way, watched step by step (its window stayed left of
every screen at its size, never in front, and the owner's active window
stayed as it was through the start, five presses, F and Esc): Apple Music
Refine's Home and player page with dark, pastel, pale and bright covers,
Settings with its five looks, and all five looks' Home and player page.
Not yet tested: with the owner's account (real covers), and the Mac
(its window out of the way: `with_active` and `with_taskbar` are the
window library's, untried there).

Then (12 November 2026, version 1.13.2), at the owner's word, still with
GitHub suspended (committed on the laptop only, installed by hand): the
owner found 1.13.1's looks still horrible, Apple Music Refine the worst:
its top bar "so out of place with the dark black background", and "the
buttons on the side" so small. Seen on the owner's own window (its
picture taken with `PrintWindow`, nothing touched; 1707 by 1019,
maximised): the theme's dark capsule, at most 1400 wide, began in the
middle of the menu and lined up with nothing, the window's buttons
outside it, and the menu's entries were the theme's, 24 high. Apple Music
Refine keeps its background and its player page; the rest is now YTFast's
own (`docs/look/better-lyrics-themes.md`). No top capsule: the menu
button, the logo, back, forward and the account stand where YouTube Music
has them. YouTube Music's menu, at its sizes, on the look's glass. The
search box and the player bar are two pills of one clear glass on one
middle line, the middle of what is right of the menu, where the pages'
content stands too (centred with no room kept for a scroll bar,
`theme::centring_room`), with Settings, short messages (a glass pill
above the player bar) and the player page. The song's line is the pill's
own lower edge, clear of the buttons and of the artists' line. Pages
dissolve into the background at their foot and top instead of ending on a
line (`dynamic::fade`: the background's own pixels, under the player
page's veil too). An album's page has the one background (no blurred
cover of its own), and an artist's picture stands beside the menu, fading
out at its foot, shaded under the top bar so the search box and the
window's buttons read over a pale picture. The player page's other tabs
show at 40% (at the themes' 5% nothing said they were there; in Glassy
Blur too). In a small window the player bar keeps the song's name (the
time, then like and dislike, make room) and the lyrics shrink with their
panel (at 58, a window 960 wide showed one word a row). Tested on the
owner's Windows laptop: the unit tests (477, among them the two pills on
one middle line at five window widths with the menu open and closed, the
pages' content on that line and as wide as YouTube Music's, the menu and
the bar's buttons where YouTube Music's look has them at three window
sizes, the song's line on the pill's foot and clear of the buttons, like
and dislike making room in a small window, the fade leaving the plain
background as it is whatever it is made of, the veil at a point, and an
artist's picture leaving the page's top edge as it scrolls away), and the
demo out of the way (never on a screen or in front): at 1707 by 1019 with
dark covers, Home at its top and scrolled, Explore, Library, an album, a
playlist, an artist at its top and scrolled, Radar, Settings, the menu
closed, a short message, the player page's three tabs and full screen's
layout; Home, an album, an artist and the player page with pale, bright
and pastel covers; Home, an album and the player page at 1280 by 820,
and Home and the player page at 1150 by 720, 1000 by 700 and 960 by
600. Measured in the demo out of the way (release build, 1707 by 1019), beside 1.13.1 the same way: Home with a song playing 1.1% of one core (3.6%), paused 0.00% (0.00%), the player page's lyrics 15.2% (15.0%), and 140 to 145 MB private memory (139 to 142): the fades cost nothing that shows. Not yet tested: with the owner's account (real covers,
a real artist's picture), the search suggestions under the new search
box (typed into without the keyboard, the box took the words, but its
suggestions did not open), and the Mac.

Then (12 November 2026, version 1.14.0), at the owner's word before
sleeping ("take your own direction ... see if you can improve the themes
even more, and see if there's anything which needs work"), still with
GitHub suspended (committed on the laptop only, installed by hand).
Every screen of the five looks was looked at in the demo out of the way
at the owner's window (1707 by 1019): Home at its top and scrolled,
Explore, Library, an album, a playlist, an artist, Radar, a search,
Settings, the menu closed, a dialog, the player page's three tabs and
full screen's layout. The screen slept, so `PrintWindow` gave blank
pictures and UI Automation no names: the demo now saves its own picture
and its own list of names (`--shot`, `--names`, `driver.rs`; above,
"Where things can be tested"). Premium, Dynamic Background and YouTube
Music's own look needed no change of place; in Dynamic Background and
Glassy Blur the account's letter is on a darker disc (it was white on
nearly white). Put right in the two looks from Better Lyrics' store
(`docs/look/better-lyrics-themes.md`): Apple Music Refine's dialogs, sort
menu, account menu and small panels have a background (its panel colour
was clear, and their words lay on the page's); its Explore mood buttons
no longer show whole in their stripes' colours; its small window's
volume, repeat and shuffle open in a capsule; Related in both looks keeps
names whole (two columns of songs on the owner's window, where YouTube
Music's 216 wide columns cut nearly every name); a translation lights
with the line being sung (it was at 11% and 20% of white); Glassy Blur's
menu has its icons at one weight and its playlists in the menu's two
columns. And YTFast says in its log when other launches cannot reach it
(`instance::reachable`): twice a YTFast running held its slot while the
slot's file named a port nobody listened on, so `--quit` and a second
launch did nothing; the cause is not found. Tested on the owner's
Windows laptop: the unit tests (481, among them the demo's list of names
and picture written to the files asked for, the requests kept until
taken, Related's columns at five panel widths, the look's panels and
dialog frame, and a translation's share of white by how far its line has
lit), and the demo out of the way with its screen asleep: the screens
above in each look with dark covers, and in Apple Music Refine a dialog,
the account's menu, a playlist's sort menu, a header's menu, Save to
playlist, Explore, Related and Japanese lyrics with Translate on, a
dialog and Related with pale covers, a dialog with bright covers, and
the small window's capsule at 1000 by 700. Not seen: the bar for ticked
songs and a row being dragged (they need the pointer), the Library's
sort menu (its press did not open it), the search suggestions. Not yet
tested: with the owner's account, and the Mac.

Then (12 November 2026, version 1.14.1), the same night, still with
GitHub suspended (committed on the laptop only, installed by hand). What
shows only under the pointer had never been seen in the demo out of the
way (a mouse message posted to its window is taken as gone at once), nor
had the search box's suggestions, and faults sat there. The demo now has
a made-up pointer (`--pointer`, `driver.rs`: over a named part, at a
point, its buttons pressed, held and let go, its wheel turned), handed
to egui with a frame's input, so the real pointer and keyboard have no
part in it; it draws as the window in front does (egui counts nothing as
having the keyboard in a window that has not, which kept the suggestions
shut); its named parts are counted from the top down ("Name#2" was
whichever egui handed over second); and the search box has a name for
screen readers, "Search". Looked at with it, in each of the five looks
at 1707 by 1019 with dark covers: a song's row, a card, a chip, the
menu's entries, the player bar's buttons and volume, the top bar, the
search box and its suggestions, an album's row with its tick box and the
bar for ticked songs, an Up next row, a row carried, the player page's
tabs, the menus a right click opens on a row, a card and a playlist in
the menu, Explore's buttons, the Library's chips and sort menu, an
album's header and the entries of its menu, the account's menu,
Settings, a dialog, Up next's Save, a lyric line and the cover. Premium
and YouTube Music's own look needed nothing but the tooltips. Put right
in every look: a tooltip opens centred under its widget, and for the
player bar's buttons over them, 4 clear of the bar (`theme::tip`: egui
opened it under them, on the bar's lower edge and against the window's).
Put right in the three looks on glass (Dynamic Background, Glassy Blur,
Apple Music Refine): in the account's menu and the Library's sort menu,
the fill of the entry under the pointer is set in from the sides with
round corners (`theme::entry_fill`: from edge to edge, the last entry's
corners stood out past the menu's round ones). Put right in Apple Music
Refine (`docs/look/better-lyrics-themes.md`): an artist's small picture
is round again (the look's corners for small covers had made it a
square); the dark square with Play on a row's cover under the pointer
has the cover's round corners; the bar for ticked songs stands over the
player bar's pill, on the look's middle line (it stood in the window's
middle, 120 to the left); a row carried in Up next hides the row under
it; Up next's Autoplay switch and Related's last row can be scrolled
clear of where the page dissolves over the floating bar; a menu's entry
under the pointer is filled inside the menu's round corners; and the
line under the Library's tab is as wide as the content. And in a window
too small for the search box's whole hint, the box says "Search" (it
said "Search songs, ..."). Tested on the owner's Windows laptop: the
unit tests (490, among them the made-up pointer resting on a part by its
name, clicking with either button a frame after pressing, held and
moved, its wheel, and leaving; a name's second part counted from the
top; the demo drawing as the window in front; a tooltip's side and gap
for each look's player bar; an artist kept round, and a cover's corners
for what lies over it; the bar for ticked songs over the pill with the
menu open, closed and gone; the lists' foot; an entry's fill in each
look; the Library's line; the short hint), and the demo out of the way,
its screen asleep, with the made-up pointer: the parts above in each
look, and in Apple Music Refine again after each change (a list scrolled
to its end with the made-up wheel, a menu's first and last entries), the
menus again in Dynamic Background. Not seen under the pointer: the
playlist form, the credits and update windows, the equalizer's sliders,
the listener's numbers. Not yet tested: with the owner's account, and
the Mac (the made-up pointer is egui's own, the same there; `demo.ps1`
is Windows only).

The same morning, look tools only (no new version): the demo's list of
names begins with the frames it has drawn, and `demo.ps1 frames` counts
them over some seconds (`start -FullLog` puts everything in the demo's
log). Measured in the demo out of the way, its screen asleep (1.14.1's
release build, 1707 by 1019): with a song playing the window drew 4
frames a second in YouTube Music's look and 15 in Dynamic Background,
none paused, 29 on the lyrics page while words lit; 137 to 141 MB
private; paused, 0.00% of one core. The processor time for those same
frames swung between 0% and about 10% of one core in waves of some 20 s,
in 1.14.0 as in 1.14.1 and in every look, on the window's thread and one
without a name (the graphics driver's, by all that could be told): not
more frames, and nothing in the log. With the screen asleep each frame
seems to cost up to 25 ms there; not measured with the screen on.

Then (12 November 2026, afternoon), from the owner: "Why can't I open the
app? ... I get the loading symbol, and nothing loads." Nothing was wrong
with the program: the copy installed that morning had been started,
without its window, from the assistant's session in the Claude desktop
app, and its address for other launches went to that app's private
storage (above, "Where things can be tested"). The owner's click on the
taskbar found it running and could not reach it. Shown with the demo: a
hidden copy started from the session, then a start through a shortcut,
opened a second copy; with the private address file gone, the session
read the real one, of the copy the owner had started. This is also why,
on 11 and 12 November, a YTFast running "held its slot while the slot's
file named a port nobody listened on" (1.14.0, above): the session read
its own stale copy of that file. YTFast's log line for an unreachable
copy (`instance::reachable`) cannot see this, as the copy reads its own
address. No change to the app. Left to do, if the owner wants it: a
launch that gets no answer from the copy running says so, in place of
ending without a word. Found with it: the release signing key is only in
that private storage, never in the real `%APPDATA%\YTFast-release` (the
owner looked: no such folder), as every release was made from such a
session; its public half is the app's. The owner then put a copy in the
project folder (`YTFast-releases/`, the same file by its checksum), which
git ignores from then on with any file of the key's name (`.gitignore`;
tested: `git add` refuses it, and adding everything takes none of it). A
copy off the laptop is still theirs to make (docs/releasing.md, "The
signing key").

Then (13 November 2026, version 1.15.0), at the owner's word, still with
GitHub suspended (committed on the laptop only, installed by hand). The
owner asked for a review of the whole project and said of the looks:
"Usually, themes just change the CSS, but in mine, sometimes it changes
the layout, so I don't want that to happen." Measured first, in the demo
out of the way at the owner's window (1707 by 1019, dark covers, fourteen
screens, every named part of each look beside the same part in YouTube
Music's look): of Premium's parts 74 in 100 stood somewhere else or were
another size, of Apple Music Refine's 37, of Glassy Blur's 12, and of
Dynamic Background's 7 (its lyric lines, which are its own type); the
player page's cover was 735, 735, 560, 605 and 480 across in the five
looks. The code said why: about 187 checks of the look in 20 files, and
the player page and the player bar each written four times. Asked
whether Premium should stay the one exception (1.2.0 gave it YouTube
Music's layout, and the owner disliked it then), the owner chose: "Yes,
Premium too." So every look has one layout now, YouTube Music's (above,
"Five looks"; CLAUDE.md, "A look restyles; it never moves a part"), and
keeps its colours, what lies behind the window, its font, corners,
glass, edges and shadows, and its lyrics' own type. What went: Premium's
top bar (72 high, the search box in its middle), its menu ("YOUR
LIBRARY", a cover for each playlist), its floating player bar with the
buttons in its middle, its margins and card sizes, its album header
across the page, Settings on cards, and its player page (the song's name
under the cover, tabs as a capsule); Apple Music Refine's search box and
player bar as pills on one middle line, its content centred on that
line, its short message as a pill, and the page dissolving over the bar;
the store looks' own player page (their cover sizes, tabs as icons, a
full screen of their own, Related's wider columns), and Glassy Blur's
set-in menu entries with icons of its own (six icon files went); Dynamic
Background's and Glassy Blur's small play button on a song's card (every
look shows YouTube Music's arrow in the middle); the search suggestions
hanging 13 to 17 lower in the three looks on glass (their list still
stands clear of the box, as a panel of its own: only its frame differs,
`topbar::suggestions`); and Darky's own menu and player bar (it is still
not offered). The player page and the player bar are written once
(`views/now_playing.rs`, `views/player_bar.rs`); `views/glassy.rs` and
`views/dynamic.rs` keep only what is each look's. About 2,600 lines
fewer. The README shows the five looks as five bands of one Home
(`docs/images/looks.jpg`). Tested on the owner's Windows laptop: the
unit tests (478, among them one for each look, which draws eleven
screens at three window sizes and finds every named part where YouTube
Music's look has it, to a point; a menu's entries and the search
suggestions in the same places in every look, the second failing on the
code before; every look on YouTube Music's grid; a song's card the same
in every look; a row dragged in Up next in every look), and the demo out
of the way at 1707 by 1019: with dark covers, the same fourteen screens
in each look, measured again (outside the lyrics no part of Premium is
anywhere else, to the point; in the three looks with a font of their own
about 1 part in 6 stands up to 20 points along, or is a line taller,
where its words are wider, and one button 26 along, after a line of
words; nothing else differs),
and looked at, with the search suggestions (their rows in the same
places to the point in all five), the account's menu, a song's menu, a
short message, the playlist form, an album's row under the pointer, a
ticked song's bar and full screen's layout in each look; with pale,
bright and pastel covers, Home, an album and the player page's Up next
and Lyrics in the four looks with a background; and in a small window
(1000 by 700), Home, the strip of volume, repeat and shuffle, and the
player page in each look. Not yet tested: with the owner's account (real
covers), and the Mac. The move is one commit for all the looks (it was
promised to the owner as one commit a look, and they were told so): the
last commit with each look's own layout is `e93876c` (1.14.1). Left as
they are: a look's own font (Inter, SF Pro) sets words a little wider,
so a chip or a button sized by its words stands a few points along; the
store looks have one weight of SF Pro for every word.

The same review (five readers, one for each part of the code, each main
finding read again in the code; fmt, clippy and the 490 tests passed
before any change) found these. The first four were mended in 1.15.1
(below): an update
downloaded is installed only by "Restart to update", and a copy with
"Keep playing when closed" off (the owner's) throws it away as it closes
and downloads it again at the next start, so it never updates by itself
(`update.rs`); Shuffle as a mode shuffles only a long list's first batch
(`App::play_tracks`, `Event::MoreRows`); a held J or Shift+N asks for
the next song at the keyboard's repeat rate, one `player` request each;
a song started partway (the one left off, a switch to its video) waits
silent for ever when its download fails (`pending_jump`). Mended in
1.17.1 (below): Play Radar pressed before the first Radar comes replaced
whatever was started meanwhile, without asking (`station_wanted`); Play
after a failure started the song at 0:00. Not mended yet: LRCLIB's
search result is taken with no check
of its title, is preferred to YouTube's own plain words, and then judges
Musixmatch's, whose artist is never compared; the playlist form reads
the privacy from YouTube's English words, else Private; uninstalling
removes the whole install folder. Radar: every song comes from YouTube's
own radios (Deezer only votes), the station plays only songs never
heard, its leanings end with each station, and nothing measures how its
picks do. Two questions wait for the owner: whether Radar's station may
play songs they know between the new ones, and why GitHub suspended the
account.

Then (14 November 2026, version 1.15.1), at the owner's word ("Yes, fix
1 to 4"), still with GitHub suspended (committed on the laptop only,
installed by hand): the first four defects of the review above, each
with tests that fail on the code before. One: a version downloaded goes
in as YTFast quits (above, Updates), not only by "Restart to update";
the next start says once that YTFast was updated, and what the start has
to say now waits for the signed-in page (said as YTFast started, a
notice was gone before the sign-in was read: a Mac's "YTFast was
updated" too). Two: with shuffle on, the rest of a long list goes in
among the songs to come (above, Long lists). Three: a key held down acts
once for a press, but for jumping in the song and the volume
(`pressed_now`, `App::youtube_keys`; CLAUDE.md): a held J moved on a
song thirty times a second, each one a request to YouTube, and so did K
backwards. Found with it and mended the same way: a held "+" liked and
unliked the song in turn and a held "_" disliked one song after another
(each dislike moves on to the next), every one a change to the account;
and "_", which a keyboard types with Shift and "-", turned the volume
down too. Four: a song started partway whose download fails is told
failed (above, Playing); found with it: such a song sent to its start
while it waited (Previous) stayed silent, and paused and played again
it was heard from its start. Tested on the owner's Windows laptop: the
unit tests (492, among them a version handed over as YTFast ends only
when it is ready, three tries for a version and the next start's words,
the Mac helper told to leave YTFast closed, an update's folder given up
after a day, the rest of Liked Music among the songs to come with
shuffle on and at the end without, the next song staying next with no
other asked for, a held J, K, "+" and "_" acting once and a held arrow
going on, the dislike key leaving the volume alone, and in the sound
thread a song started partway told failed when its download fails, one
sent to its start sounding, one paused and played again still waiting,
and a jump that can never be made let go); the sound thread's test with
the sound device at volume 0 (a song told finished 0.040 s after its end
was heard, the next 0.085 s after: as before); and the updater rehearsed
twice with `tools/update/rehearse.ps1` (above, "Where things can be
tested"), a debug build's demo at 1.15.1 out of the way and a test
version 1.15.99 on the laptop's own feed, as a portable copy: found,
downloaded and checked in 5 s, handed over as the demo quit (the quit
waited 1.3 s, until the helper watched), the new program in place and
heard from 0.7 s later ("Updated to 1.15.99"), the program in the folder
the new one, nothing of it still running, no window shown, and the next
start running 1.15.99 and saying that it was updated. And the release
build's demo out of the way: the update window's words, each press of J
moving on one song, and quitting with a made-up update ready (it has no
helper to wait for). Not yet tested: an installed copy, which is what
the owner has (it updates by the next release's installer, run
silently by the same helper: only a real release can show it, and
GitHub gives none now); the Mac (its helper's new word is compiled and
its reading tested, no more); a real download that fails under a song
started partway.

Then (14 November 2026, version 1.15.2), at the owner's word ("Yes,
build it"), still with GitHub suspended (committed on the laptop only):
a YTFast that never quits gets its updates too (above, Updates). The
owner's copy is one: it starts with the computer, without its window
(seen that morning: Windows up at 09:06, YTFast 1.15.1 running hidden
from 09:09, by the Run list's `--hidden`), and on a day its window is
never opened and closed it never quits. Such a copy hands a version that
is ready to the helper once it has rested ten minutes with no window and
no song sounding, ends, and comes back without a window. "Restart to
update" now starts the demo again as the demo (it started the real
YTFast in a demo's place, which no rehearsal could risk). Tested on the
owner's Windows laptop: the unit tests (494, among them a YTFast without
a window asking once after its rest, with the words that bring it back
so, never with a window open or wanted, a song sounding or being got
ready, or nothing ready, a paused song resting, the rest starting over,
YTFast ending once the helper watches, the wait between two looks ending
when the version may go in, and the Mac helper's three last words); and
the updater rehearsed four ways with `tools/update/rehearse.ps1`, debug
builds at 1.15.2 and a test version 1.15.99, as a portable copy, no
window on a screen at any time: without a window (found, downloaded and
checked, handed over after its rest, the helper watching 1.4 s later and
the new version up 1.0 s after that, started with `--demo --hidden`,
running again without a window, its log saying that it was updated);
with its three tries used (nothing handed over, resting or quitting, the
old program kept, the log saying why); as it quit (as in 1.15.1); and by
"Restart to update" (started with `--demo`, its window open again out of
the way). Not yet tested: an installed copy, which is what the owner has
(only a real release can show it); a Mac (its helper's `open -g` is the
login item's, never tried); a media key pressed in the second YTFast is
away; a paused song played again by a media key after such an update
(it is kept as the song YTFast was left on).

Then (14 November 2026, version 1.15.3), at the owner's word before a
day away ("making the loading screen a little bit nicer because it looks
pretty ugly right now"; a screen of its own for a computer that has
Firefox, another for a Mac), still with GitHub suspended (committed on
the laptop only): the sign-in screen done again (above, "Before the app
shows"). Until now every start showed the whole sign-in form for a
moment, greyed out, with a spinner in it: five browsers, four of them
marked "does not work on Windows". Now a start shows the logo, the name,
a line with a light moving along it, and what is being done. A first
start on Windows with Firefox on the computer signs in by itself. The
card, when it shows (Firefox not there, or not signed in to YouTube
Music, or after Sign out), is three steps with what is done ticked, and
buttons that get Firefox or open YouTube Music in it. A Mac's card shows
the browsers found on it as tiles, the rest behind "Other browsers". A
failure stands in a box of its own in the card, its words in the text's
colour beside a red edge (it was a red paragraph). Sign out is
remembered, so the next start does not sign in again by itself. For
pictures, the demo can stay on this screen in any state and start in any
look (`YTFAST_DEMO_SIGNIN`, `YTFAST_DEMO_LOOK`). Tested on the owner's
Windows laptop: the unit tests (499, among them a browser found by its
folder on Windows and on a Mac, a first start signing in alone only
where Firefox alone can be read and is there, and never after Sign out,
a sign-out remembered until the next sign-in and read back from saved
settings, the cards' buttons in a window drawn in a test, and the
screen's seven states at three window sizes standing in the same places
in every look, inside the window), and the demo out of the way: each of
the six states in each of the five looks at 1280 by 820, and the two
failures and the loading screen at 960 by 600 (a card taller than the
window scrolls, its buttons in sight). Then, with the owner's leave for
the day they were away, the installed copy was started with their
account as a click starts it (through Explorer; pictures of its window
every 0.2 s, kept on the laptop): the loading screen from the window's
first frame until the sign-in was read (1.1 s to 6.5 s after the click),
then Home at 8.2 s, the queue where it was, the log clean. Found with
it: a YTFast that quits while its window is minimised saves the
minimised window's place and size (158 by 26 at -32000), so the owner's
maximised window was forgotten; put back by hand that time, not mended
yet. Not yet tested: a first start for real (the owner's copy remembers
Firefox), a computer without Firefox, Sign out with the owner's account,
and a Mac (where its browsers are looked for was read from their
documents, never tried).

Then (14 November 2026, version 1.16.0), at the owner's word as they
left for the day, still with GitHub suspended (committed on the laptop
only): motion. The owner had asked for the looks to be done again from
open-source themes. The themes for YouTube Music's page that carry an
open licence (Catppuccin's four, Dracula's, Not Too Orange) only colour
it, and of those the owner said: "very monotonous. There's no cool UI
animation ... some themes can change a couple of components, maybe like
the current playing bar ... Stuff which is brilliant and unique". So the
looks of colours alone were stopped (what was made of them is kept
outside the code, in `target\night\skins-wip`, and is not shipped), and
YTFast moves instead (above, Motion): in every look but YouTube Music's
own the play button turns into pause, buttons answer the pointer and a
press, a like pops, a card's cover lifts, the menu's fill glides, a page
fades in, and the player page's cover travels from the player bar's
small one. To judge motion, the demo out of the way takes films of
itself (`--film`; above, "Where things can be tested"). Found on the
way: in the looks' layout tests Home was only a spinner (a window
already on Home asks for nothing by going there) and the menu had no
playlists; both are loaded there now as a sign-in loads them, and every
look still stands where YouTube Music's does. Tested on the owner's
Windows laptop: the unit tests (507, among them a spring coming to rest
where it is wanted, one long frame giving the same place as many short
ones, a spring asking for frames only while it moves, the cover's flight
from the bar to its place, a film's frames a sixtieth of a second apart
on the demo's own clock whatever the real time, and, in every look, the
window asking for no more frames a second and a half after the pointer
was on a card, the player page opened and closed, and another page was
asked for); films of the demo out of the way in Apple Music Refine
(pause turning into play in 0.15 s, the menu's fill gliding from Home to
Library in 0.25 s, a card's cover lifting and coming back, the player
page opening and closing with its cover in flight); and every screen of
the five looks pictured at rest before and after: 110 pictures, 105 the same to the pixel, the other 5 differing only by a text cursor's blink (a box 2 wide, in the search box and in the playlist form's field). Not yet tested: by the owner's eye and hand (a film shows the
frames, not how it feels under a real pointer), what it costs in the
owner's own window with their account, and the Mac.

Then (14 November 2026, version 1.17.0), the same day and at the same
word of the owner's ("some themes can change a couple of components,
maybe like the current playing bar, which would be more like Apple's
bottom task bar, which has some animation. When you click on it, it
expands into a full-sized task bar"), still with GitHub suspended
(committed on the laptop only): the dock (above, "The dock"), in Premium,
Dynamic Background, Apple Music Refine and Glassy Blur, on unless
Settings' new "Floating player bar" is turned off. And three more things
move where the look moves: the player page's cover is a little smaller
while the song is paused and comes back to its size on a spring as it
plays; what a tab of the player page shows comes in when the tab is
chosen; the song's line grows to the pointer. The rule that a look never
moves a part has this one exception now, written where the rule is
(CLAUDE.md), with tests of its own; the looks' layout tests run with the
dock off. What the wide dock holds at its right is told by the window's
width alone (the time and the three buttons from 1280 wide with the menu
open, the buttons without the time below that, the "..." button in the
narrowest): told by the time's own width, the buttons came and went as
its digits changed. The "..." button's volume, repeat and shuffle open
in a capsule over the dock's end; in the dock's first build they opened
in the dock, as in the bar across the window's foot, and lay over half
of play and all of next (seen in a picture at 1000 wide, before any
commit). Tested on the owner's Windows laptop: the unit tests (514,
among them the dock's places: on the content's middle line, inside the
bar's strip, play on its middle at every size between wide and small;
its making room after 72 scrolled down in one go and returning after 24
back up; what its right end holds at seven window widths; in a window
drawn in a test in each of its four looks, everything the bar holds
inside the page's margins, then only the cover, the three buttons and
the arrow once the page is scrolled, play where it was, wide again with
the pointer near, and the bar where YouTube Music's is with the switch
off and in YouTube Music's own look; in a window 1000 wide in each of
the four, volume with its slider, repeat and shuffle opened over the
dock, play and next where they were, the capsule left open by a click on
shuffle and closed by its button; and where the tooltip of something in
such a capsule opens); and the demo out of the way: pictures of the dock
wide, small and under the open player page in its four looks at 1280 by
820 with dark covers, in Apple Music Refine at the owner's window (1707
by 1019) with pastel covers, and in Apple Music Refine and Dynamic
Background with pale covers; in Apple Music Refine with the menu closed
to icons (wide and making room), in full screen's layout and in the
video mode; in windows 1100, 1000 and 960 wide (the capsule over the
dock open in each of the four looks at 1000 and 960, a tooltip over it);
films of it making room as the page is scrolled (0.3 s, play not
moving), growing back under the pointer, the player page opening from it
with the cover in flight, the cover growing as a paused song plays, and
a tab's content coming in; frames counted in Apple Music Refine with a
song paused (3 in 10 s, as in YouTube Music's own look: the count's own)
and playing (4.8 a second; 4 before). Not yet tested: by the owner's eye
and hand, with the owner's account (real covers, long names), and the
Mac.

Then (14 November 2026, version 1.17.1), the same day, still with GitHub
suspended (committed on the laptop only): three mends, each with a test
that fails on the code before. One: a YTFast that quit or was closed
while its window was minimised opened small the next time, its own size
and that it was maximised forgotten (seen that day on the owner's copy:
the maximised window saved as 158 by 26 at -32000; noted first on 8
October). eframe saves a minimised window's place and size as Windows
gives them, just before it asks the app to save: the app now keeps in
their place what the window had before it was minimised
(`App::keep_window`, `store::minimised`). Updates go in as YTFast quits
since 1.15.1, and a listener who minimises YTFast and shuts the computer
down quits it so: this mattered each day. Two, from the review of 13
November: Play after a failure started the song at 0:00. A song that
cannot go on (its download broke off, the network away) now waits where
it stopped; the player bar shows that place with the song's length,
Play gets the song ready again and starts it there, a jump before Play
moves where it starts, and that place is what is kept for the next run
(`App::stopped_at`, `App::waits_for_play`). Three, from the same review:
Radar's button, pressed before a Radar is made, played the station when
the Radar arrived whatever had been started meanwhile (a Radar takes
some seconds to make). The station now plays only when the queue is the
one it was at the press, with no more songs lined up by hand; else a
short message says that Radar is ready (`App::station_still_wanted`).
Tested on the owner's Windows laptop: the unit tests (518, among them
a window's saved text told minimised or not in eframe's own words, as
written on that laptop; the saved window kept through saves of a
minimised one, a moved window's new place taken, and none kept by a run
that knows only a minimised one; a song stopped 2:10 in shown there,
started there by Play, again after it failed once more before playing,
from another place after a jump, and kept for the next run there; and
the station leaving alone a song started while Radar was made, and
songs lined up meanwhile, and playing when nothing changed); and the
window's mend for real, with the demo on the screen for some seconds at a
time (the owner away, with their leave; the demo keeps its window in
`demo-window.ron`): closed from the taskbar while minimised, and asked
to quit while minimised, the build before saved the window as 158 by 26
at -32000 each time, and its next start opened 1280 by 820 in the
screen's corner; this build left the saved window as it was each time,
and opened there. The same with a maximised window, as the owner keeps
theirs: the build before forgot that it was maximised and opened 1280
by 820; this build opened maximised again, after a close and after a
quit while minimised. And on the owner's installed copy, with their
leave: 1.17.0, minimised for 20 minutes and asked to quit, saved 158 by
26 at -32000 (the script that installs put the window back); 1.17.1,
the same way, left the saved window as it was, and opened maximised.
(Minimised for 40 s with nothing playing, the build
before saved nothing: eframe saves only as frames are drawn, and as the
window closes. The installed 1.15.3, minimised for two hours and then
asked to quit, left its saved window as it was; why it did not save as
the demo did is not known.) Not yet tested: a window minimised and the
computer shut down; a real download that breaks off part way; a real Radar made while
a song is started; the Mac (a minimised window keeps its place there).

Then (14 November 2026, version 1.17.2), the same day, still with GitHub
suspended (committed on the laptop only): two more things, found while
every screen of 1.17.1 was looked at with the dock on. One, from the
review of 13 November (a reader's finding, checked in the code that
day): Home was loaded once in a run and never again, and the owner's
copy now runs for days (it starts with the computer, without its
window). Home is loaded again when it is opened anew half an hour or
more after it loaded (above, Home; one request, in the list of limits).
Two: the bar for ticked songs stood in the window's middle, 114 left of
the dock's middle at 1280 wide; it stands on the dock's middle line now
(`dock::middle`), with the menu open and closed, and in the window's
middle as before with the dock off and in YouTube Music's look. Tested
on the owner's Windows laptop: the unit tests (520, among them Home
asked for again once when opened from another page after half an hour,
what it showed kept until the answer, not while it is newer, not on the
way back, not by itself, and not again at once after an answer that
failed; and the bar for ticked songs over the dock's play button in each
of the four looks with the menu open and closed, in the window's middle
with the switch off and in YouTube Music's look); and the demo out of
the way: every screen of the five looks pictured with 1.17.1 (22 screens
each, dark covers) and looked at with the dock on, YouTube Music's own
look compared with 1.16.0's pictures pixel by pixel (22 pictures: the
same, but for the song's line a few pixels longer or shorter, as the
song was paused a moment earlier or later, a text cursor's blink, and
Settings' new switch), and the bar for ticked songs pictured over the
dock in the four looks, the menu open and closed. Not yet tested: Home
loaded again for real, with the owner's account (the demo's Home is the
same each time); and the Mac.

Then (15 November 2026, version 1.18.0), at the owner's word, still with
GitHub suspended (committed on the laptop only). Back from their day
away, the owner saw the dock in two moving pictures and a sheet of its
four looks, and to "Is the floating player bar what you meant?" answered
"Yes, keep it". They had asked for "a couple of components", so a second
was proposed, and they said "Yes, build it": the dock's queue panel
(above, "The dock"). A queue button on the dock, before the arrow, opens
Up next in a panel that rises out of the dock's end, without the player
page; it is the player page's own list, so it does all that Up next
does. To make room for the button without losing the time at 1280 wide,
the time and the volume's slider share one place in the dock. Tested on
the owner's Windows laptop: the unit tests (522, among them the queue
button 8 before the arrow at every size of the dock; the panel's place
at four window sizes, the whole 420 by 560 at the owner's; what the
dock's right end holds at ten window widths, with room for the "..."
button, the queue's and the arrow in the narrowest; and, in a window
drawn in a test in each of the dock's four looks, the button opening the
panel with the queue's songs, Save and the Autoplay switch inside the
window, over the dock's end and under the top bar, play where it was, a
song clicked in it playing and leaving it open, a press on the dock
leaving it open, Escape, its button, a press elsewhere and the player
page each closing it, and no button and nothing to open with the dock
off and in YouTube Music's own look; the window asking for no more
frames after the panel opened and after it closed, in every look); and
the demo out of the way: the panel open, the pointer on one of its rows,
and the volume's slider in the time's place, in each of the four looks
at 1280 by 820 with dark covers; in Apple Music Refine at the owner's
window (1707 by 1019), at 960 by 600 (the "..." button, the queue's and
the arrow) and with the menu closed; in Premium at 1000 by 700; in
Dynamic Background with pale covers; and films of the panel rising
(0.25 s, from behind the dock) and going, and of the slider taking the
time's place. Installed the same night, at the owner's word ("Quit and
install"), with nothing shown on the screen: the copy that ran without a
window was asked to quit (it ended 0.4 s later), the new program was put
in its place, and it was started again as the computer starts it
(`--hidden`, through Explorer); its log's first line names 1.18.0, and
the queue kept for the next run and the saved window are as they were.
Not yet tested: by the owner's eye and hand; a row dragged in the
panel, a row's menu and Save opened from it (they are the player page's
own, tested there); with the owner's account (a long queue, a radio's
chips); and the Mac.

Then (18 November 2026, version 1.18.1), at the owner's word, still with
GitHub suspended (committed on the laptop only): the floating player bar
went. After three days with 1.18.0 the owner wrote: "Well, you have
horribly misunderstood what I said. Just go back to the old player bar.
I hate this floating player bar. Just revert to the original one just
before this." So the dock, its queue panel, Settings' "Floating player
bar" and the queue button's icon are gone, and in every look the player
bar is 1.16.0's again, in its code too (`player_bar.rs`; with it the bar
for ticked songs in the window's middle, the tooltips over the bar, the
closed menu's strip and Settings as in 1.16.0). The song's line growing
under the pointer, which came with the dock, went with it. Kept: the
mends of 1.17.1 and 1.17.2 (the window's size, Play after a failure,
Radar's button, Home loaded again), the motion of 1.16.0, and the two of
1.17.0 on the player page (its cover a little smaller while the song is
paused, a tab's content coming in). Settings saved by 1.17.0 to 1.18.0
are read as before, the switch skipped. Tested on the owner's Windows
laptop: the unit tests (514, among them the looks' layout tests, which
hold the player bar in every look again, the bar for ticked songs in the
window's middle in every look with the menu open and closed, and
settings saved with the switch read with the rest kept); and the demo
out of the way: 1.16.0's tour of 110 pictures (22 screens in each look)
taken again and compared pixel by pixel. The player bar and every page
are as in 1.16.0, but for the time (the song was paused a second later),
a text cursor's blink, and the player page's cover, drawn smaller while
paused in the four looks that move. Installed the same evening, at the
owner's word ("Install it"): YTFast was not running, so the new program
was put in place and left closed for the owner to open; it says it is
1.18.1, the saved settings were not touched (they still hold the old
switch, which 1.18.1 skips), and 1.18.0 is kept in `target\backup`. Not
yet tested: by the owner's eye, and the Mac.

Then (4 December 2026, version 1.18.2), at the owner's word, on the
Mac: YTFast's home on GitHub moved to `likheetshetty/YTFast`. The owner
copied the repository there while `Likheet` stayed suspended (its appeal
not yet answered), and their Mac's YTFast 1.9.1 could not update: it
looks only at `Likheet/YTFast`, which GitHub hides while that account is
suspended (its log: "could not look: The update server answered 404").
The new repository had the code and the tags but no releases, and
nothing after 1.9.1 had ever been released. Updates, the download page,
the installer's links, the user agents and the documents now name
`likheetshetty/YTFast` (`update::REPOSITORY`); the Mac's bundle ID
(`io.github.likheet.ytfast`) and the installer's `AppId` stay, so
installed copies keep their settings, the Mac's Full Disk Access, and
are updated in place. Every copy of 1.18.1 or older still looks at the
old repository, so each must be installed by hand once (the Mac's 1.9.1,
the Windows laptop's 1.18.1). So that this never happens again, 1.18.2
looks at both repositories each time and takes the newest version
either has (`update::REPOSITORIES`, `update::newest`): one GitHub hides
(404) is left out while the other answers, so the releases can move
back to `Likheet` once its appeal is answered, or stay, and no copy from
1.18.2 on must be installed by hand again. Every release must be signed
with the same key wherever it is: a new key would leave every copy
behind. Tested on the Mac: fmt, clippy and the unit tests (among them
the newest of two answers wherever it is, the first repository's when
both have the same version, a hidden repository not failing the look,
and the download page following the first repository); and
`--update-dry-run` against GitHub, which asked both and found nothing,
as neither has a published release yet. Not yet tested: an update found
on either repository (it needs the 1.18.2 release).

The same day, at the owner's word: GitHub signs and publishes the
releases, so the Mac releases too (`.github/workflows/release.yml`,
docs/releasing.md, "Releasing from GitHub"). The owner put the update
signing key, the same key as before, into the repository's secret
`YTFAST_UPDATE_SIGNING_KEY` from their own copy (it never passed through
a chat). The workflow, run by hand on `main` once the version's draft is
waiting and CI has passed on the commit, takes that CI run's apps, stops
if the secret is not the key the app checks with, packs and signs them
with `ytfast-release`, publishes the draft, and then runs the release's
Windows program's `--update-dry-run`. And 1.18.2 was installed on the
owner's Mac with `packaging/macos/install.sh` (1.9.1 asked to quit first,
left closed after for the owner to open). Tested on the Mac: the
workflow's file read as YAML, and its key check and key file (readable
by its owner only) with a throwaway key. Its first runs, 1.18.2's,
found three things, each mended: a draft's tag does not exist yet, so
`gh release view` cannot find it (it is found and filled in through the
API by its ID, every change naming the tag: one without it left the
draft "untagged-..."); GitHub lets no workflow's token make a tag on a
commit that adds a workflow (the releaser pushes the tag, the workflow
checks it); and the Windows check's portable marker must hold
`ytfast-portable-v1` (the check is its own workflow now, `Check
release`, run after publishing or by hand). The workflow can also
release an earlier commit on `main` whose CI passed (`-f commit=`), so
a change to a document or a workflow after the version's commit needs
no new CI run. 1.18.2 was released so, on 0d28b93: signed with the
secret (the key check passed), published as the latest release, and
checked as an update would with `--update-dry-run`, on GitHub's Windows
machine ("signature, checksum and --version all good") and from the
installed 1.18.2 on the owner's Mac (the app's signature too), each
finding it on `likheetshetty/YTFast` with `Likheet/YTFast` hidden. Not
yet tested: a copy updating itself to a release after 1.18.2.

Then (4 December 2026, version 1.18.3), at the owner's word ("if I
spam the shuffle button, it shuffles to the same song"): an artist
page's Shuffle started the same song at every press. YouTube's button
names a song to start with (chosen as the page loaded) beside the
artist's shuffle list (`RDAO...`), and YTFast played that song first.
Now the button asks for the list and shuffles it here, as the artist's
card's Shuffle play already did (`Action::QueuePlaylist`,
`QueueMode::Shuffle`): one request, as before. An album's and a
playlist's Shuffle, and the player bar's, were random already. Tested
on the Mac: fmt, clippy and the unit tests, among them
`an_artist_pages_shuffle_starts_somewhere_new_each_press` (an artist's
page drawn in a test, Shuffle pressed six times: the list asked for
each time, never YouTube's one song first, and not the same first song
every time; it fails on the code before). Not yet tested: with the
owner's account, and the demo by eye.

Then (5 December 2026, version 1.18.4), at the owner's word ("It takes
so long for a song to play after clicking the Shuffle button. Needs to
be instant"): 1.18.3 made an artist's Shuffle wait for the artist's
whole list before it even looked for the first song. Asked signed out
from the Mac (no account), that list came in one request of 0.67 s for
Hatsune Miku's 49 songs, and up to five more follow for a longer one.
Now Shuffle starts one of the page's songs at once, chosen at random
before the press and found ahead while the pointer rests on the button,
as Play's first song and a song's row are (`page::shuffle_pick`; a new
one after each press, never the one just started, `shuffle_pressed`).
On an artist's page YouTube's shuffle of all their songs follows it, by
the Up next asked as any song's is (`next` with that song and the
`RDAO...` list): asked so twice signed out, YouTube put the song asked
for first and the other 49 in a new order each time. An album's or a
playlist's Shuffle puts the song found ahead first and the rest in a
random order (`Action::Shuffle`'s `first`). The artist's ⋮ Shuffle
play does as the button does; a card's Shuffle play (a right-click on
an artist's, an album's or a playlist's card) still waits for the list,
as it has no song to start with. Tested on the Mac: fmt, clippy and the
unit tests, among them `an_artist_pages_shuffle_starts_a_new_song_at_once`
and `a_playlists_shuffle_starts_the_song_found_ahead` (a page drawn in a
test: the pointer resting on Shuffle finds a song ahead, the press
starts that song with no list asked for, YouTube's shuffle asked after
it on an artist's page, every song of a playlist queued after it, and
each press another song than the one before; both fail on 1.18.3's
buttons, where resting found nothing). Not yet tested: with the owner's
account (how long a press takes, by ear), and the demo by eye.

Then (15 December 2026, documents only, no new version), at the owner's
word ("Add MIT license"): YTFast has a licence. The repository had none,
so nobody else was allowed to use its code. YTFast's own code and
documents are MIT now (`LICENSE`, Copyright (c) 2026 Likheet Shetty; the
README's "Licence"). The licence does not cover what is not the owner's:
YouTube Music's icons and trademarks (Google's, under no open licence),
and the libraries, fonts and other icons, which keep their own licences
(THIRD-PARTY-NOTICES.txt). Nothing of the app changed, so there is no
release and nothing to test.

Then (18 December 2026, version 1.18.5), at the owner's word ("Why is
each song taking like 5 seconds to start playing? It used to be less
than a second"): the fast way had stopped, and yt-dlp found every song.
The installed copy's log said only "the fast way could not get ready:
the solver stopped: The pipe has been ended". Run by hand, the solver's
program stopped as Deno read it: "Dynamic require of "meriyah" is not
supported". yt-dlp's scripts had changed shape with yt-dlp 2026.12.06,
which YTFast downloaded on 8 December: the core script asks for its
library with `require` now, and is a module whose `default` is the
function. YTFast joined the two scripts the older way, so the program
could not start, the fast way rested 15 minutes at a time, and each song
took yt-dlp's seconds. Now the program joins them as yt-dlp's own does
and takes both shapes (above, "Songs are found the fast way"), and a
solver that stops says why in the log, in Deno's own first line (its
words went nowhere before, so this went unseen for ten days). Tested on
the owner's Windows laptop: the unit tests (523), the solver's with
the laptop's own Deno 2.9.7 and yt-dlp 2026.12.12's scripts (the program
answering, a player loaded and solved, stand-ins of both shapes loading,
and a program that cannot start saying "Missing library: meriyah"; the
first fails on the code before); and by hand, with no account: YouTube's
public player code of that day (`1ba5f3ca`, 3.2 MB) prepared by the new
program in 3.5 s, and an `n` and a `sig` puzzle solved with it. Not yet
tested: songs started in YTFast with the owner's account, and the Mac.
The owner's installed copy was 1.18.1, which looks for updates only in
the old repository: it needs this release's installer once.

Then (21 December 2026, version 1.18.6), at the owner's word, after
a design review of the five looks from the demo's pictures ("Yes, fix
those"): two faults of the two looks from Better Lyrics' store. They set
every word in SF Pro Display Bold, the one face the themes load, so a
song's artists weighed as much as its name and nothing stood out: bold
words keep SF Pro, regular and medium ones are Inter's, on Roboto's
lines as in Dynamic Background (`theme::sf_pro`). And before the first
lyric line was sung they blurred every line 9.5, a block of shapes that
looked broken: the first line is now the next one, sharp, and the lines
after it blur as after a line sung (`glassy::line_look`; Style's
`waiting` went). Tested on the owner's Windows laptop: the unit tests
(524; the two new ones fail on the code before), clippy and fmt, and
both looks' screens in the demo out of the way at 1280 by 820 beside
1.18.1's pictures (the words lighter, the lyrics readable, no part
moved; Inter is a little wider, so a long card subtitle can take a
second line). Not yet tested: with the owner's account, and the Mac.

Tested earlier, in a cloud session: unit tests (cookie handling, request
signature, page config, reading real saved replies, play reports, yt-dlp
output, checksums, unpacking, decoding and exact seeking of YouTube's
audio layout, playing a song still arriving, the queue, account changes'
requests, lyrics), the solver with Deno and yt-dlp's real EJS scripts on a
stand-in player, helper download and verification on Linux, and reading a
fake Firefox sign-in through yt-dlp. Memory, measured in demo mode on a
virtual screen before the look changed: the release build about 157 MB,
of which about 70 MB is the software renderer (libLLVM, libgallium) that
a real graphics card replaces; the solver about 70 MB with a player
loaded (a synthetic 2 MB player; the real one is untested). Measure both
on the laptops.
