<script lang="ts">
	import { goto } from '$app/navigation';
	import { slide } from 'svelte/transition';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import SearchIcon from '@lucide/svelte/icons/search';
	import ZapIcon from '@lucide/svelte/icons/zap';

	import RivalRelation from '@/components/rival-relation.svelte';
	import { Button } from '@/components/ui/button';
	import * as Dialog from '@/components/ui/dialog';
	import * as InputGroup from '@/components/ui/input-group';

	import { groupByFolder, relativePath } from '@/lib/conflict-files';
	import { SIDES } from '@/lib/conflict-sides';
	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import {
		ConflictsStore,
		LibraryStore,
		LoadOrderStore,
		type Rival,
		type Standing,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	import ConflictsSummary from './conflicts-summary.svelte';
	import RivalList, {
		rivalKey,
		type RivalListRow,
	} from './rival-list.svelte';

	type RivalRow = RivalListRow & { rival: Rival };

	type Props = {
		mod: Mod;
		conflicts: Standing<Rival>;
		onlocate: (rival: Mod) => void;
	};

	let { mod, conflicts, onlocate }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	let fileQuery = $state('');
	let selectedKey = $state<string | null>(null);
	let collapsed = $state<Record<string, true>>({});

	const rows = $derived.by((): RivalRow[] =>
		SIDES.flatMap((side) =>
			(side === 'superseded'
				? [...conflicts.loses, ...conflicts.beats].filter(
						(rival) => rival.superseded > 0
					)
				: conflicts[side].filter((rival) => rival.files > 0)
			).flatMap((rival) => {
				const rivalMod = libraryStore.modById(rival.mod_id);
				if (!rivalMod) return [];
				const slot = loadOrderStore.slotsByModId[rivalMod.id] ?? null;
				return [
					{
						side,
						rival,
						count:
							side === 'superseded'
								? rival.superseded
								: rival.files,
						mod: rivalMod,
						number: slot?.number ?? null,
						isEnabled: slot?.isEnabled ?? false,
					},
				];
			})
		)
	);
	const selected = $derived(
		rows.find((row) => rivalKey(row) === selectedKey) ?? null
	);
	const files = $derived(conflictsStore.totalsOf(mod, 'files'));
	const rivalCounts = $derived({
		loses: conflicts.loses.filter((rival) => rival.files > 0).length,
		beats: conflicts.beats.filter((rival) => rival.files > 0).length,
		superseded: [...conflicts.loses, ...conflicts.beats].filter(
			(rival) => rival.superseded > 0
		).length,
	});
	const selectedFiles = $derived(
		selected ? conflictsStore.pairFiles(mod, selected.mod) : null
	);
	const groups = $derived.by(() => {
		if (!selectedFiles) return [];
		const query = fileQuery.trim().toLowerCase();
		return groupByFolder(
			selectedFiles.filter(
				(file) =>
					(selected?.side === 'superseded') ===
						(file.superseded_by !== null) &&
					(!query || file.path.includes(query))
			)
		);
	});

	$effect(() => {
		const current = selected;
		if (current && !conflictsStore.pairFiles(mod, current.mod))
			void conflictsStore.loadPairFiles(mod, current.mod);
	});

	$effect(() => {
		if (selected || !rows.length) return;
		selectedKey = rivalKey(rows[0]);
	});

	async function openPage(): Promise<void> {
		await goto(`/load-order/conflicts?tab=files&mod=${mod.id}`);
		conflictsStore.opened = null;
	}

	function toggleGroup(folder: string): void {
		const next = { ...collapsed };
		if (folder in next) delete next[folder];
		else next[folder] = true;
		collapsed = next;
	}
</script>

<ConflictsSummary {mod} kind="files" totals={files} {rivalCounts} />

<div class="grid min-h-0 flex-1 grid-cols-[320px_minmax(0,1fr)] gap-4">
	<RivalList {rows} {selectedKey} onselect={(key) => (selectedKey = key)} />

	<div class="flex min-h-0 flex-col gap-2">
		{#if selected}
			<RivalRelation
				kind="files"
				{mod}
				rival={selected.mod}
				side={selected.side}
				count={selected.count}
				{onlocate}
				class="rounded-lg bg-card px-3 py-2"
			/>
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
					<p
						class={cn(
							'px-3 py-4 text-sm',
							conflictsStore.error
								? 'text-status-missing'
								: 'text-muted-foreground'
						)}
					>
						{conflictsStore.error ??
							t('loadOrder.conflicts.reading')}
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
									{#each group.files as file (file.path)}
										{@const relative = relativePath(
											group.folder,
											file.path
										)}
										{@const slash =
											relative.lastIndexOf('/') + 1}
										<li
											class="px-3 pl-9 font-mono text-xs leading-5 break-all"
										>
											<span class="text-muted-foreground"
												>{relative.slice(
													0,
													slash
												)}</span
											><span
												class={file.superseded_by
													? 'text-status-warn'
													: 'text-foreground'}
												>{relative.slice(slash)}</span
											>
											{#if file.superseded_by}
												<span
													class="block font-sans text-2xs text-status-warn/80"
												>
													{t(
														'loadOrder.conflicts.supersededBy',
														{
															mod:
																libraryStore.modById(
																	file
																		.superseded_by
																		.mod_id
																)
																	?.displayTitle ??
																'',
															table: file
																.superseded_by
																.table,
															key: file
																.superseded_by
																.key,
														}
													)}
												</span>
											{/if}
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

<Dialog.Footer>
	<Button onclick={openPage}>
		<ZapIcon />
		{t('loadOrder.conflicts.open')}
	</Button>
</Dialog.Footer>
