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

A theme is a CSS file (`style.rics`) that Better Lyrics adds to
music.youtube.com, after its own CSS (`public/css/ytmusic/*.css` in
better-lyrics/better-lyrics). It restyles YouTube Music's own page, so
everything stays where YouTube Music puts it, unless the CSS moves it
(a floating bar, smaller menu entries). A theme can also turn on Better
Lyrics' moving background (`shader.json`, "kawarp"), on the player page
only when `showOnBrowsePages` is false. `--blyrics-background-img` is
the playing song's cover.

## How they were measured

In the built-in browser, signed in, at 1280 by 820: the theme's CSS and
Better Lyrics' `ytmusic/variables.css` and `general.css`, fetched from
GitHub, put in a `<style>` on music.youtube.com, with
`--blyrics-background-img` set to the player bar's cover and
`blyrics-stylized` on `ytmusic-app`. Then pictures, and boxes read with
`getBoundingClientRect` (CSS pixels, which are YTFast's points). The
theme's CSS was read from the store repo (better-lyrics/themes).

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

Built on chengggit's Dynamic Background (its CSS says so), but its CSS
stands alone: on YouTube Music's pages it keeps YouTube Music's black and
places, and adds:

- **Font:** SF Pro Display Bold for every word, as Apple Music Refine.
- **Chips:** words only (no box), white@0.08 under the pointer.
- **Menu on the left:** glass with a 1 edge of white@0.10 at its right;
  entries 8 further in at each side (`margin: 0 8px`: x 16, 208 wide),
  corners 12, white@0.15 for the page showing, white@0.10 under the
  pointer; New playlist without a fill until the pointer is on it.
- **Player bar:** `rgba(20, 20, 20, 0.2)` glass over the page.
- **Player page:** the cover at 30% (`ytmusic-player-page:before`) and
  Better Lyrics' moving background (kawarp, opacity 0.57, saturation 2,
  7 blur passes; on the player page only, `showOnBrowsePages: false`).
- Also (not yet in YTFast): links in cards' second lines in blue
  (`rgb(62, 166, 255)`), a playlist icon before each playlist, the top
  bar blurring what scrolls under it, scroll bars hidden, buttons that
  shrink a little when pressed, its lyrics' look (SF Pro 5rem, the line
  sung white, the others white@0.20, Apple Music's blur).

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

- `src/better_lyrics.rs`: the looks' colours (Apple Music Refine's; the
  other two use YouTube Music's), the backgrounds (`Recipe`, made from
  the playing song's cover by the backend, `Request::Backdrop`, off the
  window's thread: decoded at 160 or 64 across, blurred and toned as the
  CSS filters say), glass, the floating bars' shapes and places.
- `theme::apple_refine()`, `theme::glassy()` (Glassy Blur and Darky) and
  `theme::darky()` say which is drawn; each view keeps YouTube Music's
  code as it is and draws the look's own behind them: the top bar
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
- Not yet: the three themes' lyrics (YouTube Music's look's lyrics show),
  the moving backgrounds (the covers stay still), Apple Music Refine's
  player page shader.
