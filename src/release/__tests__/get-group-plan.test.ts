import {describe, expect, it} from "@rstest/core";
import path from "path";

import getGroupPlan from "../get-group-plan";

const FOLDER = path.resolve("tarballs");
const PACKED = {
    manifest: {name: "@checksync/linux-x64", version: "1.2.3"},
    fileName: "linux-x64.tgz",
    contents: Buffer.from("tarball"),
};

describe("#getGroupPlan", () => {
    it("should plan only the group, each package with its tarball", () => {
        // Arrange
        const planned = {
            name: "@checksync/linux-x64",
            version: "1.2.3",
            tag: "next",
        };
        const other = {
            ...PACKED,
            manifest: {name: "checksync", version: "1.2.3"},
        };

        // Act
        const plan = getGroupPlan(1, [planned], [other, PACKED], FOLDER);

        // Assert
        expect(plan).toEqual({
            version: 1,
            plan: [
                [
                    {
                        ...planned,
                        tarball: {
                            path: path.join(FOLDER, "linux-x64.tgz"),
                            integrity:
                                "sha256-20tNDRy0gL+a7qJTdxwA/r5ifyNnZfo31qVhTweaOqA=",
                        },
                    },
                ],
            ],
        });
    });

    it.each([
        {name: "@checksync/linux-x64", version: "1.2.4"},
        {name: "@checksync/linux-arm64", version: "1.2.3"},
    ])("should refuse $name@$version, which has no tarball", (planned) => {
        // Arrange

        // Act
        const act = () => getGroupPlan(1, [planned], [PACKED], FOLDER);

        // Assert
        expect(act).toThrow(
            `There's no tarball of ${planned.name}@${planned.version}`,
        );
    });
});
