/**
 * A package that a release is to publish, as Changesets plans it.
 */
export type PlannedPackage = {
    readonly name: string;
    readonly version: string;
};

/**
 * The packages to publish, in groups.
 *
 * Each group depends only on packages in the groups before it.
 */
export type PublishPlan<Package = PlannedPackage> = {
    /**
     * The version of the plan's format, not of a package.
     */
    readonly version: number;
    readonly plan: ReadonlyArray<ReadonlyArray<Package>>;
};

/**
 * A planned package, with the tarball to publish.
 */
export type PlannedTarball = PlannedPackage & {
    readonly tarball: {
        readonly path: string;
        readonly integrity: string;
    };
};
