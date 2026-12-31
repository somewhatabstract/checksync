#!/usr/bin/env -S node -r @swc-node/register
/* eslint-disable no-console */

/**
 * Publish the packed packages whose versions aren't on npm yet.
 *
 * Usage:
 *   publish-release <folder>
 *
 * <folder>  The folder with the tarballs.
 *
 * Changesets decides what to publish, in which order and under which tag, and
 * does the publishing. This has it publish one group of packages at a time, and
 * waits until npm offers those before it publishes the next one. Otherwise
 * people could get a checksync whose binary npm is still scanning.
 *
 * It's safe to run again after a failure, even while npm is still scanning: it
 * publishes only the packages that aren't on npm yet.
 */

import {execFileSync, spawnSync} from "child_process";
import fs from "fs";
import os from "os";
import path from "path";

import getGroupPlan from "../src/release/get-group-plan";
import isOnlyWaitingForScan from "../src/release/is-only-waiting-for-scan";
import {PublishPlan} from "../src/release/types";
import waitUntilOnNpm from "../src/release/wait-until-on-npm";
import readPackedPackage from "../src/trial-install/read-packed-package";

/**
 * How long to wait for npm to scan a group of packages.
 *
 * npm says that it typically takes 5 minutes, and that it can take 15 or more.
 */
const MINUTES_TO_WAIT = 45;

const changeset = (...args: ReadonlyArray<string>): void => {
    execFileSync("pnpm", ["changeset", ...args], {stdio: "inherit"});
};

/**
 * Publish the packages in the plan in the given folder.
 *
 * It's fine if npm has them already and is still scanning them. We wait for
 * that when it matters.
 *
 * @param folder The folder with the plan.
 * @throws When a package can't be published for any other reason.
 */
const publish = (folder: string): void => {
    const {status, stdout} = spawnSync(
        "pnpm",
        ["changeset", "publish", "--from-pack-dir", folder, "--no-git-tag"],
        {encoding: "utf8", stdio: ["inherit", "pipe", "inherit"]},
    );
    console.log(stdout);
    if (status === 0) {
        return;
    }
    if (!isOnlyWaitingForScan(stdout ?? "")) {
        throw new Error("Changesets couldn't publish everything");
    }
    console.log(
        "npm has the ones that failed from an earlier run, and is still scanning them.",
    );
};

const main = async (tarballs: string): Promise<void> => {
    const packed = fs
        .readdirSync(tarballs)
        .filter((name) => name.endsWith(".tgz"))
        .map((name) => readPackedPackage(tarballs, name));

    // Changesets reads a plan from a file with this name.
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), "publish-release-"));
    const planFile = path.join(folder, "publish-plan.json");
    changeset("publish-plan", "--output", planFile);
    const {version, plan}: PublishPlan = JSON.parse(
        fs.readFileSync(planFile, "utf8"),
    );

    // Everything has to be there before anything is published.
    const groupPlans = plan.map((group) =>
        getGroupPlan(version, group, packed, tarballs),
    );
    for (const [index, groupPlan] of groupPlans.entries()) {
        fs.writeFileSync(planFile, JSON.stringify(groupPlan));
        publish(folder);

        // Nothing depends on the last group, so there's no need to wait for it.
        if (index === groupPlans.length - 1) {
            break;
        }
        const [group] = groupPlan.plan;
        const names = group.map(({name}) => name).join(", ");
        console.log(`Waiting until npm offers ${names}`);
        await waitUntilOnNpm(group, MINUTES_TO_WAIT);
    }
    console.log(
        "Everything is published. npm may need a while to scan it before it can be installed.",
    );
};

const [tarballs] = process.argv.slice(2);
if (!tarballs) {
    console.error("Usage: publish-release <folder>");
    process.exit(1);
}
main(path.resolve(tarballs)).catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
