//! YtFast: YouTube Music, native and fast.
//!
//! `ytfast --demo` opens the window with made-up music, no account and no
//! network: for trying the interface and for screenshots.

// A window, not a console, on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio_thread;
mod backend;
mod better_lyrics;
mod catalog;
mod colors;
mod demo;
mod discord;
mod driver;
mod dynamic;
mod images;
mod import_theme;
mod instance;
mod login;
mod lyrics;
mod menus;
mod motion;
mod opening;
mod queue;
mod radar_files;
mod records;
mod store;
mod swipe;
mod theme;
mod tray;
mod update;
mod update_mac;
mod views;

/// Problems go to `ytfast.log` in YtFast's cache folder (made new each
/// run), with web addresses cut to their site, so the file is safe to
/// send. On Windows there is no console to show them. The demo keeps a
/// file of its own, so it can be open beside YTFast in real use.
fn start_log(verbose: bool, demo: bool) {
    use std::io::Write;
    let mut builder = env_logger::Builder::new();
    builder
        .filter_level(if verbose {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Warn
        })
        // Its notes name part of Musixmatch's session token.
        .filter_module("musixmatch_inofficial", log::LevelFilter::Warn)
        .format(|out, record| {
            let message = ytfast_core::redact::urls(&record.args().to_string());
            writeln!(
                out,
                "{} {:5} {message}",
                out.timestamp_seconds(),
                record.level()
            )
        });
    let name = if demo && instance::reference_demo() {
        "ytfast-reference-demo.log"
    } else if demo {
        "ytfast-demo.log"
    } else {
        "ytfast.log"
    };
    let file = directories::ProjectDirs::from("", "", "YtFast").and_then(|dirs| {
        std::fs::create_dir_all(dirs.cache_dir()).ok()?;
        std::fs::File::create(dirs.cache_dir().join(name)).ok()
    });
    if let Some(file) = file {
        builder.target(env_logger::Target::Pipe(Box::new(file)));
    }
    builder.init();
    // Which build wrote the log, whatever else it holds.
    log::warn!("{} started", app::VERSION);
    // A crash says why in the log, too.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("YtFast stopped: {info}");
        default_hook(info);
    }));
}

