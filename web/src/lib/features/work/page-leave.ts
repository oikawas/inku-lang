// Reloading or closing the tab loses what is not saved, and only the browser can
// ask there. Its question comes from `beforeunload`; every window that holds
// unsaved work answers through here, so one step out brings one question.

/** The page's own steps out, already agreed to in the app or not leaving the page at all. */
const UNASKED_MS = 1000;
let unaskedUntil = 0;

/** Run a step the page takes by itself, which the browser must not ask about. */
export function leaveUnasked(go: () => void): void {
	unaskedUntil = Date.now() + UNASKED_MS;
	go();
}

/** The `beforeunload` answer: ask only while something would be lost. */
export function askBeforeUnload(event: Pick<Event, 'preventDefault'>, holdsUnsaved: boolean): void {
	if (holdsUnsaved && Date.now() >= unaskedUntil) event.preventDefault();
}
