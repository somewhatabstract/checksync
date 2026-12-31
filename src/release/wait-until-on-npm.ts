import {setTimeout as sleep} from "timers/promises";

import isOnNpm from "./is-on-npm";
import {PlannedPackage} from "./types";

const SECONDS_BETWEEN_CHECKS = 15;

/**
 * Wait until npm offers every one of the given packages for installing.
 *
 * @param group The packages to wait for.
 * @param minutes How long to wait before giving up.
 * @returns A promise that resolves once npm offers them all.
 * @throws When npm still doesn't offer them all by then. The message names the
 * ones that are missing.
 */
export default async function waitUntilOnNpm(
    group: ReadonlyArray<PlannedPackage>,
    minutes: number,
): Promise<void> {
    let missing = group;
    for (
        let seconds = 0;
        seconds <= minutes * 60;
        seconds += SECONDS_BETWEEN_CHECKS
    ) {
        const found = await Promise.all(missing.map(isOnNpm));
        missing = missing.filter((_, index) => !found[index]);
        if (missing.length === 0) {
            return;
        }
        await sleep(SECONDS_BETWEEN_CHECKS * 1000);
    }
    const names = missing.map(({name, version}) => `${name}@${version}`);
    throw new Error(
        `After ${minutes} minutes, npm still doesn't offer ${names.join(", ")}`,
    );
}
