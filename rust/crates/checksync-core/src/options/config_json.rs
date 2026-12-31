//! Writing a run's settings as a configuration file.

use std::path::Path;

use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value, json};

use super::{AutoFix, Options};
use crate::json_text::indented_json;
use crate::node_path::node_relative;
use crate::relative_path::DEFAULT_ROOT_MARKER;

impl Options {
    /// Returns these settings as the JSON of a configuration file that gives
    /// them all.
    ///
    /// `run_folder` is the absolute path of the folder the run works in,
    /// which a configuration file saved there would also be in. The keys are
    /// the configuration file's, so the JSON can be saved as one: the root
    /// folder is given relative to `run_folder`, the root marker is given
    /// when there's no root folder, and the migration is given when there's
    /// one, with each replacement's prefixes grouped together. Each list
    /// gives each of its items once, and the root folder's path uses `/`
    /// between folders on every platform. The JSON is indented by four
    /// spaces.
    #[must_use]
    pub fn to_config_json(&self, run_folder: &Path) -> String {
        let mut config = Map::new();
        config.insert("includeGlobs".into(), json!(unique(&self.include_globs)));
        config.insert("excludeGlobs".into(), json!(unique(&self.exclude_globs)));
        config.insert("ignoreFiles".into(), json!(unique(&self.ignore_files)));
        config.insert("comments".into(), json!(unique(&self.comments)));
        config.insert("allowEmptyTags".into(), json!(self.allow_empty_tags));
        if let Some(root) = &self.root {
            let relative = node_relative(run_folder, run_folder, root);
            let relative = if relative.as_os_str().is_empty() {
                ".".to_owned()
            } else {
                relative
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/")
            };
            config.insert("root".into(), json!(relative));
        } else {
            let marker = self.root_marker.as_deref().unwrap_or(DEFAULT_ROOT_MARKER);
            config.insert("rootMarker".into(), json!(marker));
        }
        config.insert("json".into(), json!(self.json));
        config.insert("autoFix".into(), json!(self.auto_fix != AutoFix::Off));
        config.insert("dryRun".into(), json!(self.auto_fix == AutoFix::DryRun));
        config.insert("progress".into(), json!(self.progress));
        if let Some(migration) = &self.migration {
            let mut prefixes_by_target: IndexMap<&str, Vec<&str>> = IndexMap::new();
            for (prefix, target) in &migration.mappings {
                prefixes_by_target.entry(target).or_default().push(prefix);
            }
            let mappings: Vec<Value> = prefixes_by_target
                .into_iter()
                .map(|(to, from)| json!({"to": to, "from": from}))
                .collect();
            config.insert(
                "migration".into(),
                json!({"mode": migration.mode, "mappings": mappings}),
            );
        }
        indented_json(&Value::Object(config))
    }
}

/// Returns the items of a list, each once, in the order first given.
fn unique(items: &[String]) -> Vec<&str> {
    let unique: IndexSet<&str> = items.iter().map(String::as_str).collect();
    unique.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use indexmap::IndexMap;
    use serde_json::{Value, json};

    use crate::migration::{MigrationMode, MigrationOptions};
    use crate::options::Options;

    /// Returns an absolute folder, which needn't exist.
    fn run_folder() -> PathBuf {
        std::env::temp_dir().join("run")
    }

    /// Returns `options` as the JSON value of a configuration file.
    fn config(options: &Options) -> Value {
        serde_json::from_str(&options.to_config_json(&run_folder())).unwrap()
    }

    #[test]
    fn gives_every_default_setting() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(
            result,
            json!({
                "includeGlobs": ["**"],
                "excludeGlobs": [],
                "ignoreFiles": [".gitignore"],
                "comments": ["#", "//", "{/*"],
                "allowEmptyTags": false,
                "rootMarker": "package.json",
                "json": false,
                "autoFix": false,
                "dryRun": false,
                "progress": "auto",
            })
        );
    }

    #[test]
    fn indents_by_four_spaces() {
        // Arrange
        let options = Options::new(Vec::new());

        // Act
        let result = options.to_config_json(&run_folder());

        // Assert
        assert!(
            result.starts_with("{\n    \"includeGlobs\": [\n        \"**\"\n"),
            "{result}"
        );
    }

    #[test]
    fn gives_the_root_marker_configured() {
        // Arrange
        let options = Options::new(Vec::new()).with_root_marker(Some(".git".to_owned()));

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(result["rootMarker"], ".git");
    }

    #[test]
    fn gives_the_root_folder_relative_to_the_run_folder() {
        // Arrange
        let options = Options::new(Vec::new()).with_root(Some(run_folder().join("lib")));

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(
            (&result["root"], result.get("rootMarker")),
            (&json!("lib"), None)
        );
    }

    #[test]
    fn gives_the_run_folder_as_the_root_folder_as_a_dot() {
        // Arrange
        let options = Options::new(Vec::new()).with_root(Some(run_folder()));

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(result["root"], ".");
    }

    #[test]
    fn gives_a_dry_run_as_fixing_tags_without_writing() {
        // Arrange
        let options = Options::new(Vec::new()).with_update_tags(true, true);

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(
            (&result["autoFix"], &result["dryRun"]),
            (&json!(true), &json!(true))
        );
    }

    #[test]
    fn gives_fixing_tags_without_a_dry_run() {
        // Arrange
        let options = Options::new(Vec::new()).with_update_tags(true, false);

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(
            (&result["autoFix"], &result["dryRun"]),
            (&json!(true), &json!(false))
        );
    }

    #[test]
    fn groups_the_prefixes_of_each_migration_target() {
        // Arrange
        let options = Options {
            migration: Some(MigrationOptions {
                mode: MigrationMode::All,
                mappings: IndexMap::from([
                    ("a/".to_owned(), "https://x/".to_owned()),
                    ("b/".to_owned(), "https://y/".to_owned()),
                    ("c/".to_owned(), "https://x/".to_owned()),
                ]),
            }),
            ..Options::new(Vec::new())
        };

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(
            result["migration"],
            json!({
                "mode": "all",
                "mappings": [
                    {"to": "https://x/", "from": ["a/", "c/"]},
                    {"to": "https://y/", "from": ["b/"]},
                ],
            })
        );
    }

    #[test]
    fn gives_each_item_of_a_list_once() {
        // Arrange
        let mut options = Options::new(vec!["a/**".into(), "b".into(), "a/**".into()]);
        options.comments = vec!["//".into(), "//".into()];

        // Act
        let result = config(&options);

        // Assert
        assert_eq!(
            (&result["includeGlobs"], &result["comments"]),
            (&json!(["a/**", "b"]), &json!(["//"]))
        );
    }
}
