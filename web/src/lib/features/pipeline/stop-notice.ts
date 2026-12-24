import { PipelineApiError } from './api.ts';

/** A stop that may not have reached the Server, which goes on by itself: the
 *  drawing and the model's work run there, not in this page. */
export class StopNotDelivered extends Error {
	readonly again: () => Promise<void>;

	constructor(cause: unknown, again: () => Promise<void>) {
		super(cause instanceof Error ? cause.message : String(cause), { cause });
		this.name = 'StopNotDelivered';
		this.again = again;
	}
}

/** The Server itself answered a request to stop, if only to refuse it: the run
 *  is stopped, or is not there. A 5xx may be a gateway's, or a failure half-way. */
export function serverAnswered(cause: unknown): boolean {
	return cause instanceof PipelineApiError && cause.status < 500;
}

type StopNoticeDeps = {
	signedIn: () => boolean;
	ask: (cause: unknown, again: () => void, leave: () => void) => void;
	warn?: (message: string, cause: unknown) => void;
};

/**
 * Tells the author that a stop they pressed did not arrive, and sends it again
 * when they ask. Several runs stopped by one press make one window.
 */
export class StopNotice {
	private undelivered: (() => Promise<void>)[] = [];
	private asking = false;
	private epoch = 0;
	private readonly deps: StopNoticeDeps;

	constructor(deps: StopNoticeDeps) {
		this.deps = deps;
	}

	/** Follows one stop to its answer. */
	watch = (stop: Promise<unknown>): void => {
		const epoch = this.epoch;
		stop.catch((cause) => {
			if (!(cause instanceof StopNotDelivered)) {
				(this.deps.warn ?? console.warn)('failed to stop a run', cause);
				return;
			}
			// An ended session has its own words, on the sign-in screen.
			if (epoch !== this.epoch || !this.deps.signedIn()) return;
			this.undelivered.push(cause.again);
			if (this.asking) return;
			this.asking = true;
			this.deps.ask(cause.cause, () => {
				for (const again of this.settle()) this.watch(again());
			}, () => { this.settle(); });
		});
	};

	/** A stop that is not a run controller's and did not arrive; `again` sends it once more. */
	failed(cause: unknown, again: () => Promise<void>): void {
		const undelivered = (reason: unknown): StopNotDelivered =>
			new StopNotDelivered(reason, () => again().catch((next) => { throw undelivered(next); }));
		this.watch(Promise.reject(undelivered(cause)));
	}

	private settle(): (() => Promise<void>)[] {
		const undelivered = this.undelivered;
		this.undelivered = [];
		this.asking = false;
		return undelivered;
	}

	/** The account signed out: its stops are not the next one's. */
	forget(): void {
		this.epoch += 1;
		this.settle();
	}
}

export const STOP_NOTICE = 'stop-notice';
