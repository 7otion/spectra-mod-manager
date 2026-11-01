<script lang="ts" module>
	export type RecordSelection = {
		modId: number;
		table: string;
		key: string;
		keyHash: string;
	};

	export type FileSelection = {
		modId: number;
		rivalId: number;
		path: string | null;
	};
</script>

<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';

	import ResolveButton from '@/components/resolve-button.svelte';

	import {
		groupByFolder,
		isFileOn,
		relativePath,
	} from '@/lib/conflict-files';
	import {
		COUNT_SIDES,
		SIDE_TONE,
		resolvedCounts,
		type Side,
	} from '@/lib/conflict-sides';
	import { t } from '@/lib/i18n';
	import ModCover from '@/lib/mod-table/mod-cover.svelte';
	import type { Mod } from '@/lib/models';
	import {
		ConflictsStore,
		LibraryStore,
		LoadOrderStore,
		type ConflictFile,
		type ConflictKind,
		type SearchableKey,
		type SearchableTable,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	type Props = {
		tab: ConflictKind;
		filter: string;
		focusMod: Mod | null;
		selectedRecord: RecordSelection | null;
		selectedFile: FileSelection | null;
		onrecord: (selection: RecordSelection) => void;
		onfile: (selection: FileSelection) => void;
	};

	type RivalEntry = {
		mod: Mod;
		side: Side;
		files: number;
		superseded: number;
	};

	let {
		tab,
		filter,
		focusMod,
		selectedRecord,
		selectedFile,
		onrecord,
		onfile,
	}: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	const expanded = new SvelteSet<string>();

	let container = $state<HTMLDivElement | null>(null);

	export function collapseAll(): void {
		expanded.clear();
	}

	const query = $derived(filter.trim().toLowerCase());
	const focusModId = $derived(focusMod?.id ?? null);
	const activeModId = $derived(
		(tab === 'records' ? selectedRecord?.modId : selectedFile?.modId) ??
			focusModId
	);
	const rows = $derived(
		loadOrderStore.modRows.filter((row) => {
			if (loadOrderStore.slotsByModId[row.mod.id] !== row) return false;
			if (row.mod.folder === null || row.mod.isMissing) return false;
			if (!conflictsStore.isListed(row.mod, tab)) return false;
			if (!query) return true;
			return (
				row.mod.displayTitle.toLowerCase().includes(query) ||
				(tab === 'records' && treeMatches(row.mod))
			);
		})
	);

	$effect(() => {
		const modId = focusModId;
		if (modId === null) return;
		untrack(() => {
			expanded.add(modKey(modId));
			void tick().then(() =>
				container
					?.querySelector(`[data-mod="${modId}"]`)
					?.scrollIntoView({ block: 'center' })
			);
		});
	});

	$effect(() => {
		if (tab !== 'records') return;
		for (const { mod } of rows)
			if (expanded.has(modKey(mod.id)) && !conflictsStore.treeOf(mod))
				void conflictsStore.loadTree(mod);
	});

	$effect(() => {
		if (tab !== 'files') return;
		for (const { mod } of rows) {
			if (!expanded.has(modKey(mod.id))) continue;
			for (const entry of rivalsOf(mod))
				if (
					expanded.has(rivalKey(mod, entry)) &&
					!conflictsStore.pairFiles(mod, entry.mod)
				)
					void conflictsStore.loadPairFiles(mod, entry.mod);
		}
	});

	function treeMatches(mod: Mod): boolean {
		const tree = conflictsStore.treeOf(mod);
		return (
			tree?.tables.some(
				(table) =>
					table.table.includes(query) ||
					table.keys.some((key) => key.search.includes(query))
			) ?? false
		);
	}

	function modKey(modId: number): string {
		return `m:${modId}`;
	}

	function rivalKey(mod: Mod, entry: RivalEntry): string {
		return `${modKey(mod.id)}:r:${entry.side}:${entry.mod.id}`;
	}

	function toggle(key: string): void {
		if (expanded.has(key)) expanded.delete(key);
		else expanded.add(key);
	}

	function numberOf(mod: Mod): number | null {
		return loadOrderStore.slotsByModId[mod.id]?.number ?? null;
	}

	function tablesOf(mod: Mod, isResolved: boolean): SearchableTable[] {
		const isAll = !query || mod.displayTitle.toLowerCase().includes(query);
		return (conflictsStore.treeOf(mod)?.tables ?? []).flatMap((table) => {
			const keys = table.keys.filter(
				(key) =>
					(key.status === 'resolved') === isResolved &&
					(isAll ||
						table.table.includes(query) ||
						key.search.includes(query))
			);
			return keys.length ? [{ ...table, keys }] : [];
		});
	}

	function setFilesResolved(
		mod: Mod,
		entry: RivalEntry,
		paths?: readonly string[]
	): void {
		void conflictsStore.setResolved(
			'files',
			mod,
			entry.side !== 'resolved',
			{ rival: entry.mod, paths }
		);
	}

	function setKeysResolved(
		mod: Mod,
		isResolved: boolean,
		table: string,
		keys: readonly SearchableKey[]
	): void {
		void conflictsStore.setResolved('records', mod, !isResolved, {
			table,
			keyHashes: keys.map((key) => key.key_hash),
		});
	}

	function livePaths(files: readonly ConflictFile[]): string[] {
		return files.flatMap((file) => (file.superseded_by ? [] : [file.path]));
	}

	function tableTone(table: SearchableTable): string {
		const loses = table.keys.some((key) => !key.is_winner);
		const wins = table.keys.some((key) => key.is_winner);
		if (loses && wins) return 'text-status-warn';
		return loses ? SIDE_TONE.loses : SIDE_TONE.beats;
	}

	function keyTone(key: SearchableKey): string {
		return key.is_winner ? SIDE_TONE.beats : SIDE_TONE.loses;
	}

	function rivalsOf(mod: Mod): RivalEntry[] {
		const conflicts = conflictsStore.conflictsOf(mod, 'files');
		if (!conflicts) return [];
		const live = (['loses', 'beats'] as const).flatMap((side) =>
			conflicts[side].flatMap((rival) => {
				const rivalMod = libraryStore.modById(rival.mod_id);
				return rivalMod && (rival.files || rival.superseded)
					? [
							{
								mod: rivalMod,
								side,
								files: rival.files,
								superseded: rival.superseded,
							},
						]
					: [];
			})
		);
		const resolved = resolvedCounts(conflicts).flatMap(([modId, count]) => {
			const rivalMod = libraryStore.modById(modId);
			return rivalMod
				? [
						{
							mod: rivalMod,
							side: 'resolved' as const,
							files: count,
							superseded: 0,
						},
					]
				: [];
		});
		return [...live, ...resolved];
	}

	function filesOn(
		entry: RivalEntry,
		files: readonly ConflictFile[]
	): ConflictFile[] {
		return files.filter(
			(file) => (entry.side === 'resolved') === isFileOn('resolved', file)
		);
	}

	function isSelectedRecord(
		mod: Mod,
		key: SearchableKey,
		table: SearchableTable
	): boolean {
		return (
			selectedRecord?.modId === mod.id &&
			selectedRecord.table === table.table &&
			selectedRecord.keyHash === key.key_hash
		);
	}

	function isSelectedFile(
		mod: Mod,
		rival: Mod,
		path: string | null
	): boolean {
		return (
			selectedFile?.modId === mod.id &&
			selectedFile.rivalId === rival.id &&
			selectedFile.path === path
		);
	}
</script>

{#snippet chevron(isOpen: boolean)}
	{#if isOpen}
		<ChevronDownIcon class="size-3.5 shrink-0 text-muted-foreground" />
	{:else}
		<ChevronRightIcon class="size-3.5 shrink-0 text-muted-foreground" />
	{/if}
{/snippet}

{#snippet reading(inset: string)}
	<p
		class={cn(
			'py-1 text-xs',
			inset,
			conflictsStore.error
				? 'text-status-missing'
				: 'text-muted-foreground'
		)}
	>
		{conflictsStore.error ?? t('conflictsPage.reading')}
	</p>
{/snippet}

{#snippet resolveAction(isResolved: boolean, onclick: () => void)}
	<ResolveButton
		isCompact
		{isResolved}
		{onclick}
		class="opacity-0 group-focus-within/row:opacity-100 group-hover/row:opacity-100"
	/>
{/snippet}

{#snippet changedMark()}
	<span class="shrink-0 font-sans text-2xs text-status-warn">
		{t('conflictsPage.changed')}
	</span>
{/snippet}

{#snippet recordTables(
	mod: Mod,
	parentKey: string,
	tables: SearchableTable[],
	isResolved: boolean,
	tableInset: string,
	keyInset: string
)}
	{#each tables as table (table.table)}
		{@const tableKey = `${parentKey}:t:${table.table}`}
		{@const isTableOpen = expanded.has(tableKey)}
		<div class="group/row flex items-center gap-1 pr-2 hover:bg-fill-1">
			<button
				type="button"
				class={cn(
					'flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 text-left',
					tableInset
				)}
				onclick={() => toggle(tableKey)}
			>
				{@render chevron(isTableOpen)}
				<span
					class={cn(
						'min-w-0 flex-1 truncate font-mono text-sm',
						isResolved ? SIDE_TONE.resolved : tableTone(table)
					)}
				>
					{table.table}
				</span>
			</button>
			{@render resolveAction(isResolved, () =>
				setKeysResolved(mod, isResolved, table.table, table.keys)
			)}
			<span class="font-mono text-xs text-foreground-4">
				{table.keys.length}
			</span>
		</div>
		{#if isTableOpen}
			{#each table.keys as node (node.key_hash)}
				<div
					class={cn(
						'group/row flex items-center gap-1 pr-2 hover:bg-fill-1',
						isSelectedRecord(mod, node, table) && 'bg-fill-2'
					)}
				>
					<button
						type="button"
						class={cn(
							'flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 text-left',
							keyInset
						)}
						onclick={() =>
							onrecord({
								modId: mod.id,
								table: table.table,
								key: node.key,
								keyHash: node.key_hash,
							})}
					>
						<span
							class={cn(
								'min-w-0 flex-1 truncate font-mono text-sm',
								isResolved ? SIDE_TONE.resolved : keyTone(node)
							)}
						>
							{node.key}
						</span>
						{#if node.status === 'changed'}
							{@render changedMark()}
						{/if}
					</button>
					{@render resolveAction(isResolved, () =>
						setKeysResolved(mod, isResolved, table.table, [node])
					)}
					<span class="font-mono text-xs text-foreground-4">
						{node.carriers.length}
					</span>
				</div>
			{/each}
		{/if}
	{/each}
{/snippet}

<div
	bind:this={container}
	class="h-full overflow-y-auto rounded-lg bg-card pb-1 text-sm"
>
	<div
		class="sticky top-0 z-10 flex h-8 items-center gap-2 border-b border-l-2 border-l-transparent bg-card px-2 font-semibold text-muted-foreground uppercase"
	>
		<span class="w-7.5 shrink-0">{t('modTable.columns.number')}</span>
		<span class="min-w-0 flex-1">{t('modTable.columns.mod')}</span>
		<span>
			{t(
				tab === 'files'
					? 'modTable.columns.conflictsShort'
					: 'modTable.columns.recordsShort'
			)}
		</span>
	</div>
	{#each rows as row (row.mod.id)}
		{@const mod = row.mod}
		{@const key = modKey(mod.id)}
		{@const isOpen = expanded.has(key)}
		{@const number = numberOf(mod)}
		{@const totals = conflictsStore.totalsOf(mod, tab)}
		<button
			type="button"
			data-mod={mod.id}
			class={cn(
				'flex w-full cursor-pointer items-center gap-2 border-l-2 px-2 py-1 text-left hover:bg-fill-1',
				activeModId === mod.id
					? 'border-pink bg-pink-tint'
					: 'border-transparent'
			)}
			onclick={() => toggle(key)}
		>
			<span
				class="w-7.5 shrink-0 font-mono text-xs text-foreground-4 italic tabular-nums"
			>
				{number ?? ''}
			</span>
			<ModCover {mod} size="compact" />
			<span class="min-w-0 flex-1 truncate font-medium text-foreground">
				{mod.displayTitle}
			</span>
			<span class="flex gap-1 font-mono text-xs tabular-nums">
				{#each COUNT_SIDES as side (side)}
					{#if side !== 'superseded' && totals[side]}
						<span class={SIDE_TONE[side]}>{totals[side]}</span>
					{/if}
				{/each}
				{#if totals.resolved}
					<span class={SIDE_TONE.resolved}>{totals.resolved}</span>
				{/if}
			</span>
		</button>
		{#if isOpen}
			{#if tab === 'records'}
				{#if !conflictsStore.treeOf(mod)}
					{@render reading('pl-22.5')}
				{:else}
					{@const resolvedTables = tablesOf(mod, true)}
					{@const resolvedKey = `${key}:resolved`}
					{@const isResolvedOpen = expanded.has(resolvedKey)}
					{@render recordTables(
						mod,
						key,
						tablesOf(mod, false),
						false,
						'pl-17',
						'pl-22.5'
					)}
					{#if resolvedTables.length}
						<button
							type="button"
							class="flex w-full cursor-pointer items-center gap-2 py-0.5 pr-2 pl-17 text-left hover:bg-fill-1"
							onclick={() => toggle(resolvedKey)}
						>
							{@render chevron(isResolvedOpen)}
							<span
								class={cn(
									'min-w-0 flex-1 truncate text-sm',
									SIDE_TONE.resolved
								)}
							>
								{t('conflictsPage.resolved')}
							</span>
							<span class="font-mono text-xs text-foreground-4">
								{resolvedTables.reduce(
									(sum, table) => sum + table.keys.length,
									0
								)}
							</span>
						</button>
						{#if isResolvedOpen}
							{@render recordTables(
								mod,
								resolvedKey,
								resolvedTables,
								true,
								'pl-22.5',
								'pl-28'
							)}
						{/if}
					{/if}
				{/if}
			{:else}
				{#each rivalsOf(mod) as entry (`${entry.side}:${entry.mod.id}`)}
					{@const entryKey = rivalKey(mod, entry)}
					{@const isRivalOpen = expanded.has(entryKey)}
					{@const isResolved = entry.side === 'resolved'}
					{@const pairFiles = conflictsStore.pairFiles(
						mod,
						entry.mod
					)}
					<div
						class="group/row flex items-center gap-1 pr-2 hover:bg-fill-1"
					>
						<button
							type="button"
							class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 pl-17 text-left"
							onclick={() => toggle(entryKey)}
						>
							{@render chevron(isRivalOpen)}
							<ModCover mod={entry.mod} size="compact" />
							<span
								class={cn(
									'min-w-0 flex-1 truncate',
									SIDE_TONE[entry.side]
								)}
							>
								{entry.mod.displayTitle}
							</span>
							{#if isResolved}
								<span
									class={cn(
										'shrink-0 text-2xs',
										SIDE_TONE.resolved
									)}
								>
									{t('conflictsPage.resolved')}
								</span>
							{/if}
						</button>
						{#if entry.files}
							{@render resolveAction(isResolved, () =>
								setFilesResolved(mod, entry)
							)}
						{/if}
						<span class="flex gap-1 font-mono text-xs tabular-nums">
							{#if entry.files}
								<span class={SIDE_TONE[entry.side]}>
									{entry.files}
								</span>
							{/if}
							{#if entry.superseded}
								<span class={SIDE_TONE.superseded}>
									{entry.superseded}
								</span>
							{/if}
						</span>
					</div>
					{#if isRivalOpen}
						{#if !pairFiles}
							{@render reading('pl-28')}
						{:else}
							{#each groupByFolder(filesOn(entry, pairFiles)) as group (group.folder)}
								{@const folderKey = `${entryKey}:f:${group.folder}`}
								{@const isFolderOpen = expanded.has(folderKey)}
								{@const paths = livePaths(group.files)}
								<div
									class="group/row flex items-center gap-1 pr-2 hover:bg-fill-1"
								>
									<button
										type="button"
										class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 pl-22.5 text-left"
										onclick={() => toggle(folderKey)}
									>
										{@render chevron(isFolderOpen)}
										<span
											class="min-w-0 flex-1 truncate font-mono text-sm text-foreground-2"
										>
											{group.folder ||
												t(
													'loadOrder.conflicts.rootFolder'
												)}
										</span>
									</button>
									{#if paths.length}
										{@render resolveAction(isResolved, () =>
											setFilesResolved(mod, entry, paths)
										)}
									{/if}
									<span
										class="font-mono text-xs text-foreground-4"
									>
										{group.files.length}
									</span>
								</div>
								{#if isFolderOpen}
									{#each group.files as file (file.path)}
										<div
											class={cn(
												'group/row flex items-center gap-1 pr-2 hover:bg-fill-1',
												isSelectedFile(
													mod,
													entry.mod,
													file.path
												) && 'bg-fill-2'
											)}
										>
											<button
												type="button"
												class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 pl-28 text-left"
												onclick={() =>
													onfile({
														modId: mod.id,
														rivalId: entry.mod.id,
														path: file.path,
													})}
											>
												<span
													class={cn(
														'min-w-0 flex-1 truncate font-mono text-sm',
														file.superseded_by
															? SIDE_TONE.superseded
															: isResolved
																? SIDE_TONE.resolved
																: 'text-foreground-2'
													)}
												>
													{relativePath(
														group.folder,
														file.path
													)}
												</span>
												{#if file.status === 'changed'}
													{@render changedMark()}
												{/if}
											</button>
											{#if !file.superseded_by}
												{@render resolveAction(
													isResolved,
													() =>
														setFilesResolved(
															mod,
															entry,
															[file.path]
														)
												)}
											{/if}
										</div>
									{/each}
								{/if}
							{/each}
						{/if}
					{/if}
				{/each}
			{/if}
		{/if}
	{:else}
		<p class="px-3 py-2 text-sm text-muted-foreground">
			{t('conflictsPage.noMods')}
		</p>
	{/each}
</div>
