/** Where the page keeps the opened work, the picture and the listing. */
type CanvasWorkSource<T> = {
	displayed: () => T | null;
	setDisplayed: (item: T | null) => void;
	result: () => { history_id?: string | null } | null;
	listed: () => readonly T[];
};

/**
 * The saved work the canvas shows. A drawing that starts lets go of the opened
 * work while its picture stays (author, 2026-11-05): until another picture
 * replaces it, or none is left, that work is still the one on the canvas.
 *
 * Create it while the page initializes: it keeps the last named work by an effect.
 */
export class CanvasWork<T extends { id?: string }> {
	private readonly source: CanvasWorkSource<T>;
	// The work last named, with the picture it was named for. Raw: `$state` would
	// wrap the picture in a proxy, which never equals the picture on the canvas.
	private held = $state.raw<{ item: T; result: object } | null>(null);

	private readonly live: T | null = $derived.by(() => {
		const displayed = this.source.displayed();
		if (displayed) return displayed;
		const id = this.source.result()?.history_id;
		return id ? this.source.listed().find((item) => item.id === id) ?? null : null;
	});

	readonly shown: T | null = $derived.by(() => {
		if (this.live) return this.live;
		const result = this.source.result();
		return result && this.held?.result === result ? this.held.item : null;
	});

	constructor(source: CanvasWorkSource<T>) {
		this.source = source;
		$effect(() => {
			const item = this.live, result = this.source.result();
			if (item && result) this.held = { item, result };
		});
	}

	/** The work on the canvas changed (its star, its title), or is gone (null). */
	replace(item: T | null): void {
		if (this.source.displayed()) this.source.setDisplayed(item);
		if (this.held) this.held = item ? { item, result: this.held.result } : null;
	}

	/** The same work's drawing arrived as another result. Call before showing it. */
	keepFor(result: object): void {
		const item = this.shown;
		if (item) this.held = { item, result };
	}
}
