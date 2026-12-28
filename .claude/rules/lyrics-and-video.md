---
paths:
  - "crates/ytfast-core/src/{lyrics,lrclib,musixmatch,translate,hear,video}.rs"
  - "crates/ytfast/src/lyrics.rs"
  - "crates/ytfast/src/views/{lyric_lines,now_playing,video,glassy,stage}.rs"
  - "crates/ytfast/src/views/stage/**"
---

# Lyrics and the video mode

- **The lyrics stage** (`views/stage.rs`, from 1.26.0, the owner's wish after
  a film of two other apps, Verci and Lumn: our own designs, none of theirs):
  the whole window, in full screen, for the words of the song. V, or the
  round button on the Lyrics tab; Esc leaves. Eight styles: Places, Record,
  Moving words, One page, Posters, Living cover and Stars are made of the song
  (below) and show its name until its first words; Messages is a chat, in the
  song's colour. Big words are gone (from 1.28.0, the owner's word:
  "I don't think they're needed"); a saved choice of them is Moving words
  (`Style::Titles`, a serde alias).
  Where each word stands follows from the song's moment alone, never from
  what was drawn before. Its light round the window follows the bass
  (`ytfast_core::beat`): measured on each sample as it is given to the
  device, before the volume, and read for the moment heard
  (`Player::sound`), or it would run 0.2 s ahead. Only Stars and Messages have
  it, and it is quiet: a faint rim, no frame ("more low key", the owner, 28
  December 2026). It rises quickly and falls
  slowly, so it never flashes. 30 pictures a second while the song sounds
  (about 10% of one core in the demo, whatever the style), none while it
  rests.
- **What a song's stage is made of** (`views/stage/song.rs`): only what is
  the same each time it plays. Its cover's colours choose the time of day
  (`Palette::hour`: night, dusk, a burning evening, or a pale morning, the
  one light stage, its words dark); its words, the title counted three
  times, one of six places and what is in the air (`names_of`, `names_in`,
  in several languages: whole words in Latin letters, so a season is no sea);
  how fast they come, the skyline (`Song::pace`); its ID the rest (`seed`).
  A song whose words name no place has one by its ID. Its genre is not used:
  it is known only when Musixmatch names it, so the stage would change from
  one day to the next. Nothing uses `rand` or the date. Each word sung leaves
  something lit in a place (`Song::marks`, at most 260), and the sun crosses
  it once: a song without words fills evenly.
- **The styles after other apps' ideas** (from 1.28.0; the owner: "get
  inspiration from those"): Record, Moving words and One page came of looking
  at Folia, Lyricly, Spicy Lyrics, Beautiful Lyrics and others. Ideas only:
  Folia, Spicy Lyrics and Apple Music-like Lyrics are AGPL and Better Lyrics
  GPL, so never open their code to write ours, nor copy a drawing.
  Everything in them is chosen by the song's seed and the line's number, so a
  line looks the same each time and no two alike: `stars::Figure` (the best of 56 made by
  chance: words clear of each other and of the lines, and always in the
  window), `page::Page` (each line as long as the page so far, so its numbers
  grow geometrically: `f64`, and turned not too often, or it makes one
  giddy).
- **A song's letters** (from 1.28.0; the owner: "Use more fun fonts?"): each
  song has one of sixteen fonts (`theme::Letters`, all OFL from Google Fonts,
  two of them Japanese) in every style but Messages' bubbles. `song::letters` takes a
  few by its light and its pace, and the song's seed picks one, always the
  same. A song with more than a word or two in a script they lack has the
  plain ones throughout: no line in two hands. A new font needs every accent
  (`the_stages_letters_can_write_their_songs`), a place in `song::letters`, its
  size beside the others (`Letters::size`, `row`) and its notice in
  THIRD-PARTY-NOTICES.txt. A font whose letters lie over each other to join
  (`Letters::joined`: Pacifico) is never drawn see-through while a word waits
  (`verse::waiting`): each join would be a darker spot. The rest of the app keeps its fonts.
