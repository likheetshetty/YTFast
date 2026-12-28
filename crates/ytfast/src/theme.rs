//! YtFast's look: YouTube Music's own colours and sizes (measured from
//! music.youtube.com), or the Premium theme's (charcoal, rounder, with a
//! warm accent), chosen in Settings; the fonts, icons, and the drawing
//! helpers every view uses.

use std::cell::Cell;
use std::sync::Arc;

use egui::{Color32, CornerRadius, FontId, Galley, Rect, Response, Sense, Stroke, Vec2};

/// The looks YTFast can wear (Settings, Theme).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Theme {
    /// YouTube Music's own, measured from music.youtube.com.
    #[default]
    YouTubeMusic,
    /// A charcoal theme with rounder shapes, a pink-red accent, and the
    /// playing song's colours behind the player page.
    Premium,
    /// The playing song's cover, blurred and slowly moving, behind the
    /// whole window, with glass over it (`crate::dynamic`).
    DynamicBackground,
    /// After Better Lyrics' "Apple Music Refine" (ankit008-mishra), drawn
    /// anew in the manner of Apple Music's desktop app: the song's colours
    /// behind every page, one glass, SF Pro (`crate::better_lyrics`).
    AppleMusicRefine,
    /// Better Lyrics' "Glassy Blur" (ankit008-mishra): Dynamic Background's
    /// look (its CSS carries chengggit's Dynamic Background theme), with
    /// Apple Music's lyrics, tabs and cover over it (`views::glassy`).
    GlassyBlur,
    /// Better Lyrics' "Darky" (ankit008-mishra) over YouTube Music's look
    /// (`crate::better_lyrics`).
    Darky,
    BetterYtm,
    Spotifont,
    Lucid,
}

/// The font a look sets its words in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    /// Roboto, YouTube Music's.
    #[default]
    Roboto,
    /// Inter on Roboto's lines (Dynamic Background).
    Inter,
    /// SF Pro Display Bold for bold words and Inter for the rest, on
    /// Roboto's lines (the Better Lyrics looks).
    SfPro,
}

impl Theme {
    pub const ALL: [Self; 9] = [
        Self::YouTubeMusic,
        Self::Premium,
        Self::DynamicBackground,
        Self::AppleMusicRefine,
        Self::GlassyBlur,
        Self::Darky,
        Self::BetterYtm,
        Self::Spotifont,
        Self::Lucid,
    ];

    /// Older looks remain readable so saved settings migrate safely.
    pub const OFFERED: [Self; 8] = [
        Self::YouTubeMusic,
        Self::AppleMusicRefine,
        Self::GlassyBlur,
        Self::BetterYtm,
        Self::DynamicBackground,
        Self::Darky,
        Self::Spotifont,
        Self::Lucid,
    ];

    /// Its ID in Better Lyrics' theme store, for a look from there: how it
    /// is saved (`Settings::store_look`).
    pub fn store_id(self) -> Option<&'static str> {
        match self {
            Self::AppleMusicRefine => Some("apple-music-v3"),
            Self::GlassyBlur => Some("glassy-blur"),
            Self::BetterYtm => Some("wolfthee-theme-bytm"),
            Self::Spotifont => Some("spotifont"),
            Self::Lucid => Some("lucid"),
            Self::Darky => Some("darky"),
            Self::DynamicBackground => Some("dynamic-background"),
            Self::YouTubeMusic | Self::Premium => None,
        }
    }

    /// The look from Better Lyrics' theme store with this ID.
    pub fn from_store_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|look| look.store_id() == Some(id))
    }

    /// The font it sets its words in.
    pub fn face(self) -> Face {
        match self {
            Self::DynamicBackground => Face::Inter,
            Self::AppleMusicRefine | Self::GlassyBlur | Self::Darky | Self::Lucid => Face::SfPro,
            Self::YouTubeMusic | Self::Premium | Self::BetterYtm | Self::Spotifont => Face::Roboto,
        }
    }

    /// Its name, and what it is, as Settings lists it.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::DynamicBackground => (
                "Dynamic Background",
                "The playing song's colours behind everything, under glass",
            ),
            Self::YouTubeMusic => ("YouTube Music", "YouTube Music's own look"),
            Self::Premium => (
                "Premium",
                "Charcoal and rounder, the playing song's colours behind its page",
            ),
            Self::AppleMusicRefine => (
                "Apple Music Refine",
                "The song's colours behind calm glass, with Apple Music's lyrics",
            ),
            Self::GlassyBlur => (
                "Glassy Blur",
                "Better Lyrics' theme: the song's colours, Apple Music's lyrics",
            ),
            Self::BetterYtm => (
                "Better-YTM",
                "Floating controls and lyrics that grow with the music",
            ),
            Self::Spotifont => ("Spotifont", "Rounded artwork and softly fading past lines"),
            Self::Lucid => (
                "Lucid",
                "Glass controls, soft artwork and a cascading lyric blur",
            ),
            Self::Darky => (
                "Darky",
                "Better Lyrics' theme: dark, with Apple's player bar",
            ),
        }
    }
}

thread_local! {
    /// The theme the window is drawn in (set at the start of each frame;
    /// one per thread, so tests on threads of their own do not meet).
    static CURRENT: Cell<Theme> = const { Cell::new(Theme::YouTubeMusic) };
}

/// Draws in `theme` from now on (on this thread).
pub fn set(theme: Theme) {
    CURRENT.set(theme);
}

/// Whether the Premium theme is being drawn.
pub fn premium() -> bool {
    CURRENT.get() == Theme::Premium
}

/// Whether the Dynamic Background theme is being drawn, or Glassy Blur,
/// which is drawn on it: the theme's own CSS carries Dynamic Background's
/// (the cover behind every page, clear bars, glass), and adds Apple
/// Music's lyrics, tabs and cover (`glassy_blur`).
pub fn dynamic() -> bool {
    matches!(CURRENT.get(), Theme::DynamicBackground | Theme::GlassyBlur)
}

/// Whether Better Lyrics' Glassy Blur is being drawn (on Dynamic
/// Background's look, `dynamic`).
pub fn glassy_blur() -> bool {
    CURRENT.get() == Theme::GlassyBlur
}

/// The look being drawn.
pub fn current() -> Theme {
    CURRENT.get()
}

/// Whether Better Lyrics' Apple Music Refine is being drawn.
pub fn apple_refine() -> bool {
    CURRENT.get() == Theme::AppleMusicRefine
}

/// Whether Better Lyrics' Glassy Blur, or Darky (built on it), is being
/// drawn. Glassy Blur is drawn on Dynamic Background's code (`dynamic`),
/// so a check made after `dynamic` reaches Darky only.
pub fn glassy() -> bool {
    matches!(CURRENT.get(), Theme::GlassyBlur | Theme::Darky)
}

/// Whether Better Lyrics' Darky is being drawn.
pub fn darky() -> bool {
    CURRENT.get() == Theme::Darky
}

pub fn better_ytm() -> bool {
    current() == Theme::BetterYtm
}
pub fn lucid() -> bool {
    current() == Theme::Lucid
}
pub fn spotifont() -> bool {
    current() == Theme::Spotifont
}
pub fn catalog_player() -> bool {
    better_ytm() || lucid() || spotifont()
}

/// A theme's colours.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Behind everything (`#030303`).
    pub window: Color32,
    /// The player bar and menus (`#212121`).
    pub panel: Color32,
    /// Buttons, chips, the chosen row: white at 10%.
    pub surface: Color32,
    /// The same, under the pointer: white at 20%.
    pub surface_hover: Color32,
    /// The search box: white at 15%.
    pub field: Color32,
    /// Hairlines between rows: white at 10% (`--ytmusic-divider`).
    pub outline: Color32,
    /// The lines of the frame: the menu's edge and divider, the top bar's
    /// line, the search box's border: white at 15%
    /// (`--ytmusic-guide-divider`).
    pub divider: Color32,
    pub text: Color32,
    /// Second lines: white at 70%.
    pub secondary: Color32,
    /// Quieter text (`#aaaaaa`).
    pub dim: Color32,
    /// What cannot be used: white at 30%.
    pub faint: Color32,
    /// YouTube's red: the progress line.
    pub accent: Color32,
    /// Subscribe's outline.
    pub subscribe: Color32,
    /// A switch that is on.
    pub switch: Color32,
    /// Menus (`#282828`).
    pub menu: Color32,
    /// Errors (`--ytmusic-color-lightred`).
    pub danger: Color32,
    /// Quiet greys: `#909090` (the account circle, a switch that is off),
    /// `#717171` (what cannot be used), `#606060` (a scroll bar's thumb).
    pub quiet: Color32,
    pub disabled: Color32,
    pub thumb: Color32,
    /// The search box's words before anything is typed, and its icons:
    /// white at 50%.
    pub hint: Color32,
    /// Words on grey buttons, and the white of white buttons (`#f1f1f1`).
    pub button: Color32,
    /// Dark words and icons on white (a chosen chip, a white button, a
    /// toast): the window's colour where it is solid, `#030303` where the
    /// window is clear (Dynamic Background, Apple Music Refine).
    pub ink: Color32,
}

/// White at `alpha` (0 to 255), premultiplied as egui wants.
const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// The colours of the theme being drawn: `PALETTE.text` and so on.
pub static PALETTE: CurrentPalette = CurrentPalette;

pub struct CurrentPalette;

impl CurrentPalette {
    pub fn accent(&self) -> Color32 {
        crate::import_theme::active()
            .accent
            .map_or(self.accent, crate::import_theme::color)
    }
    pub fn switch(&self) -> Color32 {
        crate::import_theme::active()
            .accent
            .map_or(self.switch, crate::import_theme::color)
    }
    pub fn window(&self) -> Color32 {
        crate::import_theme::active()
            .background
            .map_or(self.window, crate::import_theme::color)
    }
}

impl std::ops::Deref for CurrentPalette {
    type Target = Palette;

    fn deref(&self) -> &Palette {
        if premium() {
            &PREMIUM
        } else if dynamic() {
            &crate::dynamic::PALETTE
        } else if let Some(palette) = crate::better_lyrics::palette(CURRENT.get()) {
            palette
        } else {
            &YOUTUBE_MUSIC
        }
    }
}

/// The Premium theme's colours: one neutral charcoal behind everything,
/// raised surfaces a little lighter, and a pink-red accent (Apple Music's
/// red, which sits well beside the red logo).
const PREMIUM: Palette = Palette {
    window: Color32::from_rgb(0x11, 0x11, 0x13),
    panel: Color32::from_rgb(0x1c, 0x1c, 0x1f),
    surface: white(18),
    surface_hover: white(32),
    field: Color32::from_rgb(0x24, 0x24, 0x28),
    outline: white(24),
    divider: white(16),
    text: Color32::from_rgb(0xf5, 0xf5, 0xf7),
    secondary: Color32::from_rgb(0xae, 0xae, 0xb4),
    dim: Color32::from_rgb(0x8e, 0x8e, 0x93),
    faint: white(77),
    accent: Color32::from_rgb(0xfa, 0x2d, 0x48),
    subscribe: Color32::from_rgb(0xfa, 0x2d, 0x48),
    switch: Color32::from_rgb(0xfa, 0x2d, 0x48),
    menu: Color32::from_rgb(0x26, 0x26, 0x2a),
    danger: Color32::from_rgb(0xff, 0x4e, 0x45),
    quiet: Color32::from_rgb(0x90, 0x90, 0x90),
    disabled: Color32::from_rgb(0x71, 0x71, 0x71),
    thumb: Color32::from_rgb(0x60, 0x60, 0x60),
    hint: white(128),
    button: Color32::from_rgb(0xf1, 0xf1, 0xf1),
    ink: Color32::from_rgb(0x11, 0x11, 0x13),
};

/// YouTube Music's colours.
const YOUTUBE_MUSIC: Palette = Palette {
    window: Color32::from_rgb(0x03, 0x03, 0x03),
    panel: Color32::from_rgb(0x21, 0x21, 0x21),
    surface: white(26),
    surface_hover: white(51),
    field: white(38),
    outline: white(26),
    divider: white(38),
    text: Color32::from_rgb(0xff, 0xff, 0xff),
    secondary: white(179),
    dim: Color32::from_rgb(0xaa, 0xaa, 0xaa),
    faint: white(77),
    accent: Color32::from_rgb(0xff, 0x00, 0x00),
    subscribe: Color32::from_rgb(0xff, 0x55, 0x77),
    switch: Color32::from_rgb(0x3e, 0xa6, 0xff),
    menu: Color32::from_rgb(0x28, 0x28, 0x28),
    danger: Color32::from_rgb(0xff, 0x4e, 0x45),
    quiet: Color32::from_rgb(0x90, 0x90, 0x90),
    disabled: Color32::from_rgb(0x71, 0x71, 0x71),
    thumb: Color32::from_rgb(0x60, 0x60, 0x60),
    hint: white(128),
    button: Color32::from_rgb(0xf1, 0xf1, 0xf1),
    ink: Color32::from_rgb(0x03, 0x03, 0x03),
};

