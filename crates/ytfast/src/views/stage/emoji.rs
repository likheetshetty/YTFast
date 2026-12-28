//! The emoji Messages puts in place of some words, in colour (egui's own
//! have one). They are Google's Noto Emoji, side by side in one picture; of
//! it only those a song uses are kept while it plays.

use egui::{
    Color32, ColorImage, Context, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, Vec2, pos2,
};

/// Each, in the picture's order, and the words it can stand for.
const ALL: [(&str, &str); 110] = [
    ("🐐", "goat goats"),
    ("🔥", "fire fires flame flames burn burning fuego aag 火 炎"),
    (
        "❤",
        "love heart hearts amor corazon corazón dil pyaar pyar ishq mohabbat 愛 恋",
    ),
    ("💔", "heartbreak heartbreaks heartbroken heartache"),
    ("💋", "kiss kisses kissed kissing beso besos besame bésame"),
    (
        "👀",
        "eye eyes look looking watching ojos aankhen aankhein 目 瞳",
    ),
    (
        "😭",
        "cry cries crying cried tear tears lagrimas lágrimas llorar aansu 涙 泣",
    ),
    ("😂", "laugh laughs laughing laughter haha hahaha 笑"),
    ("💀", "dead death die died dying skull bones"),
    ("👑", "crown king kings queen queens rey reina raja rani 王"),
    ("💎", "diamond diamonds jewel jewels"),
    ("💰", "money cash rich dinero paisa paise 金"),
    ("🌙", "moon moonlight luna chaand chand 月"),
    ("⭐", "star stars estrella estrellas sitara sitare 星"),
    ("☀", "sun sunshine sunlight sol sooraj suraj 陽"),
    ("🌈", "rainbow rainbows arcoiris 虹"),
    ("🌧", "rain rains raining rainy lluvia baarish barish 雨"),
    ("❄", "snow snowing winter snowflake nieve 雪 冬"),
    ("🧊", "ice icy"),
    ("⚡", "lightning electric electricity 雷"),
    ("🌊", "wave waves ocean oceans sea mar samundar 波 海"),
    ("🌹", "rose roses gulaab 薔"),
    (
        "🌸",
        "flower flowers blossom blossoms flor flores phool 花 桜",
    ),
    ("🌴", "palm palms paradise island beach playa"),
    ("🌍", "world earth mundo duniya"),
    ("🏠", "home house casa ghar 家"),
    ("🚗", "car cars drive driving drove highway"),
    ("✈", "plane planes airplane jet airport"),
    ("🚀", "rocket rockets spaceship"),
    ("⛵", "boat boats ship sail sailing 船"),
    ("🚂", "train trains"),
    ("🎸", "guitar guitars guitarra"),
    ("🥁", "drum drums drummer"),
    ("🎤", "mic microphone sing sings singing sang canta cantar"),
    (
        "🎶",
        "music song songs melody melodies tune musica música cancion canción gaana 歌",
    ),
    ("📞", "phone phones telephone ringing"),
    ("💌", "letter letters"),
    (
        "📷",
        "photo photos photograph photographs picture pictures camera foto 写",
    ),
    ("🎬", "movie movies film films cinema"),
    ("👻", "ghost ghosts haunted haunting fantasma"),
    ("👽", "alien aliens"),
    ("🤖", "robot robots machine"),
    ("😈", "devil devils demon demons diablo wicked"),
    ("😇", "angel angels heaven farishta 天"),
    ("🦋", "butterfly butterflies mariposa mariposas 蝶"),
    ("🐍", "snake snakes"),
    ("🐺", "wolf wolves lobo loba howl"),
    ("🦁", "lion lions"),
    ("🐯", "tiger tigers"),
    ("🐶", "dog dogs puppy hound hounds perro 犬"),
    ("🐱", "cat cats kitten kitty gato 猫"),
    ("🐝", "bee bees"),
    ("🍯", "honey"),
    ("🐦", "bird birds pajaro pájaro panchi 鳥"),
    ("🦅", "eagle eagles"),
    ("🐎", "horse horses pony stallion 馬"),
    ("🐟", "fish fishes 魚"),
    ("🍎", "apple apples"),
    ("🍒", "cherry cherries"),
    ("🍓", "strawberry strawberries"),
    ("🍑", "peach peaches"),
    ("🍉", "watermelon"),
    ("🍋", "lemon lemons"),
    ("🍬", "candy sugar sweets"),
    ("🍫", "chocolate"),
    ("🍷", "wine vino sharaab 酒"),
    ("🍸", "drink drinks drinking drunk cocktail martini"),
    ("☕", "coffee espresso cafe café tea chai"),
    ("🍕", "pizza"),
    ("🎂", "birthday cake"),
    ("🎁", "gift gifts present presents"),
    ("🎄", "christmas xmas santa navidad"),
    ("🎉", "party parties partying celebrate celebration fiesta"),
    ("🪩", "disco discotheque"),
    (
        "💃",
        "dance dances danced dancing dancer baila bailar bailando naach nacho 踊 舞",
    ),
    ("🏃", "run runs running ran corre bhaag 走"),
    ("😴", "sleep sleeping asleep sleepless 眠"),
    ("🛏", "bed beds bedroom cama"),
    ("🔑", "key keys llave 鍵"),
    ("🔒", "lock locked"),
    ("💣", "bomb bombs dynamite tnt"),
    ("💥", "boom bang explode explodes explosion"),
    ("🕯", "candle candles"),
    ("⏰", "clock clocks alarm 時"),
    ("📖", "book books story stories page pages 本"),
    ("👋", "goodbye bye hello adios adiós hola alvida"),
    ("🙏", "pray prays prayer prayers praying amen dua 祈"),
    ("✌", "peace paz"),
    ("💪", "strong stronger strongest strength power fuerte 強"),
    ("🧠", "brain mind mente dimaag"),
    ("👄", "lips lip mouth labios honth 唇"),
    ("👟", "shoes sneakers"),
    ("👗", "dress dresses vestido"),
    ("👠", "heels stilettos"),
    ("🕶", "sunglasses shades"),
    ("💍", "ring rings wedding marry married"),
    ("🎈", "balloon balloons"),
    (
        "🏆",
        "trophy win wins winner winners winning champion champions",
    ),
    ("🩸", "blood bleed bleeding bleeds sangre 血"),
    ("🤡", "clown clowns fool fools joke"),
    (
        "🤫",
        "hush shh secret secrets quiet whisper whispers silence 静",
    ),
    ("🥵", "hot hotter heat sweat sweating"),
    ("🥶", "cold freeze freezing frozen frío frio thand 寒"),
    ("😎", "cool"),
    ("🤪", "crazy insane loco loca pagal deewana"),
    ("😊", "smile smiles smiling smiled happy feliz khush"),
    ("☁", "cloud clouds cloudy sky nube cielo aasman 雲 空"),
    ("🪽", "wing wings feather alas 翼 羽"),
    ("🪞", "mirror mirrors espejo 鏡"),
    ("🌃", "city cities town ciudad sheher 街"),
];

