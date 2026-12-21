//! Pressing the demo's buttons by name from outside, for the demo opened
//! out of the way (`app::demo_away`): `ytfast --demo --press "Name"` hands
//! the name to the demo running (`instance.rs`), which presses the button
//! itself, as a screen reader's press, at its next frame.
//!
//! `tools/look/demo.ps1` pressed through Windows' UI Automation before. A
//! press there brings the window in front, whatever the window asks for,
//! and so takes the keyboard from whoever uses the computer; reading the
//! names there does not, and the script still does that.
//!
//! The demo also saves a picture of its own window (`--shot file.png`) and
//! the list of its named parts with their places (`--names file.txt`):
//! while the screen sleeps, Windows gives a script neither (`PrintWindow`
//! returns a blank picture, UI Automation an empty tree), and the owner's
//! screen sleeps whenever they are away.
//!
//! And it has a made-up pointer (`--pointer "over Name"`, `"at 520,300"`,
//! `down`, `up`, `click`, `menu`, `wheel 0,-300`, `off`), for what shows
//! only under one: a row's buttons, a card's play button, a menu opened
//! with the right button, a row being dragged, a list scrolled to its end.
//! The demo out of the way never has the real
//! pointer over it, and a mouse message posted to its window is taken as
//! gone at once; this one is handed to egui with the frame's input, so the
//! real pointer stays where its owner has it. For the same pictures, the
//! demo out of the way draws as the window in front does, though it never
//! has the keyboard: egui counts nothing as having the keyboard in a
//! window that has not, so the search box's suggestions never opened.
//!
//! And it takes a film of itself (`--film "45|folder|press Name"`): so many
//! frames one after another, each a sixtieth of a second of the demo's own
//! clock after the one before, however long it took to draw and to keep,
//! saved at half size as `000.png`, `001.png`... in the folder, then
//! `done.txt`. What starts the film (a press, or a step of the made-up
//! pointer) is carried out in its first frame. One picture cannot show
//! whether something moves well; the frames of a film can, and they are
//! the same on every run, as nothing in them depends on the real clock
//! (what YTFast times by the real clock, a short message for one, is not
//! for a film).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use egui::accesskit;

/// The most presses kept waiting: a script sends one at a time.
const MOST_WAITING: usize = 32;

/// A film's frames are this far apart on the demo's clock: sixty a second.
const FILM_STEP: f64 = 1.0 / 60.0;

/// The most frames in one film (four seconds; each is kept in memory at
/// half size until the film ends).
const MOST_FILM: usize = 240;

/// A film being taken.
struct Film {
    /// Where its frames go.
    folder: std::path::PathBuf,
    /// Frames still to draw.
    left: usize,
    /// The clock its next frame is drawn at, in egui's seconds: from the
    /// window's own time at the first frame on, a step each frame.
    clock: Option<f64>,
    /// Pictures asked of the window that have not come yet.
    coming: usize,
    /// The frames taken, at half size.
    frames: Vec<egui::ColorImage>,
}

impl Film {
    /// Writes the frames as `000.png`, `001.png`... and then `done.txt`
    /// (how many), which says they are all there.
    fn save(self) {
        let saved = std::fs::create_dir_all(&self.folder).and_then(|()| {
            for (i, frame) in self.frames.iter().enumerate() {
                let [width, height] = frame.size;
                let mut png = Vec::new();
                image::write_buffer_with_format(
                    &mut std::io::Cursor::new(&mut png),
                    frame.as_raw(),
                    width as u32,
                    height as u32,
                    image::ExtendedColorType::Rgba8,
                    image::ImageFormat::Png,
                )
                .map_err(std::io::Error::other)?;
                write_whole(&self.folder.join(format!("{i:03}.png")), &png)?;
            }
            write_whole(
                &self.folder.join("done.txt"),
                self.frames.len().to_string().as_bytes(),
            )
        });
        if let Err(error) = saved {
            log::warn!("could not save the film: {error}");
        }
    }
}

