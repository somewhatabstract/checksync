# Contributing to `checksync`

🙇Thank you for your interest in contributing to this 📦.

Whether raising an issue, reviewing a pull request, or implementing a change, the participation of others is a wonderful 🎁. Read on to find out how you can get involved.

📖 Be sure to read our [Code of Conduct](CODE_OF_CONDUCT.md).

## 🛑 Bugs And Feature Requests

If you find a bug or want to make enhancements to the project, head on over to the [🔗Issues](https://github.com/somewhatabstract/checksync/issues) section and raise an issue. The issue templates will guide you in providing details that will help others help you.

## 💻 Code Changes

### ⓵ Making your first change

Look for bugs or feature requests with the [good first issue](https://github.com/somewhatabstract/checksync/issues?utf8=%E2%9C%93&q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) or [help wanted](https://github.com/somewhatabstract/checksync/issues?utf8=%E2%9C%93&q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22+) labels and have a go at implementing a change. Once your change is ready, you can submit a pull request.

### 🎬 Getting Started

To work in the `checksync` repository, follow these steps:

1. Clone the repository
   `git clone git@github.com:somewhatabstract/checksync.git`
2. Install [🔗mise](https://mise.jdx.dev/getting-started.html) and activate it in your shell. It manages the versions of Node, `pnpm` and Rust that we use.
3. In the repository, run `mise trust` and then `mise install` to install Node and `pnpm`
4. Run `pnpm install` to install the dependencies
5. If you're working on the Rust code, run `mise install` in the `rust` folder too. That installs the Rust version from `rust/rust-toolchain.toml`, which `mise` only sees from inside that folder.

You can now work on `checksync`. We prefer [🔗Visual Studio Code](https://code.visualstudio.com/) as our development environment (it's cross-platform and awesome), but please use what you feel comfortable with (we'll even forgive you for using vim).

### 🧪 Code Quality

#### Manual

We love code reviews. If there are open pull requests, please feel free to review them and provide feedback. Feedback is a gift and code reviews are often a bottleneck in getting new things released. Jump in, even if you don't know anything; you probably know more than you think.

💭**REMEMBER** Be kind and considerate. Folks are volunteering their time and code reviews are a moment of vulnerability where a criticism of the code can easily become a criticism of the individual that wrote it.

1. Take your time
2. Consider how you might receive the feedback you are giving if it were attached to code you wrote
3. Favor asking questions over prescribing solutions.

#### Automated

To ensure code quality, we use prettier, TypeScript, eslint, and jest. These are all executed when you submit a pull request to ensure contributions meet our code quality standards.

To execute these operations outside of a pull request, you can use `pnpm`.

- `pnpm typecheck`
- `pnpm eslint`
- `pnpm test` (or `pnpm test:unit` and `pnpm test:conformance` to run test categories separately)

If you make changes that change snapshots, you may need to run tests with the `-u` jest option and commit the updated snapshot files along with the rest of your contribution.

#### Conformance tests

`pnpm test:conformance` builds `checksync` and runs the real CLI over every folder in `__examples__`, in several scenarios (check-only, `--json`, `--update-tags --dry-run`, `--output-cache` and so on), plus a set of command-line cases such as `--help` and bad arguments. It compares what each run prints, its exit code, and any files it writes with the golden files in `__conformance__/examples` and `__conformance__/cli`. CI runs it on Linux, macOS and Windows as the "Integration tests" job.

When a case doesn't match, the output it got is written next to the golden file with `.actual` before the extension, and the difference is printed.

- **If the change in behavior is a mistake**, fix the code until the cases match again.
- **If the change is intended**, or you've added an example, run `pnpm test:conformance:update` to record the new output, then commit the updated golden files with your change. Check the diff before committing: every changed line is a change in what `checksync` does, and reviewers will read it that way.

Nothing updates the golden files automatically. The tests never change the examples themselves.

💭**REMEMBER** If you would like to contribute code changes to the project, first make sure there's a corresponding issue for the change you wish to make.

## 📦 Build And Publish

The repository is a workspace. The packages that we publish are in `packages`: `checksync`, which finds and starts the right binary, and one package with the binary for each platform. They always share one version. The binary's source is in `rust`. The JavaScript version in `src` isn't published anymore.

### Building what we publish

- **The binary:** run `cargo build --release` in the `rust` folder.
- **A package:** run `pnpm pack` in its folder to see what would be published. A platform package needs its binary copied into it first, and packing fails without it.

### Running what we publish

To run `checksync` as users do, through the launcher in `packages/checksync`, build the binary and copy it into the package for your computer, which is where the launcher looks for it. On macOS or Linux, from the root of the repository:

```shell
(cd rust && cargo build --release)
cp rust/target/release/checksync "packages/$(node -p 'process.platform + "-" + process.arch')/"
./packages/checksync/bin/checksync.js --version
```

On Windows, copy `rust/target/release/checksync.exe` into `packages/win32-x64` or `packages/win32-arm64`, then run `node packages/checksync/bin/checksync.js --version`.

Build and copy again after each change to the Rust code. If you're only working on the Rust code, you don't need the launcher: `cargo run -- --version` in the `rust` folder builds and runs it in one go.

### The JavaScript version

This is the old `checksync`. We only keep it as the reference that the [conformance tests](#conformance-tests) compare the Rust version with, and we'll remove it once the Rust version has replaced it. You only need it if you're changing those tests or looking into a difference between the two versions. Run it with `./bin/checksync.dev.js`, which doesn't need a build.

### Publishing

Releases use [changesets][1]. When a PR is merged, a release PR is created or updated with all the changes since the last release. Merging that PR updates the versions and the changelog, and publishes to npm:

1. On each platform, one job builds the binary and packs it, then installs and runs the packed files. One Mac does both kinds of Mac, and uses Rosetta to run the package for Intel.
2. If a platform fails, nothing is published.
3. Those same files are published, the platform packages first. npm scans every new version before anyone can install it, which can take 15 minutes or more, so `checksync` is only published once npm offers all the platform packages. The run doesn't wait for `checksync` itself, so it can take a while after the run before you can install the new version.
4. A GitHub release is created, with a tag such as `v12.0.0`.

npm only lets the release workflow publish from its `npm` environment, which GitHub only lets `main` use. Each package's settings on npm and the repository's environment settings on GitHub have these rules.

You can do the first step without a release, by running the "Trial install" workflow from the Actions tab.

If a release fails, look at the cause, then re-run it from its page on GitHub, which allows that for 30 days. "Re-run failed jobs" is quicker, as it keeps what's done, but "Re-run all jobs" works too. Either one publishes the packages that aren't on npm yet, and creates the GitHub release if there isn't one.

[1]:https://github.com/changesets/changesets/blob/main/README.md#documentation