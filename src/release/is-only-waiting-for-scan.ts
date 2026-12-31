/**
 * Determine if publishing only failed because npm has the versions already and
 * is still scanning them.
 *
 * An earlier run published them, but npm doesn't show versions that it's still
 * scanning, so Changesets tries to publish them again. npm then refuses with an
 * error that Changesets doesn't recognize.
 *
 * @param output What Changesets printed when publishing failed.
 * @returns Whether that's why every one of the packages failed.
 */
export default function isOnlyWaitingForScan(output: string): boolean {
    // Changesets prints a package's error after this character.
    const errors = output.split("\n").filter((line) => line.includes("└"));
    return (
        errors.length > 0 &&
        errors.every((error) =>
            /cannot publish over previously staged version/i.test(error),
        )
    );
}
