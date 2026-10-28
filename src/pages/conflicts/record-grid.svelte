<script lang="ts" module>
	import type { UiStateField } from '@/lib/store';

	const HIDE_IDENTICAL_FIELD: UiStateField<boolean> = {
		key: 'conflicts.hide_identical_fields',
		initial: true,
		is: (value): value is boolean => typeof value === 'boolean',
	};
</script>

<script lang="ts">
	import { Toggle } from '@/components/ui/toggle';

	import { t } from '@/lib/i18n';
	import {
		ConflictsStore,
		LibraryStore,
		LoadOrderStore,
		UiStateStore,
		type RecordRow,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	type Props = {
		table: string;
		keyText: string;
		keyHash: string;
		activeModId: number | null;
	};

	type Line = {
		column: string;
		index: number;
		isKey: boolean;
		isSame: boolean;
	};

	let { table, keyText, keyHash, activeModId }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();
	const uiStateStore = UiStateStore.get();

	const hideIdentical = $derived(uiStateStore.get(HIDE_IDENTICAL_FIELD));
	const rows = $derived(conflictsStore.recordRows(table, keyHash));
	const lines = $derived.by((): Line[] => {
		if (!rows) return [];
		return rows.columns.flatMap((column, index) => {
			const isSame = rows.uniform[index];
			if (hideIdentical && isSame) return [];
			return [
				{
					column,
					index,
					isKey: rows.key_columns.includes(index),
					isSame,
				},
			];
		});
	});
	const missingMods = $derived(
		rows?.missing.map((row) => titleOf(row.mod_id)).join(', ') ?? ''
	);

	$effect(() => {
		if (!conflictsStore.recordRows(table, keyHash))
			void conflictsStore.loadRecordRows(table, keyHash);
	});

	function titleOf(modId: number): string {
		return libraryStore.modById(modId)?.displayTitle ?? String(modId);
	}

	function numberOf(modId: number): number | null {
		return loadOrderStore.slotsByModId[modId]?.number ?? null;
	}

	function cellTone(line: Line, row: RecordRow): string {
		if (line.isSame) return 'text-foreground-4';
		if (row.is_winner) return 'bg-status-ok/12 text-status-ok';
		return row.agrees[line.index]
			? 'text-foreground-2'
			: 'bg-status-missing/12 text-status-missing';
	}
</script>

<div class="flex h-full min-h-0 flex-col rounded-lg bg-card">
	<div class="flex items-center gap-3 border-b border-white/6 px-3 py-2">
		<span class="min-w-0 flex-1 truncate">
			<span class="font-mono text-xs text-muted-foreground">{table}</span>
			<span class="mx-1.5 text-foreground-4">/</span>
			<span class="font-mono text-sm font-semibold text-foreground"
				>{keyText}</span
			>
		</span>
		<Toggle
			variant="filter"
			size="sm"
			bind:pressed={
				() => hideIdentical,
				(value) => uiStateStore.set(HIDE_IDENTICAL_FIELD, value)
			}
		>
			{t('conflictsPage.grid.hideIdentical')}
		</Toggle>
	</div>
	{#if !rows}
		<p
			class={cn(
				'px-3 py-2 text-sm',
				conflictsStore.error
					? 'text-status-missing'
					: 'text-muted-foreground'
			)}
		>
			{conflictsStore.error ?? t('conflictsPage.reading')}
		</p>
	{:else}
		{#if rows.missing.length}
			<p
				class="border-b border-white/6 px-3 py-1.5 text-xs text-muted-foreground"
			>
				{t('conflictsPage.grid.missing', { mods: missingMods })}
			</p>
		{/if}
		<div class="min-h-0 flex-1 overflow-auto">
			<table
				class="w-max min-w-full border-separate border-spacing-0 text-xs"
			>
				<thead class="sticky top-0 z-10 bg-card">
					<tr>
						<th
							class="sticky left-0 z-20 border-r border-b border-white/6 bg-card px-3 py-2 text-left font-semibold text-muted-foreground"
						>
							{t('conflictsPage.grid.column')}
						</th>
						{#each rows.rows as row, index (index)}
							{@const number = numberOf(row.mod_id)}
							<th
								class={cn(
									'min-w-44 border-b border-white/6 px-3 py-2 text-left align-top font-normal',
									row.is_winner && 'bg-status-ok/8',
									row.mod_id === activeModId &&
										'border-x border-x-pink/50'
								)}
							>
								<span class="flex items-baseline gap-2">
									<span
										class={cn(
											'min-w-0 truncate font-semibold text-foreground',
											row.mod_id === activeModId &&
												'text-pink'
										)}
									>
										{titleOf(row.mod_id)}
									</span>
									{#if number !== null}
										<span
											class="font-mono text-2xs text-foreground-4"
										>
											{t('loadOrder.conflicts.number', {
												number,
											})}
										</span>
									{/if}
								</span>
								<span class="flex items-center gap-2">
									<code
										class="truncate font-mono text-2xs text-muted-foreground"
									>
										{row.fragment}
									</code>
									{#if row.is_winner}
										<span
											class="font-mono text-2xs text-status-ok"
										>
											{t('conflictsPage.grid.wins')}
										</span>
									{:else if row.is_same_as_winner}
										<span
											class="font-mono text-2xs text-foreground-4"
										>
											{t(
												'conflictsPage.grid.sameAsWinner'
											)}
										</span>
									{/if}
								</span>
							</th>
						{/each}
					</tr>
				</thead>
				<tbody>
					{#each lines as line (line.index)}
						<tr>
							<th
								class={cn(
									'sticky left-0 z-10 border-r border-b border-white/6 bg-card px-3 py-1 text-left font-mono font-normal whitespace-nowrap',
									line.isKey
										? 'text-foreground'
										: 'text-foreground-2'
								)}
							>
								{line.column}
							</th>
							{#each rows.rows as row, index (index)}
								{@const value = row.cells[line.index] ?? ''}
								<td
									class={cn(
										'max-w-96 truncate border-b border-white/6 px-3 py-1 font-mono',
										row.mod_id === activeModId &&
											'border-x border-x-pink/30',
										cellTone(line, row)
									)}
									title={value}
								>
									{value || '—'}
								</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>
