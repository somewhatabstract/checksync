import {describe, expect, it, rs} from "@rstest/core";
import isOnNpm from "../is-on-npm";

const PLANNED = {name: "@checksync/linux-x64", version: "1.2.3"};

/**
 * Fake what npm answers for a package's details.
 */
const fakeResponse = (body: unknown, status = 200) =>
    rs
        .spyOn(global, "fetch")
        .mockResolvedValue(new Response(JSON.stringify(body), {status}));

describe("#isOnNpm", () => {
    it("should be true for a version that npm lists", async () => {
        // Arrange
        fakeResponse({versions: {"1.2.2": {}, "1.2.3": {}}});

        // Act
        const result = await isOnNpm(PLANNED);

        // Assert
        expect(result).toBe(true);
    });

    it("should ask npm for the package by its encoded name", async () => {
        // Arrange
        const fetchSpy = fakeResponse({});

        // Act
        await isOnNpm(PLANNED);

        // Assert
        expect(fetchSpy).toHaveBeenCalledWith(
            "https://registry.npmjs.org/%40checksync%2Flinux-x64",
            expect.anything(),
        );
    });

    it.each([
        {body: {versions: {"1.2.2": {}}}, status: 200, when: "older versions"},
        {body: {}, status: 200, when: "no versions"},
        {body: {versions: {"1.2.3": {}}}, status: 500, when: "an error"},
    ])(
        "should be false when npm answers with $when",
        async ({body, status}) => {
            // Arrange
            fakeResponse(body, status);

            // Act
            const result = await isOnNpm(PLANNED);

            // Assert
            expect(result).toBe(false);
        },
    );

    it("should be false when npm can't be reached", async () => {
        // Arrange
        rs.spyOn(global, "fetch").mockRejectedValue(new Error("offline"));

        // Act
        const result = await isOnNpm(PLANNED);

        // Assert
        expect(result).toBe(false);
    });
});
