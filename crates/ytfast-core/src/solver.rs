//! The puzzle YouTube puts on its stream addresses, solved the way the
//! website does: with YouTube's own player code, loaded once and kept
//! ready.
//!
//! The solver is yt-dlp's (its EJS scripts, which come inside the yt-dlp
//! download and so update with it), run by Deno in a small program that
//! stays running: it reads one request per line and answers one line each.
//! Turning a new YouTube player into solving functions takes a second or
//! two, once per player version (YouTube changes it every few weeks); the
//! result is kept on disk. Each song's puzzle then takes milliseconds.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex as StdMutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::Mutex;

/// What stands between yt-dlp's two scripts. The library script makes
/// `lib` (the parser and the code generator). The core script found them
/// as globals until yt-dlp 2026.12.06, and asks for them by name with
/// `require` since, as yt-dlp's own program gives them: both are here, so
/// either kind of script loads. (Without `require` the newer core stopped
/// Deno as it started, and every song was found the slow way.)
const JOIN: &str = r#"
Object.assign(globalThis, lib);
function require(name) {
  const found = (lib?.lib ?? lib)[name];
  if (!found) throw new Error(`Missing library: ${name}`);
  return found;
}
"#;

/// The solver program: yt-dlp's library script, [`JOIN`], its core script
/// and [`SERVER`].
fn program(lib: &str, core: &str) -> String {
    format!("{lib}\n{JOIN}\n{core}\n{SERVER}")
}

/// The loop around yt-dlp's solver. `jsc` (from the core script: the
/// function itself in the older scripts, a module whose `default` it is in
/// the newer ones) turns a player into a "preprocessed" script that sets
/// `_result.n` and `_result.sig`; those functions are kept between
/// requests.
const SERVER: &str = r#"
let solvers = null;
const prepare = jsc.default ?? jsc;

function load(request) {
  let preprocessed = request.preprocessed;
  let fresh = false;
  if (!preprocessed) {
    const output = prepare({ type: 'player', player: request.player, requests: [], output_preprocessed: true });
    if (output.type !== 'result') throw new Error(output.error);
    preprocessed = output.preprocessed_player;
    fresh = true;
  }
  const made = { n: null, sig: null };
  Function('_result', preprocessed)(made);
  solvers = made;
  return fresh ? { preprocessed } : {};
}

function solve(request) {
  if (!solvers) throw new Error('no player loaded');
  const answer = {};
  for (const kind of ['n', 'sig']) {
    const challenges = request[kind] || [];
    if (!challenges.length) continue;
    if (!solvers[kind]) throw new Error(`this player has no ${kind} function`);
    answer[kind] = Object.fromEntries(challenges.map((c) => [c, solvers[kind](c)]));
  }
  return answer;
}

const encoder = new TextEncoder();
async function reply(message) {
  const bytes = encoder.encode(JSON.stringify(message) + '\n');
  let written = 0;
  while (written < bytes.length) written += await Deno.stdout.write(bytes.subarray(written));
}

let pending = '';
for await (const chunk of Deno.stdin.readable.pipeThrough(new TextDecoderStream())) {
  let from = pending.length;
  pending += chunk;
  let newline;
  while ((newline = pending.indexOf('\n', from)) >= 0) {
    const line = pending.slice(0, newline);
    pending = pending.slice(newline + 1);
    from = 0;
    if (!line.trim()) continue;
    let request = null;
    try {
      request = JSON.parse(line);
      const result = request.op === 'load' ? load(request) : solve(request);
      await reply({ id: request.id, ok: true, ...result });
    } catch (e) {
      const id = request ? request.id : null;
      await reply({ id, ok: false, error: e instanceof Error ? e.message : String(e) });
    }
  }
}
"#;

/// How long the first load of a new player may take (it is parsed and
/// analysed whole).
const LOAD_TIMEOUT: Duration = Duration::from_secs(90);
const SOLVE_TIMEOUT: Duration = Duration::from_secs(10);

