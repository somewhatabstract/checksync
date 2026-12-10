/**
 * Remove a top-level field from output that is a JSON object.
 *
 * Output that isn't a JSON object, or that doesn't have the field, is left
 * exactly as it was. Otherwise the object is written again without the
 * field, indented by four spaces as checksync writes it, with the other
 * fields in the same order.
 *
 * @param output The output, which may or may not be JSON.
 * @param field The name of the field to remove.
 * @returns The output without the field.
 */
export default function removeJsonField(output: string, field: string): string {
    let value: unknown;
    try {
        value = JSON.parse(output);
    } catch {
        return output;
    }
    if (
        value == null ||
        typeof value !== "object" ||
        Array.isArray(value) ||
        !Object.hasOwn(value, field)
    ) {
        return output;
    }
    const {[field]: _, ...rest} = value as Record<string, unknown>;
    return `${JSON.stringify(rest, null, 4)}\n`;
}
