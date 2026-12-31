/**
 * Copy into this package the files that it publishes but the repository keeps
 * elsewhere. It runs before the package is packed.
 */
const fs = require("node:fs");
const path = require("node:path");

const PACKAGE = path.join(__dirname, "..");
const REPOSITORY = path.join(PACKAGE, "..", "..");

const files = {
    "README.md": "README.md",
    // Configuration files can point at this path for their schema, so it has
    // to stay the same from one release to the next.
    "dist/checksync.schema.json":
        "rust/crates/checksync-core/checksync.schema.json",
};

for (const [to, from] of Object.entries(files)) {
    const target = path.join(PACKAGE, to);
    fs.mkdirSync(path.dirname(target), {recursive: true});
    fs.copyFileSync(path.join(REPOSITORY, from), target);
}
