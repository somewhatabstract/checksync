//! Walking a crab along the terminal while checksync runs.

mod walk;

use std::ffi::OsStr;
use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use checksync_core::{Annotation, Format, Log, Progress};
use terminal_size::{Height, Width};
use walk::Walk;

/// How long the crab stays in one place.
const FRAME: Duration = Duration::from_millis(20);

/// How long the crab takes to walk from one side of the terminal to the other.
const CROSSING: Duration = Duration::from_secs(3);

/// A way to find the size of a terminal, which is `None` when it isn't one.
type Size = Box<dyn Fn() -> Option<(Width, Height)> + Send>;

/// Somewhere a crab can walk.
pub(crate) struct Beach {
    /// What the crab is drawn on.
    sand: Box<dyn Write + Send>,
    /// Finds the size of the terminal, which can change at any time.
    size: Size,
    /// How long the crab takes to cross it.
    crossing: Duration,
}

impl Beach {
    /// Returns the beach that writing to `sand` draws on, if a crab can walk there.
    ///
    /// `size` finds the size of the terminal that `sand` writes to, or
    /// `None` when it isn't a terminal, and `out_is_terminal` says whether
    /// the standard output is one. `term`, `ci` and `github_actions` are the
    /// values of the `TERM`, `CI` and `GITHUB_ACTIONS` environment variables,
    /// if they're set.
    ///
    /// A crab needs a terminal that can draw over a line, and stays out of CI,
    /// where a log would keep every drawing. It also stays away when the
    /// standard output goes to another program, which could write over it at
    /// any time, and would wait for it to leave.
    pub(crate) fn find(
        sand: impl Write + Send + 'static,
        size: impl Fn() -> Option<(Width, Height)> + Send + 'static,
        out_is_terminal: bool,
        term: Option<&OsStr>,
        ci: Option<&OsStr>,
        github_actions: Option<&OsStr>,
    ) -> Option<Self> {
        let can_walk = size().is_some()
            && out_is_terminal
            && term.is_none_or(|term| term != "dumb")
            && ci.is_none_or(|value| value.is_empty() || value == "false")
            && github_actions.is_none_or(|value| value != "true");
        can_walk.then(|| Self {
            sand: Box::new(sand),
            size: Box::new(size),
            crossing: CROSSING,
        })
    }
}

/// A log that a crab can walk below.
///
/// Messages go to the log it wraps. The crab has the line after the last
/// message to itself, and steps aside while a message is written.
pub(crate) struct CrabLog<L> {
    log: L,
    /// Where the crab can walk, until it's let out.
    beach: Option<Beach>,
    /// The crab, once it's out.
    crab: Option<Crab>,
}

/// A crab that's out for a walk.
struct Crab {
    stage: Arc<Stage>,
    /// When it was let out.
    released: Instant,
    /// The thread that moves it.
    walking: JoinHandle<()>,
}

/// What the thread that moves the crab shares with the log.
struct Stage {
    scene: Mutex<Scene>,
    /// Tells the thread not to wait for the next frame.
    changed: Condvar,
}

/// What's drawn on the crab's line.
struct Scene {
    beach: Beach,
    /// Where the crab is.
    walk: Walk,
    /// How many columns the last drawing took up.
    drawn: usize,
}

impl<L: Log> CrabLog<L> {
    /// Creates a log that writes to `log`, and lets a crab out on `beach`.
    ///
    /// Without a `beach`, no crab ever comes out.
    pub(crate) fn new(log: L, beach: Option<Beach>) -> Self {
        Self {
            log,
            beach,
            crab: None,
        }
    }

    /// Waits for the crab, if one is out, to scurry off.
    pub(crate) fn finish(mut self) {
        self.see_off("");
    }

    /// Waits for the crab, if one is out, to scurry off, uncovering `message`
    /// as it runs.
    fn see_off(&mut self, message: &str) {
        if let Some(crab) = self.crab.take() {
            crab.stage
                .lock()
                .walk
                .leave(crab.released.elapsed(), message);
            crab.stage.changed.notify_one();
            // Nothing is left to do about a crab that fell over.
            let _ = crab.walking.join();
        }
    }

