<script lang="ts">
	import GripVerticalIcon from '@lucide/svelte/icons/grip-vertical';

	import { Checkbox } from '@/components/ui/checkbox';

	import { t } from '@/lib/i18n';
	import type { ColumnState, TableLayout } from '@/lib/store';
	import { cn } from '@/lib/utils';

	import { MOD_COLUMN_SPECS, type ModColumn } from './mod-columns';

	type Props = {
		layout: TableLayout<ModColumn>;
		column: ColumnState<ModColumn>;
		isLifted: boolean;
	};

	let { layout, column, isLifted }: Props = $props();

	const id = $props.id();
	const isLocked = $derived(column.key === 'mod');

	const widthLabel = $derived.by(() => {
		if (!column.isVisible) return t('modTable.settings.width.hidden');
		const { width } = MOD_COLUMN_SPECS[column.key];
		if (width) return t(`modTable.settings.width.${width}`);
		return column.width
			? t('modTable.settings.width.pixels', { width: column.width })
			: t('modTable.settings.width.auto');
	});
</script>

<li
	data-drag-key={column.key}
	class={cn(
		'group grid h-row-compact grid-cols-[16px_16px_minmax(0,1fr)_auto] items-center gap-3 rounded-md px-2 text-md hover:bg-fill-1',
		isLifted && 'bg-surface-2 shadow-pop hover:bg-surface-2'
	)}
>
	<span
		data-drag-handle
		class="grid cursor-grab place-items-center text-foreground-4 group-hover:text-muted-foreground"
	>
		<GripVerticalIcon class="size-4" />
	</span>
	<Checkbox
		{id}
		checked={column.isVisible}
		disabled={isLocked}
		aria-label={t('modTable.settings.show', {
			column: t(MOD_COLUMN_SPECS[column.key].labelKey),
		})}
		onCheckedChange={(isChecked) =>
			layout.setVisible(column.key, isChecked)}
	/>
	<label
		for={id}
		class={cn(
			'select-none',
			!isLocked && 'cursor-pointer',
			!column.isVisible && 'text-muted-foreground'
		)}
	>
		{t(MOD_COLUMN_SPECS[column.key].labelKey)}
	</label>
	<span class="font-mono text-xs text-muted-foreground">{widthLabel}</span>
</li>
