import { ConnectionStore, Model, type Patch } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import { listenWhileAlive } from '@/lib/listen.svelte';
import {
	Launch,
	LaunchEntry,
	Separator,
	type LaunchMod,
	type Save,
} from '@/lib/models';
import {
	GamesStore,
	LibraryStore,
	LoadOrderStore,
	ProfilesStore,
	type ModRow,
} from '@/lib/store';
import { toUnix, unixNow } from '@/lib/values';

export type PlayOptions = {
	save?: Save | null;
	mods?: readonly LaunchMod[] | null;
	snapshotLaunchId?: number | null;
};

const TICK_MS = 1000;

export class LaunchStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #open = this.query(() =>
		Launch.query()
			.where('game_id', this.#gamesStore.currentId)
			.whereNull('ended_at')
			.orderBy('started_at', 'desc')
	);

	#now = $state(unixNow());
	#checkedLaunchId: number | null = null;
	isLaunching = $state(false);

	readonly current = $derived(this.#open.rows[0] ?? null);
	readonly isRunning = $derived(this.current !== null);
	readonly elapsedSeconds = $derived.by(() => {
		const launch = this.current;
		if (!launch) return 0;
		return Math.max(0, this.#now - toUnix(launch.started_at));
	});

	constructor() {
		super();
		listenWhileAlive<number>(
			'game-exited',
			(appId) => void this.closeOpen(appId)
		);
		$effect(() => {
			if (!this.isRunning) return;
			this.#now = unixNow();
			const timer = setInterval(() => (this.#now = unixNow()), TICK_MS);
			return () => clearInterval(timer);
		});
		$effect(() => {
			const launch = this.current;
			if (!launch || !this.#open.loaded) return;
			untrack(() => void this.reconcile(launch));
		});
	}

	async play(options: PlayOptions = {}): Promise<void> {
		const game = this.#gamesStore.current!;
		const profile = this.#profilesStore.active!;
		if (!game.installPath || this.current || this.isLaunching) return;
		this.isLaunching = true;
		try {
			await this.#libraryStore.settled();
			const launch = await Model.database.transaction(async (tx) => {
				const created = await Launch.create(
					{
						game_id: game.app_id,
						profile_id: profile.id,
						profile_name: profile.name,
						started_at: unixNow(),
						ended_at: null,
						loaded_save: options.save?.file_name ?? null,
					},
					tx
				);
				this.#checkedLaunchId = created.id;
				await LaunchEntry.createMany(
					options.snapshotLaunchId == null
						? this.snapshot(created.id)
						: await this.copySnapshot(
								options.snapshotLaunchId,
								created.id
							),
					tx
				);
				await profile.update({ last_used_at: unixNow() }, tx);
				return created;
			});
			try {
				await invoke('launch_game', {
					app_id: game.app_id,
					install_path: game.installPath,
					mods: options.mods ?? this.launchMods(),
					save: options.save?.file_name ?? null,
				});
			} catch (error) {
				await this.close(launch);
				throw error;
			}
		} finally {
			this.isLaunching = false;
		}
	}

	async forceQuit(): Promise<void> {
		await invoke('force_quit_game', {
			app_id: this.#gamesStore.current!.app_id,
		});
	}

	static formatElapsed(seconds: number): string {
		const hours = Math.floor(seconds / 3600);
		const minutes = Math.floor((seconds % 3600) / 60);
		const rest = seconds % 60;
		const pad = (value: number) => String(value).padStart(2, '0');
		return hours
			? `${hours}:${pad(minutes)}:${pad(rest)}`
			: `${pad(minutes)}:${pad(rest)}`;
	}

	private async reconcile(launch: Launch): Promise<void> {
		if (this.#checkedLaunchId === launch.id) return;
		this.#checkedLaunchId = launch.id;
		const running = await invoke<boolean>('watch_game', {
			app_id: launch.game_id,
		});
		if (!running) await this.close(launch);
	}

	private async closeOpen(appId: number): Promise<void> {
		const open = await Launch.query()
			.where('game_id', appId)
			.whereNull('ended_at')
			.toArray();
		for (const launch of open) await this.close(launch);
	}

	private async close(launch: Launch): Promise<void> {
		if (launch.ended_at !== null) return;
		await launch.update({ ended_at: unixNow() });
	}

	private async copySnapshot(
		launchId: number,
		newLaunchId: number
	): Promise<Patch<LaunchEntry>[]> {
		const rows = await LaunchEntry.query()
			.where('launch_id', launchId)
			.orderBy('order_index')
			.toArray();
		return rows.map((row) => ({
			launch_id: newLaunchId,
			order_index: row.order_index,
			kind: row.kind,
			enabled: row.enabled,
			mod_id: row.mod_id,
			mod_source: row.mod_source,
			mod_ref: row.mod_ref,
			group_id: row.group_id,
			group_index: row.group_index,
			title: row.title,
			background_color: row.background_color,
			text_color: row.text_color,
		}));
	}

	private launchMods(): LaunchMod[] {
		const slots = this.#loadOrderStore.slotsByModId;
		return this.#loadOrderStore.modRows.flatMap((row) =>
			row.isEnabled && slots[row.mod.id] === row
				? (this.#libraryStore.launchModOf(row.mod) ?? [])
				: []
		);
	}

	private snapshot(launchId: number): Patch<LaunchEntry>[] {
		const rows: Patch<LaunchEntry>[] = [];
		const base = {
			launch_id: launchId,
			mod_id: null,
			mod_source: null,
			mod_ref: null,
			group_id: null,
			group_index: null,
			background_color: null,
			text_color: null,
		};
		const modRow = (
			row: ModRow,
			groupIndex: number | null
		): Patch<LaunchEntry> => ({
			...base,
			order_index: rows.length,
			kind: 'mod',
			enabled: row.isEnabled,
			mod_id: row.mod.id,
			mod_source: row.mod.source,
			mod_ref: row.mod.source_ref,
			group_id: row.group?.id ?? null,
			group_index: groupIndex,
			title: row.mod.displayTitle,
		});
		for (const entry of this.#loadOrderStore.entries) {
			const row = this.#loadOrderStore.rowByKey(entry.id);
			if (!row) continue;
			if (row.kind === 'mod') {
				rows.push(modRow(row, null));
			} else if (row.kind === 'separator') {
				rows.push({
					...base,
					order_index: rows.length,
					kind: 'separator',
					enabled: true,
					...Separator.copyOf(row.separator),
				});
			} else if (row.kind === 'group') {
				const groupIndex = rows.length;
				rows.push({
					...base,
					order_index: groupIndex,
					kind: 'group',
					enabled: entry.enabled,
					group_id: row.group.id,
					title: row.group.name,
					background_color: row.group.color,
				});
				for (const member of row.members)
					rows.push(modRow(member, groupIndex));
			}
		}
		return rows;
	}
}
