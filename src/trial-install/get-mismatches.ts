import {CommandResult, Expectation} from "./types";

/**
 * Get the ways in which a command didn't do what was expected.
 *
 * @param result What the command did.
 * @param expected What it was expected to do.
 * @returns A description of each difference. It's empty when there are none.
 */
export default function getMismatches(
    result: CommandResult,
    expected: Expectation,
): ReadonlyArray<string> {
    const mismatches: Array<string> = [];
    if (result.exitCode !== expected.exitCode) {
        mismatches.push(
            `exited with ${result.exitCode}, not ${expected.exitCode}`,
        );
    }
    for (const stream of ["stdout", "stderr"] as const) {
        const text = expected[stream];
        if (text != null && !result[stream].includes(text)) {
            mismatches.push(`${stream} doesn't contain "${text}"`);
        }
    }
    return mismatches;
}
