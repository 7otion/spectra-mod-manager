import { goto } from '$app/navigation';
import { page } from '$app/state';
import { ConnectionStore } from '@7otion-tauri/orm';
import { tick } from 'svelte';
import { toast } from 'svelte-sonner';
import { SvelteSet } from 'svelte/reactivity';

import { t } from '@/lib/i18n';
import type {
	DependencyOrigin,
	Group,
	Mod,
	ModDependency,
	ModProblem,
	Profile,
} from '@/lib/models';
import {
	GamesStore,
	GroupsStore,
	LibraryStore,
	LoadOrderStore,
	ProfilesStore,
	WorkshopDownloadsStore,
	type ModRow,
} from '@/lib/store';

export const NOTICE_CATEGORIES = [
	'missing',
	'inactive',
	'broken',
	'order',
	'duplicate',
	'nexus',
	'steam',
] as const;
export type NoticeCategory = (typeof NOTICE_CATEGORIES)[number];

export const NOTICE_GROUPS = ['action', 'know'] as const;
export type NoticeGroup = (typeof NOTICE_GROUPS)[number];

export type NoticeScope = 'library' | 'profile';

export type NoticeCategoryRule = {
	group: NoticeGroup;
	scope: NoticeScope;
	isCounted: boolean;
};

export const NOTICE_CATEGORY_RULES: Record<NoticeCategory, NoticeCategoryRule> =
	{
		missing: { group: 'action', scope: 'library', isCounted: true },
		inactive: { group: 'action', scope: 'profile', isCounted: true },
		broken: { group: 'action', scope: 'library', isCounted: true },
		order: { group: 'action', scope: 'profile', isCounted: true },
		duplicate: { group: 'action', scope: 'profile', isCounted: true },
		nexus: { group: 'action', scope: 'library', isCounted: true },
		steam: { group: 'know', scope: 'library', isCounted: false },
	};

type NoticeBase = {
	key: string;
	mod: Mod;
};

export type MissingNotice = NoticeBase & {
	category: 'missing';
	requirement: ModDependency;
	dependants: readonly Mod[];
};

export type InactiveRequirement = {
	mod: Mod;
	slot: ModRow | null;
};

export type InactiveNotice = NoticeBase & {
	category: 'inactive';
	requirements: readonly InactiveRequirement[];
};

export type BrokenNotice = NoticeBase & {
	category: 'broken';
	problem: ModProblem;
};

export type OrderNotice = NoticeBase & {
	category: 'order';
	requirement: Mod;
	origin: DependencyOrigin;
	number: number;
	requirementNumber: number;
};

export type DuplicateSlot = {
	mod: Mod;
	number: number;
};

export type DuplicateNotice = NoticeBase & {
	category: 'duplicate';
	name: string;
	slots: readonly DuplicateSlot[];
};

export type SteamNotice = NoticeBase & {
	category: 'steam';
	updatedAt: Date;
};

export type NexusNotice = NoticeBase & {
	category: 'nexus';
	version: string | null;
	installedVersion: string | null;
};

export type Notice =
	| MissingNotice
	| InactiveNotice
	| BrokenNotice
	| OrderNotice
	| DuplicateNotice
	| SteamNotice
	| NexusNotice;

export type NoticesTab = 'all' | NoticeGroup;

export type NoticesScope =
	| { kind: 'library' }
	| { kind: 'group'; group: Group | null }
	| { kind: 'profile'; profile: Profile | null };

export type NoticesOpening = {
	category?: NoticeCategory;
	mod?: Mod;
};

export type LocateTarget = {
	locate(modId: number, color: string): Promise<boolean>;
	closeDetails(): void;
};

type PendingLocate = {
	modId: number;
	color: string;
	path: string;
};

const NO_NOTICES: readonly Notice[] = [];
const NO_FLAGS: NoticeCategory[] = [];

