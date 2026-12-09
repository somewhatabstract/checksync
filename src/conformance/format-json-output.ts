/**
 * Sort the keys of every object in a JSON value, keeping array order.
 */
const sortKeys = (value: unknown): unknown => {
    if (Array.isArray(value)) {
        return value.map(sortKeys);
    }
    if (value != null && typeof value === "object") {
        return Object.fromEntries(
            Object.entries(value)
                .map(([key, item]): [string, unknown] => [key, sortKeys(item)])
                .sort(([a], [b]) => (a < b ? -1 : 1)),
        );
    }
    return value;
};

/**
 * Format JSON output so that it can be compared structurally.
 *
 * Output that is JSON is written again with every object's keys sorted and
 * an indent of four spaces, so that neither the order of keys nor the
 * spacing affects the comparison. Output that isn't JSON, such as none at
 * all, is left as it was, so that it shows as written.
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
    return `${JSON.stringify(sortKeys(value), null, 4)}\n`;
}
