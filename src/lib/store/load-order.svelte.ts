import { keyAfter, keysBetween, rekeyed } from '@7otion-tauri/order';
import {
	ConnectionStore,
	Model,
	type Patch,
	type Transaction,
} from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { tick } from 'svelte';

import type { EnableBoxState } from '@/lib/mod-table/enable-box.svelte';

import {
	ProfileEntry,
	ProfileGroupDisabled,
	Separator,
	type Group,
	type GroupEntry,
	type Mod,
	type Profile,
	type TagColor,
} from '@/lib/models';
import { GroupsStore, LibraryStore, ProfilesStore } from '@/lib/store';
import { isNameTaken } from '@/lib/utils';

export type PlannedEntry = {
	entry: Patch<ProfileEntry>;
	disabled: number[];
	separator: Pick<
		Separator,
		'title' | 'background_color' | 'text_color'
	> | null;
};

type RowBase = {
	key: number;
	entry: ProfileEntry;
};

export type ModRow = RowBase & {
	kind: 'mod';
	mod: Mod;
	number: number;
	isEnabled: boolean;
	group: Group | null;
	member: GroupEntry | null;
	isLastMember: boolean;
};

export type SeparatorRow = RowBase & {
	kind: 'separator';
	separator: Separator;
	mods: ModRow[];
	enabledCount: number;
};

export type GroupSeparatorRow = RowBase & {
	kind: 'groupSeparator';
	group: Group;
	separator: Separator;
};

export type GroupRow = RowBase & {
	kind: 'group';
	group: Group;
	members: ModRow[];
	rows: (ModRow | GroupSeparatorRow)[];
	enabledCount: number;
};

export type LoadOrderRow = ModRow | SeparatorRow | GroupRow | GroupSeparatorRow;

export type ModMove = {
	mod: Mod;
	requirement: Mod;
};

export type MoveTarget = {
	kind: 'group' | 'block' | 'entry';
	group: Group | null;
	profile: Profile;
};

export type SortMove = {
	key: number;
	title: string;
	from: number;
	to: number;
	requiredBy: string | null;
	isSeparator: boolean;
};

export type SortPlan = {
	checked: number;
	moves: SortMove[];
	order: ProfileEntry[];
};

type SortItem = {
	id: string;
	name: string;
	requires: string[];
};

export type ScrollTarget = {
	scrollToKey(key: number): void;
	pulse(key: number): void;
	locate(modId: number, color: string): Promise<boolean>;
};

type EntryTarget = {
	mod_id?: number;
	separator_id?: number;
	group_id?: number;
};

type Unit = {
	entry: ProfileEntry;
	rows: LoadOrderRow[];
	section: SeparatorRow | null;
};

const MEMBER_KEY_SPAN = 1 << 26;