// YouTube Music's look and Dynamic Background lay the window out alike,
// so nothing moves between them; Premium has a layout of its own (the
// owner's word, 11 October 2026), roomier, whose sizes follow here.

/// The bar across the top: 64 (Premium 72).
pub fn top_bar_height() -> f32 {
    if premium() {
        72.0
    } else if darky() {
        56.0
    } else {
        64.0
    }
}

/// The player bar: 72 (Premium 96, floating inside it).
pub fn player_bar_height() -> f32 {
    if current() == Theme::BetterYtm {
        return 96.;
    }
    if premium() {
        96.0
    } else if darky() {
        64.0
    } else {
        72.0
    }
}

/// The menu on the left, open (240, Premium 220) and closed.
pub fn guide_width() -> f32 {
    if premium() { 220.0 } else { 240.0 }
}
pub const GUIDE_MINI_WIDTH: f32 = 72.0;

/// The room YouTube Music leaves for a browser's scroll bar
/// (`--ytmusic-scrollbar-width`). YTFast has no such bar, but keeps the
/// room, so that every width is YouTube Music's at the same window width;
/// the page's own scroll bar floats in it.
const SCROLL_BAR: f32 = 12.0;

/// Both store themes centre the page without a scrollbar offset.
/// Refine retains the narrower shelf width, Glassy Blur uses all of it.
pub fn centring_room() -> f32 {
    if apple_refine() || glassy_blur() {
        0.0
    } else {
        SCROLL_BAR
    }
}

/// Where a page's content stands, as YouTube Music places it
/// (`--ytmusic-content-width`, centred): 828 wide from 100 in at 1280 with
/// the menu open, 996 with it closed (measured).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// The window's width, which picks YouTube Music's breakpoints.
    pub window: f32,
    /// From the page area's left edge to the content's.
    pub left: f32,
    /// The content's width.
    pub width: f32,
}

impl Grid {
    /// For a window `window` wide whose page area (the window less the
    /// menu) is `area` wide.
    pub fn new(window: f32, area: f32) -> Self {
        // Premium: even margins (56 from a window 1364 wide, 40 from 1150,
        // else 24), at most 1440 wide.
        if premium() {
            let margin = if window >= 1364.0 {
                56.0
            } else if window >= 1150.0 {
                40.0
            } else {
                24.0
            };
            let width = (area - margin * 2.0 - SCROLL_BAR).min(1440.0);
            return Self::centred(window, area, width);
        }
        // Glassy Blur hides Chrome's scrollbar, freeing the full shelf width.
        let gutter = if glassy_blur() { 0.0 } else { SCROLL_BAR };
        let width = if window >= 1150.0 {
            (area - 200.0 - gutter).min(1478.0)
        } else if window >= 616.0 {
            area - 112.0 - gutter
        } else {
            window - 32.0
        };
        Self::centred(window, area, width)
    }

    /// Search's results: a narrower column (`--ytmusic-search-width`), 860
    /// wide from 1150, 720 from 936, 560 below.
    pub fn search(window: f32, area: f32) -> Self {
        let most: f32 = if window >= 1150.0 {
            860.0
        } else if window >= 936.0 {
            720.0
        } else {
            560.0
        };
        let width = if premium() {
            most.min(Self::new(window, area).width)
        } else if window >= 616.0 {
            most.min(area - 112.0 - SCROLL_BAR)
        } else {
            window - 32.0
        };
        Self::centred(window, area, width)
    }

    fn centred(window: f32, area: f32, width: f32) -> Self {
        let width = width.max(0.0);
        Self {
            window,
            left: ((area - centring_room() - width) / 2.0).max(0.0),
            width,
        }
    }

    /// A card's side and the space between cards, in a shelf `width` wide
    /// (the content, or an album's column), as YouTube Music's `carousel`
    /// rules size them (measured from 960 to 1920 wide): from 1150 wide a
    /// whole number of cards fill the shelf, 5 (6 from 1364) with 24
    /// between; narrower, cards are 180 with 16 between, and the shelf is
    /// cut at its edge. Beside an album's or playlist's header the cards
    /// are small, 160 (`COLLECTION_STYLE_ITEM_SIZE_SMALL`), 16 apart (24
    /// from 1364), and the shelf is cut at its edge (measured at 1280).
    pub fn cards(&self, width: f32, beside_header: bool) -> (f32, f32) {
        if beside_header {
            return (160.0, if self.window >= 1364.0 { 24.0 } else { 16.0 });
        }
        // Premium: covers near 180-220, as many whole ones as fit, 20 apart.
        if premium() {
            let gap = 20.0;
            let across = ((width + gap) / 200.0).floor().clamp(1.0, 7.0);
            return ((width - (across - 1.0) * gap) / across, gap);
        }
        let across: f32 = if self.window >= 1364.0 {
            6.0
        } else if self.window >= 1150.0 {
            5.0
        } else if self.window >= 616.0 {
            return (180.0, 16.0);
        } else {
            return (160.0, 16.0);
        };
        ((width - (across - 1.0) * 24.0) / across, 24.0)
    }

    /// The width of a column of songs in a shelf that scrolls sideways
    /// (Quick picks, Trending), with its padding of 8 each side: 436 under
    /// 1364 (measured at 1280), else a third of the shelf.
    pub fn song_column(&self, width: f32) -> f32 {
        // Premium: one, two or three columns, by the room there is.
        if premium() {
            let across = if width >= 1100.0 {
                3.0
            } else if width >= 650.0 {
                2.0
            } else {
                1.0
            };
            return ((width - (across - 1.0) * 24.0) / across).max(0.0);
        }
        if self.window >= 1364.0 {
            (width - 96.0) / 3.0 + 16.0
        } else if self.window >= 616.0 {
            436.0
        } else {
            (width - 12.0).min(420.0) + 16.0
        }
    }

    /// The space between those columns.
    pub fn song_column_gap(&self) -> f32 {
        if self.window >= 1150.0 { 24.0 } else { 16.0 }
    }

    /// The space above a shelf's title (`--ytmusic-header-padding`).
    pub fn above_title(&self) -> f32 {
        if premium() {
            24.0
        } else if self.window >= 1150.0 {
            32.0
        } else {
            16.0
        }
    }

    /// The space after each shelf but the last
    /// (`--ytmusic-divider-height`).
    pub fn between_shelves(&self) -> f32 {
        if premium() {
            32.0
        } else if self.window >= 616.0 {
            24.0
        } else {
            16.0
        }
    }
}

/// The space under a page's last row (`--ytmusic-base-page-padding-bottom`;
/// Premium 48).
pub fn page_foot() -> f32 {
    if premium() { 48.0 } else { 112.0 }
}

/// YouTube Music's `--ytmusic-responsive-font-size`: 14, and 16 from a
/// window 1364 wide (Premium: 15 from 1150). Cards, song rows, Up next,
/// the player bar's song and the suggestions take it; their lines are 1.2
/// times as tall.
pub fn responsive(window: f32) -> f32 {
    if premium() {
        if window >= 1150.0 { 15.0 } else { 14.0 }
    } else if window >= 1364.0 {
        16.0
    } else {
        14.0
    }
}

/// [`responsive`] for the window `ui` is in.
pub fn text_size(ui: &egui::Ui) -> f32 {
    responsive(ui.ctx().content_rect().width())
}

/// YouTube Music's large titles (`display-1`: shelves, pages, an album's
/// or an artist's name) in a window `window` wide: 24 under 1150, 28 to
/// 1363 (measured at 1280), 34 to 1577, 45 from 1578 (Premium: 28, 36
/// from 1150).
pub fn display1(window: f32) -> f32 {
    if premium() {
        return if window >= 1150.0 { 36.0 } else { 28.0 };
    }
    if window >= 1578.0 {
        45.0
    } else if window >= 1364.0 {
        34.0
    } else if window >= 1150.0 {
        28.0
    } else {
        24.0
    }
}

/// Its smaller titles (`display-2`: lists such as Top songs, the top
/// result's name, dialogs): 20 under 1150, 24 from.
pub fn display2(window: f32) -> f32 {
    let wide = if premium() { 22.0 } else { 24.0 };
    if window >= 1150.0 { wide } else { 20.0 }
}

fastframe_icons::icons! {
    /// Every icon the window draws: YouTube Music's own (its web page's
    /// icons, from fonts.gstatic.com, each named after the icon YouTube
    /// names for that place: TAB_HOME, MIX, QUEUE_PLAY_NEXT...), drawn at
    /// 24, with the 18 design YouTube draws in menus where it has one
    /// ([`Icon::small`]). Radar's is YTFast's own.
    pub enum Icon {
        prefix: "ytfast-icon-",
        directory: "../assets/icons/",
        Menu => "menu",
        /// The menu's three: an outline, filled for the page showing
        /// (YouTube Music's TAB_HOME, TAB_EXPLORE, TAB_BOOKMARK).
        Home => "home",
        HomeFilled => "home-fill",
        Explore => "explore",
        ExploreFilled => "explore-fill",
        Library => "bookmark",
        /// YTFast's own fourth: Radar's.
        Radar => "radar",
        RadarFilled => "radar-fill",
        Search => "search",
        Close => "close",
        /// The top bar's back and forward.
        NavBack => "arrow-back",
        NavForward => "arrow-forward",
        /// A shelf's arrows, and the top result's.
        Back => "chevron-left",
        Forward => "chevron-right",
        Play => "play",
        Pause => "pause",
        SkipBack => "skip-previous",
        SkipForward => "skip-next",
        /// Shuffle and repeat, filled while on (YouTube Music's
        /// SHUFFLE_FILLED and LOOP_ACTIVE); one song repeating is LOOP_ONE.
        Shuffle => "shuffle",
        ShuffleOn => "shuffle-fill",
        Repeat => "repeat",
        RepeatOn => "repeat-fill",
        RepeatOne => "repeat-one",
        Volume => "volume",
        Muted => "volume-off",
        ThumbsUp => "thumb-up",
        ThumbsUpFilled => "thumb-up-fill",
        ThumbsDown => "thumb-down",
        ThumbsDownFilled => "thumb-down-fill",
        MoreVertical => "more-vert",
        Plus => "add",
        Check => "check",
        Pin => "pin",
        /// The "Pinned" badge (a card's, Liked Music's in the menu).
        PinFilled => "pin-fill",
        /// A cover still on its way.
        Music => "music-note",
        // Menus' icons, each the icon YouTube names for that entry (MIX,
        // QUEUE_PLAY_NEXT, ADD_TO_REMOTE_QUEUE...).
        Mix => "mix",
        PlayNext => "queue-play-next",
        AddToQueue => "add-to-queue",
        SaveToPlaylist => "playlist-add",
        Album => "album",
        Artist => "artist",
        Share => "share",
        SavedToLibrary => "bookmark-fill",
        RemoveFromQueue => "remove-from-queue",
        RemoveFromPlaylist => "playlist-remove",
        Edit => "edit",
        Delete => "delete",
        // Explore's three buttons (MUSIC_NEW_RELEASE, TRENDING_UP,
        // STICKER_EMOTICON).
        NewReleases => "new-releases",
        Charts => "trending-up",
        Moods => "mood",
        History => "history",
        Settings => "settings",
        LogOut => "logout",
        /// A newer YTFast: the top bar's Update badge (DOWNLOAD).
        Update => "download",
        // A playlist's privacy (PUBLIC, LINK, LOCK), and a menu's arrow.
        Public => "public",
        Link => "link",
        Lock => "lock",
        DropDown => "arrow-drop-down",
        /// YouTube's "E" for explicit (MUSIC_EXPLICIT_BADGE).
        Explicit => "explicit",
        /// A sort button's chevron.
        ExpandMore => "expand-more",
        /// A playlist's Sort.
        Sort => "sort",
        /// A vote for a playlist's song (YTFast's own drawings), filled for
        /// the listener's own.
        VoteUp => "vote-up",
        VoteUpFilled => "vote-up-fill",
        VoteDown => "vote-down",
        VoteDownFilled => "vote-down-fill",
        /// "Still love it", as Radar is tuned (YTFast's own drawing).
        Heart => "heart-fill",
        /// The lyrics stage (YTFast's own drawing).
        Stage => "stage",
        /// Radar's "Not interested" (YouTube's NOT_INTERESTED).
        NotInterested => "block",
        /// "Unpin from Listen again" (KEEP_OFF; "Pin" is KEEP, `Pin`).
        Unpin => "keep-off",
        /// "View song credits" (PEOPLE_GROUP).
        Credits => "group",
        /// "Remove from history" (REMOVE_FROM_HISTORY).
        RemoveFromHistory => "delete-history",
        /// "Don't recommend artist" (REMOVE_CIRCLE).
        NotRecommended => "do-not-disturb-on",
        /// Up next's "Dismiss queue" (DISMISS_QUEUE).
        DismissQueue => "clear-all",
        /// An artist's "Subscribe" and "Unsubscribe" (SUBSCRIBE).
        Subscribe => "subscriptions",
        /// Glassy Blur's tabs on the player page: Up next's three lines,
        /// Lyrics' quotes and Related's infinity (the theme's own, from its
        /// CSS).
        GlassyQueue => "glassy-queue",
        GlassyLyrics => "glassy-lyrics",
        GlassyRelated => "glassy-related",
        /// Glassy Blur's menu on the left: Apple Music's grids for Explore
        /// and Library, and a playlist's note before each playlist.
        GlassyExplore => "glassy-explore",
        GlassyLibrary => "glassy-library",
        GlassyPlaylist => "glassy-playlist",
        // The 18 designs YouTube draws at 18 (menus, the search box):
        // drawn in place of the 24 ones by `paint_icon` ([`Icon::small`]).
        Library18 => "bookmark-18",
        SavedToLibrary18 => "bookmark-fill-18",
        Search18 => "search-18",
        Close18 => "close-18",
        Forward18 => "chevron-right-18",
        Play18 => "play-18",
        Shuffle18 => "shuffle-18",
        ThumbsUp18 => "thumb-up-18",
        ThumbsUpFilled18 => "thumb-up-fill-18",
        ThumbsDown18 => "thumb-down-18",
        MoreVertical18 => "more-vert-18",
        Plus18 => "add-18",
        Check18 => "check-18",
        Pin18 => "pin-18",
        Unpin18 => "keep-off-18",
        Mix18 => "mix-18",
        SaveToPlaylist18 => "playlist-add-18",
        Album18 => "album-18",
        Artist18 => "artist-18",
        Share18 => "share-18",
        RemoveFromQueue18 => "remove-from-queue-18",
        RemoveFromPlaylist18 => "playlist-remove-18",
        Edit18 => "edit-18",
        Delete18 => "delete-18",
        Settings18 => "settings-18",
        LogOut18 => "logout-18",
        Link18 => "link-18",
        Lock18 => "lock-18",
        DropDown18 => "arrow-drop-down-18",
        ExpandMore18 => "expand-more-18",
        Sort18 => "sort-18",
        NotInterested18 => "block-18",
        Credits18 => "group-18",
        RemoveFromHistory18 => "delete-history-18",
        NotRecommended18 => "do-not-disturb-on-18",
        DismissQueue18 => "clear-all-18",
        Update18 => "download-18",
    }
}

