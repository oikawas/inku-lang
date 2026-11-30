/** Delay a grouped search until typing or IME composition has settled. */
export function scheduleGroupSearch(query: string, composing: boolean, apply: (query: string) => void): () => void {
	if (composing) return () => {};
	const timer = setTimeout(() => apply(query), query ? 250 : 0);
	return () => clearTimeout(timer);
}
