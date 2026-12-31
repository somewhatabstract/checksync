//! Where a crab is on its walk.

use std::time::Duration;

const CRAB: &str = "🦀";
/// How many columns a crab takes up.
const CRAB_WIDTH: usize = 2;
/// The dust a scurrying crab kicks up behind it.
const DUST: &str = "--=";
/// How long the crab takes to walk from one side to the other.
const CROSSING: Duration = Duration::from_millis(3000);

/// How a crab walks, and how it leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gait {
    /// Leaves as soon as the run is done, as quickly as the run was.
    Sprint,
    /// Finishes its walk, notices that the run is done, and scurries off.
    Stroll,
}

/// A crab's walk, from side to side until it leaves.
#[derive(Debug)]
pub(crate) struct Walk {
    width: usize,
    gait: Gait,
    /// How long the run took, once it's done.
    run_time: Option<Duration>,
    exit: Option<Exit>,
}

/// How a crab leaves.
#[derive(Debug, Clone, Copy)]
struct Exit {
    startled_at: Duration,
    dash_at: Duration,
    gone_at: Duration,
}

impl Walk {
    pub(crate) fn new(width: usize, gait: Gait) -> Self {
        Self { width, gait, run_time: None, exit: None }
    }

    /// Tells the crab that the run is done, after `run_time`.
    pub(crate) fn leave(&mut self, run_time: Duration) {
        self.run_time = Some(run_time);
    }

    /// Returns what the crab's line looks like after walking for `time`, or `None` once it's gone.
    pub(crate) fn line_at(&mut self, time: Duration) -> Option<String> {
        if self.exit.is_none() && let Some(run_time) = self.run_time {
            let ms = Duration::from_millis;
            let (startled_at, dash_at, dash) = match self.gait {
                Gait::Sprint => (time, time, run_time.clamp(ms(200), ms(1500))),
                Gait::Stroll => {
                    let at = time.max(ms(1700));
                    (at, at + ms(450), ms(350))
                }
            };
            self.exit = Some(Exit { startled_at, dash_at, gone_at: dash_at + dash });
        }
        let Some(exit) = self.exit else {
            return Some(self.crab(self.column_at(time), "", ""));
        };
        let from = self.column_at(exit.startled_at.min(time));
        if time < exit.startled_at {
            Some(self.crab(from, "", ""))
        } else if time < exit.dash_at {
            Some(self.crab(from, "", " !"))
        } else if time < exit.gone_at {
            let share = (time - exit.dash_at).as_secs_f64()
                / (exit.gone_at - exit.dash_at).as_secs_f64();
            let to_go = (self.width - from) as f64 * share;
            Some(self.crab(from + to_go as usize, DUST, ""))
        } else {
            None
        }
    }

    fn column_at(&self, time: Duration) -> usize {
        let span = self.width.saturating_sub(CRAB_WIDTH) as f64;
        let crossings = time.as_secs_f64() / CROSSING.as_secs_f64() % 2.0;
        (span * (1.0 - (1.0 - crossings).abs())) as usize
    }

    fn crab(&self, column: usize, dust: &str, after: &str) -> String {
        let dust = &dust[dust.len().saturating_sub(column)..];
        let mut line = " ".repeat(column - dust.len()) + dust;
        if column + CRAB_WIDTH <= self.width {
            line += CRAB;
        }
        if column + CRAB_WIDTH + after.len() <= self.width {
            line += after;
        }
        line
    }
}

/// Returns how many columns a line takes up.
pub(crate) fn columns(line: &str) -> usize {
    line.chars().map(|c| if c == '🦀' { CRAB_WIDTH } else { 1 }).sum()
}