impl Icon {
    /// The design YouTube draws at 18 and under (menus, the search box),
    /// where it has one: the 24 design made smaller, fitted to 18's own
    /// pixels. The icon itself otherwise (YouTube draws Play next's and Add
    /// to queue's 24 designs at 18).
    pub fn small(self) -> Self {
        match self {
            Self::Library => Self::Library18,
            Self::SavedToLibrary => Self::SavedToLibrary18,
            Self::Search => Self::Search18,
            Self::Close => Self::Close18,
            Self::Forward => Self::Forward18,
            Self::Play => Self::Play18,
            Self::Shuffle => Self::Shuffle18,
            Self::ThumbsUp => Self::ThumbsUp18,
            Self::ThumbsUpFilled => Self::ThumbsUpFilled18,
            Self::ThumbsDown => Self::ThumbsDown18,
            Self::MoreVertical => Self::MoreVertical18,
            Self::Plus => Self::Plus18,
            Self::Check => Self::Check18,
            Self::Pin => Self::Pin18,
            Self::Unpin => Self::Unpin18,
            Self::Mix => Self::Mix18,
            Self::SaveToPlaylist => Self::SaveToPlaylist18,
            Self::Album => Self::Album18,
            Self::Artist => Self::Artist18,
            Self::Share => Self::Share18,
            Self::RemoveFromQueue => Self::RemoveFromQueue18,
            Self::RemoveFromPlaylist => Self::RemoveFromPlaylist18,
            Self::Edit => Self::Edit18,
            Self::Delete => Self::Delete18,
            Self::Settings => Self::Settings18,
            Self::LogOut => Self::LogOut18,
            Self::Link => Self::Link18,
            Self::Lock => Self::Lock18,
            Self::DropDown => Self::DropDown18,
            Self::ExpandMore => Self::ExpandMore18,
            Self::Sort => Self::Sort18,
            Self::NotInterested => Self::NotInterested18,
            Self::Credits => Self::Credits18,
            Self::RemoveFromHistory => Self::RemoveFromHistory18,
            Self::NotRecommended => Self::NotRecommended18,
            Self::DismissQueue => Self::DismissQueue18,
            Self::Update => Self::Update18,
            other => other,
        }
    }
}

/// egui's own colours, from the theme being drawn. Call again when the
/// theme changes.
pub fn restyle(ctx: &egui::Context) {
    let p = *PALETTE;
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.panel_fill = PALETTE.window();
        v.window_fill = p.menu;
        v.window_stroke = Stroke::NONE;
        // egui's own hard, dark shadow lay under every tooltip. What has a
        // shadow here says so itself.
        v.popup_shadow = egui::Shadow::NONE;
        v.window_shadow = egui::Shadow::NONE;
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = p.surface;
        v.faint_bg_color = p.panel;
        v.override_text_color = Some(p.text);
        v.hyperlink_color = p.text;
        // A browser's: a thin white caret, and selected words on YouTube's
        // blue.
        v.selection.bg_fill = p.switch.gamma_multiply(0.4);
        v.selection.stroke = Stroke::new(1.0, p.text);
        v.text_cursor.stroke = Stroke::new(1.0, p.text);
        v.widgets.noninteractive.bg_fill = p.panel;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.outline);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.secondary);
        v.widgets.inactive.bg_fill = p.surface;
        v.widgets.inactive.weak_bg_fill = p.surface;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.hovered.bg_fill = p.surface_hover;
        v.widgets.hovered.weak_bg_fill = p.surface_hover;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.active.bg_fill = p.surface_hover;
        v.widgets.active.weak_bg_fill = p.surface_hover;
        v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
    });
}

/// Sets up fonts, icons and egui's colours in a window, with fonts of its
/// own: the tests' windows.
#[cfg(test)]
pub fn install(ctx: &egui::Context) -> ScriptFonts {
    let mut fonts = ScriptFonts::new();
    install_in(ctx, &mut fonts);
    fonts
}

/// Sets up fonts, icons and egui's colours in a window. Every window needs
/// it: one closed while YTFast keeps playing goes with all it held, and the
/// next is new. `fonts` come from the window before, so the fonts for other
/// scripts come back when they were needed (see [`ScriptFonts`]).
pub fn install_in(ctx: &egui::Context, fonts: &mut ScriptFonts) {
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);

    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.slider_rail_height = 4.0;
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
    });
    restyle(ctx);
    // fastframe-text's rendering settings, after the visuals.
    let rendering = fonts.rendering;
    ctx.all_styles_mut(|style| rendering.apply_to_visuals(&mut style.visuals));
    fonts.attach(ctx);
}

/// Inter at every weight and egui's own fonts (emoji among them), and with
/// `scripts` the computer's fonts for the scripts Inter does not draw.
/// Roboto goes in front of Inter, unless `face` says Inter (the Dynamic
/// Background theme sets everything in Inter, on Roboto's lines). The
/// Better Lyrics looks take Inter on Roboto's lines too, with SF Pro in
/// front of it for bold words.
///
/// The lyrics stage's own are always there (`stage_fonts`), `heavy` with
/// the computer's heavy Japanese letters.
fn font_definitions(
    rendering: fastframe_text::TextRendering,
    scripts: bool,
    face: Face,
    heavy: bool,
) -> egui::FontDefinitions {
    let mut fonts = fastframe_fonts::FontSetup::default()
        .companion("noto-emoji", noto_emoji())
        .system_fallbacks(scripts)
        .definitions();
    match face {
        Face::Inter => on_robotos_lines(&mut fonts),
        Face::Roboto => roboto(&mut fonts),
        Face::SfPro => {
            on_robotos_lines(&mut fonts);
            sf_pro(&mut fonts);
        }
    }
    stage_fonts(&mut fonts, heavy);
    rendering.apply_to(&mut fonts);
    fonts
}

/// The letters a song has on the lyrics stage: open fonts from Google Fonts
/// (THIRD-PARTY-NOTICES.txt), and the look's own bold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letters {
    /// The look's own bold, which has every script.
    Plain,
    /// The same, with the computer's heavy Japanese letters behind it once
    /// they are there ([`ScriptFonts::want_heavy`]): its others are a regular
    /// weight.
    Heavy,
    /// Bebas Neue, narrow capitals.
    Tall,
    /// Anton, heavy.
    Loud,
    /// Lilita One, soft and round.
    Round,
    /// DM Serif Display, slanted.
    Fine,
    /// Shrikhand, a fat slanted hand of the seventies.
    Groovy,
    /// Caprasimo, a serif with everything rounded.
    Soft,
    /// Righteous, an old cinema's.
    Retro,
    /// Bowlby One, as fat as they come.
    Fat,
    /// Pacifico, a surfer's joined hand.
    Script,
    /// Bungee, a shop's sign.
    Sign,
    /// Bangers, a comic's.
    Comic,
    /// Abril Fatface, a fashion magazine's.
    Fashion,
    /// Knewave, a wet brush.
    Brush,
    /// Audiowide, a synthesizer's.
    Synth,
    /// Dela Gothic One, heavy Japanese.
    Block,
    /// Yusei Magic, Japanese with a marker.
    Marker,
}

impl Letters {
    /// Each letter lies over the next one's start, to join it.
    pub fn joined(self) -> bool {
        self == Self::Script
    }

    /// Each but the plain ones, with its font.
    pub const FONTS: [(Self, &[u8]); 16] = [
        (
            Self::Tall,
            include_bytes!("../assets/fonts/BebasNeue-Regular.ttf"),
        ),
        (
            Self::Loud,
            include_bytes!("../assets/fonts/Anton-Regular.ttf"),
        ),
        (
            Self::Round,
            include_bytes!("../assets/fonts/LilitaOne-Regular.ttf"),
        ),
        (
            Self::Fine,
            include_bytes!("../assets/fonts/DMSerifDisplay-Italic.ttf"),
        ),
        (
            Self::Groovy,
            include_bytes!("../assets/fonts/Shrikhand-Regular.ttf"),
        ),
        (
            Self::Soft,
            include_bytes!("../assets/fonts/Caprasimo-Regular.ttf"),
        ),
        (
            Self::Retro,
            include_bytes!("../assets/fonts/Righteous-Regular.ttf"),
        ),
        (
            Self::Fat,
            include_bytes!("../assets/fonts/BowlbyOne-Regular.ttf"),
        ),
        (
            Self::Script,
            include_bytes!("../assets/fonts/Pacifico-Regular.ttf"),
        ),
        (
            Self::Sign,
            include_bytes!("../assets/fonts/Bungee-Regular.ttf"),
        ),
        (
            Self::Comic,
            include_bytes!("../assets/fonts/Bangers-Regular.ttf"),
        ),
        (
            Self::Fashion,
            include_bytes!("../assets/fonts/AbrilFatface-Regular.ttf"),
        ),
        (
            Self::Brush,
            include_bytes!("../assets/fonts/Knewave-Regular.ttf"),
        ),
        (
            Self::Synth,
            include_bytes!("../assets/fonts/Audiowide-Regular.ttf"),
        ),
        (
            Self::Block,
            include_bytes!("../assets/fonts/DelaGothicOne-Regular.ttf"),
        ),
        (
            Self::Marker,
            include_bytes!("../assets/fonts/YuseiMagic-Regular.ttf"),
        ),
    ];

    fn family(self) -> egui::FontFamily {
        match self {
            Self::Plain => fastframe_fonts::Weight::Bold.family(),
            Self::Heavy => heavy_kana_family(),
            _ => egui::FontFamily::Name(format!("stage-{self:?}").into()),
        }
    }

    /// How much larger they are set to look as large as the others: narrow ones,
    /// and ones with low small letters.
    pub fn size(self) -> f32 {
        match self {
            Self::Tall => 1.30,
            Self::Comic => 1.22,
            Self::Loud | Self::Script => 1.12,
            Self::Fine | Self::Fashion => 1.08,
            Self::Fat | Self::Sign => 0.94,
            _ => 1.0,
        }
    }

    /// How far a row is from the next, in their size.
    pub fn row(self) -> f32 {
        match self {
            // (Its loops go far up and down.)
            Self::Script => 1.32,
            Self::Tall => 0.96,
            _ => 1.10,
        }
    }

    /// What small words beside them are written with.
    pub fn small(self) -> Self {
        match self {
            Self::Heavy | Self::Block | Self::Marker => Self::Heavy,
            _ => Self::Plain,
        }
    }

