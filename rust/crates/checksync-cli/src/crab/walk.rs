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

/// A crab's walk along a line, from side to side until it's time to go.
///
/// Then, once it has walked far enough to be seen, the crab stops, startled,
/// and scurries off the right-hand side. Times are measured from when the
/// crab came out.
#[derive(Debug)]
pub(super) struct Walk {
    /// How many columns wide the line is.
    width: usize,
    /// How long the crab takes to walk from one side to the other.
    crossing: Duration,
    /// When the crab notices that it's time to go, once it is.
    startled_at: Option<Duration>,
}

impl Walk {
    /// Creates a walk along a line of `width` columns, which the crab takes
    /// `crossing` to cross.
    pub(super) fn new(width: usize, crossing: Duration) -> Self {
        Self {
            width,
            crossing,
            startled_at: None,
        }
    }

    /// Tells the crab, at `time`, that it's time to go.
    pub(super) fn leave(&mut self, time: Duration) {
        self.startled_at = Some(time.max(self.crossing * 3 / 5));
    }

    /// Returns what the crab's line looks like at `time`, or `None` once the
    /// crab is gone.
    pub(super) fn line_at(&self, time: Duration) -> Option<String> {
        let Some(startled_at) = self.startled_at.filter(|at| time >= *at) else {
            return Some(self.line(self.column_at(time), "", ""));
        };
        let column = self.column_at(startled_at);
        let dash_at = startled_at + self.crossing * 3 / 20;
        if time < dash_at {
            return Some(self.line(column, "", STARTLED));
        }
        let dash = self.crossing / 8;
        let dashed = time.saturating_sub(dash_at);
        (dashed < dash).then(|| {
            let column = column + portion(self.width - column, dashed, dash);
            self.line(column, DUST, "")
        })
    }

    /// Returns the column a walking crab has reached at `time`.
    fn column_at(&self, time: Duration) -> usize {
        let there_and_back = self.crossing.as_nanos() * 2;
        let walked = Duration::from_nanos_u128(time.as_nanos() % there_and_back);
        let from_left = walked.min((self.crossing * 2).saturating_sub(walked));
        portion(
            self.width.saturating_sub(CRAB_WIDTH),
            from_left,
            self.crossing,
        )
    }

    /// Returns a line with a crab at `column`, `behind` on its left and
    /// `beside` on its right.
    ///
    /// Whatever doesn't fit on the line is left out, so that it never wraps.
    fn line(&self, column: usize, behind: &str, beside: &str) -> String {
        let behind = &behind[behind.len().saturating_sub(column)..];
        let mut line = format!("{behind:>column$}");
        let mut end = column;
        for (text, width) in [(CRAB, CRAB_WIDTH), (beside, beside.len())] {
            end += width;
            if end <= self.width {
                line += text;
            }
        }
        line
    }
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

    /// Creates a walk along 12 columns, so that the crab's left edge moves
    /// 10 columns, one every 100 milliseconds.
    fn walk() -> Walk {
        Walk::new(12, at(1000))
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
        let line = walk.line_at(at(time));

        // Assert
        assert_eq!(line.as_deref(), Some(expected));
    }

    #[test]
    fn keeps_walking_after_a_short_run_so_that_it_is_seen() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(10));

        // Act
        let line = walk.line_at(at(500));

        // Assert
        assert_eq!(line.as_deref(), Some("     🦀"));
    }

    #[test]
    fn is_startled_when_it_is_time_to_go() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1700));

        // Act
        let line = walk.line_at(at(1700));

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
        let line = walk.line_at(at(time));

        // Assert
        assert_eq!(line.as_deref(), Some(expected));
    }

    #[test]
    fn is_gone_after_scurrying_off() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1700));

        // Act
        let line = walk.line_at(at(1975));

        // Assert
        assert_eq!(line, None);
    }

    #[test]
    fn kicks_up_no_dust_beyond_the_start_of_the_line() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1900));

        // Act
        let line = walk.line_at(at(2050));

        // Assert
        assert_eq!(line.as_deref(), Some("=🦀"));
    }

    #[test]
    fn leaves_out_what_does_not_fit_beside_it() {
        // Arrange
        let mut walk = walk();
        walk.leave(at(1000));

        // Act
        let line = walk.line_at(at(1000));

        // Assert
        assert_eq!(line.as_deref(), Some("          🦀"));
    }

    #[test]
    fn stays_off_a_line_too_narrow_for_it() {
        // Arrange
        let walk = Walk::new(1, at(1000));

        // Act
        let line = walk.line_at(at(500));

        // Assert
        assert_eq!(line.as_deref(), Some(""));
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
