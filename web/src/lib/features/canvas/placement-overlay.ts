import { placementWord, type Mark, type Placement } from '../ddl-editor/placement-states';
export function visibleMarks(rows: Placement[]) {
	return rows.filter((p) => (placementWord(p) || p.overlay?.shape === 'turn') && p.overlay);
}
export function grab(
	event: Pick<PointerEvent, 'preventDefault' | 'stopPropagation' | 'clientX' | 'clientY' | 'pointerId'>,
	paper: Pick<DOMRect, 'width' | 'height'>,
	index: number,
	move: (index: number, drag: number[]) => void
) {
	event.preventDefault();
	event.stopPropagation();
	const { clientX: x, clientY: y, pointerId } = event;
	return (end: Pick<PointerEvent, 'clientX' | 'clientY' | 'pointerId'>) => {
		if (pointerId === end.pointerId && (x !== end.clientX || y !== end.clientY))
			move(index, [x, y, end.clientX, end.clientY, paper.width, paper.height]);
	};
}

// Labels use the coordinates supplied by core. Keep the cross label on
// the other side of the center when the handle points above or below it.
export function labelOffset(mark: Mark, turns: Mark[]) {
	const before = 'calc(-100% - 14px)';
	const above = 'calc(-100% - 23px)';
	if (mark.shape === 'turn') {
		const horizontal = Math.abs(mark.width) >= Math.abs(mark.height);
		return {
			edge: horizontal ? (mark.width >= 0 ? '14px' : before) : '-50%',
			side: Math.abs(mark.height) < 1e-9 ? '-50%' : mark.height > 0 ? '14px' : before
		};
	}
	const turn = mark.shape === 'cross' && turns.find(t => t.x === mark.cx && t.y === mark.cy);
	const below = turn && Math.abs(turn.height) >= 1e-9 ? turn.height < 0 : mark.cy <= 0.5;
	return { edge: mark.cx <= 0.5 ? '14px' : before, side: below ? '23px' : above };
}