/// `image` at half its size, each new pixel the mean of four.
fn halved(image: &egui::ColorImage) -> egui::ColorImage {
    let [width, height] = image.size;
    if width == 0 || height == 0 {
        return image.clone();
    }
    let size = [(width / 2).max(1), (height / 2).max(1)];
    let at = |x: usize, y: usize| image.pixels[y.min(height - 1) * width + x.min(width - 1)];
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let four = [
                at(2 * x, 2 * y),
                at(2 * x + 1, 2 * y),
                at(2 * x, 2 * y + 1),
                at(2 * x + 1, 2 * y + 1),
            ];
            let mean = |part: fn(&egui::Color32) -> u8| {
                (four.iter().map(|c| u32::from(part(c))).sum::<u32>() / 4) as u8
            };
            pixels.push(egui::Color32::from_rgba_premultiplied(
                mean(egui::Color32::r),
                mean(egui::Color32::g),
                mean(egui::Color32::b),
                mean(egui::Color32::a),
            ));
        }
    }
    egui::ColorImage::new(size, pixels)
}

/// What the made-up pointer does next, one step a frame.
#[derive(Debug, PartialEq)]
enum Step {
    /// Goes to a point of the window, in points.
    At(egui::Pos2),
    /// Goes over the middle of the part so named.
    Over(String),
    /// Presses a button where it is (true), or lets go of it.
    Button(egui::PointerButton, bool),
    /// Turns its wheel where it is: what is under it moves this far, in
    /// points (up, with a `y` under 0: what was below comes into sight).
    Wheel(egui::Vec2),
    /// Feed the demo's focused text field without taking desktop focus.
    Text(String),
    Enter(bool),
    /// Leaves the window.
    Off,
}

/// One named part the window drew: its name, what it is, and where (in
/// points, when it has a place).
struct Part {
    name: String,
    id: accesskit::NodeId,
    role: accesskit::Role,
    place: Option<accesskit::Rect>,
}

/// The window's named parts, and the presses waiting for them.
#[derive(Default)]
pub struct Driver {
    /// The names to press, in the order asked.
    waiting: Vec<String>,
    /// Every named part the window last drew, as they are read: from the
    /// top down, and from the left in one row (those without a place
    /// last). egui hands them over in no order.
    named: Vec<Part>,
    /// The pictures asked for, by the file each goes to.
    shots: Vec<std::path::PathBuf>,
    /// The window was asked for a picture, which has not come yet.
    shooting: bool,
    /// The lists of names asked for, by the file each goes to.
    lists: Vec<std::path::PathBuf>,
    /// Where the made-up pointer is, in points: nowhere until it is put
    /// somewhere, and after it has left.
    pointer: Option<egui::Pos2>,
    /// What the made-up pointer does next, in the order asked.
    steps: VecDeque<Step>,
    /// The frames the window has drawn: each costs the processor a few
    /// milliseconds, so how many it draws while nothing changes is what
    /// to measure (the list of names begins with the count).
    frames: u64,
    /// The film being taken, if one is.
    film: Option<Film>,
}

/// The driver, shared by the app (which is handed the presses) and the
/// window's egui (which carries them out).
pub type Shared = Arc<Mutex<Driver>>;

impl Driver {
    /// Presses the part named `name` at the next frame: "Name", or
    /// "Name#2" for the second so named.
    pub fn press(&mut self, name: String) {
        if self.waiting.len() < MOST_WAITING {
            self.waiting.push(name);
        }
    }

    /// Takes one request: `shot <file>.png`, a picture of the window as it
    /// draws next; `names <file>`, its named parts; or `pointer <what>`,
    /// for the made-up pointer ([`Driver::point`]). A picture goes only to
    /// a `.png` file; anything else is let go.
    pub fn ask(&mut self, request: &str) {
        let (kind, rest) = request.split_once(' ').unwrap_or((request, ""));
        let path = std::path::PathBuf::from(rest.trim());
        let png = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        match kind {
            "shot" if png && self.shots.len() < MOST_WAITING => self.shots.push(path),
            "names" if !rest.trim().is_empty() && self.lists.len() < MOST_WAITING => {
                self.lists.push(path);
            }
            "pointer" => self.point(rest),
            "film" => self.start_film(rest),
            _ => log::warn!("asked for what the demo does not do: {request:?}"),
        }
    }

