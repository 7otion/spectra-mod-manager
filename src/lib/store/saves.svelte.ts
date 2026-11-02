import { ConnectionStore, Model, type Patch } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import {
	Launch,
	LaunchEntry,
	SAVE_METADATA_FORMAT,
	Save,
	type LaunchMod,
	type Mod,
	type SaveDetails,
} from '@/lib/models';
import {
	GamesStore,
	GroupsStore,
	LaunchStore,
	LibraryStore,
	LoadOrderStore,
	ProfilesStore,
	type ModRow,
	type PlannedEntry,
} from '@/lib/store';
import { toUnix, unixNow } from '@/lib/values';

export const SAVE_FILTERS = ['all', 'compatible', 'different'] as const;
export type SaveFilter = (typeof SAVE_FILTERS)[number];

export const SAVE_SORTS = ['newest', 'oldest', 'name'] as const;
export type SaveSort = (typeof SAVE_SORTS)[number];

export type MissingReason = 'gone' | 'notInProfile' | 'off';

export type WantedMod = {
	key: string;
	title: string;
	packName: string | null;
	mod: Mod | null;
	isOrderKnown: boolean;
	steamRef: string | null;
};

export type MissingItem = {
	wanted: WantedMod;
	reason: MissingReason;
};

export type MovedItem = {
	row: ModRow;
	from: number;
	to: number;
};

