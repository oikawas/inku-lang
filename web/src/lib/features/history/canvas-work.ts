/** The saved work last named on the canvas, with the picture it was named for. */
export type HeldWork<T> = { item: T; result: unknown };

/** The saved work the canvas shows. A drawing that starts lets go of the opened
 *  work while its picture stays: until another picture replaces it, or none is
 *  left, the work is still the one on the canvas. */
export function workOnCanvas<T>(live: T | null, held: HeldWork<T> | null, result: unknown): T | null {
	return live ?? (held && result && held.result === result ? held.item : null);
}
