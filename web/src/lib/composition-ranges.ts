import type { Mark, Span } from './features/ddl-editor/placement-states';

export type RangePreview = { bounds: readonly [number, number, number, number]; invalid: boolean };
export type CoreRange = {
	index: number | null;
	span?: Span;
	body_span: Span;
	name_span?: Span | null;
	marker_span?: Span | null;
	valid: boolean;
	matches_name: boolean;
	overlay: Mark | null;
};
export type NumericRange = {
	index: number | null;
	start: number; end: number;
	named: boolean;
	nameStart: number; nameEnd: number;
	marker?: Span | null;
	bodyStart: number; bodyEnd: number;
	matches: boolean;
	bounds: RangePreview['bounds'] | null;
};

// Every offset, including the optional legacy marker, belongs to the same
// source revision. The host only projects UTF-16 offsets and frame coordinates.
export function editorRange(row: CoreRange): NumericRange {
	const body = row.body_span;
	const span = row.span ?? body;
	const mark = row.valid ? row.overlay : null;
	return {
		index: row.index,
		start: span.utf16_start, end: span.utf16_end,
		named: !!row.name_span,
		nameStart: row.name_span?.utf16_start ?? span.utf16_start,
		nameEnd: row.name_span?.utf16_end ?? body.utf16_start,
		marker: row.marker_span,
		bodyStart: body.utf16_start, bodyEnd: body.utf16_end,
		matches: row.matches_name && !!row.name_span,
		bounds: mark ? [mark.x, mark.y, mark.x2, mark.y2] : null
	};
}