    /// With what stands behind them for a letter they lack.
    pub fn font(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }
}

fn heavy_kana_family() -> egui::FontFamily {
    egui::FontFamily::Name("heavy-kana".into())
}

fn stage_fonts(fonts: &mut egui::FontDefinitions, heavy: bool) {
    let mut kana = fonts.families[&fastframe_fonts::Weight::Bold.family()].clone();
    // (Hiragino on a Mac, Yu Gothic or Meiryo on Windows.)
    let read = || {
        let windows = std::env::var("WINDIR").unwrap_or_default();
        [
            "/System/Library/Fonts/ヒラギノ角ゴシック W7.ttc".to_owned(),
            format!("{windows}\\Fonts\\YuGothB.ttc"),
            format!("{windows}\\Fonts\\meiryob.ttc"),
        ]
        .into_iter()
        .find_map(|file| std::fs::read(file).ok())
    };
    if let Some(bytes) = heavy.then(read).flatten() {
        let data = egui::FontData::from_owned(bytes);
        fonts.font_data.insert("heavy-kana".into(), Arc::new(data));
        kana.insert(1.min(kana.len()), "heavy-kana".into());
    }
    for (letters, bytes) in Letters::FONTS {
        let name = format!("stage-{letters:?}");
        let data = egui::FontData::from_static(bytes);
        fonts.font_data.insert(name.clone(), Arc::new(data));
        let behind = std::iter::once(name).chain(kana.iter().cloned());
        fonts.families.insert(letters.family(), behind.collect());
    }
    fonts.families.insert(heavy_kana_family(), kana);
}

/// Apple's SF Pro Display Bold for the Better Lyrics looks' bold words
/// (semibold and bold: titles, headings, the lyrics), on Roboto's line
/// heights as Inter is for Dynamic Background (a web page keeps the line
/// heights its styles set, whatever the font), in front of Inter; Inter
/// and the rest stay behind it for any letter it lacks. The themes set
/// every word in this one face (their `MySanFrancisco`), so a song's
/// artists weighed as much as its name and nothing stood out: regular and
/// medium words are Inter's, the nearest open font to SF Pro (Apple's
/// lighter faces are not shipped). Apple's font, for the owner's own use
/// only (THIRD-PARTY-NOTICES.txt). Made once, the first time it is worn.
fn sf_pro(fonts: &mut egui::FontDefinitions) {
    static SF_PRO: &[u8] = include_bytes!("../assets/fonts/SF-Pro-Display-Bold.otf");
    static LINED: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    let data: &'static [u8] = LINED
        .get_or_init(|| with_line_box_of(SF_PRO, ROBOTO_REGULAR))
        .as_deref()
        .unwrap_or(SF_PRO);
    fonts.font_data.insert(
        "sf-pro-display-bold".to_owned(),
        Arc::new(egui::FontData::from_static(data)),
    );
    for weight in [
        fastframe_fonts::Weight::SemiBold,
        fastframe_fonts::Weight::Bold,
    ] {
        fonts
            .families
            .entry(weight.family())
            .or_default()
            .insert(0, "sf-pro-display-bold".to_owned());
    }
}

/// Roboto, YouTube Music's font, at its regular weight.
static ROBOTO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");

/// Google's Noto Emoji 3.002, in one colour as egui draws every emoji, at
/// its regular weight (made from its variable font, 887 KB): emoji up to
/// Unicode 15, such as 🪔 (2019), which egui's own emoji font (older) drew
/// as empty boxes in shelf titles. Behind the interface font, ahead of
/// egui's own; drawn at 0.81 of the size, as egui draws its own.
fn noto_emoji() -> Arc<egui::FontData> {
    static NOTO_EMOJI: &[u8] = include_bytes!("../assets/fonts/NotoEmoji-Regular.ttf");
    Arc::new(
        egui::FontData::from_static(NOTO_EMOJI).tweak(egui::FontTweak {
            scale: 0.81,
            ..Default::default()
        }),
    )
}

/// Inter on Roboto's lines, for the Dynamic Background theme: the same
/// letters, with Roboto's ascent, descent and line gap written into its
/// tables, so every line of text is as tall, and sits on the same
/// baseline, as in the other looks. Inter's own lines are a little taller
/// (1.21 of the size, Roboto's 1.17), which moved Settings' rows down by
/// up to 26 as the look changed. A web page does the same: its styles set
/// the line height, whatever the font. Made once, the first time it is
/// worn (Inter's 880 KB, copied).
fn on_robotos_lines(fonts: &mut egui::FontDefinitions) {
    static INTER: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    let Some(inter) = INTER
        .get_or_init(|| with_line_box_of(fastframe_fonts::INTER, ROBOTO_REGULAR))
        .as_deref()
    else {
        log::warn!("Inter's tables could not be read; its own line heights stay");
        return;
    };
    for weight in fastframe_fonts::Weight::ALL {
        if let Some(data) = fonts.font_data.get_mut(weight.name()) {
            Arc::make_mut(data).font = std::borrow::Cow::Borrowed(inter);
        }
    }
}

/// `font` (a TrueType or OpenType file) with the line box of `like`: the
/// ascent, descent and line gap egui reads, written in `font`'s units into
/// both places a font keeps them (`hhea`, and `OS/2`'s typographic ones,
/// which a font may ask to be read instead). None when a table is missing.
fn with_line_box_of(font: &[u8], like: &[u8]) -> Option<Vec<u8>> {
    let units = f32::from(units_per_em(font)?);
    let values = line_box(like)?.map(|em| ((em * units).round() as i16).to_be_bytes());
    let mut font = font.to_vec();
    for (tag, at) in [(*b"hhea", 4), (*b"OS/2", 68)] {
        let start = table(&font, tag)?.start + at;
        for (n, value) in values.iter().enumerate() {
            font.get_mut(start + 2 * n..start + 2 * n + 2)?
                .copy_from_slice(value);
        }
    }
    Some(font)
}

/// The ascent, descent and line gap egui reads from `font`, in ems:
/// `OS/2`'s typographic ones when the font asks for them (bit 7 of its
/// fsSelection), else `hhea`'s.
fn line_box(font: &[u8]) -> Option<[f32; 3]> {
    let units = f32::from(units_per_em(font)?);
    let os2 = table(font, *b"OS/2");
    let typographic = os2
        .as_ref()
        .and_then(|os2| big_endian_u16(font, os2.start + 62))
        .is_some_and(|flags| flags & 0x80 != 0);
    let start = match os2 {
        Some(os2) if typographic => os2.start + 68,
        _ => table(font, *b"hhea")?.start + 4,
    };
    let value = |n: usize| {
        let bytes = font.get(start + 2 * n..start + 2 * n + 2)?;
        Some(f32::from(i16::from_be_bytes([bytes[0], bytes[1]])) / units)
    };
    Some([value(0)?, value(1)?, value(2)?])
}

/// A font's units per em (its `head` table).
fn units_per_em(font: &[u8]) -> Option<u16> {
    big_endian_u16(font, table(font, *b"head")?.start + 18)
}

/// Where the table `tag` sits in `font`, from the file's table directory.
fn table(font: &[u8], tag: [u8; 4]) -> Option<std::ops::Range<usize>> {
    let count = usize::from(big_endian_u16(font, 4)?);
    (0..count).find_map(|n| {
        let record = font.get(12 + 16 * n..28 + 16 * n)?;
        let number = |at: usize| {
            u32::from_be_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
                as usize
        };
        (record[..4] == tag).then(|| number(8)..number(8) + number(12))
    })
}

fn big_endian_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let pair = bytes.get(at..at + 2)?;
    Some(u16::from_be_bytes([pair[0], pair[1]]))
}

/// YouTube Music's font, Roboto, first at each weight; Inter (and the
/// computer's fonts for other scripts) stay behind it for any letter
/// Roboto lacks. YouTube Music's big titles are in YouTube Sans, which
/// may not be shipped: Roboto Bold stands in for it, as it does on
/// YouTube Music itself (its next choice in every such rule).
fn roboto(fonts: &mut egui::FontDefinitions) {
    use fastframe_fonts::Weight;
    for (name, bytes, weight) in [
        ("roboto", ROBOTO_REGULAR, Weight::Regular),
        (
            "roboto-medium",
            include_bytes!("../assets/fonts/Roboto-Medium.ttf").as_slice(),
            Weight::Medium,
        ),
        (
            "roboto-bold",
            include_bytes!("../assets/fonts/Roboto-Bold.ttf").as_slice(),
            Weight::Bold,
        ),
    ] {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
        fonts
            .families
            .entry(weight.family())
            .or_default()
            .insert(0, name.to_owned());
    }
}

/// The fonts for the scripts Inter does not draw (Chinese, Japanese,
/// Korean, Arabic, the Indian scripts...) are the computer's own, read
/// whole into memory: about 60 MB on Windows. They are added only once some
/// words need them, so a library in Latin letters never pays for them.
/// They outlive the window: with none open (YTFast playing on, closed),
/// the characters seen are kept for the next, and fonts wanted before are
/// added to it again.
pub struct ScriptFonts {
    /// The window's egui, while one is open.
    ctx: Option<egui::Context>,
    rendering: fastframe_text::TextRendering,
    state: Loading,
    /// Characters seen that Inter and egui's own fonts may not draw, to
    /// look up in them (see [`ScriptFonts::check`]).
    unsure: std::collections::BTreeSet<char>,
    /// The font in front (see [`ScriptFonts::set_face`]).
    face: Face,
    /// The lyrics stage was opened: with them, heavy Japanese letters.
    heavy: bool,
}

enum Loading {
    NotWanted,
    /// Being read, on a thread of their own (a fraction of a second).
    Reading(std::sync::mpsc::Receiver<egui::FontDefinitions>),
    /// In the window; with no window open, wanted by the next.
    Added,
}

/// The most characters kept to look up; past it, the fonts are read.
const MAX_UNSURE: usize = 256;

impl Default for ScriptFonts {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptFonts {
    /// No fonts for other scripts yet, and no window.
    pub fn new() -> Self {
        Self {
            ctx: None,
            rendering: fastframe_text::detect(),
            state: Loading::NotWanted,
            unsure: std::collections::BTreeSet::new(),
            face: Face::Roboto,
            heavy: false,
        }
    }

    /// The lyrics stage opened: once the fonts for other scripts are wanted
    /// (or if they are here), heavy Japanese letters come with them.
    pub fn want_heavy(&mut self) {
        if !std::mem::replace(&mut self.heavy, true) && !matches!(self.state, Loading::NotWanted) {
            self.read();
        }
    }

    /// A window opened: its fonts, and the fonts for other scripts again
    /// when they were wanted (read on their own thread).
    fn attach(&mut self, ctx: &egui::Context) {
        ctx.set_fonts(font_definitions(self.rendering, false, self.face, false));
        self.ctx = Some(ctx.clone());
        if !matches!(self.state, Loading::NotWanted) {
            self.read();
        }
    }

    /// The window closed: what it held went with it. Fonts wanted (or
    /// being read) are wanted by the next window.
    pub fn detach(&mut self) {
        self.ctx = None;
        if matches!(self.state, Loading::Reading(_)) {
            self.state = Loading::Added;
        }
    }

    #[cfg(test)]
    pub fn face(&self) -> Face {
        self.face
    }

    /// Sets everything in `face` (Inter for Dynamic Background, SF Pro for
    /// the Better Lyrics looks, else Roboto as YouTube Music does); the
    /// fonts change from the next frame.
    pub fn set_face(&mut self, face: Face) {
        if self.face == face {
            return;
        }
        self.face = face;
        let Some(ctx) = &self.ctx else {
            return;
        };
        ctx.set_fonts(font_definitions(self.rendering, false, face, false));
        // The fonts for other scripts, once wanted, are read again in the
        // new order on their own thread (a reading under way is let go).
        if !matches!(self.state, Loading::NotWanted) {
            self.read();
        }
    }

    /// Notes the characters in `text` the fonts in use may not draw.
    pub fn want_for(&mut self, text: &str) {
        if !matches!(self.state, Loading::NotWanted) {
            return;
        }
        self.unsure
            .extend(text.chars().filter(|c| may_need_script_fonts(*c)));
    }

    /// Looks the characters noted up in the fonts in use, and starts
    /// reading the fonts for other scripts when one is missing. Call while
    /// drawing (egui's fonts exist from the first frame).
    pub fn check(&mut self) {
        if self.unsure.is_empty() || !matches!(self.state, Loading::NotWanted) {
            return;
        }
        let Some(ctx) = &self.ctx else {
            return;
        };
        let unsure = std::mem::take(&mut self.unsure);
        let font = FontId::proportional(14.0);
        let missing = unsure.len() > MAX_UNSURE
            || ctx.fonts_mut(|fonts| unsure.iter().any(|c| !fonts.has_glyph(&font, *c)));
        if missing {
            self.read();
        }
    }

