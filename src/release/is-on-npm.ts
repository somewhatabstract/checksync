import {PlannedPackage} from "./types";

/**
 * Determine if npm offers a version of a package for installing.
 *
 * npm scans each new version for malware first, so this is `false` for some
 * minutes after the version was published.
 *
 * @param planned The package and its version.
 * @returns A promise of whether the version can be installed. It's `false` too
 * when npm can't be reached.
 */
export default async function isOnNpm({
    name,
    version,
}: PlannedPackage): Promise<boolean> {
    try {
        // This is the document that package managers pick a version from.
        const response = await fetch(
            `https://registry.npmjs.org/${name.replace("/", "%2f")}`,
            {
                headers: {
                    accept: "application/vnd.npm.install-v1+json",
                    "cache-control": "no-cache",
                },
            },
        );
        if (!response.ok) {
            return false;
        }
        const {versions} = (await response.json()) as {
            versions?: Record<string, unknown>;
        };
        return versions != null && Object.hasOwn(versions, version);
    } catch {
        return false;
    }
}
