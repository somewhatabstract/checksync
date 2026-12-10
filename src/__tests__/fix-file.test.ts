import fs from "fs";
import os from "os";
import path from "path";

import {ErrorCode} from "../error-codes";
import Logger from "../logger";
import FileReferenceLogger from "../file-reference-logger";
import fixFile from "../fix-file";

import {ErrorDetails, ErrorDetailsByDeclaration, Options} from "../types";

const _NullLogger = new Logger(null);

describe("#fixFile", () => {
    const options: Options = {
        includeGlobs: [],
        excludeGlobs: [],
        ignoreFiles: [],
        dryRun: false,
        autoFix: true,
        comments: [],
        rootMarker: null,
        json: false,
        allowEmptyTags: false,
        cachePath: "",
        cacheMode: "ignore",
    };

    let dir: string;

    beforeEach(() => {
        dir = fs.mkdtempSync(path.join(os.tmpdir(), "fix-file-"));
    });

    afterEach(() => {
        fs.rmSync(dir, {recursive: true, force: true});
    });

    /**
     * Write a file to the test folder and return its path.
     */
    const writeFile = (contents: string | Buffer): string => {
        const file = path.join(dir, "file.txt");
        fs.writeFileSync(file, contents);
        return file;
    };

    const replace = (
        line: number,
        declaration: string,
        text: string,
    ): ErrorDetails => ({
        markerID: "MARKER_ID",
        code: ErrorCode.mismatchedChecksum,
        reason: "MISMATCHED CHECKSUMS REASON",
        fix: {
            type: "replace",
            declaration,
            line,
            text,
            description: `REPLACES LINE ${line}`,
        },
    });

    const remove = (line: number, declaration: string): ErrorDetails => ({
        markerID: "MARKER_ID",
        code: ErrorCode.duplicateTarget,
        reason: "DUPLICATE TARGET REASON",
        fix: {
            type: "delete",
            declaration,
            line,
            description: `DELETES LINE ${line}`,
        },
    });

    /**
     * Group errors by the declarations their fixes change.
     */
    const byDeclaration = (
        ...errors: Array<ErrorDetails>
    ): ErrorDetailsByDeclaration =>
        errors.reduce<ErrorDetailsByDeclaration>((map, error) => {
            const declaration = error.fix?.declaration ?? "";
            map[declaration] = [...(map[declaration] ?? []), error];
            return map;
        }, {});

    /**
     * Fix a file holding `contents`, and return what it holds afterwards.
     */
    const fixContents = async (
        contents: string | Buffer,
        errors: ErrorDetailsByDeclaration,
        testOptions: Options = options,
    ): Promise<Buffer> => {
        const file = writeFile(contents);
        const log = new FileReferenceLogger(file, _NullLogger);
        await fixFile(testOptions, file, log, errors);
        return fs.readFileSync(file);
    };

    it("should resolve if there are no mismatches for file", async () => {
        // Arrange
        const NullFileLogger = new FileReferenceLogger("filea", _NullLogger);

        // Act
        const underTest = fixFile(options, "filea", NullFileLogger, {});

        // Assert
        await expect(underTest).resolves.toBeUndefined();
    });

    it("should log each fix it makes", async () => {
        // Arrange
        const file = writeFile("BROKEN_DECLARATION\n");
        const log = new FileReferenceLogger(file, _NullLogger);
        const fixSpy = jest.spyOn(log, "fix");

        // Act
        await fixFile(
            options,
            file,
            log,
            byDeclaration(replace(1, "BROKEN_DECLARATION", "MISMATCH FIX")),
        );

        // Assert
        expect(fixSpy).toHaveBeenCalledWith("REPLACES LINE 1", 1);
    });

    it("should write lines that aren't fixed back as they are, with their own endings", async () => {
        // Arrange
        const errors = byDeclaration(replace(4, "OLD", "NEW"));

        // Act
        const result = await fixContents("a\r\nb\rc\nOLD\n", errors);

        // Assert
        expect(result.toString()).toBe("a\r\nb\rc\nNEW\n");
    });

    it("should keep the ending of a replaced line", async () => {
        // Arrange
        const errors = byDeclaration(replace(1, "OLD", "NEW"));

        // Act
        const result = await fixContents("OLD\r\nb\n", errors);

        // Assert
        expect(result.toString()).toBe("NEW\r\nb\n");
    });

    it("should remove a deleted line with its ending", async () => {
        // Arrange
        const errors = byDeclaration(remove(2, "OLD"));

        // Act
        const result = await fixContents("a\nOLD\r\nb\n", errors);

        // Assert
        expect(result.toString()).toBe("a\nb\n");
    });

    it("should keep a missing final line break", async () => {
        // Arrange
        const errors = byDeclaration(replace(1, "OLD", "NEW"));

        // Act
        const result = await fixContents("OLD\nb", errors);

        // Assert
        expect(result.toString()).toBe("NEW\nb");
    });

    it("should leave the line before a deleted last line as it is", async () => {
        // Arrange
        const errors = byDeclaration(remove(3, "OLD"));

        // Act
        const result = await fixContents("a\n\nOLD", errors);

        // Assert
        expect(result.toString()).toBe("a\n\n");
    });

    it("should keep an empty line after a lone carriage return apart", async () => {
        // Arrange
        const errors = byDeclaration(remove(2, "OLD"));

        // Act
        const result = await fixContents("a\rOLD\n\nb", errors);

        // Assert
        expect(result.toString()).toBe("a\r\n\nb");
    });

    it("should keep an empty replacement after a lone carriage return apart", async () => {
        // Arrange
        const errors = byDeclaration(remove(2, "X"), replace(3, "OLD", ""));

        // Act
        const result = await fixContents("a\rX\nOLD\n", errors);

        // Assert
        expect(result.toString()).toBe("a\r\n\n");
    });

    it("should leave a line after a lone carriage return as it is", async () => {
        // Arrange
        const errors = byDeclaration(remove(2, "OLD"));

        // Act
        const result = await fixContents("a\rOLD\nb\n", errors);

        // Assert
        expect(result.toString()).toBe("a\rb\n");
    });

    it("should copy bytes that aren't UTF-8 as they are", async () => {
        // Arrange
        const errors = byDeclaration(replace(2, "OLD", "NEW"));
        const contents = Buffer.from([0xff, 0x0a, ...Buffer.from("OLD\n")]);

        // Act
        const result = await fixContents(
            Buffer.concat([contents, Buffer.from([0xe2, 0x82])]),
            errors,
        );

        // Assert
        expect(result).toEqual(
            Buffer.from([0xff, 0x0a, ...Buffer.from("NEW\n"), 0xe2, 0x82]),
        );
    });

    it("should match a declaration with invalid bytes as they decode", async () => {
        // Arrange
        const errors = byDeclaration(replace(1, "OLD �", "NEW"));
        const contents = Buffer.from([
            ...Buffer.from("OLD "),
            0xe2,
            0x82,
            0x0a,
        ]);

        // Act
        const result = await fixContents(contents, errors);

        // Assert
        expect(result.toString()).toBe("NEW\n");
    });

    it("should match a last line without its incomplete last character", async () => {
        // Arrange
        const errors = byDeclaration(replace(1, "OLD ", "NEW"));
        const contents = Buffer.from([...Buffer.from("OLD "), 0xe2, 0x82]);

        // Act
        const result = await fixContents(contents, errors);

        // Assert
        expect(result.toString()).toBe("NEW");
    });

    it("should cope with duplicate text on autofix lines and lines not to be fixed", async () => {
        // Arrange
        const errors = byDeclaration(
            replace(1, "BROKEN", "REPLACEMENT_LINE1"),
            replace(3, "BROKEN", "REPLACEMENT_LINE3"),
        );

        // Act
        const result = await fixContents("BROKEN\nBROKEN\nBROKEN\n", errors);

        // Assert
        expect(result.toString()).toBe(
            "REPLACEMENT_LINE1\nBROKEN\nREPLACEMENT_LINE3\n",
        );
    });

    it("should not take a line naming an object property for a declaration", async () => {
        // Arrange
        const errors = byDeclaration(replace(2, "OLD", "NEW"));

        // Act
        const result = await fixContents("constructor\nOLD\n", errors);

        // Assert
        expect(result.toString()).toBe("constructor\nNEW\n");
    });

    it("should not write to file during dry run", async () => {
        // Arrange
        const errors = byDeclaration(replace(1, "OLD", "NEW"));
        const testOptions: Options = {...options, dryRun: true};

        // Act
        const result = await fixContents("OLD\r\n", errors, testOptions);

        // Assert
        expect(result.toString()).toBe("OLD\r\n");
    });

    it("should reject when the file can't be opened", async () => {
        // Arrange
        const missing = path.join(dir, "missing.txt");
        const log = new FileReferenceLogger(missing, _NullLogger);
        const errors = byDeclaration(replace(1, "OLD", "NEW"));

        // Act
        const underTest = fixFile(options, missing, log, errors);

        // Assert
        await expect(underTest).rejects.toThrow("ENOENT");
    });

    it("should write everything when a write is partial", async () => {
        // Arrange
        const realOpen = fs.promises.open;
        jest.spyOn(fs.promises, "open").mockImplementationOnce(
            async (...args) => {
                const handle = await realOpen(...args);
                const realWrite = handle.write.bind(handle);
                // Write one byte at a time.
                // @ts-expect-error only the overload fixFile uses is needed
                handle.write = (
                    buffer: Buffer,
                    offset: number,
                    _: number,
                    position: number,
                ) => realWrite(buffer, offset, 1, position);
                return handle;
            },
        );
        const errors = byDeclaration(replace(1, "OLD", "NEW"));

        // Act
        const result = await fixContents("OLD\nb\n", errors);

        // Assert
        expect(result.toString()).toBe("NEW\nb\n");
    });

    it("should reject rather than retry forever when a write writes nothing", async () => {
        // Arrange
        const file = writeFile("OLD\n");
        const log = new FileReferenceLogger(file, _NullLogger);
        const realOpen = fs.promises.open;
        jest.spyOn(fs.promises, "open").mockImplementationOnce(
            async (...args) => {
                const handle = await realOpen(...args);
                handle.write = (() =>
                    Promise.resolve({
                        bytesWritten: 0,
                        buffer: Buffer.alloc(0),
                    })) as any;
                return handle;
            },
        );
        const errors = byDeclaration(replace(1, "OLD", "NEW"));

        // Act
        const underTest = fixFile(options, file, log, errors);

        // Assert
        await expect(underTest).rejects.toThrow(`Unable to write to ${file}`);
    });
});
