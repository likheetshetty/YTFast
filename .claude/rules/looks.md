---
paths:
  - "crates/ytfast/src/{theme,motion,dynamic,better_lyrics}.rs"
  - "crates/ytfast/src/views/**"
  - "docs/look/**"
---

# Looks (themes), motion, fonts and icons

## How it works

- Settings offers eight looks (`Theme::OFFERED`): YouTube Music (the
  default), and seven from Better Lyrics' theme store: Apple Music Refine,
  Glassy Blur, Better-YTM, Dynamic Background (the one the owner wears),
  Darky, Spotifont and Lucid. `docs/look/better-lyrics-themes.md` says what
  each one is, and what Settings > Appearance > Browse themes adds. Premium
  is not offered any more: its code and `docs/look/premium.md` stay, and
  saved settings that name it wear YouTube Music's look. Each frame draws in
  the chosen look (`theme::set`); `PALETTE` follows it.
- **Each look copies its own original, layout included** (from 1.19.0; the
  owner's choice, noted on 21 December 2026). So the bars, the menu, the player
  page and full screen
  can have other sizes and places in another look: `theme::top_bar_height`,
  `player_bar_height`, `guide_width`, `page_foot`, `now_playing::places`,
  `glassy::full_screen_places`. YouTube Music's own look stays the
  one-to-one copy of YouTube Music. **Apple Music Refine is the exception**
  (from 1.20.0): YTFast's own design after Apple Music's desktop app, as
  the owner found the theme's copy "horrible". No capsule at the top, no
  floating player bar, one glass, a calm background, corners that grow with
  the part (`docs/look/better-lyrics-themes.md`, "Apple Music Refine").
  Never bring the theme's shapes back into it.
- Motion (`motion.rs`, from 1.16.0, at the owner's word of 14 November
  2026: the looks were "very monotonous", with "no cool UI animation").
  In every look but YouTube Music's own, which stays the copy of YouTube
  Music (`motion::on`), what the listener does is answered by movement.
  The play button turns into pause: one icon shrinks and fades as the
  other grows. A button's disc comes in under the pointer, and the button
  gives a little while it is held down (`theme::lit`, `theme::held`: round
  buttons, pills, chips, the player bar's). A like's thumb pops. A card's
  cover lifts toward the pointer and gives under a
  press. The menu's fill for the page showing glides from entry to entry
  (`sidebar::paint_glide`). A page fades in when it is gone to. The player
  page fades in as it rises. Its cover is a little smaller while the song
  is paused and comes back to its size on a spring as it plays, and what a
  tab shows comes in when the tab is chosen. A spring
  (`motion::spring`) is solved, not stepped: where it is after any time
  comes from a damped spring's formula, so a long frame gives the same
  place as many short ones. It asks for a frame only while it moves, so
  an idle window still draws nothing. All of it is paint: no part's place
  or size changes while something moves.
- The interface font is Roboto, YouTube Music's own (Roboto Bold stands
  in for YouTube Sans, which may not be shipped), with Inter behind it for
  any letter Roboto lacks. Emoji are Google's Noto Emoji 3.002 (one
  colour, as egui draws every emoji; emoji up to Unicode 15, such as 🪔),
  behind them and ahead of egui's own older emoji font, which drew newer
  emoji as empty boxes (`theme::noto_emoji`). The computer's fonts for
  other scripts (Chinese, Japanese, Korean, Arabic, the Indian
  scripts...; about 60 MB on Windows) are read only once some text on
  screen needs one (`theme::ScriptFonts`).
- The icons are YouTube Music's own (its web page's, from
  fonts.gstatic.com, named after YouTube's icon for each place),
  copied for the owner's use: they are Google's and come under no open
  licence, unlike the rest. Drawn at 24, and in YouTube's own 18 design
  at 18 and under where it has one (menus: `Icon::small`, chosen in
  `theme::paint_icon`). As on YouTube Music, the menu on the left fills
  the icon of the page showing, shuffle and repeat fill while on, and a
  pinned list's badge is the filled pin. Radar's two icons are YTFast's
  own, drawn to YouTube's measures (22 of 24 across, lines 2, round ends).
  Compared with YouTube Music's page file by file on 23 December 2026: none
  was out of date.

## Easy to get wrong

- **Show the owner a still picture before a part moves or changes size**,
  in the look they wear and at their window's size (1707 by 1019). A yes to
  a film was not enough: they said yes to films of a floating player bar,
  and after three days of use "I hate this floating player bar" (18
  November 2026). 1.19.0 was compared with the originals at 1280 by 820
  only, and drew Dynamic Background's cover at 400 where it was 735; they
  asked for it, and for music videos, bigger the same day.
