import removeJsonField from "./remove-json-field";
import {ConformanceCase, IntentionalDifference} from "./types";

/**
 * The fixture folder, relative to the repository root, for configuration
 * files that can't be loaded, along with one that can.
 */
const BAD_CONFIG_DIR = "__conformance__/fixtures/bad-config";

/**
 * The fixture folder, relative to the repository root, for finding a
 * configuration file.
 *
 * Each case finds a root marker within its fixture, so the repository's
 * configuration isn't used. Each tagged file holds lone sync-ends in comment
 * styles that only one configuration recognises, so which error appears, if
 * any, shows which configuration was used. The path in the error shows which
 * folder checksync changed to.
 */
const DISCOVERY_DIR = "__conformance__/fixtures/config-discovery";

/**
 * The fixture folder, relative to the repository root, for combining a
 * configuration file with arguments.
 */
const MERGING_DIR = "__conformance__/fixtures/config-merging";

/**
 * The fixture folder, relative to the repository root, for running with no
 * paths from below the folder that holds the configuration file.
 */
const NO_PATHS_BELOW_CONFIG_DIR =
    "__conformance__/fixtures/no-paths-below-config";

/**
 * The fixture folder, relative to the repository root, for checking single
 * files that link to each other.
 *
 * `a.txt` links to `b.txt` and `c.txt`. Its own tag for `b.txt` is right but
 * `b.txt`'s tag back to it is wrong, so that mismatch shows only when
 * `b.txt` is checked. Its own tag for `c.txt` is wrong, so that mismatch
 * shows only when `a.txt` is checked.
 */
const SINGLE_FILE_DIR = "__conformance__/fixtures/single-file";

/**
 * Cases that cover the command-line surface rather than any one example.
 *
 * These run from the repository root, like the example cases, unless they
 * set a working directory. Each passes as few files as it can, so that the
 * result shows how the arguments and configuration were handled.
 */
