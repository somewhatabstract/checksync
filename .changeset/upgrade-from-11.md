---
"checksync": major
---

Upgrading from version 11:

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
