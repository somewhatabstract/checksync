# checksync

## 12.0.0-next.2

### Major Changes

- 903e23e: Upgrading from version 11:

    - **`--use-cache`, `--from-cache` and `-f` are gone.** Run checksync without them. A full run is fast enough that it doesn't need a cache. `--output-cache` still works.
    - **Install checksync if you run it often.** It's fast enough that `npx checksync` or `pnpm dlx checksync` can take longer than the check itself when it isn't installed.
    - **stderr now starts with a version line**, such as `checksync 12.0.0 (linux-x64)`. The `--json` report has a new `platform` field.
    - **In GitHub Actions, each problem is also written to stdout as an annotation**, so that it shows beside its line in the pull request. This doesn't happen with `--json`.
    - **A few unusual globs match differently.** For example, `x/**` no longer matches `x` itself.
    - **The wording of some errors has changed.** Exit codes keep their meanings.
    - **Intel Macs still work, but a future major version is likely to drop them.**

    There are new options too:

    - `--root <folder>`, and `root` in a configuration file, set the folder that tag paths are relative to.
    - `--print-config` shows the settings that checksync would use, as JSON.
    - A configuration file can also be named `checksync.json`.

    [Every difference from version 11](https://github.com/somewhatabstract/checksync/issues/2620#issuecomment-8027156956) is listed on GitHub.

### Patch Changes

- a0e4b42: When `--use-cache`, `--from-cache` or `-f` is given, say that version 12 removed it and that a full run does not need it

## 12.0.0-next.1

### Minor Changes

- c9c68e3: Add `--progress`, and the matching `progress` setting in the configuration file, to choose what checksync shows in a terminal while it's working. `auto`, the default, shows a crab for as long as there's work to do. `🦀` shows a crab that takes its time, and `none` shows nothing.

## 12.0.0-next.0

### Major Changes

- 9629f48: checksync is now a program written in Rust, which is much faster. The `checksync` package installs the binary for your computer, from an optional `@checksync/<os>-<cpu>` package, and starts it. There are binaries for Linux, macOS and Windows, each for x64 and arm64. If your install leaves out optional packages, checksync says so and exits with code 5.

    The JavaScript API (`checkSync` and `loadConfigurationFile`) is gone. Run the `checksync` command instead, with `--json` for output that a program can read.

### Patch Changes

- b976b9b: Remove the unused `lineCount` of each file from the output of `--output-cache`

## 11.1.0

### Minor Changes

- 0453a85: With `--json` and `--update-tags`, the JSON report has a `fixed` list naming the files that were rewritten

### Patch Changes

- 8b926de: Find the configuration file when checksync runs in the folder it is installed in
- c4f7da6: Fix mistakes in the `--help` text: the example configuration is now valid JSON, `--comments` shows its real default (`//`, `#` and `{/*`), and misnamed options and garbled sentences are corrected
- 272ca4f: With `--json` and `--update-tags`, the fix lines, the dry-run notice and the verbose auto-fix note are no longer written to stdout ahead of the JSON report (other `--verbose` lines still are)
- 5be94cb: Autofix (`--update-tags`) now keeps each line's own line ending, rather than rewriting the whole file with `\n`. Lines it doesn't change are written back byte for byte, and a file without a final line break still has none unless its last line is deleted (#665).
- 6f52705: Configuration files now accept any relative path or glob in `includeGlobs`, `excludeGlobs` and `ignoreFiles`, such as `**/*.js`, `x/**` or `src/`. Before, wildcards inside a name, one-letter names and trailing slashes failed validation. Only paths that start with `/`, and empty strings, are refused now.
- 0c42d33: With `--verbose`, a file being auto-fixed now says "File has errors; applying auto-fix" instead of wrongly saying it was skipping the fix

## 11.0.3

### Patch Changes

- 728dd5c: Fix three problems loading a configuration file:

    - A configuration that fails schema validation now says what is wrong instead of exiting with no message.
    - A configuration whose top level isn't a JSON object, such as `[]`, is now rejected instead of being treated as empty.
    - A relative `--config` path to a file in another folder now works; it was being opened again after changing to that folder.

- 3d467ac: Fix running checksync with no include paths. It now checks every file below the current working directory, as the help says, instead of failing with "No matching files". That includes the folder given by `--cwd`, and still holds when a configuration file is found in a folder above.
- e4aa2ac: Report a clear error when files from more than one root are checked in the same run, instead of "File has already been drained to the output sink".

## 11.0.2

### Patch Changes

- a7626e7: Treat marker ids such as `constructor`, `toString` and `__proto__` like any other id, instead of reporting a stray error and failing to parse the file
- 65e831e: Fix a crash when an ignore file's folder name is the start of a sibling folder's name, such as `src/.gitignore` next to `src-utils/`

## 11.0.1

### Patch Changes

- 5346398: Read files the way checksync did before 11.0.0, so U+2028 and U+2029 inside a tagged block no longer change its checksum on Node.js 24

## 11.0.0

### Major Changes

- 7d72f72: Require Node.js 24 or later; Node.js 20 and 22 are no longer supported. Also update to ancesdir 8, which caches root marker lookups far better and speeds up runs over large repositories.

### Patch Changes

- 04ef5b3: Speed up parsing by compiling the sync-tag regular expressions once per parser instead of on every line

## 10.0.2

### Patch Changes

- 02470da: Update to use latest ancesdir and the `closesdir` function

## 10.0.1

### Patch Changes

- 6d5e95b: Checksync no longer follows symlinks when doing glob searches

## 10.0.0

### Major Changes

- 8c53b2c: Removed the `includeDotPaths` config option and associated argument. It was a mistake. If you need a path that starts with a `.` to be included, explicitly list it in the `includeGlobs` configuration or the paths passed to the CLI command.

## 9.0.1

### Patch Changes

- aa181d4: Fix --help

## 9.0.0

### Major Changes

- 4066145: Include dot paths when parsing include globs. This is a breaking change as this is turned on by default. To turn off, use the `--includeDotPaths=false` or explicitly set `includeDotPaths` in your config file.

### Minor Changes

- 38b0cbe: Fix bug with output sink and improve error messaging when root marker cannot be found

### Patch Changes

- c243766: Allow color output to be disabled using NO_COLOR=1 or FORCE_COLOR=0

## 8.0.1

### Patch Changes

- 2d2a9ad: Handle symlinks in a deterministic manner so that remote tag checksums are stable

## 8.0.0

### Major Changes

- 4b044fb: Add support for self-hashed tags with remote targets
- 2e87ab4: Add support for migrating any tag that matches a migration rule
- f8fd741: Add support for migrations and migrating tags that don't have return tags pointing to them

### Patch Changes

- 23439ea: Update to TypeScript 5.7.3
- f8fd741: Add support for iterator helpers per the proposal
- ecd9da4: Moving to pnpm instead of yarn
- e2f8b09: Add ability to parse markers to a JSON file and then use that file as input to future runs
- d784980: Rework error generation to make code a little more manageable

## 7.0.1

### Patch Changes

- 2d2d6a4: Fix --help and --version

## 7.0.0

### Major Changes

- 6ed7f08: This fixes an issue where default argument values would override explicit configuration. This was unintentional; only explicitly provided argument values should override configuration. Since some folks may be relying on this broken behaviour, this is a major update. As part of this fix, argument parsing is now handled by yargs instead of minimist

## 6.0.2

### Patch Changes

- e20347a: Fix --allowEmptyTags arg and update help.

## 6.0.1

### Patch Changes

- e996820: Add support for empty tags. This is a non-breaking change. The configuration must be updated to allow this.

## 6.0.0

### Major Changes

- 3b4b35d: - Node 20 or higher required. Support for Node 16 and Node 18 is deprecated.
    - Eslint updated to version 9. For maintainers of this repo, this means some rules aren't working properly as they don't yet support the new flat configuration format of Eslint 9. See the configuration file for details.
    - Babel, jest, typescript, and various other dependencies have been updated to their latest versions.
    - Security vulnerabilities have been addressed with resolutions (https://github.com/somewhatabstract/checksync/security/dependabot/17, https://github.com/somewhatabstract/checksync/security/dependabot/18)

## 5.0.5

### Patch Changes

- 5273520: Update dependencies

## 5.0.4

### Patch Changes

- c7e3562: Fix engines

## 5.0.3

### Patch Changes

- 003a91a: Fix rollup config to bundle deps

## 5.0.2

### Patch Changes

- 7654f97: Add publishConfig

## 5.0.1

### Patch Changes

- 52ddefd: Updating some things to get automated changeset release working

## 5.0.0

### Major Changes

- 6b561be: Migrate to TypeScript

    Although there are no functional changes here, we are bumping the major version since changing our static types are provided from Flow to TypeScript could break some folks development setups.

- 14bbc5f: Working directory updates
    - The location of the configuration file is now used as the current working directory, if a configuration file is used. This means that globs are resolved relative to the configuration file, not the current working directory of the process launching checksync, which makes for a more deterministic behavior for
      folks trying to define and use their config files.
    - A `--cwd` argument has been added for specifying the working directory in cases where a configuration file is not used, or the configuration file discover needs to start in a place other than where checksync is invoked. If a configuration file is loaded, the location of that file takes precedence.
- 95d1a29: Update gitignore support to support full range of syntax. We now use the [`ignore`](https://www.npmjs.com/package/ignore) package to support the gitignore file syntax. New verbose logging has been added to help debug ignore file issues, too.

### Patch Changes

- 9534465: Improved console output to make things easier to read/scan
