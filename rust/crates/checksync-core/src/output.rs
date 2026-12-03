//! Showing a run's results as text, as checksync's JavaScript implementation does.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the command-line tool shows results in a later change"
    )
)]

mod format;
mod logger;
mod sink;

pub(crate) use format::Format;
pub(crate) use logger::Log;
#[cfg_attr(
    not(test),
    expect(
        unused_imports,
        reason = "the command-line tool creates one in a later change"
    )
)]
pub(crate) use logger::Logger;
pub(crate) use sink::{DifferentRootsError, OutputSink};
