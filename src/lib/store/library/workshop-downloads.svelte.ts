import { ConnectionStore, Model } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import { t } from '@/lib/i18n';
import { Mod } from '@/lib/models';
import { GamesStore, LibraryScanStore, type RemovedMods } from '@/lib/store';
import { TransferRate } from '@/lib/transfer-rate.svelte';
import { logError } from '@/lib/utils';
import { isOneOf, toUnix } from '@/lib/values';

export type WorkshopDownloadKind = 'import' | 'resume' | 'update';

export type WorkshopDownloadStatus =
	| 'queued'
	| 'downloading'
	| 'installed'
	| 'up_to_date'
	| 'updated'
	| 'subscribe_failed'
	| 'update_failed'
	| 'unsubscribed';

export type WorkshopDownload = {
	source_ref: string;
	title: string;
	status: WorkshopDownloadStatus;
	downloaded_bytes: number;
	total_bytes: number | null;
	installed_updated_at: number | null;
	is_update: boolean;
	error: string | null;
};

export type WatchItem = {
	source_ref: string;
	title: string;
};

export type UpdateItem = WatchItem & {
	installed_updated_at: number | null;
};

type SubscribedMods = {
	subscribed: number[];
	failures: { item_id: number; reason: string }[];
};

type UpdateRequest = {
	source_ref: string;
	status: 'queued' | 'up_to_date' | 'update_failed';
	error: string | null;
};

type ItemDownload = {
	source_ref: string;
	status: 'queued' | 'downloading' | 'installed' | 'unsubscribed';
	downloaded_bytes: number;
	total_bytes: number | null;
	installed_updated_at: number | null;
};

const POLL_EVERY_MS = 2000;
const SILENT_POLLS = 3;
const RATE_WINDOW_MS = 30_000;
const PENDING = [
	'queued',
	'downloading',
] as const satisfies readonly WorkshopDownloadStatus[];
const DONE = [
	'installed',
	'up_to_date',
	'updated',
] as const satisfies readonly WorkshopDownloadStatus[];
const PROBLEMS = [
	'subscribe_failed',
	'update_failed',
	'unsubscribed',
] as const satisfies readonly WorkshopDownloadStatus[];