    /// Starts a film: `<frames>|<folder>|<what starts it>`, the last part
    /// a press (`press Name`) or a step of the made-up pointer (`pointer
    /// click`), carried out in the film's first frame, or nothing. One
    /// film at a time.
    fn start_film(&mut self, request: &str) {
        let mut parts = request.splitn(3, '|');
        let frames = parts.next().and_then(|n| n.trim().parse::<usize>().ok());
        let folder = parts.next().map(str::trim).filter(|f| !f.is_empty());
        let (Some(frames), Some(folder), None) = (frames, folder, &self.film) else {
            log::warn!("not a film the demo can take: {request:?}");
            return;
        };
        self.film = Some(Film {
            folder: folder.into(),
            left: frames.clamp(1, MOST_FILM),
            clock: None,
            coming: 0,
            frames: Vec::new(),
        });
        if let Some(then) = parts.next().map(str::trim).filter(|then| !then.is_empty()) {
            match then.strip_prefix("press ") {
                Some(name) => self.press(name.to_string()),
                None => self.ask(then),
            }
        }
    }

    /// Keeps a picture the window took of itself as the film's next frame.
    fn film_frame(&mut self, image: &egui::ColorImage) {
        if let Some(film) = &mut self.film {
            film.coming = film.coming.saturating_sub(1);
            film.frames.push(halved(image));
        }
    }

    /// The film, once its last frame has come: saved on a thread of its
    /// own, so the window does not wait for it.
    fn finish_film(&mut self) -> Option<std::thread::JoinHandle<()>> {
        let done = self
            .film
            .as_ref()
            .is_some_and(|film| film.left == 0 && film.coming == 0);
        let film = done.then(|| self.film.take()).flatten()?;
        Some(std::thread::spawn(move || film.save()))
    }

    /// Takes one request for the made-up pointer: `over <name>` (the
    /// middle of that part; `Name#2` for the second so named), `at
    /// <x>,<y>` (a point of the window, in points), `down` and `up` (its
    /// first button), `click` (both), `menu` (the second button, pressed
    /// and let go), `wheel <x>,<y>` (its wheel: what is under it moves that
    /// far, in points; `0,-300` brings what was below into sight) and
    /// `off` (it leaves the window). Each step takes a frame, so a press
    /// and its release are a frame apart, as a hand's.
    fn point(&mut self, request: &str) {
        use egui::PointerButton::{Primary, Secondary};
        let request = request.trim();
        let (verb, rest) = request.split_once(' ').unwrap_or((request, ""));
        // "x,y": two numbers.
        let pair = |words: &str| {
            let (x, y) = words.split_once(',')?;
            let (x, y) = (x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?);
            (x.is_finite() && y.is_finite()).then_some((x, y))
        };
        let steps = match (verb, rest.trim()) {
            ("text", words) if !words.is_empty() => vec![Step::Text(words.to_owned())],
            ("enter", "") => vec![Step::Enter(true), Step::Enter(false)],
            ("off", "") => vec![Step::Off],
            ("down", "") => vec![Step::Button(Primary, true)],
            ("up", "") => vec![Step::Button(Primary, false)],
            ("click", "") => vec![Step::Button(Primary, true), Step::Button(Primary, false)],
            ("menu", "") => vec![
                Step::Button(Secondary, true),
                Step::Button(Secondary, false),
            ],
            ("over", name) if !name.is_empty() => vec![Step::Over(name.to_owned())],
            ("at", point) => pair(point)
                .map(|(x, y)| vec![Step::At(egui::pos2(x, y))])
                .unwrap_or_default(),
            ("wheel", by) => pair(by)
                .map(|(x, y)| vec![Step::Wheel(egui::vec2(x, y))])
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        if steps.is_empty() {
            log::warn!("asked of the pointer what it does not do: {request:?}");
        } else if self.steps.len() + steps.len() <= MOST_WAITING {
            self.steps.extend(steps);
        }
    }

    /// Carries out the made-up pointer's next step: what egui is told of
    /// it with this frame's input. A part not on screen, or a button asked
    /// of a pointer that is nowhere, is said in the log and let go.
    fn step(&mut self) -> Vec<egui::Event> {
        let Some(step) = self.steps.pop_front() else {
            return Vec::new();
        };
        let to = |pointer: &mut Option<egui::Pos2>, pos: egui::Pos2| {
            *pointer = Some(pos);
            vec![egui::Event::PointerMoved(pos)]
        };
        match step {
            Step::At(pos) => to(&mut self.pointer, pos),
            Step::Over(name) => match self.part(&name).and_then(|part| part.place) {
                Some(place) => {
                    let middle = egui::pos2(
                        ((place.x0 + place.x1) / 2.0) as f32,
                        ((place.y0 + place.y1) / 2.0) as f32,
                    );
                    to(&mut self.pointer, middle)
                }
                None => {
                    log::warn!("asked to point at {name:?}, which is not on screen");
                    Vec::new()
                }
            },
            Step::Button(button, pressed) => match self.pointer {
                Some(pos) => vec![egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
                None => {
                    log::warn!("the pointer was asked for a button, and is nowhere");
                    Vec::new()
                }
            },
            Step::Wheel(delta) => match self.pointer {
                Some(_) => vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta,
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                }],
                None => {
                    log::warn!("the pointer was asked for its wheel, and is nowhere");
                    Vec::new()
                }
            },
            Step::Text(text) => vec![egui::Event::Text(text)],
            Step::Enter(pressed) => vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            Step::Off => {
                self.pointer = None;
                vec![egui::Event::PointerGone]
            }
        }
    }