- **Moving words are small posters made of parts** (`titles.rs`, from 1.29.0;
  the owner on jizura.net: "this is kinda what I wanted but in a small pack as
  speed and size and low ram usage is all we stand for"). A phrase chooses how
  its words lie (`Lay`, 12), come (`Enter`, 10), are dressed (`Dress`, 7), what
  is drawn about them (`Draw`, 8), its ground (4 from the cover) and how that
  takes the last one's place (`wipe`, 5), all by what it says, so a chorus
  comes back as itself. Add a part, never a scene of its own: the parts
  multiply. All its letters are one mesh (`Sheet`), as quads of the font's
  picture: lay out every word before asking that picture's size (`words`), or
  letters are wrong as it grows. A new `Lay` must keep every word in the window
  (`every_word_lies_in_the_window`). No letter is
  cut or broken on purpose: one dress sliced them across until 1.30.1, and the
  owner took it for a fault ("Why are these cut in half").
- **Messages is a chat of many kinds of message** (`chat.rs`, from 1.29.0; the
  owner, with a film: "I don't want so much movement but I want more
  personality like this"). Bubbles, a picture of the song's place (`place.rs`,
  small), voice messages in long rests, notes gone over with a marker, shouts
  cut out and taped down, typing dots, hearts. A word lands (small, over, at
  rest) and some do what they say (`Act`, by lists of words); then it rests.
  What moves is the word sung, never the whole. Vowels are drawn out, and
  strong words told, only where the words' times are the singer's own
  (`Lyrics::timed_words`). The plan is made once (`Chat::new`); a frame looks
  only at the messages on screen.
- **Messages' emoji** (`stage/emoji.rs`, from 1.30.0; the owner: "maybe add
  emojis or something in between randomly instead of the text? like say the
  goat emoji instead of goat?"). In a bubble a word that names one of 110
  things may be sent as its emoji: by the song's seed, one a message (a word
  said twice alike both times), the rarer the more the song says it, and never
  within two messages of another or of a note, a picture or a voice message
  ("Don't overdo the emojis... there's decent gap, so it doesn't feel like
  repeated").
  In colour, from one picture (`assets/emoji.webp`, 240 KB, Noto Emoji); only
  those a song uses go to the graphics card. Only words that mean the thing:
  "call" is seldom a phone.
- Ideas for both came of Stanza and JIZURA (both MIT, named in
  THIRD-PARTY-NOTICES.txt) and the owner's films. No code of theirs is here;
  should some come, credit it there.
- **Large letters are let go of with their style and their song**
  (`App::raw_input_hook`, from 1.29.0). egui keeps every letter it ever drew
  in one picture, twice (memory and graphics card), which only grows: 305 MB
  after a round of the styles, and more with every song. It begins anew when
  its greatest width changes, so that changes by 16 pixels then (eframe says
  the width with the first frame only: it is kept in `App::widest`). Measure
  memory after a round of the styles (`footprint`), not in one alone.
- **A star is a sparkle** (`Brush::sparkle`: four sharp points, its sides
  drawn in; `Brush::rays`), never a glowing ball with lines through it: "urs
  look like a plus with a circle" (the owner, 28 December 2026, with a film
  of the stars they like). Its rays flash as its word comes, a fine ring opens
  while it is sung (words keep clear of it: `stars::RING`), and a spark draws
  the line to it.
- **Easy to get wrong on the stage** (from 1.28.0). egui's `clamp` on a
  place panics where rounding leaves it no room: keep a thing in the window
  with `ink::within`. The view of One page goes on from wherever it is
  (`Page::seen`), or it jumps at each line. The arrows for the styles never
  move, and a button that only some styles have comes after them, or a second
  press lands on it. Test words that are strange (no ink, no spaces, forty
  letters) at many window heights: 600 and 1440 alone hid a crash.
- The stage's scenes are meshes, as a shader needs `unsafe` with glow
  (`ink::Brush`: one mesh a layer, its shapes from one small texture). What
  does not move is made once a song and size (`place::Ground`,
  `cover::Print`). Nothing of a place may reach the words' part of the sky
  (`place::WORDS`), and the words must read on every cover
  (`ink::contrast`): tests hold both. Letters are kept at 208 pixels at most
  (160 for scripts of many letters) and drawn larger from there
  (`verse::kept`), one set for all the styles (`verse::shared`). egui keeps
  them all in one picture, in memory and on the graphics card, which doubles
  when it is full: a set for each style, or 272 pixels, took 330 MB and more
  once a few styles had been seen.

- **The stage's letters are let go of by their picture's width**
  (`App::raw_input_hook`, `letters_side`): 16 narrower and back with each
  style and song, so egui begins its picture anew. The width it starts from
  is taken once a window (`App::widest`), never from a later frame's input:
  behind another window eframe draws nothing and hands each frame's input on
  to the next, this hook's answer in it. Read again there, it lost 16 each
  time, and coming back after a minute ended YTFast (1.29.0 and 1.30.0).