    /// Reads the fonts for other scripts, on a thread of their own, for the
    /// window open.
    fn read(&mut self) {
        let Some(ctx) = self.ctx.clone() else {
            return;
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let (rendering, face, heavy) = (self.rendering, self.face, self.heavy);
        let reading = std::thread::Builder::new()
            .name("ytfast-fonts".into())
            .spawn(move || {
                let _ = sender.send(font_definitions(rendering, true, face, heavy));
                ctx.request_repaint();
            });
        self.state = match reading {
            Ok(_) => Loading::Reading(receiver),
            Err(e) => {
                log::warn!("the fonts for other scripts could not be read: {e}");
                Loading::Added
            }
        };
    }

    /// Hands the fonts to egui once read; they show from the next frame.
    pub fn add_when_read(&mut self) {
        let (Loading::Reading(receiver), Some(ctx)) = (&self.state, &self.ctx) else {
            return;
        };
        match receiver.try_recv() {
            Ok(fonts) => {
                ctx.set_fonts(fonts);
                ctx.request_repaint();
                self.state = Loading::Added;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                log::warn!("reading the fonts for other scripts stopped part way");
                self.state = Loading::Added;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }
}

/// Whether the fonts in use may not draw `c`: anything past Inter's Latin,
/// Greek and Cyrillic, and past the punctuation, symbols and emoji that
/// Inter and egui's own fonts carry. Those are then looked up in the fonts
/// themselves ([`ScriptFonts::check`]).
fn may_need_script_fonts(c: char) -> bool {
    let c = u32::from(c);
    c >= 0x0530
        && !matches!(
            c,
            // Phonetic extensions, then Latin and Greek extended.
            0x1D00..=0x1DBF
                | 0x1E00..=0x1FFF
                // Punctuation, super- and subscripts, currencies.
                | 0x2000..=0x20CF
                // Letterlike symbols, number forms, arrows.
                | 0x2100..=0x21FF
                // Variation selectors, and the byte order mark.
                | 0xFE00..=0xFE0F
                | 0xFEFF
                // Emoji, in Noto Emoji (and egui's own emoji font), and
                // the tags in flag emoji.
                | 0x1F000..=0x1FAFF
                | 0xE0000..=0xE007F
        )
}

pub fn regular(size: f32) -> FontId {
    fastframe_fonts::Weight::Regular.font_id(size)
}

pub fn medium(size: f32) -> FontId {
    fastframe_fonts::Weight::Medium.font_id(size)
}

pub fn bold(size: f32) -> FontId {
    fastframe_fonts::Weight::Bold.font_id(size)
}

/// A menu's width (`tp-yt-paper-listbox.ytmusic-menu-popup-renderer`).
pub const MENU_WIDTH: f32 = 240.0;

/// A menu's 1 border: white@0.10 as the page draws it, over the menu's own
/// `#212121`, so solid here (a see-through edge would let what lies under
/// the menu show through its outermost pixel).
pub fn menu_edge() -> Color32 {
    if premium() {
        Color32::from_rgb(0x38, 0x38, 0x3d)
    } else {
        Color32::from_rgb(0x37, 0x37, 0x37)
    }
}

/// YouTube Music's menu frame: `#212121`, a 1 point white@0.10 border,
/// corners 2, 16 above and below the entries, and no shadow.
/// Premium: the menu colour, corners 12, 6 all round.
pub fn menu_frame() -> egui::Frame {
    if dynamic() && !glassy_blur() {
        return crate::dynamic::menu_frame();
    }
    if glassy_blur() {
        return crate::better_lyrics::glassy_menu_frame();
    }
    if apple_refine() {
        return crate::better_lyrics::apple_refine_panel_frame(8);
    }
    if premium() {
        return egui::Frame::new()
            .fill(PALETTE.menu)
            .stroke(Stroke::new(1.0, menu_edge()))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(6));
    }
    egui::Frame::new()
        .fill(PALETTE.panel)
        .stroke(Stroke::new(1.0, menu_edge()))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::symmetric(0, 16))
}

/// The menu a ⋮ button opens, under it.
pub fn menu_popup(button: &Response) -> egui::Popup<'_> {
    egui::Popup::menu(button)
        .frame(menu_frame())
        .width(MENU_WIDTH)
        .gap(0.0)
}

/// The same menu, opened by a right-click, where the pointer is.
pub fn context_menu(response: &Response) -> egui::Popup<'_> {
    egui::Popup::context_menu(response)
        .frame(menu_frame())
        .width(MENU_WIDTH)
}

/// Sets a menu's width and spacing. Call it first inside a menu.
pub fn menu(ui: &mut egui::Ui) {
    if dynamic() && !glassy_blur() {
        crate::dynamic::glass_behind(ui, crate::dynamic::RADIUS_PANEL_LG);
    }
    if glassy_blur() {
        crate::better_lyrics::glassy_menu_glass(ui);
    }
    if apple_refine() {
        crate::better_lyrics::apple_refine_panel_glass(ui);
    }
    ui.set_width(MENU_WIDTH);
    ui.spacing_mut().item_spacing.y = 0.0;
}

/// One entry of a menu, as YouTube Music's: 48 high, its icon 18 at 16
/// in, its words regular 14 at 50 in, white@0.05 under the pointer (or
/// the keyboard). Named `text` for screen readers.
pub fn menu_item(ui: &mut egui::Ui, icon: Icon, text: &str) -> Response {
    menu_entry(ui, Some(icon), text)
}

/// A menu's entry that is one of a choice: a tick in the icon's place
/// when it is the one chosen.
pub fn menu_choice(ui: &mut egui::Ui, chosen: bool, text: &str) -> Response {
    menu_entry(ui, chosen.then_some(Icon::Check), text)
}

