//! Where a crab is on its walk.

use std::time::Duration;

/// A crab.
const CRAB: &str = "🦀";

/// How many columns a crab takes up.
const CRAB_WIDTH: usize = 2;

/// The dust a scurrying crab kicks up behind it.
const DUST: &str = "--=";

/// What a crab shows beside it when it notices that it's time to go.
const STARTLED: &str = " !";

/// How many columns a crab that doesn't take its time runs before it's gone.
const QUICK_STEPS: usize = 8;

/// A crab's walk along a line, from side to side until it's time to go.
///
/// Then the crab scurries off. One that takes its time first walks far enough
/// to be seen, stops, startled, and runs all the way off the right-hand side.
/// One that doesn't comes out only when there's enough to do, and is gone
/// after a few quick steps, close enough together for the eye to follow.
/// Times are measured from when the walk started.
#[derive(Debug)]
pub(super) struct Walk {
    /// How long the crab takes to walk from one side to the other.
    crossing: Duration,
    /// Whether the crab takes its time.
    leisurely: bool,
    /// How the crab leaves, once it's time to go.
    exit: Option<Exit>,
}

/// When a crab does each part of leaving.
#[derive(Debug, Clone, Copy)]
struct Exit {
    /// When it stops, startled.
    stops: Duration,
    /// When it starts to run.
    dashes: Duration,
    /// When it's off the line.
    gone: Duration,
}

impl Walk {
    /// Creates the walk of a crab that takes `crossing` to cross the line.
    pub(super) fn new(crossing: Duration, leisurely: bool) -> Self {
        Self {
            crossing,
            leisurely,
            exit: None,
        }
    }

    /// Tells the crab, at `time`, that it's time to go.
    ///
    /// A crab that doesn't take its time is gone at once when it isn't out
    /// yet, and otherwise takes a thirtieth of the time it takes to cross the
    /// line.
    pub(super) fn leave(&mut self, time: Duration) {
        self.exit = Some(if self.leisurely {
            let stops = time.max(self.crossing * 3 / 5);
            let dashes = stops + self.crossing * 3 / 20;
            Exit {
                stops,
                dashes,
                gone: dashes + self.crossing / 8,
            }
        } else {
            let dash = if self.is_out(time) {
                self.crossing / 30
            } else {
                Duration::ZERO
            };
            Exit {
                stops: time,
                dashes: time,
                gone: time + dash,
            }
        });
    }

    /// Returns what a line of `width` columns looks like at `time`, or `None`
    /// once the crab is gone.
    pub(super) fn line_at(&self, time: Duration, width: usize) -> Option<String> {
        let Some(exit) = self.exit.filter(|exit| time >= exit.stops) else {
            return Some(if self.is_out(time) {
                line(width, self.column_at(time, width), "", "")
            } else {
                String::new()
            });
        };
        let column = self.column_at(exit.stops, width);
        if time < exit.dashes {
            return Some(line(width, column, "", STARTLED));
        }
        (time < exit.gone).then(|| {
            let dashed = time.saturating_sub(exit.dashes);
            let dash = exit.gone.saturating_sub(exit.dashes);
            let to_the_side = width - column;
            let steps = if self.leisurely {
                to_the_side
            } else {
                QUICK_STEPS.min(to_the_side)
            };
            line(width, column + portion(steps, dashed, dash), DUST, "")
        })
    }

    /// Returns whether the crab has come out by `time`.
    ///
    /// A crab that doesn't take its time stays in at first, so that it
    /// doesn't flash by in a run that's over at once.
    fn is_out(&self, time: Duration) -> bool {
        self.leisurely || time >= self.crossing / 20
    }

    /// Returns the column a walking crab has reached at `time`, on a line of
    /// `width` columns.
    fn column_at(&self, time: Duration, width: usize) -> usize {
        let there_and_back = self.crossing.as_nanos() * 2;
        let walked = Duration::from_nanos_u128(time.as_nanos() % there_and_back);
        let from_left = walked.min((self.crossing * 2).saturating_sub(walked));
        portion(width.saturating_sub(CRAB_WIDTH), from_left, self.crossing)
    }
}

/// Returns a line of `width` columns with a crab at `column`, `behind` on its
/// left and `beside` on its right.
///
/// Whatever doesn't fit on the line is left out, so that it never wraps.
fn line(width: usize, column: usize, behind: &str, beside: &str) -> String {
    let behind = &behind[behind.len().saturating_sub(column)..];
    let mut line = format!("{behind:>column$}");
    let mut end = column;
    for (text, columns) in [(CRAB, CRAB_WIDTH), (beside, beside.len())] {
        end += columns;
        if end <= width {
            line += text;
        }
    }
    line
}

/// Returns the part of `columns` that `time` is of `whole`, rounded down.
///
/// `time` is at most `whole`, so the result is at most `columns`.
fn portion(columns: usize, time: Duration, whole: Duration) -> usize {
    let portion = columns as u128 * time.as_nanos() / whole.as_nanos();
    usize::try_from(portion).unwrap_or(columns)
}

