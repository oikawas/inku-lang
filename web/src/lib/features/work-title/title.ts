/**
 * The title rule as the editor checks it before saving (2026-11-28). The
 * server asks the shared core's `work_title`, which decides; this only spares
 * a request the server would refuse. Outer spaces are trimmed, an empty title
 * is no title, and a title is one line of at most 100 characters.
 */
import { MAX_WORK_TITLE_CHARS } from '../../editor-text-limits.generated.ts';
export { MAX_WORK_TITLE_CHARS };

/** A control character (C0, DEL, C1) or the line and paragraph separators. */
function breaksTheLine(codePoint: number): boolean {
	return codePoint < 0x20 || (codePoint >= 0x7f && codePoint <= 0x9f) || codePoint === 0x2028 || codePoint === 0x2029;
}

export function titleError(text: string): 'too_long' | 'control_character' | null {
	const characters = [...text.trim()];
	if (characters.some((character) => breaksTheLine(character.codePointAt(0) ?? 0))) return 'control_character';
	if (characters.length > MAX_WORK_TITLE_CHARS) return 'too_long';
	return null;
}
