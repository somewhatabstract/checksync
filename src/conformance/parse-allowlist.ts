/**
 * Parse an allowlist of the conformance cases an implementation is expected
 * to pass.
 *
 * Each line names one case by its id. Anything after a `#` is a comment, and
 * blank lines are skipped.
 *
 * @param text The contents of the allowlist file.
 * @returns The ids of the cases, in the order they're listed.
 */
export default function parseAllowlist(text: string): Set<string> {
    return new Set(
        text
            .split(/\r?\n/)
            .map((line) => line.replace(/#.*/, "").trim())
            .filter((id) => id !== ""),
    );
}
