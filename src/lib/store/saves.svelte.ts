import { ConnectionStore, Model, type Patch } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import {
	Launch,
	LaunchEntry,
	ProfileEntry,
	ProfileGroupDisabled,
	Save,
	Separator,
	type LaunchMod,
	type Mod,
} from '@/lib/models';
import { spreadKeys } from '@/lib/position';
import {
	GamesStore,
	GroupsStore,
	LaunchStore,
	LibraryStore,
	LoadOrderStore,
	ProfilesStore,
	type ModRow,
} from '@/lib/store';
import { toUnix, unixNow } from '@/lib/values';

export const SAVE_FILTERS = [
	'all',
	'compatible',
	'different',
	'noSnapshot',
] as const;
export type SaveFilter = (typeof SAVE_FILTERS)[number];

export const SAVE_SORTS = ['newest', 'oldest', 'name'] as const;
export type SaveSort = (typeof SAVE_SORTS)[number];

export type MissingReason = 'gone' | 'notInProfile' | 'off';

export type MissingItem = {
	entry: LaunchEntry;
	mod: Mod | null;
	reason: MissingReason;
};

export type MovedItem = {
	row: ModRow;
	from: number;
	to: number;
};

export type Compatibility = {
	launch: Launch;
	entryCount: number;
	missing: MissingItem[];
	extra: ModRow[];
	moved: MovedItem[];
	changeCount: number;
	verdict: 'ok' | 'order' | 'bad';
};

type SaveFile = {
	file_name: string;
	size_bytes: number;
	modified_at: number;
};

type PlannedEntry = {
	entry: Patch<ProfileEntry>;
	disabled: number[];
	separator: LaunchEntry | null;
};

const KEEP_LAUNCHES_FOR_SECONDS = 30 * 24 * 60 * 60;

