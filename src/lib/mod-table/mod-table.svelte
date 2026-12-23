<script lang="ts" generics="Row, ScrollKey">
	import { DragGhost, DropLine } from '@7otion-tauri/drag';
	import { untrack, type Snippet } from 'svelte';

	import * as ContextMenu from '@/components/ui/context-menu';

	import { t } from '@/lib/i18n';
	import type { Selection } from '@/lib/selection.svelte';
	import { SmoothWheel } from '@/lib/smooth-wheel';
	import type { NoticeCategory } from '@/lib/store';
	import { cn } from '@/lib/utils';

	import BulkBar from './bulk-bar.svelte';
	import FlagTooltip, { type FlagTarget } from './flag-tooltip.svelte';
	import ModRow from './mod-row.svelte';
	import ModTableHeader from './mod-table-header.svelte';
	import { BAND_INSETS, type ModTable } from './mod-table-state.svelte';
	import RenameModDialog from './rename-mod-dialog.svelte';
	import TableSettingsDialog from './table-settings-dialog.svelte';

	type Props = {
		table: ModTable<Row, ScrollKey>;
		isEmpty?: boolean;
		hasHeader?: boolean;
		hasBulkBar?: boolean;
		belowHeader?: Snippet;
		empty?: Snippet;
		noRows?: Snippet;
		rowActions?: Snippet<[Row]>;
		bulkActions?: Snippet<[Selection<number>]>;
		band?: Snippet<[Row]>;
		rowMenu?: Snippet<[readonly Row[]]>;
		class?: string;
	};

	let {
		class: className,
		table,
		isEmpty = false,
		hasHeader = true,
		hasBulkBar = true,
		belowHeader,
		empty,
		noRows,
		rowActions,
		bulkActions,
		band,
		rowMenu,
	}: Props = $props();

	const FLAG_DELAY_MS = 250;

	const drag = untrack(() => table.drag);

	let flagTarget = $state.raw<FlagTarget | null>(null);
	let menuRows = $state.raw<readonly Row[]>([]);
	let flagTimer: ReturnType<typeof setTimeout> | null = null;

	$effect(() => table.register());

	$effect(() => {
		const viewport = table.viewport;
		if (!viewport) return;
		return new SmoothWheel(viewport).attach();
	});

	function pickMenuRows(event: MouseEvent): void {
		const element =
			event.target instanceof Element
				? event.target.closest<HTMLElement>('[data-row]')
				: null;
		const row = element
			? table.rowByKey(Number(element.dataset.row))
			: null;
		if (!row) {
			menuRows = [];
			return;
		}
		const selection = table.selection;
		if (!selection || !table.isRowSelectable(row)) {
			menuRows = [row];
			return;
		}
		if (!selection.has(table.keyOf(row)))
			selection.select(table.keyOf(row), event);
		menuRows = table.selectedRows();
	}

	function flagOf(target: EventTarget | null): HTMLElement | null {
		return target instanceof Element
			? target.closest<HTMLElement>('[data-flag]')
			: null;
	}

	function clearFlagTimer(): void {
		if (flagTimer) clearTimeout(flagTimer);
		flagTimer = null;
	}

	function showFlag(event: PointerEvent | FocusEvent): void {
		const flag = flagOf(event.target);
		if (!flag) return;
		const key = Number(
			flag.closest<HTMLElement>('[data-row]')?.dataset.row
		);
		const row = table.rowByKey(key);
		if (!row || !table.isModRow(row)) return;
		const mod = table.modOf(row);
		const category =
			flag.dataset.flag === 'more'
				? null
				: (flag.dataset.flag as NoticeCategory);
		clearFlagTimer();
		flagTimer = setTimeout(
			() => (flagTarget = { anchor: flag, mod, category }),
			event.type === 'focusin' ? 0 : FLAG_DELAY_MS
		);
	}

	function hideFlag(event: PointerEvent | FocusEvent): void {
		const flag = flagOf(event.target);
		if (!flag) return;
		const next = event.relatedTarget;
		if (next instanceof Node && flag.contains(next)) return;
		clearFlagTimer();
		flagTarget = null;
	}
</script>