    /// The named parts as lines of `role<tab>name<tab>x<tab>y<tab>width
    /// <tab>height`, in points; a part without a place has none. Before
    /// them, one line: `frames<tab>` and the frames drawn so far.
    fn list(&self) -> String {
        let mut lines = format!("frames\t{}\n", self.frames);
        for part in &self.named {
            let role = format!("{:?}", part.role).to_lowercase();
            let name = part.name.replace(['\t', '\n', '\r'], " ");
            let place = part.place.map_or_else(String::new, |r| {
                format!(
                    "\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                    r.x0,
                    r.y0,
                    r.x1 - r.x0,
                    r.y1 - r.y0
                )
            });
            lines.push_str(&format!("{role}\t{name}{place}\n"));
        }
        lines
    }

    /// The part `wanted` names ("Name", or "Name#2" for the second so
    /// named, counted from the top down, then from the left), among those
    /// last drawn.
    fn part(&self, wanted: &str) -> Option<&Part> {
        let (name, nth) = match wanted.rsplit_once('#') {
            Some((name, n)) => match n.parse::<usize>() {
                Ok(n) if n > 0 => (name, n),
                _ => (wanted, 1),
            },
            None => (wanted, 1),
        };
        self.named
            .iter()
            .filter(|part| part.name == name)
            .nth(nth - 1)
    }

    /// The presses waiting, as the clicks a screen reader would ask for;
    /// a name not on screen is said in the log and let go.
    fn take_clicks(&mut self) -> Vec<accesskit::ActionRequest> {
        std::mem::take(&mut self.waiting)
            .into_iter()
            .filter_map(|wanted| {
                let found = self.part(&wanted).map(|part| part.id);
                if found.is_none() {
                    log::warn!("asked to press {wanted:?}, which is not on screen");
                }
                Some(accesskit::ActionRequest {
                    action: accesskit::Action::Click,
                    target_tree: accesskit::TreeId::ROOT,
                    target_node: found?,
                    data: None,
                })
            })
            .collect()
    }