fn main() -> eframe::Result<()> {
    // First of all: a run that is the updater's helper installs the new
    // version and ends here; the update flags come off the command line.
    let launch = fastframe_update::intercept(&update::CONFIG);
    let args: Vec<String> = launch
        .arguments
        .iter()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // The updater asks a downloaded copy its version before installing it
    // (before the log, which this run must not make new).
    if args.iter().any(|a| a == "--version") {
        println!("ytfast {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--update-dry-run") {
        std::process::exit(update::dry_run());
    }
    // On a Mac, the helper that puts a new version in place once YTFast
    // has closed (`update_mac`).
    if args.first().map(String::as_str) == Some("--finish-mac-update") {
        std::process::exit(update_mac::finish(&args[1..]));
    }
    // And the one that moves YTFast from its disk image to Applications.
    if args.first().map(String::as_str) == Some("--finish-mac-move") {
        std::process::exit(update_mac::finish_move(&args[1..]));
    }
    // An update put in as YTFast quit: the helper started this run to hear
    // that the new version works (or, with the old version back, for
    // nothing). Nobody asked for a window: it answers and ends, before the
    // claim and the log, which a YTFast opened meanwhile keeps.
    if args.iter().any(|a| a == update::STAY_CLOSED) {
        std::process::exit(update::confirm_closed(launch.receipt.as_ref()));
    }
    let demo = args.iter().any(|a| a == "--demo");
    let verbose = args.iter().any(|a| a == "--verbose" || a == "-v");
    // The YTFast running (the demo, with `--demo`) quits: for scripts.
    if args.iter().any(|a| a == "--quit") {
        instance::quit_running(demo);
        return Ok(());
    }
    // A button of the demo running pressed by its name (`driver.rs`): for
    // `tools/look/demo.ps1`.
    if let Some(name) = args
        .iter()
        .position(|a| a == "--press")
        .and_then(|at| args.get(at + 1))
        .filter(|_| demo)
    {
        instance::press_in_demo(name);
        return Ok(());
    }
    // A picture of the demo's window, or the list of its named parts,
    // saved by the demo running itself (`driver.rs`): PrintWindow and
    // Windows' UI Automation give nothing while the screen sleeps. And a
    // step of its made-up pointer (`--pointer "over Name"`), for what
    // shows only under one.
    for (flag, kind) in [
        ("--shot", instance::request::SHOT),
        ("--names", instance::request::NAMES),
        ("--pointer", instance::request::POINTER),
        // A film of it: its frames one after another on its own clock.
        ("--film", instance::request::FILM),
    ] {
        if let Some(what) = args
            .iter()
            .position(|a| a == flag)
            .and_then(|at| args.get(at + 1))
            .filter(|_| demo)
        {
            instance::ask_demo(kind, what);
            return Ok(());
        }
    }
    // Started with the computer: no window, only the icon by the clock.
    let hidden = args.iter().any(|a| a == login::HIDDEN);
    // One YTFast at a time: a second launch shows the first one's window
    // and ends here, before its log (which would empty the first one's).
    let waker = fastframe_shell::Waker::default();
    let asked = std::sync::Arc::new(instance::Asked::default());
    let request = if hidden {
        instance::request::START
    } else {
        instance::request::SHOW
    };
    let Some(_running) = instance::claim(demo, request, &asked, &waker) else {
        return Ok(());
    };
    start_log(verbose, demo);
    // Other launches (the Start menu, `--quit`) reach this YTFast through
    // its slot: said in the log when they cannot.
    if let Err(error) = instance::reachable(demo) {
        log::warn!("other launches cannot reach this YTFast: {error}");
    }
    if let Some(error) = &launch.error {
        log::warn!("updates: {error}");
    }
    // A Mac update just installed (or not): said once.
    let mac_update = if demo {
        None
    } else {
        update_mac::take_result()
    };
    // An update put in as YTFast last quit: said once, as nobody saw it.
    let quit_update = update::installed_as_closing(demo);
    if let Some(said) = &quit_update {
        log::warn!("updates: {said}");
    }
    let startup = app::Startup {
        update_error: launch.error.or(mac_update).or(quit_update),
        receipt: launch.receipt,
    };

    // The settings and the queue, as eframe kept them; the demo keeps its
    // window size and the like in a file of its own: it may be open beside
    // YTFast in real use, and the real app's file holds its settings,
    // which the demo would write back as they were when it opened.
    let store = store::Store::for_app(demo);
    let persistence_path = store
        .as_ref()
        .filter(|_| demo)
        .map(|store| store.path().to_path_buf());
    let app = app::App::new(&waker, demo, startup, store, asked);
    let away = app::demo_away(demo);
    // Each window is made by `run_native`; closed with "Keep playing when
    // closed" on, YTFast runs on without one until a window is wanted.
    let shell = fastframe_shell::Shell::new(app, &waker).start_hidden(hidden);
    // A Mac's menu bar item answers only while AppKit runs. Elsewhere the
    // shell sleeps, waking when the player, a media key or the icon wakes it.
    #[cfg(target_os = "macos")]
    let shell = shell.idle(fastframe_tray::idle);
    let result = shell.run(|lease| {
        let mut options = native_options(persistence_path.clone(), away);
        // On Windows a maximised window is made as it is when not, and
        // maximised below, behind the curtain: winit maximises a hidden
        // window by showing it and hiding it again, which flashed.
        let maximize = std::rc::Rc::new(std::cell::Cell::new(false));
        if cfg!(windows) {
            let maximize = std::rc::Rc::clone(&maximize);
            options.window_builder = Some(Box::new(move |window| {
                maximize.set(window.maximized == Some(true));
                window.with_maximized(false)
            }));
        }
        eframe::run_native(
            "YtFast",
            options,
            Box::new(move |cc| {
                // Out of sight until its first picture is drawn
                // (`AppWindow::logic` lifts the curtain).
                let curtain = ytfast_window::Curtain::over(cc);
                if maximize.get()
                    && let Some(window) = cc.winit_window()
                {
                    // Shown first, then maximised, and never hidden again:
                    // hiding it here upsets its keyboard focus too.
                    window.set_visible(true);
                    window.set_maximized(true);
                }
                let mut app = lease.take(&cc.egui_ctx);
                app.attach(&cc.egui_ctx);
                Ok(Box::new(app::AppWindow::new(app, curtain)))
            }),
        )
    });
    // On Windows there is no console to see this on.
    if let Err(e) = &result {
        log::error!("the window stopped: {e}");
    }
    log::info!("closed");
    result
}

/// How each window is made; `away`, the demo's out of the way
/// (`app::demo_away`).
fn native_options(
    persistence_path: Option<std::path::PathBuf>,
    away: bool,
) -> eframe::NativeOptions {
    // On the Mac the app's own icon (YTFast.app's, with the margins every
    // Mac icon has) stays in the Dock: eframe would put this one, which
    // fills its square, in its place while YTFast runs. The default icon
    // tells it to leave the Dock alone.
    let icon = if cfg!(target_os = "macos") {
        egui::IconData::default()
    } else {
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png"))
            .expect("the icon is a PNG")
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("YTFast")
        .with_icon(std::sync::Arc::new(icon))
        .with_app_id(store::APP_ID)
        .with_inner_size(app::WINDOW_SIZE)
        .with_min_inner_size(app::MIN_WINDOW_SIZE)
        // On Windows, YTFast's top bar is the title bar, with buttons of
        // its own (`views::window_frame`).
        .with_decorations(!cfg!(windows));
    if away {
        viewport = viewport
            .with_position(app::AWAY)
            .with_active(false)
            .with_taskbar(false);
    }
    // (A Mac makes a program just started the one in front, and gives it the
    // keyboard, whatever its window asks for: this one may never be.)
    #[cfg(target_os = "macos")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = away.then(|| {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        let hook: eframe::EventLoopBuilderHook = Box::new(|builder| {
            builder.with_activation_policy(ActivationPolicy::Prohibited);
        });
        hook
    });
    #[cfg(not(target_os = "macos"))]
    let event_loop_builder = None;
    eframe::NativeOptions {
        viewport,
        event_loop_builder,
        persistence_path,
        // Out of the way, the window's place is neither read (eframe would
        // open it where it last was, on the screen) nor saved.
        persist_window: !away,
        ..Default::default()
    }
}
