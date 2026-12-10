/**
 * Sort the keys of every object in a JSON value, keeping array order.
 *
 * The keys of an object that `keepOrder` names are kept in their order,
 * though the objects within it are still sorted.
 */
const sortKeys = (
    value: unknown,
    keepOrder: ReadonlySet<string> = new Set(),
): unknown => {
    if (Array.isArray(value)) {
        return value.map((item) => sortKeys(item));
    }
    if (value != null && typeof value === "object") {
        const entries = Object.entries(value).map(
            ([key, item]): [string, unknown] => [
                key,
                keepOrder.has(key) &&
                item != null &&
                typeof item === "object" &&
                !Array.isArray(item)
                    ? Object.fromEntries(
                          Object.entries(item).map(
                              ([name, inner]): [string, unknown] => [
                                  name,
                                  sortKeys(inner),
                              ],
                          ),
                      )
                    : sortKeys(item),
            ],
        );
        return Object.fromEntries(entries.sort(([a], [b]) => (a < b ? -1 : 1)));
    }
    return value;
};

/**
 * Format JSON output so that it can be compared structurally.
 *
 * Output that is a JSON object is written again with every object's keys
 * sorted and an indent of four spaces, so that neither the order of keys nor
 * the spacing affects the comparison. The one exception is the top-level
 * `files` object, whose files stay in the order checksync reported them,
 * since that order is part of its behavior. Output that isn't JSON, such as
 * none at all, is left as it was, so that it shows as written.
 *
 * @param output The output, after normalization.
 * @returns The output in a form that can be compared structurally.
 */
export default function formatJsonOutput(output: string): string {
    let value: unknown;
    try {
        value = JSON.parse(output);
    } catch {
        return output;
    }
    const files = new Set(["files"]);
    return `${JSON.stringify(sortKeys(value, files), null, 4)}\n`;
}
