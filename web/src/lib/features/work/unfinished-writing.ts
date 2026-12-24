// What the author wrote on this page and has not saved, and which of it a step
// away would lose. The page asks before such a step, and only then.
//
// A box is compared with the text the page itself last put there, not with the
// work on the canvas: a refinement's child is shown while the author's boxes
// keep the text of the work before it, and nothing was written by hand there.

import type { LangPack } from '../../i18n/types.ts';

export type WritingField = 'description' | 'instructions' | 'sourceNote';

/** One box: its text, and the text the page put there (or saved) last. */
export type WritingBox = {
	text: string | null;
	settled: string | null;
	/** The text was sent and is being drawn: it becomes a saved work. */
	drawing?: boolean;
	/** The text was sent, but no work was saved from it. */
	unsaved?: boolean;
};

/** The question's text: which boxes hold the writing that would go. */
export function leaveWritingMessage(lost: readonly WritingField[], labels: LangPack): string {
	const names: Record<WritingField, string> = { description: labels.inputSectionLabel, instructions: labels.leaveWritingInstructions, sourceNote: labels.imageProvenanceLabel };
	return labels.leaveWritingMessage(lost.map((field) => names[field]));
}

const trimmed = (text: string | null): string => (text ?? '').trim();

/** Whether the box holds writing that exists nowhere else. An emptied box holds none. */
export function holdsUnsavedWriting(box: WritingBox): boolean {
	const text = trimmed(box.text);
	if (!text || box.drawing) return false;
	return box.unsaved === true || text !== trimmed(box.settled);
}

export function unfinishedWriting(boxes: Record<WritingField, WritingBox>): WritingField[] {
	return (['description', 'instructions', 'sourceNote'] as const).filter((field) => holdsUnsavedWriting(boxes[field]));
}

/** Opening a work replaces the description and the instructions. The picture
 *  tab's source note goes only when a picture's work takes that tab; where the
 *  work is not known yet (another page of the listing), it may. */
export function writingLostByOpening(writing: readonly WritingField[], opening: { imageWork: boolean | null; batch: boolean }): WritingField[] {
	return writing.filter((field) => field !== 'sourceNote' || (!opening.batch && opening.imageWork !== false));
}

/** "New" empties the tab it is pressed in, and the instructions of the work shown. */
export function writingLostByNew(writing: readonly WritingField[], tab: 'single' | 'batch' | 'image'): WritingField[] {
	return writing.filter((field) => field === 'instructions' || field === (tab === 'single' ? 'description' : tab === 'image' ? 'sourceNote' : null));
}

/** What closing the instruction editor asks: nothing, or with the draft offered where one can be kept. */
export function editorCloseQuestion(editor: { value: string; opened: string; draft: string | null; canKeepDraft: boolean }): 'none' | 'discard' | 'discard-or-draft' {
	const value = trimmed(editor.value);
	if (!value || value === trimmed(editor.opened) || (editor.draft !== null && value === trimmed(editor.draft))) return 'none';
	return editor.canKeepDraft ? 'discard-or-draft' : 'discard';
}
