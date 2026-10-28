export const SIDES = ['loses', 'beats', 'superseded'] as const;
export type Side = (typeof SIDES)[number];

export const COUNT_SIDES: readonly Side[] = ['beats', 'loses', 'superseded'];

export const SIDE_TONE: Record<Side, string> = {
	loses: 'text-status-missing',
	beats: 'text-status-ok',
	superseded: 'text-status-warn',
};

export const SIDE_PILL: Record<Side, string> = {
	loses: 'bg-status-missing/15 text-status-missing',
	beats: 'bg-status-ok/15 text-status-ok',
	superseded: 'bg-status-warn/15 text-status-warn',
};