/// Returns how many columns a line takes up.
pub(super) fn columns(line: &str) -> usize {
    let crabs = line.matches(CRAB).count();
    line.chars().count() + crabs * (CRAB_WIDTH - 1)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rstest::rstest;

    use super::{Walk, columns};

    /// Returns the time `ms` milliseconds after the crab comes out.
    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// How many columns wide the line is, so that a crab's left edge moves 10
    /// columns.
    const WIDTH: usize = 12;

    /// Creates the walk of a crab that takes its time, moving a column every
    /// 100 milliseconds.
    fn walk() -> Walk {
        Walk::new(at(1000), true)
    }

    /// Creates the walk of a crab that's out only while there's work to do,
    /// moving a column every 100 milliseconds.
    fn brief_walk() -> Walk {
        Walk::new(at(1000), false)
    }

    #[rstest]
    #[case::at_the_start(0, "🦀")]
    #[case::on_its_way(350, "   🦀")]
    #[case::at_the_far_side(1000, "          🦀")]
    #[case::on_its_way_back(1300, "       🦀")]
    #[case::setting_off_again(2200, "  🦀")]
    fn walks_from_side_to_side(#[case] time: u64, #[case] expected: &str) {
        // Arrange
        let walk = walk();

        // Act
        let line = walk.line_at(at(time), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some(expected));
    }

    #[test]
    fn keeps_walking_after_a_short_run_so_that_it_is_seen() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(10));

        // Act
        let line = walk.line_at(at(500), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some("     🦀"));
    }

    #[test]
    fn is_startled_when_it_is_time_to_go() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1700));

        // Act
        let line = walk.line_at(at(1700), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some("   🦀 !"));
    }

    #[rstest]
    #[case::setting_off(1850, "--=🦀")]
    #[case::most_of_the_way(1920, "     --=🦀")]
    #[case::leaving(1970, "        --=")]
    fn scurries_off_to_the_right(#[case] time: u64, #[case] expected: &str) {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1700));

        // Act
        let line = walk.line_at(at(time), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some(expected));
    }

    #[test]
    fn is_gone_after_scurrying_off() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1700));

        // Act
        let line = walk.line_at(at(1975), WIDTH);

        // Assert
        assert_eq!(line, None);
    }

    #[test]
    fn kicks_up_no_dust_beyond_the_start_of_the_line() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1900));

        // Act
        let line = walk.line_at(at(2050), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some("=🦀"));
    }

    #[test]
    fn leaves_out_what_does_not_fit_beside_it() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1000));

        // Act
        let line = walk.line_at(at(1000), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some("          🦀"));
    }

    #[test]
    fn stays_off_a_line_too_narrow_for_it() {
        // Arrange
        let walk = walk();

        // Act
        let line = walk.line_at(at(500), 1);

        // Assert
        assert_eq!(line.as_deref(), Some(""));
    }

    #[test]
    fn stays_in_at_first_when_it_is_brief() {
        // Arrange
        let walk = brief_walk();

        // Act
        let line = walk.line_at(at(49), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some(""));
    }

    #[test]
    fn comes_out_when_there_is_enough_to_do() {
        // Arrange
        let walk = brief_walk();

        // Act
        let line = walk.line_at(at(100), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some(" 🦀"));
    }

    #[test]
    fn is_gone_once_when_it_never_came_out() {
        // Arrange
        let mut walk = brief_walk();
        walk.leave(at(49));

        // Act
        let line = walk.line_at(at(49), WIDTH);

        // Assert
        assert_eq!(line, None);
    }

    #[rstest]
    #[case::setting_off(500, "           --=🦀")]
    #[case::halfway(517, "               --=🦀")]
    #[case::the_last_step(533, "                  --=🦀")]
    fn takes_a_few_quick_steps_when_it_is_brief(#[case] time: u64, #[case] expected: &str) {
        // Arrange
        let mut walk = brief_walk();
        walk.leave(at(500));

        // Act
        let line = walk.line_at(at(time), 30);

        // Assert
        assert_eq!(line.as_deref(), Some(expected));
    }

    #[test]
    fn stays_on_the_line_when_there_is_no_room_for_its_quick_steps() {
        // Arrange
        let mut walk = brief_walk();
        walk.leave(at(1000));

        // Act
        let line = walk.line_at(at(1033), WIDTH);

        // Assert
        assert_eq!(line.as_deref(), Some("        --="));
    }

    #[test]
    fn is_quickly_gone_when_it_is_brief() {
        // Arrange
        let mut walk = brief_walk();
        walk.leave(at(5000));

        // Act
        let line = walk.line_at(at(5034), WIDTH);

        // Assert
        assert_eq!(line, None);
    }

    #[test]
    fn counts_a_crab_as_two_columns() {
        // Arrange
        let line = " 🦀 !";

        // Act
        let result = columns(line);

        // Assert
        assert_eq!(result, 5);
    }
}
