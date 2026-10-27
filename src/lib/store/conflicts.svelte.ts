import { ConnectionStore } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import type { Mod } from '@/lib/models';
import { GamesStore, LibraryScanStore, LoadOrderStore } from '@/lib/store';

export type Rival = {
	mod_id: number;
	files: number;
};

export type ModConflicts = {
	mod_id: number;
	loses: Rival[];
	beats: Rival[];
};

type ProfileMod = {
	mod_id: number;
	folder: string;
};

const DEBOUNCE_MS = 150;

export const CONFLICT_HIGHLIGHT_COLOR = 'var(--st-warn)';

export class ConflictsStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();
	readonly #scanStore = LibraryScanStore.get();

	#conflicts = $state.raw<readonly ModConflicts[]>([]);
	#pairFiles = $state.raw<Readonly<Record<string, readonly string[]>>>({});
	#request = 0;

	opened = $state.raw<Mod | null>(null);

	readonly #mods = $derived.by((): ProfileMod[] =>
		this.#loadOrderStore.modRows.flatMap((row) =>
			row.mod.folder !== null && !row.mod.isMissing
				? [{ mod_id: row.mod.id, folder: row.mod.folder }]
				: []
		)
	);
	readonly #byModId = $derived(
		Object.fromEntries(
			this.#conflicts.map((item) => [item.mod_id, item])
		) as Record<number, ModConflicts | undefined>
	);

	readonly involvedCount = $derived(this.#conflicts.length);

	constructor() {
		super();
		$effect(() => {
			const mods = this.#mods;
			const appId = this.#gamesStore.current?.app_id;
			if (!appId || !this.#scanStore.indexVersion) return;
			const timer = setTimeout(
				() => void untrack(() => this.refresh(appId, mods)),
				DEBOUNCE_MS
			);
			return () => clearTimeout(timer);
		});
	}

	conflictsOf(mod: Mod): ModConflicts | null {
		return this.#byModId[mod.id] ?? null;
	}

	hasConflicts(mod: Mod): boolean {
		return mod.id in this.#byModId;
	}

	filesOf(mod: Mod): { loses: number; beats: number } {
		const conflicts = this.conflictsOf(mod);
		return {
			loses: ConflictsStore.sum(conflicts?.loses ?? []),
			beats: ConflictsStore.sum(conflicts?.beats ?? []),
		};
	}

	pairFiles(mod: Mod, other: Mod): readonly string[] | null {
		return this.#pairFiles[ConflictsStore.pairKey(mod, other)] ?? null;
	}

	async loadPairFiles(mod: Mod, other: Mod): Promise<void> {
		const key = ConflictsStore.pairKey(mod, other);
		if (key in this.#pairFiles || !mod.folder || !other.folder) return;
		const files = await invoke<string[]>('conflict_files', {
			app_id: this.#gamesStore.current!.app_id,
			folder: mod.folder,
			other: other.folder,
		});
		this.#pairFiles = { ...this.#pairFiles, [key]: files };
	}

	private async refresh(appId: number, mods: ProfileMod[]): Promise<void> {
		const request = ++this.#request;
		try {
			const conflicts = await invoke<ModConflicts[]>(
				'profile_conflicts',
				{
					app_id: appId,
					mods,
				}
			);
			if (request !== this.#request) return;
			this.#conflicts = conflicts;
			this.#pairFiles = {};
		} catch (error) {
			console.debug('Conflicts unavailable', error);
		}
	}

	private static pairKey(mod: Mod, other: Mod): string {
		return mod.id < other.id
			? `${mod.id}:${other.id}`
			: `${other.id}:${mod.id}`;
	}

	private static sum(rivals: readonly Rival[]): number {
		return rivals.reduce((total, rival) => total + rival.files, 0);
	}
}
