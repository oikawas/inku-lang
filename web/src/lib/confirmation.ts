// What a caller hands the shared confirmation window (ConfirmDialog).

export type Confirmation = {
	/** Names the window: what is being asked about, or what happened. */
	heading: string;
	message: string;
	run: () => void;
	destructive?: boolean;
	runLabel?: string;
	secondaryLabel?: string;
	secondaryRun?: () => void;
	/** A notice with one way out: its only button, and Escape does the same. */
	hideCancel?: boolean;
	/** Settles whatever waits for the answer when the author says no. */
	cancelRun?: () => void;
};
