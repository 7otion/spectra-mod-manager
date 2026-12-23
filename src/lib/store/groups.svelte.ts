import { goto } from '$app/navigation';
import { keyAfter, keysBetween, rekeyed } from '@7otion-tauri/order';
import {
	ConnectionStore,
	Model,
	type Patch,
	type Transaction,
} from '@7otion-tauri/orm';

import {
	Group,
	GroupEntry,
	Separator,
	type Mod,
	type Profile,
	type TagColor,
} from '@/lib/models';
import { GamesStore, LibraryStore, ProfilesStore } from '@/lib/store';
import { copyName, isNameTaken } from '@/lib/utils';

export type GroupMod = {
	member: GroupEntry;
	mod: Mod;
};

export type GroupListModRow = {
	kind: 'mod';
	key: number;
	entry: GroupEntry;
	mod: Mod;
	number: number;
	section: GroupListSeparatorRow | null;
};

export type GroupListSeparatorRow = {
	kind: 'separator';
	key: number;
	entry: GroupEntry;
	separator: Separator;
	mods: GroupListModRow[];
};

export type GroupListRow = GroupListModRow | GroupListSeparatorRow;

export type PlannedGroupEntry =
	| { kind: 'mod'; mod: Mod }
	| {
			kind: 'separator';
			separator: Pick<
				Separator,
				'title' | 'background_color' | 'text_color'
			>;
			collapsed: boolean;
	  };