- **Lyrics are put in time by listening to the song** (`ytfast_core::hear`,
  from 1.30.0; the owner: "It's still sometimes a bit too quick or too slow",
  "it needs to be perfect as ppl might sing along"). Every source's times are
  tapped by people: of 40 well-known songs half the words stood over 0.2 s
  from the singer, early as a rule, some songs' 0.4 s throughout (Lemon,
  Sunflower). YTFast's clock was right; the times were not. So once a song has
  downloaded and its lyrics are here (`backend::hear`, whichever comes second),
  it is decoded and heard through once (0.35 s of one core for a whole song,
  some 10 MB for that moment): a network of 67 KB (`ear.bin`) says of each
  hundredth of a second whether a word or a line begins and about which sound
  is sung, all of the times are moved together to where they fit best, then
  each word is laid where its own letters are heard, near its time
  (`Heard::fit`). The lyrics show at once with the times they came with, and
  take the new ones when they come (`Event::LyricsHeard`): seconds after a
  click, before the start for the next song. Nothing waits for it and nothing
  is asked of anyone. Rules: the sound is held weakly meanwhile, or a skipped
  song would go on downloading; one song at a time; only a song's own sound,
  never its video's; `Lyrics::heard` says it was done, and the stage lays its
  scenes out again by it. How it was made, and what it gains, is in
  `tools/ear/README.md`: measure there before changing a number of `Fit`. A
  Bluetooth device's own delay is what macOS and Windows say it is.
- Lyrics: timed word by word when anyone has them so (Musixmatch's, else
  LRCLIB's), else by the line (YouTube Music's, else LRCLIB's), else YouTube
  Music's plain ones (`lyrics::choose`, given what `backend::find_lyrics`
  asked all three for at once; LRCLIB is waited for only when Musixmatch's
  words are not there, or cannot be checked against YouTube's, and at most
  4 s when there is something to show).
  Musixmatch is asked through musixmatch-inofficial, as its Android app
  asks; its song must be YouTube's length (4 s either way) and version, and
  its words the same as YouTube's or LRCLIB's (`lyrics::same_words`, by
  pairs of neighbouring words, however each breaks its lines: under the
  English title "Idol" it holds YOASOBI's English version of アイドル, the
  same length). LRCLIB (lrclib.net, `lrclib.rs`) holds a song many times
  over, timed by different people: one search by title and artist (which
  LRCLIB compares itself) brings up to 20 records, and the timing most of
  them agree on is taken (`lrclib::by_agreement`), not the one nearest in
  length, which was more than half a second off for one song in seven. A
  record can hold two timings: its LRC text, by the line, and a "Lyricsfile"
  with each word's time (72 of 100 well-known songs, December 2026), which
  is taken only within half a second of the best lines known. Its words are
  0.20 s from another person's on average, the estimate below 0.45 s (28
  songs). Lyrics timed by the line get their words' times estimated, by
  syllables at the song's own pace, the last word held two syllables
  longer (`lyrics::estimate_words`; tuned against JamendoLyrics, 79 songs
  whose words people timed: words start 0.335 s from the singing on
  average, and text alone cannot do much better: letters, commas and
  repeated lines were tried in December 2026 and gained nothing sure), so every
  timed song lights word by word: each word lit from its left as it is
  sung, by the colours of its letters (`views/lyric_lines.rs`, in each
  look). The window is drawn 30 times a second only while the lyrics
  change (a word lighting, the lines gliding, fading or blurring:
  `WORD_FRAME`, `lyric_lines::ease`, each asked when meant with
  `theme::repaint_in`), else when the next word or line starts
  (`Lyrics::next_change`). A line lights 0.2 s before it is sung, and the
  one before it stays lit until its last word is over (`Lyrics::sung_now`):
  two lines can be lit at once. The 25 a second meant before ran at about 42
  by egui's timing, and the glides and fades at the screen's 60; each
  drawn frame costs the processor a few ms whatever it shows. The
  line being sung stays a third of the way down, gliding to each new
  place as a spring settles (`lyric_lines::Follower`); scrolled by hand,
  the lyrics stop following for 4 s, and a line clicked glides into place
  from where they were, never first back to the line that was sung. The
  playing song's lyrics are asked for when the player page opens
  (whatever its tab), and with Lyrics showing, the next song's too, so
  they show as it starts. Translate (a switch in Settings; the owner
  wanted no chip over the lyrics) shows each line in English and, for
  another script, in Latin
  letters: people's translation and rōmaji from Musixmatch when they fit
  the lines (`translate::lay_over`), else Google Translate's free address
  (`translate.rs`; over HTTP/1.1, as it answers HTTP/2 from apps with 429).
