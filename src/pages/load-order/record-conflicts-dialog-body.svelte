<script lang="ts">
	import { goto } from '$app/navigation';
	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import ZapIcon from '@lucide/svelte/icons/zap';

	import RivalRelation from '@/components/rival-relation.svelte';
	import { Button } from '@/components/ui/button';
	import * as Dialog from '@/components/ui/dialog';

	import { SIDE_TONE } from '@/lib/conflict-sides';
	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import {
		ConflictsStore,
		LibraryStore,
		LoadOrderStore,
		type RecordRival,
		type Standing,
		type TablePair,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	import ConflictsSummary from './conflicts-summary.svelte';
	import RivalList, {
		rivalKey,
		type RivalListRow,
	} from './rival-list.svelte';

	type RivalRow = RivalListRow & { rival: RecordRival };

	type TableGroup = {
		table: string;
		rows: number;
		pairs: TablePair[];
	};

	type Props = {
		mod: Mod;
		conflicts: Standing<RecordRival>;
		onlocate: (rival: Mod) => void;
	};

	const RECORD_SIDES = ['loses', 'beats'] as const;
	const PAIR_COLUMNS =
		'grid grid-cols-[minmax(0,1fr)_1.5rem_minmax(0,1fr)_3rem] items-center gap-2';

	let { mod, conflicts, onlocate }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	let selectedKey = $state<string | null>(null);

	const rows = $derived.by((): RivalRow[] =>
		RECORD_SIDES.flatMap((side) =>
			conflicts[side].flatMap((rival) => {
				const rivalMod = libraryStore.modById(rival.mod_id);
				if (!rivalMod) return [];
				const slot = loadOrderStore.slotsByModId[rivalMod.id] ?? null;
				return [
					{
						side,
						rival,
						count: rival.rows,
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
	const totals = $derived(conflictsStore.totalsOf(mod, 'records'));
	const rivalCounts = $derived({
		loses: conflicts.loses.length,
		beats: conflicts.beats.length,
		superseded: 0,
	});
	const pairs = $derived.by((): readonly TablePair[] | null => {
		if (!selected) return null;
		const tables = conflictsStore.rivalTables(mod, selected.mod);
		if (!tables) return null;
		return selected.side === 'beats' ? tables.won : tables.lost;
	});
	const tables = $derived.by((): TableGroup[] => {
		if (!pairs) return [];
		const groups: Record<string, TableGroup> = {};
		const list: TableGroup[] = [];
		for (const pair of pairs) {
			let group = groups[pair.table];
			if (!group) {
				group = { table: pair.table, rows: 0, pairs: [] };
				groups[pair.table] = group;
				list.push(group);
			}
			group.rows += pair.rows;
			group.pairs.push(pair);
		}
		return list;
	});
	const rivalTone = $derived(
		selected?.side === 'loses' ? SIDE_TONE.beats : SIDE_TONE.loses
	);

	$effect(() => {
		if (selected || !rows.length) return;
		selectedKey = rivalKey(rows[0]);
	});

	$effect(() => {
		const current = selected;
		if (current && !conflictsStore.rivalTables(mod, current.mod))
			void conflictsStore.loadRivalTables(mod, current.mod);
	});

	function ownFragment(pair: TablePair): string {
		return selected?.side === 'beats'
			? pair.winner_fragment
			: pair.loser_fragment;
	}

	function rivalFragment(pair: TablePair): string {
		return selected?.side === 'beats'
			? pair.loser_fragment
			: pair.winner_fragment;
	}

	async function openPage(): Promise<void> {
		await goto(`/load-order/conflicts?tab=records&mod=${mod.id}`);
		conflictsStore.opened = null;
	}
</script>

<ConflictsSummary {mod} kind="records" {totals} {rivalCounts} />

<div class="grid min-h-0 flex-1 grid-cols-[320px_minmax(0,1fr)] gap-4">
	<RivalList {rows} {selectedKey} onselect={(key) => (selectedKey = key)} />

	<div class="flex min-h-0 flex-col gap-2">
		{#if selected}
			<RivalRelation
				kind="records"
				{mod}
				rival={selected.mod}
				side={selected.side}
				count={selected.count}
				{onlocate}
				class="rounded-lg bg-card px-3 py-2"
			/>
			<div class="min-h-0 flex-1 overflow-y-auto rounded-lg bg-card">
				<div
					class={cn(
						PAIR_COLUMNS,
						'border-b px-3 py-2 text-2xs font-semibold text-muted-foreground'
					)}
				>
					<span>{t('loadOrder.records.thisMod')}</span>
					<span></span>
					<span class="truncate">{selected.mod.displayTitle}</span>
					<span class="text-right">{t('loadOrder.records.rows')}</span
					>
				</div>
				{#if pairs === null}
					<p
						class={cn(
							'px-3 py-4 text-sm',
							conflictsStore.error
								? 'text-status-missing'
								: 'text-muted-foreground'
						)}
					>
						{conflictsStore.error ?? t('conflictsPage.reading')}
					</p>
				{/if}
				{#each tables as group (group.table)}
					<div class="border-b last:border-b-0">
						<div
							class="flex items-center gap-2 px-3 py-2 text-sm font-semibold"
						>
							<span class="min-w-0 flex-1 truncate font-mono">
								{group.table}
							</span>
							<span
								class="font-mono text-xs text-muted-foreground"
							>
								{group.rows}
							</span>
						</div>
						<ul class="pb-2">
							{#each group.pairs as pair (`${pair.winner_fragment}:${pair.loser_fragment}`)}
								<li
									class={cn(
										PAIR_COLUMNS,
										'px-3 pl-6 font-mono text-xs leading-6'
									)}
								>
									<span
										class={cn(
											'truncate',
											SIDE_TONE[selected.side]
										)}
									>
										{ownFragment(pair)}
									</span>
									{#if selected.side === 'loses'}
										<ArrowRightIcon
											class="size-3.5 justify-self-center text-foreground-4"
										/>
									{:else}
										<ArrowLeftIcon
											class="size-3.5 justify-self-center text-foreground-4"
										/>
									{/if}
									<span class={cn('truncate', rivalTone)}>
										{rivalFragment(pair)}
									</span>
									<span class="text-right text-foreground-2">
										{pair.rows}
									</span>
								</li>
							{/each}
						</ul>
					</div>
				{/each}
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
