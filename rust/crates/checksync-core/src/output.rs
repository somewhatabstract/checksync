//! Showing a run's results as text, as checksync's JavaScript implementation does.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the command-line tool shows results in a later change"
    )
)]

mod annotation;
mod format;
mod logger;
mod sink;

pub(crate) use annotation::{Annotation, Level};
pub(crate) use format::Format;
pub(crate) use logger::{Log, Logger};
pub(crate) use sink::{DifferentRootsError, OutputSink};