    /// Keeps the names of what a frame drew, and writes the lists asked
    /// for.
    fn note(&mut self, update: &accesskit::TreeUpdate) {
        self.named = update
            .nodes
            .iter()
            .filter_map(|(id, node)| {
                Some(Part {
                    name: node.label()?.to_owned(),
                    id: *id,
                    role: node.role(),
                    place: node.bounds(),
                })
            })
            .collect();
        // As they are read, so that "Name#2" is the same part every time.
        self.named.sort_by(|a, b| {
            use std::cmp::Ordering;
            let corner = |part: &Part| part.place.map(|place| (place.y0, place.x0));
            match (corner(a), corner(b)) {
                (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        });
        for path in std::mem::take(&mut self.lists) {
            if let Err(error) = write_whole(&path, self.list().as_bytes()) {
                log::warn!("could not write the names: {error}");
            }
        }
    }

    /// Saves a picture the window took of itself in the first file
    /// waiting for one.
    fn picture(&mut self, image: &egui::ColorImage) {
        self.shooting = false;
        if self.shots.is_empty() {
            return;
        }
        let path = self.shots.remove(0);
        let [width, height] = image.size;
        let mut png = Vec::new();
        let encoded = image::write_buffer_with_format(
            &mut std::io::Cursor::new(&mut png),
            image.as_raw(),
            width as u32,
            height as u32,
            image::ExtendedColorType::Rgba8,
            image::ImageFormat::Png,
        );
        let saved = encoded
            .map_err(std::io::Error::other)
            .and_then(|()| write_whole(&path, &png));
        if let Err(error) = saved {
            log::warn!("could not save the picture: {error}");
        }
    }
}

/// Writes `bytes` to `path` so that whoever waits for the file never reads
/// half of it: beside it first, then moved into place.
fn write_whole(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

/// What egui runs each frame for the driver: it keeps the names drawn, and
/// hands the presses in with the frame's input.
pub struct Plugin(pub Shared);

impl egui::Plugin for Plugin {
    fn debug_name(&self) -> &'static str {
        "ytfast-driver"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Ok(mut driver) = self.0.lock() else {
            return;
        };
        driver.frames += 1;
        // The demo out of the way never has the keyboard, and draws as the
        // window in front all the same, which is what its pictures are
        // for: what has the keyboard within it is marked, the search
        // box's suggestions open, the window's own buttons are white.
        input.focused = true;
        if let Some(viewport) = input.viewports.get_mut(&input.viewport_id) {
            viewport.focused = Some(true);
        }
        // A picture the window took of itself, asked for a frame ago: a
        // film's frame, or the picture a script waits for.
        for event in &input.events {
            if let egui::Event::Screenshot { image, .. } = event {
                if driver.film.as_ref().is_some_and(|film| film.coming > 0) {
                    driver.film_frame(image);
                } else {
                    driver.picture(image);
                }
            }
        }
        // A film: this frame is drawn a sixtieth of a second after the one
        // before on the demo's own clock, whatever time has passed, and
        // the window is asked for its picture. (Not while a picture a
        // script asked for is still to come: it would be taken for a
        // frame.)
        let shooting = driver.shooting;
        if let Some(film) = &mut driver.film {
            let clock = film.clock.unwrap_or_else(|| input.time.unwrap_or(0.0));
            input.time = Some(clock);
            if !shooting {
                film.clock = Some(clock + FILM_STEP);
                if film.left > 0 {
                    film.left -= 1;
                    film.coming += 1;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                }
            }
            ctx.request_repaint();
        }
        let _saving = driver.finish_film();
        // The next picture: of this frame, once it is drawn.
        if driver.film.is_none() && !driver.shots.is_empty() && !driver.shooting {
            driver.shooting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        if !driver.shots.is_empty() || !driver.lists.is_empty() {
            ctx.request_repaint();
        }
        // The made-up pointer's next step; the frame after shows what it
        // changed, and takes the step after it.
        let pointed = driver.step();
        if !pointed.is_empty() || !driver.steps.is_empty() {
            ctx.request_repaint();
        }
        input.events.extend(pointed);
        input.events.extend(
            driver
                .take_clicks()
                .into_iter()
                .map(egui::Event::AccessKitActionRequest),
        );
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let (Some(update), Ok(mut driver)) =
            (&output.platform_output.accesskit_update, self.0.lock())
        {
            driver.note(update);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame with three buttons, two of one name; what was pressed.
    fn frame(ctx: &egui::Context, pressed: &mut Vec<&'static str>) {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (name, id) in [("Play", "a"), ("Next", "b"), ("Next", "c")] {
                let response = ui.push_id(id, |ui| ui.button(name)).inner;
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
                });
                if response.clicked() {
                    pressed.push(id);
                }
            }
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_name_handed_in_presses_its_button_at_the_next_frame() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let driver = Shared::default();
        ctx.add_plugin(Plugin(Arc::clone(&driver)));
        let mut pressed = Vec::new();
        // The first frame draws the buttons: their names are known after.
        frame(&ctx, &mut pressed);
        assert!(pressed.is_empty());
        driver.lock().expect("driver").press("Play".into());
        frame(&ctx, &mut pressed);
        assert_eq!(pressed, ["a"]);
        // The second of a name; one not on screen presses nothing; and a
        // press is carried out once.
        pressed.clear();
        for name in ["Next#2", "Missing", "Next"] {
            driver.lock().expect("driver").press(name.into());
        }
        frame(&ctx, &mut pressed);
        assert_eq!(pressed, ["b", "c"]);
        pressed.clear();
        frame(&ctx, &mut pressed);
        assert!(pressed.is_empty());
        // The second of a name is the lower one (egui hands the parts over
        // in no order: they are counted from the top down).
        driver.lock().expect("driver").press("Next#2".into());
        frame(&ctx, &mut pressed);
        assert_eq!(pressed, ["c"]);
    }

    /// A list of names is written with each part's kind and place, a
    /// picture goes only to a `.png` file, and both have a limit.
    #[test]
    fn the_names_and_a_picture_go_to_the_files_asked_for() {
        let folder = std::env::temp_dir().join(format!("ytfast-driver-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let names = folder.join("names.txt");
        let shot = folder.join("window.png");

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let driver = Shared::default();
        ctx.add_plugin(Plugin(Arc::clone(&driver)));
        {
            let mut driver = driver.lock().expect("driver");
            driver.ask(&format!("names {}", names.display()));
            driver.ask(&format!("shot {}", shot.display()));
            driver.ask("shot not-a-picture.txt");
            driver.ask("open something");
            assert_eq!((driver.lists.len(), driver.shots.len()), (1, 1));
        }
        let mut pressed = Vec::new();
        frame(&ctx, &mut pressed);
        let list = std::fs::read_to_string(&names).expect("the names");
        // First, how many frames the window has drawn.
        assert_eq!(list.lines().next(), Some("frames\t1"));
        let play = list
            .lines()
            .find(|line| line.contains("\tPlay\t"))
            .expect("Play");
        let fields: Vec<&str> = play.split('\t').collect();
        assert_eq!(fields.len(), 6, "{play:?}");
        assert_eq!(fields[0], "button");
        assert!(fields[4].parse::<f32>().expect("a width") > 0.0, "{play:?}");
        assert_eq!(list.matches("\tNext\t").count(), 2);
        assert!(
            driver.lock().expect("driver").lists.is_empty(),
            "written once"
        );

        // The window was asked for its picture; when it comes, it is saved
        // as a PNG of the window's size.
        assert!(driver.lock().expect("driver").shooting);
        let image = egui::ColorImage::filled([4, 3], egui::Color32::from_rgb(10, 20, 30));
        driver.lock().expect("driver").picture(&image);
        let saved = image::open(&shot).expect("a picture").to_rgba8();
        assert_eq!((saved.width(), saved.height()), (4, 3));
        assert_eq!(saved.get_pixel(1, 1).0, [10, 20, 30, 255]);
        assert!(driver.lock().expect("driver").shots.is_empty());

        let mut full = Driver::default();
        for i in 0..100 {
            full.ask(&format!("shot {i}.png"));
            full.ask(&format!("names {i}.txt"));
        }
        assert_eq!(
            (full.shots.len(), full.lists.len()),
            (MOST_WAITING, MOST_WAITING)
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A film: so many frames, each a sixtieth of a second after the one
    /// before on a clock of the demo's own, what starts it pressed in its
    /// first frame, the frames saved at half size, then `done.txt`.
    #[test]
    fn a_film_is_frames_on_the_demos_own_clock() {
        let folder = std::env::temp_dir().join(format!("ytfast-film-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let driver = Shared::default();
        ctx.add_plugin(Plugin(Arc::clone(&driver)));
        let mut pressed = Vec::new();
        // The buttons are drawn once, so their names are known.
        frame(&ctx, &mut pressed);
        driver
            .lock()
            .expect("driver")
            .ask(&format!("film 3|{}|press Play", folder.display()));
        // Not a film: no folder, or one while another is taken.
        driver.lock().expect("driver").ask("film 3");
        driver.lock().expect("driver").ask("film 5|elsewhere");
        assert_eq!(
            driver.lock().expect("driver").film.as_ref().map(|f| f.left),
            Some(3)
        );

        // Each frame at the real clock's 10 s, 20 s...: the film's own
        // clock goes on by sixtieths from where it started.
        let mut clocks = Vec::new();
        let mut picture = None;
        for real in 1..=5 {
            let mut input = egui::RawInput {
                time: Some(f64::from(real) * 10.0),
                ..Default::default()
            };
            // The window's picture of the frame before, as eframe hands it.
            if let Some(image) = picture.take() {
                input.events.push(egui::Event::Screenshot {
                    viewport_id: egui::ViewportId::ROOT,
                    user_data: egui::UserData::default(),
                    image,
                });
            }
            let filming = driver.lock().expect("driver").film.is_some();
            let mut output = ctx.run_ui(input, |ui| {
                clocks.push((filming, ui.input(|i| i.time)));
                for (name, id) in [("Play", "a"), ("Next", "b")] {
                    let response = ui.push_id(id, |ui| ui.button(name)).inner;
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
                    });
                    if response.clicked() {
                        pressed.push(id);
                    }
                }
            });
            output.textures_delta.clear();
            let asked = output.viewport_output.values().any(|viewport| {
                viewport
                    .commands
                    .iter()
                    .any(|command| matches!(command, egui::ViewportCommand::Screenshot(_)))
            });
            if asked {
                let shade = real as u8 * 40;
                picture = Some(Arc::new(egui::ColorImage::filled(
                    [4, 2],
                    egui::Color32::from_rgb(shade, shade, shade),
                )));
            }
        }
        assert_eq!(pressed, ["a"], "what starts the film is pressed once");
        let filmed: Vec<f64> = clocks
            .iter()
            .filter(|(filming, _)| *filming)
            .map(|(_, clock)| *clock)
            .collect();
        assert!(filmed.len() >= 3, "{clocks:?}");
        for pair in filmed.windows(2) {
            assert!((pair[1] - pair[0] - FILM_STEP).abs() < 1e-9, "{filmed:?}");
        }
        assert!(
            (filmed[0] - 10.0).abs() < 1e-9,
            "from the window's own time"
        );
        // The film is over: the frames are written by a thread of their own.
        assert!(driver.lock().expect("driver").film.is_none());
        let done = folder.join("done.txt");
        for _ in 0..200 {
            if done.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(std::fs::read_to_string(&done).expect("done").trim(), "3");
        for (i, shade) in [(0, 40), (1, 80), (2, 120)] {
            let saved = image::open(folder.join(format!("{i:03}.png")))
                .expect("a frame")
                .to_rgba8();
            assert_eq!((saved.width(), saved.height()), (2, 1), "half size");
            assert_eq!(saved.get_pixel(0, 0).0, [shade, shade, shade, 255]);
        }
        assert!(!folder.join("003.png").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn presses_kept_waiting_have_a_limit() {
        let mut driver = Driver::default();
        for i in 0..100 {
            driver.press(format!("Button {i}"));
        }
        assert_eq!(driver.waiting.len(), MOST_WAITING);
    }

    /// What a frame of the three buttons saw of the pointer: which it was
    /// over, and which its first and second buttons clicked.
    #[derive(Debug, Default, PartialEq)]
    struct Seen {
        under: Vec<&'static str>,
        clicked: Vec<&'static str>,
        menu: Vec<&'static str>,
    }

    fn pointed_frame(ctx: &egui::Context) -> Seen {
        let mut seen = Seen::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (name, id) in [("Play", "a"), ("Next", "b"), ("Next", "c")] {
                let response = ui.push_id(id, |ui| ui.button(name)).inner;
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
                });
                if response.hovered() {
                    seen.under.push(id);
                }
                if response.clicked() {
                    seen.clicked.push(id);
                }
                if response.secondary_clicked() {
                    seen.menu.push(id);
                }
            }
        });
        output.textures_delta.clear();
        seen
    }

    /// The made-up pointer rests on a part by its name and stays there,
    /// clicks with either button a frame after pressing, goes to a point,
    /// and leaves; what it cannot do is let go.
    #[test]
    fn the_made_up_pointer_rests_presses_and_leaves() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let driver = Shared::default();
        ctx.add_plugin(Plugin(Arc::clone(&driver)));
        let ask = |what: &str| driver.lock().expect("driver").ask(what);
        let at = |ctx: &egui::Context| ctx.input(|i| i.pointer.latest_pos());
        // The first frame draws the buttons: their places are known after.
        assert_eq!(pointed_frame(&ctx), Seen::default());
        assert_eq!(at(&ctx), None);

        ask("pointer over Next#2");
        assert_eq!(pointed_frame(&ctx).under, ["c"]);
        assert_eq!(pointed_frame(&ctx).under, ["c"], "it stays there");

        // A click: pressed in one frame, let go in the next.
        ask("pointer click");
        assert!(pointed_frame(&ctx).clicked.is_empty());
        assert_eq!(pointed_frame(&ctx).clicked, ["c"]);
        assert!(pointed_frame(&ctx).clicked.is_empty(), "once");

        // The second button, on another part.
        ask("pointer over Play");
        ask("pointer menu");
        assert_eq!(pointed_frame(&ctx).under, ["a"]);
        assert!(pointed_frame(&ctx).menu.is_empty());
        let let_go = pointed_frame(&ctx);
        assert_eq!((let_go.menu, let_go.clicked), (vec!["a"], vec![]));

        // Held and moved, as a drag starts; then let go.
        ask("pointer down");
        ask("pointer at 4000,4000");
        pointed_frame(&ctx);
        pointed_frame(&ctx);
        assert_eq!(at(&ctx), Some(egui::pos2(4000.0, 4000.0)));
        assert!(ctx.input(|i| i.pointer.primary_down()));
        ask("pointer up");
        let after = pointed_frame(&ctx);
        assert!(!ctx.input(|i| i.pointer.primary_down()));
        assert_eq!(after, Seen::default(), "away from every button");

        // Its wheel: what is under it is to move up.
        ask("pointer wheel 0,-120");
        pointed_frame(&ctx);
        assert!(ctx.input(|i| i.smooth_scroll_delta.y) < 0.0);

        ask("pointer off");
        pointed_frame(&ctx);
        assert_eq!(at(&ctx), None);

        // A button asked of a pointer that is nowhere, a part not on
        // screen, and words it does not know change nothing.
        for what in [
            "pointer down",
            "pointer over Missing",
            "pointer over",
            "pointer at x,y",
            "pointer at NaN,1",
            "pointer wheel down",
            "pointer jump",
        ] {
            ask(what);
        }
        assert_eq!(driver.lock().expect("driver").steps.len(), 2);
        assert_eq!(pointed_frame(&ctx), Seen::default());
        assert_eq!(pointed_frame(&ctx), Seen::default());
        assert_eq!(at(&ctx), None);
        assert!(driver.lock().expect("driver").steps.is_empty());

        // And its steps have a limit.
        let mut full = Driver::default();
        for _ in 0..100 {
            full.ask("pointer click");
        }
        assert_eq!(full.steps.len(), MOST_WAITING);
    }

    /// The demo out of the way draws as the window in front does, whatever
    /// Windows says of it: what has the keyboard within it counts as
    /// having it (the search box's suggestions wait for that).
    #[test]
    fn the_demo_draws_as_the_window_in_front() {
        let ctx = egui::Context::default();
        ctx.add_plugin(Plugin(Shared::default()));
        let behind = || egui::RawInput {
            focused: false,
            ..Default::default()
        };
        let mut has_keyboard = false;
        for _ in 0..2 {
            let mut output = ctx.run_ui(behind(), |ui| {
                let field = ui.text_edit_singleline(&mut String::new());
                field.request_focus();
                has_keyboard = field.has_focus();
            });
            output.textures_delta.clear();
        }
        assert!(ctx.input(|i| i.focused));
        assert_eq!(ctx.input(|i| i.viewport().focused), Some(true));
        assert!(has_keyboard);
    }
}