    /// Writes to the log with the crab out of the way.
    fn write(&mut self, write: impl FnOnce(&mut L)) {
        let mut scene = self.crab.as_ref().map(|crab| crab.stage.lock());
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

    fn reveal(&mut self, message: &str) {
        // What the crab uncovers is only a drawing, which it takes with it.
        self.see_off(message);
        self.log.log(message);
    }

    fn show_progress(&mut self, progress: Progress) {
        let Some(beach) = self.beach.take_if(|_| progress != Progress::None) else {
            return;
        };
        let released = Instant::now();
        let stage = Arc::new(Stage {
            scene: Mutex::new(Scene {
                walk: Walk::new(beach.crossing, progress == Progress::Crab),
                beach,
                drawn: 0,
            }),
            changed: Condvar::new(),
        });
        let shared = Arc::clone(&stage);
        // Without a thread to move the crab, the run goes on without one.
        self.crab = thread::Builder::new()
            .spawn(move || shared.walk(released))
            .ok()
            .map(|walking| Crab {
                stage,
                released,
                walking,
            });
    }
}

impl Stage {
    /// Locks the scene, even if drawing it once failed.
    fn lock(&self) -> MutexGuard<'_, Scene> {
        self.scene.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Draws the crab, which was let out at `released`, until it's gone.
    fn walk(&self, released: Instant) {
        let mut scene = self.lock();
        while scene.step(released.elapsed()) {
            scene = self
                .changed
                .wait_timeout(scene, FRAME)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Scene {
    /// Returns how many columns the crab has, which is all but the last.
    ///
    /// Some terminals move to the next line when the last column is written.
    fn width(&self) -> usize {
        (self.beach.size)().map_or(0, |(Width(width), _)| usize::from(width).saturating_sub(1))
    }

    /// Draws the crab where it is after walking for `time`, and returns
    /// whether it's still there.
    fn step(&mut self, time: Duration) -> bool {
        let line = self.walk.line_at(time, self.width());
        self.draw(line.as_deref().unwrap_or_default());
        line.is_some()
    }

    /// Draws `line` over the last drawing, and goes back to the line's start.
    fn draw(&mut self, line: &str) {
        if line.is_empty() && self.drawn == 0 {
            return;
        }
        let columns = walk::columns(line);
        let width = self.width();
        // A terminal that got narrower may have wrapped the last drawing onto
        // more lines, so everything below is cleared too.
        let clear = if self.drawn > width { "\x1b[J" } else { "" };
        let rest = " ".repeat(self.drawn.min(width).saturating_sub(columns));
        self.drawn = columns;
        // A crab that can't be drawn isn't missed.
        let _ = self
            .beach
            .sand
            .write_all(format!("\r{clear}{line}{rest}\r").as_bytes());
        let _ = self.beach.sand.flush();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::ffi::OsStr;
    use std::io::{self, Write};
    use std::sync::atomic::{AtomicU16, Ordering::Relaxed};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use checksync_core::{Annotation, Format, Level, Log, Logger, Progress};
    use rstest::rstest;
    use terminal_size::{Height, Width};

    use super::{Beach, CrabLog, Scene, Walk};

    /// A stream whose clones all write to the same place.
    #[derive(Clone, Default)]
    pub(crate) struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Shared {
        /// Returns everything written so far.
        pub(crate) fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }

        /// Returns a beach on this stream that a crab crosses quickly.
        pub(crate) fn beach(&self) -> Beach {
            Beach {
                sand: Box::new(self.clone()),
                size: Box::new(|| Some((Width(13), Height(24)))),
                crossing: Duration::from_millis(100),
            }
        }
    }

    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Returns what's left on each line of a terminal that `text` is written to.
    fn screen(text: &str) -> Vec<String> {
        text.split('\n')
            .map(|line| {
                let mut cells: Vec<char> = Vec::new();
                for part in line.split('\r') {
                    // An emoji takes up two cells.
                    let part = part.replace('🦀', "🦀🦀").replace('🎉', "🎉🎉");
                    let over: Vec<char> = part.chars().collect();
                    let kept = cells.split_off(over.len().min(cells.len()));
                    cells = [over, kept].concat();
                }
                cells.iter().collect::<String>().trim_end().to_owned()
            })
            .collect()
    }

    /// Returns a log whose messages and crab go to the same terminal, `shared`.
    fn log(shared: &Shared) -> CrabLog<Logger<Shared, Shared>> {
        let logger = Logger::new(shared.clone(), shared.clone(), Format::new(false), true)
            .annotating("/w".into());
        CrabLog::new(logger, Some(shared.beach()))
    }

    const SIZE: Option<(Width, Height)> = Some((Width(80), Height(24)));

    #[test]
    fn finds_a_beach_in_a_terminal() {
        // Arrange
        let term = Some(OsStr::new("xterm-256color"));

        // Act
        let beach = Beach::find(
            io::sink(),
            || SIZE,
            true,
            term,
            Some(OsStr::new("false")),
            None,
        );

        // Assert
        assert!(beach.is_some());
    }

    #[rstest]
    #[case::outside_a_terminal(None, true, None, None, None)]
    #[case::when_the_output_goes_elsewhere(SIZE, false, None, None, None)]
    #[case::in_a_dumb_terminal(SIZE, true, Some("dumb"), None, None)]
    #[case::in_ci(SIZE, true, None, Some("true"), None)]
    #[case::in_github_actions(SIZE, true, None, None, Some("true"))]
    fn finds_no_beach(
        #[case] size: Option<(Width, Height)>,
        #[case] out_is_terminal: bool,
        #[case] term: Option<&str>,
        #[case] ci: Option<&str>,
        #[case] github_actions: Option<&str>,
    ) {
        // Arrange
        let term = term.map(OsStr::new);
        let ci = ci.map(OsStr::new);
        let github_actions = github_actions.map(OsStr::new);

        // Act
        let beach = Beach::find(
            io::sink(),
            move || size,
            out_is_terminal,
            term,
            ci,
            github_actions,
        );

        // Assert
        assert!(beach.is_none());
    }

    #[test]
    fn cleans_up_after_a_terminal_that_gets_narrower() {
        // Arrange
        let shared = Shared::default();
        let width = Arc::new(AtomicU16::new(13));
        let size = Arc::clone(&width);
        let mut scene = Scene {
            beach: Beach {
                size: Box::new(move || Some((Width(size.load(Relaxed)), Height(24)))),
                ..shared.beach()
            },
            walk: Walk::new(Duration::from_millis(100), true),
            drawn: 0,
        };
        scene.step(Duration::from_millis(100));
        let before = shared.text().len();

        // Act
        width.store(7, Relaxed);
        scene.step(Duration::from_millis(100));

        // Assert
        assert_eq!(shared.text()[before..], *"\r\x1b[J    🦀\r");
    }

    #[test]
    fn draws_a_crab_that_is_let_out() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);

        // Act
        log.show_progress(Progress::Crab);
        log.finish();

        // Assert
        assert!(shared.text().contains('🦀'));
    }

    #[test]
    fn leaves_nothing_behind_when_the_crab_is_gone() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);

