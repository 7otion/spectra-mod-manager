import { ConnectionStore } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';

import { cyclicEdges } from '@/lib/graph';
import { t } from '@/lib/i18n';
import {
	Group,
	GroupEntry,
	Mod,
	ModDependency,
	ModTag,
	ProfileEntry,
	Tag,
	type ModSource,
	type Profile,
} from '@/lib/models';
import { PositionOrder } from '@/lib/position-order.svelte';
import { workshopClientUrl } from '@/lib/steam-links';
import {
	GamesStore,
	LibraryScanStore,
	ProfilesStore,
	SettingsStore,
	TagsStore,
} from '@/lib/store';

export type RemovedMods = {
	unsubscribed: number[];
	trashed: string[];
	failures: string[];
};

export type ModPlacement = {
	profiles: { profile: Profile; isEnabled: boolean; number: number }[];
	groups: { group: Group; profiles: Profile[] }[];
	profileIds: number[];
};

export type Requirement = {
	dependency: ModDependency;
	mod: Mod | null;
};

export type ModDependencies = {
	requires: Requirement[];
	requiredBy: Mod[];
};

export type ProfileContents = {
	mods: number;
	enabledMods: number;
	groups: number;
	separators: number;
};

export type PlacedMod = {
	mod: Mod;
	number: number;
};

export type GameRule = {
	child: Mod;
	parent: Mod;
};

const NO_PLACEMENT: ModPlacement = { profiles: [], groups: [], profileIds: [] };
const NO_ENTRIES: readonly ProfileEntry[] = [];
const NO_REQUIREMENTS: readonly Requirement[] = [];