/// Where a player comes from: its code, or the result of an earlier load.
pub enum PlayerCode {
    Code(String),
    Preprocessed(String),
}

/// A song's puzzles solved: challenge to answer.
#[derive(Debug, Default)]
pub struct Answers {
    pub n: HashMap<String, String>,
    pub sig: HashMap<String, String>,
}

/// Why a request to the solver failed.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    /// The program answered with an error (a player it cannot read, say).
    /// It carries on, with the player it had.
    Refused(String),
    /// The program stopped, said something unreadable or took too long. It
    /// is started afresh next time.
    Broken(String),
}

impl From<Failure> for String {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Refused(message) | Failure::Broken(message) => message,
        }
    }
}

/// The two ends of the solver's pipe: each request goes in as one line,
/// and each answer comes back as one line carrying the request's number.
struct Pipe<W, R> {
    input: W,
    output: R,
    next_id: u64,
}

impl<W: AsyncWrite + Unpin, R: AsyncBufRead + Unpin> Pipe<W, R> {
    /// Sends one request and reads its answer.
    async fn ask(&mut self, mut request: Value, timeout: Duration) -> Result<Value, Failure> {
        self.next_id += 1;
        let id = self.next_id;
        request["id"] = json!(id);
        let mut line = request.to_string();
        line.push('\n');
        let exchange = async {
            self.input
                .write_all(line.as_bytes())
                .await
                .map_err(|e| Failure::Broken(format!("the solver stopped: {e}")))?;
            self.input
                .flush()
                .await
                .map_err(|e| Failure::Broken(e.to_string()))?;
            loop {
                let mut answer = String::new();
                let read = self
                    .output
                    .read_line(&mut answer)
                    .await
                    .map_err(|e| Failure::Broken(e.to_string()))?;
                if read == 0 {
                    return Err(Failure::Broken("the solver stopped".to_string()));
                }
                let answer: Value = serde_json::from_str(&answer).map_err(|e| {
                    Failure::Broken(format!("the solver said something unreadable: {e}"))
                })?;
                // Answers to earlier, timed-out requests are skipped.
                if answer.get("id").and_then(Value::as_u64) == Some(id) {
                    return Ok(answer);
                }
            }
        };
        let answer = tokio::time::timeout(timeout, exchange)
            .await
            .map_err(|_| Failure::Broken("the solver took too long".to_string()))??;
        if answer.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(answer)
        } else {
            Err(Failure::Refused(
                answer
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("the solver failed")
                    .chars()
                    .take(300)
                    .collect(),
            ))
        }
    }
}

struct Running {
    child: Child,
    pipe: Pipe<ChildStdin, BufReader<ChildStdout>>,
    /// The player loaded, by ID.
    loaded: Option<String>,
}

/// The solver program, started when first needed and stopped when idle.
pub struct Solver {
    deno: PathBuf,
    script: PathBuf,
    /// Where Deno's own words go (what it says as it stops), made new each
    /// time it starts.
    words: PathBuf,
    running: Mutex<Option<Running>>,
    last_used: StdMutex<Instant>,
}

impl Solver {
    /// `ejs` is the folder with yt-dlp's `core.min.js` and `lib.min.js`
    /// ([`find_ejs`]); the solver program is written into `work`.
    pub fn new(deno: PathBuf, ejs: &Path, work: &Path) -> std::io::Result<Self> {
        let lib = std::fs::read_to_string(ejs.join("lib.min.js"))?;
        let core = std::fs::read_to_string(ejs.join("core.min.js"))?;
        std::fs::create_dir_all(work)?;
        let script = work.join("ytfast-solver.js");
        std::fs::write(&script, program(&lib, &core))?;
        Ok(Self {
            deno,
            script,
            words: work.join("ytfast-solver-said.txt"),
            running: Mutex::new(None),
            last_used: StdMutex::new(Instant::now()),
        })
    }

