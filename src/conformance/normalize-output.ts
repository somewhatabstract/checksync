import escapeRegExp from "lodash/escapeRegExp";

import {NormalizeOptions} from "./types";

/**
 * Replace machine- and release-specific values in checksync output.
 *
 * This makes output comparable across machines, operating systems and
 * releases. On platforms that separate paths with a backslash,
 * backslashes (including JSON-escaped ones) become forward slashes. Then the
 * repository root becomes `<ROOT>`, the launch string becomes `checksync`, and
 * the version becomes `0.0.0` where checksync reports it: in JSON output, at
 * the start of stderr and the help text, and when it is all of the output,
 * which is how `--version` prints it. Other version-like text is left alone so
 * that it can't hide a difference. The platform becomes `<PLATFORM>` where it's
 * reported with the version, and an error message from the operating system
 * becomes `<OS MESSAGE>`, followed by its number.
 *
 * @param output The output to normalize.
 * @param options The values to replace.
 * @returns The normalized output.
 */
export default function normalizeOutput(
    output: string,
    {rootDir, launchString, pathSeparator}: NormalizeOptions,
): string {
    const toForwardSlashes = (text: string): string =>
        pathSeparator === "\\" ? text.replace(/\\\\|\\/g, "/") : text;
    return toForwardSlashes(output)
        .replace(
            new RegExp(escapeRegExp(toForwardSlashes(rootDir)), "g"),
            "<ROOT>",
        )
        .replace(
            new RegExp(escapeRegExp(toForwardSlashes(launchString)), "g"),
            "checksync",
        )
        .replace(/"version":\s*"\d+\.\d+\.\d+[^"]*"/g, `"version": "0.0.0"`)
        .replace(/"platform":\s*"[^"]*"/g, `"platform": "<PLATFORM>"`)
        .replace(
            /^checksync \d+\.\d+\.\d+\S* \([^()\s]+\)\n/,
            "checksync 0.0.0 (<PLATFORM>)\n",
        )
        .replace(/^checksync \d+\.\d+\.\d+\S*/, "checksync 0.0.0")
        .replace(
            /: [^:\n]+\s+\(os error (\d+)\)/g,
            ": <OS MESSAGE> (os error $1)",
        )
        .replace(/^\d+\.\d+\.\d+\S*\n$/, "0.0.0\n");
}
