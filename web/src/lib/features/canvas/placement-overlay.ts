import type { Placement } from '../ddl-editor/placement-states';
export function visibleMarks(rows: Placement[]) {
	return rows.filter((p) => p.quoted && p.overlay);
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
