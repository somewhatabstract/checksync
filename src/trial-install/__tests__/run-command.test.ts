import {describe, expect, it, rs} from "@rstest/core";
import * as ChildProcess from "child_process";
import {EventEmitter} from "events";
import {Readable} from "stream";

import runCommand from "../run-command";

rs.mock("child_process");

/**
 * Fake a command that writes `stdout` and `stderr`, then ends with `event`.
 */
const fakeCommand = (
    event: [name: "close" | "error", value: number | Error],
    stdout = "",
    stderr = "",
) =>
    rs.spyOn(ChildProcess, "spawn").mockImplementation(() => {
        const child = Object.assign(new EventEmitter(), {
            stdout: Readable.from([stdout]),
            stderr: Readable.from([stderr]),
        });
        process.nextTick(() => child.emit(...event));
        return child as unknown as ChildProcess.ChildProcess;
    });

describe("#runCommand", () => {
    it("should give what the command wrote with its exit code", async () => {
        // Arrange
        fakeCommand(["close", 3], "out", "err");

        // Act
        const result = await runCommand("npx checksync", "/project");

        // Assert
        expect(result).toEqual({exitCode: 3, stdout: "out", stderr: "err"});
    });

    it("should reject when the command can't be started", async () => {
        // Arrange
        fakeCommand(["error", new Error("ENOENT")]);

        // Act
        const act = () => runCommand("npx checksync", "/project");

        // Assert
        await expect(act).rejects.toThrow("ENOENT");
    });

    it("should leave out the settings of the package manager running us", async () => {
        // Arrange
        const spawnSpy = fakeCommand(["close", 0]);
        rs.spyOn(process, "env", "get").mockReturnValue({
            PATH: "/bin",
            npm_config_registry: "http://elsewhere",
            pnpm_config_registry: "http://elsewhere",
        });

        // Act
        await runCommand("npm install", "/project");

        // Assert
        expect(spawnSpy).toHaveBeenCalledWith(
            "npm install",
            expect.objectContaining({env: {PATH: "/bin"}}),
        );
    });
});
