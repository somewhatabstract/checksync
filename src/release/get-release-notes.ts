/**
 * Get what a changelog says about one version.
 *
 * @param changelog The changelog, with a second-level heading for each version.
 * @param version The version to look for.
 * @returns The text below that version's heading.
 * @throws When the changelog has nothing about the version.
 */
export default function getReleaseNotes(
    changelog: string,
    version: string,
): string {
    const notes = changelog
        .split(/^## /m)
        .slice(1)
        .find((section) => section.split(/\r?\n/, 1)[0].trim() === version)
        ?.replace(/^.*/, "")
        .trim();
    if (!notes) {
        throw new Error(`The changelog has nothing about ${version}`);
    }
    return notes;
}