/// The picture: so many in a row, each this large, in pixels.
const FILE: &[u8] = include_bytes!("../../../assets/emoji.webp");
const ROW: usize = 11;
const SIDE: usize = 96;

/// The emoji that says `word`, by its place in the picture.
pub fn of(word: &str) -> Option<usize> {
    let small = word.to_lowercase();
    let bare = small.trim_matches(|c: char| !c.is_alphanumeric());
    (!bare.is_empty()).then_some(())?;
    ALL.iter()
        .position(|(_, names)| names.split(' ').any(|name| name == bare))
}

/// The ones a song uses.
pub struct Sheet {
    texture: TextureHandle,
    used: Vec<usize>,
}

impl Sheet {
    pub fn new(ctx: &Context, used: Vec<usize>) -> Option<Self> {
        (!used.is_empty()).then_some(())?;
        let all = image::load_from_memory_with_format(FILE, image::ImageFormat::WebP)
            .ok()?
            .into_rgba8();
        let size = [used.len().min(ROW) * SIDE, used.len().div_ceil(ROW) * SIDE];
        let mut picture = ColorImage::filled(size, Color32::TRANSPARENT);
        for (n, emoji) in used.iter().enumerate() {
            let (to, from) = (place(n), place(*emoji));
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let [r, g, b, a] = all.get_pixel((from.0 + x) as u32, (from.1 + y) as u32).0;
                    picture.pixels[(to.1 + y) * size[0] + to.0 + x] =
                        Color32::from_rgba_unmultiplied(r, g, b, a);
                }
            }
        }
        let texture = ctx.load_texture("stage-emoji", picture, egui::TextureOptions::LINEAR);
        Some(Self { texture, used })
    }

    /// Draws one, `side` large, about `at`.
    pub fn paint(&self, p: &Painter, emoji: usize, at: Pos2, side: f32, angle: f32, shown: f32) {
        let Some(n) = self.used.iter().position(|used| *used == emoji) else {
            return;
        };
        let (x, y) = place(n);
        let size = self.texture.size_vec2();
        let from = pos2(x as f32 / size.x, y as f32 / size.y);
        let uv = Rect::from_min_size(from, Vec2::splat(SIDE as f32) / size);
        let mut mesh = Mesh::with_texture(self.texture.id());
        let place = Rect::from_center_size(at, Vec2::splat(side));
        let faint = Color32::from_white_alpha((shown.clamp(0.0, 1.0) * 255.0) as u8);
        mesh.add_rect_with_uv(place, uv, faint);
        mesh.rotate(egui::emath::Rot2::from_angle(angle), at);
        p.add(Shape::mesh(mesh));
    }
}