export const CLI_CASES: ReadonlyArray<ConformanceCase> = [
    {id: "cli/help", args: ["--help"]},
    {id: "cli/help-short-alias", args: ["-h"]},
    {id: "cli/help-question-mark-alias", args: ["-?"]},
    {id: "cli/version", args: ["--version"]},
    {
        id: "cli/unknown-option",
        args: ["--not-an-option", "__examples__/correct_checksums/**"],
    },
    {
        id: "cli/invalid-choice",
        args: ["--migrate", "bogus", "__examples__/correct_checksums/**"],
    },
    {
        id: "cli/conflicting-options",
        args: [
            "--output-cache",
            ".conformance-output/conflicting-options.cache.json",
            "--update-tags",
            "__examples__/correct_checksums/**",
        ],
        // Recorded so that a cache written before the conflict is caught.
        cacheFile: ".conformance-output/conflicting-options.cache.json",
    },
    {
        id: "cli/multiple-roots",
        // Each folder has its own root marker, and both hold files at the same
        // paths from their root. The first folder's files have mismatched
        // checksums, so the second folder's are seen as the same files and the
        // run stops.
        args: ["one", "two"],
        cwd: "__conformance__/fixtures/multiple-roots",
        // The error is followed by a stack trace.
        stderrFirstLineOnly: true,
    },
    {
        id: "cli/no-paths",
        // With no paths, every file below the working directory is checked.
        // The fixture has its own configuration, without include globs, so
        // the repository's isn't found and the default applies.
        args: [],
        cwd: "__conformance__/fixtures/no-paths",
    },
    {
        id: "cli/no-paths-below-config",
        // The configuration is found in the folder above, which becomes the
        // working directory, but only files below the starting folder are
        // checked. The broken file beside the configuration shows if it isn't.
        args: [],
        cwd: `${NO_PATHS_BELOW_CONFIG_DIR}/sub`,
    },
    {
        id: "cli/no-paths-config-elsewhere",
        // The configuration is in a folder beside the starting folder, so
        // everything below the configuration's folder is checked instead,
        // which the broken file there shows. The configuration's exclude
        // globs still apply, so the broken file they exclude isn't reported.
        args: ["--config", "../../no-paths-below-config/.checksyncrc.json"],
        cwd: "__conformance__/fixtures/no-paths/sub",
    },
    {
        id: "cli/no-paths-cwd-option",
        args: ["--cwd", `${NO_PATHS_BELOW_CONFIG_DIR}/sub`],
    },
    {id: "cli/no-matching-files", args: ["__examples__/does_not_exist/**"]},
    {
        id: "cli/no-matching-files-json",
        args: ["--json", "__examples__/does_not_exist/**"],
        jsonOutput: true,
    },
    {
        id: "cli/bad-config-malformed-json",
        args: ["--config", "malformed.json", "no-tags.txt"],
        cwd: BAD_CONFIG_DIR,
        // After naming the file, the error passes on the JSON parser's message
        // and a stack trace.
        stderrFirstLineOnly: true,
    },
    {
        id: "cli/bad-config-wrong-type",
        args: ["--config", "wrong-type.json", "no-tags.txt"],
        cwd: BAD_CONFIG_DIR,
    },
    {
        id: "cli/bad-config-unknown-option",
        args: ["--config", "unknown-option.json", "no-tags.txt"],
        cwd: BAD_CONFIG_DIR,
    },
    {
        id: "cli/bad-config-top-level-array",
        args: ["--config", "array.json", "no-tags.txt"],
        cwd: BAD_CONFIG_DIR,
    },
    {
        id: "cli/bad-config-missing-file",
        args: ["--config", "missing.json", "no-tags.txt"],
        cwd: BAD_CONFIG_DIR,
        // After naming the file, the error passes on the system's message.
        stderrFirstLineOnly: true,
    },
    {
        id: "cli/config-relative-path-elsewhere",
        // A relative path to a config in another folder is opened before
        // changing to that folder, and globs then resolve from there.
        args: ["--config", `${BAD_CONFIG_DIR}/valid.json`, "no-tags.txt"],
    },
    {
        id: "cli/config-discovery-beside-root-marker",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/beside-marker/sub`,
    },
    {
        id: "cli/config-discovery-without-extension",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/rc-without-extension/sub`,
    },
    {
        id: "cli/config-discovery-closest",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/closest/a/b`,
    },
    {
        id: "cli/config-discovery-without-extension-wins",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/both-names/sub`,
    },
    {
        id: "cli/config-discovery-closest-across-names",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/closest-across-names/a/b/c`,
    },
    {
        id: "cli/config-discovery-root-marker-beats-closer",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/marker-beats-closer/sub/deeper`,
    },
    {
        id: "cli/config-discovery-default-root-marker",
        args: ["**/*.txt"],
        cwd: `${DISCOVERY_DIR}/root-marker-option/sub`,
    },
    {
        id: "cli/config-discovery-root-marker-option",
        args: ["--root-marker", "marker.txt", "**/*.txt"],
        cwd: `${DISCOVERY_DIR}/root-marker-option/sub`,
    },
    {
        id: "cli/config-discovery-no-config",
        args: ["--no-config", "**/*.txt"],
        cwd: `${DISCOVERY_DIR}/beside-marker/sub`,
    },
    {
        id: "cli/config-discovery-explicit-config-wins",
        args: ["--config", "../.checksyncrc.json", "**/*.txt"],
        cwd: `${DISCOVERY_DIR}/root-marker-option/sub`,
    },
    {
        id: "cli/config-discovery-cwd-option",
        args: ["--cwd", `${DISCOVERY_DIR}/beside-marker/sub`, "**/*.txt"],
    },
    {
        id: "cli/config-merging-config-only",
        args: ["**/*.txt"],
        cwd: `${MERGING_DIR}/options`,
    },
    {
        id: "cli/config-merging-comments-argument",
        args: ["--comments", "//", "**/*.txt"],
        cwd: `${MERGING_DIR}/options`,
    },
    {
        id: "cli/config-merging-ignore-argument",
        args: ["--ignore", "nothing/**", "**/*.txt"],
        cwd: `${MERGING_DIR}/options`,
    },
    {
        id: "cli/config-merging-migration-mode-from-config",
        args: ["source.txt"],
        cwd: `${MERGING_DIR}/migration`,
    },
    {
        id: "cli/config-merging-migration-mode-argument",
        args: ["--migrate", "missing", "source.txt"],
        cwd: `${MERGING_DIR}/migration`,
    },
    {
        id: "cli/config-merging-migration-mode-without-config",
        // Mappings only come from a configuration, so nothing is migrated.
        args: ["--no-config", "--migrate", "all", "source.txt"],
        cwd: `${MERGING_DIR}/migration`,
    },
    {
        // A baseline for the other single-file cases.
        id: "cli/single-file-in-sync",
        args: ["__examples__/correct_checksums/a.js"],
    },
    {
        id: "cli/single-file-own-tags-broken",
        args: ["__examples__/checksums_need_updating/unsymlinked/a.js"],
    },
    {
        // A literal path, where the no-matching-files cases use a glob.
        id: "cli/single-file-missing",
        args: ["__examples__/correct_checksums/missing.js"],
    },
    {
        id: "cli/single-file-linked-file-broken",
        // Only the given file's own tags are checked, so the broken tag that
        // points back at it from b.txt isn't reported (see #2320).
        args: ["a.txt"],
        cwd: SINGLE_FILE_DIR,
    },
    {
        id: "cli/single-file-linked-file-given",
        args: ["b.txt"],
        cwd: SINGLE_FILE_DIR,
    },
    {
        id: "cli/single-file-both-files-given",
        args: ["a.txt", "b.txt"],
        cwd: SINGLE_FILE_DIR,
    },
    {
        id: "cli/single-file-autofix",
        // Only the given file is fixed, not the files it links to.
        args: [
            "--update-tags",
            "__examples__/checksums_need_updating/unsymlinked/a.js",
        ],
        scratchExample: "checksums_need_updating",
    },
];

