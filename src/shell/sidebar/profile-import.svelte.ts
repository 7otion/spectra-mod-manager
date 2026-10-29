import type { Transaction } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { readText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';

import { isHex } from '@/lib/color';
import {
	Mod,
	Tag,
	type Profile,
	type Separator,
	type TagColor,
} from '@/lib/models';
import type {
	SharedGroup,
	SharedGroupEntry,
	SharedMod,
	SharedProfile,
	SharedSeparator,
} from '@/lib/shared-profile';
import {
	GamesStore,
	GroupsStore,
	LibraryStore,
	LoadOrderStore,
	ProfilesStore,
	TagsStore,
	WorkshopDownloadsStore,
	type PlannedEntry,
	type PlannedGroupEntry,
} from '@/lib/store';

export type ProfileImportStep = 'source' | 'preview' | 'importing' | 'summary';
export type GroupMode = 'recreate' | 'flatten';
export type SharedModStatus = 'inLibrary' | 'steam' | 'nexus' | 'local';
export type ProfileImportError = 'invalid' | 'newer';

export type SharedModRow = {
	shared: SharedMod;
	mod: Mod | null;
	status: SharedModStatus;
};

export type ProfileImportSummary = {
	name: string;
	mods: number;
	groups: number;
	subscribed: number;
	skipped: SharedModRow[];
};

const NEWER_ERROR = 'newer_shared_profile';

export class ProfileImport {
	readonly #gamesStore = GamesStore.get();
	readonly #groupsStore = GroupsStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #tagsStore = TagsStore.get();
	readonly #workshopDownloadsStore = WorkshopDownloadsStore.get();

	step = $state<ProfileImportStep>('source');
	shared = $state.raw<SharedProfile | null>(null);
	isLoading = $state(false);
	error = $state<ProfileImportError | null>(null);
	name = $state('');
	groupMode = $state<GroupMode>('recreate');
	isSubscribing = $state(true);
	isApplyingTitles = $state(false);
	isMakingActive = $state(true);
	summary = $state.raw<ProfileImportSummary | null>(null);

	readonly #modsByGameRef = $derived(
		Map.groupBy(
			this.#libraryStore.list.filter((mod) => mod.game_ref !== null),
			(mod) => mod.game_ref!.toLowerCase()
		)
	);
	readonly #modsByNexusId = $derived(
		Map.groupBy(
			this.#libraryStore.list.filter((mod) => mod.nexus_mod_id !== null),
			(mod) => mod.nexus_mod_id!
		)
	);

	readonly rows = $derived.by((): SharedModRow[] => {
		if (!this.shared) return [];
		const seen: Record<string, true> = {};
		return ProfileImport.modsOf(this.shared).flatMap((shared) => {
			const key = `${shared.source}:${shared.source_ref}`;
			if (seen[key]) return [];
			seen[key] = true;
			const mod = this.matchOf(shared);
			return [
				{
					shared,
					mod,
					status: mod
						? 'inLibrary'
						: ProfileImport.missingStatusOf(shared),
				},
			];
		});
	});
	readonly #rowsByStatus = $derived(
		Map.groupBy(this.rows, (row) => row.status)
	);
	readonly groupCount = $derived(
		this.shared?.entries.filter((entry) => entry.kind === 'group').length ??
			0
	);
	readonly separatorCount = $derived(
		this.shared
			? ProfileImport.entriesOf(this.shared).filter(
					(entry) => entry.kind === 'separator'
				).length
			: 0
	);
	readonly hasTitles = $derived(
		this.rows.some(
			(row) => row.shared.custom_title !== null || row.shared.tags.length
		)
	);
	readonly isOtherGame = $derived(
		this.shared !== null &&
			this.shared.game_id !== this.#gamesStore.current!.app_id
	);
	readonly gameTitle = $derived(
		this.shared
			? (this.#gamesStore.byAppId(this.shared.game_id)?.title ??
					String(this.shared.game_id))
			: ''
	);

	rowsWith(status: SharedModStatus): SharedModRow[] {
		return this.#rowsByStatus.get(status) ?? [];
	}

	pageUrlOf(shared: SharedMod): string | null {
		if (shared.page_url) return shared.page_url;
		return shared.source !== 'nexus' || shared.nexus_mod_id === null
			? null
			: this.#gamesStore.nexusPageUrl(shared.nexus_mod_id);
	}

	async pickFile(fileFilter: string): Promise<void> {
		const path = await open({
			filters: [{ name: fileFilter, extensions: ['json'] }],
		});
		if (path) await this.loadFile(path);
	}

	async loadFile(path: string): Promise<void> {
		await this.read(() =>
			invoke<SharedProfile>('read_shared_profile', { path })
		);
	}

	async paste(): Promise<void> {
		await this.read(async () =>
			invoke<SharedProfile>('parse_shared_profile', {
				text: await readText(),
			})
		);
	}

	async run(): Promise<void> {
		const shared = this.shared!;
		const subscribed = this.isSubscribing ? this.rowsWith('steam') : [];
		this.step = 'importing';
		try {
			if (subscribed.length)
				await this.#workshopDownloadsStore.subscribe(
					subscribed.map((row) => ({
						source_ref: row.shared.source_ref,
						title: row.shared.title,
					}))
				);
			await this.#libraryStore.settledList();
			let groups = 0;
			await this.#profilesStore.createWith(
				this.name,
				async (created, tx) => {
					groups = await this.writeEntries(shared, created, tx);
					if (this.isApplyingTitles) await this.applyTitles(tx);
				},
				this.isMakingActive
			);
			this.summary = {
				name: this.name.trim(),
				mods: this.rows.filter((row) => row.mod !== null).length,
				groups,
				subscribed: subscribed.length,
				skipped: this.rows.filter((row) => row.mod === null),
			};
			this.step = 'summary';
		} finally {
			if (this.step === 'importing') this.step = 'preview';
		}
	}

	reset(): void {
		this.step = 'source';
		this.shared = null;
		this.error = null;
		this.name = '';
		this.groupMode = 'recreate';
		this.isSubscribing = true;
		this.isApplyingTitles = false;
		this.isMakingActive = true;
		this.summary = null;
	}

	private async read(load: () => Promise<SharedProfile>): Promise<void> {
		this.isLoading = true;
		this.error = null;
		try {
			const shared = await load();
			this.shared = shared;
			this.name = this.freeProfileName(shared.name);
			this.step = 'preview';
		} catch (error) {
			this.error = String(error) === NEWER_ERROR ? 'newer' : 'invalid';
		} finally {
			this.isLoading = false;
		}
	}

	private async writeEntries(
		shared: SharedProfile,
		profile: Profile,
		tx: Transaction
	): Promise<number> {
		const planned: PlannedEntry[] = [];
		const placed: Record<number, true> = {};
		const groupNames: string[] = [];
		for (const entry of shared.entries) {
			if (entry.kind === 'group' && this.groupMode === 'recreate') {
				const link = await this.recreateGroup(entry, groupNames, tx);
				if (link) planned.push(link);
				continue;
			}
			const items = entry.kind === 'group' ? entry.entries : [entry];
			for (const item of items)
				planned.push(...this.plannedOf(item, placed));
		}
		await this.#loadOrderStore.replaceEntries(profile, planned, tx);
		return groupNames.length;
	}

	private plannedOf(
		item: SharedGroupEntry,
		placed: Record<number, true>
	): PlannedEntry[] {
		if (item.kind === 'separator')
			return [
				{
					entry: {
						enabled: true,
						collapsed: item.collapsed,
						mod_id: null,
						separator_id: null,
						group_id: null,
					},
					disabled: [],
					separator: ProfileImport.separatorOf(item),
				},
			];
		const mod = this.matchOf(item);
		if (!mod || placed[mod.id]) return [];
		placed[mod.id] = true;
		return [
			{
				entry: {
					enabled: item.enabled,
					collapsed: false,
					mod_id: mod.id,
					separator_id: null,
					group_id: null,
				},
				disabled: [],
				separator: null,
			},
		];
	}

	private async recreateGroup(
		group: SharedGroup,
		names: string[],
		tx: Transaction
	): Promise<PlannedEntry | null> {
		const planned: PlannedGroupEntry[] = [];
		const disabled: number[] = [];
		const members: Record<number, true> = {};
		for (const item of group.entries) {
			if (item.kind === 'separator') {
				planned.push({
					kind: 'separator',
					separator: ProfileImport.separatorOf(item),
					collapsed: item.collapsed,
				});
				continue;
			}
			const mod = this.matchOf(item);
			if (!mod || members[mod.id]) continue;
			members[mod.id] = true;
			planned.push({ kind: 'mod', mod });
			if (!item.enabled) disabled.push(mod.id);
		}
		if (!planned.some((item) => item.kind === 'mod')) return null;
		const name = this.freeGroupName(group.name, names);
		names.push(name);
		const created = await this.#groupsStore.createWithEntries(
			name,
			ProfileImport.colorOf(group.color),
			planned,
			tx
		);
		return {
			entry: {
				enabled: true,
				collapsed: group.collapsed,
				mod_id: null,
				separator_id: null,
				group_id: created.id,
			},
			disabled,
			separator: null,
		};
	}

	private async applyTitles(tx: Transaction): Promise<void> {
		const matched = this.rows.flatMap(({ shared, mod }) =>
			mod ? [{ shared, mod }] : []
		);
		const renamed = matched.flatMap(({ shared, mod }) => {
			const title = shared.custom_title?.trim();
			if (!title || title === mod.title || mod.custom_title) return [];
			mod.draft().custom_title = title;
			return [mod];
		});
		await Mod.updateMany(renamed, tx);
		await this.#tagsStore.applyTags(
			this.#gamesStore.current!.app_id,
			matched.map(({ shared, mod }) => ({ mod, names: shared.tags })),
			tx
		);
	}

	private matchOf(shared: SharedMod): Mod | null {
		const direct =
			shared.source === 'nexus' && shared.nexus_mod_id !== null
				? this.#modsByNexusId.get(shared.nexus_mod_id)?.[0]
				: this.#libraryStore.modBySource(
						shared.source,
						shared.source_ref
					);
		if (direct) return direct;
		if (shared.game_ref === null) return null;
		return (
			this.#modsByGameRef.get(shared.game_ref.toLowerCase())?.[0] ?? null
		);
	}

	private freeProfileName(name: string): string {
		const base = name.trim();
		let candidate = base;
		for (
			let number = 2;
			this.#profilesStore.isNameTaken(candidate);
			number++
		)
			candidate = `${base} (${number})`;
		return candidate;
	}

	private freeGroupName(name: string, taken: readonly string[]): string {
		const base = name.trim();
		const isTaken = (candidate: string) =>
			this.#groupsStore.isNameTaken(candidate) ||
			taken.some(
				(other) => other.toLowerCase() === candidate.toLowerCase()
			);
		let candidate = base;
		for (let number = 2; isTaken(candidate); number++)
			candidate = `${base} (${number})`;
		return candidate;
	}

	private static modsOf(shared: SharedProfile): SharedMod[] {
		return ProfileImport.entriesOf(shared).flatMap((entry) =>
			entry.kind === 'mod' ? [entry] : []
		);
	}

	private static entriesOf(shared: SharedProfile): SharedGroupEntry[] {
		return shared.entries.flatMap((entry) =>
			entry.kind === 'group' ? entry.entries : [entry]
		);
	}

	private static missingStatusOf(shared: SharedMod): SharedModStatus {
		switch (shared.source) {
			case 'steam':
				return 'steam';
			case 'nexus':
				return 'nexus';
			default:
				return 'local';
		}
	}

	private static separatorOf(
		separator: SharedSeparator
	): Pick<Separator, 'title' | 'background_color' | 'text_color'> {
		return {
			title: separator.title,
			background_color: ProfileImport.colorOf(separator.background_color),
			text_color: ProfileImport.colorOf(separator.text_color),
		};
	}

	private static colorOf(value: string | null): TagColor | null {
		if (value === null) return null;
		return Tag.isPreset(value) || isHex(value) ? value : null;
	}
}
