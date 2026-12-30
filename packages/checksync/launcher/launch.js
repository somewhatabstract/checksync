const {spawnSync} = require("node:child_process");

const {optionalDependencies} = require("../package.json");
const findBinary = require("./find-binary.js");

/**
 * The exit code for an unexpected failure, which the binary uses too.
 */
const CATASTROPHIC = 5;

/**
 * Run the checksync binary for this computer, and exit as it does.
 *
 * The binary reads and writes this process's own input and output. When it
 * can't be found or started, an error is written and the exit code is 5.
 *
 * @param {string[]} args The command-line arguments to give it.
 */
module.exports = function launch(args) {
    try {
        const binary = findBinary(
            process.platform,
            process.arch,
            Object.keys(optionalDependencies),
            require.resolve,
        );
        const {error, signal, status} = spawnSync(binary, args, {
            stdio: "inherit",
        });
        if (error) {
            throw new Error(`Unable to run ${binary}: ${error.message}`);
        }
        // A signal that stopped the binary, such as from Ctrl+C, has to stop
        // this process too, so that a shell or script sees what happened. The
        // exit code only matters if the signal doesn't stop it.
        process.exitCode = status ?? CATASTROPHIC;
        if (signal) {
            process.kill(process.pid, signal);
        }
    } catch (error) {
        // eslint-disable-next-line no-console
        console.error(error.message);
        process.exitCode = CATASTROPHIC;
    }
};
