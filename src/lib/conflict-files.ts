import type { Side } from '@/lib/conflict-sides';
import type { ConflictFile } from '@/lib/store';

export type FileGroup = {
	folder: string;
	files: ConflictFile[];
};

export function isFileOn(side: Side, file: ConflictFile): boolean {
	if (side === 'superseded') return file.superseded_by !== null;
	if (file.superseded_by) return false;
	return (side === 'resolved') === (file.status === 'resolved');
}

export function groupByFolder(files: readonly ConflictFile[]): FileGroup[] {
	const byFirstSegment: Record<string, ConflictFile[]> = {};
	for (const file of files) {
		const slash = file.path.indexOf('/');
		const segment = slash < 0 ? '' : file.path.slice(0, slash);
		(byFirstSegment[segment] ??= []).push(file);
	}
	return Object.entries(byFirstSegment)
		.sort(([a], [b]) => a.localeCompare(b))
		.map(([, list]) => ({
			folder: commonDirectory(list.map((file) => file.path)),
			files: list,
		}));
}

export function relativePath(folder: string, path: string): string {
	return folder ? path.slice(folder.length + 1) : path;
}

function commonDirectory(paths: string[]): string {
	const [first = [], ...rest] = paths.map((path) =>
		path.split('/').slice(0, -1)
	);
	let length = first.length;
	for (const other of rest) {
		let index = 0;
		while (
			index < length &&
			index < other.length &&
			other[index] === first[index]
		)
			index++;
		length = index;
	}
	return first.slice(0, length).join('/');
}
