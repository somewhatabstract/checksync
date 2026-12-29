import removeIntentionalDifferences from "../remove-intentional-differences";

describe("#removeIntentionalDifferences", () => {
    it("should remove the version and platform line that starts stderr", () => {
        // Arrange
        const result = {
            exitCode: 0,
            stdout: "",
            stderr: "checksync 12.0.0 (linux-x64)\nError    oops\n",
        };

        // Act
        const {stderr} = removeIntentionalDifferences(result);

        // Assert
        expect(stderr).toBe("Error    oops\n");
    });

    it("should remove a version and platform line that ends in a carriage return", () => {
        // Arrange
        const result = {
            exitCode: 0,
            stdout: "",
            stderr: "checksync 12.0.0-beta.1 (win32-arm64)\r\n",
        };

        // Act
        const {stderr} = removeIntentionalDifferences(result);

        // Assert
        expect(stderr).toBe("");
    });

    it("should keep a version and platform line that isn't first", () => {
        // Arrange
        const stderr = "Error    oops\nchecksync 12.0.0 (linux-x64)\n";
        const result = {exitCode: 0, stdout: "", stderr};

        // Act
        const removed = removeIntentionalDifferences(result);

        // Assert
        expect(removed.stderr).toBe(stderr);
    });

    it("should keep a version and platform line on stdout", () => {
        // Arrange
        const stdout = "checksync 12.0.0 (linux-x64)\n";
        const result = {exitCode: 0, stdout, stderr: ""};

        // Act
        const removed = removeIntentionalDifferences(result);

        // Assert
        expect(removed.stdout).toBe(stdout);
    });

    it("should leave a result without a difference unchanged", () => {
        // Arrange
        const result = {exitCode: 3, stdout: "out\n", stderr: "err\n"};

        // Act
        const removed = removeIntentionalDifferences(result);

        // Assert
        expect(removed).toEqual(result);
    });

    it("should remove the platform field from JSON output", () => {
        // Arrange
        const result = {
            exitCode: 0,
            stdout: '{"version": "12.0.0", "platform": "linux-x64"}\n',
            stderr: "",
        };

        // Act
        const {stdout} = removeIntentionalDifferences(result);

        // Assert
        expect(stdout).toBe('{\n    "version": "12.0.0"\n}\n');
    });

    it.each(["--print-config", "--root", "root"])(
        "should remove the help for %s, which only the Rust has",
        (option) => {
            // Arrange
            const stdout =
                "    --cwd   Before.\n\n" +
                `    ${option.padEnd(17)}  The option.\n` +
                "                       More about it.\n\n" +
                "    --root-marker,-m   After.\n";
            const result = {exitCode: 0, stdout, stderr: ""};

            // Act
            const removed = removeIntentionalDifferences(result);

            // Assert
            expect(removed.stdout).toBe(
                "    --cwd   Before.\n\n    --root-marker,-m   After.\n",
            );
        },
    );

    it("should keep the help for rootMarker", () => {
        // Arrange
        const stdout =
            "    rootMarker          The marker.\n\n" +
            "    root                The folder.\n\n";
        const result = {exitCode: 0, stdout, stderr: ""};

        // Act
        const removed = removeIntentionalDifferences(result);

        // Assert
        expect(removed.stdout).toBe("    rootMarker          The marker.\n\n");
    });

    it("should remove the help line saying the --root folder is searched first", () => {
        // Arrange
        const paths = `${" ".repeat(23)}Paths within the config file\n`;
        const result = {
            exitCode: 0,
            stdout: `${" ".repeat(23)}If --root is given, that folder is searched first.\n\n${paths}`,
            stderr: "",
        };

        // Act
        const {stdout} = removeIntentionalDifferences(result);

        // Assert
        expect(stdout).toBe(paths);
    });

    it("should remove the help line saying --root and --root-marker override the config", () => {
        // Arrange
        const options = "    allowEmptyTags\n";
        const result = {
            exitCode: 0,
            stdout: `--root and --root-marker each override both root and rootMarker.\r\n\r\n${options}`,
            stderr: "",
        };

        // Act
        const {stdout} = removeIntentionalDifferences(result);

        // Assert
        expect(stdout).toBe(options);
    });

    it("should remove the plain JSON name from the configuration file names in the help", () => {
        // Arrange
        const names = `${" ".repeat(27)}.checksyncrc\n${" ".repeat(27)}.checksyncrc.json\n`;
        const result = {
            exitCode: 0,
            stdout: `${names}${" ".repeat(27)}checksync.json\n`,
            stderr: "",
        };

        // Act
        const {stdout} = removeIntentionalDifferences(result);

        // Assert
        expect(stdout).toBe(names);
    });

    it("should keep a plain JSON name that doesn't follow the configuration file names", () => {
        // Arrange
        const stdout = `${" ".repeat(27)}checksync.json\n`;
        const result = {exitCode: 0, stdout, stderr: ""};

        // Act
        const removed = removeIntentionalDifferences(result);

        // Assert
        expect(removed.stdout).toBe(stdout);
    });
});
