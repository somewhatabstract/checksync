/**
 * The exit codes that a trial install expects from checksync.
 */
export enum ExitCode {
    SUCCESS = 0,
    DESYNCHRONIZED_BLOCKS = 3,
    CATASTROPHIC = 5,
}
