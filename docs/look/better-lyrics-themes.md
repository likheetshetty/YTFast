# Better Lyrics themes

## Browse themes

Open Settings → Appearance → Browse themes. Search by name or creator.
The [Better Lyrics catalog](https://github.com/better-lyrics/themes) is an
offline snapshot in `crates/ytfast/assets/better-lyrics.json` with 32 entries.
Each Source link opens the creator's repository. No browser scripts, remote
fonts or shaders run inside the app.

- Seven native themes change the layout.
- The 21 partial styles apply only the details listed on each row. Their
  effect depends on the underlying layout. Cadence uses its dark palette.
  Material 3 and Spotlight dim inactive lyrics to 20%.
- Expressive, Impatient, ModernPlayer and P3R BL Theme have source links
  only. Their distinctive effects need more native work.

The selected style ID is saved separately from a pasted import. Only one
set of overrides is active at a time. The catalog does not update itself.

Song rows, cards and the player bar use YouTube Music's explicit rating
for the E badge. A song started from a card retains its rating even when
the card has no menu. YTFast does not scan lyrics.

### Better-YTM, Spotifont and Lucid

These were the highest ranked partial entries at the time of the port.
The [extension ranking](https://github.com/better-lyrics/better-lyrics/blob/master/src/options/editor/features/themes.ts)
weights adjusted ratings at 55% and logarithmic installs at 45% using
[store statistics](https://themes.betterlyrics.org/api/stats). The preview
does not request these stats. Previously saved partial selections for
these IDs open the corresponding native layout.

Compared the compiled styles in signed-out Chrome at 1280 × 820 with the
Windows demo. Browser controls, account data, song artwork and the native
window frame differ. From 960 points wide, the song sits on the left,
playback controls in the middle and volume on the right. Smaller windows
use the compact controls. The extension's scripts were absent. Lyric effects
are native approximations of theme CSS, with the bundled fonts. Spotifont
uses Roboto in place of the remote Spotify Mix font. Better-YTM keeps the
Windows title and search controls above the cover. Native tabs keep Up
next, Lyrics and Related. The desktop shaders and browser animation
timelines are not imported.

## Reference appearances

Settings offers YouTube Music and seven native Better Lyrics layouts.
Choosing any of these turns off overrides and keeps the local import saved.
Older Premium settings fall back to YouTube Music.

| Appearance | Source | Layout |
|---|---|---|
| YouTube Music | [Web player](https://music.youtube.com/) | Near-black canvas, 64-point top bar, 240-point expanded guide, full-width bottom bar and text tabs |
| Apple Music Refine | [ankit008-mishra](https://github.com/better-lyrics/themes/tree/master/themes/apple-music-v3) | YTFast's own design since 1.20.0, after Apple Music's desktop app (below); before, the theme's dark floating capsules, icon tabs and 58-point lyrics |
| Glassy Blur | [ankit008-mishra](https://github.com/better-lyrics/themes/tree/master/themes/glassy-blur) | Translucent navigation, inset entries, top-aligned cover capped at 55% of window height, icon tabs and 50-point lyrics |
| Dynamic Background | [chengggit](https://github.com/better-lyrics/themes/tree/master/themes/dynamic-background) | Artwork wash, 40-point search field, text tabs and rounded cover |
| Darky | [ankit008-mishra](https://github.com/better-lyrics/themes/tree/master/themes/darky) | Dark navigation, 56-point top bar, 64-point player and floating icon tabs |
| Better-YTM | [WolftheE](https://github.com/WolftheE/better-ytm) | White selected navigation, central transport, 400-point cover, 42.5-point lyrics, 58% resting scale and a letter wave |
| Spotifont | [mukeenanyafiq](https://github.com/mukeenanyafiq/spotifont-theme) | 85% cover width, 32.5-point lyrics, 2-second word motion, past lines fading after 300 ms and 60% full-screen panel |
| Lucid | [drago-oo](https://github.com/drago-oo/lucid-theme) | Rounded glass, cover hover zoom, 800 ms lyric glide, 30/50-point lyrics, progressive blur and 55% full-screen panel |

The native layouts draw their own approximations of browser blur, colour
filters and text shaping. The Windows window controls need room on the
right of the top capsule. YTFast keeps its app mark, native navigation,
Radar and its own Settings page. The original theme keeps word timing
and translation where available.

## Chrome comparison on Windows

The 1280 × 820 reference used Chrome at 150% scaling and the Windows demo
at the same size. The smaller window was 960 × 650. For each route, capture
YouTube Music first, then inject Better Lyrics' base CSS and the original
theme compiled with `rics` 0.3.22. Set `blyrics-stylized` on the app and
`--blyrics-background-img` from the current track when present. Wait for
fonts and layout to settle. Compare bounding rectangles in CSS pixels with
the demo's logical coordinates from `tools/look/demo.ps1 list`.

| Area | Current reference at 1280 × 820 |
|---|---|
| Home | The first song starts at y=244, or 236 in Glassy Blur. The first card on a five-card shelf is 146.4 wide, or 148.8 in Glassy Blur. |
| Explore | Desktop tiles are 110 high with a 26 icon above a 20 label and corners of 16. Three or four destinations fit on one row. |
| Apple Music Refine (the theme; YTFast left it in 1.20.0) | Expanded navigation rows are 24 high. The search field is 44 high. The bottom capsule spans 92% of the whole window up to 1200. Its left edge is 51.2 and its bottom edge is 800. |
| Glassy Blur | The search field is 40 high. Video uses a 37% side panel and a 28 gap. Audio uses a 50% panel and a 56 gap. |
| Both store menus | Entries are 240 × 34 with icons at the right. Corners are 16 with four points above and below the entries. |
| Full-screen lyrics | Refine starts at x=512 with a 400 cover. Glassy Blur starts at x=581.6 with a 451 cover. YTFast keeps the title under the art, the mode switch and playback controls. |
| YouTube Music lyrics | 14 regular with a 19.6 line height. Timed words still highlight. |

The comparison included Home, collapsed navigation, hover, song menu,
Explore, Moods & genres, album, artist, playlist, suggestions, results,
Up next, Lyrics, Related, video, full screen and a small window. For demo
search without taking focus use the pointer steps `over Search`, `click`,
`text mara`, then `enter`. The demo tool accepts `key -Key F` for full screen.

Chrome was signed out. The browser used compiled styles without extension
scripts. The two store lyrics panels used sample lead vocals in Better
Lyrics markup. The demo uses fictional tracks, so cover colours, content,
queue controls and line timing differ. The native player keeps three tabs
and its Song and Video switch. YouTube Music's own full screen fills the
window with art while YTFast keeps the side panel available. Account-only
pages, extension animation timing and Mac rendering remain unverified.
The historical measurements below predate this pass.

## Import a theme

Choose a base in **Settings → Appearance**, then **Import theme**. Drop a
local UTF-8 `.rics` or `.css` file into Settings or paste its contents
into the field. Review the recognized properties and choose **Apply style**.
Try [Moonrise](moonrise.css) on YouTube Music to see all seven properties.

One imported style is saved locally. Choosing a base disables it.
**Use imported style** turns it off and back on. Applying a different
import replaces it. Cancel or a failed import leaves the last one intact.
The original stylesheet and its path are never saved in app settings.

The importer reads declarations up to 512 KiB. It handles simple variable
references, opaque hex, RGB and approximate numeric Display P3 colours,
plus white and black. The last declaration of each variable wins regardless
of selector. Only the following types of value are used.

| Property | Examples | Behaviour |
|---|---|---|
| Accent | `$accent`, `--accent`, `--paper-progress-active-color` | Progress, focus and selection markers |
| Background | `--background`, `--ytmusic-background` | Dark base colour, visible where artwork or glass does not cover it |
| Lyrics | `--blyrics-lyric-active-color`, `--blyrics-font-size`, `$lyrics-font-size` | Lyric tint and timed lyric size, 18–64 points, smaller in tight spaces. One rem is 10 points |
| Font | `--blyrics-font-family`, `$font-family` | Built-in Roboto, Inter or SF Pro treatment |
| Corners | `$radius-btn`, `--button-radius`, `$radius-art-md`, `--yt-img-border-radius` | Up to 16 points on controls and 24 on artwork. Artist pictures stay round |

Unsupported values and colours outside the dark palette's brightness
limits are skipped. Selectors, browser layout, mixins, remote fonts,
images and shaders are never executed or fetched. Use the built-in looks
for moving artwork, glass and word animation. The measurements below
document the original designs.

## Earlier versions and measurement notes

The following notes describe the original measurements and previous
releases. Where they differ from the current picker, use the reference
appearances above. The original YouTube Music layout was checked again
in Chrome at 1707 × 876. The guide entries were 224 × 48 with 8-point
corners. The search box was 480 wide and Home chips were 36 high with
8-point corners. The first song rows had 48-point covers.

## How Better Lyrics themes work

A theme is a `style.rics` file that Better Lyrics compiles to CSS with
its own preprocessor, rics (SCSS-like: variables, maps, `@if`, mixins,
nesting; `src/core/storage.ts` `compileRicsToStyles`, rics 0.3.22 in
Better Lyrics' `package-lock.json`). If the compiler reports an error,
Better Lyrics adds the raw file instead. The CSS is added to
music.youtube.com after Better Lyrics' own: `css/ytmusic/index.css`
(`variables`, `general`, `fullscreen`, `mobile`), `css/blyrics/index.css`
(`variables`, `lyrics`, `stage` and `instrumental` from the
`@braccato/core` package's `dist/styles`, then `components`, `misc`,
`responsive`, `modal`, `karaoke` from `public/css/blyrics`) and
`css/themesong.css`. It restyles YouTube Music's own page, so everything
stays where YouTube Music puts it, unless the CSS moves it. A theme can
also turn on Better Lyrics' moving background (`shader.json`, "kawarp"),
on the player page only when `showOnBrowsePages` is false.
`--blyrics-background-img` (on `#layout`) is the playing song's cover.

Better Lyrics sets the side panel to `--blyrics-panel-size` (50%) of the
page, and places the line being sung with its middle 37% of the way down
the lyrics (`blyrics-target-scroll-pos-ratio`, `@braccato/core`'s
`engine.js`).

## How they were measured

In the built-in browser, signed in, at 1280 by 820 (Glassy Blur, 9
November 2026; Apple Music Refine, 9 and 10 November, also at 1920 by
1080; nothing played: the song YouTube Music had kept in its player bar,
paused): the theme
compiled as Better Lyrics compiles it, and Better Lyrics' own CSS (above),
fetched from GitHub and jsDelivr, put in `<style>`s on music.youtube.com,
with `--blyrics-background-img` set to the player bar's cover. Better
Lyrics' lyrics were built by hand in the Lyrics tab, as the theme expects
them (`.blyrics-container[data-sync="synced"] > .blyrics--line > span >
.blyrics--word`, the line being sung `blyrics--active
blyrics--animating`), with YTFast's demo's made-up lines. Then pictures,
and boxes and styles read with `getBoundingClientRect` and
`getComputedStyle` (CSS pixels, which are YTFast's points).

The compiler (rics 0.3.22, from npm, checked against its SHA-256) was
run in a browser tab of its own, not on the computer and not on the
signed-in page; a small converter of YTFast's own
(`tools/look/rics_lite.js`) gave the same 627 rules in the same order,
and was what put the theme on YouTube Music's page. 1.11.0 had pasted the file in raw, which drops
everything written in rics: for Glassy Blur, half the theme.

## Apple Music Refine

**Since 1.20.0 this look is YTFast's own design, not the theme's.** The
owner (23 December 2026): "Apple Music Refiner is horrible. I know we've
copied this from Better Lyrics with permission, but I thought at least
we'd implement it better than them." 1.19.0 had brought back the theme's
top capsule, floating player pill and 24-high menu, which the owner had
rejected in November. What it is now, at 1707 by 1019:

- **Bars:** the player bar is 72 high, the window's whole width and joined
  to its foot, the song's line its upper edge; no capsule at the top; the
  menu has YouTube Music's sizes, the page showing filled white@0.12.
- **Middle lines:** Back and Forward 16 after the menu, the search box
  (at most 560 by 42) on the middle of what is right of the menu; the song
  on the middle of the player bar.
- **One glass** for every bar, menu, dialog and message:
  `rgba(38, 38, 40, 0.60)` (Apple Music's own on the web), edge white@0.10,
  and for what floats one soft shadow (`0 6 24` black@0.25).
- **The background:** the cover's colours at saturate 1.35, brightness
  0.36, never darker than 12 nor lighter than 99 of 255, so white words
  read at 7:1 and second lines at 4.5:1 on any cover
  (`apple_music_refines_words_read_on_any_cover`).
- **Corners grow with the part:** 6 (covers to 40 wide), 8 (rows, and
  their covers), 10 (cards, chips, the search box), 12 (an album's cover),
  14 (menus, dialogs, messages), 16 (the player page's cover).
- **The player page** has Dynamic Background's places (a cover of 605, a
  video of 811), with words for its tabs.
- **Lyrics:** bold, a sixteenth of their panel's width (28 to 44; 60 in
  full screen), lines 1.2 apart, the ones not sung at white@0.42 and never
  blurred past reading.

Apple Music itself has a floating pill at its foot; the joined bar is for
the owner ("I hate this floating player bar"). What follows is the theme
as it was measured, and what YTFast drew before.

Its file is plain CSS (no rics). Its store pictures are of an older
version, at 125%. YTFast takes the sizes and places from the theme as it
is now, measured on YouTube Music wearing it. Its colours are YTFast's
own choice since 1.13.1, at the owner's word: dark and calm whatever the
cover (below). Since 1.13.2 its bars and its menu are YTFast's own too
(the owner found the theme's dark top capsule out of place and its menu's
entries too small, 12 November 2026): what the theme has is noted below
as measured, then what YTFast draws. What it changes (everything else is
YouTube Music's):

- **One middle line:** the pages' content, the search box, the player
  bar, short messages and the player page all stand on the middle of what
  is right of the menu. YouTube Music keeps 12 at a page's right for a
  browser's scroll bar, which puts its content 6 left of that line; in
  this look the content is centred with no such room
  (`theme::centring_room`; its widths stay YouTube Music's, and the
  page's own scroll bar floats in the margin).
- **Edges:** the search box and the player bar float over the page with
  no edge of their own, so a page dissolves into the background over its
  last 48 above the player bar (gone for the last fifth; with nothing
  playing there is no bar, and the page runs to the window's foot) and
  its first 24 under the top bar, instead of ending on a line; the player
  page's Up next, lyrics and Related the same at their foot
  (`dynamic::fade`: the background's own pixels, so it shows only where
  something scrolls out).
- **Font:** SF Pro Display Bold for every word (`* { font-family }`; the
  Bold face only, so every weight is bold). YTFast keeps it for bold
  words only and sets lighter ones in Inter (21 December 2026: with one
  weight, nothing stood out). Line boxes stay YouTube Music's.
- **Background:** the playing song's cover, blurred, behind every page,
  moving on the player page only (`showOnBrowsePages: false`), on Dynamic
  Background's engine (`dynamic::paint`) in its own colours
  (`dynamic::APPLE_REFINE_WASH`): Dynamic Background's `saturate(1.5)`,
  then the theme's own `brightness(0.55) contrast(1.3)`, the richer
  colours cut at full first (as CSS's filters do one after the other), and
  a light cover dimmed further. So no part of it is ever brighter than
  144 of 255: a dark cover gives near black with one deep colour, as the
  theme's store pictures show (After Hours), and a pale or a bright cover
  stays dark. 1.13.0 had matched the pictures' colours instead
  (`saturate(3)`, no dimming, and the menu and player bar made brighter
  still): right for the pictures' dark covers, neon pink and green for a
  pale one, which the owner found ugly. Check any change to a look's
  background with the demo's four kinds of cover (`YTFAST_DEMO_COVERS`:
  dark, bright, pale; pastel without it). On the player page a veil darker
  to the right (`linear-gradient(to right, black 15%, black 45%)`); YTFast
  carries it on over the top bar's strip and the player bar's, and makes
  the menu as dark as the page's left edge there, so the page is one
  surface from the window's top to its foot (the theme veils its player
  page only, which leaves lighter bands and a lighter menu round it).
- **Top bar:** the theme's is a capsule floating over the page: 4 from
  the top, 54 high, 95% of the page's width (1201.4 of 1264.6 at 1280; at
  most 1400), centred, round ends, `rgba(30, 30, 30, 0.75)` with a 10
  blur, a 1 edge of white@0.08, shadow `0 10px 30px` black@0.40, padding
  0 10; inside it the menu button 40 at x 58.3 y 11, the logo at x 110.3
  y 19, the search box from x 382.3, 738.4 wide, 43.3 high, the account
  26 at x 1193.4. On the owner's window (1707 wide) that dark slab began
  in the middle of the menu and lined up with nothing. YTFast draws no
  capsule: the menu button, the logo, back, forward and the account stand
  where YouTube Music has them, on the song's colours (the menu's glass
  under the logo), and the search box is a pill of the look's glass
  (below) on the middle line: at most 640 wide, 42 high, 16 clear of the
  app's name and of back and forward (`topbar::refine_field`). No fill or
  hairline when the page scrolls.
- **Glass:** YTFast's own, for the search box and the player bar: white
  at 8% over the song's colours, a 1 edge of white@0.12, shadow `0 8px
  24px` black@0.30, round ends (`better_lyrics::APPLE_REFINE_GLASS`). The
  theme fills its bars with `rgba(30, 30, 30, 0.75)` and `0.85`.
- **Menu on the left:** glass, `rgba(10, 10, 10, 0.15)` with a 50 blur
  and `saturate(200%)`, a 1 edge of white@0.06 at its right. YTFast
  leaves the `saturate(200%)` out (in the store pictures it makes the
  menu glow in the cover's colours; over a pale cover it was neon). The
  theme's entries: Home, Explore and Library 24 high (26.7 apart from y
  72), New playlist right under them, the playlists 43 high, r 6. YTFast
  draws YouTube Music's menu on that glass, every entry where and as
  large as it is there (pages 48 high, playlists 56), since 1.13.2.
- **Menus (⋮):** `rgba(10, 10, 10, 0.25)` with an 80 blur, a 1 edge of
  white@0.15, r 16, shadow `0 15px 50px` black@0.75, 4 above and below;
  entries 34 high, padding 0 14, the words (white, 14/500) at the left
  and the icon at the right; white@0.12 under the pointer.
- **Dialogs and panels (YTFast's own, 1.14.0):** the theme styles no
  dialog, and YouTube Music's are filled with its panel colour, which
  this look had clear: a dialog's words lay on the page's words. A dialog
  (New playlist, Save to playlist, the questions, the update window), the
  Library's sort menu and the account's menu are the menus' glass, darker
  (the background as it lies there under `rgba(12, 12, 14, 0.62)`), with
  the menus' edge, corners 16 and shadow
  (`better_lyrics::apple_refine_dialog_frame`, `apple_refine_dialog_glass`).
  The look's panel colour is the menus' dark glass (`rgba(18, 18, 18,
  0.92)`), for the small surfaces that lie over a page: the bar for
  ticked songs (round, as a short message), a row being dragged in Up
  next, the time under the pointer. In a window under 1150 wide, volume,
  repeat and shuffle open in a capsule of their own inside the player
  bar's pill. Explore's mood buttons draw their stripe cut to its 6, not
  as a whole button under a window-coloured cover (the window is clear
  here, and the buttons showed whole in their stripes' colours), and
  Explore's buttons grow lighter under the pointer.
- **Related (YTFast's own, 1.14.0, in Glassy Blur too):** YouTube Music's
  shelves, but the songs in as many columns as keep a name readable: one,
  two or three across the panel, each at least 280 wide, 16 apart (two on
  a window 1707 wide; `glassy::related_look`). YouTube Music's own
  columns are 216 wide whatever the room and cut nearly every name.
- **Found under the pointer (1.14.1):** the demo's made-up pointer showed
  what no picture had. An artist's small picture (32 among the search
  box's suggestions, 56 in a list) was a square with the look's corners
  for covers, and is round again (`widgets::refine_radius`). The dark
  square with Play that a row's cover wears under the pointer (and the
  playing song's, with its bars) kept the row's own corners, which stood
  out past the cover's round ones: it takes the cover's corners as drawn
  (`widgets::drawn_radius`), as the placeholder before a cover arrives
  does. The bar for ticked songs stood in the window's middle, 120 left
  of the player bar's pill under it, and stands on the look's middle line
  (`selection_bar::middle`). A row carried in Up next let the row under
  it show through the panel colour, and is solid, as the small window's
  capsule is (`better_lyrics::apple_refine_solid`). Up next's Autoplay
  switch and Related's last row ended inside the 48 where the page
  dissolves over the floating bar, and could not be scrolled out of it:
  those lists have 56 more room at their foot (`views::list_foot`). A
  menu's entry under the pointer was filled from edge to edge, and the
  first and last entries' corners stood out past the menu's round ones:
  the fill is 6 in from each side with corners 8, as the suggestions'
  (`theme::refine_menu_entry`; in the account's menu and the Library's
  sort menu, `theme::entry_fill`). And the line under the Library's tab,
  which YouTube Music runs from 16 before the content to 16 before its
  end, is as wide as the content: from the first card's edge to the sort
  button's (`page::library_line`).
- **Search suggestions:** `rgba(15, 15, 15, 0.35)` with a 55 blur, a 1
  edge of white@0.12, r 8, shadow `0 20px 50px` black@0.65, 12 under the
  box; entries white@0.12 under the pointer, r 4. YTFast's corners are 16,
  as the look's menus' (its search box is a pill, the theme's had square
  ends), its entries' fill 6 in from each side with corners 8. Since
  1.15.0 the panel stands 3 under the box, not 12, so that its rows are
  where every look has them.
- **Pictures:** a 1 edge of `rgb(175, 175, 175)` at 15% on every picture
  but the player page's cover; rows' covers (56) r 16 with a 10% edge;
  32 ones r 8.
- **Player bar:** a pill floating over the page: 20 from the bottom, 60
  high, 92% of the area right of the menu (956.8 of 1040 at 1280; at most
  1200), centred in that area, round ends, padding 0 24; the theme's
  fill `rgba(30, 30, 30, 0.85)` with a 25 blur, a 1 edge of white@0.08,
  shadow `0 10px 40px` black@0.50, YTFast's the look's glass (above).
  (The store pictures show an older, clear glass; 1.13.0 drew that,
  brighter, and it was neon over a pale cover; 1.13.1 the theme's dark
  slab.) Its three parts share the width as
  `flex: 1 / 2 / 1` (each at least as wide as what it holds): previous 36
  at +8, play 57.2 (`scale(1.1)`) at +53.4, next 36 at +120, the time
  (12, 60.2 wide) at +168 (from the pill's inner left, 306.3 at 1280);
  the song: its cover 40 (r 10) then 31 later the title (15/700 white)
  over the artist line (500, white@0.45), like and dislike (82) and ⋮
  after it; at the right volume, repeat, shuffle and the player page's
  button, 36 each, 48 apart, the last ending at the inner right. The
  theme's song line lies inside the pill, 11 above its foot, 3 thick, as
  wide as the pill less 120: through the artists' line, and its pointer
  area over the buttons' lower parts. YTFast's is the pill's own foot:
  its lower edge turns white as far as the song has played, between its
  round ends (2 thick; 3 and a white knob under the pointer; the pointer
  area 8 above to 6 below, clear of the buttons). In a window under 1150
  wide the time is left out, and wherever the song's name would keep
  less than 110, like and dislike are (the menu has them): the name
  comes first.
- **Short messages:** YTFast's own: a pill of the look's menu glass with
  white words (14/500), 12 above the player bar on the middle line
  (`views::refine_notice`). YouTube Music's is a near-white box at the
  window's left, which lay over the menu's glass.
- **Albums and artists:** an album's or playlist's page has no blurred
  cover of its own behind it (one background behind every page, as in
  Dynamic Background). An artist's picture stands beside the open menu
  (under it when closed to icons), whole to half its height, darker
  toward the artist's name and gone at its foot into the song's colours,
  with a shade under the top bar (black@0.45 at the window's top, none
  140 under it) so the search box and the window's buttons read over a
  pale picture (`backdrop::refine_artist_picture`).
- **Player page (1280 by 820, the menu open):** laid out over YouTube
  Music's 72 high bar (`--ytmusic-player-bar-height`), not the pill's 80:
  the page from y 64 to 748. Better Lyrics' panel half the page (464 from
  x 760, 96 to 748); the Song and Video switch at the top of the column
  left of it (296 to 704, from y 96); the cover centred in the room under
  the switch (from the switch's top, the page's space above again and
  32: y 160 to the column's foot, 716), as large as fits: 408 at (296,
  234); at 1920 by 1080, 648 at (336, 260). Corners 20 (`2rem`), a 0.67
  outline of `rgb(175 175 175 / 15%)`, no shadow.
- **Tabs:** the characters ≡ (Up next), ❞ (Lyrics), 🗨 (Comments; YTFast
  has none) and ∞ (Related) in SF Pro, 50, 50, 42 and 41, each in a
  block 60 high centred in its tab: their ink 28 by 25 a little low (3.5),
  38 by 24 high (5) and 37 by 18 a little low (2.5). YTFast draws Glassy
  Blur's icons (the same signs) at 38, 62 and 40, placed to match. The
  bar 48.7 high over a 0.67 line of white@0.10; each tab 50 high, 8 at
  either side, r 8; at 5% (80% on white@0.08 under the pointer), the one
  chosen at full on white@0.15. YTFast shows the others at 40% (in Glassy
  Blur too): at 5% nothing says they are there. Their widths follow their
  hidden words (93.6 to 104.8, four in 464); YTFast's three share the
  width.
- **Lyrics:** SF Pro Bold `5.8rem` (58) on lines 1.333 tall (77.3), each
  with 20 above and below and 14.5 at the sides, every line at
  `scale(0.95)` from its left middle; the lines 449 wide: the panel's 464
  less the 15 Chrome keeps for the scroll bar on Windows (none on a Mac).
  The line sung white; the lines after it at white@0.20, blurred 2, 3.5,
  5, 6.5, 8, then 9.5; lines sung fade out (opacity 0, blur 5); before any
  line every line at full, blurred 9.5. Words rise 3 as they are sung only
  when timed word by word (`translateY(0px) !important` for
  `data-sync="synced"`). Colours change over 0.4 s. Translations 20 (16
  under rōmaji) at white@0.20 and `opacity: 0.55`; under the line being
  sung YTFast lights them with it, to 78% (the first) and 62% (English
  under Latin letters), in Glassy Blur too (`glassy::under_share`): at the
  themes' share (11% here) nobody could read them along. Chrome lets a space at
  a line's end hang past the edge, so a line holds one more word than
  egui's rule gives: YTFast breaks these lines as Chrome does
  (`lyric_lines::layout_as_browser`); the demo's twelve lines break where
  Chrome breaks them. Where the panel is too narrow for the look's size
  (under 447 wide, a window under about 1280), the size is the panel's
  width over 7.7, never under 24, in both looks: at 58 a small window
  showed one word a row.
- **Full screen:** the store picture (a 1534 by 862 window): the cover
  55.7% of the window's height across, 5.2% of its width from the left
  and 20.7% of its height from the top; under it, centred, 20 below, the
  song's name (25, the theme's `2.5rem`) and its artists (15, `1.5rem`, at
  50%); the lyrics from 59% across to the margin. (The theme's CSS now
  joins a box with a dashed outline to the cover's foot, but the newest
  Better Lyrics builds its own full screen column, with controls, by
  script, and that was not measured: YTFast keeps the picture.)

## Glassy Blur

Its `style.rics` is two themes in one: about 1900 lines of plain CSS
(Apple Music's look: SF Pro, glass, the tabs, the lyrics), then
chengggit's Dynamic Background theme in rics, with its settings
(`$bg-blur: 0.6`, `$bg-saturate: 1.5`, `$bg-scale: 1.2`, the default
preset's brightness 0.7, `$bg-player-opacity: 0.8`, `$lyrics-font-size:
50px`, `$lyrics-font-weight: 600`; `$fullscreen-layout` is set to
`flex-direction: column !important`, which is neither "corner" nor
"center"). The second comes later, so where both set something it wins.
On every page it is Dynamic Background's look (YTFast's own, the same
theme), with:

- **Font:** SF Pro Display Bold for every word (`* { font-family }`
  important); in YTFast for bold words only, Inter for the rest, as in
  Apple Music Refine. (The Dynamic Background part asks for "Inter",
  "PingFangSC-Regular", "Apple SD Gothic Neo" on most of YouTube Music's
  text, with a higher importance; on a Windows without Inter that text
  falls to the browser's serif. YTFast keeps SF Pro, as the store
  picture shows.) Weight 600 on a font declared as one plain face makes
  Chrome thicken it once more (about 0.75 at 50).
- **Background:** behind every page the cover, `blur(60px) saturate(1.5)
  brightness(0.7)`, `scale(1.2)` (Dynamic Background's). On the player
  page the same at 80% over the page blurred 15, and Better Lyrics'
  kawarp (opacity 0.57, saturation 2, 7 passes) on the player page only.
- **Bars and buttons:** clear top bar and player bar (each blurring what
  passes under it, 25), chips and buttons white@0.10 (r 12, buttons with
  words r 16), the search box white@0.10 r 12, cards' covers r 20: all
  Dynamic Background's.
- **Menu on the left:** clear, blurring what is behind it (25), a
  `0.67px` edge of white@0.10 at its right; no divider; entries 8
  further in at each side (x 16, 208 wide), corners 12, white@0.15 for
  the page showing, white@0.10 under the pointer; New playlist
  white@0.10, r 16 (Dynamic Background's). Explore's and Library's icons
  are Apple Music's grids, and each playlist has a note before it (24, 8
  left of its entry, level with its name), all from the theme's CSS.
  YTFast (1.14.0) draws the two grids at 32 and 28, as their ink is 14
  and 16 across in a 24 box where Home's and Radar's is 19, and puts each
  playlist's note in the column of icons (in the entry's middle) and its
  name in the column of names (60 in): the theme's hung out of line with
  everything above.
- **Player page (1280 by 820, the menu open):** Better Lyrics' panel half
  the page (464 from x 760); the Song and Video switch 32 high at the
  top; the cover under it from y 160 (the switch's top, the page's space
  above again and 32: 64 at 1280, 96 at 1920), at most
  `55vh` (408 here, the room's width), corners 16, shadow `0 20px 50px`
  black@0.40. The tabs are icons (Up next's three lines, Lyrics' quotes,
  the Comments tab's bubble, Related's infinity; YTFast has no Comments
  tab): each 50 high, 8 at either side, corners 8, at 5% (80% on
  white@0.08 under the pointer), the one chosen at full on white@0.15,
  over 0.2 s; no line under them.
- **Lyrics:** SF Pro Bold 50 on lines 1.333 tall (66.65), each line with
  20 above and below and 12.5 at the sides, every line at `scale(0.95)`
  from its left middle (the theme's rule for the line sung,
  `scale(1) !important`, loses to its rule for all lines, which is more
  specific); the scroll area 10 wider than the panel. The line sung: its
  words white, sharp (`blur(0px)`), each word rising from 3 below as it
  is sung (`transform` over its length + 0.2 s, from 0.05 s before it);
  the lines after it at opacity 1, their words white@0.20, blurred 2,
  3.5, 5, 6.5, 8, then 9.5 (the "progressive blur"); lines sung at
  opacity 0, blurred 5 (opacity over 0.9 s); before any line, every line
  at 40%, blurred 9.5. Under the pointer a line shows sharp; scrolled by
  hand every line does. Translations 20 (16 under rōmaji), white@0.20.
  The line sung sits with its middle 37% of the way down. Lines break
  as Chrome breaks them (Apple Music Refine's, below).
- **Full screen:** the store picture (the theme's earlier "corner"
  layout): margins 64, the cover `55vh` in the lower left corner (its
  foot 150 above the screen's at 1080), the song's name (25) and artist
  (20, at 70%) beside its foot, 25 to its right; the lyrics in the right
  40%, no tabs.

## Darky

Glassy Blur's base and more (animations; YTFast keeps to what stays
still). Measured at 1280:

- **Chips:** a square white outline 2.67 thick, no fill.
- **Menu on the left:** Apple Music's: Home, Explore and Library 30 high
  from y 84 (x 31, 178 wide), an icon and the name 14; "Playlists" with a
  + at its right; the playlists 30 high with an icon (`padding-left:
  39px`), no second line.
- **Player bar:** 64 high: previous 28.8, play 41.6 and next 28.8 round x
  141.6, 32 under the bar's top, the time (12) centred under play; the
  song in a box in the window's middle, 400.5 by 47, white@0.10, corners
  4, 10 under the top (its cover, 63 in the title over the artists, then
  dislike, like and the menu at its right end); the other buttons at the
  right as YouTube Music's.
- **Player page:** as Glassy Blur's.

The Windows preview restores Darky. In signed-out Chrome at 1280 × 820,
Darky and Dynamic Background both placed a 400-point cover at (300, 206)
and a 464-point queue at x = 760. The native player uses those measurements,
but from 1.19.1 Dynamic Background's cover fills its column (408 there, 605
at 1707 × 1019, at most 800): 400 is the theme's default for a setting of
its user's, and it stood small in the owner's window. Compare a look at the
owner's window size too, not only at 1280 × 820.
Darky's icon strip is 30 points high and sits 20 points above the player.
Full-screen breakpoints, animation and browser filters remain approximate.

## In YTFast

- Glassy Blur is drawn on Dynamic Background's code: `theme::dynamic()`
  holds for it (its background, `PALETTE`, glass, chips, buttons, rows),
  and `theme::glassy_blur()` for what is its own: the hairline beside the
  menu and the entries' fill (`views/sidebar.rs`), the cover's corners
  and shadow (`now_playing::cover_look`), and its background moving on
  the player page only (`dynamic::paint`).
- Apple Music Refine's background is Dynamic Background's engine too
  (`dynamic::paint`, `dynamic::Wash` for its colours), while the rest of
  the window has a glass and corners of its own.
- `views/glassy.rs`: the lyrics of both, from one code, each by its
  `Style` (`GLASSY`, `APPLE_REFINE`: the lyrics' size and width, words
  rising, how lines wait and light). The player page they are drawn on is
  every look's (`views/now_playing.rs`).
- `src/better_lyrics.rs`: Apple Music Refine's and Darky's colours,
  Darky's background (`Recipe`, made from the playing song's cover by the
  backend, `Request::Backdrop`, off the window's thread: decoded at 160
  or 64 across, blurred and toned as the CSS filters say), and Apple
  Music Refine's glass (`apple_refine_bar`, `apple_refine_guide`,
  `apple_refine_panel`, `apple_refine_panel_frame`).
- `theme::apple_refine()`, `theme::glassy()` (Glassy Blur and Darky; after
  `theme::dynamic()`, Darky only) and `theme::darky()` say which is drawn.
  Such a check may choose a colour, a corner, a fill or a frame, and from
  1.19.0 also a
  size or a place (`.claude/rules/looks.md`, "Each look copies its own
  original"):
  the menu's glass (`apple_refine_guide`), the player bar's
  (`player_bar::backing`), a menu's entry under the pointer
  (`theme::menu_entry`), the search suggestions, pictures' edges
  (`widgets::picture_at`), chips (`theme::chip`), the page's top edge
  (`dynamic::fade`, from `views::show`), short messages
  (`views::notice`), an artist's picture
  (`backdrop::refine_artist_picture`).
- `theme::Face::SfPro`: Apple's SF Pro Display Bold
  (`assets/fonts/SF-Pro-Display-Bold.otf`, from the copy the themes load,
  github.com/sahibjotsaggu/San-Francisco-Pro-Fonts) for semibold and bold
  words, in front of Inter, which sets regular and medium ones; all on
  Roboto's line heights. Apple's font: for the owner's own use only. The
  themes' one weight for every word left these two looks without a
  lighter and a heavier line (a title and the line under it differed in
  colour only); since 21 December 2026 Inter's lighter weights give that
  back (Apple's lighter faces are not shipped).
- Saved as YouTube Music's look with `Settings::store_look` (the theme's
  ID in the store), so a build without these looks still reads the
  settings.
