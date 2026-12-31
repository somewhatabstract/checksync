import {describe, expect, it} from "@rstest/core";
import getReleaseNotes from "../get-release-notes";

const CHANGELOG = `# checksync

## 1.1.0

### Minor Changes

- Second

## 1.1.0-next.0

- First
`;

describe("#getReleaseNotes", () => {
    it("should give everything below the version's heading, up to the next version", () => {
        // Arrange

        // Act
        const notes = getReleaseNotes(CHANGELOG, "1.1.0");

        // Assert
        expect(notes).toBe("### Minor Changes\n\n- Second");
    });

    it("should give the notes of the last version in the changelog", () => {
        // Arrange

        // Act
        const notes = getReleaseNotes(CHANGELOG, "1.1.0-next.0");

        // Assert
        expect(notes).toBe("- First");
    });

    it("should refuse a version that the changelog doesn't have", () => {
        // Arrange

        // Act
        const act = () => getReleaseNotes(CHANGELOG, "1.1");

        // Assert
        expect(act).toThrow("The changelog has nothing about 1.1");
    });
});