export class GroupsStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #groups = this.query(() =>
		Group.query()
			.where('game_id', this.#gamesStore.currentId)
			.orderBy('position')
	);
	readonly #entries = this.query(() =>
		GroupEntry.query()
			.whereIn(
				'group_id',
				this.#groups.rows.map((group) => group.id)
			)
			.orderBy('position')
	);
	readonly #separators = this.query(() =>
		Separator.query().whereIn(
			'id',
			this.#entries.rows.flatMap((entry) => entry.separator_id ?? [])
		)
	);
	#selectedId = $state<number | null>(null);

	isPicking = $state(false);
	isCreatingSeparator = $state(false);

	readonly list = $derived(this.#groups.rows);
	readonly isLoaded = $derived(this.#groups.loaded);
	readonly selected = $derived(
		this.list.find((group) => group.id === this.#selectedId) ??
			this.list[0] ??
			null
	);
	readonly #byId = $derived(this.#groups.collection.keyBy('id'));
	readonly #entriesByGroup = $derived(
		Map.groupBy(this.#entries.rows, (entry) => entry.group_id)
	);
	readonly #membersByKey = $derived(
		Map.groupBy(
			this.#entries.rows.filter((entry) => entry.mod_id !== null),
			(entry) => GroupsStore.memberKey(entry.group_id, entry.mod_id!)
		)
	);
	readonly #membersByModId = $derived(
		Map.groupBy(
			this.#entries.rows.filter((entry) => entry.mod_id !== null),
			(entry) => entry.mod_id!
		)
	);
	readonly #separatorsById = $derived(
		this.#separators.collection.keyBy('id')
	);
	readonly #rowsByGroup = $derived.by(() => {
		const rows: Record<number, GroupListRow[]> = {};
		for (const group of this.list) rows[group.id] = this.buildRows(group);
		return rows;
	});

	async settled(): Promise<void> {
		await this.#groups.settled();
		await this.#entries.settled();
	}

	byId(id: number): Group | null {
		return this.#byId.get(id) ?? null;
	}

	select(group: Group | null): void {
		this.#selectedId = group?.id ?? null;
	}

	open(group: Group): void {
		this.select(group);
		void goto('/groups');
	}

	entriesOf(group: Group): GroupEntry[] {
		return this.#entriesByGroup.get(group.id) ?? [];
	}

	membersOf(group: Group): GroupEntry[] {
		return this.entriesOf(group).filter((entry) => entry.mod_id !== null);
	}

	modsOf(group: Group): GroupMod[] {
		return this.membersOf(group).flatMap((member) => {
			const mod = this.#libraryStore.modById(member.mod_id!);
			return mod ? [{ member, mod }] : [];
		});
	}

	rowsOf(group: Group): GroupListRow[] {
		return this.#rowsByGroup[group.id] ?? [];
	}

	visibleRowsOf(group: Group): GroupListRow[] {
		return this.rowsOf(group).filter(
			(row) => row.kind === 'separator' || !row.section?.entry.collapsed
		);
	}

	rowByKey(group: Group, key: number): GroupListRow | null {
		return this.rowsOf(group).find((row) => row.key === key) ?? null;
	}

	unitOf(group: Group, key: number): readonly number[] | null {
		return this.rowByKey(group, key) ? [key] : null;
	}

	memberCount(group: Group): number {
		return this.membersOf(group).length;
	}

	groupsOf(mod: Mod): Group[] {
		return (this.#membersByModId.get(mod.id) ?? []).flatMap(
			(member) => this.byId(member.group_id) ?? []
		);
	}

	linkedProfiles(group: Group): Profile[] {
		const ids = this.#libraryStore
			.linksOf(group)
			.map((entry) => entry.profile_id);
		return this.#profilesStore.list.filter((profile) =>
			ids.includes(profile.id)
		);
	}

	unlinkedProfiles(group: Group): Profile[] {
		const linked = this.linkedProfiles(group);
		return this.#profilesStore.list.filter(
			(profile) => !linked.includes(profile)
		);
	}

	isMember(group: Group, mod: Mod): boolean {
		return this.#membersByKey.has(GroupsStore.memberKey(group.id, mod.id));
	}

	isNameTaken(name: string, except?: Group): boolean {
		return isNameTaken(this.list, (group) => group.name, name, except);
	}

	isSeparatorTitleTaken(
		group: Group,
		title: string,
		except?: Separator
	): boolean {
		const separators = this.rowsOf(group).flatMap((row) =>
			row.kind === 'separator' ? [row.separator] : []
		);
		return isNameTaken(
			separators,
			(separator) => separator.title,
			title,
			except
		);
	}

	async create(
		name: string,
		mods: readonly Mod[] = [],
		options: {
			color?: TagColor | null;
			steamCollectionId?: string | null;
		} = {}
	): Promise<Group> {
		const group = await Model.database.transaction(async (tx) => {
			const created = await this.insertGroup(name, options, tx);
			await GroupsStore.appendMembers(created, mods, [], null, tx);
			return created;
		});
		this.#selectedId = group.id;
		return group;
	}

	async createWithEntries(
		name: string,
		color: TagColor | null,
		planned: readonly PlannedGroupEntry[],
		tx: Transaction
	): Promise<Group> {
		const group = await this.insertGroup(name, { color }, tx);
		const separated = planned.flatMap((item) =>
			item.kind === 'separator' ? [item] : []
		);
		const separators = await Separator.createMany(
			separated.map((item) => Separator.copyOf(item.separator)),
			tx
		);
		const positions = keysBetween(null, null, planned.length);
		await GroupEntry.createMany(
			planned.map((item, index) =>
				item.kind === 'mod'
					? GroupsStore.entryOf(group, positions[index], {
							mod_id: item.mod.id,
						})
					: {
							...GroupsStore.entryOf(group, positions[index], {
								separator_id:
									separators[separated.indexOf(item)].id,
							}),
							collapsed: item.collapsed,
						}
			),
			tx
		);
		return group;
	}

	async rename(group: Group, name: string): Promise<void> {
		await group.update({ name: name.trim() });
	}

	async recolor(group: Group, color: TagColor | null): Promise<void> {
		await group.update({ color });
	}

	async duplicate(group: Group): Promise<void> {
		const name = copyName(group.name, (candidate) =>
			this.isNameTaken(candidate)
		);
		const entries = this.entriesOf(group);
		const copied = entries.flatMap((entry) => {
			if (entry.separator_id === null) return [];
			const separator = this.#separatorsById.get(entry.separator_id);
			return separator ? [{ entry, separator }] : [];
		});
		const copy = await Model.database.transaction(async (tx) => {
			const created = await this.insertGroup(
				name,
				{ color: group.color },
				tx
			);
			const separators = await Separator.createMany(
				copied.map(({ separator }) => Separator.copyOf(separator)),
				tx
			);
			await GroupEntry.createMany(
				[
					...entries.flatMap((entry) =>
						entry.mod_id === null
							? []
							: [
									GroupsStore.entryOf(
										created,
										entry.position,
										{
											mod_id: entry.mod_id,
										}
									),
								]
					),
					...copied.map(({ entry }, index) => ({
						...GroupsStore.entryOf(created, entry.position, {
							separator_id: separators[index].id,
						}),
						collapsed: entry.collapsed,
					})),
				],
				tx
			);
			return created;
		});
		this.#selectedId = copy.id;
	}

	async delete(group: Group): Promise<void> {
		await this.deleteMany([group]);
	}

	async deleteMany(groups: readonly Group[]): Promise<void> {
		await Group.deleteMany(groups);
		if (groups.some((group) => group.id === this.#selectedId))
			this.#selectedId = null;
	}

	async reorderGroups(ids: readonly number[]): Promise<void> {
		const ordered = ids.flatMap((id) => this.byId(id) ?? []);
		await Group.updateMany(rekeyed(ordered));
	}

	async addMods(group: Group, mods: readonly Mod[]): Promise<void> {
		await Model.database.transaction((tx) =>
			GroupsStore.appendMembers(
				group,
				mods,
				this.membersOf(group),
				this.entriesOf(group).at(-1)?.position ?? null,
				tx
			)
		);
	}

	async insertMods(
		group: Group,
		mods: readonly Mod[],
		index: number
	): Promise<void> {
		const added = mods.filter((mod) => !this.isMember(group, mod));
		if (!added.length) return;
		const [before, after] = this.neighboursAt(group, index);
		const keys = keysBetween(before, after, added.length);
		await GroupEntry.createMany(
			added.map((mod, offset) =>
				GroupsStore.entryOf(group, keys[offset], { mod_id: mod.id })
			)
		);
	}

	async removeMods(group: Group, mods: readonly Mod[]): Promise<void> {
		const byId = Map.groupBy(mods, (mod) => mod.id);
		await GroupEntry.deleteMany(
			this.membersOf(group).filter((member) => byId.has(member.mod_id!))
		);
	}

	async setMembership(
		group: Group,
		mods: readonly Mod[],
		isMember: boolean
	): Promise<void> {
		if (isMember) await this.addMods(group, mods);
		else await this.removeMods(group, mods);
	}

	async reorder(group: Group, keys: readonly number[]): Promise<void> {
		const byKey = Map.groupBy(this.rowsOf(group), (row) => row.key);
		const listed = Map.groupBy(keys, (key) => key);
		const ordered = keys.flatMap((key) => {
			const row = byKey.get(key)?.[0];
			if (!row) return [];
			if (row.kind === 'separator' && row.entry.collapsed)
				return [
					row.entry,
					...row.mods
						.filter((mod) => !listed.has(mod.key))
						.map((mod) => mod.entry),
				];
			return [row.entry];
		});
		await GroupEntry.updateMany(rekeyed(ordered));
	}

	async createSeparator(
		group: Group,
		title: string,
		color: TagColor
	): Promise<void> {
		const position = keyAfter(
			this.entriesOf(group).at(-1)?.position ?? null
		);
		await Model.database.transaction(async (tx) => {
			const separator = await Separator.createStyled(title, color, tx);
			await GroupEntry.create(
				GroupsStore.entryOf(group, position, {
					separator_id: separator.id,
				}),
				tx
			);
		});
	}

	async updateSeparator(
		separator: Separator,
		title: string,
		color: TagColor
	): Promise<void> {
		await separator.restyle(title, color);
	}

	async deleteSeparator(row: GroupListSeparatorRow): Promise<void> {
		await GroupEntry.deleteMany([row.entry]);
	}

	async setCollapsed(
		row: GroupListSeparatorRow,
		isCollapsed: boolean
	): Promise<void> {
		await row.entry.update({ collapsed: isCollapsed });
	}

	private buildRows(group: Group): GroupListRow[] {
		const rows: GroupListRow[] = [];
		let section: GroupListSeparatorRow | null = null;
		let number = 0;
		for (const entry of this.entriesOf(group)) {
			if (entry.separator_id !== null) {
				const separator = this.#separatorsById.get(entry.separator_id);
				if (!separator) continue;
				section = {
					kind: 'separator',
					key: -entry.id,
					entry,
					separator,
					mods: [],
				};
				rows.push(section);
				continue;
			}
			const mod = this.#libraryStore.modById(entry.mod_id!);
			if (!mod) continue;
			const row: GroupListModRow = {
				kind: 'mod',
				key: mod.id,
				entry,
				mod,
				number: ++number,
				section,
			};
			section?.mods.push(row);
			rows.push(row);
		}
		return rows;
	}

	private neighboursAt(
		group: Group,
		index: number
	): [string | null, string | null] {
		const visible = this.visibleRowsOf(group);
		const before = visible[index - 1] ?? null;
		const after = visible[index] ?? null;
		const lower =
			before?.kind === 'separator' && before.entry.collapsed
				? (before.mods.at(-1)?.entry.position ?? before.entry.position)
				: (before?.entry.position ?? null);
		return [lower, after?.entry.position ?? null];
	}

	private async insertGroup(
		name: string,
		options: { color?: TagColor | null; steamCollectionId?: string | null },
		tx: Transaction
	): Promise<Group> {
		const gameId = this.#gamesStore.current!.app_id;
		const last = await Group.query()
			.where('game_id', gameId)
			.orderBy('position', 'desc')
			.first(tx);
		return Group.create(
			{
				game_id: gameId,
				name: name.trim(),
				color: options.color ?? null,
				position: keyAfter(last?.position ?? null),
				steam_collection_id: options.steamCollectionId ?? null,
			},
			tx
		);
	}

	private static memberKey(groupId: number, modId: number): string {
		return `${groupId}:${modId}`;
	}

	private static entryOf(
		group: Group,
		position: string,
		target: { mod_id?: number; separator_id?: number }
	): Patch<GroupEntry> {
		return {
			group_id: group.id,
			position,
			collapsed: false,
			mod_id: target.mod_id ?? null,
			separator_id: target.separator_id ?? null,
		};
	}

	private static async appendMembers(
		group: Group,
		mods: readonly Mod[],
		existing: readonly GroupEntry[],
		lastPosition: string | null,
		tx: Transaction
	): Promise<void> {
		const present = Map.groupBy(existing, (member) => member.mod_id);
		const added = mods.filter((mod) => !present.has(mod.id));
		if (!added.length) return;
		const keys = keysBetween(lastPosition, null, added.length);
		await GroupEntry.createMany(
			added.map((mod, index) =>
				GroupsStore.entryOf(group, keys[index], { mod_id: mod.id })
			),
			tx
		);
	}
}
