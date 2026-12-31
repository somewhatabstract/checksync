#!/usr/bin/env -S node -r @swc-node/register
/* eslint-disable no-console */

/**
 * Create the GitHub release of the current version, unless it exists.
 *
 * Usage:
 *   create-github-release <commit>
 *
 * <commit>  The commit that was released. It gets a tag such as v12.0.0, unless
 *           that tag exists.
 *
 * The release says what checksync's changelog says about the version. This uses
 * GitHub's own command line tool, which has to be signed in.
 */

import {execFileSync, spawnSync} from "child_process";
import fs from "fs";
import path from "path";

import getReleaseNotes from "../src/release/get-release-notes";

const [commit] = process.argv.slice(2);
if (!commit) {
    console.error("Usage: create-github-release <commit>");
    process.exit(1);
}

const folder = path.join(__dirname, "..", "packages", "checksync");
const {version} = JSON.parse(
    fs.readFileSync(path.join(folder, "package.json"), "utf8"),
);
const tag = `v${version}`;

if (spawnSync("gh", ["release", "view", tag]).status === 0) {
    console.log(`The release ${tag} exists already.`);
} else {
    const changelog = fs.readFileSync(
        path.join(folder, "CHANGELOG.md"),
        "utf8",
    );
    const args = ["--title", tag, "--target", commit, "--notes-file", "-"];
    if (version.includes("-")) {
        args.push("--prerelease");
    }
    execFileSync("gh", ["release", "create", tag, ...args], {
        input: getReleaseNotes(changelog, version),
        stdio: ["pipe", "inherit", "inherit"],
    });
}