- **Nothing dark comes with the pointer** (the owner's word, 23 December
  2026: "an ugly dark shadow which makes everything look horrible"). Only
  YouTube Music's own look darkens a cover under the pointer
  (`theme::darkens_covers`). In every other, Play and ⋮ over a cover, and
  the mark on a song's row, are white on a small see-through black disc
  (`widgets::on_disc`, 60%), which can be read on any cover; no shadow, no
  gradient, no black square, and tooltips have none of egui's own shadow.
  Never white discs with dark marks: 1.20.0 had them for a day ("looks
  horrible").
  `the_pointer_brings_nothing_dark` (`app.rs`) looks at what is drawn.
- **What each look keeps of its own.** Dynamic Background: the playing
  song's colours behind everything (`dynamic.rs`), glass, Inter on
  Roboto's line heights (`theme::on_robotos_lines`: without them each
  line of text is a point taller), its own corners and player page
  (`views/dynamic.rs`), and Better Lyrics' large blurred lyrics
  (`docs/look/dynamic-background.md`). Glassy Blur: Dynamic Background's
  look (its CSS carries that theme, so `theme::dynamic()` holds for it too;
  a check of `theme::glassy()` made after `theme::dynamic()` reaches Darky
  only), SF Pro and Apple Music's lyrics (`views/glassy.rs`, `Style`).
  Apple Music Refine: the playing song's cover behind every page, dark and
  calm whatever the cover (`dynamic::APPLE_REFINE_WASH`), its one glass
  (`better_lyrics.rs`), SF Pro, and lyrics sized to their panel; both
  looks' lyrics break lines as Chrome does
  (`lyric_lines::layout_as_browser`).
  Better-YTM, Spotifont and Lucid share one player page
  (`theme::catalog_player`).
- **Compile a theme's `style.rics` before you read it.** It may use Better
  Lyrics' rics language (variables,
  `@if`, nesting): compile it as Better Lyrics does (rics, its version in
  Better Lyrics' `package-lock.json`) before reading a colour or a corner
  from it, never paste it raw (`docs/look/better-lyrics-themes.md`). A
  look's window can be clear, so dark words on white use `PALETTE.ink`,
  never `PALETTE.window`. A clear colour hides nothing: never paint
  `PALETTE.window` to cover part of a shape (Explore's mood buttons
  showed whole in their stripe's colour in Apple Music Refine: cut the
  shape to its part with a clip instead), and whatever lies over a page
  (a dialog, a menu, a bar) needs a fill that can be seen in every look
  (until 1.14.0 Apple Music Refine's panel colour was clear, and its
  dialogs' words lay on the page's): look at a dialog and a menu in each
  look after changing either. Tests that draw in a look call `theme::set`
  themselves (it is per thread).
- **Motion is paint, and it ends.** What moves (`motion.rs`) is drawn
  larger, elsewhere or fainter for a few tenths of a second; the widget
  keeps its place and size. Ask for motion with
  `motion::spring` (or `toward`, `rect`), which
  asks for a frame only until it rests: never a `request_repaint` of your
  own for it. YouTube Music's own look takes none of it (`motion::on`).
  Look at motion in a film (`tools/look/demo.ps1 film`), never in one
  picture. After a new animation
  `motion_ends_and_an_idle_window_draws_nothing` (`app.rs`) must pass: it
  moves the pointer over a card, opens and closes the player page and
  changes page in every look, and fails if the window still asks for
  frames a second and a half on. `theme::repaint_in` is
  `#[track_caller]`, so `ctx.repaint_causes()` names whoever asked for a
  frame (the test prints it).
- **Apple Music Refine's corners for small covers are for covers.**
  `widgets::drawn_radius` gives a picture the corners it is drawn with
  (8 for a row's cover, 6 for one to 40 wide, an artist's round picture
  left round): whatever is drawn over a picture, or in its place before
  it arrives, takes them too, or its corners stand out past the cover's.
- **A look's background is checked with four kinds of cover.** Dark,
  pastel, pale and bright (`YTFAST_DEMO_COVERS`): a rule that suits one
  can be ugly with another, as 1.13.0's Apple Music Refine was (matched
  to its store pictures' dark covers, neon with a pale one).
  `no_cover_makes_a_background_loud` (`dynamic.rs`) keeps its backgrounds
  dark.
- **The icons are YouTube Music's own.** Draw them with
  `theme::paint_icon`, which takes YouTube's 18 design at 18 and under
  (`Icon::small`). A new one: take YouTube's file for that place (read
  the page's `yt-icon`: `https://fonts.gstatic.com/s/i/` and then
  `youtube_outline_experimental/<name>/v<N>/<size>px.svg`, `youtube_fill_`
  for a filled one; the page's main script lists every name, version and
  size), its 18 design too when a menu draws it, and add it to
  `Icon` (and to `small`). They are Google's, not open: for the owner's
  use only (THIRD-PARTY-NOTICES.txt says so).
- **egui's `has_glyph` cannot see emoji.** It counts a character as
  missing when it comes from the face that also draws its box "◻",
  which is Noto Emoji: check what is drawn by its picture, as
  `newer_emoji_are_drawn` (`theme.rs`) does.
- **Fonts for other scripts load when needed.** `theme::ScriptFonts` adds
  the computer's fonts for Chinese, Arabic, the Indian scripts and so on
  (about 60 MB) only once some text needs them. Text that reaches the
  screen from somewhere new must pass through `ScriptFonts::want_for`
  (see `words` in `app.rs`), or it may show as empty boxes.