export type Compatibility = {
	launch: Launch | null;
	wanted: WantedMod[];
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

type ReadSave = {
	file_name: string;
	details: SaveDetails | null;
	error: string | null;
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
	#isRefreshDue = false;
	#syncedGameId = 0;
	#wasRunning = false;
	filter = $state<SaveFilter>('all');
	sort = $state<SaveSort>('newest');
	selectedId = $state<number | null>(null);
	gameVersion = $state<string | null>(null);
	#detailsModId = $state<number | null>(null);

	readonly list = $derived(this.#rows.rows);
	readonly isLoaded = $derived(this.#rows.loaded);
	readonly selected = $derived(
		this.list.find((save) => save.id === this.selectedId) ?? null
	);
	readonly detailsMod = $derived(
		this.#detailsModId === null
			? null
			: this.#libraryStore.modById(this.#detailsModId)
	);
	readonly withSnapshotCount = $derived(
		this.list.filter((save) => save.launch_id !== null).length
	);
	readonly sorted = $derived.by((): Save[] => {
		switch (this.sort) {
			case 'newest':
				return this.list.toSorted(SavesStore.newestFirst);
			case 'oldest':
				return this.list.toSorted((a, b) =>
					SavesStore.newestFirst(b, a)
				);
			case 'name':
				return this.list.toSorted((a, b) =>
					SavesStore.nameOf(a).localeCompare(SavesStore.nameOf(b))
				);
		}
	});
	readonly shown = $derived(
		this.sorted.filter((save) => this.passesFilter(save, this.filter))
	);
	readonly latest = $derived(
		this.list.reduce<Save | null>(
			(newest, save) =>
				newest && SavesStore.newestFirst(newest, save) <= 0
					? newest
					: save,
			null
		)
	);
	readonly latestCompatibility = $derived(
		this.latest ? this.compatibilityWith(this.latest) : null
	);
	readonly #launchesById = $derived(this.#launches.collection.keyBy('id'));
	readonly #entriesByLaunchId = $derived(
		Map.groupBy(
			this.#entries.collection.sortBy('order_index'),
			(entry) => entry.launch_id
		)
	);
	readonly #enabledRows = $derived(
		this.#loadOrderStore.modRows.filter((row) => row.isEnabled)
	);
	readonly #enabledIndexes = $derived.by(() => {
		const indexes: Record<number, number> = {};
		for (const [index, row] of this.#enabledRows.entries())
			indexes[row.mod.id] ??= index;
		return indexes;
	});
	readonly #compatibilityById = $derived.by(() => {
		const compatibilities: Record<number, Compatibility | null> = {};
		for (const save of this.list)
			compatibilities[save.id] = this.compatibilityWith(save);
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
		return this.list.filter((save) => this.passesFilter(save, filter))
			.length;
	}

	passesFilter(save: Save, filter: SaveFilter): boolean {
		if (filter === 'all') return true;
		const compatibility = this.compatibilityOf(save);
		if (filter === 'compatible') return compatibility?.verdict === 'ok';
		return compatibility !== null && compatibility.verdict !== 'ok';
	}

	compatibilityOf(save: Save): Compatibility | null {
		return this.#compatibilityById[save.id] ?? null;
	}

	launchOf(save: Save): Launch | null {
		if (save.launch_id === null) return null;
		return this.#launchesById.get(save.launch_id) ?? null;
	}

	entriesOf(save: Save): LaunchEntry[] {
		if (save.launch_id === null) return [];
		return this.#entriesByLaunchId.get(save.launch_id) ?? [];
	}

	exactMods(save: Save): LaunchMod[] | null {
		const mods: LaunchMod[] = [];
		for (const item of this.compatibilityOf(save)?.wanted ?? []) {
			const launchMod =
				item.mod && this.#libraryStore.launchModOf(item.mod);
			if (!launchMod) return null;
			mods.push(launchMod);
		}
		return mods;
	}

	isLaunchable(item: WantedMod): boolean {
		return (
			item.mod !== null &&
			this.#libraryStore.launchModOf(item.mod) !== null
		);
	}

	show(save: Save): void {
		this.selectedId = save.id;
	}

	openDetails(mod: Mod): void {
		this.#detailsModId = mod.id;
	}

	closeDetails(): void {
		this.#detailsModId = null;
	}

	async refresh(): Promise<void> {
		if (this.#isRefreshing) {
			this.#isRefreshDue = true;
			return;
		}
		this.#isRefreshing = true;
		try {
			do {
				this.#isRefreshDue = false;
				const gameId = this.#gamesStore.currentId;
				if (gameId) await this.sync(gameId);
			} while (this.#isRefreshDue);
		} finally {
			this.#isRefreshing = false;
		}
	}

	async rescan(): Promise<void> {
		const saves = (await this.#rows.settled()).rows;
		for (const save of saves) save.fill({ metadata: null });
		await Save.updateMany(saves);
		await this.refresh();
	}

	async openFolder(): Promise<void> {
		await invoke('open_saves_folder', {
			app_id: this.#gamesStore.currentId,
		});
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
		const planned =
			save.details === null
				? this.plannedFromLaunch(save)
				: this.plannedFromSave(save);
		await Model.database.transaction((tx) =>
			this.#loadOrderStore.replaceEntries(profile, planned, tx)
		);
	}

	private async sync(gameId: number): Promise<void> {
		if (gameId !== this.#syncedGameId) this.resetFor(gameId);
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
					metadata: null,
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
		const installPath = this.#gamesStore.current?.installPath;
		if (!installPath) return;
		const version = await invoke<string | null>('installed_game_version', {
			app_id: gameId,
			install_path: installPath,
		});
		if (this.#gamesStore.currentId !== gameId) return;
		this.gameVersion = version;
		await this.readPending(gameId, installPath);
	}

	private resetFor(gameId: number): void {
		this.#syncedGameId = gameId;
		this.selectedId = null;
		this.gameVersion = null;
		this.#detailsModId = null;
	}

	private async readPending(
		gameId: number,
		installPath: string
	): Promise<void> {
		const saves = (await this.#rows.settled()).rows;
		const pending = saves.filter((save) => !save.isRead);
		if (!pending.length) return;
		await this.#libraryStore.settled();
		const modFolders = Object.fromEntries(
			this.#libraryStore.list.flatMap((mod) => {
				const { folder } = mod;
				return folder
					? this.#libraryStore
							.gameFilesOf(mod)
							.map((gameFile) => [gameFile, folder])
					: [];
			})
		);
		const results = await invoke<ReadSave[]>('read_saves', {
			app_id: gameId,
			install_path: installPath,
			file_names: pending.map((save) => save.file_name),
			mod_folders: modFolders,
		});
		if (this.#gamesStore.currentId !== gameId) return;
		const byName = Map.groupBy(results, (result) => result.file_name);
		const stillPending = pending.filter(
			(save) => save.exists && !save.isRead
		);
		for (const save of stillPending) {
			const result = byName.get(save.file_name)?.[0];
			save.fill({
				metadata: {
					format: SAVE_METADATA_FORMAT,
					details: result?.details ?? null,
					error: result?.error ?? null,
				},
			});
		}
		await Save.updateMany(stillPending);
	}

	private plannedFromSave(save: Save): PlannedEntry[] {
		return (this.compatibilityOf(save)?.wanted ?? []).flatMap((item) =>
			item.mod
				? [
						{
							entry: {
								enabled: true,
								collapsed: false,
								mod_id: item.mod.id,
								separator_id: null,
								group_id: null,
							},
							disabled: [],
							separator: null,
						},
					]
				: []
		);
	}

	private plannedFromLaunch(save: Save): PlannedEntry[] {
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
				const mod = this.resolveEntry(entry);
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
		return planned;
	}

	private wantedOf(save: Save): WantedMod[] | null {
		const details = save.details;
		if (details)
			return details.mods.map((saveMod) => {
				const mod =
					(saveMod.steam_ref &&
						this.#libraryStore.modBySource(
							'steam',
							saveMod.steam_ref
						)) ||
					this.#libraryStore.modByGameFile(saveMod.game_ref);
				return {
					key: saveMod.game_ref,
					title: mod?.displayTitle ?? saveMod.game_ref,
					packName: mod ? null : saveMod.game_ref,
					mod,
					isOrderKnown: saveMod.is_order_known,
					steamRef: saveMod.steam_ref,
				};
			});
		if (save.launch_id === null) return null;
		return this.entriesOf(save)
			.filter((entry) => entry.kind === 'mod' && entry.enabled)
			.map((entry) => {
				const mod = this.resolveEntry(entry);
				return {
					key: String(entry.id),
					title: mod?.displayTitle ?? entry.title,
					packName: null,
					mod,
					isOrderKnown: true,
					steamRef:
						entry.mod_source === 'steam' ? entry.mod_ref : null,
				};
			});
	}

	private compatibilityWith(save: Save): Compatibility | null {
		const wanted = this.wantedOf(save);
		if (!wanted) return null;
		const slots = this.#loadOrderStore.slotsByModId;
		const enabledIndexes = this.#enabledIndexes;
		const missing: MissingItem[] = [];
		const matched: { item: WantedMod; row: ModRow }[] = [];
		const matchedModIds: Record<number, true> = {};
		for (const item of wanted) {
			const mod = item.mod;
			if (!mod || mod.isMissing) {
				missing.push({ wanted: item, reason: 'gone' });
				continue;
			}
			const row = slots[mod.id];
			if (!row) {
				missing.push({ wanted: item, reason: 'notInProfile' });
				continue;
			}
			if (!row.isEnabled) {
				missing.push({ wanted: item, reason: 'off' });
				continue;
			}
			if (matchedModIds[mod.id]) continue;
			matchedModIds[mod.id] = true;
			matched.push({ item, row });
		}
		const extra = this.#enabledRows.filter(
			(row) => !matchedModIds[row.mod.id]
		);
		const ordered = matched.filter(({ item }) => item.isOrderKnown);
		const isInOrder = SavesStore.longestRising(
			ordered.map(({ row }) => enabledIndexes[row.mod.id])
		);
		const savedNumbers = Object.fromEntries(
			wanted
				.filter((item) => item.isOrderKnown)
				.map((item, index) => [item.key, index + 1])
		);
		const moved: MovedItem[] = ordered
			.filter((_, index) => !isInOrder[index])
			.map(({ item, row }) => ({
				row,
				from: savedNumbers[item.key],
				to: row.number,
			}))
			.sort((a, b) => a.to - b.to);
		return {
			launch: this.launchOf(save),
			wanted,
			missing,
			extra,
			moved,
			changeCount: missing.length + extra.length + moved.length,
			verdict: SavesStore.verdictOf(missing, extra, moved),
		};
	}

	private resolveEntry(entry: LaunchEntry): Mod | null {
		const byId =
			entry.mod_id === null
				? null
				: this.#libraryStore.modById(entry.mod_id);
		if (byId) return byId;
		if (entry.mod_source === null || entry.mod_ref === null) return null;
		return this.#libraryStore.modBySource(entry.mod_source, entry.mod_ref);
	}

	private async housekeep(): Promise<void> {
		const saves = (await this.#rows.settled()).rows;
		const referenced = Map.groupBy(
			saves.filter((save) => save.launch_id !== null),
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

	static newestFirst(a: Save, b: Save): number {
		return b.savedAt.getTime() - a.savedAt.getTime();
	}

	static nameOf(save: Save): string {
		return save.details?.save_name ?? save.file_name;
	}

	private static longestRising(values: readonly number[]): boolean[] {
		const tails: number[] = [];
		const previous = values.map(() => -1);
		for (const [index, value] of values.entries()) {
			let low = 0;
			let high = tails.length;
			while (low < high) {
				const middle = (low + high) >> 1;
				if (values[tails[middle]] < value) low = middle + 1;
				else high = middle;
			}
			if (low > 0) previous[index] = tails[low - 1];
			tails[low] = index;
		}
		const kept = values.map(() => false);
		for (
			let index = tails.at(-1) ?? -1;
			index >= 0;
			index = previous[index]
		)
			kept[index] = true;
		return kept;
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
