import {describe, expect, it} from "@rstest/core";
import normalizeOutput from "../normalize-output";

describe("#normalizeOutput", () => {
    const options = {
        rootDir: "C:\\repo",
        launchString: "bin\\checksync.js",
        pathSeparator: "\\",
    };

    it("should replace the root directory with a placeholder", () => {
        // Arrange
        const output = "Checking C:\\repo\\a.js";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("Checking <ROOT>/a.js");
    });

    it("should replace the forward-slash form of the root directory with a placeholder", () => {
        // Arrange
        const output = "Checking C:/repo/a.js";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("Checking <ROOT>/a.js");
    });

    it("should replace the launch string so output doesn't depend on how checksync was run", () => {
        // Arrange
        const output = "bin\\checksync.js -u a.js";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("checksync -u a.js");
    });

    it("should use forward slashes on Windows so goldens are the same on every platform", () => {
        // Arrange
        const output = "Mismatch __examples__\\a\\b.js:4";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("Mismatch __examples__/a/b.js:4");
    });

    it("should use forward slashes for JSON-escaped backslashes on Windows", () => {
        // Arrange
        const output = `"__examples__\\\\a\\\\b.js"`;

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe(`"__examples__/a/b.js"`);
    });

    it("should leave backslashes alone where they are not path separators", () => {
        // Arrange
        const output = "a\\b";

        // Act
        const result = normalizeOutput(output, {
            ...options,
            pathSeparator: "/",
        });

        // Assert
        expect(result).toBe("a\\b");
    });

    it("should replace the reported version so output doesn't change with each release", () => {
        // Arrange
        const output = `{"version": "10.0.2-beta.1"}`;

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe(`{"version": "0.0.0"}`);
    });

    it("should replace the reported version in compact JSON", () => {
        // Arrange
        const output = `{"version":"12.0.0"}`;

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe(`{"version": "0.0.0"}`);
    });

    it("should replace the version in the help text's heading", () => {
        // Arrange
        const output = "checksync 11.0.2 ✅ 🔗\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("checksync 0.0.0 ✅ 🔗\n");
    });

    it("should replace a version that is all of the output, as --version prints it", () => {
        // Arrange
        const output = "12.0.0-rc.1\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("0.0.0\n");
    });

    it("should leave a version-like number alone when it is only part of a line", () => {
        // Arrange
        const output = "Updated to 1.2.3 today\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("Updated to 1.2.3 today\n");
    });

    it("should leave a help-style heading alone when it doesn't start the output", () => {
        // Arrange
        const output = "Info\nchecksync 1.2.3\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("Info\nchecksync 1.2.3\n");
    });

    it("should leave a version alone when it is one line of several", () => {
        // Arrange
        const output = "1.2.3\nmore\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("1.2.3\nmore\n");
    });

    it("should replace the platform reported in JSON so goldens are the same on every platform", () => {
        // Arrange
        const output = `{"platform": "win32-x64"}`;

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe(`{"platform": "<PLATFORM>"}`);
    });

    it("should replace the version and platform in the line that starts stderr", () => {
        // Arrange
        const output = "checksync 12.0.0-next.1 (win32-x64)\nInfo\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe("checksync 0.0.0 (<PLATFORM>)\nInfo\n");
    });

    it("should replace an operating system's error message but keep its number", () => {
        // Arrange
        const output =
            "Could not read the file: The system cannot find the file specified. (os error 2)\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe(
            "Could not read the file: <OS MESSAGE> (os error 2)\n",
        );
    });

    it("should replace an operating system's error message that's split over two lines", () => {
        // Arrange
        const output =
            "Could not read the file: The system cannot find the file specified\n(os error 2)\n";

        // Act
        const result = normalizeOutput(output, options);

        // Assert
        expect(result).toBe(
            "Could not read the file: <OS MESSAGE> (os error 2)\n",
        );
    });
});
