# Premium theme

A look chosen in Settings (Appearance). YouTube Music's own look stays the
default, and everything in this folder's other notes is about that one.

Since 1.15.0 (13 November 2026) Premium is a skin: it puts every part
where YouTube Music's look puts it, at the same size, as every look does
(the owner's word: a theme changes the look, as CSS does, and never where
things are; asked about Premium by name, "Premium too"). What is its own
is what a look may change: colours, what lies behind the window, corners,
glass, edges and shadows.

## What Premium is

- One neutral charcoal (`#111113`) behind everything. The menu and the
  top bar are see-through (the top bar stays so when the page scrolls,
  with only a hairline under it: nothing scrolls under it), so there are
  no grey bands. Text `#f5f5f7`, quieter text `#aeaeb4`.
- A background of its own (`backdrop::ambient`): the playing song's
  colours across the window's top, fading out by 70% of its height; with
  nothing playing, a deep wine-to-indigo glow. Pages with a background of
  their own (an album's cover, an artist's picture) keep theirs, veiled
  less than YouTube Music's (black 43%, not 60%).
- Behind the player page the playing song's colours fill the whole
  window, behind the menu, the bars and the page (`backdrop::listening`):
  the cover kept at 16 by 16, drawn up to 48 by 48 and blurred, so its
  light and dark parts stay where they were, its colours made richer and
  kept dark enough for white words, darkened toward the foot and the
  corners.
- The accent is Apple Music's pink-red (`#fa2d48`), which sits well beside
  the red logo: the main Play buttons (white icon on it), switches, the
  song's line, focus rings.
- Glass for whatever can be pressed: the search box (white@0.07, more
  under the pointer and while typing; solid while its suggestions show,
  outlined in the accent while typing), the Song and Video switch.
- The player bar is glass across the window's foot: `#202024` at 90%, so
  the song's colours behind show a little, with a white@0.07 light along
  its top. Like, dislike and the menu are quieter, so play stands out.
- Rounder corners: the player page's cover 16, a row's cover 8, chips and
  New playlist 10, menus and the search box 12, dialogs 16. No hairlines
  between songs; an album's and a playlist's songs lit under the pointer.
- A thin accent line round whatever the keyboard is on.
- The lyrics, in the same panel as every look's: larger (32 bold, 26 in
  less room; plain ones 18 on 27), sung lines a little brighter, fading
  out over the last 56 at the panel's top and foot.
- From 1.16.0 Premium moves when the listener does something (a button
  under the pointer or pressed, play turning into pause, a card's cover
  lifting, the player page's cover in flight: `motion.rs`), and rests
  after, so an idle window still costs nothing.
- From 1.17.0 its player bar floats as the dock (`views/dock.rs`;
  AGENTS.md, "The dock") while Settings' "Floating player bar" is on: a
  charcoal capsule (`#202024` at 95%) with one edge of light and a
  shadow, which makes room while the page is scrolled down. It is the
  one part a look may put elsewhere than YouTube Music does. With the
  switch off, the bar is across the window's foot, as above.

## What it had until 1.15.0

Premium was first made on `codex/premium-ui` (9 October 2026), became a
setting on 10 October 2026, and was reworked twice that day at the owner's
word, with a layout of its own: a top bar 72 high with back and forward
beside the menu and the search box in the middle; a menu 220 wide with
"YOUR LIBRARY" and a small cover for each playlist; a player bar floating
as a panel, 96 high, the buttons in its middle over a thicker line with
the times beside it; even page margins with covers about 200 wide; an
album's header across the top of its page; Settings on cards 760 wide; a
player page with a cover of at most 480, the song's name under it and
the tabs as a glass capsule; Up next's rows 64 high.

On 11 October 2026, version 1.2.0 gave Premium YouTube Music's layout, so
that nothing moved when the look changed. The owner found Premium cramped
and worse for it, so the same day (1.2.1) it got its own layout back. On
13 November 2026 the owner said of all the looks that a theme should not
change the layout, was reminded of this, and chose one layout for Premium
too. The move to the one layout is one commit for all the looks; the
last commit with each look's own layout is `e93876c` (1.14.1).

## In the code

`theme::set` is called at the start of each frame with the chosen look
(`Settings.theme`); `theme::premium()` says whether Premium is drawn.
`PALETTE` gives the chosen look's colours.

- A `theme::premium()` check may choose a colour, a corner, a fill or a
  frame. It must not change a size, a place, an order, an icon, or
  whether a part is there: `premium_puts_things_where_youtube_music_does`
  (`app.rs`) fails when it does.
- egui's own colours are set again when the look changes
  (`theme::restyle`).
- The panels and the page all paint on egui's background layer, in order,
  so whatever must lie under the menu and the bars goes in one of the two
  places `backdrop::paint` keeps at the frame's start (the album's cover,
  then Premium's colours), not painted later. A page with a background of
  its own says so (`App::page_backdrop`), and Premium's ambient colours
  then stay off.

Playback, sign-in, account changes and the limits on requests are the
same in every look.
