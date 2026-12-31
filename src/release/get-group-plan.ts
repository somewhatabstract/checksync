import {createHash} from "crypto";
import path from "path";

import {PackedPackage} from "../trial-install/types";
import {PlannedPackage, PlannedTarball, PublishPlan} from "./types";

/**
 * Get the plan for publishing one group of packages from their tarballs.
 *
 * Changesets can publish the group with this plan.
 *
 * @param version The version of the plan's format.
 * @param group The packages to publish.
 * @param packed All the packed packages.
 * @param folder The full path of the folder with their tarballs.
 * @returns The plan, with only this group in it.
 * @throws When a package has no tarball of the planned version.
 */
export default function getGroupPlan(
    version: number,
    group: ReadonlyArray<PlannedPackage>,
    packed: ReadonlyArray<PackedPackage>,
    folder: string,
): PublishPlan<PlannedTarball> {
    const withTarballs = group.map((planned) => {
        const found = packed.find(
            ({manifest}) =>
                manifest.name === planned.name &&
                manifest.version === planned.version,
        );
        if (!found) {
            throw new Error(
                `There's no tarball of ${planned.name}@${planned.version}`,
            );
        }
        const hash = createHash("sha256").update(found.contents);
        return {
            ...planned,
            tarball: {
                path: path.join(folder, found.fileName),
                integrity: `sha256-${hash.digest("base64")}`,
            },
        };
    });
    return {version, plan: [withTarballs]};
}
