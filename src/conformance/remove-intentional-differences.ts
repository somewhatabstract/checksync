import {INTENTIONAL_DIFFERENCES} from "./constants";
import {RunResult} from "./types";

/**
 * Remove the deliberate differences from the golden files from a run's result.
 *
 * Each difference in `INTENTIONAL_DIFFERENCES` is removed in turn. Output
 * that doesn't have a difference is left as it was, so the JavaScript's
 * output passes through unchanged.
 *
 * @param result The result of running checksync, before normalization.
 * @returns The result without the deliberate differences.
 */
export default function removeIntentionalDifferences(
    result: RunResult,
): RunResult {
    return INTENTIONAL_DIFFERENCES.reduce(
        (current, difference) => difference.remove(current),
        result,
    );
}
