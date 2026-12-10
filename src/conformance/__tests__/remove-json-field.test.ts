import removeJsonField from "../remove-json-field";

describe("#removeJsonField", () => {
    it("should remove the field and keep the others in order", () => {
        // Arrange
        const output =
            '{"version": "1.0.0", "platform": "linux-x64", "files": {}}';

        // Act
        const result = removeJsonField(output, "platform");

        // Assert
        expect(result).toBe('{\n    "version": "1.0.0",\n    "files": {}\n}\n');
    });

    it("should leave an object without the field as it was", () => {
        // Arrange
        const output = '{"version":"1.0.0"}';

        // Act
        const result = removeJsonField(output, "platform");

        // Assert
        expect(result).toBe(output);
    });

    it("should leave output that isn't JSON as it was", () => {
        // Arrange
        const output = "🎉  Everything is in sync!\n";

        // Act
        const result = removeJsonField(output, "platform");

        // Assert
        expect(result).toBe(output);
    });

    it.each(["null", '["platform"]', '"platform"'])(
        "should leave JSON that isn't an object as it was: %s",
        (output) => {
            // Arrange

            // Act
            const result = removeJsonField(output, "platform");

            // Assert
            expect(result).toBe(output);
        },
    );

    it("should leave a nested field of the same name", () => {
        // Arrange
        const output = '{"files": {"platform": 1}}';

        // Act
        const result = removeJsonField(output, "platform");

        // Assert
        expect(result).toBe(output);
    });
});
