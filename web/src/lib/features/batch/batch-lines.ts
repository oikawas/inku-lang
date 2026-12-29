/** Local copy of the core's batch_lines rule; used while the author types. */
export type BatchLines = {
	outcome: 'ok';
	text: string;
	lines: Array<{ line: number; text: string }>;
};

type RefusedBatchLines = { outcome: 'refused'; code: 'invalid'; reason: string };

// Core uses Unicode White_Space plus U+FEFF; JavaScript's trim omits NEL.
const EDGE_WHITESPACE = /^[\u0009-\u000d\u0020\u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]+|[\u0009-\u000d\u0020\u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]+$/g;

export function trimBatchWhitespace(text: string): string {
	return text.replace(EDGE_WHITESPACE, '');
}

/** The placeholder's gutter appears only while the input itself is empty. */
export function displayBatchLineNumbers(input: string, numbers: string, placeholder: string): string {
	return input.length > 0 ? numbers : placeholder.split('\n').map((_, index) => String(index + 1)).join('\n');
}

/** Fold the core's physical line separators into line feeds. */
export function normalizeBatchLineBreaks(text: string): string {
	return text.replace(/\r\n|[\r\u0085\u2028\u2029]/g, '\n');
}

export function codePointCount(text: string): number {
	let count = 0;
	for (const _ of text) count++;
	return count;
}

export function batchLines(text: string): BatchLines;
export function batchLines(text: unknown): BatchLines | RefusedBatchLines;
export function batchLines(text: unknown): BatchLines | RefusedBatchLines {
	if (typeof text !== 'string') {
		return { outcome: 'refused', code: 'invalid', reason: 'text must be a string' };
	}
	const normalized = normalizeBatchLineBreaks(text);
	return {
		outcome: 'ok',
		text: normalized,
		lines: normalized.split('\n').map((line, index) => ({
			line: index + 1,
			text: trimBatchWhitespace(line),
		})),
	};
}
