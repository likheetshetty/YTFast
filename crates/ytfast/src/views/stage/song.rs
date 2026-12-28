//! What the stage takes from the song playing: colours and light from its
//! cover, a place and its weather from its words, an outline from how fast
//! they come. Nothing here is left to chance or to the day: the same song
//! has the same stage each time.

use egui::ColorImage;

use super::ink::{Lab, chance};
use crate::lyrics::Line;
use crate::theme::Letters;

/// The time of day, by how light and how strong the cover's colours are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hour {
    Night,
    Dusk,
    /// A burning evening.
    Blaze,
    /// A pale morning: the one light stage, its words dark.
    Mist,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Land {
    City,
    Sea,
    Mountains,
    Dunes,
    Forest,
    Clouds,
}

impl Land {
    pub const ALL: [Self; 6] = [
        Self::City,
        Self::Sea,
        Self::Mountains,
        Self::Dunes,
        Self::Forest,
        Self::Clouds,
    ];
}

/// What moves in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    Rain,
    Snow,
    Petals,
    Embers,
    Birds,
    Fireflies,
}

impl Air {
    pub const ALL: [Self; 6] = [
        Self::Rain,
        Self::Snow,
        Self::Petals,
        Self::Embers,
        Self::Birds,
        Self::Fireflies,
    ];
}

/// Words that name a place. Those in letters are whole words (also with an
/// s); those of scripts without spaces are found anywhere.
pub fn names_of(land: Land) -> &'static str {
    match land {
        Land::City => {
            "city town street avenue window neon skyline downtown traffic subway metro building \
             streetlight ciudad calle ventana shehar sheher gali \
             街 町 都会 東京 窓 ネオン ビル 도시 거리 서울 शहर गली"
        }
        Land::Sea => {
            "sea ocean wave tide shore beach island sail harbour harbor river boat ship coast \
             swim drown water mar playa ola agua samundar samandar dariya saagar paani lehrein \
             海 波 渚 浜 船 川 島 바다 파도 समंदर सागर दरिया पानी"
        }
        Land::Mountains => {
            "mountain hill valley climb peak snow winter ice montaña nieve invierno pahad parbat \
             山 雪 冬 丘 峠 겨울 पहाड़ बर्फ"
        }
        Land::Dunes => {
            "desert road highway dust gold sand drive ride horse thunder summer sun sunset camino \
             sol desierto verano raah rasta raaste safar dhoop \
             道 夏 太陽 砂 旅 夕日 여름 태양 रास्ता रास्ते राह सफर सफ़र धूप"
        }
        Land::Forest => {
            "tree forest wood woods garden flower rose grass leaf leaves bloom field wild \
             autumn flor árbol jardín bosque phool gulshan bagh \
             花 桜 森 木 葉 庭 草 秋 꽃 나무 숲 फूल बाग"
        }
        Land::Clouds => {
            "sky skies cloud fly flying wing heaven angel star moon space dream cielo nube \
             estrella luna volar aasman chand chaand sitare taare \
             空 雲 星 月 飛 夢 天使 宇宙 翼 하늘 구름 별 달빛 꿈 날개 आसमान चाँद चांद तारे"
        }
    }
}

fn names_in(air: Air) -> &'static str {
    match air {
        Air::Rain => {
            "rain raining storm thunder umbrella lluvia baarish barish barsaat sawan \
             雨 傘 嵐 빗 비가 बारिश सावन"
        }
        Air::Snow => "snow snowing winter christmas frost ice nieve 雪 冬 겨울 बर्फ",
        Air::Petals => "flower petal rose bloom blossom spring flor phool 花 桜 春 꽃 봄 फूल",
        Air::Embers => "fire burn burning flame spark ash smoke fuego aag 火 炎 燃 焼 불꽃 불타 आग",
        Air::Birds => "bird wing fly flying shore pájaro panchhi parinda 鳥 翼 飛 날개 पंछी परिंदा",
        Air::Fireflies => {
            "light glow shine shining magic luz roshni jugnu 光 蛍 灯 輝 빛 रोशनी जुगनू"
        }
    }
}

/// How often `names` come in `words` (small letters).
pub fn told(words: &str, names: &str) -> usize {
    let mut whole = words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    // (Letters with an accent are letters; other scripts begin after.)
    let (lettered, other): (Vec<&str>, Vec<&str>) = names
        .split_whitespace()
        .partition(|name| name.chars().all(|c| c < '\u{0250}'));
    let named = |word: &str| {
        lettered.contains(&word) || {
            let one = word.strip_suffix('s').unwrap_or(word);
            lettered.contains(&one)
        }
    };
    whole.by_ref().filter(|word| named(word)).count()
        + other
            .iter()
            .map(|name| words.matches(name).count())
            .sum::<usize>()
}

