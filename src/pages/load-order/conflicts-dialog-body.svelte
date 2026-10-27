<script lang="ts">
	import { untrack } from 'svelte';
	import { slide } from 'svelte/transition';
	import ArrowDownToLineIcon from '@lucide/svelte/icons/arrow-down-to-line';
	import ArrowUpToLineIcon from '@lucide/svelte/icons/arrow-up-to-line';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import LocateIcon from '@lucide/svelte/icons/locate';
	import SearchIcon from '@lucide/svelte/icons/search';

	import { Button } from '@/components/ui/button';
	import * as InputGroup from '@/components/ui/input-group';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import ModCover from '@/lib/mod-table/mod-cover.svelte';
	import type { Mod } from '@/lib/models';
	import {
		ConflictsStore,
		LibraryStore,
		LoadOrderStore,
		type ModConflicts,
		type Rival,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	type Side = 'loses' | 'beats';

	type RivalRow = {
		side: Side;
		rival: Rival;
		mod: Mod;
		number: number | null;
		isEnabled: boolean;
	};

	type FileGroup = {
		folder: string;
		files: string[];
	};

	type Props = {
		mod: Mod;
		conflicts: ModConflicts;
		onlocate: (mod: Mod) => void;
	};

	let { mod, conflicts, onlocate }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	const SIDES: Side[] = ['loses', 'beats'];

	let rivalQuery = $state('');
	let fileQuery = $state('');
	let selectedId = $state<number | null>(
		untrack(
			() => (conflicts.loses[0] ?? conflicts.beats[0])?.mod_id ?? null
		)
	);
	let collapsed = $state<Record<string, true>>({});
	let closedSides = $state<Record<Side, boolean>>({
		loses: false,
		beats: false,
	});

	const rows = $derived.by((): RivalRow[] =>
		SIDES.flatMap((side) =>
			conflicts[side].flatMap((rival) => {
				const other = libraryStore.modById(rival.mod_id);
				if (!other) return [];
				const slot = loadOrderStore.slotsByModId[other.id] ?? null;
				return [
					{
						side,
						rival,
						mod: other,
						number: slot?.number ?? null,
						isEnabled: slot?.isEnabled ?? false,
					},
				];
			})
		)
	);
	const shownRows = $derived.by(() => {
		const query = rivalQuery.trim().toLowerCase();
		return query
			? rows.filter((row) =>
					row.mod.displayTitle.toLowerCase().includes(query)
				)
			: rows;
	});
	const selected = $derived(
		rows.find((row) => row.mod.id === selectedId) ?? null
	);
	const files = $derived(conflictsStore.filesOf(mod));
	const slot = $derived(loadOrderStore.slotsByModId[mod.id] ?? null);
	const selectedFiles = $derived(
		selected ? conflictsStore.pairFiles(mod, selected.mod) : null
	);
	const gameRule = $derived.by(() => {
		if (!selected || !slot || selected.number === null) return null;
		const pairs: [Mod, Mod, number, number][] = [
			[mod, selected.mod, slot.number, selected.number],
			[selected.mod, mod, selected.number, slot.number],
		];
		for (const [child, parent, childNumber, parentNumber] of pairs)
			if (
				parentNumber > childNumber &&
				libraryStore
					.dependenciesOf(child)
					.requires.some(
						(requirement) =>
							requirement.dependency.origin === 'game' &&
							requirement.mod === parent
					)
			)
				return { child, parent };
		return null;
	});
	const groups = $derived.by((): FileGroup[] => {
		if (!selectedFiles) return [];
		const query = fileQuery.trim().toLowerCase();
		const byFolder: Record<string, string[]> = {};
		for (const file of selectedFiles) {
			if (query && !file.includes(query)) continue;
			const slash = file.indexOf('/');
			const folder = slash < 0 ? '' : file.slice(0, slash);
			(byFolder[folder] ??= []).push(file);
		}
		return Object.entries(byFolder)
			.sort(([a], [b]) => a.localeCompare(b))
			.map(([folder, list]) => ({ folder, files: list }));
	});

	$effect(() => {
		const current = selected;
		if (current) void conflictsStore.loadPairFiles(mod, current.mod);
	});

	$effect(() => {
		if (selected || !rows.length) return;
		selectedId = rows[0].mod.id;
	});

	function rowsOf(side: Side): RivalRow[] {
		return shownRows.filter((row) => row.side === side);
	}

	function step(direction: 1 | -1): void {
		if (!shownRows.length) return;
		const index = shownRows.findIndex((row) => row.mod.id === selectedId);
		const at = Math.min(
			Math.max(index + direction, 0),
			shownRows.length - 1
		);
		selectedId = shownRows[at].mod.id;
	}

	function onListKeydown(event: KeyboardEvent): void {
		if (event.key === 'ArrowDown') step(1);
		else if (event.key === 'ArrowUp') step(-1);
		else return;
		event.preventDefault();
	}

	function toggleSide(side: Side): void {
		closedSides = { ...closedSides, [side]: !closedSides[side] };
	}

	function toggleGroup(folder: string): void {
		const next = { ...collapsed };
		if (folder in next) delete next[folder];
		else next[folder] = true;
		collapsed = next;
	}

	function splitPath(file: string): [string, string] {
		const slash = file.lastIndexOf('/');
		return slash < 0
			? ['', file]
			: [file.slice(0, slash + 1), file.slice(slash + 1)];
	}

	async function swapOrder(row: RivalRow): Promise<void> {
		if (row.side === 'loses') await loadOrderStore.moveAfter(mod, row.mod);
		else await loadOrderStore.moveAfter(row.mod, mod);
	}
</script>

{#snippet count(side: Side, value: number)}
	<span
		class={cn(
			'rounded-md px-1.5 py-0.5 font-mono text-xs tabular-nums',
			side === 'loses'
				? 'bg-status-missing/15 text-status-missing'
				: 'bg-status-ok/15 text-status-ok'
		)}
	>
		{value}
	</span>
{/snippet}

<div
	class="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted-foreground"
>
	{#if slot}
		<span>
			{t('loadOrder.conflicts.position', {
				number: slot.number,
				profile: loadOrderStore.profile?.name ?? '',
			})}
		</span>
	{/if}
	<span class="flex items-center gap-1.5">
		{@render count('loses', files.loses)}
		{t('loadOrder.conflicts.summaryLoses', {
			count: conflicts.loses.length,
		})}
	</span>
	<span class="flex items-center gap-1.5">
		{@render count('beats', files.beats)}
		{t('loadOrder.conflicts.summaryBeats', {
			count: conflicts.beats.length,
		})}
	</span>
	<span class="ml-auto text-sm text-status-warn"
		>{t('loadOrder.conflicts.hint')}</span
	>
</div>

<div class="grid min-h-0 flex-1 grid-cols-[320px_minmax(0,1fr)] gap-4">
	<div class="flex min-h-0 flex-col gap-2">
		<InputGroup.Root>
			<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
			<InputGroup.Input
				type="search"
				placeholder={t('loadOrder.conflicts.filterRivals')}
				aria-label={t('loadOrder.conflicts.filterRivals')}
				bind:value={rivalQuery}
			/>
		</InputGroup.Root>
		<ul
			class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto rounded-lg bg-card p-1.5 outline-none"
			role="listbox"
			tabindex="0"
			aria-label={t('loadOrder.conflicts.rivals')}
			onkeydown={onListKeydown}
		>
			{#each SIDES as side (side)}
				{@const list = rowsOf(side)}
				{#if list.length}
					{@const isSideOpen = !closedSides[side]}
					<li class="flex flex-col gap-px">
						<h3>
							<button
								type="button"
								class={cn(
									'flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 pt-1 pb-1.5 text-left text-sm font-semibold hover:bg-fill-1',
									side === 'loses'
										? 'text-status-missing'
										: 'text-status-ok'
								)}
								aria-expanded={isSideOpen}
								onclick={() => toggleSide(side)}
							>
								{t(`loadOrder.conflicts.${side}`, {
									count: list.length,
								})}
								{#if isSideOpen}
									<ChevronDownIcon
										class="size-4 shrink-0 text-muted-foreground"
									/>
								{:else}
									<ChevronRightIcon
										class="size-4 shrink-0 text-muted-foreground"
									/>
								{/if}
							</button>
						</h3>
						{#if isSideOpen}
							<ul
								class="flex flex-col gap-px"
								transition:slide={{ duration: 200 }}
							>
								{#each list as row (row.mod.id)}
									{@const isSelected =
										row.mod.id === selectedId}
									<li>
										<button
											type="button"
											role="option"
											aria-selected={isSelected}
											class={cn(
												'flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors duration-120 hover:bg-fill-1',
												isSelected &&
													'bg-pink-tint hover:bg-pink-tint-2'
											)}
											onclick={() =>
												(selectedId = row.mod.id)}
										>
											<span
												class={cn(
													!row.isEnabled &&
														'opacity-40 grayscale-[0.8]'
												)}
											>
												<ModCover
													mod={row.mod}
													size="compact"
												/>
											</span>
											<span
												class="flex min-w-0 flex-1 flex-col leading-snug"
											>
												<b
													class="truncate font-semibold"
												>
													{row.mod.displayTitle}
												</b>
												<span
													class="truncate text-xs text-muted-foreground"
												>
													{#if row.number}
														{t(
															'loadOrder.conflicts.number',
															{
																number: row.number,
															}
														)}
													{/if}
													{#if !row.isEnabled}
														· {t(
															'loadOrder.conflicts.off'
														)}
													{/if}
												</span>
											</span>
											{@render count(
												side,
												row.rival.files
											)}
										</button>
									</li>
								{/each}
							</ul>
						{/if}
					</li>
				{/if}
			{:else}
				<li class="px-2 py-4 text-sm text-muted-foreground">
					{t('loadOrder.conflicts.noRivalMatch')}
				</li>
			{/each}
		</ul>
	</div>

	<div class="flex min-h-0 flex-col gap-2">
		{#if selected}
			<div class="flex items-center gap-3 rounded-lg bg-card px-3 py-2">
				<div class="min-w-0 flex-1">
					<p class="text-sm">
						<Message
							key={`loadOrder.conflicts.relation.${selected.side}`}
							values={{
								title: selected.mod.displayTitle,
								count: selected.rival.files,
							}}
						>
							{#snippet value(text, name)}
								{#if name === 'title'}
									<i class="text-orange-100">{text}</i>
								{:else}
									{text}
								{/if}
							{/snippet}
						</Message>
					</p>
					{#if gameRule}
						<p class="text-xs text-status-warn">
							{t('loadOrder.conflicts.gameRule', {
								child: gameRule.child.displayTitle,
								parent: gameRule.parent.displayTitle,
							})}
						</p>
					{/if}
				</div>
				<Button
					variant="ghost"
					size="sm"
					onclick={() => onlocate(selected.mod)}
				>
					<LocateIcon />
					{t('loadOrder.conflicts.locate')}
				</Button>
				<Button
					variant="secondary"
					size="sm"
					onclick={() => swapOrder(selected)}
				>
					{#if selected.side === 'loses'}
						<ArrowDownToLineIcon />
						{t('loadOrder.conflicts.winOver')}
					{:else}
						<ArrowUpToLineIcon />
						{t('loadOrder.conflicts.letWin')}
					{/if}
				</Button>
			</div>
			<InputGroup.Root>
				<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
				<InputGroup.Input
					type="search"
					placeholder={t('loadOrder.conflicts.filterFiles')}
					aria-label={t('loadOrder.conflicts.filterFiles')}
					bind:value={fileQuery}
				/>
			</InputGroup.Root>
			<div class="min-h-0 flex-1 overflow-y-auto rounded-lg bg-card">
				{#if selectedFiles === null}
					<p class="px-3 py-4 text-sm text-muted-foreground">
						{t('loadOrder.conflicts.reading')}
					</p>
				{:else}
					{#each groups as group (group.folder)}
						{@const isCollapsed = group.folder in collapsed}
						<div class="border-b last:border-b-0">
							<button
								type="button"
								class="flex w-full cursor-pointer items-center gap-2 px-3 py-2 text-left text-sm font-semibold hover:bg-fill-1"
								aria-expanded={!isCollapsed}
								onclick={() => toggleGroup(group.folder)}
							>
								{#if isCollapsed}
									<ChevronRightIcon
										class="size-4 shrink-0 text-muted-foreground"
									/>
								{:else}
									<ChevronDownIcon
										class="size-4 shrink-0 text-muted-foreground"
									/>
								{/if}
								<span class="min-w-0 flex-1 truncate font-mono">
									{group.folder ||
										t('loadOrder.conflicts.rootFolder')}
								</span>
								<span
									class="font-mono text-xs text-muted-foreground"
								>
									{group.files.length}
								</span>
							</button>
							{#if !isCollapsed}
								<ul
									class="pb-2"
									transition:slide={{ duration: 200 }}
								>
									{#each group.files as file (file)}
										{@const [folder, name] =
											splitPath(file)}
										<li
											class="px-3 pl-9 font-mono text-xs leading-5 break-all"
										>
											<span class="text-muted-foreground"
												>{folder}</span
											><span class="text-foreground"
												>{name}</span
											>
										</li>
									{/each}
								</ul>
							{/if}
						</div>
					{:else}
						<p class="px-3 py-4 text-sm text-muted-foreground">
							{t('loadOrder.conflicts.noFileMatch')}
						</p>
					{/each}
				{/if}
			</div>
		{/if}
	</div>
</div>
