//! Walking a crab along the terminal while checksync runs.

mod walk;

use std::ffi::OsStr;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use checksync_core::{Annotation, Format, Log};

pub(crate) use walk::Gait;
use walk::Walk;

/// How long the crab stays in one place.
const FRAME: Duration = Duration::from_millis(33);

/// Returns whether a crab can walk along the standard error.
///
/// `is_terminal` says whether the standard error is a terminal, and `term`
/// and `github_actions` are the values of the `TERM` and `GITHUB_ACTIONS`
/// environment variables, if they're set. A crab needs a terminal that can
/// draw over a line, and stays out of GitHub Actions.
pub(crate) fn crab_can_walk(
    is_terminal: bool,
    term: Option<&OsStr>,
    github_actions: Option<&OsStr>,
) -> bool {
    is_terminal
        && term.is_none_or(|term| term != "dumb")
        && github_actions != Some(OsStr::new("true"))
}

/// Somewhere a crab can walk.
pub(crate) struct Beach {
    /// What the crab is drawn on.
    pub sand: Box<dyn Write + Send>,
    /// How many columns wide it is.
    pub width: usize,
    /// How the crab walks.
    pub gait: Gait,
}

/// A log that a crab can walk below.
///
/// Messages go to the log it wraps. The crab has the line after the last
/// message to itself, and steps aside while a message is written.
pub(crate) struct CrabLog<L> {
    log: L,
    /// When the run started.
    started: Instant,
    /// Where the crab can walk, until it's let out.
    beach: Option<Beach>,
    /// The crab, once it's out.
    crab: Option<Crab>,
}

/// A crab that's out for a walk.
struct Crab {
    scene: Arc<Mutex<Scene>>,
    walking: JoinHandle<()>,
}

/// What's drawn on the crab's line.
struct Scene {
    sand: Box<dyn Write + Send>,
    walk: Walk,
    /// How many columns the last drawing took up.
    drawn: usize,
}

impl<L: Log> CrabLog<L> {
    /// Creates a log that writes to `log`, for a run that started at `started`.
    ///
    /// Without a `beach`, no crab ever comes out.
    pub(crate) fn new(log: L, started: Instant, beach: Option<Beach>) -> Self {
        Self {
            log,
            started,
            beach,
            crab: None,
        }
    }

    /// Waits for the crab, if one is out, to scurry off.
    pub(crate) fn finish(self) {
        if let Some(crab) = self.crab {
            lock(&crab.scene).walk.leave(self.started.elapsed());
            // Nothing is left to do about a crab that fell over.
            let _ = crab.walking.join();
        }
    }

    /// Writes to the log with the crab out of the way.
    fn write(&mut self, write: impl FnOnce(&mut L)) {
        let mut scene = self.crab.as_ref().map(|crab| lock(&crab.scene));
        if let Some(scene) = &mut scene {
            scene.draw("");
        }
        write(&mut self.log);
    }
}

impl<L: Log> Log for CrabLog<L> {
    fn format(&self) -> Format {
        self.log.format()
    }

    fn group(&mut self, label: &str) {
        self.write(|log| log.group(label));
    }

    fn group_end(&mut self) {
        self.log.group_end();
    }

    fn log(&mut self, message: &str) {
        self.write(|log| log.log(message));
    }

    fn info(&mut self, message: &str) {
        self.write(|log| log.info(message));
    }

    fn warn(&mut self, message: &str) {
        self.write(|log| log.warn(message));
    }

    fn error(&mut self, message: &str) {
        self.write(|log| log.error(message));
    }

    fn verbose(&mut self, build: &dyn Fn() -> Option<String>) {
        self.write(|log| log.verbose(build));
    }

    fn annotate(&mut self, annotation: &Annotation<'_>) {
        self.write(|log| log.annotate(annotation));
    }

    fn release_crab(&mut self) {
        let Some(beach) = self.beach.take() else {
            return;
        };
        let released = Instant::now();
        let scene = Arc::new(Mutex::new(Scene {
            sand: beach.sand,
            walk: Walk::new(beach.width, beach.gait),
            drawn: 0,
        }));
        let shared = Arc::clone(&scene);
        let walking = thread::spawn(move || {
            while lock(&shared).step(released.elapsed()) {
                thread::sleep(FRAME);
            }
        });
        self.crab = Some(Crab { scene, walking });
    }
}

impl Scene {
    /// Draws the crab where it is after walking for `time`, and returns
    /// whether it's still there.
    fn step(&mut self, time: Duration) -> bool {
        let line = self.walk.line_at(time);
        self.draw(line.as_deref().unwrap_or_default());
        line.is_some()
    }

    /// Draws `line` over the last drawing, and goes back to the line's start.
    fn draw(&mut self, line: &str) {
        let width = walk::columns(line);
        let rest = " ".repeat(self.drawn.saturating_sub(width));
        self.drawn = width;
        // A crab that can't be drawn isn't missed.
        let _ = self.sand.write_all(format!("\r{line}{rest}\r").as_bytes());
        let _ = self.sand.flush();
    }
}

/// Locks the scene, even if drawing it once failed.
fn lock(scene: &Mutex<Scene>) -> MutexGuard<'_, Scene> {
    scene.lock().unwrap_or_else(PoisonError::into_inner)
}