export class SavesStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #groupsStore = GroupsStore.get();
	readonly #launchStore = LaunchStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #rows = this.query(() =>
		Save.query()
			.where('game_id', this.#gamesStore.currentId)
			.orderBy('modified_at', 'desc')
	);
	readonly #launches = this.query(() =>
		Launch.query()
			.where('game_id', this.#gamesStore.currentId)
			.orderBy('started_at')
	);
	readonly #entries = this.query(() =>
		LaunchEntry.query().whereIn(
			'launch_id',
			this.list.flatMap((save) => save.launch_id ?? [])
		)
	);

	#isRefreshing = false;
	#wasRunning = false;
	filter = $state<SaveFilter>('all');
	sort = $state<SaveSort>('newest');
	selectedId = $state<number | null>(null);

	readonly list = $derived(this.#rows.rows);
	readonly isLoaded = $derived(this.#rows.loaded);
	readonly selected = $derived(
		this.list.find((save) => save.id === this.selectedId) ?? null
	);
	readonly latest = $derived(this.list[0] ?? null);
	readonly withSnapshotCount = $derived(
		this.list.filter((save) => save.launch_id !== null).length
	);
	readonly sorted = $derived.by((): Save[] => {
		const saves = [...this.list];
		switch (this.sort) {
			case 'newest':
				return saves.sort(
					(a, b) => b.modified_at.getTime() - a.modified_at.getTime()
				);
			case 'oldest':
				return saves.sort(
					(a, b) => a.modified_at.getTime() - b.modified_at.getTime()
				);
			case 'name':
				return saves.sort((a, b) =>
					a.file_name.localeCompare(b.file_name)
				);
		}
	});
	readonly shown = $derived(
		this.sorted.filter((save) => this.matches(save, this.filter))
	);
	readonly #launchesById = $derived(this.#launches.collection.keyBy('id'));
	readonly #entriesByLaunchId = $derived(
		Map.groupBy(
			this.#entries.collection.sortBy('order_index'),
			(entry) => entry.launch_id
		)
	);
	readonly #compatibilityByLaunchId = $derived.by(() => {
		const compatibilities: Record<number, Compatibility> = {};
		for (const save of this.list) {
			const launch = this.launchOf(save);
			if (launch && !(launch.id in compatibilities))
				compatibilities[launch.id] = this.compatibilityWith(launch);
		}
		return compatibilities;
	});

	constructor() {
		super();
		$effect(() => {
			if (!this.#gamesStore.currentId || !this.#launches.loaded) return;
			untrack(() => void this.refresh());
		});
		$effect(() => {
			const isRunning = this.#launchStore.isRunning;
			if (this.#wasRunning && !isRunning)
				untrack(() => void this.refresh());
			this.#wasRunning = isRunning;
		});
	}

	countOf(filter: SaveFilter): number {
		return this.list.filter((save) => this.matches(save, filter)).length;
	}

	launchOf(save: Save): Launch | null {
		if (save.launch_id === null) return null;
		return this.#launchesById.get(save.launch_id) ?? null;
	}

	entriesOf(save: Save): LaunchEntry[] {
		if (save.launch_id === null) return [];
		return this.#entriesByLaunchId.get(save.launch_id) ?? [];
	}

	compatibilityOf(save: Save): Compatibility | null {
		if (save.launch_id === null) return null;
		return this.#compatibilityByLaunchId[save.launch_id] ?? null;
	}

	exactMods(save: Save): LaunchMod[] | null {
		const mods: LaunchMod[] = [];
		for (const entry of this.entriesOf(save)) {
			if (entry.kind !== 'mod' || !entry.enabled) continue;
			const launchMod = this.resolve(entry)?.launchMod;
			if (!launchMod) return null;
			mods.push(launchMod);
		}
		return mods;
	}

	async refresh(): Promise<void> {
		const gameId = this.#gamesStore.currentId;
		if (!gameId || this.#isRefreshing) return;
		this.#isRefreshing = true;
		try {
			const files = await invoke<SaveFile[]>('list_saves', {
				app_id: gameId,
			});
			const [saves, launchRows] = await Promise.all([
				this.#rows.settled(),
				this.#launches.settled(),
			]);
			if (this.#gamesStore.currentId !== gameId) return;
			const launches = launchRows.rows;
			const known = saves.rows;
			const seen = Map.groupBy(files, (file) => file.file_name);
			const knownByName = Map.groupBy(known, (save) => save.file_name);
			const created: Patch<Save>[] = [];
			const changed: Save[] = [];
			for (const file of files) {
				const launchId =
					SavesStore.launchAt(launches, file.modified_at)?.id ?? null;
				const existing = knownByName.get(file.file_name)?.[0];
				if (!existing) {
					created.push({
						game_id: gameId,
						file_name: file.file_name,
						metadata: null,
						size_bytes: file.size_bytes,
						modified_at: file.modified_at,
						launch_id: launchId,
					});
					continue;
				}
				const isChanged =
					existing.size_bytes !== file.size_bytes ||
					toUnix(existing.modified_at) !== file.modified_at;
				if (isChanged) {
					existing.fill({
						size_bytes: file.size_bytes,
						modified_at: file.modified_at,
						launch_id: launchId ?? existing.launch_id,
					});
					changed.push(existing);
				} else if (existing.launch_id === null && launchId !== null) {
					existing.fill({ launch_id: launchId });
					changed.push(existing);
				}
			}
			const gone = known.filter((save) => !seen.has(save.file_name));
			await Model.database.transaction(async (tx) => {
				await Save.createMany(created, tx);
				await Save.updateMany(changed, tx);
				await Save.deleteMany(gone, tx);
			});
			await this.housekeep();
		} finally {
			this.#isRefreshing = false;
		}
	}

	async delete(save: Save): Promise<void> {
		await invoke('delete_save', {
			app_id: save.game_id,
			file_name: save.file_name,
		});
		if (this.selectedId === save.id) this.selectedId = null;
		await save.delete();
	}

	async replaceProfile(save: Save): Promise<void> {
		const profile = this.#profilesStore.active!;
		const entries = this.entriesOf(save);
		const planned: PlannedEntry[] = [];
		const groupSlots: Record<number, PlannedEntry> = {};
		for (const entry of entries) {
			if (entry.kind === 'separator') {
				planned.push({
					entry: {
						enabled: true,
						collapsed: false,
						mod_id: null,
						separator_id: null,
						group_id: null,
					},
					disabled: [],
					separator: entry,
				});
			} else if (entry.kind === 'group') {
				if (
					entry.group_id === null ||
					!this.#groupsStore.byId(entry.group_id)
				)
					continue;
				const slot: PlannedEntry = {
					entry: {
						enabled: entry.enabled,
						collapsed: false,
						mod_id: null,
						separator_id: null,
						group_id: entry.group_id,
					},
					disabled: [],
					separator: null,
				};
				groupSlots[entry.order_index] = slot;
				planned.push(slot);
			} else {
				const mod = this.resolve(entry);
				if (!mod) continue;
				if (entry.group_index !== null) {
					const slot = groupSlots[entry.group_index];
					if (slot) {
						if (!entry.enabled && slot.entry.enabled)
							slot.disabled.push(mod.id);
						continue;
					}
				}
				planned.push({
					entry: {
						enabled: entry.enabled,
						collapsed: false,
						mod_id: mod.id,
						separator_id: null,
						group_id: null,
					},
					disabled: [],
					separator: null,
				});
			}
		}
		await Model.database.transaction(async (tx) => {
			const old = await ProfileEntry.query()
				.where('profile_id', profile.id)
				.toArray(tx);
			await ProfileGroupDisabled.query()
				.where('profile_id', profile.id)
				.delete(tx);
			await ProfileEntry.deleteMany(old, tx);
			const separated = planned.filter((item) => item.separator !== null);
			const separators = await Separator.createMany(
				separated.map((item) => Separator.copyOf(item.separator!)),
				tx
			);
			for (const [index, item] of separated.entries())
				item.entry.separator_id = separators[index].id;
			const positions = spreadKeys(planned.length);
			await ProfileEntry.createMany(
				planned.map((item, index) => ({
					...item.entry,
					profile_id: profile.id,
					position: positions[index],
				})),
				tx
			);
			await ProfileGroupDisabled.createMany(
				planned.flatMap((item) =>
					item.entry.group_id === null
						? []
						: item.disabled.map((modId) => ({
								profile_id: profile.id,
								group_id: item.entry.group_id!,
								mod_id: modId,
							}))
				),
				tx
			);
		});
	}

	private compatibilityWith(launch: Launch): Compatibility {
		const entries = this.#entriesByLaunchId.get(launch.id) ?? [];
		const wanted = entries.filter(
			(entry) => entry.kind === 'mod' && entry.enabled
		);
		const slots = this.#loadOrderStore.slotsByModId;
		const current = this.#loadOrderStore.modRows.filter(
			(row) => row.isEnabled
		);
		const missing: MissingItem[] = [];
		const matched: { entry: LaunchEntry; row: ModRow }[] = [];
		for (const entry of wanted) {
			const mod = this.resolve(entry);
			if (!mod || mod.isMissing) {
				missing.push({ entry, mod, reason: 'gone' });
				continue;
			}
			const row = slots[mod.id];
			if (!row) {
				missing.push({ entry, mod, reason: 'notInProfile' });
				continue;
			}
			if (!row.isEnabled) {
				missing.push({ entry, mod, reason: 'off' });
				continue;
			}
			matched.push({ entry, row });
		}
		const matchedModIds = Map.groupBy(matched, ({ row }) => row.mod.id);
		const extra = current.filter((row) => !matchedModIds.has(row.mod.id));
		const currentIndexes: Record<number, number> = {};
		for (const [index, row] of current
			.filter((row) => matchedModIds.has(row.mod.id))
			.entries())
			currentIndexes[row.mod.id] ??= index;
		const moved: MovedItem[] = [];
		matched.forEach(({ row }, snapshotIndex) => {
			const currentIndex = currentIndexes[row.mod.id];
			if (currentIndex !== snapshotIndex)
				moved.push({
					row,
					from: snapshotIndex + 1,
					to: currentIndex + 1,
				});
		});
		return {
			launch,
			entryCount: entries.length,
			missing,
			extra,
			moved,
			changeCount: missing.length + extra.length + moved.length,
			verdict: SavesStore.verdictOf(missing, extra, moved),
		};
	}

	private matches(save: Save, filter: SaveFilter): boolean {
		if (filter === 'all') return true;
		const compatibility = this.compatibilityOf(save);
		switch (filter) {
			case 'noSnapshot':
				return compatibility === null;
			case 'compatible':
				return compatibility?.verdict === 'ok';
			case 'different':
				return compatibility !== null && compatibility.verdict !== 'ok';
		}
	}

	private resolve(entry: LaunchEntry): Mod | null {
		const byId =
			entry.mod_id === null
				? null
				: this.#libraryStore.modById(entry.mod_id);
		if (byId) return byId;
		if (entry.mod_source === null || entry.mod_ref === null) return null;
		return this.#libraryStore.modBySource(entry.mod_source, entry.mod_ref);
	}

	private async housekeep(): Promise<void> {
		const referenced = Map.groupBy(
			this.list.filter((save) => save.launch_id !== null),
			(save) => save.launch_id
		);
		const cutoff = unixNow() - KEEP_LAUNCHES_FOR_SECONDS;
		const stale = this.#launches.rows.filter(
			(launch) =>
				!referenced.has(launch.id) &&
				launch.ended_at !== null &&
				toUnix(launch.started_at) < cutoff
		);
		if (stale.length) await Launch.deleteMany(stale);
	}

	private static verdictOf(
		missing: readonly MissingItem[],
		extra: readonly ModRow[],
		moved: readonly MovedItem[]
	): Compatibility['verdict'] {
		if (missing.length || extra.length) return 'bad';
		if (moved.length) return 'order';
		return 'ok';
	}

	private static launchAt(
		launches: readonly Launch[],
		modifiedAt: number
	): Launch | null {
		for (let index = launches.length - 1; index >= 0; index--) {
			const launch = launches[index];
			const started = toUnix(launch.started_at);
			const ended = toUnix(launch.ended_at) ?? Number.POSITIVE_INFINITY;
			if (modifiedAt >= started && modifiedAt <= ended) return launch;
		}
		return null;
	}
}
