import { ConnectionStore } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { tick, untrack } from 'svelte';
import { toast } from 'svelte-sonner';

import { t } from '@/lib/i18n';
import type {
	ConflictResolution,
	ConflictResolutionKind,
	Mod,
} from '@/lib/models';
import {
	ConflictResolutionsStore,
	GamesStore,
	LibraryScanStore,
	LoadOrderStore,
	NoticesStore,
	type ResolutionItem,
} from '@/lib/store';

export type ConflictKind = ConflictResolutionKind;

export type ConflictStatus = 'live' | 'resolved' | 'changed';

export type ResolveScope = {
	rival?: Mod;
	isWon?: boolean;
	paths?: readonly string[];
	table?: string;
	keyHashes?: readonly string[];
};

export type Standing<R> = {
	mod_id: number;
	totals: ConflictTotals;
	loses: R[];
	beats: R[];
};

export type Rival = {
	mod_id: number;
	files: number;
	superseded: number;
	resolved: number;
};

export type SupersededBy = {
	mod_id: number;
	table: string;
	key: string;
	key_hash: string;
};

export type ConflictFile = {
	path: string;
	superseded_by: SupersededBy | null;
	status: ConflictStatus;
};

export type TablePair = {
	table: string;
	winner_fragment: string;
	loser_fragment: string;
	rows: number;
	changed: number;
	resolved: number;
};

export type RecordRival = {
	mod_id: number;
	rows: number;
	resolved: number;
};

export type RivalTables = {
	won: TablePair[];
	lost: TablePair[];
};

type ResolutionOutcome = {
	matched: number[];
	resolved: number[];
	unmatched: number[];
};

type ProfileConflicts = {
	files: Standing<Rival>[];
	records: Standing<RecordRival>[];
	resolutions: ResolutionOutcome;
	schema_stamp: number | null;
};

export type KeyCarrier = {
	mod_id: number;
	fragment: string;
	is_winner: boolean;
	is_identical: boolean;
};

export type KeyNode = {
	key: string;
	key_hash: string;
	is_winner: boolean;
	status: ConflictStatus;
	carriers: KeyCarrier[];
};

export type TableNode = {
	table: string;
	keys: KeyNode[];
};

export type RecordTree = {
	tables: TableNode[];
};

export type SearchableKey = KeyNode & { search: string };

export type SearchableTable = {
	table: string;
	keys: SearchableKey[];
};

export type SearchableTree = {
	tables: SearchableTable[];
};

export type RecordRow = {
	mod_id: number;
	fragment: string;
	cells: string[];
	agrees: boolean[];
	is_winner: boolean;
	is_same_as_winner: boolean;
};

export type MissingRow = {
	mod_id: number;
	fragment: string;
};

export type RecordRows = {
	columns: string[];
	key_columns: number[];
	uniform: boolean[];
	rows: RecordRow[];
	missing: MissingRow[];
};

export type ConflictTotals = {
	loses: number;
	beats: number;
	superseded: number;
	resolved: number;
};

type RivalOf = {
	files: Rival;
	records: RecordRival;
};

type Standings = {
	[K in ConflictKind]: readonly Standing<RivalOf[K]>[];
};

type StandingsByModId = {
	[K in ConflictKind]: Readonly<
		Record<number, Standing<RivalOf[K]> | undefined>
	>;
};

type ProfileMod = {
	mod_id: number;
	folder: string;
};

type Lookup<K extends PropertyKey> = Readonly<Partial<Record<K, true>>>;

const DEBOUNCE_MS = 150;
const NO_TOTALS: ConflictTotals = {
	loses: 0,
	beats: 0,
	superseded: 0,
	resolved: 0,
};

export const CONFLICT_HIGHLIGHT_COLOR = 'var(--st-warn)';

