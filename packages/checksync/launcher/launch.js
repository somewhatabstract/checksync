const {spawn} = require("node:child_process");

const {optionalDependencies} = require("../package.json");
const findBinary = require("./find-binary.js");

/**
 * The exit code for an unexpected failure, which the binary uses too.
 */
const CATASTROPHIC = 5;

/**
 * The signals that ask a process to stop.
 */
const STOP_SIGNALS = ["SIGINT", "SIGTERM", "SIGHUP"];

/**
 * Write why the binary couldn't be run, and exit with an error.
 *
 * @param {string} message The reason.
 */
const fail = (message) => {
    // eslint-disable-next-line no-console
    console.error(message);
    process.exitCode = CATASTROPHIC;
};

/**
 * Run the checksync binary for this computer, and exit as it does.
 *
 * The binary reads and writes this process's own input and output. When it
 * can't be found or started, an error is written and the exit code is 5.
 *
 * @param {string[]} args The command-line arguments to give it.
 */
module.exports = function launch(args) {
    let binary;
    try {
        binary = findBinary(
            process.platform,
            process.arch,
            Object.keys(optionalDependencies),
            require.resolve,
        );
    } catch (error) {
        fail(error.message);
        return;
    }

    const child = spawn(binary, args, {stdio: "inherit"});

    // Otherwise, stopping only this process would leave the binary running,
    // and perhaps changing files.
    const forward = (signal) => child.kill(signal);
    for (const signal of STOP_SIGNALS) {
        process.on(signal, forward);
    }

    child.on("error", (error) => {
        fail(`Unable to run ${binary}: ${error.message}`);
    });
    child.on("exit", (code, signal) => {
        for (const stopSignal of STOP_SIGNALS) {
            process.off(stopSignal, forward);
        }
        // A signal that stopped the binary has to stop this process too, so
        // that a shell or script sees what happened. The exit code only
        // matters if the signal doesn't stop it.
        process.exitCode = code ?? CATASTROPHIC;
        if (signal) {
            process.kill(process.pid, signal);
        }
    });
};