/**
 * The ways checksync 12 deliberately differs from the output that the golden
 * files record, each removed from every run's result before it's compared.
 *
 * Each entry is a decision, so it names the issue that made it, and the
 * implementation that differs has its own tests of what it does instead.
 */
export const INTENTIONAL_DIFFERENCES: ReadonlyArray<IntentionalDifference> = [
    {
        description:
            "The Rust checksync starts stderr with the version and platform " +
            "it runs as, such as `checksync 12.0.0 (linux-x64)`, so that a " +
            "stale or wrong-platform binary is plain to see (#2626).",
        remove: (result) => ({
            ...result,
            stderr: result.stderr.replace(
                /^checksync \d+\.\d+\.\d+\S* \([^()\s]+\)\r?\n/,
                "",
            ),
        }),
    },
    {
        description:
            "The Rust checksync's `--json` output names the platform it " +
            "runs as in a top-level `platform` field (#2626).",
        remove: (result) => ({
            ...result,
            stdout: removeJsonField(result.stdout, "platform"),
        }),
    },
    {
        description:
            "The Rust checksync's help describes `--print-config`, " +
            "`--progress`, `--root` (#2315) and the `progress` and `root` " +
            "configuration keys, which it adds, each as a block of lines that ends in a blank line.",
        remove: (result) => ({
            ...result,
            stdout: result.stdout.replace(
                /^ {4}(?:--print-config|--progress|--root|progress|root) {2,}.*\r?\n(?: {10,}.*\r?\n)*\r?\n/gm,
                "",
            ),
        }),
    },
    {
        description:
            "The Rust checksync's help says that config discovery looks in " +
            "the `--root` folder first, and that `--root` and " +
            "`--root-marker` each override both `root` and `rootMarker`, " +
            "each as a line followed by a blank line (#2802).",
        remove: (result) => ({
            ...result,
            stdout: result.stdout.replace(
                /^(?: {23}If --root is given, that folder is searched first\.|--root and --root-marker each override both root and rootMarker\.)\r?\n\r?\n/gm,
                "",
            ),
        }),
    },
    {
        description:
            "The Rust checksync also reads a configuration file named " +
            "`checksync.json`, after `.checksyncrc` and `.checksyncrc.json`, " +
            "so its `--help` lists that name too (#2618).",
        remove: (result) => ({
            ...result,
            stdout: result.stdout.replace(
                /^( {27}\.checksyncrc\.json\r?\n) {27}checksync\.json\r?\n/m,
                "$1",
            ),
        }),
    },
];
