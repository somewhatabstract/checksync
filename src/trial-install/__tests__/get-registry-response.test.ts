import {describe, expect, it} from "@rstest/core";
import getRegistryResponse from "../get-registry-response";

const ORIGIN = "http://localhost:1";
const PACKAGE = {
    manifest: {name: "@checksync/linux-x64", version: "1.2.3", os: ["linux"]},
    fileName: "linux-x64.tgz",
    contents: Buffer.from("tarball"),
};

describe("#getRegistryResponse", () => {
    it("should give the details of a package asked for by its encoded name", () => {
        // Arrange
        const url = "/@checksync%2flinux-x64";

        // Act
        const response = getRegistryResponse([PACKAGE], ORIGIN, url);
        const details = JSON.parse(String(response));

        // Assert
        expect(details).toEqual({
            name: "@checksync/linux-x64",
            "dist-tags": {latest: "1.2.3"},
            time: {"1.2.3": expect.any(String)},
            versions: {
                "1.2.3": {
                    ...PACKAGE.manifest,
                    dist: {
                        tarball: "http://localhost:1/tarballs/linux-x64.tgz",
                        integrity: expect.stringMatching(/^sha512-/),
                    },
                },
            },
        });
    });

    it("should give the tarball at the address in the details", () => {
        // Arrange
        const url = "/tarballs/linux-x64.tgz";

        // Act
        const response = getRegistryResponse([PACKAGE], ORIGIN, url);

        // Assert
        expect(response).toBe(PACKAGE.contents);
    });

    it("should have nothing for a package it doesn't hold", () => {
        // Arrange
        const url = "/left-pad";

        // Act
        const response = getRegistryResponse([PACKAGE], ORIGIN, url);

        // Assert
        expect(response).toBeNull();
    });
});
