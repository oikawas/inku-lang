import { labelSegments } from './description-labels';

export type CaptionPart = {
	text: string;
	kind: 'text' | 'note' | 'batch';
	/** The words of the thing pointed at (step 1c). */
	lit?: boolean;
};

/** The parts with the characters from `start` to `end` of their joined text split out and lit. */
export function withHighlight(parts: CaptionPart[], span: { start: number; end: number } | null): CaptionPart[] {
	if (!span || span.end <= span.start) return parts;
	const out: CaptionPart[] = [];
	let at = 0;
	for (const part of parts) {
		const from = Math.max(span.start - at, 0), to = Math.min(span.end - at, part.text.length);
		if (from >= to) out.push(part);
		else {
			if (from > 0) out.push({ ...part, text: part.text.slice(0, from) });
			out.push({ ...part, text: part.text.slice(from, to), lit: true });
			if (to < part.text.length) out.push({ ...part, text: part.text.slice(to) });
		}
		at += part.text.length;
	}
	return out;
}

const REFINEMENT_DIRECTION = /^[ \t　]*(?:推敲方針|Refinement direction)[ \t　]*[:：]/;

function pushPart(parts: CaptionPart[], text: string, kind: CaptionPart['kind']): void {
	if (!text) return;
	const last = parts[parts.length - 1];
	if (last?.kind === kind) last.text += text;
	else parts.push({ text, kind });
}

/** Preserve the displayed text and the editor's comment boundaries. */
export function captionParts(text: string): CaptionPart[] {
	const parts: CaptionPart[] = [];
	const source = String(text ?? '');
	const prefix = source.match(/^#\d+/)?.[0] ?? '';
	pushPart(parts, prefix, 'batch');
	for (const line of source.slice(prefix.length).split(/(\r?\n)/)) {
		if (line === '\n' || line === '\r\n') {
			pushPart(parts, line, 'text');
			continue;
		}
		if (REFINEMENT_DIRECTION.test(line)) {
			pushPart(parts, line, 'note');
			continue;
		}
		for (const segment of labelSegments(line)) {
			pushPart(parts, segment.text, segment.kind === 'comment' ? 'note' : 'text');
		}
	}
	return parts;
}
