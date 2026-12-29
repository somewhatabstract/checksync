import fs from "fs";
import path from "path";
import {clearCache} from "ancesdir";
import closestFolderWith from "../closest-folder-with";

describe("#closestFolderWith", () => {
    const realExistsSync = fs.existsSync;

    /**
     * Make the given paths, and only those, appear to exist.
     *
     * @param paths The absolute paths that exist.
     */
    const pathsExist = (...paths: Array<string>): void => {
        jest.spyOn(fs, "existsSync").mockImplementation((candidate) =>
            paths.includes(String(candidate)),
        );
    };

    beforeEach(() => {
        // ancesdir remembers the folders it has found, so a search in one
        // test would otherwise answer the same search in another.
        clearCache();
    });

    it("should find the marker in the folder it starts from", () => {
        // Arrange
        const folder = path.resolve("/repo");
        pathsExist(path.join(folder, "marker"));

        // Act
        const result = closestFolderWith(folder, "marker");

        // Assert
        expect(result).toBe(folder);
    });

    it("should find the marker in a folder above the one it starts from", () => {
        // Arrange
        const folder = path.resolve("/repo");
        pathsExist(path.join(folder, "marker"));

        // Act
        const result = closestFolderWith(path.join(folder, "child"), "marker");

        // Assert
        expect(result).toBe(folder);
    });

    it("should look for a package.json when given no marker", () => {
        // Arrange
        const folder = path.resolve("/repo");
        pathsExist(path.join(folder, "package.json"));

        // Act
        const result = closestFolderWith(folder, undefined);

        // Assert
        expect(result).toBe(folder);
    });

    it("should find the marker in the folder of ancesdir's own package", () => {
        // Arrange
        // This is the folder ancesdir's `closesdir` skips when a search starts
        // there. In checksync's bundle, it's checksync's own folder.
        const ancesdirFolder = path.dirname(
            path.dirname(require.resolve("ancesdir")),
        );
        const marker = path.join(ancesdirFolder, "marker");
        jest.spyOn(fs, "existsSync").mockImplementation((candidate) =>
            path.basename(String(candidate)) === "marker"
                ? candidate === marker
                : realExistsSync(candidate),
        );

        // Act
        const result = closestFolderWith(ancesdirFolder, "marker");

        // Assert
        expect(result).toBe(ancesdirFolder);
    });

    it("should throw when no folder has the marker", () => {
        // Arrange
        pathsExist();

        // Act
        const underTest = () =>
            closestFolderWith(path.resolve("/repo"), "marker");

        // Assert
        expect(underTest).toThrow();
    });
});