fn menu_entry(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> Response {
    if glassy_blur() {
        return glassy_menu_entry(ui, icon, text);
    }
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if ui.is_rect_visible(rect) {
        if enabled && (response.hovered() || response.has_focus()) {
            // Premium: a rounded fill a shade lighter.
            let (corners, hover) = if premium() {
                (CornerRadius::same(8), PALETTE.surface_hover)
            } else if dynamic() {
                // Dynamic Background: white@0.10, corners 8.
                (
                    CornerRadius::same(crate::dynamic::RADIUS_HIGHLIGHT),
                    PALETTE.surface,
                )
            } else {
                (CornerRadius::ZERO, Color32::from_white_alpha(13))
            };
            if apple_refine() {
                entry_fill(ui, rect, hover);
            } else {
                ui.painter().rect_filled(rect, corners, hover);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // A disabled entry's words are #717171 and its icon #606060.
        let (icon_color, text_color) = if enabled {
            (PALETTE.text, PALETTE.text)
        } else {
            (PALETTE.thumb, PALETTE.disabled)
        };
        let spot = Rect::from_min_size(
            egui::pos2(rect.left() + 16.0, rect.center().y - 9.0),
            Vec2::splat(18.0),
        );
        if let Some(icon) = icon {
            paint_icon(ui, icon, spot, 18.0, icon_color);
        }
        let words = fit(
            ui,
            text,
            regular(14.0),
            text_color,
            rect.width() - 50.0 - 16.0,
            1,
        );
        let at = egui::pos2(rect.left() + 50.0, rect.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, text_color);
    }
    response
}

/// The fill under the pointer of an entry (`row`) of a menu that has no
/// margin at its sides: the account's, the Library's sort menu. From edge
/// to edge in `plain`, as YouTube Music's (Premium's too). In the looks on
/// glass, whose menus' corners are 16 and 24, it is set in from the sides
/// with round corners, as their other menus' entries: from edge to edge,
/// the corners of the last entry's fill stood out past the menu's.
pub fn entry_fill(ui: &egui::Ui, row: Rect, plain: Color32) {
    let (rect, corners, fill) = entry_fill_shape(row, plain);
    ui.painter().rect_filled(rect, corners, fill);
}

/// Where [`entry_fill`] paints, how round, and in what colour.
fn entry_fill_shape(row: Rect, plain: Color32) -> (Rect, CornerRadius, Color32) {
    if apple_refine() {
        (
            row.shrink2(Vec2::new(6.0, 0.0)),
            CornerRadius::same(crate::better_lyrics::REFINE_ROW),
            Color32::from_white_alpha(31),
        )
    } else if dynamic() {
        (
            row.shrink2(Vec2::new(8.0, 0.0)),
            CornerRadius::same(crate::dynamic::RADIUS_HIGHLIGHT),
            PALETTE.surface,
        )
    } else {
        (row, CornerRadius::ZERO, plain)
    }
}

/// Glassy Blur's menu entries: 34 high, padding 0 14, its words
/// (14/500 white) at the left and its icon at the right (`flex-direction:
/// row-reverse`), white@0.12 under the pointer: 6 in from each side with
/// corners 8, as the search box's suggestions (from edge to edge, the
/// first and last entries' corners stood out past the menu's round ones).
fn glassy_menu_entry(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if ui.is_rect_visible(rect) {
        if enabled && (response.hovered() || response.has_focus()) {
            ui.painter().rect_filled(
                rect.shrink2(Vec2::new(6.0, 0.0)),
                CornerRadius::same(8),
                Color32::from_white_alpha(31),
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (icon_color, text_color) = if enabled {
            (PALETTE.text, PALETTE.text)
        } else {
            (PALETTE.thumb, PALETTE.disabled)
        };
        let spot = Rect::from_min_size(
            egui::pos2(rect.right() - 14.0 - 18.0, rect.center().y - 9.0),
            Vec2::splat(18.0),
        );
        if let Some(icon) = icon {
            paint_icon(ui, icon, spot, 18.0, icon_color);
        }
        let words = fit(
            ui,
            text,
            medium(14.0),
            text_color,
            rect.width() - 14.0 - 14.0 - 18.0 - 12.0,
            1,
        );
        let at = egui::pos2(rect.left() + 14.0, rect.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, text_color);
    }
    response
}

/// One line of text that is cut short with "…" when it does not fit.
pub fn label(ui: &mut egui::Ui, text: &str, font: FontId, color: Color32) -> Response {
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .truncate()
            .selectable(false),
    )
}

/// Text laid out to fit `width`: on at most `rows` lines, the last one cut
/// short with "…".
pub fn fit(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> Arc<Galley> {
    ui.fonts_mut(|f| f.layout_job(job(text, font, color, width, rows)))
}

/// [`fit`], with each line centred. Paint it at the middle of where it
/// goes, not at its left.
pub fn fit_centered(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> Arc<Galley> {
    let mut job = job(text, font, color, width, rows);
    job.halign = egui::Align::Center;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// [`fit`], its first line starting `indent` in (room for a badge).
pub fn fit_indented(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
    indent: f32,
) -> Arc<Galley> {
    let mut job = job(text, font, color, width, rows);
    job.sections[0].leading_space = indent;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// [`fit`], with lines `line_height` apart (the description's 19.6).
pub fn fit_lines(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
    line_height: f32,
) -> Arc<Galley> {
    let mut job = job(text, font, color, width, rows);
    job.sections[0].format.line_height = Some(line_height);
    ui.fonts_mut(|f| f.layout_job(job))
}

fn job(text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> egui::text::LayoutJob {
    let mut format = egui::TextFormat::simple(font.clone(), color);
    // Lines 1.2 times the size apart, as YouTube Music sets its titles and
    // lists (a card's two-line title is 33.6 high at 14).
    format.line_height = Some(font.size * 1.2);
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(0.0),
        max_rows: rows.max(1),
        // One line is cut right at its end, mid-word, as YouTube Music's
        // ellipsis is; longer text wraps at words, as its line clamp does.
        break_anywhere: rows <= 1,
        overflow_character: Some('…'),
    };
    job
}

/// Paints one line of text at `pos` (its left top), cut short with "…" at
/// `width`. Returns the size drawn.
pub fn paint_line(
    ui: &egui::Ui,
    pos: egui::Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Vec2 {
    let galley = fit(ui, text, font, color, width, 1);
    let size = galley.size();
    ui.painter().galley(pos, galley, color);
    size
}

/// How far the pointer's fill has come in under `response` (0 to 1):
/// all or nothing in YouTube Music's own look, gliding in and out where
/// the look moves (`crate::motion`).
pub fn lit(ui: &egui::Ui, response: &Response) -> f32 {
    let over = response.hovered() && ui.is_enabled();
    if crate::motion::on() {
        crate::motion::toward(
            ui.ctx(),
            response.id.with("lit"),
            over,
            crate::motion::Spring::SNAPPY,
        )
    } else if over {
        1.0
    } else {
        0.0
    }
}

/// How large `response`'s button is drawn just now, of its own size: it
/// gives by `by` (0.05: a twentieth) while it is held down, where the look
/// moves; always 1 in YouTube Music's own look. Paint only: the button
/// takes the pointer where it always is.
pub fn held(ui: &egui::Ui, response: &Response, by: f32) -> f32 {
    if !crate::motion::on() {
        return 1.0;
    }
    let down = response.is_pointer_button_down_on() && ui.is_enabled();
    1.0 - by
        * crate::motion::toward(
            ui.ctx(),
            response.id.with("held"),
            down,
            crate::motion::Spring::SNAPPY,
        )
}

/// Whether covers are darkened under the pointer, as YouTube Music darkens
/// them: in its own look only. The others leave the cover as it is and put
/// their marks on small see-through discs (the owner's word, 23 December
/// 2026: "an ugly dark shadow which makes everything look horrible").
pub fn darkens_covers() -> bool {
    current() == Theme::YouTubeMusic
}

/// How a round icon button is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// Only the icon; a soft disc under the pointer.
    Plain,
    /// On a disc of white at 10%, as YouTube Music's small buttons are.
    Tonal,
    /// A white disc with a black icon: the main Play button.
    Filled,
}

/// A round button `diameter` across, with `icon` drawn `icon_size` large.
pub fn round_button(
    ui: &mut egui::Ui,
    icon: Icon,
    diameter: f32,
    icon_size: f32,
    style: Round,
    color: Color32,
    tooltip: &str,
) -> Response {
    if dynamic() && style == Round::Filled {
        return crate::dynamic::round_filled(ui, icon, diameter, icon_size, tooltip);
    }
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip)
    });
    pointing(ui, &response);
    if ui.is_rect_visible(rect) {
        let pressed = response.is_pointer_button_down_on();
        // The disc under the pointer comes and goes where the look moves.
        let lit = lit(ui, &response);
        let (fill, tint) = match style {
            Round::Plain if lit > 0.0 => (Some(PALETTE.surface.gamma_multiply(lit)), color),
            Round::Plain => (None, color),
            Round::Tonal => (
                Some(crate::dynamic::lerp(
                    PALETTE.surface,
                    PALETTE.surface_hover,
                    lit,
                )),
                color,
            ),
            // A main button that cannot be used: no disc, its icon grey.
            Round::Filled if !ui.is_enabled() => (None, PALETTE.thumb),
            // Premium: the accent, its icon white.
            Round::Filled if premium() => (Some(PALETTE.accent()), Color32::WHITE),
            Round::Filled => (Some(PALETTE.text), Color32::BLACK),
        };
        // Held down it gives a little: every kind where the look moves,
        // the main button alone (and at once) in YouTube Music's own.
        let scale = if crate::motion::on() {
            held(ui, &response, 0.08)
        } else if pressed && style == Round::Filled {
            0.95
        } else {
            1.0
        };
        if let Some(fill) = fill {
            ui.painter()
                .circle_filled(rect.center(), diameter / 2.0 * scale, fill);
        }
        let tint = if ui.is_enabled() || style == Round::Filled {
            tint
        } else {
            tint.gamma_multiply(0.4)
        };
        paint_icon(ui, icon, rect, icon_size * scale, tint);
        if premium() && response.has_focus() {
            ui.painter().circle_stroke(
                rect.center(),
                diameter / 2.0,
                Stroke::new(1.0, PALETTE.accent()),
            );
        }
    }
    if tooltip.is_empty() {
        response
    } else {
        tip(response, tooltip)
    }
}

/// A widget's tooltip: its words in a box centred under the widget; for
/// something in the player bar, centred over it, clear of the bar. egui
/// opens every tooltip under its widget, at the widget's left, wherever it
/// fits: under the player bar's buttons it lay on the bar's lower edge and
/// against the window's.
pub fn tip(response: Response, words: impl Into<egui::WidgetText>) -> Response {
    let (window, bar) = (response.ctx.content_rect(), player_bar_height());
    let mut tooltip = egui::Tooltip::for_enabled(&response);
    tooltip.popup = tooltip
        .popup
        .align(tip_side(response.rect, window, bar))
        .gap(tip_gap(response.rect, window, bar));
    // On glass where the look's menus are, not egui's near-black box.
    let glass = dynamic() || apple_refine();
    if glass {
        tooltip.popup = tooltip.popup.frame(
            egui::Frame::new()
                .corner_radius(CornerRadius::same(crate::dynamic::RADIUS_HIGHLIGHT))
                .inner_margin(egui::Margin::symmetric(10, 6)),
        );
    }
    tooltip.show(|ui| {
        if glass {
            crate::dynamic::glass_behind(ui, crate::dynamic::RADIUS_HIGHLIGHT);
        }
        // As egui's own: the words wrap at a tooltip's width.
        ui.set_max_width(ui.spacing().tooltip_width);
        ui.add(egui::Label::new(words));
    });
    response
}

/// Whether a widget at `rect` is in the player bar: the last `bar` points
/// of `window`.
fn in_player_bar(rect: Rect, window: Rect, bar: f32) -> bool {
    rect.top() >= window.bottom() - bar
}

/// Where the tooltip of a widget at `rect` opens: centred over something
/// in the player bar, centred under anything else (egui puts it over what
/// has no room under it).
fn tip_side(rect: Rect, window: Rect, bar: f32) -> egui::RectAlign {
    if in_player_bar(rect, window, bar) {
        egui::RectAlign::TOP
    } else {
        egui::RectAlign::BOTTOM
    }
}

/// How far from a widget at `rect` its tooltip opens: 4, as egui's; over
/// something in the player bar, 4 clear of the bar's top, whose edge would
/// else run under the tooltip.
fn tip_gap(rect: Rect, window: Rect, bar: f32) -> f32 {
    if in_player_bar(rect, window, bar) {
        rect.top() - (window.bottom() - bar) + 4.0
    } else {
        4.0
    }
}

/// A filter button ("Songs", "Albums", a mood): rounded, white at 10%;
/// white with `#030303` words when chosen (the same weight).
pub fn chip(ui: &mut egui::Ui, text: &str, chosen: bool, height: f32) -> Response {
    if dynamic() {
        return crate::dynamic::chip(ui, text, chosen, height);
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), regular(14.0), PALETTE.text);
    let size = egui::vec2(galley.size().x + 24.0, height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), chosen, text)
    });
    pointing(ui, &response);
    if ui.is_rect_visible(rect) && darky() {
        // Darky: a square white outline 2.67 thick, white with dark words
        // when chosen. (Glassy Blur's are Dynamic Background's, above.)
        let (fill, color) = if chosen {
            (PALETTE.text, PALETTE.ink)
        } else if response.hovered() {
            (Color32::from_white_alpha(20), PALETTE.text)
        } else {
            (Color32::TRANSPARENT, PALETTE.text)
        };
        let corners = CornerRadius::ZERO;
        ui.painter().rect_filled(rect, corners, fill);
        ui.painter().rect_stroke(
            rect,
            corners,
            Stroke::new(2.67, Color32::WHITE),
            egui::StrokeKind::Inside,
        );
        let at = rect.center() - galley.size() / 2.0;
        ui.painter()
            .galley_with_override_text_color(at, galley, color);
        return response;
    }
    if ui.is_rect_visible(rect) {
        let (fill, color) = if chosen {
            (PALETTE.text, PALETTE.ink)
        } else {
            let lit = lit(ui, &response);
            (
                crate::dynamic::lerp(PALETTE.surface, PALETTE.surface_hover, lit),
                PALETTE.text,
            )
        };
        let corners = CornerRadius::same(crate::import_theme::active().corners.unwrap_or(
            if premium() {
                10
            } else if apple_refine() {
                crate::better_lyrics::REFINE_CARD
            } else {
                8
            },
        ));
        let drawn = crate::motion::scaled(rect, held(ui, &response, 0.04));
        ui.painter().rect_filled(drawn, corners, fill);
        if premium() && response.has_focus() {
            focus_ring(ui, rect, corners);
        }
        let at = rect.center() - galley.size() / 2.0;
        ui.painter()
            .galley_with_override_text_color(at, galley, color);
    }
    response
}

/// YtFast's mark (the app icon) in `rect`.
pub fn paint_logo(ui: &egui::Ui, rect: Rect) {
    egui::Image::new(egui::include_image!("../assets/logo.svg")).paint_at(ui, rect);
}

pub fn paint_icon(ui: &egui::Ui, icon: Icon, rect: Rect, size: f32, tint: Color32) {
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
    // YouTube's 18 designs at 18 and under, as its page draws them.
    let icon = if size < 19.0 { icon.small() } else { icon };
    icon.image(tint, size).paint_at(ui, icon_rect);
}

/// How a pill button is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pill {
    /// White, with black words: the main thing to do.
    Filled,
    /// White at 10%.
    Tonal,
    /// Words in this colour, a white@0.20 ring.
    Outline(Color32),
    /// Words and ring in this colour (Subscribe).
    Ringed(Color32),
    /// Only words, `#f1f1f1`; white@0.10 under the pointer (a dialog's
    /// Cancel).
    Plain,
    /// Only words, blue (a confirmation's buttons).
    Link,
}

/// A pill button 36 high, with an icon before its words when given one.
pub fn pill(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, style: Pill) -> Response {
    pill_sized(ui, icon, text, style, None)
}

