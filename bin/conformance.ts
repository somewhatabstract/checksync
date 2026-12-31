#!/usr/bin/env -S node -r @swc-node/register
/* eslint-disable no-console */

/**
 * Run checksync over every example and command-line case, and compare the
 * results against golden files.
 *
 * Usage:
 *   conformance [--update]
 *
 * --update   Record the current output as the new golden files.
 *
 * It runs the release build of checksync, so build that first.
 */

import fs from "fs";
import path from "path";
import {spawnSync} from "child_process";

import getExamples from "../src/conformance/get-examples";
import getConformanceCases from "../src/conformance/get-conformance-cases";
import runChecksync from "../src/conformance/run-checksync";
import normalizeOutput from "../src/conformance/normalize-output";
import formatJsonOutput from "../src/conformance/format-json-output";
import normalizeCache from "../src/conformance/normalize-cache";
import formatTranscript from "../src/conformance/format-transcript";
import checkGolden from "../src/conformance/check-golden";
import getActualPath from "../src/conformance/get-actual-path";
import {CLI_CASES} from "../src/conformance/constants";
import createScratchRoot from "../src/conformance/create-scratch-root";
import snapshotFiles from "../src/conformance/snapshot-files";
import formatFileChanges from "../src/conformance/format-file-changes";
import {NormalizeOptions, RunResult} from "../src/conformance/types";

const ROOT_DIR = path.join(__dirname, "..");
const GOLDEN_DIR = path.join(ROOT_DIR, "__conformance__");
// Cargo takes a relative CARGO_TARGET_DIR from the folder it runs in.
const TARGET_DIR = path.resolve(
    ROOT_DIR,
    "rust",
    process.env.CARGO_TARGET_DIR || "target",
);
const CHECKSYNC = path.join(
    TARGET_DIR,
    "release",
    process.platform === "win32" ? "checksync.exe" : "checksync",
);

/**
 * Check or record one golden file, reporting a failure.
 *
 * @returns Whether the check failed.
 */
const checkAndReport = (
    goldenPath: string,
    content: string,
    update: boolean,
): boolean => {
    const outcome = checkGolden(goldenPath, content, update);
    if (outcome === "match" || outcome === "updated") {
        return false;
    }
    console.error(`${outcome}: ${path.relative(ROOT_DIR, goldenPath)}`);
    if (outcome === "mismatch") {
        // Show the difference, since CI logs are all we see there.
        spawnSync(
            "git",
            ["diff", "--no-index", "--", goldenPath, getActualPath(goldenPath)],
            {stdio: "inherit"},
        );
    }
    return true;
};

const main = (argv: ReadonlyArray<string>): number => {
    if (!fs.existsSync(CHECKSYNC)) {
        console.error(
            "There's no checksync to run. Build it first, with " +
                "`cargo build --release` in the rust folder.",
        );
        return 1;
    }
    const update = argv.includes("--update");
    // checksync reports paths, including its own launch string, relative to
    // its working directory, so what gets normalized depends on where it ran.
    const getNormalizeOptions = (cwd: string): NormalizeOptions => ({
        rootDir: cwd,
        launchString: path.relative(cwd, CHECKSYNC),
        pathSeparator: path.sep,
    });
    const allCases = [
        ...getConformanceCases(
            getExamples(path.join(ROOT_DIR, "__examples__")),
        ),
        ...CLI_CASES,
    ];

    let failures = 0;
    for (const testCase of allCases) {
        // Each golden file the case checks, with what it should hold.
        const goldens: Array<[string, string]> = [];
        // A case that writes files runs in a scratch copy of its example, so
        // that the committed example is never changed.
        const scratchRoot =
            testCase.scratchExample == null
                ? null
                : createScratchRoot(ROOT_DIR, testCase.scratchExample);
        const cwd = path.join(scratchRoot ?? ROOT_DIR, testCase.cwd ?? "");
        const cachePath =
            testCase.cacheFile == null
                ? null
                : path.join(cwd, testCase.cacheFile);
        if (cachePath != null) {
            // checksync doesn't create the directory, and a stale cache
            // must not be mistaken for this run's output.
            fs.mkdirSync(path.dirname(cachePath), {recursive: true});
            fs.rmSync(cachePath, {force: true});
        }
        const normalizeOptions = getNormalizeOptions(cwd);
        let result: RunResult;
        let fileChanges: string | null = null;
        try {
            const before =
                scratchRoot == null ? null : snapshotFiles(scratchRoot);
            result = runChecksync(CHECKSYNC, testCase.args, cwd);
            if (scratchRoot != null && before != null) {
                fileChanges = formatFileChanges(
                    before,
                    snapshotFiles(scratchRoot),
                );
            }
        } finally {
            if (scratchRoot != null) {
                fs.rmSync(scratchRoot, {recursive: true, force: true});
            }
        }
        const stdout = normalizeOutput(result.stdout, normalizeOptions);
        const transcript = formatTranscript(testCase, {
            exitCode: result.exitCode,
            // JSON output is compared structurally, and text byte for byte.
            stdout: testCase.jsonOutput ? formatJsonOutput(stdout) : stdout,
            stderr: normalizeOutput(result.stderr, normalizeOptions),
        });
        const goldenBase = path.join(GOLDEN_DIR, testCase.id);
        goldens.push([`${goldenBase}.txt`, transcript]);
        if (fileChanges != null) {
            goldens.push([`${goldenBase}.files.txt`, fileChanges]);
        }

        if (cachePath != null) {
            const cache = fs.existsSync(cachePath)
                ? normalizeCache(
                      fs.readFileSync(cachePath, "utf8"),
                      normalizeOptions,
                  )
                : "No cache file was written.\n";
            goldens.push([`${goldenBase}.json`, cache]);
        }

        // Every golden file is checked, so that each mismatch is shown.
        const caseFailed = goldens
            .map(([goldenPath, content]) =>
                checkAndReport(goldenPath, content, update),
            )
            .includes(true);
        if (caseFailed) {
            failures++;
        }
    }

    if (failures > 0) {
        console.error(
            `\n${failures} case(s) failed. Mismatched output was ` +
                "written next to each one with `.actual` before its " +
                "extension. If the change is intended, run " +
                "`pnpm test:conformance:update` to record it.",
        );
        return 1;
    }
    console.log(
        update
            ? `Golden files updated for ${allCases.length} cases.`
            : `All ${allCases.length} cases match.`,
    );
    return 0;
};

process.exitCode = main(process.argv.slice(2));