/// The one of `all` told of most; of those as often told of, and where none
/// is, one that is always this song's.
fn most<T: Copy>(all: &[T], seed: u64, told: impl Fn(T) -> usize) -> T {
    let from = (seed % all.len() as u64) as usize;
    let turned = (0..all.len()).map(|n| all[(from + n) % all.len()]);
    // (The last of equals wins.)
    let best = turned.max_by_key(|one| told(*one));
    best.unwrap_or(all[0])
}

/// The colours a cover is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// What there is most of, colours before greys.
    pub main: Lab,
    /// The strongest that is not that.
    pub accent: Lab,
    pub second: Lab,
    pub deep: Lab,
    pub light: Lab,
    /// How light the whole looks, and how strong its colours are.
    lightness: f32,
    strength: f32,
}

impl Palette {
    /// Of a cover (24 by 24 is enough).
    pub fn of(cover: &ColorImage) -> Self {
        const GROUPS: usize = 6;
        let points: Vec<Lab> = cover.pixels.iter().map(|color| Lab::of(*color)).collect();
        let Some(first) = points.first() else {
            return Self::without(0);
        };
        let apart = |a: Lab, b: Lab| {
            (a.l - b.l).powi(2) + 3.0 * ((a.a - b.a).powi(2) + (a.b - b.b).powi(2))
        };
        // Its pixels in a few groups of like colours, begun from the ones
        // most unlike each other (k-means).
        let mut groups = vec![*first];
        while groups.len() < GROUPS {
            let lone = |p: &Lab| {
                let near = groups.iter().map(|group| apart(*group, *p));
                near.fold(f32::MAX, f32::min)
            };
            let far = points.iter().max_by(|a, b| lone(a).total_cmp(&lone(b)));
            groups.push(*far.unwrap_or(first));
        }
        let mut share = [0.0f32; GROUPS];
        for _ in 0..10 {
            let mut sums = [(Lab::default(), 0.0f32); GROUPS];
            for p in &points {
                let near = |n: &usize| apart(groups[*n], *p);
                let n = (0..GROUPS).min_by(|a, b| near(a).total_cmp(&near(b)));
                let (sum, count) = &mut sums[n.unwrap_or(0)];
                (sum.l, sum.a, sum.b) = (sum.l + p.l, sum.a + p.a, sum.b + p.b);
                *count += 1.0;
            }
            for (n, (sum, count)) in sums.into_iter().enumerate() {
                share[n] = count / points.len() as f32;
                if count > 0.0 {
                    groups[n] = Lab {
                        l: sum.l / count,
                        a: sum.a / count,
                        b: sum.b / count,
                    };
                }
            }
        }
        let best = |score: &dyn Fn(Lab, f32) -> f32| {
            let some = (0..GROUPS).filter(|n| share[*n] > 0.004);
            let score = |n: &usize| score(groups[*n], share[*n]);
            let best = some.max_by(|a, b| score(a).total_cmp(&score(b)));
            groups[best.unwrap_or(0)]
        };
        let hues = |a: Lab, b: Lab| (a.a - b.a).hypot(a.b - b.b);
        let main = best(&|color, share| share * (0.04 + color.strength()));
        let accent =
            best(&|color, share| share.powf(0.25) * color.strength() * (0.05 + hues(color, main)));
        let second =
            best(&|color, _| color.strength() * hues(color, main).min(hues(color, accent)));
        let count = points.len() as f32;
        Self {
            main,
            accent,
            second,
            deep: best(&|color, _| color.strength() - color.l),
            light: best(&|color, _| color.l),
            lightness: points.iter().map(|p| p.l).sum::<f32>() / count,
            strength: points.iter().map(|p| p.strength()).sum::<f32>() / count,
        }
    }

    /// For a song without a cover: a hue that is always this song's.
    pub fn without(seed: u64) -> Self {
        let hue = |turn: f32, l: f32| {
            let way = egui::Vec2::angled((chance(seed) + turn) * std::f32::consts::TAU);
            Lab {
                l,
                a: way.x * 0.12,
                b: way.y * 0.12,
            }
        };
        Self {
            main: hue(0.0, 0.45),
            accent: hue(0.12, 0.6),
            second: hue(0.4, 0.7),
            deep: hue(-0.05, 0.2),
            light: hue(0.15, 0.85),
            lightness: 0.5,
            strength: 0.12,
        }
    }

