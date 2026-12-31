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
 * waits until npm offers those before it goes on. Otherwise people could get a
 * checksync whose binary npm is still scanning.
 *
 * It's safe to run again after a failure: it publishes only the
 * packages that aren't on npm yet.
 */

import {execFileSync} from "child_process";
import fs from "fs";
import os from "os";
import path from "path";

import getGroupPlan from "../src/release/get-group-plan";
import {PublishPlan} from "../src/release/types";
import waitUntilOnNpm from "../src/release/wait-until-on-npm";
import readPackedPackage from "../src/trial-install/read-packed-package";

// npm says that its scan typically takes 5 minutes, and that it can take 15 or
// more.
const MINUTES_TO_WAIT = 45;

const changeset = (...args: ReadonlyArray<string>): void => {
    execFileSync("pnpm", ["changeset", ...args], {stdio: "inherit"});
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
    for (const groupPlan of groupPlans) {
        const [group] = groupPlan.plan;
        fs.writeFileSync(planFile, JSON.stringify(groupPlan));
        changeset("publish", "--from-pack-dir", folder, "--no-git-tag");

        const names = group.map(({name}) => name).join(", ");
        console.log(`Waiting until npm offers ${names}`);
        await waitUntilOnNpm(group, MINUTES_TO_WAIT);
    }
    console.log("Everything is on npm.");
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
