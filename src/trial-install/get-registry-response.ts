import {createHash} from "crypto";

import {PackedPackage} from "./types";

/**
 * When the registry says each package was published.
 *
 * Some package managers refuse packages that were published very recently.
 */
const PUBLISHED = "2020-01-01T00:00:00.000Z";

/**
 * Get what an npm registry holding only the given packages answers.
 *
 * It answers for a package's details, at `/<name>`, and for its tarball, at
 * the address those details give.
 *
 * @param packages The packages in the registry.
 * @param origin The start of the registry's address, such as
 * `http://localhost:4873`.
 * @param url The path that was asked for.
 * @returns The body to answer with, or `null` when there's nothing there.
 */
export default function getRegistryResponse(
    packages: ReadonlyArray<PackedPackage>,
    origin: string,
    url: string,
): Buffer | string | null {
    const requested = decodeURIComponent(url).slice(1);

    const tarball = packages.find(
        ({fileName}) => requested === `tarballs/${fileName}`,
    );
    if (tarball) {
        return tarball.contents;
    }

    const found = packages.find(({manifest}) => requested === manifest.name);
    if (!found) {
        return null;
    }
    const {manifest, fileName, contents} = found;
    const integrity = createHash("sha512").update(contents).digest("base64");
    return JSON.stringify({
        name: manifest.name,
        "dist-tags": {latest: manifest.version},
        time: {[manifest.version]: PUBLISHED},
        versions: {
            [manifest.version]: {
                ...manifest,
                dist: {
                    tarball: `${origin}/tarballs/${fileName}`,
                    integrity: `sha512-${integrity}`,
                },
            },
        },
    });
}