    pub fn hour(&self) -> Hour {
        // (Reds, oranges and yellows: what burns.)
        let warm = self.main.a > -0.02 && self.main.b > 0.03;
        if self.lightness < 0.42 {
            Hour::Night
        } else if self.lightness > 0.8 && self.strength < 0.06 {
            Hour::Mist
        } else if warm && self.strength > 0.11 {
            Hour::Blaze
        } else {
            Hour::Dusk
        }
    }
}

/// A number that is always the same for a song's ID (FNV-1a).
pub fn seed(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A song's letters: a few suit its light and its pace, and it always has the
/// same one of them. Its words must all be in one hand: a script the fun ones
/// lack has the plain ones.
fn letters(seed: u64, hour: Hour, slow: bool, lines: &[Line]) -> Letters {
    use Letters::*;
    let every = || lines.iter().flat_map(|line| line.text.chars());
    let kana = |c| matches!(c, '\u{3041}'..='\u{30ff}');
    let some: &[Letters] = if every().any(kana) {
        if slow {
            &[Marker, Heavy]
        } else {
            &[Block, Marker, Heavy]
        }
    } else {
        // (Latin, with its accents.)
        let latin = |c: &char| matches!(c, '\0'..='\u{24f}' | '\u{1e00}'..='\u{1eff}');
        let letters = every().filter(|c| c.is_alphabetic());
        let (own, others): (Vec<char>, Vec<char>) = letters.partition(latin);
        // (More than a word or two in another script.)
        if others.len() * 10 > own.len() {
            return Plain;
        }
        // (Polish, Czech, Turkish...: not all have their letters.)
        let far = |c: &char| *c > '\u{ff}' && !matches!(c, '\u{152}' | '\u{153}');
        if own.iter().any(far) {
            &[Tall, Loud, Fashion, Script, Sign, Comic]
        } else {
            match (hour, slow) {
                (Hour::Mist, true) => &[Fine, Script, Fashion, Soft],
                (Hour::Mist, false) => &[Soft, Round, Groovy, Fashion, Brush],
                (Hour::Blaze, true) => &[Soft, Groovy, Retro, Fashion],
                (Hour::Blaze, false) => &[Loud, Comic, Groovy, Fat, Sign, Brush],
                (Hour::Dusk, true) => &[Script, Fine, Soft, Retro],
                (Hour::Dusk, false) => &[Round, Soft, Groovy, Fat, Brush, Retro],
                (Hour::Night, true) => &[Fine, Fashion, Retro, Script],
                (Hour::Night, false) => &[Tall, Synth, Sign, Retro, Brush, Comic],
            }
        }
    };
    some[(chance(seed ^ 0x1e77) * (some.len() as f32 - 0.01)) as usize]
}

/// A song as the stage sees it.
#[derive(Clone, Debug)]
pub struct Song {
    pub seed: u64,
    pub palette: Palette,
    pub hour: Hour,
    /// The place and its weather; `None` until its words are known, or known
    /// not to be there.
    pub place: Option<(Land, Air)>,
    /// How long it is, in seconds.
    pub length: f64,
    /// When each thing a word leaves behind comes.
    pub marks: Vec<f64>,
    /// What its words are written with.
    pub letters: Letters,
    /// How fast they come, from its start to its end, 0 to 1.
    outline: Vec<f32>,
}

/// The most things left behind: a fast song's are for every few words.
const MARKS: usize = 260;

impl Song {
    /// `lines`: its words, with or without times; `None` while they are
    /// still looked for.
    pub fn new(
        id: &str,
        title: &str,
        palette: Palette,
        length: f64,
        lines: Option<&[Line]>,
    ) -> Self {
        let seed = seed(id);
        let place = lines.map(|lines| {
            // (The name says three times as much as a line.)
            let named = std::iter::repeat_n(title, 3);
            let sung = lines.iter().map(|line| line.text.as_str());
            let words = named.chain(sung).collect::<Vec<_>>().join("\n");
            let words = words.to_lowercase();
            (
                most(&Land::ALL, seed, |land| told(&words, names_of(land))),
                most(&Air::ALL, seed >> 8, |air| told(&words, names_in(air))),
            )
        });
        let words = lines.unwrap_or_default().iter().flat_map(|l| &l.words);
        let mut starts: Vec<f64> = words.map(|word| word.start).collect();
        // (Two voices can be out of turn.)
        starts.sort_by(f64::total_cmp);
        let last = starts.last().map_or(0.0, |last| last + 5.0);
        let length = length.max(last).max(30.0);
        let slow = !starts.is_empty() && (starts.len() as f64) < length * 0.9;
        if starts.is_empty() {
            // (No times: they come evenly.)
            starts = (0..140)
                .map(|n| length * (f64::from(n) + 0.5) / 140.0)
                .collect();
        }
        let hour = palette.hour();
        const STEPS: usize = 128;
        let mut outline: Vec<f32> = (0..=STEPS)
            .map(|step| {
                let at = length * step as f64 / STEPS as f64;
                let near = |start: &f64| (-((start - at) / 5.0).powi(2)).exp();
                starts.iter().map(near).sum::<f64>() as f32
            })
            .collect();
        let top = outline.iter().copied().fold(0.01, f32::max);
        outline.iter_mut().for_each(|step| *step /= top);
        let every = starts.len().div_ceil(MARKS);
        Self {
            seed,
            hour,
            palette,
            place,
            length,
            marks: starts.into_iter().step_by(every).collect(),
            letters: letters(seed, hour, slow, lines.unwrap_or_default()),
            outline,
        }
    }

    /// How fast the words come at `through` of the song (0 to 1), 0 to 1.
    pub fn pace(&self, through: f32) -> f32 {
        let at = through.clamp(0.0, 1.0) * (self.outline.len() - 1) as f32;
        let (n, t) = (at as usize, at.fract());
        let next = self.outline[(n + 1).min(self.outline.len() - 1)];
        crate::motion::mix(self.outline[n], next, t)
    }

    /// How far through the song `at` is, 0 to 1.
    pub fn through(&self, at: f64) -> f32 {
        (at / self.length).clamp(0.0, 1.0) as f32
    }
}

/// Songs with every kind of cover the demo has, and some hard ones.
#[cfg(test)]
pub fn some_songs() -> Vec<Song> {
    use crate::demo::{Covers, cover_of};
    use egui::Color32;
    let mut covers = Vec::new();
    for kind in [Covers::Pastel, Covers::Dark, Covers::Bright, Covers::Pale] {
        covers.extend((0..12).map(|n| cover_of(&format!("demo://cover/{n}"), kind)));
    }
    let plain = |color| ColorImage::filled([24, 24], color);
    covers.extend([Color32::BLACK, Color32::WHITE, Color32::GRAY].map(plain));
    covers.extend([Color32::RED, Color32::GREEN, Color32::BLUE, Color32::YELLOW].map(plain));
    let song = |(n, cover): (usize, &ColorImage)| {
        let palette = Palette::of(&crate::colors::shrink(cover, 24));
        Song::new(&format!("song{n}"), "", palette, 200.0, Some(&[]))
    };
    covers.iter().enumerate().map(song).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    fn lines(words: &[&str]) -> Vec<Line> {
        use ytfast_core::lyrics as core;
        let line = |(n, text): (usize, &&str)| core::LyricLine {
            start_ms: Some(5_000 + 4_000 * n as u64),
            end_ms: Some(9_000 + 4_000 * n as u64),
            text: text.to_string(),
            words: Vec::new(),
        };
        crate::lyrics::Lyrics::from(core::Lyrics {
            lines: words.iter().enumerate().map(line).collect(),
            synced: true,
            ..Default::default()
        })
        .lines
    }

    fn place(title: &str, words: &[&str]) -> (Land, Air) {
        let palette = Palette::without(1);
        let song = Song::new("id", title, palette, 200.0, Some(&lines(words)));
        song.place.unwrap()
    }

    #[test]
    fn the_words_choose_the_place_in_any_script() {
        let city = place("Untitled", &["Rain in the city", "Every street I know"]);
        assert_eq!(city, (Land::City, Air::Rain));
        assert_eq!(place("Ocean Eyes", &["I fall into you"]).0, Land::Sea);
        let hill = place("春の山", &["花びらが舞う", "山の向こうへ"]);
        assert_eq!(hill, (Land::Mountains, Air::Petals));
        assert_eq!(place("바다", &["너와 나"]).0, Land::Sea);
        assert_eq!(place("Aag", &["dil ki aag"]).1, Air::Embers);
        // Whole words: a season is no sea, a train no rain.
        assert_eq!(told("a season on the train", names_of(Land::Sea)), 0);
        assert_eq!(told("a season on the train", names_in(Air::Rain)), 0);
        assert_eq!(told("waves, wave. waved", names_of(Land::Sea)), 2);
    }

    #[test]
    fn a_song_is_the_same_each_time_and_songs_differ() {
        let nothing = lines(&["Oh oh oh", "Baby, baby"]);
        let made =
            |id: &str| Song::new(id, "Untitled", Palette::without(3), 200.0, Some(&nothing)).place;
        assert_eq!(made("one"), made("one"));
        // Words that name no place still give one, and not always the same.
        let ids: Vec<String> = (0..60).map(|n| format!("song{n}")).collect();
        for land in Land::ALL {
            let some = ids.iter().any(|id| made(id).unwrap().0 == land);
            assert!(some, "{land:?} is nobody's");
        }
        for air in Air::ALL {
            assert!(ids.iter().any(|id| made(id).unwrap().1 == air), "{air:?}");
        }
        // Not known until the words are, or are known not to be there.
        let unknown = Song::new("one", "Untitled", Palette::without(3), 200.0, None);
        assert_eq!(unknown.place, None);
        let none = Song::new("one", "Untitled", Palette::without(3), 200.0, Some(&[]));
        assert!(none.place.is_some() && none.marks.len() == 140);
        assert!(none.pace(0.0) > 0.0 && none.pace(1.0).is_finite());
    }

    #[test]
    fn the_cover_chooses_the_hour() {
        let hour = |a: Color32, b: Color32| {
            let pixels = (0..576).map(|n| if n % 3 == 0 { a } else { b }).collect();
            Palette::of(&ColorImage::new([24, 24], pixels)).hour()
        };
        let rgb = Color32::from_rgb;
        assert_eq!(hour(rgb(200, 20, 120), rgb(10, 8, 26)), Hour::Night);
        assert_eq!(hour(rgb(250, 214, 186), rgb(228, 232, 234)), Hour::Mist);
        assert_eq!(hour(rgb(214, 20, 40), rgb(255, 170, 30)), Hour::Blaze);
        assert_eq!(hour(rgb(230, 150, 190), rgb(110, 100, 180)), Hour::Dusk);
        assert_eq!(hour(Color32::BLACK, Color32::BLACK), Hour::Night);
        assert_eq!(hour(Color32::WHITE, Color32::WHITE), Hour::Mist);
        assert_eq!(Palette::without(9).hour(), Hour::Dusk);
    }

    #[test]
    fn a_fast_song_leaves_no_more_than_the_stage_can_hold() {
        let long = "one two three four five six seven eight nine ten";
        let song = |id: &str, words: &[&str]| {
            Song::new(id, "", Palette::without(1), 200.0, Some(&lines(words)))
        };
        let fast = song("id", &[long; 48]);
        assert!(fast.marks.len() <= MARKS && fast.marks.len() > MARKS / 2);
        let slow = song("id", &["one"]);
        assert!(slow.pace(0.03) > 0.9 && slow.pace(0.9) < 0.1);
        // (And its letters go with its pace.)
        for id in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            let (fast, slow) = (song(id, &[long; 48]).letters, song(id, &["one"]).letters);
            assert!(!matches!(fast, Letters::Script | Letters::Fine));
            assert!(!matches!(
                slow,
                Letters::Round | Letters::Fat | Letters::Brush
            ));
        }
    }

    /// A song has the same letters each time, songs have different ones, and
    /// none has letters its words are not all in.
    #[test]
    fn a_song_has_letters_of_its_own_that_can_write_it() {
        use Letters::*;
        let of = |n: usize, words: &str| {
            let id = format!("s{n}");
            let song = || {
                let palette = Palette::without(seed(&id));
                Song::new(&id, "", palette, 200.0, Some(&lines(&[words]))).letters
            };
            assert_eq!(song(), song());
            song()
        };
        let kinds = |words: &str| {
            let mut seen: Vec<Letters> = Vec::new();
            for n in 0..400 {
                let letters = of(n, words);
                if !seen.contains(&letters) {
                    seen.push(letters);
                }
            }
            seen
        };
        assert!(kinds("Over the sea").len() >= 4);
        // And by its light and its pace, all of them.
        let mut seen: Vec<Letters> = Vec::new();
        for hour in [Hour::Night, Hour::Dusk, Hour::Blaze, Hour::Mist] {
            for slow in [false, true] {
                let own = |n| letters(seed(&format!("s{n}")), hour, slow, &lines(&["Oh"]));
                seen.extend((0..200).map(own));
            }
        }
        for (letters, _) in Letters::FONTS {
            let latin = !matches!(letters, Block | Marker);
            assert_eq!(seen.contains(&letters), latin, "{letters:?}");
        }
        for letters in kinds("Zażółć gęślą jaźń") {
            assert!([Tall, Loud, Fashion, Script, Sign, Comic].contains(&letters));
        }
        for letters in kinds("夜の街に光がともる") {
            assert!([Block, Marker, Heavy].contains(&letters));
        }
        for words in [
            "Я тебя люблю",
            "사랑해 baby",
            "मैं तुमसे प्यार",
            "我爱你",
            "حبيبي",
        ] {
            assert_eq!(kinds(words), [Plain], "{words}");
        }
    }
}
