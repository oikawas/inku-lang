// The moves of one picture, as numbers. Everything here is in fractions of the paper.

/** What moves when a thing is held: the instruction lines, the drawn instructions, where it is and how far it may go. */
export type GrabPiece = {
	lines: number[];
	instructions: number[];
	box: [number, number, number, number];
	dx: [number, number];
	dy: [number, number];
};

export type GrabUnit = {
	id: number;
	title: string | null;
	thing: number | null;
	text: string;
	/** The thing by itself; null when it cannot be held. */
	alone: GrabPiece | null;
	/** The thing with what lies over it. */
	together: GrabPiece | null;
	reason: string | null;
};

export type GrabWay = { dx: number; dy: number };
export type GrabMove = GrabWay & { lines: number[] };
export type GrabPoint = { x: number; y: number };

/**
 * The thing moved last. Its lines and range are those of the moment it was
 * taken: what lies over it may be another set once it has moved. `base` is
 * every move but its own, which is always sent whole on top of it.
 */
export type GrabHeld = { unit: GrabUnit; together: boolean; base: readonly GrabMove[] };

export const STILL: GrabWay = { dx: 0, dy: 0 };

/** The core keeps four decimals; less than that is no move. */
const LEAST = 0.00005;
export const isStill = (way: GrabWay): boolean => Math.abs(way.dx) < LEAST && Math.abs(way.dy) < LEAST;
export const sameWay = (a: GrabWay, b: GrabWay): boolean => isStill({ dx: a.dx - b.dx, dy: a.dy - b.dy });

export function pieceOf(held: Pick<GrabHeld, 'unit' | 'together'>): GrabPiece {
	return ((held.together ? held.unit.together : null) ?? held.unit.alone)!;
}

const within = (value: number, [least, most]: readonly [number, number]): number => Math.min(most, Math.max(least, value));

/** The whole move of a thing, stopped at the paper's edge. */
export function bounded(way: GrabWay, piece: GrabPiece): GrabWay {
	// `+ 0`: a range may end at minus zero.
	return { dx: within(way.dx, piece.dx) + 0, dy: within(way.dy, piece.dy) + 0 };
}

/** Every move with the held thing's own. A thing back where it was leaves none. */
export function movesWith(held: GrabHeld, way: GrabWay): GrabMove[] {
	return isStill(way) ? [...held.base] : [...held.base, { lines: pieceOf(held).lines, dx: way.dx, dy: way.dy }];
}

/** Holding the thing moved last goes on with its move; another thing starts on top of all of them. */
export function heldAfter(before: GrabHeld | null, unit: GrabUnit, moves: readonly GrabMove[]): GrabHeld {
	return before?.unit.id === unit.id ? before : { unit, together: true, base: moves };
}

/** Whether what lies over the thing makes a difference to what moves. */
export function overlaps(unit: GrabUnit): boolean {
	return !!unit.alone && !!unit.together && unit.alone.lines.join() !== unit.together.lines.join();
}

export const unitName = (unit: GrabUnit): string => unit.title || unit.text;
