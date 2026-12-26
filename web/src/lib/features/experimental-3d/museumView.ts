// How a work is shown: as solids, as the space of its picture, or whichever suits it.
export const views=['auto','solid','space'] as const;
export type View=typeof views[number];
