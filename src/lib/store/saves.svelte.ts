import { ConnectionStore, Model } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import {
	Launch,
	LaunchEntry,
	ProfileEntry,
	ProfileGroupDisabled,
	Save,
	Separator,
	type Mod,
} from '@/lib/models';
import { spreadKeys } from '@/lib/position';
import { unixNow } from '@/lib/utils';

import { GamesStore } from './games.svelte';
import { GroupsStore } from './groups.svelte';
import { LaunchStore, type LaunchMod } from './launch.svelte';
import { LibraryStore } from './library';
import { LoadOrderStore, type ModRow } from './load-order.svelte';
import { ProfilesStore } from './profiles.svelte';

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
	verdict: 'ok' | 'order' | 'bad';
};

type SaveFile = {
	file_name: string;
	size_bytes: number;
	modified_at: number;
};

const KEEP_LAUNCHES_FOR_SECONDS = 30 * 24 * 60 * 60;

export class SavesStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #groupsStore = GroupsStore.get();
	readonly #launchStore = LaunchStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #gameId = $derived(this.#gamesStore.current?.app_id ?? 0);
	readonly #rows = this.query(() =>
		Save.query()
			.where('game_id', this.#gameId)
			.orderBy('modified_at', 'desc')
	);
	readonly #launches = this.query(() =>
		Launch.query().where('game_id', this.#gameId).orderBy('started_at')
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

	constructor() {
		super();
		$effect(() => {
			if (!this.#gameId || !this.#launches.loaded) return;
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
		return (
			this.#launches.rows.find(
				(launch) => launch.id === save.launch_id
			) ?? null
		);
	}

	entriesOf(save: Save): LaunchEntry[] {
		return this.#entries.rows
			.filter((entry) => entry.launch_id === save.launch_id)
			.sort((a, b) => a.order_index - b.order_index);
	}

	compatibilityOf(save: Save): Compatibility | null {
		const launch = this.launchOf(save);
		if (!launch) return null;
		const entries = this.entriesOf(save);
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
		const matchedModIds: Record<number, true> = {};
		for (const { row } of matched) matchedModIds[row.mod.id] = true;
		const extra = current.filter((row) => !(row.mod.id in matchedModIds));
		const currentOrder = current
			.filter((row) => row.mod.id in matchedModIds)
			.map((row) => row.mod.id);
		const moved: MovedItem[] = [];
		matched.forEach(({ row }, snapshotIndex) => {
			const currentIndex = currentOrder.indexOf(row.mod.id);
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
			verdict:
				missing.length || extra.length
					? 'bad'
					: moved.length
						? 'order'
						: 'ok',
		};
	}

	exactMods(save: Save): LaunchMod[] | null {
		const mods: LaunchMod[] = [];
		for (const entry of this.entriesOf(save)) {
			if (entry.kind !== 'mod' || !entry.enabled) continue;
			const mod = this.resolve(entry);
			if (
				!mod ||
				mod.isMissing ||
				mod.problem !== null ||
				mod.folder === null ||
				mod.game_ref === null
			)
				return null;
			mods.push({ folder: mod.folder, game_ref: mod.game_ref });
		}
		return mods;
	}

	async refresh(): Promise<void> {
		const gameId = this.#gameId;
		if (!gameId || this.#isRefreshing) return;
		this.#isRefreshing = true;
		try {
			const files = await invoke<SaveFile[]>('list_saves', {
				app_id: gameId,
			});
			const launches = this.#launches.rows;
			const known = this.list;
			const seen: Record<string, true> = {};
			for (const file of files) {
				seen[file.file_name] = true;
				const launchId =
					SavesStore.launchAt(launches, file.modified_at)?.id ?? null;
				const existing = known.find(
					(save) => save.file_name === file.file_name
				);
				if (!existing) {
					await Save.create({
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
					Math.floor(existing.modified_at.getTime() / 1000) !==
						file.modified_at;
				if (isChanged)
					await existing.update({
						size_bytes: file.size_bytes,
						modified_at: file.modified_at,
						launch_id: launchId ?? existing.launch_id,
					});
				else if (existing.launch_id === null && launchId !== null)
					await existing.update({ launch_id: launchId });
			}
			const gone = known.filter((save) => !(save.file_name in seen));
			if (gone.length) await Save.deleteMany(gone);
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
		const profile = this.#profilesStore.active;
		if (!profile) return;
		const entries = this.entriesOf(save);
		const groups = Object.fromEntries(
			this.#groupsStore.list.map((group) => [group.id, group])
		);
		type Planned = {
			entry: {
				enabled: boolean;
				collapsed: boolean;
				mod_id: number | null;
				separator_id: number | null;
				group_id: number | null;
			};
			disabled: number[];
			separator: LaunchEntry | null;
		};
		const planned: Planned[] = [];
		const groupSlots: Record<number, Planned> = {};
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
				if (entry.group_id === null || !(entry.group_id in groups))
					continue;
				const slot: Planned = {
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
			const positions = spreadKeys(planned.length);
			for (const [index, item] of planned.entries()) {
				let separatorId: number | null = null;
				if (item.separator) {
					const separator = await Separator.create(
						{
							title: item.separator.title,
							background_color: item.separator.background_color,
							text_color: item.separator.text_color,
						},
						tx
					);
					separatorId = separator.id;
				}
				await ProfileEntry.create(
					{
						...item.entry,
						separator_id: separatorId,
						profile_id: profile.id,
						position: positions[index],
					},
					tx
				);
				if (item.disabled.length && item.entry.group_id !== null)
					await ProfileGroupDisabled.createMany(
						item.disabled.map((modId) => ({
							profile_id: profile.id,
							group_id: item.entry.group_id!,
							mod_id: modId,
						})),
						tx
					);
			}
		});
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
		return (
			this.#libraryStore.list.find(
				(mod) =>
					mod.source === entry.mod_source &&
					mod.source_ref === entry.mod_ref
			) ?? null
		);
	}

	private async housekeep(): Promise<void> {
		const referenced: Record<number, true> = {};
		for (const save of this.list)
			if (save.launch_id !== null) referenced[save.launch_id] = true;
		const cutoff = unixNow() - KEEP_LAUNCHES_FOR_SECONDS;
		const stale = this.#launches.rows.filter(
			(launch) =>
				!(launch.id in referenced) &&
				launch.ended_at !== null &&
				Math.floor(launch.started_at.getTime() / 1000) < cutoff
		);
		if (stale.length) await Launch.deleteMany(stale);
	}

	private static launchAt(
		launches: readonly Launch[],
		modifiedAt: number
	): Launch | null {
		for (let index = launches.length - 1; index >= 0; index--) {
			const launch = launches[index];
			const started = Math.floor(launch.started_at.getTime() / 1000);
			const ended = launch.ended_at
				? Math.floor(launch.ended_at.getTime() / 1000)
				: Number.POSITIVE_INFINITY;
			if (modifiedAt >= started && modifiedAt <= ended) return launch;
		}
		return null;
	}
}
