<script lang="ts">
	import { goto } from '$app/navigation';
	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import ZapIcon from '@lucide/svelte/icons/zap';

	import ResolveButton from '@/components/resolve-button.svelte';
	import RivalRelation from '@/components/rival-relation.svelte';
	import { Button } from '@/components/ui/button';
	import * as Dialog from '@/components/ui/dialog';

	import { untrack } from 'svelte';

	import { SIDE_TONE, resolvedCounts } from '@/lib/conflict-sides';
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
		followSelection,
		rivalKey,
		type RivalListRow,
	} from './rival-list.svelte';

	type ShownPair = TablePair & { isWon: boolean; count: number };

	type TableGroup = {
		table: string;
		rows: number;
		isChanged: boolean;
		pairs: ShownPair[];
	};

	type Props = {
		mod: Mod;
		conflicts: Standing<RecordRival>;
		onlocate: (rival: Mod) => void;
	};

	const RECORD_SIDES = ['loses', 'beats', 'resolved'] as const;
	const PAIR_COLUMNS =
		'grid grid-cols-[minmax(0,1fr)_1.5rem_minmax(0,1fr)_3rem] items-center gap-2';

	let { mod, conflicts, onlocate }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	let selectedKey = $state<string | null>(null);

	const counts = $derived({
		loses: countsOn('loses'),
		beats: countsOn('beats'),
		resolved: resolvedCounts(conflicts),
	});
	const rows = $derived.by((): RivalListRow[] =>
		RECORD_SIDES.flatMap((side) =>
			counts[side].flatMap(([modId, count]) => {
				const rivalMod = libraryStore.modById(modId);
				if (!rivalMod) return [];
				const slot = loadOrderStore.slotsByModId[rivalMod.id] ?? null;
				return [
					{
						side,
						count,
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
		loses: counts.loses.length,
		beats: counts.beats.length,
		superseded: 0,
		resolved: counts.resolved.length,
	});
	const pairs = $derived.by((): readonly ShownPair[] | null => {
		if (!selected) return null;
		const tables = conflictsStore.rivalTables(mod, selected.mod);
		if (!tables) return null;
		const isResolved = selected.side === 'resolved';
		const sides = isResolved ? [true, false] : [selected.side === 'beats'];
		return sides.flatMap((isWon) =>
			(isWon ? tables.won : tables.lost).flatMap((pair) => {
				const count = isResolved ? pair.resolved : pair.rows;
				return count ? [{ ...pair, isWon, count }] : [];
			})
		);
	});
	const tables = $derived.by((): TableGroup[] => {
		if (!pairs) return [];
		const isResolvedSide = selected?.side === 'resolved';
		const groups: Record<string, TableGroup> = {};
		const list: TableGroup[] = [];
		for (const pair of pairs) {
			let group = groups[pair.table];
			if (!group) {
				group = {
					table: pair.table,
					rows: 0,
					isChanged: false,
					pairs: [],
				};
				groups[pair.table] = group;
				list.push(group);
			}
			group.rows += pair.count;
			group.isChanged ||= !isResolvedSide && pair.changed > 0;
			group.pairs.push(pair);
		}
		return list;
	});

	$effect(() => {
		if (selected || !rows.length) return;
		selectedKey = followSelection(
			rows,
			untrack(() => selectedKey)
		);
	});

	$effect(() => {
		const current = selected;
		if (current && !conflictsStore.rivalTables(mod, current.mod))
			void conflictsStore.loadRivalTables(mod, current.mod);
	});

	function countsOn(side: 'loses' | 'beats'): [number, number][] {
		return conflicts[side].flatMap((rival) =>
			rival.rows ? [[rival.mod_id, rival.rows]] : []
		);
	}

	function ownFragment(pair: ShownPair): string {
		return pair.isWon ? pair.winner_fragment : pair.loser_fragment;
	}

	function rivalFragment(pair: ShownPair): string {
		return pair.isWon ? pair.loser_fragment : pair.winner_fragment;
	}

	function toneOf(pair: ShownPair, isOwn: boolean): string {
		if (selected?.side === 'resolved') return SIDE_TONE.resolved;
		return pair.isWon === isOwn ? SIDE_TONE.beats : SIDE_TONE.loses;
	}

	function setResolved(table?: string): void {
		if (!selected) return;
		const isResolved = selected.side === 'resolved';
		void conflictsStore.setResolved('records', mod, !isResolved, {
			rival: selected.mod,
			isWon: isResolved ? undefined : selected.side === 'beats',
			table,
		});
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
				onresolve={() => setResolved()}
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
							class="group/table flex items-center gap-2 py-2 pr-2 pl-3 text-sm font-semibold"
						>
							<span class="min-w-0 flex-1 truncate font-mono">
								{group.table}
								{#if group.isChanged}
									<span
										class="block font-sans text-2xs font-normal text-status-warn/80"
									>
										{t('conflictsPage.changed')}
									</span>
								{/if}
							</span>
							<ResolveButton
								isCompact
								isResolved={selected.side === 'resolved'}
								class="opacity-0 group-focus-within/table:opacity-100 group-hover/table:opacity-100"
								onclick={() => setResolved(group.table)}
							/>
							<span
								class="font-mono text-xs text-muted-foreground"
							>
								{group.rows}
							</span>
						</div>
						<ul class="pb-2">
							{#each group.pairs as pair (`${pair.isWon}:${pair.winner_fragment}:${pair.loser_fragment}`)}
								<li
									class={cn(
										PAIR_COLUMNS,
										'px-3 pl-6 font-mono text-xs leading-6'
									)}
								>
									<span
										class={cn(
											'truncate',
											toneOf(pair, true)
										)}
									>
										{ownFragment(pair)}
									</span>
									{#if pair.isWon}
										<ArrowLeftIcon
											class="size-3.5 justify-self-center text-foreground-4"
										/>
									{:else}
										<ArrowRightIcon
											class="size-3.5 justify-self-center text-foreground-4"
										/>
									{/if}
									<span
										class={cn(
											'truncate',
											toneOf(pair, false)
										)}
									>
										{rivalFragment(pair)}
									</span>
									<span class="text-right text-foreground-2">
										{pair.count}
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
