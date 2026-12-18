//! Writing the marker cache as JSON, the file that `--output-cache` writes.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use serde::{Serialize, Serializer};

use super::{FileInfo, MarkerCache};
use crate::errors::ErrorDetails;
use crate::js::js_object_keys;
use crate::types::{Marker, Markers, Target, TargetType, Targets};

impl MarkerCache {
    /// Returns the cache as compact JSON, without spaces.
    ///
    /// Each path in the cache maps to its entry: whether it's read-only, its
    /// markers, aliases and errors, and its line count when it could be read.
    /// Keys always come in the same order, so writing the cache of the same
    /// files twice gives the same output.
    /// A marker with no content checksum, from a sync-end tag with no
    /// sync-start, has `"No checksum"`, and leaves out its comment syntax.
    pub(crate) fn to_json(&self) -> String {
        let files = JsonFiles(self);
        serde_json::to_string(&files).expect("a cache is always valid JSON")
    }
}

/// Every entry in a cache, in the order they were added.
struct JsonFiles<'a>(&'a MarkerCache);

impl Serialize for JsonFiles<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            self.0
                .iter()
                .map(|(path, info)| (path_string(path), JsonFile::new(info))),
        )
    }
}

/// One entry in the cache: what's known about one file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonFile<'a> {
    read_only: bool,
    markers: JsonMarkers<'a>,
    aliases: Vec<Cow<'a, str>>,
    errors: &'a [ErrorDetails],
    #[serde(skip_serializing_if = "Option::is_none")]
    line_count: Option<usize>,
}

impl<'a> JsonFile<'a> {
    fn new(info: FileInfo<'a>) -> Self {
        Self {
            read_only: info.read_only,
            markers: JsonMarkers(info.markers),
            aliases: info
                .aliases
                .iter()
                .map(PathBuf::as_path)
                .map(path_string)
                .collect(),
            errors: info.errors,
            line_count: info.line_count,
        }
    }
}

/// A file's markers, by id: ids that are whole numbers first, in numeric
/// order, then the rest in the order they were found.
struct JsonMarkers<'a>(&'a Markers);

impl Serialize for JsonMarkers<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            js_object_keys(self.0)
                .into_iter()
                .map(|id| (id, JsonMarker::new(&self.0[id]))),
        )
    }
}

/// One marker: its checksums, its targets and its comment syntax.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonMarker<'a> {
    content_checksum: &'a str,
    self_checksum: &'a str,
    targets: JsonTargets<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment_start: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment_end: Option<&'a str>,
}

impl<'a> JsonMarker<'a> {
    fn new(marker: &'a Marker) -> Self {
        Self {
            content_checksum: marker.content_checksum.as_deref().unwrap_or("No checksum"),
            self_checksum: &marker.self_checksum,
            targets: JsonTargets(&marker.targets),
            comment_start: marker.comment_start.as_deref(),
            comment_end: marker.comment_end.as_deref(),
        }
    }
}

/// A marker's targets, by the line of each tag.
struct JsonTargets<'a>(&'a Targets);

impl Serialize for JsonTargets<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            self.0
                .iter()
                .map(|(line, target)| (line, JsonTarget(target))),
        )
    }
}

/// One target of a marker: where it points, whether that's local or remote,
/// and the checksum and declaration its tag gives.
struct JsonTarget<'a>(&'a Target);

impl Serialize for JsonTarget<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let kind = match self.0.kind {
            TargetType::Local => "local",
            TargetType::Remote => "remote",
        };
        serializer.collect_map([
            ("target", self.0.target.as_str()),
            ("type", kind),
            ("checksum", self.0.checksum.as_str()),
            ("declaration", self.0.declaration.as_str()),
        ])
    }
}

fn path_string(path: &Path) -> Cow<'_, str> {
    path.to_string_lossy()
}

#[cfg(test)]
mod tests;