- The video mode, YouTube Music's Song and Video switch at the top of the
  player page's picture, always at the same height whatever is shown
  (`now_playing::places`, and `video_places` in Dynamic Background): while
  it says Video,
  the queue's songs play as their
  music videos, sound and picture. Next, Previous, a song ending and Up
  next keep it; a song started anywhere else (a page, search, Related)
  plays as a song and turns it off (`App::play_tracks`). Switched while
  paused, the other version waits at the same moment, paused
  (`Playback::start_paused`, `Command::Play { paused }`). A song's video
  is itself for a video (one that has no song, or with "Songs instead of
  music videos" off), else its pair from Up next
  (`TrackMore::counterpart`) or from its details (`SongDetails::video`);
  one not known yet waits for its details before it starts
  (`App::song_video`), and the next song is got ready ahead as its
  video. A song without a video has Video greyed out (the mode stays on
  for the songs after it). Each pair comes with YouTube's map of where
  the song's music is in the video (`segmentMap`, read as `Segment`s:
  Despacito's video starts its song 21 s in; some videos have a scene
  of their own between two stretches), so switching partway plays the
  other version from the same music (`App::moment_in`,
  `Command::Play { from }`), and the lyrics, timed to the song, follow
  the video by the same map (`App::lyrics_clock`; none lit in the
  video's own intro; in a scene of its own later on, and after the song,
  they wait where the song stopped). The picture is YouTube's H.264 (Baseline or Main)
  up to 720 lines (`read::best_video`): YouTube Music's web player, whose
  requests the fast way makes, is offered no AV1, and VP9 only in WebM.
  It is found with the sound the fast way (`direct::Found::video`, so the
  video mode needs the fast way), downloaded to a temporary file
  (`SongData::new_on_disk`) and decoded on a thread of its own by
  rusty_h264, a pure-Rust decoder (`video.rs`), a few pictures ahead of
  the music's clock (`Status::clock`); B-frames decode before the
  pictures they show between, so each picture takes its place by time.
  The window is drawn again only when the next picture is due and the
  music plays; with the player page closed the decoding rests
  (`App::video_drawn`). Decoding 720p H.264 and turning it into colours
  (by tables, in memory kept from picture to picture) took about 30% of
  one core at 25 pictures a second on the owner's Windows laptop (a Ryzen
  7 5800H), and about 55 MB; redrawing the window, about 20% more. The
  graphics card's own decoder would take most of that off the processor,
  but reaching it (Media Foundation, VideoToolbox, or a shader for the
  colours) needs `unsafe` code, which the workspace forbids.
- **Lyrics are checked against each other** (`lyrics::choose`; add a test
  there for a new rule). YouTube's words are always the song's: another
  source's are taken only when they are the same words, whoever's times
  they have. Musixmatch can hold another version under the same name
  (YOASOBI's アイドル sung in English, as "Idol", the same length); one by
  an artist of another name shows only when another source has its words
  too. Its times a second or more off the song's own lines (YouTube's, or
  LRCLIB's when four agree) are another cut's, and are moved to them.
  Musixmatch's list of translations is empty for some songs that have
  them (Lemon): ask anyway (`Song::may_have`). Its rōmaji is a
  "translation" into `rj`.
- **Google Translate's free address answers HTTP/2 with 429** (too many
  requests) when an app asks; it answers HTTP/1.1. Its client is its own
  (`translate::client`, made the first time lyrics are translated); never
  hand it the shared download client.
- **The video mode keeps to the queue.** Only `App::play_tracks` turns it
  off (every new queue passes through it); Next, Previous, a song ending
  and Up next keep it. `Playback::version` is the ID asked for and
  `App::version_of` the one wanted: a `Prepared` for the other version
  (the switch moved meanwhile) starts the right one instead
  (`App::prepared`). A moment moves between a song and its video only by
  YouTube's map (`App::moment_in`, `App::lyrics_clock`), never as the
  same second. The video's thread decodes only while the player page
  draws it (`App::video_drawn`), and the window is asked to draw again
  only while the music runs.
