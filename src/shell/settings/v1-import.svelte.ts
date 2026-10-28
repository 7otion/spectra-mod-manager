import { Model, type Transaction } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

import { type Hex, isHex } from '@/lib/color';
import type { InstallProgress } from '@/lib/install-progress';
import { Mod, Profile, ProfileEntry, Separator } from '@/lib/models';
import { spreadKeys } from '@/lib/position';
import {
	GamesStore,
	LibraryScanStore,
	LibraryStore,
	NexusStore,
	ProfilesStore,
	SettingsStore,
} from '@/lib/store';
import { unixNow } from '@/lib/values';

export type V1Step = 'source' | 'preview' | 'importing' | 'summary';
export type V1Transfer = 'copy' | 'move';
export type V1Phase = 'mods' | 'scan' | 'database';

type V1Separator = {
	background_color: string | null;
	text_color: string | null;
	collapsed: boolean;
};

type V1Entry = {
	id: string;
	title: string;
	enabled: boolean;
	separator: V1Separator | null;
};

type V1Profile = {
	name: string;
	entries: V1Entry[];
};

type V1LocalMod = {
	id: string;
	folder: string;
	title: string;
	categories: string[];
	entries: string[];
	size_bytes: number;
};

type V1Meta = {
	id: string;
	title: string | null;
	categories: string[];
};

type V1Data = {
	profiles: V1Profile[];
	local_mods: V1LocalMod[];
	metas: V1Meta[];
	nexus_api_key: string | null;
};

type InstallResult = {
	installed: string[];
	problem: { name: string; problem: string } | null;
	cancelled: boolean;
};

export type V1ProfilePreview = {
	name: string;
	finalName: string;
	entries: number;
};

export type V1Preview = {
	profiles: V1ProfilePreview[];
	separators: number;
	localMods: number;
	localBytes: number;
	customTitles: number;
	tags: number;
	hasNexusKey: boolean;
};

export type V1NotFound = {
	id: string;
	title: string;
	kind: 'steam' | 'manual';
};

export type V1Summary = {
	profiles: number;
	entries: number;
	separators: number;
	localMods: number;
	customTitles: number;
	tags: number;
	nexus: 'imported' | 'invalid' | 'skipped';
	notFound: V1NotFound[];
	failedMods: string[];
};

type EntryRow = {
	profile_id: number;
	enabled: boolean;
	collapsed: boolean;
	mod_id: number | null;
	separator_id: number | null;
	group_id: number | null;
};

type LocalProgress = {
	index: number;
	total: number;
	name: string;
};

const PLAIN_COLORS = ['#ffffff', '#fefefe', '#000000'];

export class V1Import {
	readonly #gamesStore = GamesStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #nexusStore = NexusStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #libraryScanStore = LibraryScanStore.get();
	readonly #settingsStore = SettingsStore.get();

	step = $state<V1Step>('source');
	folder = $state<string | null>(null);
	isLocating = $state(false);
	isLoading = $state(false);
	data = $state.raw<V1Data | null>(null);
	includeOff = $state(true);
	transfer = $state<V1Transfer>('copy');
	phase = $state<V1Phase | null>(null);
	local = $state.raw<LocalProgress | null>(null);
	progress = $state.raw<InstallProgress | null>(null);
	error = $state<string | null>(null);
	summary = $state.raw<V1Summary | null>(null);

