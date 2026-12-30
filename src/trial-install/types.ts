/**
 * The parts of a package's manifest that the trial install uses.
 */
export type Manifest = {
    readonly name: string;
    readonly version: string;
};

/**
 * A packed package, as it would be published to npm.
 */
export type PackedPackage = {
    readonly manifest: Manifest;

    /**
     * The name of the tarball's file, without its folder.
     */
    readonly fileName: string;

    /**
     * The contents of the tarball.
     */
    readonly contents: Buffer;
};

/**
 * What a finished command wrote, and the code it exited with.
 */
export type CommandResult = {
    readonly exitCode: number | null;
    readonly stdout: string;
    readonly stderr: string;
};

/**
 * What a command is expected to do.
 */
export type Expectation = {
    readonly exitCode: number;

    /**
     * Text that the standard output must contain.
     */
    readonly stdout?: string;

    /**
     * Text that the standard error must contain.
     */
    readonly stderr?: string;
};
