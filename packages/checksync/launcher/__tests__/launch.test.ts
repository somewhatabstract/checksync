import * as ChildProcess from "node:child_process";
import findBinary from "../find-binary";
import launch from "../launch";

jest.mock("node:child_process");
jest.mock("../find-binary");

const finishWith = (result: {
    error?: Error;
    signal?: string;
    status: number | null;
}) =>
    jest
        .spyOn(ChildProcess, "spawnSync")
        .mockReturnValue(
            result as unknown as ReturnType<typeof ChildProcess.spawnSync>,
        );

describe("#launch", () => {
    beforeEach(() => {
        jest.mocked(findBinary).mockReturnValue("/checksync");
        jest.spyOn(process, "kill").mockReturnValue(true);
        jest.spyOn(console, "error").mockReturnValue();
    });

    afterEach(() => {
        process.exitCode = undefined;
    });

    it("should run the binary with the arguments, sharing input and output", () => {
        // Arrange
        const spawnSpy = finishWith({status: 0});

        // Act
        launch(["-u", "a.js"]);

        // Assert
        expect(spawnSpy).toHaveBeenCalledWith("/checksync", ["-u", "a.js"], {
            stdio: "inherit",
        });
    });

    it("should exit with the binary's exit code", () => {
        // Arrange
        finishWith({status: 3});

        // Act
        launch([]);
        const {exitCode} = process;

        // Assert
        expect(exitCode).toBe(3);
    });

    it("should stop with the signal that stopped the binary", () => {
        // Arrange
        finishWith({status: null, signal: "SIGINT"});

        // Act
        launch([]);

        // Assert
        expect(process.kill).toHaveBeenCalledWith(process.pid, "SIGINT");
    });

    it("should fail when the binary can't be started", () => {
        // Arrange
        finishWith({status: null, error: new Error("EACCES")});

        // Act
        launch([]);
        const {exitCode} = process;

        // Assert
        expect(exitCode).toBe(5);
    });

    it("should say why the binary can't be started", () => {
        // Arrange
        finishWith({status: null, error: new Error("EACCES")});

        // Act
        launch([]);

        // Assert
        // eslint-disable-next-line no-console
        expect(console.error).toHaveBeenCalledWith(
            "Unable to run /checksync: EACCES",
        );
    });

    it("should say why the binary can't be found", () => {
        // Arrange
        jest.mocked(findBinary).mockImplementation(() => {
            throw new Error("not installed");
        });

        // Act
        launch([]);

        // Assert
        // eslint-disable-next-line no-console
        expect(console.error).toHaveBeenCalledWith("not installed");
    });
});
