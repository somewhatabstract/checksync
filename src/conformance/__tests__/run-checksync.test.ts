import {describe, expect, it, rs} from "@rstest/core";
import * as ChildProcess from "child_process";

import runChecksync from "../run-checksync";

rs.mock("child_process");

describe("#runChecksync", () => {
    it("should run the executable with the arguments in the given folder", () => {
        // Arrange
        const spawnSyncSpy = rs
            .spyOn(ChildProcess, "spawnSync")
            .mockReturnValue({
                status: 0,
                stdout: "",
                stderr: "",
            } as any);

        // Act
        runChecksync("/checksync", ["--json"], "/repo");

        // Assert
        expect(spawnSyncSpy).toHaveBeenCalledWith(
            "/checksync",
            ["--json"],
            expect.objectContaining({cwd: "/repo"}),
        );
    });

    it("should disable color so the output is plain text", () => {
        // Arrange
        const spawnSyncSpy = rs
            .spyOn(ChildProcess, "spawnSync")
            .mockReturnValue({
                status: 0,
                stdout: "",
                stderr: "",
            } as any);

        // Act
        runChecksync("/checksync", [], "/repo");

        // Assert
        expect(spawnSyncSpy).toHaveBeenCalledWith(
            expect.anything(),
            expect.anything(),
            expect.objectContaining({
                env: expect.objectContaining({FORCE_COLOR: "0"}),
            }),
        );
    });

    it("should not run as GitHub Actions so no annotations are written", () => {
        // Arrange
        rs.spyOn(process, "env", "get").mockReturnValue({
            ...process.env,
            GITHUB_ACTIONS: "true",
            GITHUB_WORKSPACE: "/repo",
        });
        const spawnSyncSpy = rs
            .spyOn(ChildProcess, "spawnSync")
            .mockReturnValue({
                status: 0,
                stdout: "",
                stderr: "",
            } as any);

        // Act
        runChecksync("/checksync", [], "/repo");
        const env = spawnSyncSpy.mock.calls[0][2]?.env ?? {};

        // Assert
        expect(
            ["GITHUB_ACTIONS", "GITHUB_WORKSPACE"].filter((key) => key in env),
        ).toEqual([]);
    });

    it("should return the exit code and output of the run", () => {
        // Arrange
        rs.spyOn(ChildProcess, "spawnSync").mockReturnValue({
            status: 3,
            stdout: "out",
            stderr: "err",
        } as any);

        // Act
        const result = runChecksync("/checksync", [], "/repo");

        // Assert
        expect(result).toEqual({exitCode: 3, stdout: "out", stderr: "err"});
    });

    it("should throw if the process could not be started", () => {
        // Arrange
        rs.spyOn(ChildProcess, "spawnSync").mockReturnValue({
            error: new Error("ENOENT"),
        } as any);

        // Act
        const act = () => runChecksync("/checksync", [], "/repo");

        // Assert
        expect(act).toThrow("ENOENT");
    });

    it("should throw if the process was killed since there is no exit code to record", () => {
        // Arrange
        rs.spyOn(ChildProcess, "spawnSync").mockReturnValue({
            status: null,
            signal: "SIGKILL",
        } as any);

        // Act
        const act = () => runChecksync("/checksync", [], "/repo");

        // Assert
        expect(act).toThrow("checksync was terminated by signal SIGKILL");
    });
});
