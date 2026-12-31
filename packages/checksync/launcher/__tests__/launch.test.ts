import {afterEach, beforeEach, describe, expect, it, rs} from "@rstest/core";
import {EventEmitter} from "node:events";
import launch from "../launch";

// The launcher is CommonJS, so its `require` calls are what need mocking.
const {findBinary, spawn} = rs.hoisted(() => ({
    findBinary: rs.fn(),
    spawn: rs.fn(),
}));
rs.mockRequire("node:child_process", () => ({spawn}));
rs.mockRequire("../find-binary.js", () => findBinary);

/**
 * Fake the running binary, so that a test can end it by emitting an event.
 */
const fakeChild = () => {
    const child = Object.assign(new EventEmitter(), {kill: rs.fn()});
    spawn.mockReturnValue(child);
    return child;
};

describe("#launch", () => {
    beforeEach(() => {
        findBinary.mockReturnValue("/checksync");
        rs.spyOn(process, "kill").mockReturnValue(true);
        rs.spyOn(console, "error").mockReturnValue();
    });

    afterEach(() => {
        process.exitCode = undefined;
        for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
            process.removeAllListeners(signal);
        }
    });

    it("should run the binary with the arguments, sharing input and output", () => {
        // Arrange
        fakeChild();

        // Act
        launch(["-u", "a.js"]);

        // Assert
        expect(spawn).toHaveBeenCalledWith("/checksync", ["-u", "a.js"], {
            stdio: "inherit",
        });
    });

    it("should exit with the binary's exit code", () => {
        // Arrange
        const child = fakeChild();

        // Act
        launch([]);
        child.emit("exit", 3, null);
        const {exitCode} = process;

        // Assert
        expect(exitCode).toBe(3);
    });

    it("should stop with the signal that stopped the binary", () => {
        // Arrange
        const child = fakeChild();

        // Act
        launch([]);
        child.emit("exit", null, "SIGINT");

        // Assert
        expect(process.kill).toHaveBeenCalledWith(process.pid, "SIGINT");
    });

    it.each(["SIGINT", "SIGTERM", "SIGHUP"])(
        "should stop the binary when it's asked to stop by %s",
        (signal) => {
            // Arrange
            const child = fakeChild();

            // Act
            launch([]);
            process.emit(signal as "SIGINT", signal as "SIGINT");

            // Assert
            expect(child.kill).toHaveBeenCalledWith(signal);
        },
    );

    it("should no longer catch signals once the binary has stopped", () => {
        // Arrange
        const child = fakeChild();

        // Act
        launch([]);
        child.emit("exit", null, "SIGTERM");
        const listeners = process.listeners("SIGTERM");

        // Assert
        expect(listeners).toEqual([]);
    });

    it("should fail when the binary can't be started", () => {
        // Arrange
        const child = fakeChild();

        // Act
        launch([]);
        child.emit("error", new Error("EACCES"));
        const {exitCode} = process;

        // Assert
        expect(exitCode).toBe(5);
    });

    it("should say why the binary can't be started", () => {
        // Arrange
        const child = fakeChild();

        // Act
        launch([]);
        child.emit("error", new Error("EACCES"));

        // Assert
        // eslint-disable-next-line no-console
        expect(console.error).toHaveBeenCalledWith(
            "Unable to run /checksync: EACCES",
        );
    });

    it("should say why the binary can't be found", () => {
        // Arrange
        findBinary.mockImplementation(() => {
            throw new Error("not installed");
        });

        // Act
        launch([]);

        // Assert
        // eslint-disable-next-line no-console
        expect(console.error).toHaveBeenCalledWith("not installed");
    });
});
