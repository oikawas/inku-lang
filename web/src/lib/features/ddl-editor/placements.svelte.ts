import type { Mark, Placement, PlacementAction } from './placement-states';
export class Placements {
	source = $state('');
	pending = $state(0);
	offer?: (action: PlacementAction,index:number)=>void;
	rows = $state.raw<Placement[]>([]);
	show = $state(false);
	selected = $state(-1);
	hover = $state(-1);
	draft = $state<string>();
	busy = $state(false);
	failed = $state(false);
	previewTurn?: (index: number, drag: number[], signal: AbortSignal) => Promise<Mark | undefined>;
	move?: (index: number, drag: number[]) => void;
	reset() {
		this.rows = [];
		this.pending=0;
		this.source='';
		this.selected = -1;
		this.hover = -1;
		this.draft = undefined;
		this.failed = false;
		this.show = false;
	}
}