export class LibraryStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #tagsStore = TagsStore.get();
	readonly #scanStore = LibraryScanStore.get();
	readonly #settingsStore = SettingsStore.get();
	readonly #mods = this.query(() =>
		Mod.query().where('game_id', this.#gamesStore.currentId)
	);
	readonly #entries = this.query(() =>
		ProfileEntry.query().whereIn(
			'profile_id',
			this.#profilesStore.list.map((profile) => profile.id)
		)
	);
	readonly #groups = this.query(() =>
		Group.query().where('game_id', this.#gamesStore.currentId)
	);
	readonly #members = this.query(() =>
		GroupEntry.query()
			.whereIn(
				'group_id',
				this.#groups.rows.map((group) => group.id)
			)
			.whereNotNull('mod_id')
	);
	readonly #dependencies = this.query(() =>
		ModDependency.query().whereIn(
			'mod_id',
			this.#mods.rows.map((mod) => mod.id)
		)
	);
	readonly #modTags = this.query(() =>
		ModTag.query().whereIn(
			'tag_id',
			this.#tagsStore.list.map((tag) => tag.id)
		)
	);

	readonly list = $derived(this.#mods.rows);
	readonly #entriesByModId = $derived(
		Map.groupBy(
			this.#entries.rows.filter((entry) => entry.mod_id !== null),
			(entry) => entry.mod_id
		)
	);
	readonly #groupLinksByGroupId = $derived(
		Map.groupBy(
			this.#entries.rows.filter((entry) => entry.group_id !== null),
			(entry) => entry.group_id
		)
	);
	readonly #entriesByProfileId = $derived(
		this.#entries.collection.groupBy('profile_id')
	);
	readonly #ordersByProfileId = $derived(
		Object.fromEntries(
			this.#profilesStore.list.map(
				(profile): [number, PositionOrder<ProfileEntry>] => [
					profile.id,
					new PositionOrder(
						() =>
							this.#entriesByProfileId.get(profile.id) ??
							NO_ENTRIES
					),
				]
			)
		)
	);
	readonly #membersByGroupId = $derived(
		this.#members.collection.groupBy('group_id')
	);
	readonly #entryNumbers = $derived.by(() => {
		const numbers: Record<number, number> = {};
		for (const order of Object.values(this.#ordersByProfileId)) {
			let number = 0;
			for (const entry of order.sorted) {
				if (entry.mod_id !== null) numbers[entry.id] = ++number;
				else if (entry.group_id !== null)
					number +=
						this.#membersByGroupId.get(entry.group_id)?.length ?? 0;
			}
		}
		return numbers;
	});
	readonly #membersByModId = $derived(
		this.#members.collection.groupBy('mod_id')
	);
	readonly #modTagsByModId = $derived(
		this.#modTags.collection.groupBy('mod_id')
	);
	readonly #groupsById = $derived(this.#groups.collection.keyBy('id'));
	readonly #placements = $derived(
		Object.fromEntries(
			this.list.map((mod): [number, ModPlacement] => [
				mod.id,
				this.findPlacement(mod),
			])
		)
	);
	readonly #tagsByModId = $derived(
		Object.fromEntries(
			[...this.#modTagsByModId].map(
				([modId, modTags]): [number, Tag[]] => [
					modId,
					modTags.flatMap(
						(modTag) => this.#tagsStore.byId(modTag.tag_id) ?? []
					),
				]
			)
		)
	);
	readonly #dependenciesByModId = $derived(
		this.#dependencies.collection.groupBy('mod_id')
	);
	readonly #dependentsByKey = $derived(
		Map.groupBy(
			this.#dependencies.rows,
			(dependency) => dependency.requirementKey
		)
	);
	readonly #cyclicDependencyIds = $derived.by(() => {
		const edges = this.#dependencies.rows.flatMap((dependency) => {
			const target = this.requiredMod(dependency);
			return target ? [{ dependency, target: target.id }] : [];
		});
		return Map.groupBy(
			cyclicEdges(
				edges,
				(edge) => edge.dependency.mod_id,
				(edge) => edge.target
			),
			(edge) => edge.dependency.id
		);
	});
	readonly #modsByRequirementKey = $derived(
		Object.fromEntries(
			this.list.flatMap((mod) =>
				mod.requirementKeys.map((key): [string, Mod] => [key, mod])
			)
		)
	);
	readonly #requiresByModId = $derived.by(() => {
		const cyclic = this.#cyclicDependencyIds;
		return Map.groupBy(
			this.#dependencies.rows.flatMap((dependency): Requirement[] =>
				cyclic.has(dependency.id)
					? []
					: [{ dependency, mod: this.requiredMod(dependency) }]
			),
			(requirement) => requirement.dependency.mod_id
		);
	});
	readonly #modsBySource = $derived(
		Map.groupBy(this.list, (mod) =>
			LibraryStore.sourceKey(mod.source, mod.source_ref)
		)
	);
	readonly #modsById = $derived(this.#mods.collection.keyBy('id'));
	readonly #searchTexts = $derived(
		Object.fromEntries(
			this.list.map((mod): [number, string] => [
				mod.id,
				[
					mod.displayTitle,
					mod.author_name ?? '',
					...this.tagsOf(mod).map((tag) => tag.name),
				]
					.join(' ')
					.toLowerCase(),
			])
		)
	);
	readonly unusedCount = $derived(
		this.list.filter((mod) => this.isUnused(mod)).length
	);
	readonly hasUsedMods = $derived(this.unusedCount < this.list.length);
	readonly hasTaggedMods = $derived(this.#modTags.rows.length > 0);

	placementOf(mod: Mod): ModPlacement {
		return this.#placements[mod.id] ?? NO_PLACEMENT;
	}

	entriesOf(profile: Profile): readonly ProfileEntry[] {
		return this.#ordersByProfileId[profile.id]?.sorted ?? NO_ENTRIES;
	}

	contentsOf(profile: Profile): ProfileContents {
		const entries = this.#entriesByProfileId.get(profile.id) ?? NO_ENTRIES;
		const mods = entries.filter((entry) => entry.mod_id !== null);
		return {
			mods: mods.length,
			enabledMods: mods.filter((entry) => entry.enabled).length,
			groups: entries.filter((entry) => entry.group_id !== null).length,
			separators: entries.filter((entry) => entry.separator_id !== null)
				.length,
		};
	}

	isUnused(mod: Mod): boolean {
		const { profiles, groups } = this.placementOf(mod);
		return !profiles.length && !groups.length;
	}

	isInProfile(mod: Mod, profile: Profile | null): boolean {
		return (
			profile !== null &&
			this.placementOf(mod).profileIds.includes(profile.id)
		);
	}

	async remove(mods: readonly Mod[]): Promise<void> {
		const game = this.#gamesStore.current!;
		const missing = mods.filter((mod) => mod.isMissing);
		const present = mods.filter((mod) => !mod.isMissing);
		const steam = present.filter((mod) => mod.source === 'steam');
		const local = present.filter((mod) => mod.source !== 'steam');
		const removed = await invoke<RemovedMods>('remove_mods', {
			app_id: game.app_id,
			item_ids: steam.map((mod) => Number(mod.source_ref)),
			folders: local.flatMap((mod) => mod.folder ?? []),
		});
		const unsubscribed = steam.filter((mod) =>
			removed.unsubscribed.includes(Number(mod.source_ref))
		);
		const trashed = local.filter(
			(mod) => mod.folder !== null && removed.trashed.includes(mod.folder)
		);
		await Mod.deleteMany([...unsubscribed, ...trashed, ...missing]);
		if (removed.failures.length)
			throw new Error(
				t('library.remove.failed', {
					failures: removed.failures.join('; '),
				})
			);
	}

	async setTag(
		mods: readonly Mod[],
		tag: Tag,
		isTagged: boolean
	): Promise<void> {
		if (isTagged) {
			await ModTag.createMany(
				mods
					.filter((mod) => !this.tagsOf(mod).includes(tag))
					.map((mod) => ({ mod_id: mod.id, tag_id: tag.id }))
			);
			return;
		}
		const byId = Map.groupBy(mods, (mod) => mod.id);
		await ModTag.deleteMany(
			this.#modTags.rows.filter(
				(modTag) => modTag.tag_id === tag.id && byId.has(modTag.mod_id)
			)
		);
	}

	tagsOf(mod: Mod): Tag[] {
		return this.#tagsByModId[mod.id] ?? [];
	}

	tagCountsOf(mods: readonly Mod[]): Record<number, number> {
		const counts: Record<number, number> = {};
		for (const mod of mods)
			for (const tag of this.tagsOf(mod))
				counts[tag.id] = (counts[tag.id] ?? 0) + 1;
		return counts;
	}

	searchTextOf(mod: Mod): string {
		return this.#searchTexts[mod.id] ?? '';
	}

	modById(id: number): Mod | null {
		return this.#modsById.get(id) ?? null;
	}

	modBySource(source: ModSource, sourceRef: string): Mod | null {
		return (
			this.#modsBySource.get(
				LibraryStore.sourceKey(source, sourceRef)
			)?.[0] ?? null
		);
	}

	requirementsOf(mod: Mod): readonly Requirement[] {
		return this.#requiresByModId.get(mod.id) ?? NO_REQUIREMENTS;
	}

	dependenciesOf(mod: Mod): ModDependencies {
		const cyclic = this.#cyclicDependencyIds;
		const requires = [...this.requirementsOf(mod)];
		const requiredBy = mod.requirementKeys
			.flatMap((key) =>
				(this.#dependentsByKey.get(key) ?? []).flatMap((dependency) =>
					cyclic.has(dependency.id)
						? []
						: (this.#modsById.get(dependency.mod_id) ?? [])
				)
			)
			.filter((other, index, all) => all.indexOf(other) === index);
		return { requires, requiredBy };
	}

	gameRuleBetween(a: PlacedMod, b: PlacedMod): GameRule | null {
		const pairs: [PlacedMod, PlacedMod][] = [
			[a, b],
			[b, a],
		];
		for (const [child, parent] of pairs)
			if (
				parent.number > child.number &&
				this.requirementsOf(child.mod).some(
					(requirement) =>
						requirement.dependency.origin === 'game' &&
						requirement.mod === parent.mod
				)
			)
				return { child: child.mod, parent: parent.mod };
		return null;
	}

	requiredMod(dependency: ModDependency): Mod | null {
		return this.#modsByRequirementKey[dependency.requirementKey] ?? null;
	}

	missingRequirementsOf(mod: Mod): ModDependency[] {
		return (this.#dependenciesByModId.get(mod.id) ?? []).filter(
			(dependency) =>
				!dependency.isExternal && this.requiredMod(dependency) === null
		);
	}

	async setCustomTitle(mod: Mod, title: string | null): Promise<void> {
		const custom = title?.trim();
		await mod.update({
			custom_title: custom && custom !== mod.title ? custom : null,
		});
	}

	async setCover(mod: Mod, source: string): Promise<void> {
		const cover = await invoke<string>('set_cover_image', {
			mod_id: mod.id,
			source,
		});
		await mod.update({ custom_preview_file: cover });
		await this.#scanStore.requestThumbnails(mod.game_id);
	}

	async markSeen(mods: readonly Mod[]): Promise<void> {
		for (const mod of mods)
			mod.draft().seen_updated_at = mod.remote_updated_at;
		await Mod.updateMany(mods);
	}

	async restoreSeen(mod: Mod, seenAt: Date | null): Promise<void> {
		await mod.update({ seen_updated_at: seenAt });
	}

	hasSteamMod(itemRef: string): boolean {
		return (
			ModDependency.requirementKeyOf('steam', itemRef) in
			this.#modsByRequirementKey
		);
	}

	async openInSteam(mod: Mod): Promise<void> {
		await this.openWorkshopItem(mod.source_ref);
	}

	async openWorkshopItem(itemRef: string): Promise<void> {
		await openUrl(workshopClientUrl(itemRef));
	}

	async openFolder(mod: Mod): Promise<void> {
		await invoke('open_mod_folder', { folder: mod.folder });
	}

	canOpenInRpfm(mod: Mod): boolean {
		return (
			this.#settingsStore.hasRpfm &&
			mod.folder !== null &&
			mod.game_ref !== null &&
			!mod.isMissing
		);
	}

	async openInRpfm(mod: Mod): Promise<void> {
		await invoke('open_in_rpfm', {
			pack: `${mod.folder}\\${mod.game_ref}`,
		});
	}

	private findPlacement(mod: Mod): ModPlacement {
		const active = this.#profilesStore.active;
		const profiles = (this.#entriesByModId.get(mod.id) ?? [])
			.flatMap((entry) => {
				const profile = this.#profilesStore.byId(entry.profile_id);
				return profile
					? [
							{
								profile,
								isEnabled: entry.enabled,
								number: this.#entryNumbers[entry.id] ?? 0,
							},
						]
					: [];
			})
			.sort(
				(a, b) =>
					Number(b.profile === active) - Number(a.profile === active)
			);
		const groups = (this.#membersByModId.get(mod.id) ?? []).flatMap(
			(member) => {
				const links =
					this.#groupLinksByGroupId.get(member.group_id) ?? [];
				const group = this.#groupsById.get(member.group_id);
				if (!group || !links.length) return [];
				return [
					{
						group,
						profiles: links.flatMap(
							(link) =>
								this.#profilesStore.byId(link.profile_id) ?? []
						),
					},
				];
			}
		);
		const profileIds = [
			...profiles.map(({ profile }) => profile.id),
			...groups.flatMap(({ profiles }) =>
				profiles.map((profile) => profile.id)
			),
		];
		return { profiles, groups, profileIds };
	}

	private static sourceKey(source: ModSource, sourceRef: string): string {
		return `${source}:${sourceRef}`;
	}
}
