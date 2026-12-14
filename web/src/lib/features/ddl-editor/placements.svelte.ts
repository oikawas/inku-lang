import type { Placement } from './placement-states';
export class Placements {
	rows = $state.raw<Placement[]>([]);
	show = $state(false);
	selected = $state(-1);
	hover = $state(-1);
	draft = $state<string>();
	busy = $state(false);
	failed = $state(false);
	move?: (index: number, drag: number[]) => void;
	reset() {
		this.rows = [];
		this.selected = -1;
		this.hover = -1;
		this.draft = undefined;
		this.failed = false;
		this.show = false;
	}
}