	readonly preview = $derived.by((): V1Preview | null => {
		const data = this.data;
		if (!data) return null;
		const taken = this.#profilesStore.list.map((profile) =>
			profile.name.toLowerCase()
		);
		const profiles = data.profiles.map((profile) => {
			const finalName = V1Import.freeName(profile.name, taken);
			taken.push(finalName.toLowerCase());
			return {
				name: profile.name,
				finalName,
				entries: profile.entries.length,
			};
		});
		const names = V1Import.unique([
			...data.metas.flatMap((meta) => meta.categories),
			...data.local_mods.flatMap((mod) => mod.categories),
		]);
		return {
			profiles,
			separators: data.profiles.reduce(
				(count, profile) =>
					count +
					profile.entries.filter((entry) => entry.separator !== null)
						.length,
				0
			),
			localMods: data.local_mods.length,
			localBytes: data.local_mods.reduce(
				(bytes, mod) => bytes + mod.size_bytes,
				0
			),
			customTitles: data.metas.filter((meta) => meta.title !== null)
				.length,
			tags: names.length,
			hasNexusKey:
				data.nexus_api_key !== null && !this.#nexusStore.isConnected,
		};
	});

	async locate(): Promise<void> {
		this.isLocating = true;
		try {
			this.folder = await V1Import.find();
		} finally {
			this.isLocating = false;
		}
	}

	async offer(): Promise<string | null> {
		const folder = await V1Import.find().catch(() => null);
		if (!folder) return null;
		await this.#settingsStore.current!.update({
			v1_import_offered_at: unixNow(),
		});
		return folder;
	}

	async pickFolder(): Promise<void> {
		const picked = await open({ directory: true });
		if (!picked) return;
		this.folder = picked;
		await this.load();
	}

	async load(): Promise<void> {
		if (!this.folder) return;
		this.isLoading = true;
		this.error = null;
		try {
			this.data = await invoke<V1Data>('read_v1_data', {
				folder: this.folder,
				app_id: this.#gamesStore.current!.app_id,
			});
			this.step = 'preview';
		} catch (error) {
			this.error = String(error);
		} finally {
			this.isLoading = false;
		}
	}

	async run(): Promise<void> {
		const data = this.data;
		if (!data) return;
		this.step = 'importing';
		this.error = null;
		try {
			const { folders, failed } = await this.installLocalMods(data);
			if (Object.keys(folders).length) {
				this.phase = 'scan';
				await this.#libraryScanStore.scan();
			}
			this.phase = 'database';
			this.summary = await this.write(data, folders, failed);
			this.step = 'summary';
		} catch (error) {
			this.error = String(error);
			this.step = 'preview';
		} finally {
			this.phase = null;
			this.local = null;
			this.progress = null;
		}
	}

	reset(): void {
		this.step = 'source';
		this.data = null;
		this.includeOff = true;
		this.transfer = 'copy';
		this.error = null;
		this.summary = null;
	}

	private async installLocalMods(
		data: V1Data
	): Promise<{ folders: Record<string, string>; failed: string[] }> {
		const folders: Record<string, string> = {};
		const failed: string[] = [];
		this.phase = 'mods';
		const total = data.local_mods.length;
		for (const [index, mod] of data.local_mods.entries()) {
			this.local = { index: index + 1, total, name: mod.title };
			if (this.transfer === 'move') {
				const moved = await invoke<string | null>('move_v1_mod', {
					app_id: this.#gamesStore.current!.app_id,
					folder: mod.folder,
					name: mod.title,
					entries: mod.entries,
				});
				if (moved) folders[mod.id] = moved;
				else failed.push(mod.title);
				continue;
			}
			const result = await invoke<InstallResult>('install_mod', {
				app_id: this.#gamesStore.current!.app_id,
				request: {
					source: this.folder,
					mods: [
						{
							name: mod.title,
							entries: mod.entries,
							size_bytes: mod.size_bytes,
							replace_folder: null,
						},
					],
				},
			});
			const [installed] = result.installed;
			if (installed) folders[mod.id] = installed;
			else failed.push(mod.title);
		}
		return { folders, failed };
	}

	private async write(
		data: V1Data,
		folders: Record<string, string>,
		failed: string[]
	): Promise<V1Summary> {
		const game = this.#gamesStore.current!;
		const mods = this.#libraryStore.list;
		const steamByRef = Object.fromEntries(
			mods
				.filter((mod) => mod.source === 'steam')
				.map((mod) => [mod.source_ref, mod])
		) as Record<string, Mod | undefined>;
		const localById: Record<string, Mod | undefined> = {};
		for (const [id, folder] of Object.entries(folders))
			localById[id] = mods.find((mod) => mod.folder === folder);
		const localTitles = Object.fromEntries(
			data.local_mods.map((mod) => [mod.id, mod])
		) as Record<string, V1LocalMod | undefined>;
		const modOf = (id: string): Mod | null =>
			(id in localTitles ? localById[id] : steamByRef[id]) ?? null;
		const notFound: V1NotFound[] = [];
		const missing = (entry: V1Entry) => {
			if (notFound.some((item) => item.id === entry.id)) return;
			notFound.push({
				id: entry.id,
				title: entry.title,
				kind: entry.id in localTitles ? 'manual' : 'steam',
			});
		};
		const summary: V1Summary = {
			profiles: 0,
			entries: 0,
			separators: 0,
			localMods: Object.keys(folders).length,
			customTitles: 0,
			tags: 0,
			nexus: 'skipped',
			notFound,
			failedMods: failed,
		};
		await Model.database.transaction(async (tx) => {
			const taken = this.#profilesStore.list.map((profile) =>
				profile.name.toLowerCase()
			);
			const last = await Profile.query()
				.where('game_id', game.app_id)
				.orderBy('position', 'desc')
				.first(tx);
			let position = last?.position ?? 0;
			for (const source of data.profiles) {
				const name = V1Import.freeName(source.name, taken);
				taken.push(name.toLowerCase());
				const profile = await Profile.create(
					{
						game_id: game.app_id,
						name,
						position: ++position,
						last_used_at: null,
					},
					tx
				);
				summary.profiles++;
				summary.entries += await this.writeEntries(
					profile,
					source.entries,
					modOf,
					missing,
					summary,
					tx
				);
			}
			summary.customTitles = await V1Import.writeTitles(
				data.metas,
				modOf,
				tx
			);
			summary.tags = await V1Import.writeTags(
				game.app_id,
				data,
				modOf,
				tx
			);
		});
		if (data.nexus_api_key && !this.#nexusStore.isConnected)
			summary.nexus = (await this.#nexusStore.adopt(data.nexus_api_key))
				? 'imported'
				: 'invalid';
		return summary;
	}

	private async writeEntries(
		profile: Profile,
		entries: readonly V1Entry[],
		modOf: (id: string) => Mod | null,
		missing: (entry: V1Entry) => void,
		summary: V1Summary,
		tx: Transaction
	): Promise<number> {
		const separators = await Separator.createMany(
			entries
				.filter((entry) => entry.separator !== null)
				.map((entry) => ({
					title: entry.title,
					background_color: V1Import.colorOf(entry.separator!),
					text_color: null,
				})),
			tx
		);
		summary.separators += separators.length;
		let separatorIndex = 0;
		const rows: EntryRow[] = [];
		for (const entry of entries) {
			if (entry.separator) {
				rows.push({
					profile_id: profile.id,
					enabled: true,
					collapsed: entry.separator.collapsed,
					mod_id: null,
					separator_id: separators[separatorIndex++].id,
					group_id: null,
				});
				continue;
			}
			const mod = modOf(entry.id);
			if (!mod) {
				missing(entry);
				continue;
			}
			if (!entry.enabled && !this.includeOff) continue;
			rows.push({
				profile_id: profile.id,
				enabled: entry.enabled,
				collapsed: false,
				mod_id: mod.id,
				separator_id: null,
				group_id: null,
			});
		}
		const keys = spreadKeys(rows.length);
		await ProfileEntry.createMany(
			rows.map((row, index) => ({ ...row, position: keys[index] })),
			tx
		);
		return rows.length;
	}

	private static find(): Promise<string | null> {
		return invoke<string | null>('find_v1_data');
	}

	private static async writeTitles(
		metas: readonly V1Meta[],
		modOf: (id: string) => Mod | null,
		tx: Transaction
	): Promise<number> {
		const changed: Mod[] = [];
		for (const meta of metas) {
			const mod = modOf(meta.id);
			const title = meta.title?.trim();
			if (!mod || !title || title === mod.title || mod.custom_title)
				continue;
			mod.draft().custom_title = title;
			changed.push(mod);
		}
		await Mod.updateMany(changed, tx);
		return changed.length;
	}

	private static async writeTags(
		gameId: number,
		data: V1Data,
		modOf: (id: string) => Mod | null,
		tx: Transaction
	): Promise<number> {
		const tagged = [
			...data.metas.map((meta) => ({
				id: meta.id,
				names: meta.categories,
			})),
			...data.local_mods.map((mod) => ({
				id: mod.id,
				names: mod.categories,
			})),
		].flatMap(({ id, names }) => {
			const mod = modOf(id);
			return mod && names.length ? [{ mod, names }] : [];
		});
		await LibraryScanStore.applyTags(gameId, tagged, tx);
		return V1Import.unique(tagged.flatMap(({ names }) => names)).length;
	}

	private static unique(names: readonly string[]): string[] {
		const seen: Record<string, true> = {};
		return names.filter((name) => {
			const key = name.toLowerCase();
			if (key in seen) return false;
			seen[key] = true;
			return true;
		});
	}

	private static colorOf(separator: V1Separator): Hex | null {
		const accent = separator.text_color?.trim().toLowerCase() ?? '';
		if (!isHex(accent) || PLAIN_COLORS.includes(accent)) return null;
		return accent;
	}

	private static freeName(name: string, taken: readonly string[]): string {
		const base = name.trim();
		if (!taken.includes(base.toLowerCase())) return base;
		let candidate = `${base} (v1)`;
		for (let number = 2; taken.includes(candidate.toLowerCase()); number++)
			candidate = `${base} (v1 ${number})`;
		return candidate;
	}
}
