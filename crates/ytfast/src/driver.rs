//! Pressing the demo's buttons by name from outside, for the demo opened
//! out of the way (`app::demo_away`): `ytfast --demo --press "Name"` hands
//! the name to the demo running (`instance.rs`), which presses the button
//! itself, as a screen reader's press, at its next frame.
//!
//! `tools/look/demo.ps1` pressed through Windows' UI Automation before. A
//! press there brings the window in front, whatever the window asks for,
//! and so takes the keyboard from whoever uses the computer; reading the
//! names there does not, and the script still does that.

use std::sync::{Arc, Mutex};

use egui::accesskit;

/// The most presses kept waiting: a script sends one at a time.
const MOST_WAITING: usize = 32;

/// The window's named parts, and the presses waiting for them.
#[derive(Default)]
pub struct Driver {
    /// The names to press, in the order asked.
    waiting: Vec<String>,
    /// Every named part the window last drew, in the order drawn.
    named: Vec<(String, accesskit::NodeId)>,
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
            .filter(|(label, _)| label == name)
            .nth(nth - 1)
            .map(|(_, id)| *id)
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

    /// Keeps the names of what a frame drew.
    fn note(&mut self, update: &accesskit::TreeUpdate) {
        self.named = update
            .nodes
            .iter()
            .filter_map(|(id, node)| Some((node.label()?.to_owned(), *id)))
            .collect();
    }
}

/// What egui runs each frame for the driver: it keeps the names drawn, and
/// hands the presses in with the frame's input.
pub struct Plugin(pub Shared);

impl egui::Plugin for Plugin {
    fn debug_name(&self) -> &'static str {
        "ytfast-driver"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        let Ok(mut driver) = self.0.lock() else {
            return;
        };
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

    #[test]
    fn presses_kept_waiting_have_a_limit() {
        let mut driver = Driver::default();
        for i in 0..100 {
            driver.press(format!("Button {i}"));
        }
        assert_eq!(driver.waiting.len(), MOST_WAITING);
    }
}
