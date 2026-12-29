// What the author wrote on this page and has not saved, and which of it a step
// away would lose. The page asks before such a step, and only then.
//
// A box is compared with the text the page itself last put there, not with the
// work on the canvas: a refinement's child is shown while the author's boxes
// keep the text of the work before it, and nothing was written by hand there.

import type { LangPack } from '../../i18n/types.ts';

/** `batch` is the batch tab's draft. `batchFile`, `picture` and `folder` are
 *  selected inputs that have not been drawn yet. `title` is the title being
 *  typed for a work: no step inside the page loses it, only leaving the page does.
 *  `moved` is what was moved in the picture and is not kept: it goes with the picture.
 *  `examples` is the settings' unsaved example descriptions, which only a sign-out loses. */
export type BatchWritingField = 'batch' | 'batchFile';
export type WritingField = 'description' | 'instructions' | 'sourceNote' | BatchWritingField | 'picture' | 'folder' | 'title' | 'moved' | 'examples';
const WRITING_FIELDS = ['description', 'instructions', 'sourceNote', 'batch', 'batchFile', 'picture', 'folder', 'title', 'moved'] as const;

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
	const texts: Partial<Record<WritingField, string>> = { description: labels.inputSectionLabel, instructions: labels.leaveWritingInstructions,
		sourceNote: labels.imageProvenanceLabel, batch: labels.leaveWritingBatch, title: labels.workTitleLabel, examples: labels.examplesTitle };
	const chosen: Partial<Record<WritingField, string>> = {
		batchFile: labels.leaveWritingBatchFile, picture: labels.leaveWritingPicture, folder: labels.leaveWritingFolder,
	};
	const named = (from: Partial<Record<WritingField, string>>) => lost.flatMap((field) => from[field] ?? []);
	const written = named(texts), undrawn = named(chosen);
	return [
		...(written.length ? [labels.leaveWritingMessage(written)] : []),
		...(undrawn.length ? [labels.leaveWritingUndrawn(undrawn)] : []),
		...(lost.includes('moved') ? [labels.grabLeaveMessage] : []),
	].join('\n');
}

/** The lines another question takes over, when going on from it loses something too. */
export function lossByGoingOn(lost: readonly WritingField[], labels: LangPack): string[] {
	if (!lost.length) return [];
	return [leaveWritingMessage(lost, labels), lost.every((field) => field === 'moved') ? labels.grabLeaveGoes : labels.leaveWritingGoes];
}

/** The question asked before such a step. What was moved is not writing: where it goes alone, the words say so. */
export function leaveQuestion(lost: readonly WritingField[], step: 'open' | 'new' | 'sign-out' | 'replace', labels: LangPack): { heading: string; message: string; runLabel: string; cancelLabel: string } {
	const moved = lost.includes('moved'), only = moved && lost.length === 1;
	const [heading, movedHeading, runLabel] = {
		open: [labels.leaveWritingOpenHeading, labels.grabLeaveOpenHeading, labels.leaveWritingOpenRun],
		new: [labels.leaveWritingNewHeading, labels.grabLeaveNewHeading, labels.leaveWritingNewRun],
		'sign-out': [labels.leaveWritingSignOutHeading, labels.grabLeaveSignOutHeading, labels.leaveWritingSignOutRun],
		replace: [labels.leaveWritingReplaceHeading, labels.leaveWritingReplaceHeading, labels.leaveWritingReplaceRun],
	}[step];
	return {
		heading: only ? movedHeading : heading, message: leaveWritingMessage(lost, labels), runLabel,
		cancelLabel: only ? labels.grabLeaveStay : moved ? labels.leaveWritingStayHere : labels.leaveWritingStay,
	};
}

const trimmed = (text: string | null): string => (text ?? '').trim();

/** Whether the box holds writing that exists nowhere else. An emptied box holds none. */
export function holdsUnsavedWriting(box: WritingBox): boolean {
	const text = trimmed(box.text);
	if (!text || box.drawing) return false;
	return box.unsaved === true || text !== trimmed(box.settled);
}

export function unfinishedWriting(boxes: Partial<Record<WritingField, WritingBox>>): WritingField[] {
	return WRITING_FIELDS.filter((field) => {
		const box = boxes[field];
		return box !== undefined && holdsUnsavedWriting(box);
	});
}

/** Opening a work replaces the description and the instructions. The picture
 *  tab's picture and source note go only when a picture's work takes that tab; where the
 *  work is not known yet (another page of the listing), it may. */
export function writingLostByOpening(writing: readonly WritingField[], opening: { imageWork: boolean | null; batch: boolean }): WritingField[] {
	const pictureTab = !opening.batch && opening.imageWork !== false;
	return writing.filter((field) => field === 'description' || field === 'instructions' || field === 'moved'
		|| (pictureTab && (field === 'sourceNote' || field === 'picture')));
}

/** "New" empties the tab it is pressed in, and the instructions of the work shown. */
export function writingLostByNew(writing: readonly WritingField[], tab: 'single' | 'batch' | 'folder' | 'image'): WritingField[] {
	const emptied: Record<typeof tab, readonly WritingField[]> = {
		single: ['description'], batch: ['batch'], folder: ['folder'], image: ['sourceNote', 'picture'],
	};
	return writing.filter((field) => field === 'instructions' || field === 'moved' || emptied[tab].includes(field));
}

/** What a run the author starts replaces when its results are shown. The boxes a
 *  run is drawn from are not lost: they become the work. `draw` is the drawing of
 *  one work from the boxes; it replaces only the picture. */
export type StartedRun = 'draw' | 'demo' | 'batch' | 'folder' | 'fork' | 'new-instructions';
export function writingLostByRun(writing: readonly WritingField[], run: StartedRun): WritingField[] {
	return writing.filter((field) => field === 'moved'
		|| (run !== 'draw' && field === 'instructions')
		|| (run === 'new-instructions' && field === 'description'));
}

/** What closing the instruction editor asks: nothing, or with the draft offered where one can be kept. */
export function editorCloseQuestion(editor: { value: string; opened: string; draft: string | null; canKeepDraft: boolean }): 'none' | 'discard' | 'discard-or-draft' {
	const value = trimmed(editor.value);
	if (!value || value === trimmed(editor.opened) || (editor.draft !== null && value === trimmed(editor.draft))) return 'none';
	return editor.canKeepDraft ? 'discard-or-draft' : 'discard';
}
