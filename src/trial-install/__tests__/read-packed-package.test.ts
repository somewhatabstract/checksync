import {describe, expect, it, rs} from "@rstest/core";
import * as ChildProcess from "child_process";
import fs from "fs";

import readPackedPackage from "../read-packed-package";

rs.mock("child_process");

describe("#readPackedPackage", () => {
    it("should give the manifest in the tarball with the tarball's contents", () => {
        // Arrange
        const manifest = {name: "checksync", version: "1.2.3"};
        const contents = Buffer.from("tarball");
        rs.spyOn(ChildProcess, "execFileSync").mockReturnValue(
            JSON.stringify(manifest),
        );
        rs.spyOn(fs, "readFileSync").mockReturnValue(contents);

        // Act
        const result = readPackedPackage("/tarballs", "checksync.tgz");

        // Assert
        expect(result).toEqual({
            manifest,
            fileName: "checksync.tgz",
            contents,
        });
    });
});