        // Act
        log.show_progress(Progress::Crab);
        log.finish();

        // Assert
        assert_eq!(screen(&shared.text()), [""]);
    }

    #[test]
    fn draws_nothing_when_no_crab_is_let_out() {
        // Arrange
        let shared = Shared::default();
        let log = log(&shared);

        // Act
        log.finish();

        // Assert
        assert_eq!(shared.text(), "");
    }

    #[test]
    fn leaves_only_the_message_it_reveals() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);
        log.show_progress(Progress::Crab);

        // Act
        log.reveal("🎉 a");
        log.finish();

        // Assert
        assert_eq!(screen(&shared.text()), ["🎉🎉 a", ""]);
    }

    #[test]
    fn writes_the_message_it_reveals_once_the_crab_is_gone() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);
        log.show_progress(Progress::Crab);

        // Act
        log.reveal("🎉 a");

        // Assert
        assert!(shared.text().ends_with("\r🎉 a\n"));
    }

    #[test]
    fn writes_a_message_to_reveal_as_it_is_without_a_crab() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);

        // Act
        log.reveal("🎉 a");

        // Assert
        assert_eq!(shared.text(), "🎉 a\n");
    }

    #[test]
    fn draws_nothing_when_asked_for_no_progress() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);

        // Act
        log.show_progress(Progress::None);
        log.finish();

        // Assert
        assert_eq!(shared.text(), "");
    }

    #[test]
    fn draws_nothing_without_a_beach() {
        // Arrange
        let shared = Shared::default();
        let logger = Logger::new(shared.clone(), shared.clone(), Format::new(false), false);
        let mut log = CrabLog::new(logger, None);

        // Act
        log.show_progress(Progress::Crab);
        log.finish();

        // Assert
        assert_eq!(shared.text(), "");
    }

    #[test]
    fn lets_only_one_crab_out() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);
        log.show_progress(Progress::Crab);
        let first = Arc::clone(&log.crab.as_ref().unwrap().stage);

        // Act
        log.show_progress(Progress::Crab);

        // Assert
        let stage = &log.crab.as_ref().unwrap().stage;
        assert!(Arc::ptr_eq(stage, &first));
    }

    #[test]
    fn writes_every_message_clear_of_the_crab() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);
        log.show_progress(Progress::Crab);
        // The crab is drawn before each message.
        let draw = |log: &CrabLog<_>| {
            log.crab.as_ref().unwrap().stage.lock().draw("          🦀");
        };

        // Act
        draw(&log);
        log.group("a");
        draw(&log);
        log.log("b");
        log.group_end();
        draw(&log);
        log.info("c");
        draw(&log);
        log.warn("d");
        draw(&log);
        log.error("e");
        draw(&log);
        log.verbose(&|| Some("f".to_owned()));
        draw(&log);
        log.annotate(&Annotation {
            level: Level::Error,
            file: "/w/g".as_ref(),
            line: Some(1),
            title: "t",
            message: "m",
        });
        log.finish();

        // Assert
        assert_eq!(
            screen(&shared.text()),
            [
                "a",
                "  b",
                "Info     c",
                "Warning  d",
                "Error    e",
                "Verbose  f",
                "::error file=g,line=1,title=t::m",
                "",
            ]
        );
    }

    #[test]
    fn labels_messages_as_the_log_it_wraps_does() {
        // Arrange
        let format = Format::new(true);
        let log = CrabLog::new(Logger::new(io::sink(), io::sink(), format, false), None);

        // Act
        let result = log.format();

        // Assert
        assert_eq!(result, format);
    }
}