{#snippet bandRow(row: Row, top: number)}
	{@const key = table.keyOf(row)}
	{@const liftTop = drag?.topOf(key) ?? null}
	<li
		data-row={key}
		data-drag-key={key}
		data-separator-line={table.layout.hasSeparatorLine || undefined}
		data-pulse={table.pulsedKey === key || undefined}
		class={cn(
			'absolute inset-x-0 top-0 transition-[background-color,transform] duration-150 ease-out select-none',
			BAND_INSETS[table.inset],
			liftTop !== null &&
				'z-10 bg-surface-2 shadow-pop transition-[background-color]'
		)}
		style:height="{table.heightOf(row)}px"
		style:transform="translateY({liftTop ?? top}px)"
	>
		{@render band?.(row)}
	</li>
{/snippet}

{#snippet list(props: Record<string, unknown>)}
	<ul
		{...props}
		class="relative"
		style:height="{table.rows.length ? table.virtualList.totalSize : 0}px"
		{@attach drag?.attach}
		onpointerover={table.hasFlags ? showFlag : undefined}
		onpointerout={table.hasFlags ? hideFlag : undefined}
		onfocusin={table.hasFlags ? showFlag : undefined}
		onfocusout={table.hasFlags ? hideFlag : undefined}
		oncontextmenucapture={rowMenu ? pickMenuRows : undefined}
	>
		{#each table.visibleRows as visible (table.keyOf(visible.row))}
			{#if table.isModRow(visible.row)}
				<ModRow
					{table}
					row={visible.row}
					index={visible.index}
					top={visible.top}
					{rowActions}
				/>
			{:else}
				{@render bandRow(visible.row, visible.top)}
			{/if}
		{/each}
	</ul>
{/snippet}

<div
	class={cn(
		'relative flex min-h-0 flex-1 flex-col border-t border-b border-pink/12 bg-gray-900/5',
		className
	)}
	style:--table-columns={table.columnLayout.template}
>
	<span
		aria-hidden="true"
		class="pointer-events-none absolute -top-px -left-px z-20 size-5 border-t-2 border-l-2 border-pink"
	></span>
	<span
		aria-hidden="true"
		class="pointer-events-none absolute -top-px -right-px z-20 size-5 border-t-2 border-r-2 border-pink"
	></span>
	{#if hasHeader}
		<ModTableHeader {table} />
	{/if}
	{@render belowHeader?.()}

	{#if isEmpty}
		{@render empty?.()}
	{:else}
		<div
			class="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-y-auto"
			bind:this={table.viewport}
		>
			{#if rowMenu}
				<ContextMenu.Root>
					<ContextMenu.Trigger disabled={!menuRows.length}>
						{#snippet child({ props })}
							{@render list(props)}
						{/snippet}
					</ContextMenu.Trigger>
					<ContextMenu.Content class="min-w-52">
						{@render rowMenu(menuRows)}
					</ContextMenu.Content>
				</ContextMenu.Root>
			{:else}
				{@render list({})}
			{/if}
			{#if !table.rows.length}
				{@render noRows?.()}
			{/if}
		</div>
	{/if}

	{#if hasBulkBar && table.selection?.count}
		<BulkBar selection={table.selection} bind:ref={table.bulkBar}>
			{@render bulkActions?.(table.selection)}
		</BulkBar>
	{/if}

	{#if drag}
		<DragGhost list={drag}>
			{#snippet children(key, count)}
				{@const row = table.rowByKey(key)}
				<ul class="relative h-full">
					{#if row}
						<ModRow
							{table}
							{row}
							index={0}
							top={0}
							{rowActions}
							isGhost
						/>
					{/if}
					{#if count > 1}
						<span
							class="absolute top-1/2 right-10 -translate-y-1/2 rounded-full bg-foreground px-1.5 text-xs font-semibold text-background"
						>
							+{count - 1}
						</span>
					{/if}
				</ul>
			{/snippet}
		</DragGhost>
	{/if}
</div>

{#if table.hasFlags}
	<FlagTooltip target={flagTarget} />
{/if}

{#if drag}
	<DropLine
		list={drag}
		class="relative mr-3.5 ml-3 h-0.5 rounded-sm bg-pink shadow-[0_0_0_3px_rgba(0,0,0,0.35)] before:absolute before:-top-[3px] before:-left-1 before:size-2 before:rounded-full before:bg-pink"
	>
		{#snippet children(index, count)}
			{@const position = table.dropPositionOf(index)}
			<span
				class="absolute -top-6 right-0 rounded-sm bg-pink px-2 py-0.5 text-xs font-semibold whitespace-nowrap text-pink-ink"
			>
				{index >= table.rows.length
					? t('modTable.drop.end', { count, position })
					: t('modTable.drop.line', { count, position })}
			</span>
		{/snippet}
	</DropLine>
{/if}

{#if hasHeader}
	<TableSettingsDialog
		bind:open={table.isSettingsOpen}
		layout={table.layout}
		title={t(table.settingsTitleKey)}
		hasBands={band !== undefined}
	/>
{/if}

<RenameModDialog bind:mod={table.renamingMod} />
