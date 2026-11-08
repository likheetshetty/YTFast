# Better Lyrics themes

At the owner's word (8 November 2026), three looks from Better Lyrics'
theme store join YouTube Music's own, Premium and Dynamic Background in
Settings, so the owner can try them and keep the ones they like:

| Look | Theme in the store | Author |
|---|---|---|
| Apple Music Refine | `apple-music-v3` | ankit008-mishra |
| Glassy Blur | `glassy-blur` | ankit008-mishra (built on chengggit's Dynamic Background) |
| Darky | `darky` | ankit008-mishra (Glassy Blur's base and more) |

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

In the built-in browser, signed in, at 1280 by 820 (nothing played: the
song YouTube Music had kept in its player bar, paused): the theme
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

What it changes (everything else is YouTube Music's):

- **Font:** SF Pro Display Bold for every word (`* { font-family }`; the
  Bold face only, so every weight is bold). Line boxes stay YouTube
  Music's.
- **Background:** behind every page, the playing song's cover,
  `background-size: cover`, centred, `scale(1.6)`, `blur(12px)
  saturate(0.5) brightness(0.55) contrast(1.3)`. On the player page also
  a veil `linear-gradient(to right, black 15%, black 45%)`, and Better
  Lyrics' moving background (kawarp: opacity 0.57, saturation 2, 7 blur
  passes; not on other pages).
- **Top bar:** a capsule floating over the page: 4 from the top, 54 high,
  95% of the page's width (1201.4 of 1264.6 at 1280; at most 1400),
  centred, round ends, `rgba(30, 30, 30, 0.75)` with a 10 blur, a 1 edge
  of white@0.08, shadow `0 10px 30px` black@0.40, padding 0 10. Inside:
  the menu button 40 at x 58.3 y 11, the logo at x 110.3 y 19; the search
  box from x 382.3, 738.4 wide, 43.3 high at y 9.3 (round ends,
  white@0.10, a 1 edge of white@0.08); the account 26 at x 1193.4 y 18.
- **Menu on the left:** glass, `rgba(10, 10, 10, 0.15)` with a 50 blur,
  a 1 edge of white@0.06 at its right; no dividers. Home, Explore and
  Library are 24 high (26.7 apart from y 72), words 16, icons 24 at x 24;
  New playlist at x 20 y 152, 199.3 by 36; the playlists 43 high (4 16
  padding) from y 204, their second line kept. Entries r 6, white@0.08
  under the pointer.
- **Menus (⋮):** `rgba(10, 10, 10, 0.25)` with an 80 blur, a 1 edge of
  white@0.15, r 16, shadow `0 15px 50px` black@0.75, 4 above and below;
  entries 34 high, padding 0 14, the words (white, 14/500) at the left
  and the icon at the right; white@0.12 under the pointer.
- **Search suggestions:** `rgba(15, 15, 15, 0.35)` with a 55 blur, a 1
  edge of white@0.12, r 8, shadow `0 20px 50px` black@0.65, 12 under the
  box; entries white@0.12 under the pointer, r 4.
- **Pictures:** a 1 edge of `rgb(175, 175, 175)` at 15% on every picture
  but the player page's cover; rows' covers (56) r 16 with a 10% edge;
  32 ones r 8. The player page's cover r 32 with a 1 outline at 15%.
- **Player bar:** a pill floating over the page: 20 from the bottom, 60
  high, 92% of the area right of the menu (956.8 of 1040 at 1280; at most
  1200), centred in that area, round ends, `rgba(30, 30, 30, 0.85)` with
  a 25 blur, a 1 edge of white@0.08, shadow `0 10px 40px` black@0.50,
  padding 0 24. Its three parts share the width as `flex: 1 / 2 / 1`
  (each at least as wide as what it holds): previous 36 at +8, play 57.2
  (`scale(1.1)`) at +53.4, next 36 at +120, the time (12, 60.2 wide) at
  +168 (from the pill's inner left, 306.3 at 1280); the song: its cover
  40 (r 10) then 31 later the title (15/700 white) over the artist line
  (500, white@0.45), like and dislike (82) and ⋮ after it; at the right
  volume, repeat, shuffle and the player page's button, 36 each, 48
  apart, the last ending at the inner right. The song's line inside the
  pill: 11 above its foot, 3 thick, as wide as the pill less 120,
  centred, white on white@0.15, a white knob only under the pointer.
- **Player page:** the tabs as icons (≡ Up next, ❞ Lyrics, a speech
  bubble Related), 50 by 50, 8 either side, r 8; the others at 5%
  opacity (80% under the pointer), the one chosen at full with
  white@0.15 behind it; no line under them.
- **Lyrics:** SF Pro Display Bold; the line sung white, the others
  white@0.20 and blurred 9.5 (2, 3.5, 5, 6.5, 8 and 9.5 for the lines
  after the one sung), lines sung fade out; words rise 3 as they are
  sung.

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
  important). (The Dynamic Background part asks for "Inter",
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
- **Player page (1280 by 820, the menu open):** Better Lyrics' panel half
  the page (464 from x 760); the Song and Video switch 32 high at the
  top; the cover under it from y 160 (64 under the room's top), at most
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
  The line sung sits with its middle 37% of the way down.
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

## In YTFast

- Glassy Blur is drawn on Dynamic Background's code: `theme::dynamic()`
  holds for it (its background, `PALETTE`, glass, chips, buttons, rows),
  and `theme::glassy_blur()` for its own parts: `views/glassy.rs` (the
  player page, the tabs, the lyrics, full screen), the menu's entries,
  icons and edge (`views/sidebar.rs`), and its background moving on the
  player page only (`dynamic::paint`). Its icons are files in
  `assets/icons` (`glassy-*.svg`), from the theme's CSS.
- `src/better_lyrics.rs`: Apple Music Refine's and Darky's colours, the
  backgrounds (`Recipe`, made from the playing song's cover by the
  backend, `Request::Backdrop`, off the window's thread: decoded at 160
  or 64 across, blurred and toned as the CSS filters say), glass, the
  floating bars' shapes and places.
- `theme::apple_refine()`, `theme::glassy()` (Glassy Blur and Darky; after
  `theme::dynamic()`, Darky only) and `theme::darky()` say which is drawn;
  for those two each view keeps YouTube Music's code as it is and draws
  the look's own behind them: the top bar
  (`refine_places`), the menu on the left (`refine_nav_item`,
  `darky_menu`), the player bar (`refine_floating`, `refine_middle`,
  `darky_bar`), menus (`refine_menu_entry`), the search suggestions,
  pictures' edges (`widgets::picture_at`), the player page's tabs
  (`refine_tabs`), cover and veil, chips (`theme::chip`).
- `theme::Face::SfPro`: Apple's SF Pro Display Bold
  (`assets/fonts/SF-Pro-Display-Bold.otf`, from the copy the themes load,
  github.com/sahibjotsaggu/San-Francisco-Pro-Fonts) in front of Roboto at
  every weight, on Roboto's line heights. Apple's font: for the owner's
  own use only.
- Saved as YouTube Music's look with `Settings::store_look` (the theme's
  ID in the store), so a build without these looks still reads the
  settings.
- Not yet: Apple Music Refine and Darky done again as Glassy Blur was
  (their lyrics, moving backgrounds and player pages; Apple Music
  Refine's file is plain CSS, Darky's has no rics but its own nesting).
