import parseAllowlist from "../parse-allowlist";

describe("#parseAllowlist", () => {
    it("should return the id on each line", () => {
        // Arrange
        const text = "cli/help\nexamples/a.check-only\n";

        // Act
        const result = parseAllowlist(text);

        // Assert
        expect([...result]).toEqual(["cli/help", "examples/a.check-only"]);
    });

    it("should read lines that end with CRLF", () => {
        // Arrange
        const text = "cli/help\r\ncli/version\r\n";

        // Act
        const result = parseAllowlist(text);

        // Assert
        expect([...result]).toEqual(["cli/help", "cli/version"]);
    });

    it("should leave out comments", () => {
        // Arrange
        const text = "# A heading\ncli/help # after an id\n";

        // Act
        const result = parseAllowlist(text);

        // Assert
        expect([...result]).toEqual(["cli/help"]);
    });

    it("should skip blank lines", () => {
        // Arrange
        const text = "\n  \ncli/help\n\n";

        // Act
        const result = parseAllowlist(text);

        // Assert
        expect([...result]).toEqual(["cli/help"]);
    });

    it("should trim spaces around an id", () => {
        // Arrange
        const text = "  cli/help\t\n";

        // Act
        const result = parseAllowlist(text);

        // Assert
        expect([...result]).toEqual(["cli/help"]);
    });
});
