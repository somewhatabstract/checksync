import {describe, expect, it} from "@rstest/core";
import {CLI_CASES} from "../constants";

describe("CLI_CASES", () => {
    it("should give every case a unique id so no golden file is shared", () => {
        // Arrange
        const ids = CLI_CASES.map((c) => c.id);

        // Act
        const uniqueIds = new Set(ids);

        // Assert
        expect(uniqueIds.size).toBe(ids.length);
    });

    it("should keep every case's goldens apart from the example goldens", () => {
        // Arrange
        const ids = CLI_CASES.map((c) => c.id);

        // Act
        const outsideCli = ids.filter((id) => !id.startsWith("cli/"));

        // Assert
        expect(outsideCli).toEqual([]);
    });

    it("should mark exactly the cases that ask for JSON as JSON cases", () => {
        // Arrange
        const asksForJson = (args: ReadonlyArray<string>): boolean => {
            const end = args.indexOf("--");
            const options = end < 0 ? args : args.slice(0, end);
            return options.some(
                (arg) => arg === "--json" || /^-[^-]*j/.test(arg),
            );
        };

        // Act
        const mismatched = CLI_CASES.filter(
            (c) => (c.jsonOutput ?? false) !== asksForJson(c.args),
        ).map((c) => c.id);

        // Assert
        expect(mismatched).toEqual([]);
    });
});
