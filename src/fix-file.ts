import fs from "fs";
import {StringDecoder} from "string_decoder";

import {
    IPositionLog,
    Options,
    FixAction,
    ErrorDetails,
    ErrorDetailsByDeclaration,
} from "./types";

/**
 * A line of a file as bytes, with the bytes that end it.
 */
type RawLine = {
    /**
     * The line's bytes, without its ending.
     */
    readonly bytes: Buffer;
    /**
     * The bytes that end the line: `\r\n`, `\n`, a lone `\r`, or none for a
     * last line without a line break.
     */
    readonly ending: Buffer;
};

const LF = 0x0a;
const CR = 0x0d;

const reportFix = (
    fix: FixAction | null | undefined,
    log: IPositionLog,
): void => {
    if (fix == null) {
        // We can't do anything with this.
        return;
    }

    log.fix(fix.description, fix.line);
};

/**
 * Split a file's bytes into lines, each with the bytes that end it.
 *
 * Lines end where `readLines` ends them: at `\r\n`, `\n` and a lone `\r`. A
 * line break at the end of the file doesn't start another line.
 *
 * @param bytes The file's contents.
 * @returns The file's lines, in order.
 */
const splitRawLines = (bytes: Buffer): Array<RawLine> => {
    const lines: Array<RawLine> = [];
    let start = 0;
    let index = 0;
    while (index < bytes.length) {
        const byte = bytes[index];
        if (byte !== LF && byte !== CR) {
            index++;
            continue;
        }
        const endingLength = byte === CR && bytes[index + 1] === LF ? 2 : 1;
        lines.push({
            bytes: bytes.subarray(start, index),
            ending: bytes.subarray(index, index + endingLength),
        });
        index += endingLength;
        start = index;
    }
    if (start < bytes.length) {
        lines.push({bytes: bytes.subarray(start), ending: Buffer.alloc(0)});
    }
    return lines;
};

/**
 * Decode a line's text as `readLines` decodes it.
 *
 * Invalid bytes become U+FFFD. No line ending can be part of a UTF-8
 * sequence, so decoding each line on its own gives the same text as decoding
 * the whole file, except that an incomplete character at the very end of the
 * file, which can only be at the end of a last line without a line break, is
 * dropped.
 *
 * @param line The line to decode.
 * @returns The line's text.
 */
const decodeLine = ({bytes, ending}: RawLine): string =>
    ending.length === 0
        ? new StringDecoder("utf8").write(bytes)
        : bytes.toString("utf8");

/**
 * Write all of the given bytes to the start of a file.
 *
 * @param handle The file to write.
 * @param file The path of the file, for the error when nothing can be written.
 * @param contents The bytes to write.
 * @returns A promise that resolves once every byte is written.
 * @throws {Error} If a write writes nothing, rather than retrying forever.
 */
const writeAll = async (
    handle: fs.promises.FileHandle,
    file: string,
    contents: Buffer,
): Promise<void> => {
    let written = 0;
    while (written < contents.length) {
        const result = await handle.write(
            contents,
            written,
            contents.length - written,
            written,
        );
        if (result.bytesWritten === 0) {
            throw new Error(`Unable to write to ${file}`);
        }
        written += result.bytesWritten;
    }
};

/**
 * Apply the fixes for a file's sync-tags to the file.
 *
 * A fix applies to the line it names, as long as that line's text is still
 * the fix's declaration. Each fix that applies is reported to the log.
 *
 * Line endings are kept: each line that isn't fixed is written back byte for
 * byte with its own ending, a replaced line keeps the ending of the line it
 * replaces, and a deleted line takes its ending with it. So a file without a
 * final line break still has none, unless its last line is deleted. The one
 * exception is a line ending in a lone `\r` that, once the fixes are made, is
 * followed by an empty line ending in `\n`: it becomes `\r\n`, so that the
 * two lines don't run together.
 *
 * During a dry run, the fixes are reported but the file isn't changed. The
 * file is still opened for writing, so a file that can't be written fails
 * either way.
 *
 * @param options The options for this run.
 * @param file The path of the file to fix.
 * @param log The log to report each fix to.
 * @param errorsByDeclaration The errors to fix, by the declaration their fix
 * changes.
 * @returns A promise that resolves once the file has been fixed.
 */
export default async function fixFile(
    options: Options,
    file: string,
    log: IPositionLog,
    errorsByDeclaration: ErrorDetailsByDeclaration,
): Promise<void> {
    if (
        errorsByDeclaration == null ||
        Object.keys(errorsByDeclaration).length === 0
    ) {
        return;
    }

    // Opening the file for writing gives a clear error straight away if the
    // file can't be written.
    const handle = await fs.promises.open(file, "r+");
    try {
        const output: Array<Buffer> = [];
        let lastEndedWithLoneCr = false;
        splitRawLines(await handle.readFile()).forEach((line, index) => {
            // Line numbers are 1-based.
            const lineNumber = index + 1;

            // There could be lines with the same text, so we make sure
            // we're targetting the correct line number.
            // Only the map's own keys count, so that a line such as
            // `constructor` isn't taken for a declaration.
            const text = decodeLine(line);
            const errors: Array<ErrorDetails> | undefined = Object.hasOwn(
                errorsByDeclaration,
                text,
            )
                ? errorsByDeclaration[text]
                : undefined;
            const fix = errors?.find((e) => e.fix?.line === lineNumber)?.fix;

            reportFix(fix, log);

            if (fix?.type === "delete") {
                // Don't write anything. We're deleting this line!
                return;
            }

            const kept =
                fix?.type === "replace" ? Buffer.from(fix.text) : line.bytes;
            // A lone `\r` followed by `\n` would read as one line ending,
            // which can only happen once a line between them is deleted.
            const firstByte = kept.length > 0 ? kept[0] : line.ending[0];
            if (lastEndedWithLoneCr && firstByte === LF) {
                output.push(Buffer.from([LF]));
            }
            output.push(kept, line.ending);
            lastEndedWithLoneCr =
                line.ending.length === 1 && line.ending[0] === CR;
        });

        if (!options.dryRun) {
            const contents = Buffer.concat(output);
            await writeAll(handle, file, contents);
            await handle.truncate(contents.length);
        }
    } finally {
        await handle.close();
    }
}
