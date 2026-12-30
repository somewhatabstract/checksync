//! Choosing how many threads open files and folders at once.

use rayon::ThreadPoolBuilder;

/// The most threads that open files or folders at once, or `None` for no limit.
///
/// macOS makes threads wait for each other to open them, so past about four
/// or five of them, each one more makes the whole run slower.
const MAX_FILE_THREADS: Option<usize> = if cfg!(target_os = "macos") {
    Some(4)
} else {
    None
};

/// Runs work that opens many files or folders on as many threads as suit it.
///
/// Parallel iterators in `work` use those threads.
///
/// # Panics
///
/// Panics if the threads can't be started.
pub(crate) fn on_file_threads<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    on_at_most(MAX_FILE_THREADS, work)
}

/// Runs work on the usual threads, or on `limit` threads if that's fewer.
fn on_at_most<T: Send>(limit: Option<usize>, work: impl FnOnce() -> T + Send) -> T {
    match limit {
        Some(limit) if limit < rayon::current_num_threads() => ThreadPoolBuilder::new()
            .num_threads(limit)
            .build()
            .expect("the threads should start")
            .install(work),
        _ => work(),
    }
}

#[cfg(test)]
mod tests {
    use rayon::ThreadPoolBuilder;

    use super::on_at_most;

    /// Returns how many threads work gets under a limit, when there are usually four.
    fn threads_under(limit: Option<usize>) -> usize {
        ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap()
            .install(|| on_at_most(limit, rayon::current_num_threads))
    }

    #[test]
    fn uses_no_more_threads_than_the_limit() {
        // Arrange

        // Act
        let result = threads_under(Some(2));

        // Assert
        assert_eq!(result, 2);
    }

    #[test]
    fn uses_the_usual_threads_when_the_limit_is_higher() {
        // Arrange

        // Act
        let result = threads_under(Some(8));

        // Assert
        assert_eq!(result, 4);
    }

    #[test]
    fn uses_the_usual_threads_without_a_limit() {
        // Arrange

        // Act
        let result = threads_under(None);

        // Assert
        assert_eq!(result, 4);
    }
}
