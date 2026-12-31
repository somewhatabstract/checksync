import {execFileSync} from "child_process";
import fs from "fs";
import path from "path";

import {PackedPackage} from "./types";

/**
 * Read a packed package from its tarball.
 *
 * @param folder The folder the tarball is in.
 * @param fileName The name of the tarball's file.
 * @returns The package, with the manifest it would be published with.
 */
export default function readPackedPackage(
    folder: string,
    fileName: string,
): PackedPackage {
    // It runs in the folder because some versions of tar take the colon in a
    // Windows path to mean another computer.
    const manifest = execFileSync(
        "tar",
        ["-xzOf", fileName, "package/package.json"],
        {cwd: folder, encoding: "utf8"},
    );
    return {
        manifest: JSON.parse(manifest),
        fileName,
        contents: fs.readFileSync(path.join(folder, fileName)),
    };
}