export class WorkshopDownloadsStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #scanStore = LibraryScanStore.get();

	#appId = $state(0);
	#kind = $state<WorkshopDownloadKind>('import');
	#items = $state.raw<readonly WorkshopDownload[]>([]);
	#timer: ReturnType<typeof setTimeout> | null = null;
	#pollGeneration = 0;
	#needsScan = false;
	#isStopping = $state(false);
	#failedPolls = $state(0);
	#idleWaiters: (() => void)[] = [];

	readonly #rate = new TransferRate(RATE_WINDOW_MS, POLL_EVERY_MS);
	readonly #isCurrentGame = $derived(
		this.#appId !== 0 && this.#appId === this.#gamesStore.currentId
	);

	isOpen = $state(false);

	readonly kind = $derived(this.#kind);
	readonly isStopping = $derived(this.#isStopping);
	readonly items = $derived(this.#isCurrentGame ? this.#items : []);
	readonly total = $derived(this.items.length);
	readonly pending = $derived(
		this.items.filter((item) => isOneOf(PENDING, item.status))
	);
	readonly done = $derived(
		this.items.filter((item) => WorkshopDownloadsStore.isDone(item)).length
	);
	readonly problems = $derived(
		this.items.filter((item) => WorkshopDownloadsStore.isProblem(item))
	);
	readonly failed = $derived(this.problems.length);
	readonly stoppable = $derived(
		this.pending.filter((item) => !item.is_update)
	);
	readonly pendingUpdates = $derived(
		this.pending.length - this.stoppable.length
	);
	readonly isActive = $derived(this.pending.length > 0);
	readonly isSteamSilent = $derived(
		this.#failedPolls >= SILENT_POLLS && this.isActive
	);
	readonly isFinished = $derived(this.total > 0 && !this.isActive);
	readonly canStop = $derived(this.stoppable.length > 0);
	readonly secondsLeft = $derived.by((): number | null => {
		if (!this.isActive) return null;
		const rate = this.#rate.bytesPerSecond;
		if (rate === null) return null;
		let remaining = 0;
		for (const item of this.pending) {
			if (item.total_bytes === null) return null;
			remaining += item.total_bytes - item.downloaded_bytes;
		}
		return Math.max(0, Math.round(remaining / rate));
	});

	constructor() {
		super();
		$effect(() => {
			if (this.isActive) return;
			untrack(() => {
				const waiters = this.#idleWaiters;
				this.#idleWaiters = [];
				for (const resolve of waiters) resolve();
			});
		});
	}

	static isDone(item: WorkshopDownload): boolean {
		return isOneOf(DONE, item.status);
	}

	static isProblem(item: WorkshopDownload): boolean {
		return isOneOf(PROBLEMS, item.status);
	}

	async subscribe(items: readonly WatchItem[]): Promise<void> {
		const game = this.#gamesStore.current!;
		if (this.#kind === 'update') await this.untilIdle();
		const result = await invoke<SubscribedMods>('subscribe_mods', {
			app_id: game.app_id,
			item_ids: items.map((item) => Number(item.source_ref)),
		});
		const failures = Map.groupBy(result.failures, (failure) =>
			String(failure.item_id)
		);
		const entries = items.map((item) => {
			const reason = failures.get(item.source_ref)?.[0].reason;
			return WorkshopDownloadsStore.entry(
				item,
				reason === undefined ? 'queued' : 'subscribe_failed',
				reason ?? null,
				null
			);
		});
		if (
			this.#appId === game.app_id &&
			this.isActive &&
			this.#kind !== 'update'
		) {
			const tracked = Map.groupBy(this.#items, (item) => item.source_ref);
			this.#items = [
				...this.#items,
				...entries.filter((entry) => !tracked.has(entry.source_ref)),
			];
		} else this.start(game.app_id, 'import', entries);
		this.isOpen = true;
		if (result.subscribed.length) await this.#scanStore.scan();
	}

	async forceUpdate(items: readonly UpdateItem[]): Promise<void> {
		const game = this.#gamesStore.current!;
		await this.untilIdle();
		this.start(
			game.app_id,
			'update',
			items.map((item) =>
				WorkshopDownloadsStore.entry(item, 'queued', null, {
					installedUpdatedAt: item.installed_updated_at,
				})
			),
			false
		);
		this.isOpen = true;
		let requests: UpdateRequest[];
		try {
			requests = await invoke<UpdateRequest[]>('force_update_mods', {
				app_id: game.app_id,
				item_ids: items.map((item) => Number(item.source_ref)),
			});
		} catch (error) {
			if (this.#appId !== game.app_id) return;
			this.#items = this.#items.map((item) => ({
				...item,
				status: 'update_failed',
				error: String(error),
			}));
			return;
		}
		if (this.#appId !== game.app_id || this.#kind !== 'update') return;
		const byRef = Map.groupBy(requests, (request) => request.source_ref);
		this.#items = this.#items.map((item) => {
			const request = byRef.get(item.source_ref)?.[0];
			return {
				...item,
				status: request?.status ?? 'update_failed',
				error: request?.error ?? null,
			};
		});
		this.schedule(0);
	}

	async resume(appId: number, refs: readonly string[]): Promise<void> {
		if (this.#appId === appId && this.isActive) return;
		const mods = await Mod.query()
			.where('game_id', appId)
			.whereIn('source_ref', [...refs])
			.toArray();
		this.start(
			appId,
			'resume',
			mods.map((mod) =>
				WorkshopDownloadsStore.entry(
					{ source_ref: mod.source_ref, title: mod.displayTitle },
					'queued',
					null,
					mod.problem === 'not_downloaded'
						? null
						: {
								installedUpdatedAt: toUnix(
									mod.installed_updated_at
								),
							}
				)
			)
		);
	}

	async stop(): Promise<void> {
		const refs = this.stoppable.map((item) => item.source_ref);
		if (!refs.length) return;
		this.#isStopping = true;
		try {
			const removed = await invoke<RemovedMods>('remove_mods', {
				app_id: this.#appId,
				item_ids: refs.map(Number),
				folders: [],
			});
			const unsubscribed = removed.unsubscribed.map(String);
			await Model.database.transaction(async (tx) => {
				const rows = await Mod.query()
					.where('game_id', this.#appId)
					.where('source', 'steam')
					.whereIn('source_ref', unsubscribed)
					.toArray(tx);
				await Mod.deleteMany(rows, tx);
			});
			const stopped = Map.groupBy(unsubscribed, (ref) => ref);
			this.#items = this.#items.map((item) =>
				stopped.has(item.source_ref)
					? { ...item, status: 'unsubscribed' }
					: item
			);
			if (removed.failures.length)
				throw new Error(
					t('library.remove.failed', {
						failures: removed.failures.join('; '),
					})
				);
			if (!this.isActive) {
				this.stopPolling();
				if (this.#needsScan) await this.scanIfPossible(this.#appId);
			}
		} finally {
			this.#isStopping = false;
		}
	}

	dismiss(): void {
		this.isOpen = false;
		if (this.isActive) return;
		this.stopPolling();
		this.#items = [];
		this.#appId = 0;
	}

	private start(
		appId: number,
		kind: WorkshopDownloadKind,
		items: readonly WorkshopDownload[],
		poll = true
	): void {
		this.stopPolling();
		this.#appId = appId;
		this.#kind = kind;
		this.#items = items;
		this.#rate.reset();
		this.#needsScan = false;
		this.#failedPolls = 0;
		if (poll) this.schedule(0);
	}

	private untilIdle(): Promise<void> {
		if (!this.isActive) return Promise.resolve();
		const { promise, resolve } = Promise.withResolvers<void>();
		this.#idleWaiters.push(resolve);
		return promise;
	}

	private schedule(delay: number): void {
		this.#timer = setTimeout(() => void this.poll(), delay);
	}

	private stopPolling(): void {
		if (this.#timer !== null) clearTimeout(this.#timer);
		this.#timer = null;
		this.#pollGeneration++;
	}

	private async poll(): Promise<void> {
		this.#timer = null;
		const appId = this.#appId;
		const generation = this.#pollGeneration;
		const pending = this.#items.filter((item) =>
			isOneOf(PENDING, item.status)
		);
		if (!pending.length) return;
		let progress: ItemDownload[];
		try {
			progress = await invoke<ItemDownload[]>('fetch_download_progress', {
				app_id: appId,
				item_ids: pending.map((item) => Number(item.source_ref)),
			});
		} catch (error) {
			if (this.#failedPolls === 0) logError(error);
			this.#failedPolls++;
			if (this.#pollGeneration === generation)
				this.schedule(POLL_EVERY_MS);
			return;
		}
		this.#failedPolls = 0;
		if (this.#pollGeneration !== generation) return;
		const byRef = Map.groupBy(progress, (item) => item.source_ref);
		let finished = 0;
		this.#items = this.#items.map((item) => {
			const found = byRef.get(item.source_ref)?.[0];
			if (!found || !isOneOf(PENDING, item.status)) return item;
			const status = this.statusOf(item, found);
			if (status === 'installed' || status === 'updated') finished++;
			const totalBytes = found.total_bytes ?? item.total_bytes;
			if (
				status === item.status &&
				found.downloaded_bytes === item.downloaded_bytes &&
				totalBytes === item.total_bytes
			)
				return item;
			return {
				...item,
				status,
				downloaded_bytes: found.downloaded_bytes,
				total_bytes: totalBytes,
			};
		});
		this.sample();
		if (finished) this.#needsScan = true;
		const isPending = this.#items.some((item) =>
			isOneOf(PENDING, item.status)
		);
		if (!isPending) {
			if (this.#needsScan) await this.scanIfPossible(appId);
			return;
		}
		if (this.#pollGeneration === generation) this.schedule(POLL_EVERY_MS);
	}

	private statusOf(
		item: WorkshopDownload,
		found: ItemDownload
	): WorkshopDownloadStatus {
		if (found.status !== 'installed' || !item.is_update)
			return found.status;
		const isNewer =
			found.installed_updated_at !== null &&
			found.installed_updated_at !== item.installed_updated_at;
		return isNewer ? 'updated' : 'up_to_date';
	}

	private sample(): void {
		const bytes = this.#items.reduce(
			(sum, item) =>
				sum +
				(isOneOf(DONE, item.status)
					? (item.total_bytes ?? item.downloaded_bytes)
					: item.downloaded_bytes),
			0
		);
		this.#rate.sample(bytes);
	}

	private async scanIfPossible(appId: number): Promise<void> {
		if (this.#gamesStore.current?.app_id !== appId) return;
		this.#needsScan = false;
		await this.#scanStore.scan();
	}

	private static entry(
		item: WatchItem,
		status: WorkshopDownloadStatus,
		error: string | null,
		update: { installedUpdatedAt: number | null } | null
	): WorkshopDownload {
		return {
			source_ref: item.source_ref,
			title: item.title,
			status,
			downloaded_bytes: 0,
			total_bytes: null,
			installed_updated_at: update?.installedUpdatedAt ?? null,
			is_update: update !== null,
			error,
		};
	}
}
