import {describe, expect, it} from "@rstest/core";
import getMismatches from "../get-mismatches";

describe("#getMismatches", () => {
    it("should find none when the command did what was expected", () => {
        // Arrange
        const result = {exitCode: 3, stdout: "run npx", stderr: "12.0.0"};
        const expected = {exitCode: 3, stdout: "npx", stderr: "12"};

        // Act
        const mismatches = getMismatches(result, expected);

        // Assert
        expect(mismatches).toEqual([]);
    });

    it("should describe each way the command differed", () => {
        // Arrange
        const result = {exitCode: 0, stdout: "", stderr: ""};
        const expected = {exitCode: 3, stdout: "npx", stderr: "12"};

        // Act
        const mismatches = getMismatches(result, expected);

        // Assert
        expect(mismatches).toEqual([
            "exited with 0, not 3",
            'stdout doesn\'t contain "npx"',
            'stderr doesn\'t contain "12"',
        ]);
    });

    it("should ignore output that nothing is expected of", () => {
        // Arrange
        const result = {exitCode: 0, stdout: "added 2", stderr: "notice"};

        // Act
        const mismatches = getMismatches(result, {exitCode: 0});

        // Assert
        expect(mismatches).toEqual([]);
    });
});
