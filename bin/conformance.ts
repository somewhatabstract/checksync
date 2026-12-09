#!/usr/bin/env -S node -r @swc-node/register
/* eslint-disable no-console */

/**
 * Run checksync over every example and command-line case, and compare the
 * results against golden files.
 *
 * Usage:
 *   conformance [--update] [--launcher <executable>]
 *               [--allowlist <file> [--all]]
 *
 * --update     Record the current output as the new golden files.
 * --launcher   Run this executable instead of the Node implementation, e.g.
 *              to check another implementation against the same goldens.
 * --allowlist  Run only the cases this file lists, one id per line, for an
 *              implementation that doesn't pass every case yet.
 * --all        With --allowlist, run every case, but fail only for the
 *              listed ones, and list the cases that match but aren't listed
 *              yet.
 */

import fs from "fs";
import path from "path";
import {spawnSync} from "child_process";

import getExamples from "../src/conformance/get-examples";
import getConformanceCases from "../src/conformance/get-conformance-cases";
import runChecksync from "../src/conformance/run-checksync";
import removeIntentionalDifferences from "../src/conformance/remove-intentional-differences";
import normalizeOutput from "../src/conformance/normalize-output";
import formatJsonOutput from "../src/conformance/format-json-output";
import normalizeCache from "../src/conformance/normalize-cache";
import formatTranscript from "../src/conformance/format-transcript";
import checkGolden from "../src/conformance/check-golden";
import getActualPath from "../src/conformance/get-actual-path";
import {CLI_CASES} from "../src/conformance/constants";
import createScratchRoot from "../src/conformance/create-scratch-root";
import parseAllowlist from "../src/conformance/parse-allowlist";
import snapshotFiles from "../src/conformance/snapshot-files";
import formatFileChanges from "../src/conformance/format-file-changes";
import {Launcher, NormalizeOptions, RunResult} from "../src/conformance/types";

const ROOT_DIR = path.join(__dirname, "..");
const GOLDEN_DIR = path.join(ROOT_DIR, "__conformance__");

/**
 * Check or record one golden file, reporting a failure when `report` is set.
 *
 * @returns Whether the check failed.
 */
const checkAndReport = (
    goldenPath: string,
    content: string,
    update: boolean,
    report: boolean,
): boolean => {
    const outcome = checkGolden(goldenPath, content, update);
    if (outcome === "match" || outcome === "updated") {
        return false;
    }
    if (!report) {
        return true;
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
    const update = argv.includes("--update");
    const launcherIndex = argv.indexOf("--launcher");
    const nodeScript = path.join(ROOT_DIR, "bin", "checksync.js");
    const launcher: Launcher =
        launcherIndex >= 0
            ? {command: path.resolve(argv[launcherIndex + 1]), args: []}
            : {command: process.execPath, args: [nodeScript]};
    // checksync reports paths, including its own launch string, relative to
    // its working directory, so what gets normalized depends on where it ran.
    const getNormalizeOptions = (cwd: string): NormalizeOptions => ({
        rootDir: cwd,
        launchString: path.relative(
            cwd,
            launcherIndex >= 0 ? launcher.command : nodeScript,
        ),
        pathSeparator: path.sep,
    });

    const allowlistIndex = argv.indexOf("--allowlist");
    const allowlist =
        allowlistIndex >= 0
            ? parseAllowlist(
                  fs.readFileSync(
                      path.resolve(argv[allowlistIndex + 1]),
                      "utf8",
                  ),
              )
            : null;
    const runAll = argv.includes("--all");
    if (runAll && allowlist == null) {
        console.error("--all only applies with --allowlist.");
        return 1;
    }
    if (update && allowlist != null) {
        // Recording would replace the goldens of the cases that the
        // implementation doesn't pass yet with its output.
        console.error("--update can't be used with --allowlist.");
        return 1;
    }
    const allCases = [
        ...getConformanceCases(
            getExamples(path.join(ROOT_DIR, "__examples__")),
        ),
        ...CLI_CASES,
    ];
    if (allowlist != null) {
        // A listed id that isn't a case would otherwise pass unnoticed.
        const ids = new Set(allCases.map((testCase) => testCase.id));
        const unknown = [...allowlist].filter((id) => !ids.has(id));
        if (unknown.length > 0) {
            console.error(
                `The allowlist names cases that don't exist:\n  ${unknown.join("\n  ")}`,
            );
            return 1;
        }
    }

    let failures = 0;
    let checked = 0;
    let matched = 0;
    const newlyMatching: Array<string> = [];
    for (const testCase of allCases) {
        const expected = allowlist == null || allowlist.has(testCase.id);
        if (!expected && !runAll) {
            continue;
        }
        checked++;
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
            // The goldens record the JavaScript's output, so the ways another
            // implementation deliberately differs are removed first.
            result = removeIntentionalDifferences(
                runChecksync(launcher, testCase.args, cwd),
            );
            if (scratchRoot != null && before != null) {
                fileChanges = formatFileChanges(
                    before,
                    snapshotFiles(scratchRoot),
                );
            }
        } catch (e) {
            // Without an allowlist, every case is expected to run, so a
            // failure to run stops everything. With one, a crash in a case
            // the implementation doesn't pass yet is just another mismatch.
            if (allowlist == null) {
                throw e;
            }
            if (expected) {
                console.error(`failed to run: ${testCase.id}: ${e}`);
                failures++;
            }
            continue;
        } finally {
            if (scratchRoot != null) {
                fs.rmSync(scratchRoot, {recursive: true, force: true});
            }
        }
        const stdout = normalizeOutput(result.stdout, normalizeOptions);
        const transcript = formatTranscript(testCase, {
            exitCode: result.exitCode,
            // JSON output is compared structurally, and text byte for byte.
            stdout: testCase.args.includes("--json")
                ? formatJsonOutput(stdout)
                : stdout,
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
                checkAndReport(goldenPath, content, update, expected),
            )
            .includes(true);
        if (!caseFailed) {
            matched++;
            if (!expected) {
                newlyMatching.push(testCase.id);
            }
        } else if (expected) {
            failures++;
        }
    }

    if (allowlist != null) {
        console.log(`${matched} of ${checked} case(s) match.`);
    }
    if (newlyMatching.length > 0) {
        console.log(
            "These cases match but aren't in the allowlist yet:\n  " +
                newlyMatching.join("\n  "),
        );
    }
    if (failures > 0) {
        console.error(
            `\n${failures} case(s) failed. Mismatched output was ` +
                "written next to each one with `.actual` before its " +
                "extension. " +
                (allowlist == null
                    ? "If the change is intended, run " +
                      "`pnpm test:conformance:update` to record it."
                    : "Fix the implementation so that it matches, since " +
                      "the golden files record the JavaScript's behavior."),
        );
        return 1;
    }
    console.log(
        update
            ? "Golden files updated."
            : allowlist == null
              ? "All cases match."
              : "All listed cases match.",
    );
    return 0;
};

process.exitCode = main(process.argv.slice(2));
