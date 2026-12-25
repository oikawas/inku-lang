/** Whether a key pressed here belongs to what has the focus: a button, a field, a choice. */
export function isTextOrControl(target: EventTarget | null): boolean {
	return target instanceof HTMLElement && (target.isContentEditable || !!target.closest('button, a, input, textarea, select, summary, dialog, [role="menu"]'));
}

/** Words, a choice, or a window of its own: what an Escape inside it is for. */
const OWN_ESCAPE = 'input:not([type="radio"]), textarea, select, [contenteditable]:not([contenteditable="false"]), [role="menu"], [role="listbox"], dialog, [role="dialog"]';
/** What opens over the page and closes by an Escape, wherever the focus is. */
const OPENED = '[role="menu"], [role="listbox"], dialog[open], [role="dialog"]';

/** The things' own list closes by an Escape as a whole, also from the choice in it. */
const GRAB_LIST = '.grab-list';

/** Whether an Escape belongs to something nearer than the picture: a word still being composed, a field, an open menu or window. */
export function hasOwnEscape(event: KeyboardEvent, page: Pick<Document, 'querySelectorAll'> = document): boolean {
	// 229: the key ends a composition, which some browsers have closed already.
	if (event.defaultPrevented || event.isComposing || event.keyCode === 229) return true;
	const target = event.target as Partial<Element> | null;
	if (target?.closest?.(OWN_ESCAPE) && !target.closest(GRAB_LIST)) return true;
	// A browser without `checkVisibility` still tells what takes no room.
	return [...page.querySelectorAll(OPENED)].some((opened) => opened.checkVisibility?.() ?? opened.getClientRects().length > 0);
}