/// Where the `n`th of a picture is, in pixels.
fn place(n: usize) -> (usize, usize) {
    (n % ROW * SIDE, n / ROW * SIDE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_has_its_emoji_and_every_emoji_is_in_the_picture() {
        let named = |word: &str| of(word).map(|n| ALL[n].0);
        for (word, emoji) in [
            ("goat", Some("🐐")),
            ("GOAT!", Some("🐐")),
            ("(fire)", Some("🔥")),
            ("corazón,", Some("❤")),
            ("猫", Some("🐱")),
            ("goatee", None),
            ("the", None),
            ("...", None),
        ] {
            assert_eq!(named(word), emoji, "{word}");
        }
        let all = image::load_from_memory(FILE).unwrap().into_rgba8();
        assert_eq!(all.width() as usize, ROW * SIDE);
        assert_eq!(all.height() as usize, ALL.len().div_ceil(ROW) * SIDE);
        let mut words: Vec<&str> = Vec::new();
        for (n, (emoji, names)) in ALL.iter().enumerate() {
            let (x, y) = place(n);
            let seen = |x: usize, y: usize| all.get_pixel(x as u32, y as u32).0[3] > 100;
            let inked = (0..SIDE * SIDE)
                .filter(|i| seen(x + i % SIDE, y + i / SIDE))
                .count();
            assert!(inked > SIDE * SIDE / 8, "{emoji} is not there");
            words.extend(names.split(' '));
        }
        // No word is two emoji's.
        let count = words.len();
        words.sort_unstable();
        words.dedup();
        assert!(words.len() == count && !words.contains(&""));
    }

    #[test]
    fn a_song_keeps_only_the_emoji_it_uses() {
        let ctx = Context::default();
        assert!(Sheet::new(&ctx, Vec::new()).is_none());
        let sheet = Sheet::new(&ctx, vec![109, 0, 50]).unwrap();
        assert_eq!(sheet.texture.size(), [3 * SIDE, SIDE]);
        let many = Sheet::new(&ctx, (0..13).collect()).unwrap();
        assert_eq!(many.texture.size(), [ROW * SIDE, 2 * SIDE]);
    }
}