    fn touch(&self) {
        *self
            .last_used
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Instant::now();
    }

    /// `failure`, with what Deno said as it stopped, if it said anything:
    /// its first line (the error itself; the lines after say where in the
    /// program). "The solver stopped" alone told nothing of why, and a
    /// yt-dlp whose scripts had changed went unseen for days.
    fn with_denos_words(&self, failure: String) -> String {
        let said = std::fs::read_to_string(&self.words).unwrap_or_default();
        match said.lines().map(str::trim).find(|line| !line.is_empty()) {
            Some(line) => {
                let line: String = line.chars().take(300).collect();
                format!("{failure} (Deno: {line})")
            }
            None => failure,
        }
    }

    fn start(&self) -> Result<Running, String> {
        // Deno's own words, kept for [`Solver::with_denos_words`]. Nowhere
        // to keep them is no reason not to start.
        let words = std::fs::File::create(&self.words)
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());
        let mut command = tokio::process::Command::new(&self.deno);
        command
            .arg("run")
            .args([
                "--ext=js",
                "--no-code-cache",
                "--no-prompt",
                "--no-remote",
                "--no-lock",
                "--node-modules-dir=none",
                "--no-config",
                "--no-npm",
                // No optimising compiler: a solver with a player loaded
                // takes about 70 MB instead of 100 to 270. Solving stays a
                // few milliseconds; preparing a new player takes a few
                // seconds instead of one, once per player.
                "--v8-flags=--lite-mode",
            ])
            .arg(&self.script)
            .env("NO_COLOR", "1")
            .env("DENO_NO_UPDATE_CHECK", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(words)
            .kill_on_drop(true);
        crate::ytdlp::no_console_window(&mut command);
        let mut child = command
            .spawn()
            .map_err(|e| format!("Deno could not start: {e}"))?;
        let stdin = child.stdin.take().ok_or("no input to Deno")?;
        let stdout = child.stdout.take().ok_or("no output from Deno")?;
        Ok(Running {
            child,
            pipe: Pipe {
                input: stdin,
                output: BufReader::with_capacity(1 << 20, stdout),
                next_id: 0,
            },
            loaded: None,
        })
    }

    /// The player loaded now, if any. Asking counts as using the solver:
    /// a solve follows, and the program must not be stopped for idleness
    /// meanwhile (while the song's `player` request is answered, say).
    pub async fn loaded(&self) -> Option<String> {
        self.touch();
        self.running
            .lock()
            .await
            .as_ref()
            .and_then(|r| r.loaded.clone())
    }

    /// Loads player `id`. Returns the preprocessed form when it was made
    /// from the code, to keep for next time.
    pub async fn load(&self, id: &str, code: PlayerCode) -> Result<Option<String>, String> {
        self.touch();
        let mut guard = self.running.lock().await;
        if guard.is_none() {
            *guard = Some(self.start()?);
        }
        let running = guard.as_mut().expect("just started");
        let request = match &code {
            PlayerCode::Code(code) => json!({ "op": "load", "player": code }),
            PlayerCode::Preprocessed(pre) => json!({ "op": "load", "preprocessed": pre }),
        };
        match running.pipe.ask(request, LOAD_TIMEOUT).await {
            Ok(answer) => {
                running.loaded = Some(id.to_string());
                Ok(answer
                    .get("preprocessed")
                    .and_then(Value::as_str)
                    .map(str::to_string))
            }
            // The program keeps the player it had.
            Err(Failure::Refused(e)) => Err(e),
            Err(Failure::Broken(e)) => {
                // Start afresh next time.
                *guard = None;
                Err(self.with_denos_words(e))
            }
        }
    }

