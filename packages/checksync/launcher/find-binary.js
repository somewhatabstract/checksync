/**
 * Find the checksync binary for a kind of computer.
 *
 * Each binary is in its own optional package, and package managers install
 * only the one that matches the computer.
 *
 * @param {string} platform The operating system, as in `process.platform`.
 * @param {string} arch The kind of processor, as in `process.arch`.
 * @param {string[]} packages The names of all the binary packages.
 * @param {(request: string) => string} resolve Resolves a file in a package,
 * as `require.resolve` does.
 * @returns {string} The path of the binary.
 * @throws {Error} When there's no binary for that kind of computer, or its
 * package isn't installed.
 */
module.exports = function findBinary(platform, arch, packages, resolve) {
    const name = `@checksync/${platform}-${arch}`;
    if (!packages.includes(name)) {
        throw new Error(
            `checksync doesn't support ${platform}-${arch}. ` +
                `These packages have its binaries: ${packages.join(", ")}`,
        );
    }

    const file = platform === "win32" ? "checksync.exe" : "checksync";
    try {
        return resolve(`${name}/${file}`);
    } catch {
        throw new Error(
            `checksync can't find its binary, which is in the optional package ${name}.\n` +
                "Install your dependencies again, without leaving out optional ones " +
                "(such as with --omit=optional or --no-optional).\n" +
                "If node_modules came from another kind of computer, install on this one instead.",
        );
    }
};
