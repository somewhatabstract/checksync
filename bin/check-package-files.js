/* eslint-disable no-console */
/**
 * Fail unless the package in the current folder has all of its files.
 *
 * Packing leaves out a missing file without an error, so a platform package
 * could otherwise be published without its binary.
 */
const fs = require("fs");
const path = require("path");

const {name, files} = require(path.resolve("package.json"));

const missing = files.filter((file) => !fs.existsSync(file));
if (missing.length) {
    console.error(`${name} can't be packed without ${missing.join(", ")}`);
    process.exit(1);
}
