import {describe, expect, it, rs} from "@rstest/core";
import * as Timers from "timers/promises";

import * as IsOnNpm from "../is-on-npm";
import waitUntilOnNpm from "../wait-until-on-npm";

rs.mock("timers/promises");
rs.mock("../is-on-npm");

const LINUX = {name: "@checksync/linux-x64", version: "1.2.3"};
const MACOS = {name: "@checksync/darwin-x64", version: "1.2.3"};

describe("#waitUntilOnNpm", () => {
    it("should not wait when npm offers every package", async () => {
        // Arrange
        rs.spyOn(IsOnNpm, "default").mockResolvedValue(true);
        const sleepSpy = rs.spyOn(Timers, "setTimeout");

        // Act
        await waitUntilOnNpm([LINUX, MACOS], 1);

        // Assert
        expect(sleepSpy).not.toHaveBeenCalled();
    });

    it("should ask again only for the packages that npm didn't offer yet", async () => {
        // Arrange
        const isOnNpmSpy = rs
            .spyOn(IsOnNpm, "default")
            .mockResolvedValue(true)
            .mockResolvedValueOnce(true)
            .mockResolvedValueOnce(false);

        // Act
        await waitUntilOnNpm([LINUX, MACOS], 1);
        const asked = isOnNpmSpy.mock.calls.map(([planned]) => planned);

        // Assert
        expect(asked).toEqual([LINUX, MACOS, MACOS]);
    });

    it("should name the missing packages when the time is up", async () => {
        // Arrange
        rs.spyOn(IsOnNpm, "default").mockImplementation((planned) =>
            Promise.resolve(planned === LINUX),
        );

        // Act
        const act = () => waitUntilOnNpm([LINUX, MACOS], 1);

        // Assert
        await expect(act).rejects.toThrow(
            "After 1 minutes, npm still doesn't offer @checksync/darwin-x64@1.2.3",
        );
    });
});
