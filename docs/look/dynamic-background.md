# Dynamic Background theme

A third look, chosen in Settings (Appearance), beside YouTube Music's own and
Premium. Added on 10 October 2026.

Since 11 October 2026 it keeps YouTube Music's layout: every part where
YouTube Music's look puts it, at the same size (its rows and its player
page had their own sizes before, and things moved when the look
changed). It differs only in colours, glass, corners and its font, and
in its lyrics' own type. Since 1.15.0 every look does the same (the
owner's word, 13 November 2026).

It recreates chengggit's "Dynamic Background" theme for the Better Lyrics
extension (<https://github.com/chengggit/YouTube-Music-Dynamic-Theme>, MIT
licence, Copyright (c) chengggit), the second most installed theme in Better
Lyrics' store, with its default settings. The sizes and colours were
measured on music.youtube.com wearing the theme, signed out, 1280 wide. The
moving background follows Better Lyrics' kawarp (MIT): the cover, blurred,
its coordinates moved by slow waves.

## What it looks like

- Behind the whole window, the playing song's cover: blurred to its broad
  areas of colour (matched by eye against the theme with the same cover,
  After Hours), its colours richer (×1.5) and darker (×0.7), zoomed 1.2
  times. A very light
  cover is darkened further so white words stay readable. A new song's
  colours fade in over 1.5 s. Before anything plays, a plain `#0e0e0e`.
- The colours drift slowly while a song plays, and stop when it is paused
  or the window is hidden. Settings' "Moving background" keeps them still.
- The top bar, the menu on the left and the player bar are clear: the
  background shows through them. Menus, dialogs, the search suggestions,
  toasts and the bar of ticked songs are glass (the background under them,
  a breath of white), corners 24 (12 for the suggestions and toasts), with
  the theme's shadow (`0 4px 16px` black at 20%). The suggestions' panel
  stands 3 clear of the search box, its rows where every look has them
  (until 1.15.0 it hung 16 below the box, and its rows 17 lower).
- Text, icons and the accent are white; second lines white at 70%. The
  progress line is white.
- Buttons are white at 10% (20% under the pointer): chips corners 12,
  buttons with words corners 16, the shelves' arrows rounded squares,
  Subscribe white at 20%.
- Everything is set in Inter (already in the app; Roboto in the other two
  looks), on Roboto's line heights (`theme::on_robotos_lines`), so its
  words sit on the same lines as in the other looks. Inter's own lines are
  a little taller (1.21 of the size, Roboto's 1.17), which moved Settings'
  rows down by up to 26 as the look changed. Its words are a little wider,
  so a long title may take a second line where Roboto's took one.
- Covers: cards and large covers corners 20, middling 12, small 4.
- A song's or a video's card: YouTube Music's play arrow in the middle
  of its cover, also without the pointer, as in every look since 1.15.0.
  (The theme has a small button, 40, 12 from the cover's lower right
  corner, under the pointer only: its "Big Persistent Play Button To
  Small". YTFast drew that until 1.15.0; it put a button in another
  place than the other looks did.)
- Song rows: YouTube Music's sizes, covers r 4, no lines between rows.
- An artist's picture at 80%, fading out over its lower 40% into the
  background, across the whole window.
- The player page: two columns of one width, as Better Lyrics has them
  (from 1.19.0; YouTube Music's places before). The cover fills the left
  column, at most 800: 605 in a window of 1707 by 1019, 408 in one of
  1280 by 820. The theme's own size is 400, a setting for its user
  (`$album-art-size`); 1.19.0 drew it at 400 in every window, which stood
  small in a large one (`now_playing::largest_cover`). While the switch
  says Video, the left column is wider, as Glassy Blur's (from 1.19.2): the
  panel takes 37% of the width inside the margins, at least 250, and half
  the gap stays between them, so a video is 811 by 456 in a window of 1707
  by 1019 (`now_playing::video_places`). Corners 20 and the
  theme's shadow, the tabs in white. Lyrics as Better Lyrics sets them in
  the theme: Inter 40
  semibold (smaller in a narrow window), the line being sung white with a
  short glow, the next one half lit, the others at 30% and blurred; the
  pointer lights a line, and scrolling by hand lifts the blur.

## In the code

- `src/dynamic.rs`: the colours, the background (`paint`, `wash`), glass,
  and the theme's buttons, chips and switch.
- `src/views/dynamic.rs`: its lyrics, the rows' corners, cover corners
  and the other pieces that are painted differently. The player page
  and the short messages are every look's (`views/now_playing.rs`,
  `views::notice`), in this look's glass and corners.
- Elsewhere, each place that differs asks `theme::dynamic()` and hands
  over to those two files, so the other looks' code stays as it is.
- `backend::Picture::soft` keeps each cover at 24 × 24 (about 2 KB) for
  the background (`Images::soft`).
- The choice is saved as YouTube Music's look plus `dynamic_background:
  true` (`Settings::loaded`, `dynamic::save_theme`), so a build without
  this theme still reads the settings, showing YouTube Music's look,
  instead of forgetting them all (the sign-in's browser among them).

## What it costs

Measured in the demo on the owner's Windows laptop (release build, 1280 by
820): playing with the background moving, about 9% of one processor core
on Home (15 frames a second); with it still, 1.7%; minimised while
playing, 0.3%; paused, 0%. Memory
about 118 MB, as in the other looks. With the lyrics showing, the window
draws 30 times a second in every look (about 37% in YouTube Music's look,
47% in this one, with the blurred lines).
