import path from "path";
import {ancesdir} from "ancesdir";

/**
 * Find the closest folder, at or above a folder, that contains a marker.
 *
 * ancesdir's `closesdir` skips a starting folder that holds the
 * `package.json` closest to ancesdir's own code, which in checksync's bundle
 * is checksync's own folder. So the search starts from a name inside the
 * folder instead, which checks the folder itself first.
 *
 * @param folder The absolute path of the folder to start from.
 * @param marker The name of the file or folder to look for. Defaults to
 * `package.json`.
 * @returns The absolute path of the closest folder containing the marker.
 * @throws An error if no such folder exists.
 */
export default function closestFolderWith(
    folder: string,
    marker: string | undefined,
): string {
    return ancesdir(path.join(folder, "_"), marker);
}
