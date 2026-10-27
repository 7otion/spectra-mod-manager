import { goto } from '$app/navigation';
import { ConnectionStore, Model, type Transaction } from '@7otion-tauri/orm';

import {
	Group,
	GroupEntry,
	ProfileEntry,
	Separator,
	type Mod,
	type Profile,
	type TagColor,
} from '@/lib/models';
import { keyBetween, keysBetween, rekeyOrder } from '@/lib/position';
import { GamesStore, LibraryStore, ProfilesStore } from '@/lib/store';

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

export class GroupsStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #gameId = $derived(this.#gamesStore.current?.app_id ?? 0);
	readonly #groups = this.query(() =>
		Group.query().where('game_id', this.#gameId).orderBy('position')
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
	readonly #links = this.query(() =>
		ProfileEntry.query().whereIn(
			'group_id',
			this.#groups.rows.map((group) => group.id)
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
	readonly #entriesByGroup = $derived(
		Map.groupBy(this.#entries.rows, (entry) => entry.group_id)
	);
	readonly #separatorsById = $derived(
		Object.fromEntries(
			this.#separators.rows.map((separator) => [separator.id, separator])
		) as Record<number, Separator>
	);
	readonly #linksByGroup = $derived(
		Map.groupBy(
			this.#links.rows.filter((entry) => entry.group_id !== null),
			(entry) => entry.group_id!
		)
	);
	readonly #rowsByGroup = $derived.by(() => {
		const rows: Record<number, GroupListRow[]> = {};
		for (const group of this.list) rows[group.id] = this.buildRows(group);
		return rows;
	});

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

	separatorRowsOf(group: Group): GroupListSeparatorRow[] {
		return this.rowsOf(group).filter(
			(row): row is GroupListSeparatorRow => row.kind === 'separator'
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

	linkedProfiles(group: Group): Profile[] {
		const ids = (this.#linksByGroup.get(group.id) ?? []).map(
			(entry) => entry.profile_id
		);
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

	groupsOf(mod: Mod): Group[] {
		return this.list.filter((group) => this.isMember(group, mod));
	}

	isMember(group: Group, mod: Mod): boolean {
		return this.membersOf(group).some((member) => member.mod_id === mod.id);
	}

	isNameTaken(name: string, except?: Group): boolean {
		const wanted = name.trim().toLowerCase();
		return this.list.some(
			(group) => group !== except && group.name.toLowerCase() === wanted
		);
	}

	isSeparatorTitleTaken(
		group: Group,
		title: string,
		except?: Separator
	): boolean {
		const wanted = title.trim().toLowerCase();
		return this.separatorRowsOf(group).some(
			(row) =>
				row.separator !== except &&
				row.separator.title.toLowerCase() === wanted
		);
	}

	async create(
		name: string,
		mods: readonly Mod[] = [],
		options: {
			color?: string | null;
			steamCollectionId?: string | null;
		} = {}
	): Promise<Group> {
		const gameId = this.#gameId;
		const group = await Model.database.transaction(async (tx) => {
			const last = await Group.query()
				.where('game_id', gameId)
				.orderBy('position', 'desc')
				.first(tx);
			const created = await Group.create(
				{
					game_id: gameId,
					name: name.trim(),
					color: options.color ?? null,
					position: keyBetween(last?.position ?? null, null),
					steam_collection_id: options.steamCollectionId ?? null,
				},
				tx
			);
			await GroupsStore.appendMembers(created, mods, [], null, tx);
			return created;
		});
		this.#selectedId = group.id;
		return group;
	}

	async rename(group: Group, name: string): Promise<void> {
		await group.update({ name: name.trim() });
	}

	async recolor(group: Group, color: TagColor | null): Promise<void> {
		await group.update({ color });
	}

	async duplicate(group: Group): Promise<void> {
		let name = `${group.name} copy`;
		for (let number = 2; this.isNameTaken(name); number++)
			name = `${group.name} copy ${number}`;
		const mods = this.modsOf(group).map(({ mod }) => mod);
		await this.create(name, mods, {
			color: group.color,
		});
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
		const byId = Object.fromEntries(
			this.list.map((group) => [group.id, group])
		) as Record<number, Group | undefined>;
		const ordered = ids.flatMap((id) => byId[id] ?? []);
		const changes = rekeyOrder(
			ordered.map((group) => ({ id: group.id, key: group.position }))
		);
		const moved = ordered.filter((group) => changes.has(group.id));
		for (const group of moved)
			group.draft().position = changes.get(group.id)!;
		await Group.updateMany(moved);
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
		const present = this.membersOf(group).map((member) => member.mod_id);
		const added = mods.filter((mod) => !present.includes(mod.id));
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
		const ids = mods.map((mod) => mod.id);
		await GroupEntry.deleteMany(
			this.membersOf(group).filter((member) =>
				ids.includes(member.mod_id!)
			)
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
		const byKey = Object.fromEntries(
			this.rowsOf(group).map((row) => [row.key, row])
		) as Record<number, GroupListRow | undefined>;
		const ordered = keys.flatMap((key) => {
			const row = byKey[key];
			if (!row) return [];
			if (row.kind === 'separator' && row.entry.collapsed)
				return [row.entry, ...row.mods.map((mod) => mod.entry)];
			return [row.entry];
		});
		const changes = rekeyOrder(
			ordered.map((entry) => ({ id: entry.id, key: entry.position }))
		);
		const moved = ordered.filter((entry) => changes.has(entry.id));
		for (const entry of moved)
			entry.draft().position = changes.get(entry.id)!;
		await GroupEntry.updateMany(moved);
	}

	async createSeparator(
		group: Group,
		title: string,
		color: TagColor
	): Promise<void> {
		const position = keyBetween(
			this.entriesOf(group).at(-1)?.position ?? null,
			null
		);
		await Model.database.transaction(async (tx) => {
			const separator = await Separator.create(
				{
					title: title.trim(),
					background_color: color,
					text_color: null,
				},
				tx
			);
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
		await separator.update({
			title: title.trim(),
			background_color: color,
		});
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
				const separator = this.#separatorsById[entry.separator_id];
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

	private static entryOf(
		group: Group,
		position: string,
		target: { mod_id?: number; separator_id?: number }
	) {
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
		const present = existing.map((member) => member.mod_id);
		const added = mods.filter((mod) => !present.includes(mod.id));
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
