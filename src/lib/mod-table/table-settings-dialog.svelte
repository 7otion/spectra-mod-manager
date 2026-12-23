<script lang="ts">
	import { DragList } from '@7otion-tauri/drag';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import { toast } from 'svelte-sonner';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';
	import * as Dialog from '@/components/ui/dialog';
	import { Switch } from '@/components/ui/switch';
	import * as ToggleGroup from '@/components/ui/toggle-group';

	import { t } from '@/lib/i18n';
	import type { TableLayout } from '@/lib/store';

	import { COVER_SIZES, type CoverSize, type ModColumn } from './mod-columns';
	import TableColumnRow from './table-column-row.svelte';

	type Props = {
		open: boolean;
		layout: TableLayout<ModColumn>;
		title: string;
		hasBands?: boolean;
	};

	let {
		open = $bindable(false),
		layout,
		title,
		hasBands = false,
	}: Props = $props();

	let isConfirmingReset = $state(false);

	const hasConflictColumns = $derived(
		layout.columns.some(
			(column) => column.key === 'conflicts' || column.key === 'records'
		)
	);

	async function reset(): Promise<void> {
		isConfirmingReset = false;
		await layout.reset();
		toast.success(t('modTable.settings.resetDone', { title }));
	}

	const columnList = new DragList<ModColumn>({
		keys: () => layout.columns.map((column) => column.key),
		reorder: (keys) => layout.reorder(keys),
	});
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-[460px]">
		<Dialog.Header>
			<Dialog.Title>{title}</Dialog.Title>
		</Dialog.Header>

		<div class="flex flex-col gap-2">
			<span class="text-sm font-semibold">
				{t('modTable.settings.coverSize')}
			</span>
			<ToggleGroup.Root
				type="single"
				aria-label={t('modTable.settings.coverSize')}
				bind:value={
					() => layout.coverSize,
					(coverSize) =>
						coverSize && layout.setCoverSize(coverSize as CoverSize)
				}
			>
				{#each COVER_SIZES as coverSize (coverSize)}
					<ToggleGroup.Item value={coverSize} class="h-8">
						{t(`coverSizes.${coverSize}`)}
					</ToggleGroup.Item>
				{/each}
			</ToggleGroup.Root>
		</div>

		<div class="flex items-center justify-between gap-3">
			<span class="flex flex-col gap-0.5">
				<span class="text-sm font-semibold">
					{t('modTable.settings.rowDivider')}
				</span>
				<span class="text-sm text-muted-foreground">
					{t('modTable.settings.rowDividerHint')}
				</span>
			</span>
			<Switch
				aria-label={t('modTable.settings.rowDivider')}
				bind:checked={
					() => layout.hasRowDivider,
					(hasRowDivider) => void layout.setRowDivider(hasRowDivider)
				}
			/>
		</div>

		{#if hasBands}
			<div class="flex items-center justify-between gap-3">
				<span class="flex flex-col gap-0.5">
					<span class="text-sm font-semibold">
						{t('modTable.settings.separatorLine')}
					</span>
					<span class="text-sm text-muted-foreground">
						{t('modTable.settings.separatorLineHint')}
					</span>
				</span>
				<Switch
					aria-label={t('modTable.settings.separatorLine')}
					bind:checked={
						() => layout.hasSeparatorLine,
						(hasSeparatorLine) =>
							void layout.setSeparatorLine(hasSeparatorLine)
					}
				/>
			</div>
		{/if}

		{#if hasConflictColumns}
			<div class="flex items-center justify-between gap-3">
				<span class="flex flex-col gap-0.5">
					<span class="text-sm font-semibold">
						{t('modTable.settings.resolvedConflicts')}
					</span>
					<span class="text-sm text-muted-foreground">
						{t('modTable.settings.resolvedConflictsHint')}
					</span>
				</span>
				<Switch
					aria-label={t('modTable.settings.resolvedConflicts')}
					bind:checked={
						() => layout.hasResolvedConflicts,
						(hasResolvedConflicts) =>
							void layout.setResolvedConflicts(
								hasResolvedConflicts
							)
					}
				/>
			</div>
		{/if}

		<div class="flex flex-col gap-2">
			<span class="text-sm font-semibold">
				{t('modTable.settings.columns')}
			</span>
			<ul {@attach columnList.attach} class="flex flex-col gap-px">
				{#each layout.columns as column (column.key)}
					<TableColumnRow
						{layout}
						{column}
						isLifted={columnList.isLifted(column.key)}
					/>
				{/each}
			</ul>
		</div>

		<Dialog.Footer class="items-center sm:justify-between">
			<Button variant="ghost" onclick={() => (isConfirmingReset = true)}>
				<RotateCcwIcon />
				{t('modTable.settings.reset')}
			</Button>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button {...props}>{t('common.done')}</Button>
				{/snippet}
			</Dialog.Close>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root bind:open={isConfirmingReset}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('modTable.settings.resetConfirm.title', { title })}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('modTable.settings.resetConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action onclick={reset}>
				{t('modTable.settings.resetConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
