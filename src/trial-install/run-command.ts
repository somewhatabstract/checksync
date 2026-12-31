import {spawn} from "child_process";
import {text} from "stream/consumers";

import {CommandResult} from "./types";

/**
 * Run a command and wait for it to finish.
 *
 * Settings that a package manager passed to this process are left out, so
 * that the command behaves as it would when typed.
 *
 * @param command The command, and its arguments, separated by spaces.
 * @param cwd The folder to run it in.
 * @returns What it wrote, and the code it exited with.
 */
export default async function runCommand(
    command: string,
    cwd: string,
): Promise<CommandResult> {
    const env = Object.fromEntries(
        Object.entries(process.env).filter(([name]) => !/^p?npm_/i.test(name)),
    );
    // Package managers are scripts on Windows, which only a shell can run.
    const child = spawn(command, {cwd, env, shell: true});
    const exited = new Promise<number | null>((resolve, reject) => {
        child.on("error", reject);
        child.on("close", resolve);
    });
    const [exitCode, stdout, stderr] = await Promise.all([
        exited,
        text(child.stdout),
        text(child.stderr),
    ]);
    return {exitCode, stdout, stderr};
}
