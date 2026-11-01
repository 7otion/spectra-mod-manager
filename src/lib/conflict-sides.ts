import type { Standing } from '@/lib/store';

export const SIDES = ['loses', 'beats', 'superseded', 'resolved'] as const;
export type Side = (typeof SIDES)[number];

export function resolvedCounts(
	standing: Standing<{ mod_id: number; resolved: number }>
): [number, number][] {
	const counts: [number, number][] = [];
	const at: Record<number, number> = {};
	for (const rival of [...standing.loses, ...standing.beats]) {
		if (!rival.resolved) continue;
		if (rival.mod_id in at) counts[at[rival.mod_id]][1] += rival.resolved;
		else {
			at[rival.mod_id] = counts.length;
			counts.push([rival.mod_id, rival.resolved]);
		}
	}
	return counts;
}

export const COUNT_SIDES: readonly Side[] = ['beats', 'loses', 'superseded'];

export const SIDE_TONE: Record<Side, string> = {
	loses: 'text-status-missing',
	beats: 'text-status-ok',
	superseded: 'text-status-warn',
	resolved: 'text-status-update',
};

export const SIDE_PILL: Record<Side, string> = {
	loses: 'bg-status-missing/15 text-status-missing',
	beats: 'bg-status-ok/15 text-status-ok',
	superseded: 'bg-status-warn/15 text-status-warn',
	resolved: 'bg-status-update/15 text-status-update',
};
