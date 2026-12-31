#!/usr/bin/env -S node -r @swc-node/register
/* eslint-disable no-console */

/**
 * Install packed checksync packages as a user would, and check that they work.
 *
 * Usage:
 *   trial-install <folder> [<platform>]
 *
 * <folder>    The folder with the tarballs of checksync and of the platform
 *             packages to try.
 * <platform>  Fail unless Node.js runs as this platform, such as linux-x64.
 *             Node.js for one kind of processor can often run on another, and
 *             the trial would then be of the wrong package.
 *
 * The packages are served from a registry that runs only for the trial, so
 * package managers pick the platform package as they do from npm. It lists the
 * platform packages that have no tarball too. The trial fails if anything asks
 * for one of those, as only the package for this platform is needed. Nothing is
 * published.
 */

import fs from "fs";
import http from "http";
import os from "os";
import path from "path";
import {AddressInfo} from "net";

import getMismatches from "../src/trial-install/get-mismatches";
import getRegistryResponse from "../src/trial-install/get-registry-response";
import readPackedPackage from "../src/trial-install/read-packed-package";
import runCommand from "../src/trial-install/run-command";
import {Expectation, PackedPackage} from "../src/trial-install/types";

/**
 * The exit codes that a trial install expects from checksync.
 */
enum ExitCode {
    SUCCESS = 0,
    DESYNCHRONIZED_BLOCKS = 3,
    CATASTROPHIC = 5,
}

const PLATFORM = `${process.platform}-${process.arch}`;

/**
 * How the names of the files that stand in for tarballs end.
 */
const STAND_IN = "-stand-in.tgz";

/**
 * Create a project with an out-of-date sync tag, which installs from `registry`.
 */
const createProject = (registry: string): string => {
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), "trial-install-"));
    const files = {
        "package.json": JSON.stringify({name: "trial", private: true}),
        // Without its own cache, npx could run a checksync from an earlier
        // trial. The path has forward slashes on Windows too, as npm takes a
        // backslash as an escape.
        ".npmrc": [
            `registry=${registry}`,
            `cache=${folder.replaceAll("\\", "/")}/.npm-cache`,
        ].join("\n"),
        // Checksync's own README has example tags, which aren't meant to work.
        ".gitignore": "node_modules\n.npm-cache\n",
        "a.js": "// sync-start:x 1 b.js\nline\n// sync-end:x\n",
        "b.js": "// sync-start:x 1 a.js\nline\n// sync-end:x\n",
    };
    for (const [name, content] of Object.entries(files)) {
        fs.writeFileSync(path.join(folder, name), content);
    }
    return folder;
};

/**
 * Get stand-ins for the platform packages that weren't packed.
 *
 * A machine only packs the packages for its own platforms. The stand-ins give
 * package managers every platform to choose from, as on npm, so that we can tell
 * if they choose a wrong one. They have the packages' real details, but no
 * tarball, because nothing should download them.
 *
 * @param packed The packages that were packed.
 * @returns A stand-in for every other platform package.
 */
const getStandIns = (
    packed: ReadonlyArray<PackedPackage>,
): ReadonlyArray<PackedPackage> => {
    const workspace = path.join(__dirname, "..", "packages");
    return fs
        .readdirSync(workspace)
        .map((folder) => ({
            manifest: JSON.parse(
                fs.readFileSync(
                    path.join(workspace, folder, "package.json"),
                    "utf8",
                ),
            ),
            fileName: `${folder}${STAND_IN}`,
            contents: Buffer.from("This package wasn't packed."),
        }))
        .filter(({manifest}) =>
            packed.every((found) => found.manifest.name !== manifest.name),
        );
};

