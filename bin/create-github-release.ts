#!/usr/bin/env -S node -r @swc-node/register
/* eslint-disable no-console */

/**
 * Create the GitHub release of the version that the current commit released.
 *
 * It does nothing if the commit didn't change checksync's version, or if the
 * release exists. The commit gets a tag such as v12.0.0, unless that exists.
 *
 * The release says what checksync's changelog says about the version. This uses
 * GitHub's own command line tool, which has to be signed in, and needs the
 * commit before the current one too.
 */

import {execFileSync, spawnSync} from "child_process";

import getReleaseNotes from "../src/release/get-release-notes";

const git = (...args: ReadonlyArray<string>): string =>
    execFileSync("git", args, {encoding: "utf8"}).trim();

const versionAt = (commit: string): string =>
    JSON.parse(git("show", `${commit}:packages/checksync/package.json`))
        .version;

const version = versionAt("HEAD");
const tag = `v${version}`;

if (versionAt("HEAD^") === version) {
    console.log(`This commit didn't release ${tag}, an earlier one did.`);
} else if (spawnSync("gh", ["release", "view", tag]).status === 0) {
    console.log(`The release ${tag} exists already.`);
} else {
    const changelog = git("show", "HEAD:packages/checksync/CHANGELOG.md");
    const commit = git("rev-parse", "HEAD");
    const args = ["--title", tag, "--target", commit, "--notes-file", "-"];
    if (version.includes("-")) {
        args.push("--prerelease");
    }
    execFileSync("gh", ["release", "create", tag, ...args], {
        input: getReleaseNotes(changelog, version),
        stdio: ["pipe", "inherit", "inherit"],
    });
}