    /// Solves `n` and `sig` challenges with player `id`, which must be
    /// loaded ([`Solver::load`]).
    pub async fn solve(&self, id: &str, n: &[String], sig: &[String]) -> Result<Answers, String> {
        self.touch();
        let mut guard = self.running.lock().await;
        let Some(running) = guard.as_mut().filter(|r| r.loaded.as_deref() == Some(id)) else {
            return Err("the solver has not loaded this player".into());
        };
        let answer = match running
            .pipe
            .ask(json!({ "op": "solve", "n": n, "sig": sig }), SOLVE_TIMEOUT)
            .await
        {
            Ok(answer) => answer,
            // A clean error from the player's code: the program is fine.
            Err(Failure::Refused(e)) => return Err(e),
            Err(Failure::Broken(e)) => {
                *guard = None;
                return Err(self.with_denos_words(e));
            }
        };
        let map = |kind: &str| -> HashMap<String, String> {
            answer
                .get(kind)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default()
        };
        Ok(Answers {
            n: map("n"),
            sig: map("sig"),
        })
    }

    /// Stops the solver now; the next request starts it afresh.
    pub async fn stop(&self) {
        if let Some(mut running) = self.running.lock().await.take() {
            let _ = running.child.start_kill();
        }
    }

    /// Stops the program when unused for `idle`, to give back its memory.
    /// It starts again when next needed.
    pub async fn stop_if_idle(&self, idle: Duration) {
        let unused = self
            .last_used
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .elapsed();
        if unused >= idle
            && let Ok(mut guard) = self.running.try_lock()
            && let Some(mut running) = guard.take()
        {
            let _ = running.child.start_kill();
        }
    }
}

