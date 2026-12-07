import {
	ConnectionStore,
	Model,
	type Patch,
	type Transaction,
} from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';
import { toast } from 'svelte-sonner';
import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import { gameUiFor } from '@/games/game-ui';
import { t } from '@/lib/i18n';
import { listenWhileAlive } from '@/lib/listen.svelte';
import {
	Mod,
	ModDependency,
	ModGameFile,
	type DependencyRow,
	type ModProblem,
	type ModSource,
} from '@/lib/models';
import {
	GamesStore,
	LoadOrderStore,
	TagsStore,
	WorkshopDownloadsStore,
	type GameEntry,
} from '@/lib/store';
import { logError } from '@/lib/utils';
import { toUnix, unixNow } from '@/lib/values';

type SteamDetails = {
	title: string;
	description: string;
	author_name: string;
	author_ref: string;
	page_url: string;
	preview_url: string | null;
	published_at: number;
	remote_updated_at: number;
	tags: string[];
	required: { item_ref: string; title: string | null }[];
};

type LibraryMod = {
	source: 'steam' | 'local';
	source_ref: string;
	folder: string | null;
	game_files: string[];
	title: string | null;
	preview_file: string | null;
	size_bytes: number | null;
	problem: ModProblem | null;
	installed_updated_at: number | null;
	added_at: number | null;
	unchanged: boolean;
	download_pending: boolean;
};

type RequiredMod = {
	game_file: string;
	title: string;
};

type ScannedFiles = {
	mod: Mod;
	files: readonly string[];
};

type SteamTitles = ReadonlyMap<string, readonly Mod[]>;

type IndexReport = {
	failed: string[];
	dependencies: { folder: string; requires: RequiredMod[] }[];
	is_changed: boolean;
};

type LibraryScan = {
	steam_view: 'subscriptions' | 'workshop_folder' | 'unreachable';
	mods: LibraryMod[];
	pending_details: string[];
};

type ModDetails = {
	source_ref: string;
	steam: SteamDetails;
};

type SubscriptionTime = {
	item_id: number;
	time_subscribed: number;
};

type KnownMod = {
	source_ref: string;
	installed_updated_at: number | null;
	remote_updated_at: number | null;
	size_bytes: number | null;
};

type ScanOptions = {
	full?: boolean;
};

type Enriched = {
	isDone: boolean;
	isPreviewChanged: boolean;
};

export type ScanProgress = {
	app_id: number;
	done: number;
	total: number;
};

export type Enrichment = {
	app_id: number;
	step: 'details' | 'times' | 'index' | 'hash';
	done: number;
	total: number;
};

type IndexProgress = {
	app_id: number;
	step: 'index' | 'hash';
	done: number;
	total: number;
};

export type Thumbnail = {
	mod_id: number;
	file: string;
	width: number;
	height: number;
};

type FollowUp = {
	promise: Promise<void>;
	resolve: () => void;
};

const STEAM_SYNC_EVERY_MS = 7 * 24 * 60 * 60 * 1000;
const DETAILS_CHUNK = 300;

