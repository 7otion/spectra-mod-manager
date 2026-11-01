<script lang="ts" module>
	import type { Side } from '@/lib/conflict-sides';
	import type { Mod } from '@/lib/models';

	export type RivalListRow = {
		side: Side;
		mod: Mod;
		number: number | null;
		isEnabled: boolean;
		count: number;
	};

	export function rivalKey(row: RivalListRow): string {
		return `${row.side}:${row.mod.id}`;
	}

	export function followSelection(
		rows: readonly RivalListRow[],
		selectedKey: string | null
	): string | null {
		if (!rows.length) return null;
		const [side, modId] = selectedKey?.split(':') ?? [];
		const same = rows.filter((row) => String(row.mod.id) === modId);
		const moved = same.find(
			(row) => (row.side === 'resolved') !== (side === 'resolved')
		);
		return rivalKey(moved ?? same[0] ?? rows[0]);
	}
</script>

<script lang="ts">
	import { untrack } from 'svelte';
	import { slide } from 'svelte/transition';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import SearchIcon from '@lucide/svelte/icons/search';

	import ConflictCount from '@/components/conflict-count.svelte';
	import * as InputGroup from '@/components/ui/input-group';

	import { SIDES, SIDE_TONE } from '@/lib/conflict-sides';
	import { t } from '@/lib/i18n';
	import ModCover from '@/lib/mod-table/mod-cover.svelte';
	import { cn } from '@/lib/utils';

	type Props = {
		rows: RivalListRow[];
		selectedKey: string | null;
		onselect: (key: string) => void;
	};

	let { rows, selectedKey, onselect }: Props = $props();

	let query = $state('');
	let closedSides = $state<Record<Side, boolean>>({
		loses: false,
		beats: false,
		superseded: false,
		resolved: true,
	});

	const shownRows = $derived.by(() => {
		const needle = query.trim().toLowerCase();
		return needle
			? rows.filter((row) =>
					row.mod.displayTitle.toLowerCase().includes(needle)
				)
			: rows;
	});

	const openRows = $derived(
		shownRows.filter((row) => !closedSides[row.side])
	);

	$effect(() => {
		const key = selectedKey;
		untrack(() => {
			const row = rows.find((row) => rivalKey(row) === key);
			if (row && closedSides[row.side])
				closedSides = { ...closedSides, [row.side]: false };
		});
	});

	function rowsOf(side: Side): RivalListRow[] {
		return shownRows.filter((row) => row.side === side);
	}

	function step(direction: 1 | -1): void {
		if (!openRows.length) return;
		const index = openRows.findIndex(
			(row) => rivalKey(row) === selectedKey
		);
		const at = Math.min(
			Math.max(index + direction, 0),
			openRows.length - 1
		);
		onselect(rivalKey(openRows[at]));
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
</script>

<div class="flex min-h-0 flex-col gap-2">
	<InputGroup.Root>
		<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
		<InputGroup.Input
			type="search"
			placeholder={t('loadOrder.conflicts.filterRivals')}
			aria-label={t('loadOrder.conflicts.filterRivals')}
			bind:value={query}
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
								SIDE_TONE[side]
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
							{#each list as row (rivalKey(row))}
								{@const isSelected =
									rivalKey(row) === selectedKey}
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
										onclick={() => onselect(rivalKey(row))}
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
											<b class="truncate font-semibold">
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
										<ConflictCount
											{side}
											count={row.count}
										/>
									</button>
								</li>
							{/each}
						</ul>
					{/if}
				</li>
			{/if}
		{/each}
		{#if rows.length && !shownRows.length}
			<li class="px-2 py-4 text-sm text-muted-foreground">
				{t('loadOrder.conflicts.noRivalMatch')}
			</li>
		{/if}
	</ul>
</div>
