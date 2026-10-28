import { listenWhileAlive } from '@/lib/listen.svelte';

export type InstallProgress = {
	index: number;
	total: number;
	name: string;
	step: 'unpacking' | 'copying' | 'checking' | 'adding';
	done: number;
	total_bytes: number;
};

export function listenToInstallProgress(
	handler: (progress: InstallProgress) => void
): void {
	listenWhileAlive<InstallProgress>('install-progress', handler);
}
