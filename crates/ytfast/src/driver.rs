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

use std::sync::{Arc, Mutex};

use egui::accesskit;

/// The most presses kept waiting: a script sends one at a time.
const MOST_WAITING: usize = 32;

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
    /// Every named part the window last drew, in the order drawn.
    named: Vec<Part>,
    /// The pictures asked for, by the file each goes to.
    shots: Vec<std::path::PathBuf>,
    /// The window was asked for a picture, which has not come yet.
    shooting: bool,
    /// The lists of names asked for, by the file each goes to.
    lists: Vec<std::path::PathBuf>,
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

    /// Takes one request for a file: `shot <file>.png`, a picture of the
    /// window as it draws next, or `names <file>`, its named parts. A
    /// picture goes only to a `.png` file; anything else is let go.
    pub fn save(&mut self, request: &str) {
        let (kind, file) = request.split_once(' ').unwrap_or((request, ""));
        let path = std::path::PathBuf::from(file.trim());
        let png = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        match kind {
            "shot" if png && self.shots.len() < MOST_WAITING => self.shots.push(path),
            "names" if !file.trim().is_empty() && self.lists.len() < MOST_WAITING => {
                self.lists.push(path);
            }
            _ => log::warn!("asked for a file the demo does not make: {request:?}"),
        }
    }

    /// The named parts as lines of `role<tab>name<tab>x<tab>y<tab>width
    /// <tab>height`, in points; a part without a place has none.
    fn list(&self) -> String {
        let mut lines = String::new();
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

    /// The part `wanted` names, among those last drawn.
    fn find(&self, wanted: &str) -> Option<accesskit::NodeId> {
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
            .map(|part| part.id)
    }

    /// The presses waiting, as the clicks a screen reader would ask for;
    /// a name not on screen is said in the log and let go.
    fn take_clicks(&mut self) -> Vec<accesskit::ActionRequest> {
        std::mem::take(&mut self.waiting)
            .into_iter()
            .filter_map(|wanted| {
                let found = self.find(&wanted);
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
        // A picture the window took of itself, asked for a frame ago.
        for event in &input.events {
            if let egui::Event::Screenshot { image, .. } = event {
                driver.picture(image);
            }
        }
        // The next picture: of this frame, once it is drawn.
        if !driver.shots.is_empty() && !driver.shooting {
            driver.shooting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        if !driver.shots.is_empty() || !driver.lists.is_empty() {
            ctx.request_repaint();
        }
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
            driver.save(&format!("names {}", names.display()));
            driver.save(&format!("shot {}", shot.display()));
            driver.save("shot not-a-picture.txt");
            driver.save("open something");
            assert_eq!((driver.lists.len(), driver.shots.len()), (1, 1));
        }
        let mut pressed = Vec::new();
        frame(&ctx, &mut pressed);
        let list = std::fs::read_to_string(&names).expect("the names");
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
            full.save(&format!("shot {i}.png"));
            full.save(&format!("names {i}.txt"));
        }
        assert_eq!(
            (full.shots.len(), full.lists.len()),
            (MOST_WAITING, MOST_WAITING)
        );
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
}