const main = async (tarballs: string): Promise<boolean> => {
    const packed = fs
        .readdirSync(tarballs)
        .filter((name) => name.endsWith(".tgz"))
        .map((name) => readPackedPackage(tarballs, name));
    const packages = [...packed, ...getStandIns(packed)];
    const checksync = packed.find(
        ({manifest}) => manifest.name === "checksync",
    );
    if (!checksync) {
        throw new Error(`There's no checksync package in ${tarballs}`);
    }
    const {version} = checksync.manifest;
    // Without a version, npm doesn't install a prerelease.
    const toInstall = `checksync@${version}`;

    const wronglyRequested = new Set<string>();
    const server = http.createServer((request, response) => {
        if (request.url?.endsWith(STAND_IN)) {
            wronglyRequested.add(request.url);
        }
        const origin = `http://${request.headers.host}`;
        const body = getRegistryResponse(packages, origin, request.url ?? "/");
        response.statusCode = body == null ? 404 : 200;
        response.end(body ?? "{}");
    });
    await new Promise<void>((resolve) =>
        server.listen(0, "127.0.0.1", resolve),
    );
    const {port} = server.address() as AddressInfo;
    const registry = `http://127.0.0.1:${port}/`;

    const check = async (
        command: string,
        folder: string,
        expected: Expectation,
    ): Promise<boolean> => {
        const result = await runCommand(command, folder);
        const mismatches = getMismatches(result, expected);
        const passed = mismatches.length === 0;
        console.log(`${passed ? "✅" : "❌"} ${command}`);
        if (!passed) {
            console.log(`   It ${mismatches.join(", and ")}. It wrote:`);
            console.log(result.stdout + result.stderr);
        }
        return passed;
    };
    const checkOnlyOnePlatform = (folder: string): boolean => {
        const scope = path.join(folder, "node_modules", "@checksync");
        const names = fs.existsSync(scope) ? fs.readdirSync(scope) : [];
        const passed = names.length === 1 && names[0] === PLATFORM;
        console.log(
            `${passed ? "✅" : "❌"} installed for: ${names.join(", ") || "nothing"}`,
        );
        return passed;
    };

    const installed = {exitCode: ExitCode.SUCCESS};
    const showsVersion = {
        exitCode: ExitCode.SUCCESS,
        stdout: version,
        stderr: `checksync ${version} (${PLATFORM})`,
    };
    const folders: Array<string> = [];
    const inNewProject = async (
        title: string,
        run: (folder: string) => Promise<Array<boolean>>,
    ): Promise<boolean> => {
        console.log(`\n${title}`);
        const folder = createProject(registry);
        folders.push(folder);
        const results = await run(folder);
        return results.every(Boolean);
    };

    try {
        console.log(`Trying checksync ${version} on ${PLATFORM}`);

        // Every trial runs, even after one fails, so that all failures show.
        const results = [
            await inNewProject("With npm", async (folder) => [
                await check(
                    `npm install ${toInstall} --no-audit`,
                    folder,
                    installed,
                ),
                await check("npx checksync --version", folder, showsVersion),
                await check("npx checksync", folder, {
                    exitCode: ExitCode.DESYNCHRONIZED_BLOCKS,
                    stdout: "npx checksync -u a.js b.js",
                }),
                await check("npx checksync -u", folder, installed),
                await check("npx checksync", folder, installed),
                checkOnlyOnePlatform(folder),
            ]),

            await inNewProject(
                "With npx, without installing",
                async (folder) => [
                    await check(
                        `npx --yes ${toInstall} --version`,
                        folder,
                        showsVersion,
                    ),
                ],
            ),

            await inNewProject("With pnpm", async (folder) => [
                await check(`pnpm add ${toInstall}`, folder, installed),
                await check("pnpm checksync --version", folder, showsVersion),
                await check("pnpm checksync", folder, {
                    exitCode: ExitCode.DESYNCHRONIZED_BLOCKS,
                    stdout: "pnpm checksync -u a.js b.js",
                }),
            ]),

            await inNewProject(
                "With pnpm, without installing",
                async (folder) => [
                    await check(`pnpm dlx ${toInstall}`, folder, {
                        exitCode: ExitCode.DESYNCHRONIZED_BLOCKS,
                        stdout: "pnpm dlx checksync -u a.js b.js",
                    }),
                ],
            ),

            await inNewProject("Without optional packages", async (folder) => [
                await check(
                    `npm install ${toInstall} --no-audit --omit=optional`,
                    folder,
                    installed,
                ),
                await check("npx checksync", folder, {
                    exitCode: ExitCode.CATASTROPHIC,
                    stderr: `@checksync/${PLATFORM}`,
                }),
            ]),
        ];
        // Package managers ignore it when an optional package can't be
        // installed, so the commands above work even then.
        const onlyRequestedOne = wronglyRequested.size === 0;
        console.log(
            onlyRequestedOne
                ? "\n✅ no other platform's package was downloaded"
                : `\n❌ also downloaded: ${[...wronglyRequested].join(", ")}`,
        );
        return onlyRequestedOne && results.every(Boolean);
    } finally {
        server.close();
        for (const folder of folders) {
            fs.rmSync(folder, {recursive: true, force: true, maxRetries: 5});
        }
    }
};

const [tarballs, expectedPlatform = PLATFORM] = process.argv.slice(2);
if (!tarballs) {
    console.error("Usage: trial-install <folder> [<platform>]");
    process.exit(1);
}
if (expectedPlatform !== PLATFORM) {
    console.error(`This is ${PLATFORM}, not ${expectedPlatform}.`);
    process.exit(1);
}
main(path.resolve(tarballs)).then(
    (passed) => {
        console.log(passed ? "\nEverything works." : "\nSomething is wrong.");
        process.exitCode = passed ? 0 : 1;
    },
    (error) => {
        console.error(error);
        process.exitCode = 1;
    },
);