/// The folder with yt-dlp's solver scripts, inside its download (next to
/// the program, in `_internal/yt_dlp_ejs/yt/solver`).
pub fn find_ejs(yt_dlp: &Path) -> Option<PathBuf> {
    let root = yt_dlp.parent()?;
    let expected = root.join("_internal/yt_dlp_ejs/yt/solver");
    if expected.join("core.min.js").is_file() {
        return Some(expected);
    }
    // Elsewhere in the folder, in case the layout changes.
    fn search(dir: &Path, depth: u32) -> Option<PathBuf> {
        if dir.join("core.min.js").is_file() && dir.join("lib.min.js").is_file() {
            return Some(dir.to_path_buf());
        }
        if depth == 0 {
            return None;
        }
        std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .find_map(|e| search(&e.path(), depth - 1))
    }
    search(root, 6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{DuplexStream, ReadHalf, WriteHalf};

    /// Runs the real solver program with Deno and yt-dlp's scripts when
    /// `YTFAST_TEST_DENO` and `YTFAST_TEST_EJS` say where they are;
    /// otherwise does nothing. YouTube's player cannot be fetched in tests,
    /// so a stand-in "preprocessed" player provides the functions.
    #[tokio::test]
    async fn the_solver_program_answers() {
        let (Ok(deno), Ok(ejs)) = (
            std::env::var("YTFAST_TEST_DENO"),
            std::env::var("YTFAST_TEST_EJS"),
        ) else {
            return;
        };
        let work = tempfile::tempdir().unwrap();
        let solver = Solver::new(deno.into(), Path::new(&ejs), work.path()).unwrap();
        assert!(solver.solve("p1", &["x".into()], &[]).await.is_err());
        // Not a YouTube player: a clear error, and the solver carries on.
        let wrong = solver
            .load("p0", PlayerCode::Code("var a = 1;".into()))
            .await;
        // The core's own refusal: it was reached and it ran (not "jsc is
        // not a function", nor a library it could not find).
        let refusal = wrong.expect_err("no player");
        assert!(
            !refusal.contains("not a function") && !refusal.contains("ibrary"),
            "{refusal}"
        );
        let stand_in =
            "_result.n = (x) => x.split('').reverse().join(''); _result.sig = (x) => x + '!';";
        let made = solver
            .load("p1", PlayerCode::Preprocessed(stand_in.into()))
            .await
            .unwrap();
        assert!(made.is_none());
        assert_eq!(solver.loaded().await.as_deref(), Some("p1"));
        let answers = solver
            .solve("p1", &["abc".into()], &["s".into()])
            .await
            .unwrap();
        assert_eq!(answers.n["abc"], "cba");
        assert_eq!(answers.sig["s"], "s!");
        // A player it cannot read is refused, and the one loaded stays.
        assert!(
            solver
                .load(
                    "p3",
                    PlayerCode::Preprocessed("throw new Error('no')".into())
                )
                .await
                .is_err()
        );
        assert_eq!(solver.loaded().await.as_deref(), Some("p1"));
        assert_eq!(
            solver.solve("p1", &["xyz".into()], &[]).await.unwrap().n["xyz"],
            "zyx"
        );
        // A big request (a player is megabytes) gets through too.
        let big = format!("{stand_in} var filler = '{}';", "x".repeat(3_000_000));
        solver
            .load("p2", PlayerCode::Preprocessed(big))
            .await
            .unwrap();
        let answers = solver.solve("p2", &["xy".into()], &[]).await.unwrap();
        assert_eq!(answers.n["xy"], "yx");
        // Stopped when idle, and loading starts it again.
        solver.stop_if_idle(Duration::ZERO).await;
        assert_eq!(solver.loaded().await, None);
        solver
            .load("p1", PlayerCode::Preprocessed(stand_in.into()))
            .await
            .unwrap();
        assert_eq!(
            solver.solve("p1", &["ab".into()], &[]).await.unwrap().n["ab"],
            "ba"
        );
        // Stopped at once (after preparing a player), and started again.
        solver.stop().await;
        assert_eq!(solver.loaded().await, None);
        solver
            .load("p1", PlayerCode::Preprocessed(stand_in.into()))
            .await
            .unwrap();
        assert_eq!(
            solver.solve("p1", &[], &["t".into()]).await.unwrap().sig["t"],
            "t!"
        );
    }

    /// yt-dlp's real core prepares a player, and the solver works with what
    /// it made: the way the app takes with each new player
    /// (`Direct::load_player`). The test above hands the solver functions
    /// that are ready, so it still passes when the core gives its answer
    /// under another name; this one fails then. Runs when
    /// `YTFAST_TEST_DENO` and `YTFAST_TEST_EJS` are set, as in the daily
    /// check (`fast-way.yml`); otherwise does nothing.
    ///
    /// The player is a stand-in with the shape of YouTube's. The core finds
    /// its puzzles by the function that sets "alr" to "yes" (since March
    /// 2026). If the core starts to look for something else, only this test
    /// fails, and the stand-in needs that too.
    #[tokio::test]
    async fn yt_dlps_core_prepares_a_player() {
        let (Ok(deno), Ok(ejs)) = (
            std::env::var("YTFAST_TEST_DENO"),
            std::env::var("YTFAST_TEST_EJS"),
        ) else {
            return;
        };
        let player = r#"var _yt_player={};(function(g){
var window=this;
var U=function(){this.p={}};
U.prototype.set=function(k,v){this.p[k]=v};
U.prototype.get=function(k){return this.p[k]};
U.prototype.clone=function(){return this};
U.prototype.unlock=function(){var n=this.p.n;n&&(this.p.n=n.split("").reverse().join(""))};
var F=function(a,b,c){a=new U;a.set("alr","yes");c&&a.set(b,encodeURIComponent(decodeURIComponent(c)+"!"));return a};
})(_yt_player);"#;
        let work = tempfile::tempdir().unwrap();
        let solver = Solver::new(deno.into(), Path::new(&ejs), work.path()).unwrap();
        let prepared = solver
            .load("p", PlayerCode::Code(player.into()))
            .await
            .expect("yt-dlp's core did not read the stand-in player")
            .expect("yt-dlp's core did not give the prepared player back");
        // The app starts the solver again with the prepared player alone.
        solver.stop().await;
        solver
            .load("p", PlayerCode::Preprocessed(prepared))
            .await
            .expect("the prepared player did not load");
        let answers = solver
            .solve("p", &["abc".into()], &["s".into()])
            .await
            .expect("yt-dlp's core did not find the puzzles of the stand-in player");
        assert_eq!(answers.n["abc"], "cba");
        assert_eq!(answers.sig["s"], "s!");
    }

    /// yt-dlp's scripts in their two shapes, as small stand-ins: the older
    /// core takes the library's parts as globals and is the function
    /// itself; the newer one (yt-dlp 2026.12.06) asks for them with
    /// `require` and is a module whose `default` is the function. The
    /// solver program runs with either. Runs with Deno when
    /// `YTFAST_TEST_DENO` says where it is; otherwise does nothing.
    #[tokio::test]
    async fn both_shapes_of_yt_dlps_scripts_load() {
        let Ok(deno) = std::env::var("YTFAST_TEST_DENO") else {
            return;
        };
        let lib = "var lib = { meriyah: { parse: (code) => code.length }, \
                   astring: { generate: (n) => `_result.n = (x) => x + ${n};` } };";
        let made = "{ type: 'result', preprocessed_player: g(p(e.player)) }";
        let older = format!(
            "var jsc = (e) => {{ const p = meriyah.parse, g = astring.generate; return {made}; }};"
        );
        let newer = format!(
            "var jsc = (() => {{ const p = require('meriyah').parse, g = require('astring').generate; \
             return {{ __esModule: true, default: (e) => ({made}) }}; }})();"
        );
        for (shape, core) in [("older", older), ("newer", newer)] {
            let ejs = tempfile::tempdir().unwrap();
            std::fs::write(ejs.path().join("lib.min.js"), lib).unwrap();
            std::fs::write(ejs.path().join("core.min.js"), core).unwrap();
            let work = tempfile::tempdir().unwrap();
            let solver = Solver::new(deno.clone().into(), ejs.path(), work.path()).unwrap();
            let kept = solver
                .load("p", PlayerCode::Code("abc".into()))
                .await
                .unwrap_or_else(|e| panic!("{shape}: {e}"));
            assert_eq!(
                kept.as_deref(),
                Some("_result.n = (x) => x + 3;"),
                "{shape}"
            );
            let answers = solver.solve("p", &["a".into()], &[]).await.unwrap();
            assert_eq!(answers.n["a"], "a3", "{shape}");
            solver.stop().await;
        }
    }

    /// A solver program that cannot start says why, in Deno's own words:
    /// "the solver stopped" alone left a yt-dlp with new scripts unseen.
    /// Runs with Deno when `YTFAST_TEST_DENO` says where it is.
    #[tokio::test]
    async fn a_solver_that_cannot_start_says_why() {
        let Ok(deno) = std::env::var("YTFAST_TEST_DENO") else {
            return;
        };
        let ejs = tempfile::tempdir().unwrap();
        std::fs::write(ejs.path().join("lib.min.js"), "var lib = {};").unwrap();
        std::fs::write(
            ejs.path().join("core.min.js"),
            "var jsc = require('meriyah');",
        )
        .unwrap();
        let work = tempfile::tempdir().unwrap();
        let solver = Solver::new(deno.into(), ejs.path(), work.path()).unwrap();
        let failure = solver
            .load(
                "p",
                PlayerCode::Preprocessed("_result.n = (x) => x;".into()),
            )
            .await
            .expect_err("the program stops as it starts");
        assert!(failure.contains("the solver stopped"), "{failure}");
        assert!(failure.contains("Missing library: meriyah"), "{failure}");
    }

    /// The program is the library, what joins the two, the core and the
    /// loop, in that order: the core runs as it is read, so what it asks
    /// for must be there before it.
    #[test]
    fn the_program_gives_the_core_its_library_first() {
        let text = program("var lib = {};", "var jsc = 1;");
        let at = |part: &str| text.find(part).unwrap_or_else(|| panic!("no {part}"));
        assert!(at("var lib = {};") < at("function require(name)"));
        assert!(at("Object.assign(globalThis, lib);") < at("var jsc = 1;"));
        assert!(at("function require(name)") < at("var jsc = 1;"));
        assert!(at("var jsc = 1;") < at("jsc.default ?? jsc"));
    }

    type FakePipe = Pipe<WriteHalf<DuplexStream>, BufReader<ReadHalf<DuplexStream>>>;

    /// A stand-in for the solver program, at the other end of an in-memory
    /// pipe. What it does with a request depends on the request's `op`.
    fn fake_solver() -> FakePipe {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            let (from_us, mut to_us) = tokio::io::split(theirs);
            let mut lines = BufReader::new(from_us).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let request: Value = serde_json::from_str(&line).unwrap();
                let id = request["id"].as_u64().unwrap();
                let answer = match request["op"].as_str().unwrap() {
                    // An answer to an earlier request that timed out comes
                    // first, then this one's.
                    "late" => format!(
                        "{}\n{}\n",
                        json!({ "id": id - 1, "ok": true, "which": "earlier" }),
                        json!({ "id": id, "ok": true, "which": "this" })
                    ),
                    "fail" => format!(
                        "{}\n",
                        json!({ "id": id, "ok": false, "error": "no player loaded" })
                    ),
                    "garble" => "not an answer\n".to_string(),
                    "silent" => continue,
                    // Stops, as a program that crashed.
                    _ => return,
                };
                to_us.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        let (from_them, to_them) = tokio::io::split(ours);
        Pipe {
            input: to_them,
            output: BufReader::new(from_them),
            next_id: 0,
        }
    }

    #[tokio::test]
    async fn answers_are_matched_to_their_request() {
        let mut pipe = fake_solver();
        let wait = Duration::from_secs(5);
        // Each time, the answer to the request before comes first and is
        // skipped.
        pipe.ask(json!({ "op": "late" }), wait).await.unwrap();
        let answer = pipe.ask(json!({ "op": "late" }), wait).await.unwrap();
        assert_eq!(answer["which"], "this");
        assert_eq!(answer["id"], 2);
    }

    #[tokio::test]
    async fn the_solvers_errors_are_told_apart() {
        let mut pipe = fake_solver();
        let wait = Duration::from_secs(5);
        // An error from the player's code: the program carries on.
        assert_eq!(
            pipe.ask(json!({ "op": "fail" }), wait).await,
            Err(Failure::Refused("no player loaded".into()))
        );
        assert!(pipe.ask(json!({ "op": "late" }), wait).await.is_ok());
        // No answer in time.
        assert_eq!(
            pipe.ask(json!({ "op": "silent" }), Duration::from_millis(100))
                .await,
            Err(Failure::Broken("the solver took too long".into()))
        );
        // Something that is not an answer.
        let garbled = pipe.ask(json!({ "op": "garble" }), wait).await;
        assert!(
            matches!(&garbled, Err(Failure::Broken(m)) if m.contains("unreadable")),
            "{garbled:?}"
        );
        // The program stopped.
        assert_eq!(
            pipe.ask(json!({ "op": "stop" }), wait).await,
            Err(Failure::Broken("the solver stopped".into()))
        );
    }

    #[test]
    fn finds_the_scripts_next_to_yt_dlp() {
        let dir = tempfile::tempdir().unwrap();
        let solver = dir.path().join("_internal/yt_dlp_ejs/yt/solver");
        std::fs::create_dir_all(&solver).unwrap();
        std::fs::write(solver.join("core.min.js"), "").unwrap();
        std::fs::write(solver.join("lib.min.js"), "").unwrap();
        let exe = dir.path().join("yt-dlp");
        assert_eq!(find_ejs(&exe), Some(solver));
        assert_eq!(
            find_ejs(&tempfile::tempdir().unwrap().path().join("yt-dlp")),
            None
        );
    }
}