export class LoadOrderStore extends ConnectionStore {
	readonly #libraryStore = LibraryStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #groupsStore = GroupsStore.get();
	readonly #disabled = this.query(() =>
		ProfileGroupDisabled.query().whereIn(
			'profile_id',
			this.#profilesStore.list.map((profile) => profile.id)
		)
	);
	readonly #disabledKeys = $derived(
		Map.groupBy(
			this.#disabled.rows.filter(
				(row) => row.profile_id === this.#profilesStore.active?.id
			),
			(row) => LoadOrderStore.disabledKey(row.group_id, row.mod_id)
		)
	);

	isPicking = $state(false);
	isCreatingSeparator = $state(false);
	isSorting = $state(false);
	table: ScrollTarget | null = null;

	readonly profile = $derived(this.#profilesStore.active);
	readonly entries = $derived(
		this.profile ? this.#libraryStore.entriesOf(this.profile) : []
	);
	readonly #separatorIdList = $derived(
		ProfileEntry.separatorIds(this.entries)
			.toSorted((a, b) => a - b)
			.join(',')
	);
	readonly #separators = this.query(() =>
		Separator.query().whereIn(
			'id',
			this.#separatorIdList
				? this.#separatorIdList.split(',').map(Number)
				: []
		)
	);
	readonly #separatorsById = $derived(
		this.#separators.collection.keyBy('id')
	);
	readonly #units = $derived.by((): Unit[] => {
		const units: Unit[] = [];
		let section: SeparatorRow | null = null;
		let number = 0;
		for (const entry of this.entries) {
			if (entry.separator_id !== null) {
				const separator = this.#separatorsById.get(entry.separator_id);
				if (!separator) continue;
				section = {
					kind: 'separator',
					key: entry.id,
					entry,
					separator,
					mods: [],
					enabledCount: 0,
				};
				units.push({ entry, rows: [section], section: null });
			} else if (entry.mod_id !== null) {
				const mod = this.#libraryStore.modById(entry.mod_id);
				if (!mod) continue;
				const row: ModRow = {
					kind: 'mod',
					key: entry.id,
					entry,
					mod,
					number: ++number,
					isEnabled: entry.enabled,
					group: null,
					member: null,
					isLastMember: false,
				};
				LoadOrderStore.count(section, [row]);
				units.push({ entry, rows: [row], section });
			} else if (entry.group_id !== null) {
				const group = this.#groupsStore.byId(entry.group_id);
				if (!group) continue;
				const listRows = this.#groupsStore.rowsOf(group);
				const memberCount = listRows.filter(
					(listRow) => listRow.kind === 'mod'
				).length;
				const members: ModRow[] = [];
				const blockRows: (ModRow | GroupSeparatorRow)[] = [];
				for (const listRow of listRows) {
					if (listRow.kind === 'separator') {
						blockRows.push({
							kind: 'groupSeparator',
							key: LoadOrderStore.groupSeparatorKey(
								entry,
								listRow.entry.id
							),
							entry,
							group,
							separator: listRow.separator,
						});
						continue;
					}
					const { entry: member, mod } = listRow;
					const memberRow: ModRow = {
						kind: 'mod',
						key: LoadOrderStore.memberKey(entry, mod),
						entry,
						mod,
						number: ++number,
						isEnabled:
							entry.enabled &&
							!this.#disabledKeys.has(
								LoadOrderStore.disabledKey(group.id, mod.id)
							),
						group,
						member,
						isLastMember: members.length === memberCount - 1,
					};
					members.push(memberRow);
					blockRows.push(memberRow);
				}
				const row: GroupRow = {
					kind: 'group',
					key: entry.id,
					entry,
					group,
					members,
					rows: blockRows,
					enabledCount: 0,
				};
				LoadOrderStore.count(row, members);
				LoadOrderStore.count(section, members);
				units.push({
					entry,
					rows: entry.collapsed ? [row] : [row, ...blockRows],
					section,
				});
			}
		}
		return units;
	});

	readonly rows = $derived.by((): LoadOrderRow[] =>
		this.#units.flatMap((unit) =>
			unit.section?.entry.collapsed ? [] : unit.rows
		)
	);
	readonly modRows = $derived.by((): ModRow[] =>
		this.#units.flatMap((unit) => {
			const [head] = unit.rows;
			if (head.kind === 'mod') return [head];
			if (head.kind === 'group') return head.members;
			return [];
		})
	);
	readonly enableRows = $derived.by((): LoadOrderRow[] =>
		this.#units.flatMap((unit) => {
			const [head] = unit.rows;
			if (head.kind === 'mod') return [head];
			if (head.kind === 'group') return [head, ...head.members];
			return [];
		})
	);
	readonly #sectionsByEntryId = $derived(
		Object.fromEntries(
			this.#units.flatMap((unit) =>
				unit.section ? [[unit.entry.id, unit.section]] : []
			)
		) as Record<number, SeparatorRow | undefined>
	);
	readonly #rowsByKey = $derived(
		Map.groupBy(
			this.#units.flatMap((unit) =>
				unit.rows.flatMap((row): LoadOrderRow[] =>
					row.kind === 'group' ? [row, ...row.members] : [row]
				)
			),
			(row) => row.key
		)
	);
	readonly #hiddenBySection = $derived.by(() => {
		const hidden: Record<number, ProfileEntry[]> = {};
		for (const unit of this.#units)
			if (unit.section?.entry.collapsed)
				(hidden[unit.section.entry.id] ??= []).push(unit.entry);
		return hidden;
	});
	readonly slotsByModId = $derived.by(() => {
		const slots: Record<number, ModRow> = {};
		for (const row of this.modRows) {
			const known = slots[row.mod.id];
			if (!known || (!known.isEnabled && row.isEnabled))
				slots[row.mod.id] = row;
		}
		return slots;
	});
	readonly modIds = $derived(this.modRows.map((row) => row.mod.id));
	readonly enabledCount = $derived(
		this.modRows.filter((row) => row.isEnabled).length
	);
	readonly outline = $derived.by((): (SeparatorRow | GroupRow)[] =>
		this.#units.flatMap((unit) => {
			const [head] = unit.rows;
			return head.kind === 'separator' || head.kind === 'group'
				? [head]
				: [];
		})
	);
	readonly linkedGroupIds = $derived(ProfileEntry.groupIds(this.entries));
	readonly unlinkedGroups = $derived(
		this.#groupsStore.list.filter(
			(group) => !this.linkedGroupIds.includes(group.id)
		)
	);

	async settled(): Promise<void> {
		await this.#disabled.settled();
	}

	rowByKey(key: number): LoadOrderRow | null {
		return this.#rowsByKey.get(key)?.[0] ?? null;
	}

	unitOf(key: number): readonly number[] | null {
		const row = this.rowByKey(key);
		if (!row) return null;
		if (row.kind === 'mod') return row.member ? null : [key];
		if (row.kind === 'separator') return [key];
		if (row.kind === 'group')
			return row.entry.collapsed
				? [key]
				: [key, ...row.rows.map((blockRow) => blockRow.key)];
		return null;
	}

	isSeparatorTitleTaken(title: string, except?: Separator): boolean {
		const separators = this.outline.flatMap((row) =>
			row.kind === 'separator' ? [row.separator] : []
		);
		return isNameTaken(
			separators,
			(separator) => separator.title,
			title,
			except
		);
	}

	async reveal(key: number): Promise<boolean> {
		const row = this.rowByKey(key);
		if (!row) return false;
		const unit = this.#units.find((unit) => unit.entry === row.entry);
		if (!unit) return false;
		const bands: (SeparatorRow | GroupRow)[] = [];
		if (unit.section?.entry.collapsed) bands.push(unit.section);
		const [head] = unit.rows;
		if (head.kind === 'group' && head.entry.collapsed && row !== head)
			bands.push(head);
		for (const band of bands) await this.setCollapsed(band, false);
		return true;
	}

	async revealMod(modId: number): Promise<boolean> {
		const row = this.slotsByModId[modId];
		return row ? this.reveal(row.key) : false;
	}

	async scrollTo(row: SeparatorRow | GroupRow): Promise<void> {
		await this.reveal(row.key);
		if (row.entry.collapsed) await this.setCollapsed(row, false);
		await tick();
		this.table?.scrollToKey(row.key);
		this.table?.pulse(row.key);
	}

	async reorder(keys: readonly number[]): Promise<void> {
		const hidden = this.#hiddenBySection;
		const ordered = keys.flatMap((key) => {
			const row = this.rowByKey(key);
			if (!row || (row.kind === 'mod' && row.member)) return [];
			return [row.entry, ...(hidden[row.entry.id] ?? [])];
		});
		await this.rekey(ordered);
	}

	async planSort(): Promise<SortPlan> {
		const units = this.#units;
		const sortable = units.filter(
			(unit) => unit.rows[0].kind !== 'separator'
		);
		const separators = units.filter(
			(unit) => unit.rows[0].kind === 'separator'
		);
		const unitByModId: Record<number, Unit> = {};
		for (const unit of sortable)
			for (const row of LoadOrderStore.modsOf(unit))
				unitByModId[row.mod.id] = unit;
		const items: SortItem[] = sortable.map((unit) => {
			const mods = LoadOrderStore.modsOf(unit);
			const firstMod = mods[0]?.mod;
			const requires: string[] = [];
			for (const row of mods)
				for (const { mod } of this.#libraryStore.requirementsOf(
					row.mod
				)) {
					const target = mod ? unitByModId[mod.id] : undefined;
					if (!target || target === unit) continue;
					const id = String(target.entry.id);
					if (!requires.includes(id)) requires.push(id);
				}
			return {
				id: String(unit.entry.id),
				name: firstMod
					? (this.#libraryStore.gameFilesOf(firstMod)[0] ??
						firstMod.displayTitle)
					: '',
				requires,
			};
		});
		const ids = await invoke<string[]>('sort_load_order', {
			app_id: this.profile!.game_id,
			items,
		});
		const byId = Map.groupBy(sortable, (unit) => String(unit.entry.id));
		const sorted = [
			...ids.flatMap((id) => byId.get(id) ?? []),
			...separators,
		];
		const before = LoadOrderStore.firstNumbers(units);
		const after = LoadOrderStore.firstNumbers(sorted);
		const indexById: Record<string, number> = Object.fromEntries(
			units.map((unit, index) => [unit.entry.id, index])
		);
		const requirersById: Record<string, SortItem[]> = {};
		for (const item of items)
			for (const id of item.requires)
				(requirersById[id] ??= []).push(item);
		const moves: SortMove[] = [];
		units.forEach((unit, index) => {
			if (sorted[index] === unit) return;
			const id = String(unit.entry.id);
			const requiredBy = requirersById[id]?.find(
				(item) => item.id !== id && indexById[item.id] < index
			);
			moves.push({
				key: unit.entry.id,
				title: LoadOrderStore.titleOf(unit),
				from: before[unit.entry.id] ?? 0,
				to: after[unit.entry.id] ?? 0,
				requiredBy: requiredBy
					? LoadOrderStore.titleOf(byId.get(requiredBy.id)![0])
					: null,
				isSeparator: unit.rows[0].kind === 'separator',
			});
		});
		return {
			checked: units.length,
			moves,
			order: sorted.map((unit) => unit.entry),
		};
	}

	async applySort(plan: SortPlan): Promise<() => Promise<void>> {
		const previous = [...this.entries];
		await this.rekey(plan.order);
		return () => this.rekey(previous);
	}

	enableStateOf(row: LoadOrderRow): EnableBoxState | null {
		if (row.kind === 'mod') return row.isEnabled;
		if (row.kind === 'groupSeparator') return null;
		const total =
			row.kind === 'group' ? row.members.length : row.mods.length;
		if (!total) return null;
		if (row.enabledCount === 0) return false;
		return row.enabledCount === total ? true : 'mixed';
	}

	colorOf(row: LoadOrderRow): string | null {
		if (row.kind === 'separator') return row.separator.background_color;
		return (
			row.group?.color ??
			this.#sectionsByEntryId[row.entry.id]?.separator.background_color ??
			null
		);
	}

	async setEnabled(
		rows: readonly LoadOrderRow[],
		isEnabled: boolean
	): Promise<void> {
		const profile = this.profile!;
		const entries: Record<number, ProfileEntry> = {};
		const switchedOn: Record<string, ProfileGroupDisabled> = {};
		const switchedOff: Record<
			string,
			{ group_id: number; mod_id: number }
		> = {};
		const disabledKeys = this.#disabledKeys;
		const switchOn = (groupId: number, modId: number) => {
			const key = LoadOrderStore.disabledKey(groupId, modId);
			const known = disabledKeys.get(key)?.[0];
			if (known) switchedOn[key] = known;
		};
		const switchOff = (groupId: number, modId: number) => {
			switchedOff[LoadOrderStore.disabledKey(groupId, modId)] = {
				group_id: groupId,
				mod_id: modId,
			};
		};
		const setEntry = (entry: ProfileEntry, enabled: boolean) => {
			if (entry.enabled === enabled || entry.id in entries) return;
			entry.draft().enabled = enabled;
			entries[entry.id] = entry;
		};
		const askedByBlock: Record<number, ModRow[]> = {};
		const mods = Map.groupBy(
			rows.flatMap((row) => {
				if (row.kind === 'separator') return row.mods;
				if (row.kind === 'group') return row.members;
				return row.kind === 'mod' ? [row] : [];
			}),
			(row) => row.key
		);
		for (const [row] of mods.values()) {
			if (row.member) (askedByBlock[row.entry.id] ??= []).push(row);
			else setEntry(row.entry, isEnabled);
		}
		for (const asked of Object.values(askedByBlock)) {
			const { entry, group } = asked[0];
			const block = this.rowByKey(entry.id);
			const members = block?.kind === 'group' ? block.members : asked;
			const isWhole = asked.length === members.length;
			if (!isEnabled) {
				if (isWhole) setEntry(entry, false);
				else for (const row of asked) switchOff(group!.id, row.mod.id);
				continue;
			}
			for (const row of asked) switchOn(group!.id, row.mod.id);
			if (entry.enabled) continue;
			setEntry(entry, true);
			if (isWhole) continue;
			const askedIds = Map.groupBy(asked, (row) => row.mod.id);
			for (const member of members)
				if (!askedIds.has(member.mod.id))
					switchOff(group!.id, member.mod.id);
		}
		await Model.database.transaction(async (tx) => {
			await ProfileEntry.updateMany(Object.values(entries), tx);
			await ProfileGroupDisabled.deleteMany(
				Object.values(switchedOn),
				tx
			);
			await ProfileGroupDisabled.createManyOrIgnore(
				Object.values(switchedOff).map((item) => ({
					profile_id: profile.id,
					...item,
				})),
				{},
				tx
			);
		});
	}

	async remove(rows: readonly LoadOrderRow[]): Promise<void> {
		const entries = rows.flatMap((row) =>
			LoadOrderStore.isOwnEntry(row) ? [row.entry] : []
		);
		await ProfileEntry.deleteMany(entries);
	}

	canRemoveFromProfile(mod: Mod): boolean {
		return this.ownRowsOf(mod).length > 0;
	}

	async removeFromProfile(mod: Mod): Promise<void> {
		await this.remove(this.ownRowsOf(mod));
	}

	async setCollapsed(
		row: SeparatorRow | GroupRow,
		isCollapsed: boolean
	): Promise<void> {
		await row.entry.update({ collapsed: isCollapsed });
	}

	async setAllCollapsed(isCollapsed: boolean): Promise<void> {
		const entries = this.outline
			.filter((row) => row.entry.collapsed !== isCollapsed)
			.map((row) => row.entry);
		for (const entry of entries) entry.draft().collapsed = isCollapsed;
		await ProfileEntry.updateMany(entries);
	}

	async insertMods(
		mods: readonly Mod[],
		index: number
	): Promise<readonly number[]> {
		const present = this.slotsByModId;
		const added = mods.filter((mod) => !(mod.id in present));
		if (!added.length) return [];
		const [before, after] = this.neighboursAt(index);
		const keys = keysBetween(
			before?.position ?? null,
			after?.position ?? null,
			added.length
		);
		const created = await ProfileEntry.createMany(
			added.map((mod, offset) =>
				this.entryFor(keys[offset], { mod_id: mod.id }, true)
			)
		);
		return created.map((entry) => entry.id);
	}

	async insertBefore(mods: readonly Mod[], row: ModRow): Promise<void> {
		const present = this.slotsByModId;
		const added = mods.filter((mod) => !(mod.id in present));
		if (!added.length) return;
		const entries = this.entries;
		const at = entries.indexOf(row.entry);
		const keys = keysBetween(
			entries[at - 1]?.position ?? null,
			row.entry.position,
			added.length
		);
		await ProfileEntry.createMany(
			added.map((mod, offset) =>
				this.entryFor(keys[offset], { mod_id: mod.id }, true)
			)
		);
	}

	async appendMods(
		profileId: number,
		mods: readonly Mod[],
		tx?: Transaction
	): Promise<void> {
		if (!mods.length) return;
		const last = await ProfileEntry.query()
			.where('profile_id', profileId)
			.orderBy('position', 'desc')
			.first(tx);
		const keys = keysBetween(last?.position ?? null, null, mods.length);
		await ProfileEntry.createMany(
			mods.map((mod, offset) =>
				LoadOrderStore.entryOf(
					profileId,
					keys[offset],
					{ mod_id: mod.id },
					false
				)
			),
			tx
		);
	}

	async copyEntries(
		from: Profile,
		to: Profile,
		tx: Transaction
	): Promise<number> {
		const entries = await ProfileEntry.query()
			.where('profile_id', from.id)
			.toArray(tx);
		const separatorIds = ProfileEntry.separatorIds(entries);
		const separators = separatorIds.length
			? await Separator.query().whereIn('id', separatorIds).toArray(tx)
			: [];
		const copies = await Separator.createMany(
			separators.map((separator) => Separator.copyOf(separator)),
			tx
		);
		const originalIds = separators.map((separator) => separator.id);
		await ProfileEntry.createMany(
			entries.map((entry) => ({
				profile_id: to.id,
				position: entry.position,
				enabled: entry.enabled,
				collapsed: entry.collapsed,
				mod_id: entry.mod_id,
				separator_id:
					entry.separator_id === null
						? null
						: copies[originalIds.indexOf(entry.separator_id)].id,
				group_id: entry.group_id,
			})),
			tx
		);
		const disabled = await ProfileGroupDisabled.query()
			.where('profile_id', from.id)
			.toArray(tx);
		await ProfileGroupDisabled.createMany(
			disabled.map((row) => ({
				profile_id: to.id,
				group_id: row.group_id,
				mod_id: row.mod_id,
			})),
			tx
		);
		return (
			await ProfileEntry.query().where('profile_id', to.id).toArray(tx)
		).length;
	}

	async replaceEntries(
		profile: Profile,
		planned: readonly PlannedEntry[],
		tx: Transaction
	): Promise<void> {
		const old = await ProfileEntry.query()
			.where('profile_id', profile.id)
			.toArray(tx);
		await ProfileGroupDisabled.query()
			.where('profile_id', profile.id)
			.delete(tx);
		await ProfileEntry.deleteMany(old, tx);
		const separated = planned.filter((item) => item.separator !== null);
		const separators = await Separator.createMany(
			separated.map((item) => Separator.copyOf(item.separator!)),
			tx
		);
		for (const [index, item] of separated.entries())
			item.entry.separator_id = separators[index].id;
		const positions = keysBetween(null, null, planned.length);
		await ProfileEntry.createMany(
			planned.map((item, index) => ({
				...item.entry,
				profile_id: profile.id,
				position: positions[index],
			})),
			tx
		);
		await ProfileGroupDisabled.createMany(
			planned.flatMap((item) =>
				item.entry.group_id === null
					? []
					: item.disabled.map((modId) => ({
							profile_id: profile.id,
							group_id: item.entry.group_id!,
							mod_id: modId,
						}))
			),
			tx
		);
	}

	async setMembership(
		profile: Profile,
		mods: readonly Mod[],
		isMember: boolean
	): Promise<void> {
		if (isMember) {
			await this.appendMods(
				profile.id,
				mods.filter(
					(mod) => !this.#libraryStore.isInProfile(mod, profile)
				)
			);
			return;
		}
		const byId = Map.groupBy(mods, (mod) => mod.id);
		await ProfileEntry.deleteMany(
			this.#libraryStore
				.entriesOf(profile)
				.filter(
					(entry) => entry.mod_id !== null && byId.has(entry.mod_id)
				)
		);
	}

	async moveToSeparator(
		rows: readonly LoadOrderRow[],
		separator: SeparatorRow | null
	): Promise<void> {
		await this.moveUnits(rows, (rest) => {
			if (!separator) return 0;
			let at = rest.findIndex((row) => row.key === separator.key);
			if (at < 0) return rest.length;
			while (at + 1 < rest.length && rest[at + 1].kind !== 'separator')
				at++;
			return at + 1;
		});
	}

	async moveToPriority(
		rows: readonly LoadOrderRow[],
		number: number
	): Promise<void> {
		const hidden = this.#hiddenBySection;
		const moved = Map.groupBy(
			rows.flatMap((row) => [row.entry, ...(hidden[row.entry.id] ?? [])]),
			(entry) => entry.id
		);
		if (!moved.size) return;
		const units = this.#units;
		const rest = units.filter((unit) => !moved.has(unit.entry.id));
		let counted = 0;
		let at = rest.length;
		for (const [index, unit] of rest.entries()) {
			if (counted >= number - 1) {
				at = index;
				break;
			}
			counted += LoadOrderStore.modCountOf(unit);
		}
		const kept = rest.map((unit) => unit.entry);
		await this.rekey([
			...kept.slice(0, at),
			...units
				.filter((unit) => moved.has(unit.entry.id))
				.map((unit) => unit.entry),
			...kept.slice(at),
		]);
	}

	async linkGroup(group: Group, profile = this.profile!): Promise<void> {
		const last = this.#libraryStore.entriesOf(profile).at(-1);
		await ProfileEntry.create(
			LoadOrderStore.entryOf(
				profile.id,
				keyAfter(last?.position ?? null),
				{ group_id: group.id },
				true
			)
		);
	}

	async updateSeparator(
		separator: Separator,
		title: string,
		color: TagColor
	): Promise<void> {
		await separator.restyle(title, color);
	}

	async createSeparator(title: string, color: TagColor): Promise<void> {
		const position = keyAfter(this.entries.at(-1)?.position ?? null);
		await Model.database.transaction(async (tx) => {
			const separator = await Separator.createStyled(title, color, tx);
			await ProfileEntry.create(
				this.entryFor(position, { separator_id: separator.id }, true),
				tx
			);
		});
	}

	moveOf(mod: Mod, requirement: Mod): MoveTarget | null {
		const moved = this.slotsByModId[mod.id];
		const target = this.slotsByModId[requirement.id];
		if (!moved || !target) return null;
		const profile = this.profile!;
		if (moved.group && moved.group === target.group)
			return { kind: 'group', group: moved.group, profile };
		if (moved.group) return { kind: 'block', group: moved.group, profile };
		return { kind: 'entry', group: null, profile };
	}

	async moveAfter(mod: Mod, requirement: Mod): Promise<void> {
		await this.moveAllAfter([{ mod, requirement }]);
	}

	async moveAllAfter(moves: readonly ModMove[]): Promise<void> {
		const order = [...this.entries];
		const groups: Record<number, Group> = {};
		const groupKeys: Record<number, number[]> = {};
		for (const { mod, requirement } of moves) {
			const moved = this.slotsByModId[mod.id];
			const target = this.slotsByModId[requirement.id];
			if (moved.group && moved.group === target.group) {
				const group = moved.group;
				groups[group.id] = group;
				groupKeys[group.id] ??= this.#groupsStore
					.rowsOf(group)
					.map((row) => row.key);
				LoadOrderStore.placeAfter(
					groupKeys[group.id],
					moved.mod.id,
					target.mod.id
				);
				continue;
			}
			if (moved.entry === target.entry) continue;
			LoadOrderStore.placeAfter(order, moved.entry, target.entry);
		}
		await this.rekey(order);
		for (const group of Object.values(groups))
			await this.#groupsStore.reorder(group, groupKeys[group.id]);
	}

	private async moveUnits(
		rows: readonly LoadOrderRow[],
		indexIn: (rest: readonly LoadOrderRow[]) => number
	): Promise<void> {
		const moved = Map.groupBy(
			rows.flatMap((row) => {
				const head = LoadOrderStore.isOwnEntry(row)
					? row.key
					: row.entry.id;
				return this.unitOf(head) ?? [];
			}),
			(key) => key
		);
		const movedKeys = [...moved.keys()];
		if (!movedKeys.length) return;
		const rest = this.rows.filter((row) => !moved.has(row.key));
		const at = indexIn(rest);
		const keys = rest.map((row) => row.key);
		await this.reorder([
			...keys.slice(0, at),
			...movedKeys,
			...keys.slice(at),
		]);
	}

	private async rekey(ordered: readonly ProfileEntry[]): Promise<void> {
		await ProfileEntry.updateMany(rekeyed(ordered));
	}

	private ownRowsOf(mod: Mod): ModRow[] {
		return this.modRows.filter(
			(row) => row.mod.id === mod.id && row.member === null
		);
	}

	private static placeAfter<T>(list: T[], item: T, target: T): void {
		list.splice(list.indexOf(item), 1);
		list.splice(list.indexOf(target) + 1, 0, item);
	}

	private static modsOf(unit: Unit): ModRow[] {
		const [head] = unit.rows;
		if (head.kind === 'mod') return [head];
		if (head.kind === 'group') return head.members;
		return [];
	}

	private static titleOf(unit: Unit): string {
		const [head] = unit.rows;
		if (head.kind === 'mod') return head.mod.displayTitle;
		if (head.kind === 'group') return head.group.name;
		return head.separator.title;
	}

	private static firstNumbers(
		units: readonly Unit[]
	): Record<number, number> {
		const numbers: Record<number, number> = {};
		let counted = 0;
		for (const unit of units) {
			const mods = LoadOrderStore.modsOf(unit);
			if (mods.length) numbers[unit.entry.id] = counted + 1;
			counted += mods.length;
		}
		return numbers;
	}

	private entryFor(
		position: string,
		target: EntryTarget,
		isEnabled: boolean
	): Patch<ProfileEntry> {
		return LoadOrderStore.entryOf(
			this.profile!.id,
			position,
			target,
			isEnabled
		);
	}

	private neighboursAt(
		index: number
	): [ProfileEntry | null, ProfileEntry | null] {
		const rows = this.rows;
		const entries = this.entries;
		if (index >= rows.length) return [entries.at(-1) ?? null, null];
		const row = rows[index];
		const at = entries.indexOf(row.entry);
		if (row.kind === 'groupSeparator')
			return [row.entry, entries[at + 1] ?? null];
		if (row.kind === 'mod' && row.member) {
			const block = this.rowByKey(row.entry.id);
			const isFirst = block?.kind === 'group' && block.members[0] === row;
			if (!isFirst) return [row.entry, entries[at + 1] ?? null];
		}
		return [entries[at - 1] ?? null, row.entry];
	}

	private static modCountOf(unit: Unit): number {
		const [head] = unit.rows;
		if (head.kind === 'mod') return 1;
		return head.kind === 'group' ? head.members.length : 0;
	}

	private static count(
		band: SeparatorRow | GroupRow | null,
		rows: readonly ModRow[]
	): void {
		if (!band) return;
		if (band.kind === 'separator') band.mods.push(...rows);
		band.enabledCount += rows.filter((row) => row.isEnabled).length;
	}

	private static entryOf(
		profileId: number,
		position: string,
		target: EntryTarget,
		isEnabled: boolean
	): Patch<ProfileEntry> {
		return {
			profile_id: profileId,
			position,
			enabled: isEnabled,
			collapsed: false,
			mod_id: target.mod_id ?? null,
			separator_id: target.separator_id ?? null,
			group_id: target.group_id ?? null,
		};
	}

	private static isOwnEntry(row: LoadOrderRow): boolean {
		if (row.kind === 'mod') return row.member === null;
		return row.kind !== 'groupSeparator';
	}

	private static groupSeparatorKey(
		entry: ProfileEntry,
		itemId: number
	): number {
		return -(entry.id * MEMBER_KEY_SPAN + (MEMBER_KEY_SPAN >> 1) + itemId);
	}

	private static memberKey(entry: ProfileEntry, mod: Mod): number {
		return -(entry.id * MEMBER_KEY_SPAN + mod.id);
	}

	private static disabledKey(groupId: number, modId: number): string {
		return `${groupId}:${modId}`;
	}
}
