import {describe, expect, it} from "@rstest/core";
import formatJsonOutput from "../format-json-output";

describe("#formatJsonOutput", () => {
    it("should sort the keys of every object", () => {
        // Arrange
        const output = '{"b": {"y": 1, "x": 2}, "a": [{"d": 3, "c": 4}]}';

        // Act
        const result = formatJsonOutput(output);

        // Assert
        expect(result).toBe(
            "{\n" +
                '    "a": [\n' +
                "        {\n" +
                '            "c": 4,\n' +
                '            "d": 3\n' +
                "        }\n" +
                "    ],\n" +
                '    "b": {\n' +
                '        "x": 2,\n' +
                '        "y": 1\n' +
                "    }\n" +
                "}\n",
        );
    });

    it("should keep the order of arrays", () => {
        // Arrange
        const output = "[3, 1, 2]";

        // Act
        const result = formatJsonOutput(output);

        // Assert
        expect(result).toBe("[\n    3,\n    1,\n    2\n]\n");
    });

    it("should give the same result whatever the spacing and key order", () => {
        // Arrange
        const output = '{\n  "b": null,\n      "a": 1}';

        // Act
        const result = formatJsonOutput(output);

        // Assert
        expect(result).toBe('{\n    "a": 1,\n    "b": null\n}\n');
    });

    it.each(["", "Error    oops\n"])(
        "should leave output that isn't JSON as it was: %j",
        (output) => {
            // Arrange

            // Act
            const result = formatJsonOutput(output);

            // Assert
            expect(result).toBe(output);
        },
    );

    it("should keep the order of the files", () => {
        // Arrange
        const output = '{"files": {"b.js": [], "a.js": []}}';

        // Act
        const result = formatJsonOutput(output);

        // Assert
        expect(result).toBe(
            '{\n    "files": {\n        "b.js": [],\n        "a.js": []\n    }\n}\n',
        );
    });

    it("should sort the keys of the errors within the files", () => {
        // Arrange
        const output = '{"files": {"a.js": [{"reason": "r", "code": "c"}]}}';

        // Act
        const result = formatJsonOutput(output);

        // Assert
        expect(result).toBe(
            "{\n" +
                '    "files": {\n' +
                '        "a.js": [\n' +
                "            {\n" +
                '                "code": "c",\n' +
                '                "reason": "r"\n' +
                "            }\n" +
                "        ]\n" +
                "    }\n" +
                "}\n",
        );
    });

    it("should sort a files field that isn't an object like any other", () => {
        // Arrange
        const output = '{"files": [{"b": 1, "a": 2}]}';

        // Act
        const result = formatJsonOutput(output);

        // Assert
        expect(result).toBe(
            '{\n    "files": [\n        {\n            "a": 2,\n            "b": 1\n        }\n    ]\n}\n',
        );
    });
});
