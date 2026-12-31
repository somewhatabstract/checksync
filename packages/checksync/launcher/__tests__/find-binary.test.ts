import {describe, expect, it} from "@rstest/core";
import findBinary from "../find-binary";

const PACKAGES = ["@checksync/linux-x64", "@checksync/win32-x64"];

describe("#findBinary", () => {
    it("should return the path of the binary in the computer's package", () => {
        // Arrange
        const resolve = (request: string) => `/node_modules/${request}`;

        // Act
        const result = findBinary("linux", "x64", PACKAGES, resolve);

        // Assert
        expect(result).toBe("/node_modules/@checksync/linux-x64/checksync");
    });

    it("should look for an .exe file on Windows", () => {
        // Arrange
        const resolve = (request: string) => `/node_modules/${request}`;

        // Act
        const result = findBinary("win32", "x64", PACKAGES, resolve);

        // Assert
        expect(result).toBe("/node_modules/@checksync/win32-x64/checksync.exe");
    });

    it("should say that a kind of computer without a package isn't supported", () => {
        // Arrange
        const resolve = (request: string) => request;

        // Act
        const act = () => findBinary("sunos", "x64", PACKAGES, resolve);

        // Assert
        expect(act).toThrow("checksync doesn't support sunos-x64.");
    });

    it("should name the package to install when it's missing", () => {
        // Arrange
        const resolve = () => {
            throw new Error("Cannot find module");
        };

        // Act
        const act = () => findBinary("linux", "x64", PACKAGES, resolve);

        // Assert
        expect(act).toThrow("in the optional package @checksync/linux-x64.");
    });
});
