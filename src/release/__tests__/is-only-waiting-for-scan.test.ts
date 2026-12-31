import {describe, expect, it} from "@rstest/core";
import isOnlyWaitingForScan from "../is-only-waiting-for-scan";

const SCANNING = `@checksync/linux-x64@1.0.0
└ ERR_PNPM_FAILED_TO_PUBLISH: Failed to publish package @checksync/linux-x64@1.0.0 (status 409 Conflict): {"error":"Cannot publish over previously staged version \\"1.0.0\\""}`;
const REFUSED = `@checksync/win32-x64@1.0.0
└ ERR_PNPM_FAILED_TO_PUBLISH: Failed to publish package @checksync/win32-x64@1.0.0 (status 403 Forbidden): {"error":"You do not have permission to publish"}`;

describe("#isOnlyWaitingForScan", () => {
    it("should be true when npm is still scanning every package that failed", () => {
        // Arrange
        const output = `Some packages failed to publish:\n${SCANNING}\n${SCANNING}`;

        // Act
        const result = isOnlyWaitingForScan(output);

        // Assert
        expect(result).toBe(true);
    });

    it.each<{description: string; output: string}>`
        description                                | output
        ${"a package failed for another reason"}   | ${`${SCANNING}\n${REFUSED}`}
        ${"there's no error for a single package"} | ${"Exited with code 1"}
    `("should be false when $description", ({output}) => {
        // Arrange

        // Act
        const result = isOnlyWaitingForScan(output);

        // Assert
        expect(result).toBe(false);
    });
});
