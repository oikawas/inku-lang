import type { LineageNode } from '../history/types.ts';

/** A description changed in its own window and not drawn yet. */
export type DescriptionEdit = { node: LineageNode; text: string; opened: string; wild: boolean; model: string };

/** The open "change the description" window, wherever it was opened from. The
 *  page asks it what to keep when the session ends. */
export type DescriptionWindow = { toKeep: (() => DescriptionEdit | null) | null };

export const DESCRIPTION_WINDOW = 'description-window';