export class ConflictsStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #loadOrderStore = LoadOrderStore.get();
	readonly #noticesStore = NoticesStore.get();
	readonly #resolutionsStore = ConflictResolutionsStore.get();
	readonly #scanStore = LibraryScanStore.get();

	#standings = $state.raw<Standings>({ files: [], records: [] });
	#matched: Lookup<number> = {};
	#matchedScope: string | null = null;
	#resolvedIds: Lookup<number> = {};
	#trees = $state.raw<Readonly<Record<number, SearchableTree>>>({});
	#rows = $state.raw<Readonly<Record<string, RecordRows>>>({});
	#pairFiles = $state.raw<Readonly<Record<string, readonly ConflictFile[]>>>(
		{}
	);
	#rivalTables = $state.raw<Readonly<Record<string, RivalTables>>>({});
	#inFlight: Record<string, number> = {};
	#request = 0;

	opened = $state.raw<{ mod: Mod; kind: ConflictKind } | null>(null);
	isLoaded = $state(false);
	error = $state<string | null>(null);

	readonly #profileMods = $derived.by((): ProfileMod[] => {
		const slots = this.#loadOrderStore.slotsByModId;
		return this.#loadOrderStore.modRows.flatMap((row) => {
			const { mod } = row;
			if (mod.folder === null || mod.isMissing || slots[mod.id] !== row)
				return [];
			return [{ mod_id: mod.id, folder: mod.folder }];
		});
	});
	readonly #signature = $derived.by((): string | null => {
		const appId = this.#gamesStore.current?.app_id;
		const version = this.#scanStore.indexVersion;
		if (!appId || !version) return null;
		return [
			appId,
			this.#loadOrderStore.profile?.id ?? 0,
			version,
			...this.#profileMods.map((item) => `${item.mod_id}:${item.folder}`),
		].join('\n');
	});
	readonly #resolutions = $derived.by((): readonly ConflictResolution[] => {
		const ids = ConflictsStore.lookup(
			this.#profileMods.map((item) => item.mod_id)
		);
		return this.#resolutionsStore.list.filter(
			(row) => row.winner_mod_id in ids && row.loser_mod_id in ids
		);
	});
	readonly #resolutionsKey = $derived(
		this.#resolutions.map((row) => `${row.id}:${row.fingerprint}`).join(',')
	);
	readonly #byModId: StandingsByModId = $derived({
		files: ConflictsStore.byModId(this.#standings.files),
		records: ConflictsStore.byModId(this.#standings.records),
	});
	readonly #totals = $derived({
		files: ConflictsStore.totalsByModId(this.#standings.files),
		records: ConflictsStore.totalsByModId(this.#standings.records),
	});
	readonly #involved = $derived({
		files: this.#standings.files.filter(ConflictsStore.isLive).length,
		records: this.#standings.records.filter(ConflictsStore.isLive).length,
	});

	constructor() {
		super();
		$effect(() => {
			if (this.#signature === null) return;
			void this.#resolutionsKey;
			const timer = setTimeout(
				() => void untrack(() => this.refresh()),
				DEBOUNCE_MS
			);
			return () => clearTimeout(timer);
		});
	}

	involvedCount(kind: ConflictKind): number {
		return this.#involved[kind];
	}

	conflictsOf<K extends ConflictKind>(
		mod: Mod,
		kind: K
	): Standing<RivalOf[K]> | null {
		return this.#byModId[kind][mod.id] ?? null;
	}

	hasConflicts(mod: Mod, kind: ConflictKind): boolean {
		const standing = this.#byModId[kind][mod.id];
		return standing !== undefined && ConflictsStore.isLive(standing);
	}

	isListed(mod: Mod, kind: ConflictKind): boolean {
		return mod.id in this.#byModId[kind];
	}

	async setResolved(
		kind: ConflictKind,
		mod: Mod,
		isResolved: boolean,
		scope: ResolveScope = {}
	): Promise<void> {
		if (isResolved) await this.resolve(kind, mod, scope);
		else await this.unresolve(kind, mod, scope);
	}

	private async resolve(
		kind: ConflictKind,
		mod: Mod,
		scope: ResolveScope
	): Promise<void> {
		if (!mod.folder) return;
		const items = await invoke<ResolutionItem[]>('conflict_items', {
			app_id: this.#gamesStore.current!.app_id,
			mods: this.#profileMods,
			kind,
			folder: mod.folder,
			rival: scope.rival?.folder ?? null,
			filter: {
				paths: scope.paths ?? null,
				table: scope.table ?? null,
				key_hashes: scope.keyHashes ?? null,
				is_won: scope.isWon ?? null,
			},
		});
		if (!items.length) return;
		const undo = await this.#resolutionsStore.resolve(kind, items);
		toast(t('conflictsPage.resolvedToast'), {
			action: { label: t('common.undo'), onClick: () => void undo() },
		});
	}

	private async unresolve(
		kind: ConflictKind,
		mod: Mod,
		scope: ResolveScope
	): Promise<void> {
		const items = ConflictsStore.itemsOf(scope);
		await this.#resolutionsStore.unresolve(
			this.#resolutionsStore.list.flatMap((row) =>
				row.kind === kind &&
				row.id in this.#resolvedIds &&
				ConflictsStore.involves(row, mod.id, scope) &&
				ConflictsStore.inScope(row, scope.table, items)
					? [row.id]
					: []
			)
		);
	}

	totalsOf(mod: Mod, kind: ConflictKind): ConflictTotals {
		return this.#totals[kind][mod.id] ?? NO_TOTALS;
	}

	treeOf(mod: Mod): SearchableTree | null {
		return this.#trees[mod.id] ?? null;
	}

	async loadTree(mod: Mod): Promise<void> {
		if (mod.id in this.#trees || !mod.folder) return;
		const tree = await this.load<RecordTree>(
			`tree:${mod.id}`,
			'record_tree',
			{
				folder: mod.folder,
				resolutions: this.resolutionsOf('records', mod),
			}
		);
		if (tree)
			this.#trees = {
				...this.#trees,
				[mod.id]: ConflictsStore.searchable(tree),
			};
	}

	recordRows(table: string, keyHash: string): RecordRows | null {
		return this.#rows[ConflictsStore.rowKey(table, keyHash)] ?? null;
	}

	async loadRecordRows(table: string, keyHash: string): Promise<void> {
		const key = ConflictsStore.rowKey(table, keyHash);
		if (key in this.#rows) return;
		const rows = await this.load<RecordRows>(`rows:${key}`, 'record_rows', {
			table,
			key_hash: keyHash,
		});
		if (rows) this.#rows = { ...this.#rows, [key]: rows };
	}

	pairFiles(mod: Mod, rival: Mod): readonly ConflictFile[] | null {
		return this.#pairFiles[ConflictsStore.pairKey(mod, rival)] ?? null;
	}

	async loadPairFiles(mod: Mod, rival: Mod): Promise<void> {
		const key = ConflictsStore.pairKey(mod, rival);
		if (key in this.#pairFiles || !mod.folder || !rival.folder) return;
		const files = await this.load<ConflictFile[]>(
			`pair:${key}`,
			'conflict_files',
			{
				folder: mod.folder,
				rival: rival.folder,
				resolutions: this.resolutionsOf('files', mod, rival),
			}
		);
		if (files) this.#pairFiles = { ...this.#pairFiles, [key]: files };
	}

	rivalTables(mod: Mod, rival: Mod): RivalTables | null {
		return this.#rivalTables[ConflictsStore.orderedKey(mod, rival)] ?? null;
	}

	async loadRivalTables(mod: Mod, rival: Mod): Promise<void> {
		const key = ConflictsStore.orderedKey(mod, rival);
		if (key in this.#rivalTables || !mod.folder || !rival.folder) return;
		const tables = await this.load<RivalTables>(
			`tables:${key}`,
			'rival_tables',
			{
				folder: mod.folder,
				rival: rival.folder,
				resolutions: this.resolutionsOf('records', mod, rival),
			}
		);
		if (tables) this.#rivalTables = { ...this.#rivalTables, [key]: tables };
	}

	async locate(mod: Mod): Promise<void> {
		this.opened = null;
		await tick();
		await this.#noticesStore.locateMod(
			mod.id,
			CONFLICT_HIGHLIGHT_COLOR,
			'/load-order'
		);
	}

	private resolutionsOf(
		kind: ConflictKind,
		mod: Mod,
		rival?: Mod
	): ConflictResolution[] {
		return untrack(() => this.#resolutions).filter(
			(row) =>
				row.kind === kind &&
				ConflictsStore.involves(row, mod.id, { rival })
		);
	}

	private async refresh(): Promise<void> {
		const request = ++this.#request;
		const args = {
			app_id: this.#gamesStore.current!.app_id,
			mods: this.#profileMods,
			resolutions: this.#resolutions,
		};
		const profileId = this.#loadOrderStore.profile?.id ?? 0;
		try {
			const result = await invoke<ProfileConflicts>(
				'profile_conflicts',
				args
			);
			if (request !== this.#request) return;
			this.#standings = { files: result.files, records: result.records };
			this.#trees = {};
			this.#rows = {};
			this.#pairFiles = {};
			this.#rivalTables = {};
			this.isLoaded = true;
			await this.sweep(
				result.resolutions,
				`${args.app_id}:${profileId}:${result.schema_stamp ?? 0}`
			);
		} catch (error) {
			console.debug('Conflicts unavailable', error);
		}
	}

	private async sweep(
		outcome: ResolutionOutcome,
		scope: string
	): Promise<void> {
		const previous = this.#matchedScope === scope ? this.#matched : {};
		this.#matched = ConflictsStore.lookup(outcome.matched);
		this.#resolvedIds = ConflictsStore.lookup(outcome.resolved);
		this.#matchedScope = scope;
		await this.#resolutionsStore.unresolve(
			outcome.unmatched.filter((id) => id in previous)
		);
	}

	private async load<T>(
		key: string,
		command: string,
		args: Record<string, unknown>
	): Promise<T | null> {
		const request = this.#request;
		if (this.#inFlight[key] === request) return null;
		this.#inFlight[key] = request;
		const profile = untrack(() => ({
			app_id: this.#gamesStore.current!.app_id,
			mods: this.#profileMods,
		}));
		try {
			const result = await invoke<T>(command, { ...profile, ...args });
			if (request !== this.#request) return null;
			this.error = null;
			return result;
		} catch (error) {
			if (request === this.#request) this.error = String(error);
			return null;
		} finally {
			if (this.#inFlight[key] === request) delete this.#inFlight[key];
		}
	}

	private static lookup<K extends PropertyKey>(
		keys: readonly K[]
	): Lookup<K> {
		return Object.fromEntries(keys.map((key) => [key, true])) as Lookup<K>;
	}

	private static isLive({ totals }: Standing<unknown>): boolean {
		return totals.loses + totals.beats + totals.superseded > 0;
	}

	private static involves(
		row: ResolutionItem,
		modId: number,
		{ rival, isWon }: Pick<ResolveScope, 'rival' | 'isWon'>
	): boolean {
		const isWinner = row.winner_mod_id === modId;
		if (!isWinner && row.loser_mod_id !== modId) return false;
		const other = isWinner ? row.loser_mod_id : row.winner_mod_id;
		return (
			(rival === undefined || other === rival.id) &&
			(isWon === undefined || isWon === isWinner)
		);
	}

	private static itemsOf(scope: ResolveScope): Lookup<string> | null {
		if (scope.paths) return ConflictsStore.lookup(scope.paths);
		if (scope.keyHashes && scope.table !== undefined) {
			const { table } = scope;
			return ConflictsStore.lookup(
				scope.keyHashes.map((keyHash) =>
					ConflictsStore.rowKey(table, keyHash)
				)
			);
		}
		return null;
	}

	private static inScope(
		row: ConflictResolution,
		table: string | undefined,
		items: Lookup<string> | null
	): boolean {
		if (items) return row.item in items;
		if (table !== undefined)
			return row.item.startsWith(ConflictsStore.rowKey(table, ''));
		return true;
	}

	private static byModId<R>(
		standings: readonly Standing<R>[]
	): Record<number, Standing<R> | undefined> {
		return Object.fromEntries(
			standings.map((standing) => [standing.mod_id, standing])
		);
	}

	private static searchable(tree: RecordTree): SearchableTree {
		return {
			tables: tree.tables.map((table) => ({
				table: table.table,
				keys: table.keys.map((key) => ({
					...key,
					search: key.key.toLowerCase(),
				})),
			})),
		};
	}

	private static orderedKey(mod: Mod, rival: Mod): string {
		return `${mod.id}>${rival.id}`;
	}

	private static pairKey(mod: Mod, rival: Mod): string {
		return mod.id < rival.id
			? `${mod.id}:${rival.id}`
			: `${rival.id}:${mod.id}`;
	}

	private static rowKey(table: string, keyHash: string): string {
		return `${table}:${keyHash}`;
	}

	private static totalsByModId<R>(
		standings: readonly Standing<R>[]
	): Record<number, ConflictTotals | undefined> {
		return Object.fromEntries(
			standings.map((standing) => [standing.mod_id, standing.totals])
		);
	}
}
