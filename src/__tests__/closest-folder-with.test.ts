import fs from "fs";
import os from "os";
import path from "path";
import closestFolderWith from "../closest-folder-with";

describe("#closestFolderWith", () => {
    const folders: Array<string> = [];

    /**
     * Make an empty folder that's removed after each test.
     *
     * @returns The folder's path, with its links resolved.
     */
    const makeFolder = (): string => {
        const folder = fs.realpathSync(
            fs.mkdtempSync(path.join(os.tmpdir(), "closest-")),
        );
        folders.push(folder);
        return folder;
    };

    afterEach(() => {
        for (const folder of folders.splice(0)) {
            fs.rmSync(folder, {recursive: true, force: true});
        }
    });

    it("should find the marker in the folder it starts from", () => {
        // Arrange
        const folder = makeFolder();
        fs.writeFileSync(path.join(folder, "marker"), "");

        // Act
        const result = closestFolderWith(folder, "marker");

        // Assert
        expect(result).toBe(folder);
    });

    it("should find the marker in a folder above the one it starts from", () => {
        // Arrange
        const folder = makeFolder();
        fs.writeFileSync(path.join(folder, "marker"), "");
        fs.mkdirSync(path.join(folder, "child"));

        // Act
        const result = closestFolderWith(path.join(folder, "child"), "marker");

        // Assert
        expect(result).toBe(folder);
    });

    it("should find the package.json of checksync's own folder by default", () => {
        // Arrange
        const checksyncFolder = path.join(__dirname, "..", "..");

        // Act
        const result = closestFolderWith(checksyncFolder, undefined);

        // Assert
        expect(result).toBe(checksyncFolder);
    });

    it("should throw when no folder has the marker", () => {
        // Arrange
        const folder = makeFolder();

        // Act
        const underTest = () =>
            closestFolderWith(folder, "no-such-marker-anywhere-at-all");

        // Assert
        expect(underTest).toThrow();
    });
});
