//! Walking a crab along the terminal while checksync runs.

mod walk;

use std::ffi::OsStr;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use checksync_core::{Annotation, Format, Log};

use terminal_size::{Height, Width};
use walk::Walk;

/// How long the crab stays in one place.
const FRAME: Duration = Duration::from_millis(33);

/// How long the crab takes to walk from one side of the terminal to the other.
const CROSSING: Duration = Duration::from_secs(3);

/// Somewhere a crab can walk.
pub(crate) struct Beach {
    /// What the crab is drawn on.
    sand: Box<dyn Write + Send>,
    /// How many columns wide it is.
    width: usize,
    /// How long the crab takes to cross it.
    crossing: Duration,
}

impl Beach {
    /// Returns the beach that writing to `sand` draws on, if a crab can walk there.
    ///
    /// `size` is the size of the terminal that `sand` writes to, or `None`
    /// when it isn't a terminal. `term` and `github_actions` are the values
    /// of the `TERM` and `GITHUB_ACTIONS` environment variables, if they're
    /// set. A crab needs a terminal that can draw over a line, and stays out
    /// of GitHub Actions.
    pub(crate) fn find(
        sand: impl Write + Send + 'static,
        size: Option<(Width, Height)>,
        term: Option<&OsStr>,
        github_actions: Option<&OsStr>,
    ) -> Option<Self> {
        let (Width(width), _) = size?;
        if term.is_some_and(|term| term == "dumb")
            || github_actions.is_some_and(|value| value == "true")
        {
            return None;
        }
        Some(Self {
            sand: Box::new(sand),
            width: width.into(),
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
    scene: Arc<Mutex<Scene>>,
    /// When it came out.
    released: Instant,
    /// The thread that moves it.
    walking: JoinHandle<()>,
}

/// What's drawn on the crab's line.
struct Scene {
    /// What the crab is drawn on.
    sand: Box<dyn Write + Send>,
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
    pub(crate) fn finish(self) {
        if let Some(crab) = self.crab {
            lock(&crab.scene).walk.leave(crab.released.elapsed());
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
            walk: Walk::new(beach.width, beach.crossing),
            drawn: 0,
        }));
        let shared = Arc::clone(&scene);
        let walking = thread::spawn(move || {
            while lock(&shared).step(released.elapsed()) {
                thread::sleep(FRAME);
            }
        });
        self.crab = Some(Crab {
            scene,
            released,
            walking,
        });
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

#[cfg(test)]
pub(crate) mod tests {
    use std::ffi::OsStr;
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use checksync_core::{Annotation, Format, Level, Log, Logger};
    use rstest::rstest;
    use terminal_size::{Height, Width};

    use super::{Beach, CrabLog};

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
                width: 12,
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
                    // A crab takes up two cells.
                    let part = part.replace('🦀', "🦀🦀");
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
    fn finds_a_beach_as_wide_as_the_terminal() {
        // Arrange
        let term = Some(OsStr::new("xterm-256color"));

        // Act
        let beach = Beach::find(io::sink(), SIZE, term, None);

        // Assert
        assert_eq!(beach.map(|beach| beach.width), Some(80));
    }

    #[rstest]
    #[case::outside_a_terminal(None, None, None)]
    #[case::in_a_dumb_terminal(SIZE, Some("dumb"), None)]
    #[case::in_github_actions(SIZE, None, Some("true"))]
    fn finds_no_beach(
        #[case] size: Option<(Width, Height)>,
        #[case] term: Option<&str>,
        #[case] github_actions: Option<&str>,
    ) {
        // Arrange
        let term = term.map(OsStr::new);
        let github_actions = github_actions.map(OsStr::new);

        // Act
        let beach = Beach::find(io::sink(), size, term, github_actions);

        // Assert
        assert!(beach.is_none());
    }

    #[test]
    fn draws_a_crab_that_is_let_out() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);

        // Act
        log.release_crab();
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
        log.release_crab();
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
    fn draws_nothing_without_a_beach() {
        // Arrange
        let shared = Shared::default();
        let logger = Logger::new(shared.clone(), shared.clone(), Format::new(false), false);
        let mut log = CrabLog::new(logger, None);

        // Act
        log.release_crab();
        log.finish();

        // Assert
        assert_eq!(shared.text(), "");
    }

    #[test]
    fn lets_only_one_crab_out() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);
        log.release_crab();
        let first = Arc::clone(&log.crab.as_ref().unwrap().scene);

        // Act
        log.release_crab();

        // Assert
        let scene = &log.crab.as_ref().unwrap().scene;
        assert!(Arc::ptr_eq(scene, &first));
    }

    #[test]
    fn writes_every_message_clear_of_the_crab() {
        // Arrange
        let shared = Shared::default();
        let mut log = log(&shared);
        log.release_crab();
        // The crab is drawn before each message.
        let draw = |log: &CrabLog<_>| {
            super::lock(&log.crab.as_ref().unwrap().scene).draw("          🦀");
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