export class NoticesStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #profilesStore = ProfilesStore.get();
	readonly #groupsStore = GroupsStore.get();
	readonly #downloadsStore = WorkshopDownloadsStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();

	#filterModId = $state<number | null>(null);
	#detailsModId = $state<number | null>(null);
	#pageTable: LocateTarget | null = null;
	#pendingLocate: PendingLocate | null = null;

	isOpen = $state(false);
	tab = $state<NoticesTab>('all');
	search = $state('');
	readonly collapsed = new SvelteSet<NoticeCategory>();

	readonly #missing = $derived.by((): MissingNotice[] => {
		const byKey: Record<
			string,
			{ requirement: ModDependency; dependants: Mod[] }
		> = {};
		for (const mod of this.#libraryStore.list) {
			if (mod.isBroken) continue;
			for (const requirement of this.#libraryStore.missingRequirementsOf(
				mod
			)) {
				const known = (byKey[requirement.requirementKey] ??= {
					requirement,
					dependants: [],
				});
				if (
					known.requirement.required_title === null &&
					requirement.required_title !== null
				)
					known.requirement = requirement;
				if (!known.dependants.includes(mod)) known.dependants.push(mod);
			}
		}
		return Object.entries(byKey).map(([key, missing]) => ({
			key: `missing:${key}`,
			category: 'missing',
			mod: missing.dependants[0],
			requirement: missing.requirement,
			dependants: missing.dependants,
		}));
	});
	readonly #inactive = $derived.by((): InactiveNotice[] => {
		const slots = this.#loadOrderStore.slotsByModId;
		return this.#loadOrderStore.modRows.flatMap((slot) => {
			if (!slot.isEnabled || slots[slot.mod.id] !== slot) return [];
			const byModId: Record<number, InactiveRequirement> = {};
			for (const { dependency, mod } of this.#libraryStore.requirementsOf(
				slot.mod
			)) {
				if (
					!mod ||
					mod === slot.mod ||
					mod.isBroken ||
					dependency.optional ||
					dependency.isExternal
				)
					continue;
				const required = slots[mod.id] ?? null;
				if (required?.isEnabled) continue;
				byModId[mod.id] = { mod, slot: required };
			}
			const requirements = Object.values(byModId);
			if (!requirements.length) return [];
			return [
				{
					key: `inactive:${slot.mod.id}`,
					category: 'inactive',
					mod: slot.mod,
					requirements,
				},
			];
		});
	});
	readonly #broken = $derived.by((): BrokenNotice[] =>
		this.#libraryStore.list.flatMap((mod) =>
			mod.isBroken
				? [
						{
							key: `broken:${mod.id}`,
							category: 'broken',
							mod,
							problem: mod.problem ?? 'folder_removed',
						},
					]
				: []
		)
	);
	readonly #order = $derived.by((): OrderNotice[] => {
		const slots = this.#loadOrderStore.slotsByModId;
		return this.#loadOrderStore.modRows.flatMap((slot) => {
			if (slots[slot.mod.id] !== slot) return [];
			const byRequirement: Record<number, OrderNotice> = {};
			for (const { dependency, mod } of this.#libraryStore.requirementsOf(
				slot.mod
			)) {
				const required = mod ? slots[mod.id] : undefined;
				if (
					!required ||
					required.mod === slot.mod ||
					required.number < slot.number
				)
					continue;
				if (
					required.mod.id in byRequirement &&
					dependency.origin !== 'game'
				)
					continue;
				byRequirement[required.mod.id] = {
					key: `order:${slot.mod.id}:${required.mod.id}`,
					category: 'order',
					mod: slot.mod,
					requirement: required.mod,
					origin: dependency.origin,
					number: slot.number,
					requirementNumber: required.number,
				};
			}
			return Object.values(byRequirement);
		});
	});
	readonly #duplicate = $derived.by((): DuplicateNotice[] => {
		const slots = Object.values(this.#loadOrderStore.slotsByModId).filter(
			(slot) => slot.mod.game_ref !== null && !slot.mod.isMissing
		);
		const byName = Map.groupBy(slots, (slot) =>
			slot.mod.game_ref!.toLowerCase()
		);
		return [...byName.values()].flatMap((shared) => {
			if (shared.length < 2) return [];
			const sorted = shared.toSorted((a, b) => a.number - b.number);
			const [first] = sorted;
			return [
				{
					key: `duplicate:${first.mod.id}`,
					category: 'duplicate',
					mod: first.mod,
					name: first.mod.game_ref!,
					slots: sorted.map(({ mod, number }) => ({ mod, number })),
				},
			];
		});
	});
	readonly #nexus = $derived.by((): NexusNotice[] =>
		this.#libraryStore.list.flatMap((mod) =>
			mod.source === 'nexus' && mod.hasUnseenUpdate && !mod.isBroken
				? [
						{
							key: `nexus:${mod.id}`,
							category: 'nexus',
							mod,
							version: mod.remote_version,
							installedVersion: mod.version,
						},
					]
				: []
		)
	);
	readonly #steam = $derived.by((): SteamNotice[] =>
		this.#libraryStore.list.flatMap((mod) =>
			mod.source === 'steam' && mod.hasUnseenUpdate && !mod.isBroken
				? [
						{
							key: `steam:${mod.id}`,
							category: 'steam',
							mod,
							updatedAt: mod.remote_updated_at!,
						},
					]
				: []
		)
	);

	readonly #all = $derived<readonly Notice[]>([
		...this.#missing,
		...this.#inactive,
		...this.#broken,
		...this.#order,
		...this.#duplicate,
		...this.#nexus,
		...this.#steam,
	]);
	readonly scope = $derived.by((): NoticesScope => {
		const path = page.url.pathname;
		if (path.startsWith('/library')) return { kind: 'library' };
		if (path.startsWith('/groups'))
			return { kind: 'group', group: this.#groupsStore.selected };
		return { kind: 'profile', profile: this.#profilesStore.active };
	});
	readonly scopeKey = $derived.by((): string => {
		const scope = this.scope;
		switch (scope.kind) {
			case 'library':
				return 'library';
			case 'group':
				return `group:${scope.group?.id ?? 0}`;
			case 'profile':
				return `profile:${scope.profile?.id ?? 0}`;
		}
	});
	readonly categories = $derived<readonly NoticeCategory[]>(
		this.scope.kind === 'profile'
			? NOTICE_CATEGORIES
			: NOTICE_CATEGORIES.filter(
					(category) =>
						NOTICE_CATEGORY_RULES[category].scope === 'library'
				)
	);
	readonly list = $derived.by((): readonly Notice[] => {
		const scope = this.scope;
		const categories = this.categories;
		const inScope = this.#all.filter((notice) =>
			categories.includes(notice.category)
		);
		switch (scope.kind) {
			case 'library':
				return inScope;
			case 'group': {
				if (!scope.group) return [];
				const members = Map.groupBy(
					this.#groupsStore.modsOf(scope.group),
					({ mod }) => mod.id
				);
				return inScope.filter((notice) =>
					NoticesStore.modsOf(notice).some((mod) =>
						members.has(mod.id)
					)
				);
			}
			case 'profile': {
				if (!scope.profile) return [];
				const slots = this.#loadOrderStore.slotsByModId;
				return inScope.filter((notice) =>
					NoticesStore.modsOf(notice).some((mod) => mod.id in slots)
				);
			}
		}
	});
	readonly #byModId = $derived.by(() => {
		const byModId: Record<number, Notice[]> = {};
		for (const notice of this.list)
			for (const mod of NoticesStore.modsOf(notice))
				(byModId[mod.id] ??= []).push(notice);
		return byModId;
	});
	readonly counts = $derived(NoticesStore.countBy(this.list));
	readonly badgeCount = $derived(
		NOTICE_CATEGORIES.filter(
			(category) => NOTICE_CATEGORY_RULES[category].isCounted
		).reduce((sum, category) => sum + this.counts[category], 0)
	);
	readonly hasDot = $derived(this.badgeCount === 0 && this.list.length > 0);
	readonly filterMod = $derived(
		this.#filterModId === null
			? null
			: this.#libraryStore.modById(this.#filterModId)
	);
	readonly detailsMod = $derived(
		this.#detailsModId === null
			? null
			: this.#libraryStore.modById(this.#detailsModId)
	);
	readonly shown = $derived.by((): readonly Notice[] => {
		const filterMod = this.filterMod;
		const query = this.search.trim().toLowerCase();
		if (!filterMod && !query) return this.list;
		return this.list.filter(
			(notice) =>
				(!filterMod ||
					NoticesStore.modsOf(notice).includes(filterMod)) &&
				(!query || this.matches(notice, query))
		);
	});
	readonly missingRequirements = $derived(
		this.shown.flatMap((notice) =>
			notice.category === 'missing' ? [notice.requirement] : []
		)
	);
	readonly checkedAt = $derived(
		this.#gamesStore.current?.row?.scanned_at ?? null
	);

	noticesOf(mod: Mod): readonly Notice[] {
		return this.#byModId[mod.id] ?? NO_NOTICES;
	}

	flagsOf(mod: Mod): NoticeCategory[] {
		const notices = this.noticesOf(mod);
		if (!notices.length) return NO_FLAGS;
		return NOTICE_CATEGORIES.filter((category) =>
			notices.some((notice) => notice.category === category)
		);
	}

	open(opening: NoticesOpening = {}): void {
		this.#pageTable?.closeDetails();
		this.isOpen = true;
		this.#detailsModId = null;
		this.#filterModId = opening.mod?.id ?? null;
		this.collapsed.clear();
		if (opening.category)
			for (const category of NOTICE_CATEGORIES)
				if (category !== opening.category) this.collapsed.add(category);
		if (opening.mod) this.tab = 'all';
	}

	toggleCollapsed(category: NoticeCategory): void {
		if (this.collapsed.has(category)) this.collapsed.delete(category);
		else this.collapsed.add(category);
	}

	close(): void {
		this.isOpen = false;
		this.#filterModId = null;
		this.#detailsModId = null;
		this.search = '';
	}

	toggle(): void {
		if (this.isOpen) this.close();
		else this.open();
	}

	clearFilter(): void {
		this.#filterModId = null;
	}

	openDetails(mod: Mod): void {
		this.#detailsModId = mod.id;
	}

	closeDetails(): void {
		this.#detailsModId = null;
	}

	unregisterTable(table: LocateTarget): void {
		if (this.#pageTable === table) this.#pageTable = null;
	}

	registerTable(table: LocateTarget): void {
		this.#pageTable = table;
		const pending = this.#pendingLocate;
		if (!pending) return;
		this.#pendingLocate = null;
		if (page.url.pathname !== pending.path) return;
		void tick().then(() => table.locate(pending.modId, pending.color));
	}

	async locate(notice: Notice, color: string): Promise<void> {
		await this.locateMod(notice.mod.id, color, '/library');
	}

	async locateMod(modId: number, color: string, path: string): Promise<void> {
		if (await this.#pageTable?.locate(modId, color)) return;
		if (page.url.pathname === path) return;
		this.#pendingLocate = { modId, color, path };
		void goto(path);
	}

	isWorking(notice: MissingNotice): boolean {
		return this.#downloadsStore.pending.some(
			(item) => item.source_ref === notice.requirement.required_ref
		);
	}

	async moveAllToFix(): Promise<void> {
		for (let round = 0; round < 5; round++) {
			const pending = this.shown.filter(
				(notice): notice is OrderNotice => notice.category === 'order'
			);
			if (!pending.length) return;
			await this.#loadOrderStore.moveAllAfter(pending);
			await tick();
		}
	}

	async switchOnRequirements(
		notices: readonly InactiveNotice[]
	): Promise<void> {
		const off = Map.groupBy(
			notices.flatMap((notice) =>
				notice.requirements.flatMap(({ slot }) => (slot ? [slot] : []))
			),
			(slot) => slot.key
		);
		if (!off.size) return;
		await this.#loadOrderStore.setEnabled(
			[...off.values()].map(([slot]) => slot),
			true
		);
	}

	async addRequirements(notices: readonly InactiveNotice[]): Promise<void> {
		const added: Record<number, true> = {};
		for (const notice of notices) {
			const dependant = this.#loadOrderStore.slotsByModId[notice.mod.id];
			const mods = notice.requirements.flatMap(({ mod, slot }) =>
				slot || added[mod.id] ? [] : [mod]
			);
			if (!dependant || !mods.length) continue;
			for (const mod of mods) added[mod.id] = true;
			await this.#loadOrderStore.insertBefore(mods, dependant);
		}
	}

	async loadAll(): Promise<void> {
		const notices = this.shown.filter(
			(notice): notice is InactiveNotice => notice.category === 'inactive'
		);
		await this.switchOnRequirements(notices);
		await this.addRequirements(notices);
	}

	toSubscribe(requirements: readonly ModDependency[]): ModDependency[] {
		const pending = this.#downloadsStore.pending.map(
			(item) => item.source_ref
		);
		const refs: string[] = [];
		return requirements.filter((requirement) => {
			if (requirement.origin !== 'steam') return false;
			const ref = requirement.required_ref;
			if (refs.includes(ref) || pending.includes(ref)) return false;
			refs.push(ref);
			return true;
		});
	}

	async subscribe(requirements: readonly ModDependency[]): Promise<void> {
		const items = this.toSubscribe(requirements).map((requirement) => ({
			source_ref: requirement.required_ref,
			title: requirement.required_title ?? requirement.required_ref,
		}));
		if (items.length) await this.#downloadsStore.subscribe(items);
	}

	async markSeen(mod: Mod): Promise<void> {
		const seenAt = mod.seen_updated_at;
		await this.#libraryStore.markSeen([mod]);
		toast(t('notices.steam.seenToast', { title: mod.displayTitle }), {
			action: {
				label: t('common.undo'),
				onClick: () => void this.#libraryStore.restoreSeen(mod, seenAt),
			},
		});
	}

	async markAllSeen(): Promise<void> {
		await this.#libraryStore.markSeen(
			this.shown.flatMap((notice) =>
				notice.category === 'steam' ? [notice.mod] : []
			)
		);
	}

	static modsOf(notice: Notice): readonly Mod[] {
		switch (notice.category) {
			case 'missing':
				return notice.dependants;
			case 'duplicate':
				return notice.slots.map((slot) => slot.mod);
			default:
				return [notice.mod];
		}
	}

	private matches(notice: Notice, query: string): boolean {
		if (
			notice.category === 'missing' &&
			(
				notice.requirement.required_title ??
				notice.requirement.required_ref
			)
				.toLowerCase()
				.includes(query)
		)
			return true;
		return NoticesStore.modsOf(notice).some((mod) =>
			this.#libraryStore.searchTextOf(mod).includes(query)
		);
	}

	static categoriesIn(group: NoticeGroup): NoticeCategory[] {
		return NOTICE_CATEGORIES.filter(
			(category) => NOTICE_CATEGORY_RULES[category].group === group
		);
	}

	private static countBy(
		notices: readonly Notice[]
	): Record<NoticeCategory, number> {
		const counts = Object.fromEntries(
			NOTICE_CATEGORIES.map((category) => [category, 0])
		) as Record<NoticeCategory, number>;
		for (const notice of notices) counts[notice.category]++;
		return counts;
	}
}