/// [`pill`], `width` wide when given (its words and icon centred), else
/// as wide as they are.
pub fn pill_sized(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    text: &str,
    style: Pill,
    width: Option<f32>,
) -> Response {
    if dynamic() {
        return crate::dynamic::pill(ui, icon, text, style, width);
    }
    let enabled = ui.is_enabled();
    let color = match style {
        _ if !enabled => PALETTE.disabled,
        Pill::Filled => Color32::from_rgb(0x0f, 0x0f, 0x0f),
        Pill::Tonal | Pill::Plain => PALETTE.button,
        Pill::Outline(color) | Pill::Ringed(color) => color,
        Pill::Link => PALETTE.switch(),
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), medium(14.0), color);
    // YouTube's icon is 24 with 6 after it, pulled 6 into the padding, so
    // it adds 24 to the width.
    let icon_width = if icon.is_some() { 24.0 } else { 0.0 };
    let width = width.unwrap_or(galley.size().x + icon_width + 32.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 36.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
    pointing(ui, &response);
    if ui.is_rect_visible(rect) {
        // What the pointer changes comes and goes where the look moves
        // (`lit` is all or nothing in YouTube Music's own), and the pill
        // gives a little while it is held down: its shape only, its words
        // stay.
        let lit = lit(ui, &response);
        let radius = CornerRadius::same(
            crate::import_theme::active()
                .corners
                .unwrap_or(if premium() { 10 } else { 18 }),
        );
        let shape = crate::motion::scaled(rect, held(ui, &response, 0.03));
        match style {
            // A main button that cannot be pressed yet is grey.
            Pill::Filled if !enabled => {
                ui.painter().rect_filled(shape, radius, PALETTE.surface);
            }
            Pill::Filled => {
                let fill = crate::dynamic::lerp(
                    Color32::from_rgb(0xf1, 0xf1, 0xf1),
                    Color32::from_rgb(0xd9, 0xd9, 0xd9),
                    lit,
                );
                ui.painter().rect_filled(shape, radius, fill);
            }
            Pill::Tonal => {
                let fill = crate::dynamic::lerp(PALETTE.surface, PALETTE.surface_hover, lit);
                ui.painter().rect_filled(shape, radius, fill);
            }
            // YouTube's outline button: a white@0.20 ring; under the
            // pointer filled white@0.20 instead.
            Pill::Outline(_) => {
                if lit > 0.0 {
                    ui.painter().rect_filled(
                        shape,
                        radius,
                        PALETTE.surface_hover.gamma_multiply(lit),
                    );
                }
                if lit < 1.0 {
                    ui.painter().rect_stroke(
                        shape.shrink(0.5),
                        radius,
                        Stroke::new(1.0, PALETTE.surface_hover.gamma_multiply(1.0 - lit)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            Pill::Plain => {
                if lit > 0.0 && enabled {
                    ui.painter()
                        .rect_filled(shape, radius, PALETTE.surface.gamma_multiply(lit));
                }
            }
            Pill::Link => {
                if lit > 0.0 && enabled {
                    ui.painter().rect_filled(
                        shape,
                        radius,
                        PALETTE.switch().gamma_multiply(0.1 * lit),
                    );
                }
            }
            Pill::Ringed(color) => {
                if lit > 0.0 {
                    ui.painter()
                        .rect_filled(shape, radius, PALETTE.surface.gamma_multiply(lit));
                }
                ui.painter().rect_stroke(
                    shape.shrink(0.5),
                    radius,
                    Stroke::new(1.0, color),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let content = galley.size().x + icon_width;
        let mut x = rect.center().x - content / 2.0;
        if let Some(icon) = icon {
            let at = Rect::from_min_size(
                egui::pos2(x - 6.0, rect.center().y - 12.0),
                Vec2::splat(24.0),
            );
            paint_icon(ui, icon, at, 24.0, color);
            x += icon_width;
        }
        let at = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, color);
        if premium() && response.has_focus() {
            focus_ring(ui, rect, radius);
        }
    }
    response
}

/// Asks for the next frame `after` from now, as meant. egui brings a frame
/// asked for later forward by the time it predicts one takes (16.7 ms on a
/// 60 Hz screen), so a steady animation asked every 66 ms ran every 49:
/// 20 frames a second where 15 were meant, each costing the processor a
/// few ms in drawing (measured on the owner's laptop, 12 October 2026).
#[track_caller]
pub fn repaint_in(ctx: &egui::Context, after: std::time::Duration) {
    let lead = ctx.input(|i| i.predicted_dt).max(0.0);
    ctx.request_repaint_after(after + std::time::Duration::from_secs_f32(lead));
}

/// The pointer over something that can be pressed, as YouTube Music
/// shows it (`cursor: pointer` on its buttons, chips, tabs, switches, the
/// menu's entries and links): a hand while the pointer is on it and it can
/// be pressed; the arrow otherwise.
pub fn pointing(ui: &egui::Ui, response: &Response) {
    if response.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// [`pointing`], and for what cannot be pressed now YouTube Music's "not
/// allowed" (its player's buttons and the player page's tabs, when off).
pub fn pointing_or_not(ui: &egui::Ui, response: &Response, enabled: bool) {
    if !ui.rect_contains_pointer(response.rect) {
        return;
    }
    let icon = if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    };
    ui.ctx().set_cursor_icon(icon);
}

/// Premium's mark of the focused control: a 1 point line in the accent.
pub fn focus_ring(ui: &egui::Ui, rect: Rect, corners: CornerRadius) {
    ui.painter().rect_stroke(
        rect,
        corners,
        Stroke::new(1.0, PALETTE.accent()),
        egui::StrokeKind::Inside,
    );
}

/// YouTube Music's switch (`tp-yt-paper-toggle-button`): a bar 36×14, r 7,
/// and a round knob 20 across that moves 16 (0.08 s): on, `#3ea6ff` and
/// the bar `#3ea6ff`@0.30; off, `#909090` and white@0.30. Named `name`
/// for screen readers. Takes 36×20.
pub fn toggle(ui: &mut egui::Ui, on: bool, name: &str) -> Response {
    if dynamic() || apple_refine() {
        return crate::dynamic::toggle(ui, on, name);
    }
    let (rect, response) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
    pointing(ui, &response);
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_with_time(response.id, on, 0.08);
        let bar = Rect::from_center_size(rect.center(), egui::vec2(36.0, 14.0));
        let (knob, track) = if on {
            (PALETTE.switch(), PALETTE.switch().gamma_multiply(0.3))
        } else {
            (PALETTE.quiet, Color32::from_white_alpha(77))
        };
        ui.painter().rect_filled(bar, CornerRadius::same(7), track);
        let centre = egui::pos2(rect.left() + 10.0 + 16.0 * t, rect.center().y);
        // Its shadow, `0 1px 5px` black@0.60, roughly.
        ui.painter().circle_filled(
            centre + egui::vec2(0.0, 1.0),
            11.5,
            Color32::from_black_alpha(60),
        );
        ui.painter().circle_filled(centre, 10.0, knob);
    }
    response
}

/// A pill button with only words: white when `primary`, else quiet.
pub fn pill_button(ui: &mut egui::Ui, text: &str, primary: bool) -> Response {
    let style = if primary { Pill::Filled } else { Pill::Tonal };
    pill(ui, None, text, style)
}

/// A CSS `cubic-bezier(x1, y1, x2, y2)` timing curve at `t` (0 to 1).
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    // Find where the curve's x is `t` (bisection; it only grows), then
    // its y there.
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if curve(x1, x2, middle) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(y1, y2, (low + high) / 2.0)
}

/// `m:ss` (or `h:mm:ss`).
pub fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of the stage's fonts has every letter it may be asked for, so no
    /// word has one in another hand.
    #[test]
    fn the_stages_letters_can_write_their_songs() {
        use Letters::*;
        const LATIN: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
            .,!?'\"()-&:;\u{2019}\u{2018}\u{201c}\u{201d}\u{2026}\u{2013}\u{2014}\u{bf}\u{a1}\
            áàâäãåçéèêëíìîïñóòôöõøúùûüýßæœÁÀÂÄÃÅÇÉÈÊËÍÌÎÏÑÓÒÔÖÕØÚÙÛÜÆŒ";
        const FAR: &str = "ąćęłńśźżčďěňřšťůžőűğışțșĄĆĘŁŃŚŹŻČŘŠŽĞİŞ";
        const KANA: &str =
            "あいうえおかがきぎアイウエオカガッャュョー夜街光声聞風乗歌星空下踊、。「」";
        for (letters, bytes) in Letters::FONTS {
            let mut fonts = egui::FontDefinitions::empty();
            let name = "own".to_string();
            let data = Arc::new(egui::FontData::from_static(bytes));
            fonts.font_data.insert(name.clone(), data);
            // (`has_glyph` sees none of the face that has the empty box: that
            // is another one's here, without letters.)
            fonts.font_data.insert("box".into(), noto_emoji());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .insert(family, vec![name.clone(), "box".into()]);
            }
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts);
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
            let has = |text: &str| {
                let own = FontId::proportional(20.0);
                let lacks = |c: &char| !ctx.fonts_mut(|f| f.has_glyph(&own, *c));
                let lacking: String = text.chars().filter(lacks).collect();
                assert!(lacking.is_empty(), "{letters:?} lacks {lacking}");
            };
            has(LATIN);
            if matches!(letters, Tall | Loud | Fashion | Script | Sign | Comic) {
                has(FAR);
            }
            if matches!(letters, Block | Marker) {
                has(KANA);
            }
        }
    }

    /// A frame asked for 66 ms on comes 66 ms on, on a 60 Hz screen,
    /// where egui alone would bring it 16.7 ms forward.
    #[test]
    fn a_frame_asked_for_later_comes_when_meant() {
        use std::time::Duration;
        let ctx = egui::Context::default();
        let delay = |ask: &dyn Fn(&egui::Context)| {
            let mut last = Duration::ZERO;
            // A few frames, past egui's first ones (which repaint at once).
            for _ in 0..4 {
                let input = egui::RawInput {
                    predicted_dt: 1.0 / 60.0,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| ask(ui.ctx()));
                // No window takes the frame's new textures here.
                output.textures_delta.clear();
                last = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            }
            last.as_secs_f64()
        };
        let meant = delay(&|ctx| repaint_in(ctx, Duration::from_millis(66)));
        assert!((meant - 0.066).abs() < 0.001, "{meant}");
        let egui_alone = delay(&|ctx| ctx.request_repaint_after(Duration::from_millis(66)));
        assert!(
            (egui_alone - (0.066 - 1.0 / 60.0)).abs() < 0.001,
            "{egui_alone}"
        );
    }

    #[test]
    fn store_shelves_and_menus_match_chrome_at_1280() {
        for (look, left, width, margin, corners) in [
            (Theme::AppleMusicRefine, 106.0, 828.0, 8, 14),
            (Theme::GlassyBlur, 100.0, 840.0, 4, 16),
        ] {
            set(look);
            let grid = Grid::new(1280.0, 1040.0);
            assert_eq!((grid.left, grid.width), (left, width));
            let frame = menu_frame();
            assert_eq!(frame.inner_margin, egui::Margin::symmetric(0, margin));
            assert_eq!(frame.corner_radius, CornerRadius::same(corners));
        }
        set(Theme::YouTubeMusic);
    }

    #[test]
    fn page_grid_is_youtube_musics() {
        // (window, menu) → (content's left in the window, its width), as
        // measured at 1280 and worked out from the stylesheet elsewhere.
        for (window, menu, x, width) in [
            (960.0, 240.0, 296.0, 596.0),
            (960.0, 72.0, 128.0, 764.0),
            (1150.0, 240.0, 340.0, 698.0),
            (1280.0, 240.0, 340.0, 828.0),
            (1280.0, 72.0, 172.0, 996.0),
            (1536.0, 240.0, 340.0, 1084.0),
            (1920.0, 240.0, 340.0, 1468.0),
            (1920.0, 72.0, 251.0, 1478.0),
        ] {
            let grid = Grid::new(window, window - menu);
            assert_eq!(
                (menu + grid.left, grid.width),
                (x, width),
                "{window} {menu}"
            );
        }
        // Search's column: 860 at 1280, 84 in from the menu.
        let search = Grid::search(1280.0, 1040.0);
        assert_eq!((search.left, search.width), (84.0, 860.0));
    }

    #[test]
    fn cards_and_song_columns_follow_the_window() {
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        // 5 across at 1280 (146.4, measured), 6 from 1364, 180 below 1150.
        let grid = Grid::new(1280.0, 1040.0);
        let (card, gap) = grid.cards(grid.width, false);
        assert!(close(card, 146.4) && gap == 24.0);
        assert_eq!(grid.song_column(grid.width), 436.0);
        let grid = Grid::new(1440.0, 1200.0);
        assert!(close(grid.cards(grid.width, false).0, 144.666_67));
        let grid = Grid::new(1920.0, 1680.0);
        assert!(close(grid.cards(grid.width, false).0, 224.666_67));
        assert!(close(grid.song_column(grid.width), 473.333_33));
        let grid = Grid::new(960.0, 720.0);
        assert_eq!(grid.cards(grid.width, false), (180.0, 16.0));
        // Small beside an album's header.
        let grid = Grid::new(1280.0, 1040.0);
        assert_eq!(grid.cards(546.0, true), (160.0, 16.0));
    }

    #[test]
    fn premium_content_and_cards_fit_open_and_closed_menus() {
        set(Theme::Premium);
        for window in [780.0, 960.0, 1150.0, 1280.0, 1707.0, 1920.0] {
            for menu in [guide_width(), GUIDE_MINI_WIDTH] {
                let area = window - menu;
                let grid = Grid::new(window, area);
                assert!(grid.left >= 24.0);
                assert!(grid.left + grid.width + SCROLL_BAR <= area);
                assert!(grid.width <= 1440.0);
                let search = Grid::search(window, area);
                assert!(search.width <= grid.width);
                let (card, gap) = grid.cards(grid.width, false);
                assert!((160.0..=240.0).contains(&card));
                let across = ((grid.width + gap) / (card + gap)).round();
                assert!((across * card + (across - 1.0) * gap - grid.width).abs() < 0.01);
                assert!(grid.song_column(grid.width) <= grid.width);
            }
        }
        set(Theme::YouTubeMusic);
        assert_eq!(top_bar_height(), 64.0);
    }

    /// Dynamic Background lays pages out on YouTube Music's grid, with its
    /// bars: the same margins, cards and columns at every window width, the
    /// menu open or closed.
    #[test]
    fn dynamic_background_lays_pages_on_youtube_musics_grid() {
        let laid_out = |theme, window: f32, menu: f32| {
            set(theme);
            let grid = Grid::new(window, window - menu);
            let search = Grid::search(window, window - menu);
            (
                (grid.left, grid.width, grid.cards(grid.width, false)),
                (grid.song_column(grid.width), search.left, search.width),
                (
                    top_bar_height(),
                    player_bar_height(),
                    guide_width(),
                    page_foot(),
                ),
            )
        };
        for window in [780.0, 960.0, 1150.0, 1280.0, 1707.0, 1920.0] {
            for menu in [240.0, GUIDE_MINI_WIDTH] {
                let youtube = laid_out(Theme::YouTubeMusic, window, menu);
                let dynamic = laid_out(Theme::DynamicBackground, window, menu);
                assert_eq!(dynamic, youtube, "{window}");
            }
        }
        set(Theme::YouTubeMusic);
    }

    #[test]
    fn dynamic_background_sets_everything_in_inter() {
        let rendering = fastframe_text::detect();
        let first = |inter_first: bool| {
            let face = if inter_first {
                Face::Inter
            } else {
                Face::Roboto
            };
            let fonts = font_definitions(rendering, false, face, false);
            fonts.families[&egui::FontFamily::Proportional][0].clone()
        };
        assert_eq!(first(false), "roboto");
        assert_eq!(first(true), fastframe_fonts::INTER_REGULAR);
    }

    /// Emoji newer than egui's own emoji font (🪔, 2019, in a Home shelf's
    /// title, "Diwali szn 🪔", showed as empty boxes) are drawn at every
    /// weight, in each look's fonts, without the computer's fonts; and a
    /// line with them is as tall as one without. (egui's `has_glyph` cannot
    /// tell: it takes whatever the face drawing its box "◻" draws, Noto
    /// Emoji's, for missing.)
    #[test]
    fn newer_emoji_are_drawn() {
        #[derive(Debug, PartialEq)]
        enum Drawn {
            Picture,
            Nothing,
            Box,
        }
        // What each character is drawn as, by its picture in the fonts'
        // atlas: a character no font has gets the box's.
        let pictures = |fonts: egui::FontDefinitions, font: FontId, text: &str| {
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts);
            let mut found = Vec::new();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.fonts_mut(|f| {
                    let missing =
                        f.layout_no_wrap("\u{10FFFD}".into(), font.clone(), Color32::WHITE);
                    let missing = missing.rows[0].glyphs[0].uv_rect;
                    let line = f.layout_no_wrap(text.into(), font.clone(), Color32::WHITE);
                    let plain = f.layout_no_wrap("Diwali szn".into(), font.clone(), Color32::WHITE);
                    found = line.rows[0]
                        .glyphs
                        .iter()
                        .map(|g| {
                            let drawn = if g.uv_rect == missing {
                                Drawn::Box
                            } else if g.uv_rect.size.x > 0.0 {
                                Drawn::Picture
                            } else {
                                Drawn::Nothing
                            };
                            (g.chr, drawn)
                        })
                        .collect();
                    assert_eq!(line.size().y, plain.size().y, "as tall: {text}");
                });
            });
            output.textures_delta.clear();
            found
        };
        let rendering = fastframe_text::detect();
        let emoji = "🪔🧨🫠🫨✨🔥";
        for inter_first in [false, true] {
            let face = if inter_first {
                Face::Inter
            } else {
                Face::Roboto
            };
            for font in [regular(14.0), medium(14.0), bold(14.0)] {
                let ours = font_definitions(rendering, false, face, false);
                for (c, drawn) in pictures(ours, font.clone(), emoji) {
                    assert_eq!(drawn, Drawn::Picture, "{c} (Inter first: {inter_first})");
                }
            }
        }
        // The variation selector after an emoji ("✨️") is drawn as
        // nothing, not as the box.
        let ours = font_definitions(rendering, false, Face::Roboto, false);
        let found = pictures(ours, regular(14.0), "✨\u{FE0F}");
        assert!(
            !found.iter().any(|(_, drawn)| *drawn == Drawn::Box),
            "{found:?}"
        );
        let seen = found.iter().filter(|(_, d)| *d == Drawn::Picture).count();
        assert_eq!(seen, 1, "{found:?}");
        // egui's own emoji font draws the lamp as the box.
        let mut egui_own = fastframe_fonts::FontSetup::default()
            .system_fallbacks(false)
            .definitions();
        rendering.apply_to(&mut egui_own);
        assert_eq!(
            pictures(egui_own, regular(14.0), "🪔"),
            [('🪔', Drawn::Box)]
        );
    }

    /// Dynamic Background's Inter keeps its letters but takes Roboto's
    /// lines: at every size and weight, a line of text is as tall as in the
    /// other looks (so switching looks moves no words up or down), and as
    /// wide as Inter's own.
    #[test]
    fn inter_sits_on_robotos_lines() {
        let rendering = fastframe_text::detect();
        let measure = |fonts: egui::FontDefinitions| {
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts);
            let mut lines = Vec::new();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.fonts_mut(|f| {
                    for size in [11.0, 12.0, 13.0, 14.0, 15.5, 16.0, 20.0, 24.0, 30.0, 45.0] {
                        for font in [regular(size), medium(size), bold(size)] {
                            let words = f.layout_no_wrap(
                                "Featured playlists".into(),
                                font.clone(),
                                Color32::WHITE,
                            );
                            lines.push((f.row_height(&font), words.size().x));
                        }
                    }
                });
            });
            output.textures_delta.clear();
            lines
        };
        let roboto = measure(font_definitions(rendering, false, Face::Roboto, false));
        let inter = measure(font_definitions(rendering, false, Face::Inter, false));
        let mut own = fastframe_fonts::FontSetup::default()
            .system_fallbacks(false)
            .definitions();
        rendering.apply_to(&mut own);
        let inters_own = measure(own);
        for ((roboto, inter), own) in roboto.iter().zip(&inter).zip(&inters_own) {
            assert_eq!(inter.0, roboto.0, "as tall as Roboto's");
            assert_eq!(inter.1, own.1, "Inter's own letters");
        }
        // Inter's own lines are taller, and its words wider than Roboto's.
        assert!(
            inters_own
                .iter()
                .zip(&roboto)
                .all(|(own, roboto)| own.0 > roboto.0)
        );
        assert!(
            inter
                .iter()
                .zip(&roboto)
                .all(|(inter, roboto)| inter.1 > roboto.1)
        );
    }

    /// The two looks from Better Lyrics' store keep SF Pro Display Bold for
    /// bold words (titles, headings, the lyrics), but set lighter words in
    /// Inter, as Dynamic Background does: with the one bold face at every
    /// weight, a song's artists weighed as much as its name, and nothing
    /// stood out. Every line stays as tall as in the other looks.
    #[test]
    fn the_store_looks_keep_light_words_light() {
        let rendering = fastframe_text::detect();
        let measure = |fonts: egui::FontDefinitions, font: egui::FontId| {
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts);
            let mut line = (0.0, 0.0);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.fonts_mut(|f| {
                    let words =
                        f.layout_no_wrap("Featured playlists".into(), font.clone(), Color32::WHITE);
                    line = (f.row_height(&font), words.size().x);
                });
            });
            output.textures_delta.clear();
            line
        };
        let sf_pro = |font| measure(font_definitions(rendering, false, Face::SfPro, false), font);
        let inter = |font| measure(font_definitions(rendering, false, Face::Inter, false), font);
        let roboto = |font| {
            measure(
                font_definitions(rendering, false, Face::Roboto, false),
                font,
            )
        };
        for size in [12.0, 14.0, 16.0, 24.0] {
            let (light, heavy) = (sf_pro(regular(size)), sf_pro(bold(size)));
            // SF Pro Display is narrow: its bold sets words no wider than
            // Inter's regular, so tell the faces apart by their widths.
            assert_ne!(light.1, heavy.1, "at {size}: {light:?} {heavy:?}");
            assert_eq!(light, inter(regular(size)), "Inter's regular at {size}");
            assert_eq!(sf_pro(medium(size)), inter(medium(size)));
            assert_ne!(heavy, inter(bold(size)), "SF Pro's bold at {size}");
            for font in [regular(size), medium(size), bold(size)] {
                assert_eq!(sf_pro(font.clone()).0, roboto(font).0, "as tall");
            }
        }
    }

    #[test]
    fn bezier_curves_end_where_they_should() {
        let close = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(close(bezier(0.2, 0.0, 0.6, 1.0, 0.0), 0.0));
        assert!(close(bezier(0.2, 0.0, 0.6, 1.0, 1.0), 1.0));
        // A straight line stays straight.
        assert!(close(bezier(0.25, 0.25, 0.75, 0.75, 0.3), 0.3));
        // This one starts slowly.
        assert!(bezier(0.2, 0.0, 0.6, 1.0, 0.2) < 0.2);
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(65.4), "1:05");
        assert_eq!(clock(3_725.0), "1:02:05");
    }

    #[test]
    fn notes_characters_the_fonts_may_not_draw() {
        let noted = |text: &str| text.chars().any(may_need_script_fonts);
        // Inter draws these, with egui's own emoji.
        for text in [
            "Señorita (feat. Björk) – “Live”…",
            "Αθήνα, Москва",
            "Phở Đặc Biệt",
            "£3 → €5™",
            "Fire 🔥🇧🇷",
            "",
        ] {
            assert!(!noted(text), "{text}");
        }
        // These are looked up in the fonts: most need the computer's fonts
        // (Inter happens to draw the stars and hearts).
        for text in [
            "東京",
            "あいみょん",
            "방탄소년단",
            "عمرو دياب",
            "שלום",
            "हिन्दी",
            "தமிழ்",
            "ไทย",
            "★ Stars ♡",
            "ＦＵＬＬ",
            "𝓢𝓽𝔂𝓵𝓮",
        ] {
            assert!(noted(text), "{text}");
        }
    }

    /// The fonts for other scripts outlive the window (YTFast playing on,
    /// closed): with none open nothing is read, the characters seen are
    /// kept, and fonts wanted by one window are read for the next.
    #[test]
    fn the_fonts_for_other_scripts_come_back_with_the_window() {
        let first = egui::Context::default();
        let mut fonts = install(&first);
        fonts.read();
        assert!(matches!(fonts.state, Loading::Reading(_)));
        fonts.detach();
        assert!(matches!(fonts.state, Loading::Added), "wanted by the next");
        // No window: nothing to read them for.
        fonts.read();
        fonts.add_when_read();
        assert!(matches!(fonts.state, Loading::Added));
        let next = egui::Context::default();
        install_in(&next, &mut fonts);
        assert!(matches!(fonts.state, Loading::Reading(_)), "read again");

        // Never wanted: the characters seen without a window wait for one.
        let mut fonts = ScriptFonts::new();
        fonts.want_for("東京");
        fonts.check();
        assert!(matches!(fonts.state, Loading::NotWanted));
        assert!(!fonts.unsure.is_empty());
    }

    /// Apple Music Refine's pages stand on the middle line of what is
    /// right of the menu, where its search box floats and
    /// its player page is laid out: as wide as YouTube Music's at every
    /// window width, with the same room at either side.
    #[test]
    fn apple_music_refines_pages_stand_on_the_middle_line() {
        for window in [780.0, 960.0, 1150.0, 1280.0, 1707.0, 1920.0] {
            for menu in [guide_width(), GUIDE_MINI_WIDTH] {
                let area = window - menu;
                set(Theme::YouTubeMusic);
                let (page, search) = (Grid::new(window, area), Grid::search(window, area));
                set(Theme::AppleMusicRefine);
                for (youtube, refine) in [
                    (page, Grid::new(window, area)),
                    (search, Grid::search(window, area)),
                ] {
                    assert_eq!(refine.width, youtube.width, "{window} {menu}");
                    let right = area - refine.left - refine.width;
                    assert!(
                        (refine.left - right).abs() < 0.01,
                        "{window} {menu}: {refine:?}"
                    );
                    assert!(
                        (refine.left - youtube.left - 6.0).abs() < 0.01,
                        "{window} {menu}"
                    );
                }
            }
        }
        set(Theme::YouTubeMusic);
    }

    /// A tooltip opens centred under its widget, 4 from it; for the player
    /// bar's buttons, over them and 4 clear of the bar: under them it lay
    /// on the bar's lower edge.
    #[test]
    fn a_tooltip_opens_over_the_player_bar() {
        let window = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1707.0, 1019.0));
        let at = |x: f32, y: f32| Rect::from_min_size(egui::pos2(x, y), Vec2::splat(36.0));
        let side = |rect, bar| (tip_side(rect, window, bar), tip_gap(rect, window, bar));
        let (under, over) = (egui::RectAlign::BOTTOM, egui::RectAlign::TOP);
        // The top bar's Back, an album's Share (low on its page) and the
        // menu's last playlist: under them, as before.
        assert_eq!(side(at(1457.0, 14.0), 72.0), (under, 4.0));
        assert_eq!(side(at(521.0, 598.0), 72.0), (under, 4.0));
        assert_eq!(side(at(8.0, 880.0), 72.0), (under, 4.0));
        // The player bar's Like: YouTube Music's bar (72 high, its buttons
        // 18 down it), one 80 high and Premium's (96).
        assert_eq!(side(at(1127.0, 1019.0 - 54.0), 72.0), (over, 22.0));
        assert_eq!(side(at(1127.0, 1019.0 - 68.0), 80.0), (over, 16.0));
        assert_eq!(side(at(700.0, 1019.0 - 66.0), 96.0), (over, 34.0));
    }

    /// The fill under the pointer of an entry in a menu without margins
    /// runs from edge to edge in YouTube Music's look and Premium; in the
    /// looks on glass it is set in, with round corners: the menus' own
    /// corners are 16 and 24 there, and the last entry's stood out past
    /// them.
    #[test]
    fn an_entrys_fill_keeps_inside_a_round_menu() {
        let row = Rect::from_min_size(egui::pos2(1270.0, 180.0), egui::vec2(300.0, 40.0));
        let plain = Color32::from_white_alpha(26);
        for look in [Theme::YouTubeMusic, Theme::Premium] {
            set(look);
            assert_eq!(
                entry_fill_shape(row, plain),
                (row, CornerRadius::ZERO, plain),
                "{look:?}"
            );
        }
        for (look, inset) in [
            (Theme::DynamicBackground, 8.0),
            (Theme::GlassyBlur, 8.0),
            (Theme::AppleMusicRefine, 6.0),
        ] {
            set(look);
            let (rect, corners, fill) = entry_fill_shape(row, plain);
            assert_eq!(
                (rect.left(), rect.right()),
                (row.left() + inset, row.right() - inset),
                "{look:?}"
            );
            assert_eq!(rect.y_range(), row.y_range(), "{look:?}");
            assert!(corners.nw >= 8, "{look:?}");
            assert_ne!(fill, Color32::TRANSPARENT, "{look:?}");
        }
        set(Theme::YouTubeMusic);
    }
}