export class LibraryScanStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #tagsStore = TagsStore.get();
	readonly #loadOrderStore = LoadOrderStore.lazy();
	readonly #workshopDownloadsStore = WorkshopDownloadsStore.lazy();

	#scans = $state.raw<Readonly<Record<number, symbol>>>({});
	#scanProgress = $state.raw<ScanProgress | null>(null);
	#enrichment = $state.raw<Enrichment | null>(null);
	#requested: Readonly<Record<number, ScanOptions>> = {};
	#followUps: Readonly<Record<number, FollowUp>> = {};

	indexVersion = $state(0);

	readonly thumbnails = new SvelteMap<number, Thumbnail>();
	readonly failedThumbnails = new SvelteSet<string>();

	readonly isScanning = $derived(this.#gamesStore.currentId in this.#scans);
	readonly scanProgress = $derived(
		this.#scanProgress?.app_id === this.#gamesStore.currentId
			? this.#scanProgress
			: null
	);
	readonly enrichment = $derived(
		this.#enrichment?.app_id === this.#gamesStore.currentId
			? this.#enrichment
			: null
	);

	constructor() {
		super();
		$effect(() => {
			const gameId = this.#gamesStore.currentId;
			if (!gameId) return;
			untrack(() => {
				void this.requestThumbnails(gameId);
				void this.scan();
			});
			return () => this.cancel(gameId);
		});
		listenWhileAlive<ScanProgress>(
			'library-scan-progress',
			(progress) => (this.#scanProgress = progress)
		);
		listenWhileAlive<IndexProgress>('index-progress', (progress) => {
			if (progress.app_id in this.#scans) this.#enrichment = progress;
		});
		listenWhileAlive<Thumbnail[]>('library-thumbnails', (thumbnails) => {
			for (const thumbnail of thumbnails)
				if (!this.isShown(thumbnail))
					this.thumbnails.set(thumbnail.mod_id, thumbnail);
		});
	}

	async scan(options: ScanOptions = {}): Promise<void> {
		const game = this.#gamesStore.current!;
		if (game.app_id in this.#scans) {
			this.#requested = {
				...this.#requested,
				[game.app_id]: {
					full: options.full || this.#requested[game.app_id]?.full,
				},
			};
			return this.followUpOf(game.app_id);
		}
		const scanId = Symbol();
		this.#scans = { ...this.#scans, [game.app_id]: scanId };
		try {
			const full = options.full || LibraryScanStore.isSyncDue(game);
			const startedAt = performance.now();
			const scan = await invoke<LibraryScan | null>('scan_library', {
				app_id: game.app_id,
				full,
				known: await LibraryScanStore.knownSteamMods(game.app_id),
			});
			if (!scan) return;
			const scannedAt = performance.now();
			await this.applyScan(game, scan);
			if (import.meta.env.DEV)
				console.debug(
					`scan ${full ? 'full' : 'light'}: rust ${Math.round(scannedAt - startedAt)} ms, store ${Math.round(performance.now() - scannedAt)} ms, ${scan.mods.length} mods, ${scan.pending_details.length} to enrich`
				);
			await this.requestThumbnails(game.app_id);
			this.resumeDownloads(game.app_id, scan);
			if (scan.pending_details.length) {
				const enriched = await this.enrich(
					game,
					scanId,
					scan.pending_details,
					full
				);
				if (enriched.isDone && full)
					await game.row!.update({ steam_synced_at: unixNow() });
				if (enriched.isPreviewChanged)
					await this.requestThumbnails(game.app_id);
			} else if (full && scan.steam_view === 'subscriptions') {
				await game.row!.update({ steam_synced_at: unixNow() });
			}
			await this.indexMods(game, scanId);
		} finally {
			if (this.#scans[game.app_id] === scanId) {
				this.#scans = LibraryScanStore.without(
					this.#scans,
					game.app_id
				);
				this.#scanProgress = null;
				this.scanAgainIfRequested(game.app_id);
			}
		}
	}

	async requestThumbnails(gameId: number): Promise<void> {
		const mods = await Mod.query()
			.where('game_id', gameId)
			.select('id', 'preview_file', 'custom_preview_file', 'preview_url')
			.toArray();
		if (!mods.length) return;
		await invoke('request_thumbnails', {
			app_id: gameId,
			sources: mods.map((mod) => ({
				mod_id: mod.id,
				file: mod.coverFile,
				url: mod.preview_url,
			})),
		});
	}

	private resumeDownloads(appId: number, scan: LibraryScan): void {
		const pending = scan.mods.flatMap((mod) =>
			mod.source === 'steam' && mod.download_pending
				? [mod.source_ref]
				: []
		);
		if (pending.length)
			void this.#workshopDownloadsStore().resume(appId, pending);
	}

	private cancel(gameId: number): void {
		this.#scans = LibraryScanStore.without(this.#scans, gameId);
		this.#requested = LibraryScanStore.without(this.#requested, gameId);
		this.takeFollowUp(gameId)?.resolve();
		void invoke('cancel_library_scan', { app_id: gameId });
	}

	private scanAgainIfRequested(gameId: number): void {
		const requested = this.#requested[gameId];
		if (!requested) return;
		this.#requested = LibraryScanStore.without(this.#requested, gameId);
		const followUp = this.takeFollowUp(gameId);
		void this.scan(requested).finally(() => followUp?.resolve());
	}

	private followUpOf(gameId: number): Promise<void> {
		const known = this.#followUps[gameId];
		if (known) return known.promise;
		const { promise, resolve } = Promise.withResolvers<void>();
		this.#followUps = {
			...this.#followUps,
			[gameId]: { promise, resolve },
		};
		return promise;
	}

	private takeFollowUp(gameId: number): FollowUp | null {
		const followUp = this.#followUps[gameId] ?? null;
		this.#followUps = LibraryScanStore.without(this.#followUps, gameId);
		return followUp;
	}

	private isShown(thumbnail: Thumbnail): boolean {
		const shown = this.thumbnails.get(thumbnail.mod_id);
		return (
			shown?.file === thumbnail.file &&
			shown.width === thumbnail.width &&
			shown.height === thumbnail.height
		);
	}

	private report(
		gameId: number,
		scanId: symbol,
		enrichment: Enrichment | null
	): void {
		if (this.#scans[gameId] !== scanId) return;
		if (enrichment === null && this.#enrichment?.app_id !== gameId) return;
		this.#enrichment = enrichment;
	}

	private async applyScan(game: GameEntry, scan: LibraryScan): Promise<void> {
		await Model.database.transaction(async (tx) => {
			const known = await Mod.query()
				.where('game_id', game.app_id)
				.select(
					'id',
					'source',
					'source_ref',
					'folder',
					'preview_file',
					'size_bytes',
					'problem',
					'installed_updated_at',
					'missing_since',
					'added_at'
				)
				.toArray(tx);
			const scanned = Map.groupBy(scan.mods, (mod) =>
				LibraryScanStore.identityKey(mod.source, mod.source_ref)
			);
			const now = unixNow();
			const scannedFiles: ScannedFiles[] = [];
			for (const mod of known) {
				const key = LibraryScanStore.identityKey(
					mod.source,
					mod.source_ref
				);
				const found = scanned.get(key)?.[0];
				if (found?.unchanged) {
					mod.fill({ missing_since: null });
					scanned.delete(key);
				} else if (found) {
					mod.fill(LibraryScanStore.scannedColumns(found));
					scannedFiles.push({ mod, files: found.game_files });
					scanned.delete(key);
				} else if (LibraryScanStore.canGoMissing(mod, scan)) {
					mod.fill({
						missing_since: mod.missing_since ?? now,
						problem:
							mod.source === 'steam' &&
							scan.steam_view === 'subscriptions'
								? 'unsubscribed'
								: 'folder_removed',
					});
				}
			}
			await Mod.updateMany(known, tx);
			const added = [...scanned.values()].map(([mod]) => mod);
			const created = await Mod.createMany(
				added.map((mod): Patch<Mod> => ({
					game_id: game.app_id,
					source: mod.source === 'steam' ? 'steam' : 'manual',
					source_ref: mod.source_ref,
					title: mod.title ?? mod.source_ref,
					custom_title: null,
					description: null,
					author_name: null,
					author_ref: null,
					version: null,
					remote_version: null,
					page_url: null,
					preview_url: null,
					custom_preview_file: null,
					published_at: null,
					remote_updated_at: null,
					seen_updated_at: null,
					nexus_mod_id: null,
					nexus_file_id: null,
					added_at: null,
					...LibraryScanStore.scannedColumns(mod),
				})),
				tx
			);
			await LibraryScanStore.saveGameFiles(
				[
					...scannedFiles,
					...created.map((mod, index) => ({
						mod,
						files: added[index].game_files,
					})),
				],
				tx
			);
			const activeProfileId = game.row!.active_profile_id;
			if (activeProfileId !== null && game.row!.scanned_at !== null)
				await this.#loadOrderStore().appendMods(
					activeProfileId,
					created,
					tx
				);
			await game.row!.update({ scanned_at: now }, tx);
		});
	}

	private async indexMods(game: GameEntry, scanId: symbol): Promise<void> {
		if (this.#scans[game.app_id] !== scanId) return;
		const mods = await Mod.query()
			.where('game_id', game.app_id)
			.whereNotNull('folder')
			.whereNull('problem')
			.whereNull('missing_since')
			.select('id', 'folder')
			.toArray();
		this.report(game.app_id, scanId, {
			app_id: game.app_id,
			step: 'index',
			done: 0,
			total: mods.length,
		});
		try {
			const report = await invoke<IndexReport>('index_mods', {
				app_id: game.app_id,
				folders: mods.map((mod) => mod.folder),
			});
			if (report.failed.length)
				logError(`Mods not indexed: ${report.failed.join('; ')}`);
			await LibraryScanStore.applyGameDependencies(
				mods,
				report,
				gameUiFor(game.family).declaredRequirements === 'loadBefore'
			);
			if (report.is_changed || !this.indexVersion) this.indexVersion++;
		} catch (error) {
			logError(error);
			toast.error(t('conflictsPage.indexFailed'), {
				description: String(error),
			});
		} finally {
			this.report(game.app_id, scanId, null);
		}
	}

	private async enrich(
		game: GameEntry,
		scanId: symbol,
		refs: readonly string[],
		full: boolean
	): Promise<Enriched> {
		const enriched: Enriched = { isDone: false, isPreviewChanged: false };
		if (this.#scans[game.app_id] !== scanId) return enriched;
		let progress: Enrichment = {
			app_id: game.app_id,
			step: 'details',
			done: 0,
			total: refs.length,
		};
		this.report(game.app_id, scanId, progress);
		try {
			const library = await LibraryScanStore.steamTitles(game.app_id);
			const knownIds = [...library.keys()].map(Number);
			for (let start = 0; start < refs.length; start += DETAILS_CHUNK) {
				if (this.#scans[game.app_id] !== scanId) return enriched;
				const chunk = refs.slice(start, start + DETAILS_CHUNK);
				const details = await invoke<ModDetails[]>(
					'fetch_mod_details',
					{
						app_id: game.app_id,
						item_ids: chunk.map(Number),
						known_ids: knownIds,
					}
				);
				if (await this.applyDetails(game.app_id, details, library))
					enriched.isPreviewChanged = true;
				progress = {
					...progress,
					done: Math.min(start + chunk.length, refs.length),
				};
				this.report(game.app_id, scanId, progress);
			}
			if (!full) {
				enriched.isDone = true;
				return enriched;
			}
			if (this.#scans[game.app_id] !== scanId) return enriched;
			progress = { ...progress, step: 'times' };
			this.report(game.app_id, scanId, progress);
			const times = await invoke<SubscriptionTime[]>(
				'fetch_subscription_times',
				{ app_id: game.app_id }
			);
			await this.applySubscriptionTimes(game.app_id, times);
			enriched.isDone = true;
			return enriched;
		} catch (error) {
			logError(error);
			return enriched;
		} finally {
			this.report(game.app_id, scanId, null);
		}
	}

	private async applyDetails(
		gameId: number,
		details: readonly ModDetails[],
		library: SteamTitles
	): Promise<boolean> {
		let isPreviewChanged = false;
		await Model.database.transaction(async (tx) => {
			const mods = await Mod.query()
				.where('game_id', gameId)
				.where('source', 'steam')
				.whereIn(
					'source_ref',
					details.map((detail) => detail.source_ref)
				)
				.toArray(tx);
			const byRef = Map.groupBy(mods, (mod) => mod.source_ref);
			const detailed: { mod: Mod; steam: SteamDetails }[] = [];
			const tagged: { mod: Mod; names: string[] }[] = [];
			for (const { source_ref, steam } of details) {
				const mod = byRef.get(source_ref)?.[0];
				if (!mod) continue;
				if (mod.preview_url !== steam.preview_url)
					isPreviewChanged = true;
				if (mod.seen_updated_at === null)
					tagged.push({ mod, names: steam.tags });
				mod.fill({
					...LibraryScanStore.steamColumns(steam),
					...(mod.seen_updated_at === null && {
						seen_updated_at: steam.remote_updated_at,
					}),
				});
				detailed.push({ mod, steam });
			}
			await Mod.updateMany(
				detailed.map(({ mod }) => mod),
				tx
			);
			await this.#tagsStore.applyTags(gameId, tagged, tx);
			await LibraryScanStore.saveSteamDependencies(detailed, library, tx);
		});
		return isPreviewChanged;
	}

	private async applySubscriptionTimes(
		gameId: number,
		times: readonly SubscriptionTime[]
	): Promise<void> {
		await Model.database.transaction(async (tx) => {
			const mods = await Mod.query()
				.where('game_id', gameId)
				.where('source', 'steam')
				.select('id', 'source_ref', 'added_at')
				.toArray(tx);
			const byRef = Map.groupBy(times, (time) => String(time.item_id));
			const changed = mods.flatMap((mod) => {
				const subscribedAt = byRef.get(mod.source_ref)?.[0];
				if (
					!subscribedAt ||
					toUnix(mod.added_at) === subscribedAt.time_subscribed
				)
					return [];
				mod.fill({ added_at: subscribedAt.time_subscribed });
				return [mod];
			});
			await Mod.updateMany(changed, tx);
		});
	}

	private static isSyncDue(game: GameEntry): boolean {
		const syncedAt = game.row?.steam_synced_at ?? null;
		return (
			syncedAt === null ||
			Date.now() - syncedAt.getTime() > STEAM_SYNC_EVERY_MS
		);
	}

	private static async steamTitles(gameId: number): Promise<SteamTitles> {
		const mods = await Mod.query()
			.where('game_id', gameId)
			.where('source', 'steam')
			.select('id', 'source_ref', 'title')
			.toArray();
		return Map.groupBy(mods, (mod) => mod.source_ref);
	}

	private static async knownSteamMods(gameId: number): Promise<KnownMod[]> {
		const mods = await Mod.query()
			.where('game_id', gameId)
			.where('source', 'steam')
			.whereNull('missing_since')
			.select(
				'id',
				'source_ref',
				'installed_updated_at',
				'remote_updated_at',
				'size_bytes'
			)
			.toArray();
		return mods.map((mod) => ({
			source_ref: mod.source_ref,
			installed_updated_at: toUnix(mod.installed_updated_at),
			remote_updated_at: toUnix(mod.remote_updated_at),
			size_bytes: mod.size_bytes,
		}));
	}

	private static identityKey(
		source: ModSource | LibraryMod['source'],
		sourceRef: string
	): string {
		return `${source === 'steam' ? 'steam' : 'local'}:${sourceRef}`;
	}

	private static canGoMissing(mod: Mod, scan: LibraryScan): boolean {
		if (mod.source === 'base') return false;
		return mod.source !== 'steam' || scan.steam_view !== 'unreachable';
	}

	private static scannedColumns(mod: LibraryMod) {
		return {
			folder: mod.folder,
			preview_file: mod.preview_file,
			size_bytes: mod.size_bytes,
			problem: mod.problem,
			installed_updated_at: mod.installed_updated_at,
			missing_since: null,
			...(mod.added_at !== null && { added_at: mod.added_at }),
		};
	}

	private static steamColumns(steam: SteamDetails) {
		return {
			title: steam.title,
			description: steam.description,
			author_name: steam.author_name,
			author_ref: steam.author_ref,
			page_url: steam.page_url,
			preview_url: steam.preview_url,
			published_at: steam.published_at,
			remote_updated_at: steam.remote_updated_at,
		};
	}

	private static async applyGameDependencies(
		mods: readonly Mod[],
		report: IndexReport,
		isOptional: boolean
	): Promise<void> {
		const requiresByFolder = Object.fromEntries(
			report.dependencies.map(({ folder, requires }) => [
				folder,
				requires,
			])
		) as Record<string, RequiredMod[] | undefined>;
		const pairs = mods.flatMap((mod) => {
			const requires = requiresByFolder[mod.folder!];
			return requires ? [{ mod, requires }] : [];
		});
		await Model.database.transaction((tx) =>
			LibraryScanStore.saveGameDependencies(pairs, isOptional, tx)
		);
	}

	private static async saveGameDependencies(
		mods: readonly { mod: Mod; requires: RequiredMod[] }[],
		isOptional: boolean,
		tx: Transaction
	): Promise<void> {
		if (!mods.length) return;
		const previous = await ModDependency.query()
			.whereIn(
				'mod_id',
				mods.map(({ mod }) => mod.id)
			)
			.where('origin', 'game')
			.toArray(tx);
		const previousByModId = Map.groupBy(
			previous,
			(dependency) => dependency.mod_id
		);
		const changes = mods.map(({ mod, requires }) => {
			const known = (previousByModId.get(mod.id) ?? []).filter(
				(dependency) => dependency.optional === isOptional
			);
			const wanted = requires.filter(
				(required, index) =>
					requires.findIndex(
						(other) => other.game_file === required.game_file
					) === index
			);
			return {
				mod,
				stale: (previousByModId.get(mod.id) ?? []).filter(
					(dependency) =>
						dependency.optional !== isOptional ||
						!wanted.some(
							(required) =>
								required.game_file === dependency.required_ref
						)
				),
				missing: wanted.filter(
					(required) =>
						!known.some(
							(dependency) =>
								dependency.required_ref === required.game_file
						)
				),
			};
		});
		await ModDependency.deleteMany(
			changes.flatMap(({ stale }) => stale),
			tx
		);
		await ModDependency.createMany(
			changes.flatMap(({ mod, missing }) =>
				missing.map((required) => ({
					mod_id: mod.id,
					required_ref: required.game_file,
					required_title: required.title,
					optional: isOptional,
					origin: 'game' as const,
					notes: null,
				}))
			),
			tx
		);
	}

	private static async saveGameFiles(
		mods: readonly ScannedFiles[],
		tx: Transaction
	): Promise<void> {
		if (!mods.length) return;
		const previous = await ModGameFile.query()
			.whereIn(
				'mod_id',
				mods.map(({ mod }) => mod.id)
			)
			.toArray(tx);
		const previousByModId = Map.groupBy(previous, (row) => row.mod_id);
		const stale = mods.flatMap(({ mod, files }) =>
			(previousByModId.get(mod.id) ?? []).filter(
				(row) => !files.includes(row.name)
			)
		);
		const missing = mods.flatMap(({ mod, files }) => {
			const known = previousByModId.get(mod.id) ?? [];
			return files
				.filter(
					(name, index) =>
						files.indexOf(name) === index &&
						!known.some((row) => row.name === name)
				)
				.map((name) => ({ mod_id: mod.id, name }));
		});
		await ModGameFile.deleteMany(stale, tx);
		await ModGameFile.createMany(missing, tx);
	}

	private static async saveSteamDependencies(
		mods: readonly { mod: Mod; steam: SteamDetails }[],
		library: SteamTitles,
		tx: Transaction
	): Promise<void> {
		if (!mods.length) return;
		const previous = await ModDependency.query()
			.whereIn(
				'mod_id',
				mods.map(({ mod }) => mod.id)
			)
			.where('origin', 'steam')
			.toArray(tx);
		await ModDependency.reconcile(
			previous,
			mods.flatMap(({ mod, steam }) =>
				steam.required.map((required): DependencyRow => ({
					mod_id: mod.id,
					required_ref: required.item_ref,
					required_title:
						required.title ??
						library.get(required.item_ref)?.[0].title ??
						null,
					optional: false,
					origin: 'steam',
					notes: null,
				}))
			),
			tx
		);
	}

	private static without<T>(
		record: Readonly<Record<number, T>>,
		key: number
	): Record<number, T> {
		return Object.fromEntries(
			Object.entries(record).filter(([entry]) => Number(entry) !== key)
		);
	}
}
