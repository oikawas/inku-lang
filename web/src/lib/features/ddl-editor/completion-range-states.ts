export type CompletionRangeWork = { history_id: string } | { execution_id: string };

export function stableCompletionWork() {
	let previous: CompletionRangeWork | null = null;
	return (next: CompletionRangeWork | null): CompletionRangeWork | null => {
		if (JSON.stringify(previous) === JSON.stringify(next)) return previous;
		return previous = next;
	};
}
